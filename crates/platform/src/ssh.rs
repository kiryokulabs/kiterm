//! Foreground SSH identity, derived from process argv, never prompt text or SSH secrets.
use std::path::Path;

pub fn destination(pid: u32) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        // Most foreground processes are local shells/jobs. A small stack buffer
        // avoids allocating/reading the 128 KiB argv buffer for all of them.
        let mut path = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: proc_pidpath writes at most the provided buffer length.
        let count =
            unsafe { libc::proc_pidpath(pid as i32, path.as_mut_ptr().cast(), path.len() as u32) };
        if count > 0 {
            use std::os::unix::ffi::OsStrExt;
            if let Ok(path) = std::ffi::CStr::from_bytes_until_nul(&path) {
                if Path::new(std::ffi::OsStr::from_bytes(path.to_bytes())).file_name()
                    != Some(std::ffi::OsStr::new("ssh"))
                {
                    return None;
                }
            }
        }
        // If inspection is denied, retain the previous argv-based fallback.
    }
    parse(&arguments(pid)?)
}
fn parse(args: &[String]) -> Option<String> {
    if Path::new(args.first()?).file_name()?.to_str()? != "ssh" {
        return None;
    }
    let mut user = None;
    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            i += 1;
            break;
        }
        if !arg.starts_with('-') {
            break;
        }
        if arg == "-l" {
            i += 1;
            user = args.get(i).cloned();
        } else if let Some(value) = arg.strip_prefix("-l").filter(|s| !s.is_empty()) {
            user = Some(value.to_owned());
        } else if arg == "-o" {
            i += 1;
            if let Some(value) = args.get(i).and_then(|v| v.strip_prefix("User=")) {
                user = Some(value.into());
            }
        } else if let Some(value) = arg.strip_prefix("-oUser=") {
            user = Some(value.into());
        } else if [
            "-B", "-b", "-c", "-D", "-E", "-e", "-F", "-I", "-i", "-J", "-L", "-m", "-O", "-P",
            "-p", "-Q", "-R", "-S", "-W", "-w",
        ]
        .contains(&arg.as_str())
        {
            i += 1;
        }
        i += 1;
    }
    let host = args.get(i)?;
    if host.is_empty() || host.starts_with('-') {
        return None;
    }
    let label = if host.contains('@') {
        host.clone()
    } else if let Some(user) = user {
        format!("{user}@{host}")
    } else {
        host.clone()
    };
    Some(
        label
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect(),
    )
}
#[cfg(target_os = "linux")]
fn arguments(pid: u32) -> Option<Vec<String>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(format!("/proc/{pid}/cmdline"))
        .ok()?
        .take(128 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(
        bytes
            .split(|b| *b == 0)
            .filter(|s| !s.is_empty())
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .collect(),
    )
}
#[cfg(target_os = "macos")]
fn arguments(pid: u32) -> Option<Vec<String>> {
    let pid = i32::try_from(pid).ok()?;
    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut bytes = vec![0u8; 128 * 1024];
    let mut size = bytes.len();
    // SAFETY: sysctl receives a valid MIB and writable, bounded output buffer.
    if unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            3,
            bytes.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    } != 0
    {
        return None;
    }
    bytes.truncate(size);
    if bytes.len() < 4 {
        return None;
    }
    let count = i32::from_ne_bytes(bytes[..4].try_into().ok()?);
    if !(1..=4096).contains(&count) {
        return None;
    }
    // Skip executable path plus its padding, then read argc argv entries only (not environment).
    let mut offset = 4 + bytes[4..].iter().position(|b| *b == 0)? + 1;
    while bytes.get(offset) == Some(&0) {
        offset += 1;
    }
    let mut args = Vec::new();
    for _ in 0..count {
        let end = offset + bytes.get(offset..)?.iter().position(|b| *b == 0)?;
        args.push(String::from_utf8_lossy(&bytes[offset..end]).into_owned());
        offset = end + 1;
    }
    Some(args)
}
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn arguments(_: u32) -> Option<Vec<String>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ssh(args: &[&str]) -> Option<String> {
        parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }
    #[test]
    fn identifies_ssh_destinations_and_skips_option_arguments() {
        assert_eq!(
            ssh(&["/usr/bin/ssh", "root@192.0.2.1"]),
            Some("root@192.0.2.1".into())
        );
        assert_eq!(
            ssh(&[
                "ssh",
                "-i",
                "/tmp/key",
                "-p",
                "2222",
                "-l",
                "root",
                "192.0.2.1"
            ]),
            Some("root@192.0.2.1".into())
        );
        assert_eq!(
            ssh(&["ssh", "-Jjump", "-o", "User=alice", "server", "pwd"]),
            Some("alice@server".into())
        );
        assert_eq!(
            ssh(&["ssh", "-lroot", "--", "[::1]"]),
            Some("root@[::1]".into())
        );
        assert_eq!(ssh(&["ssh", "my-alias"]), Some("my-alias".into()));
        assert!(ssh(&["bash", "ssh", "root@server"]).is_none());
        assert!(ssh(&["ssh", "-i", "key"]).is_none());
    }
    #[test]
    fn reads_own_argv_without_reading_environment() {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        assert!(arguments(std::process::id()).is_some_and(|args| !args.is_empty()));
    }
}
