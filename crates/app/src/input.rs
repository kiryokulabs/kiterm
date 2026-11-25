use egui::{Key, Modifiers};
use kiterm_terminal::Mode;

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
