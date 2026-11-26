//! Real PTY integration tests, not mocked shell output. Run explicitly: cargo test -p kiterm-terminal --test pty -- --ignored
use kiterm_terminal::{Mode, Session};
use std::{
    path::Path,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
fn shell() -> Session {
    Session::spawn(
        if cfg!(target_os = "macos") {
            "/bin/zsh"
        } else {
            "/bin/sh"
        },
        Path::new("/tmp"),
        Arc::new(|| {}),
    )
    .unwrap()
}
fn text(session: &Session) -> String {
    session
        .snapshot()
        .unwrap()
        .cells
        .iter()
        .map(|c| c.text.as_str())
        .collect()
}
fn until(session: &mut Session, mut condition: impl FnMut(&Session) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        session.poll().unwrap();
        if condition(session) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "PTY timeout; screen: {}",
            text(session)
        );
        thread::sleep(Duration::from_millis(30));
    }
}
#[test]
#[ignore = "requires permission to spawn a real PTY"]
fn shell_commands_resize_and_independent_sessions() {
    let mut a = shell();
    let mut b = shell();
    a.resize(100, 32).unwrap();
    a.write(b"printf '\\033[32mPTY_%s\\033[0m\\n' OK; pwd; stty size\r")
        .unwrap();
    until(&mut a, |s| {
        text(s).contains("PTY_OK") && text(s).contains("32 100")
    });
    b.write(b"printf 'SECOND_%s\\n' SESSION\r").unwrap();
    until(&mut b, |s| text(s).contains("SECOND_SESSION"));
    a.write(b"sleep 0.2; printf 'INACTIVE_%s\\n' ALIVE\r")
        .unwrap();
    // No polling the inactive terminal while its reader parses output.
    thread::sleep(Duration::from_millis(500));
    assert!(text(&a).contains("INACTIVE_ALIVE"));
    a.write(b"exit\r").unwrap();
    until(&mut a, |s| s.exited.is_some());
    assert!(b.exited.is_none());
}
#[test]
#[ignore = "requires installed vim and permission to spawn a real PTY"]
fn interactive_vim_accepts_input_and_restores_primary_screen() {
    let mut s = shell();
    s.write(b"vim -Nu NONE -n -i NONE\r").unwrap();
    until(&mut s, |s| s.mode().unwrap().contains(Mode::ALT_SCREEN));
    s.write(b"iKITERM_VIM_INPUT\x1b").unwrap();
    until(&mut s, |s| text(s).contains("KITERM_VIM_INPUT"));
    s.resize(110, 35).unwrap();
    s.write(b":qa!\r").unwrap();
    until(&mut s, |s| !s.mode().unwrap().contains(Mode::ALT_SCREEN));
    s.write(b"printf 'VIM_%s\\n' RETURNED\r").unwrap();
    until(&mut s, |s| text(s).contains("VIM_RETURNED"));
}
#[cfg(target_os = "macos")]
#[test]
#[ignore = "requires macOS top and permission to spawn a real PTY"]
fn interactive_top_can_be_interrupted() {
    let mut s = shell();
    s.write(b"top\r").unwrap();
    until(&mut s, |s| text(s).contains("Processes:"));
    s.write(&[3]).unwrap();
    s.write(b"printf 'TOP_%s\\n' RETURNED\r").unwrap();
    until(&mut s, |s| text(s).contains("TOP_RETURNED"));
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "requires the user's Oh My Zsh and Powerlevel10k configuration"]
fn existing_oh_my_zsh_and_powerlevel10k_load_in_a_real_pty() {
    let mut s = shell();
    s.resize(160, 40).unwrap();
    s.write(b"printf '\\nKITERM_P10K_%s_OMZ_%s\\n' ${+functions[p10k]} ${+functions[omz]}\r")
        .unwrap();
    until(&mut s, |s| text(s).contains("KITERM_P10K_1_OMZ_1"));
    s.write("printf '\\nNERD_%s_END\\n' '\u{f179}\u{f115}\u{e0a0}'\r".as_bytes())
        .unwrap();
    until(&mut s, |s| {
        text(s).contains("NERD_\u{f179}\u{f115}\u{e0a0}_END")
    });
}
