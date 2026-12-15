use egui::{Key, Modifiers};
use kiterm_terminal::Mode;

/// POSIX shell arguments, not a command: no Enter, expansion or lossy path conversion.
pub fn quote_paths(paths: &[std::path::PathBuf]) -> anyhow::Result<String> {
    let mut result = String::new();
    for path in paths {
        let text = path
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Cannot insert a non-UTF-8 file path"))?;
        anyhow::ensure!(
            !text.chars().any(char::is_control),
            "Cannot insert a file path containing control characters"
        );
        result.push('\'');
        result.push_str(&text.replace('\'', "'\\''"));
        result.push_str("' ");
    }
    Ok(result)
}

impl super::App {
    pub(super) fn dropped_files(&mut self, ctx: &egui::Context) {
        let files = ctx.input_mut(|input| std::mem::take(&mut input.raw.dropped_files));
        if files.is_empty() || self.blocked() {
            return;
        }
        let pos = ctx.input(|input| input.pointer.latest_pos());
        let pane = if let Some(pos) = pos {
            self.geometry().panes.iter().find_map(|(id, rect)| {
                egui::Rect::from_min_size(
                    egui::pos2(rect.x, rect.y),
                    egui::vec2(rect.width, rect.height),
                )
                .contains(pos)
                .then_some(*id)
            })
        } else {
            self.active_pane()
        };
        let Some(pane) = pane else { return };
        let paths: Vec<_> = files.into_iter().filter_map(|file| file.path).collect();
        if paths.is_empty() {
            return;
        }
        let result = (|| -> anyhow::Result<()> {
            let text = quote_paths(&paths)?;
            self.focus_pane(pane);
            if let Some(id) = self.active_terminal() {
                if let Some(search) = self.searches.get_mut(&id) {
                    search.editing = false;
                    search.focus = false;
                    ctx.memory_mut(|m| m.surrender_focus(egui::Id::new(("pane-search-input", id))));
                }
                if let Some(session) = self.sessions.get_mut(&id).filter(|s| s.exited.is_none()) {
                    session.paste(&text)?;
                }
            }
            Ok(())
        })();
        self.report(result);
    }
}

/// X10/SGR wheel-press report for a terminal application that enabled mouse
/// tracking (modes 1000/1002/1003, plus 1006 for SGR). Coordinates are the
/// 1-based cell under the pointer; `up` follows egui's convention that a
/// positive scroll delta reveals content above, i.e. wheel-up (button 64).
pub fn wheel_report(mode: Mode, column: usize, row: usize, up: bool, m: Modifiers) -> Vec<u8> {
    let mut button = if up { 64 } else { 65 };
    if m.shift {
        button += 4;
    }
    if m.alt {
        button += 8;
    }
    if m.ctrl {
        button += 16;
    }
    if mode.contains(Mode::SGR_MOUSE) {
        format!("\x1b[<{button};{column};{row}M").into_bytes()
    } else {
        // Legacy X10: three +32-offset bytes; coordinates saturate at 255.
        vec![
            0x1b,
            b'[',
            b'M',
            (button + 32) as u8,
            (column + 32).min(255) as u8,
            (row + 32).min(255) as u8,
        ]
    }
}

pub fn encode(key: Key, m: Modifiers, mode: Mode) -> Option<Vec<u8>> {
    if m.mac_cmd {
        return None;
    }
    let modifier = 1 + u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.ctrl);
    let arrow = match key {
        Key::ArrowUp => Some('A'),
        Key::ArrowDown => Some('B'),
        Key::ArrowRight => Some('C'),
        Key::ArrowLeft => Some('D'),
        Key::Home => Some('H'),
        Key::End => Some('F'),
        _ => None,
    };
    if let Some(code) = arrow {
        return Some(
            if modifier != 1 {
                format!("\x1b[1;{modifier}{code}")
            } else if mode.contains(Mode::APP_CURSOR) {
                format!("\x1bO{code}")
            } else {
                format!("\x1b[{code}")
            }
            .into_bytes(),
        );
    }
    let tilde = match key {
        Key::Insert => Some(2),
        Key::Delete => Some(3),
        Key::PageUp => Some(5),
        Key::PageDown => Some(6),
        Key::F5 => Some(15),
        Key::F6 => Some(17),
        Key::F7 => Some(18),
        Key::F8 => Some(19),
        Key::F9 => Some(20),
        Key::F10 => Some(21),
        Key::F11 => Some(23),
        Key::F12 => Some(24),
        _ => None,
    };
    if let Some(code) = tilde {
        return Some(
            if modifier == 1 {
                format!("\x1b[{code}~")
            } else {
                format!("\x1b[{code};{modifier}~")
            }
            .into_bytes(),
        );
    }
    let f = match key {
        Key::F1 => Some('P'),
        Key::F2 => Some('Q'),
        Key::F3 => Some('R'),
        Key::F4 => Some('S'),
        _ => None,
    };
    if let Some(code) = f {
        return Some(
            if modifier == 1 {
                format!("\x1bO{code}")
            } else {
                format!("\x1b[1;{modifier}{code}")
            }
            .into_bytes(),
        );
    }
    let mut bytes = match key {
        Key::Enter => vec![b'\r'],
        Key::Backspace => vec![if m.ctrl { 8 } else { 127 }],
        Key::Tab => {
            if m.shift {
                b"\x1b[Z".to_vec()
            } else {
                vec![b'\t']
            }
        }
        Key::Escape => vec![27],
        Key::Space if m.ctrl => vec![0],
        Key::OpenBracket if m.ctrl => vec![27],
        Key::Backslash if m.ctrl => vec![28],
        Key::CloseBracket if m.ctrl => vec![29],
        _ if m.ctrl => {
            let name = key.name();
            if name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic() {
                vec![name.as_bytes()[0].to_ascii_uppercase() & 0x1f]
            } else {
                return None;
            }
        }
        _ => return None,
    };
    if m.alt {
        bytes.insert(0, 27);
    }
    Some(bytes)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_reports_follow_sgr_and_legacy_x10_encodings() {
        let sgr = wheel_report(Mode::SGR_MOUSE, 3, 5, false, Modifiers::NONE);
        assert_eq!(String::from_utf8(sgr).unwrap(), "\x1b[<65;3;5M");
        let ctrl_up = wheel_report(
            Mode::SGR_MOUSE | Mode::MOUSE_REPORT_CLICK,
            1,
            1,
            true,
            Modifiers::CTRL,
        );
        assert_eq!(String::from_utf8(ctrl_up).unwrap(), "\x1b[<80;1;1M");
        let legacy = wheel_report(Mode::MOUSE_REPORT_CLICK, 3, 5, true, Modifiers::NONE);
        assert_eq!(legacy, vec![0x1b, b'[', b'M', 64 + 32, 3 + 32, 5 + 32]);
        let clamped = wheel_report(Mode::MOUSE_REPORT_CLICK, 300, 400, false, Modifiers::NONE);
        assert_eq!(&clamped[3..], &[65 + 32, 255, 255]);
    }

    #[test]
    fn shell_controls_and_application_arrows() {
        for (key, byte) in [(Key::C, 3), (Key::D, 4), (Key::Z, 26)] {
            assert_eq!(
                encode(key, Modifiers::CTRL, Mode::empty()),
                Some(vec![byte])
            );
        }
        assert_eq!(
            encode(Key::ArrowUp, Modifiers::NONE, Mode::APP_CURSOR),
            Some(b"\x1bOA".to_vec())
        );
        assert_eq!(
            encode(Key::ArrowUp, Modifiers::NONE, Mode::empty()),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(encode(Key::A, Modifiers::NONE, Mode::empty()), None);
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;
    #[test]
    fn dropped_paths_roundtrip_through_a_posix_shell_without_expansion() {
        let paths = [
            "/tmp/a b",
            "/tmp/quo'te",
            "/tmp/$HOME;$(printf BAD)",
            "/tmp/café",
            "/tmp/back\\slash",
            "/tmp/{a,b}[x]*?.txt",
        ]
        .map(std::path::PathBuf::from);
        let quoted = quote_paths(&paths).unwrap();
        let output = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("set -- {quoted}; printf '%s\\0' \"$@\""))
            .output()
            .unwrap();
        assert!(output.status.success());
        let expected = paths
            .iter()
            .map(|p| format!("{}\0", p.display()))
            .collect::<String>();
        assert_eq!(output.stdout, expected.as_bytes());
        assert!(!quoted.contains('\n'));
    }
    #[test]
    fn dropped_paths_reject_control_characters_and_non_utf8() {
        for p in ["/tmp/a\nb", "/tmp/a\rb", "/tmp/\x1b[31m"] {
            assert!(quote_paths(&[p.into()]).is_err());
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            assert!(quote_paths(&[std::ffi::OsString::from_vec(vec![b'/', 0xff]).into()]).is_err());
        }
    }
}
