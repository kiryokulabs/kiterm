use anyhow::{Context, Result};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::{
    io::{Read, Write},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub struct Pty {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    reader: Option<JoinHandle<()>>,
    pub eof: Arc<AtomicBool>,
    status: Option<String>,
}
impl Pty {
    pub fn spawn(
        shell: &str,
        directory: &Path,
        cols: u16,
        rows: u16,
        mut output: impl FnMut(&[u8]) -> bool + Send + 'static,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self> {
        let pair = native_pty_system()
            .openpty(size(cols, rows))
            .context("Open PTY")?;
        let mut command = CommandBuilder::new(shell);
        command.arg("-l");
        if Path::new(shell)
            .file_name()
            .is_some_and(|name| name == "zsh")
        {
            command.arg("-i");
            let config = kiterm_platform::config_dir();
            let startup = config.join("zsh");
            if startup.join(".zshenv").is_file() {
                command.env(
                    "KITERM_USER_ZDOTDIR",
                    std::env::var_os("ZDOTDIR")
                        .unwrap_or_else(|| kiterm_platform::home().into_os_string()),
                );
                command.env("ZDOTDIR", startup);
                command.env("KITERM_CONFIG_DIR", config);
            }
        }
        command.cwd(directory);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        command.env("TERM_PROGRAM", "Kiterm");
        let child = pair.slave.spawn_command(command).context("Launch shell")?;
        drop(pair.slave);
        let writer = pair.master.take_writer()?;
        let mut reader = pair.master.try_clone_reader()?;
        let eof = Arc::new(AtomicBool::new(false));
        let done = eof.clone();
        let thread = thread::Builder::new()
            .name("kiterm-pty".into())
            .spawn(move || {
                let mut bytes = [0; 16384];
                loop {
                    match reader.read(&mut bytes) {
                        Ok(0) => break,
                        Ok(count) => {
                            // The consumer decides whether output needs an event-loop wake.
                            // EOF below always notifies, even for an invisible consumer.
                            if output(&bytes[..count]) {
                                wake();
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(e) => {
                            tracing::debug!(%e, "PTY reader closed");
                            break;
                        }
                    }
                }
                done.store(true, Ordering::Release);
                wake();
            })?;
        Ok(Self {
            master: pair.master,
            writer,
            child,
            reader: Some(thread),
            eof,
            status: None,
        })
    }
    pub fn write(&mut self, bytes: &[u8]) -> Result<()> {
        self.writer.write_all(bytes)?;
        self.writer.flush()?;
        Ok(())
    }
    pub fn process_id(&self) -> Option<u32> {
        self.child.process_id()
    }
    pub fn foreground_process_id(&self) -> Option<u32> {
        #[cfg(unix)]
        {
            let fd = self.master.as_raw_fd()?;
            // SAFETY: reads the foreground process group of the live PTY.
            let pid = unsafe { libc::tcgetpgrp(fd) };
            u32::try_from(pid).ok().filter(|pid| *pid > 0)
        }
        #[cfg(not(unix))]
        {
            None
        }
    }
    pub fn resize(&self, cols: u16, rows: u16) -> Result<()> {
        self.master.resize(size(cols, rows))?;
        Ok(())
    }
    pub fn poll_exit(&mut self) -> Result<Option<&str>> {
        if self.status.is_none() {
            if let Some(status) = self.child.try_wait()? {
                self.status = Some(status.to_string());
            }
        }
        Ok(self.status.as_deref())
    }
}
fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}
impl Drop for Pty {
    fn drop(&mut self) {
        // A PTY shell is a session leader. Hang up both its group and the foreground job.
        #[cfg(unix)]
        {
            if let Some(fd) = self.master.as_raw_fd() {
                // SAFETY: tcgetpgrp only reads the live PTY descriptor; positive groups are validated.
                let group = unsafe { libc::tcgetpgrp(fd) };
                if group > 0 {
                    unsafe {
                        libc::kill(-group, libc::SIGHUP);
                    }
                }
            }
            if let Some(pid) = self.child.process_id() {
                unsafe {
                    libc::kill(-(pid as i32), libc::SIGHUP);
                }
            }
        }
        for _ in 0..20 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            if let Err(e) = self.child.kill() {
                tracing::warn!(%e, "Terminate shell");
            }
        }
        if let Err(e) = self.child.wait() {
            tracing::warn!(%e, "Reap shell");
        }
        if let Some(reader) = self.reader.take() {
            if reader.is_finished() {
                let _ = reader.join();
            }
            // Do not deadlock shutdown if a detached descendant still holds the slave FD.
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn closing_one_pty_reaps_its_shell_and_preserves_another() {
        let a = Pty::spawn(
            "/bin/sh",
            Path::new("/tmp"),
            80,
            24,
            |_| true,
            Arc::new(|| {}),
        )
        .unwrap();
        let mut b = Pty::spawn(
            "/bin/sh",
            Path::new("/tmp"),
            80,
            24,
            |_| true,
            Arc::new(|| {}),
        )
        .unwrap();
        let pid = a.process_id().unwrap();
        assert_ne!(Some(pid), b.process_id());
        drop(a);
        // SAFETY: signal 0 only checks our just-reaped child PID; it sends no signal.
        assert_eq!(unsafe { libc::kill(pid as i32, 0) }, -1);
        assert_eq!(
            std::io::Error::last_os_error().raw_os_error(),
            Some(libc::ESRCH)
        );
        assert!(b.poll_exit().unwrap().is_none());
        b.write(b"printf 'alive\\n'\r").unwrap();
    }
}

/// Inspect only the foreground SSH process, leaving the local shell cwd untouched.
pub fn remote_destination(pty: &Pty) -> Option<String> {
    pty.foreground_process_id()
        .and_then(kiterm_platform::ssh::destination)
}
