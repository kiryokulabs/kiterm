use anyhow::{bail, Result};
use egui::{Key, Modifiers};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    #[serde(alias = "openSettings")]
    OpenSettings,
    #[serde(alias = "toggleAiUsage")]
    ToggleAiUsage,
    #[serde(alias = "toggleGitPanel", alias = "toggleGit", alias = "toggle_git")]
    ToggleGitPanel,
    #[serde(alias = "reloadConfiguration")]
    ReloadConfiguration,
    #[serde(alias = "newWindow")]
    NewWindow,
    #[serde(alias = "closeWindow")]
    CloseWindow,
    #[serde(alias = "toggleFullScreen")]
    ToggleFullscreen,
    #[serde(alias = "quitApplication")]
    Quit,
    #[serde(alias = "editWorkspaceDescription")]
    EditWorkspaceDescription,
    #[serde(alias = "selectSurface")]
    SelectTab(u8),
    #[serde(alias = "splitRight")]
    SplitRight,
    #[serde(alias = "splitDown")]
    SplitDown,
    #[serde(alias = "focusLeft")]
    FocusLeft,
    #[serde(alias = "focusRight")]
    FocusRight,
    #[serde(alias = "focusUp")]
    FocusUp,
    #[serde(alias = "focusDown")]
    FocusDown,
    #[serde(alias = "resizePaneLeft")]
    ResizePaneLeft,
    #[serde(alias = "resizePaneRight")]
    ResizePaneRight,
    #[serde(alias = "resizePaneUp")]
    ResizePaneUp,
    #[serde(alias = "resizePaneDown")]
    ResizePaneDown,
    #[serde(alias = "equalizeSplits")]
    EqualizeSplits,
    #[serde(alias = "toggleSplitZoom")]
    ToggleSplitZoom,
    #[serde(alias = "flashFocusedPane")]
    FlashFocusedPane,
    #[serde(alias = "closePane")]
    ClosePane,
    #[serde(alias = "reopenLastClosed")]
    ReopenLastClosed,
    NewWorkspace,
    CloseWorkspace,
    RenameWorkspace,
    ToggleSidebar,
    SelectWorkspace(u8),
    NextWorkspace,
    PreviousWorkspace,
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
    Copy,
    Paste,
    ClearScrollback,
    IncreaseFont,
    DecreaseFont,
    ResetFont,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub shortcut: String,
    pub action: Action,
}
#[derive(Debug, Clone)]
struct Shortcut {
    key: Key,
    cmd: bool,
    ctrl: bool,
    shift: bool,
    alt: bool,
    action: Action,
}
#[derive(Debug, Clone)]
pub struct Dispatcher {
    shortcuts: Vec<Shortcut>,
}
impl Dispatcher {
    pub fn new(bindings: &[Binding]) -> Result<Self> {
        let mut shortcuts = Vec::new();
        for binding in bindings {
            let mut shortcut = Shortcut {
                key: Key::N,
                cmd: false,
                ctrl: false,
                shift: false,
                alt: false,
                action: binding.action,
            };
            let mut key = None;
            for part in binding.shortcut.split('+') {
                match part {
                    "Cmd" => shortcut.cmd = true,
                    "Ctrl" => shortcut.ctrl = true,
                    "Shift" => shortcut.shift = true,
                    "Alt" | "Option" => shortcut.alt = true,
                    "Left" => key = Some(Key::ArrowLeft),
                    "Right" => key = Some(Key::ArrowRight),
                    "Up" => key = Some(Key::ArrowUp),
                    "Down" => key = Some(Key::ArrowDown),
                    "[" => key = Some(Key::OpenBracket),
                    "]" => key = Some(Key::CloseBracket),
                    "Plus" => key = Some(Key::Plus),
                    "=" => key = Some(Key::Equals),
                    "-" => key = Some(Key::Minus),
                    other => {
                        key = Key::from_name(other)
                            .or_else(|| Key::from_name(&other.to_ascii_uppercase()));
                        if key.is_none() {
                            bail!("Unknown shortcut key: {other}");
                        }
                    }
                }
            }
            let Some(key) = key else {
                bail!("Shortcut needs a key: {}", binding.shortcut);
            };
            shortcut.key = key;
            if shortcuts.iter().any(|s: &Shortcut| {
                s.key == key
                    && s.cmd == shortcut.cmd
                    && s.ctrl == shortcut.ctrl
                    && s.shift == shortcut.shift
                    && s.alt == shortcut.alt
            }) {
                bail!("Duplicate shortcut: {}", binding.shortcut);
            }
            shortcuts.push(shortcut);
        }
        Ok(Self { shortcuts })
    }
    pub fn dispatch(&self, key: Key, m: Modifiers) -> Option<Action> {
        let key = match key {
            Key::OpenCurlyBracket if m.shift => Key::OpenBracket,
            Key::CloseCurlyBracket if m.shift => Key::CloseBracket,
            other => other,
        };
        self.shortcuts
            .iter()
            .find(|s| {
                s.key == key
                    && s.cmd == m.mac_cmd
                    && s.ctrl == m.ctrl
                    && s.shift == m.shift
                    && s.alt == m.alt
            })
            .map(|s| s.action)
    }
}
pub fn legacy_defaults() -> Vec<Binding> {
    use Action::*;
    let mut bindings: Vec<_> = [
        ("Cmd+N", NewWorkspace),
        ("Cmd+Shift+W", CloseWorkspace),
        ("Cmd+Shift+R", RenameWorkspace),
        ("Cmd+B", ToggleSidebar),
        ("Ctrl+Cmd+]", NextWorkspace),
        ("Ctrl+Cmd+[", PreviousWorkspace),
        ("Cmd+T", NewTab),
        ("Cmd+W", CloseTab),
        ("Cmd+Shift+]", NextTab),
        ("Cmd+Shift+[", PreviousTab),
        ("Ctrl+Tab", NextTab),
        ("Ctrl+Shift+Tab", PreviousTab),
        ("Cmd+C", Copy),
        ("Cmd+V", Paste),
        ("Cmd+K", ClearScrollback),
        ("Cmd+Plus", IncreaseFont),
        ("Cmd+Shift+Plus", IncreaseFont),
        ("Cmd+Shift+=", IncreaseFont),
        ("Cmd+=", IncreaseFont),
        ("Cmd+-", DecreaseFont),
        ("Cmd+0", ResetFont),
    ]
    .into_iter()
    .map(|(s, action)| Binding {
        shortcut: s.into(),
        action,
    })
    .collect();
    for n in 1..=9 {
        bindings.push(Binding {
            shortcut: format!("Cmd+{n}"),
            action: SelectWorkspace(n),
        });
    }
    bindings
}
pub fn defaults() -> Vec<Binding> {
    use Action::*;
    let mut bindings = legacy_defaults();
    bindings.extend(
        [
            ("Cmd+,", OpenSettings),
            ("Cmd+J", ToggleAiUsage),
            ("Cmd+G", ToggleGitPanel),
            ("Cmd+Shift+,", ReloadConfiguration),
            ("Cmd+Shift+N", NewWindow),
            ("Ctrl+Cmd+W", CloseWindow),
            ("Ctrl+Cmd+F", ToggleFullscreen),
            ("Cmd+Q", Quit),
            ("Option+Cmd+E", EditWorkspaceDescription),
            ("Cmd+D", SplitRight),
            ("Cmd+Shift+D", SplitDown),
            ("Ctrl+D", ClosePane),
            ("Cmd+Shift+T", ReopenLastClosed),
            ("Option+Cmd+Left", FocusLeft),
            ("Option+Cmd+Right", FocusRight),
            ("Option+Cmd+Up", FocusUp),
            ("Option+Cmd+Down", FocusDown),
            ("Ctrl+Cmd+Left", ResizePaneLeft),
            ("Ctrl+Cmd+Down", ResizePaneDown),
            ("Ctrl+Cmd+Up", ResizePaneUp),
            ("Ctrl+Cmd+Right", ResizePaneRight),
            // Flash remains separate from the user-requested Ctrl+Cmd+arrow resize bindings.
            ("Cmd+Shift+H", FlashFocusedPane),
            ("Cmd+Shift+Enter", ToggleSplitZoom),
            ("Ctrl+Cmd+Shift+=", EqualizeSplits),
            ("Ctrl+Cmd+Shift+Plus", EqualizeSplits),
        ]
        .into_iter()
        .map(|(s, action)| Binding {
            shortcut: s.into(),
            action,
        }),
    );
    for n in 1..=9 {
        bindings.push(Binding {
            shortcut: format!("Ctrl+{n}"),
            action: SelectTab(n),
        });
    }
    bindings
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dispatch_preserves_control_keys() {
        let d = Dispatcher::new(&defaults()).unwrap();
        assert_eq!(d.dispatch(Key::D, Modifiers::CTRL), Some(Action::ClosePane));
        assert_eq!(
            d.dispatch(
                Key::N,
                Modifiers {
                    mac_cmd: true,
                    command: true,
                    ..Modifiers::NONE
                }
            ),
            Some(Action::NewWorkspace)
        );
        for key in [Key::C, Key::Z] {
            assert_eq!(d.dispatch(key, Modifiers::CTRL), None);
        }
        assert_eq!(d.dispatch(Key::Tab, Modifiers::CTRL), Some(Action::NextTab));
    }
    #[test]
    fn invalid_shortcut() {
        assert!(Dispatcher::new(&[Binding {
            shortcut: "Cmd+Bogus".into(),
            action: Action::Copy
        }])
        .is_err());
    }
}

#[cfg(test)]
mod cmux_tests {
    use super::*;
    #[test]
    fn all_requested_defaults_dispatch_once_and_preserve_shell_controls() {
        let defaults = defaults();
        let d = Dispatcher::new(&defaults).unwrap();
        for binding in &defaults {
            let single = Dispatcher::new(std::slice::from_ref(binding)).unwrap();
            let s = &single.shortcuts[0];
            let modifiers = Modifiers {
                mac_cmd: s.cmd,
                command: s.cmd || s.ctrl,
                ctrl: s.ctrl,
                shift: s.shift,
                alt: s.alt,
            };
            assert_eq!(
                d.dispatch(s.key, modifiers),
                Some(binding.action),
                "{}",
                binding.shortcut
            );
        }
        let cmd = Modifiers {
            mac_cmd: true,
            command: true,
            ..Modifiers::NONE
        };
        assert_eq!(d.dispatch(Key::D, Modifiers::CTRL), Some(Action::ClosePane));
        assert_eq!(
            d.dispatch(Key::T, Modifiers { shift: true, ..cmd }),
            Some(Action::ReopenLastClosed)
        );
        assert_eq!(d.dispatch(Key::T, cmd), Some(Action::NewTab));
        assert_eq!(d.dispatch(Key::D, cmd), Some(Action::SplitRight));
        assert_eq!(
            d.dispatch(Key::D, Modifiers { shift: true, ..cmd }),
            Some(Action::SplitDown)
        );
        for (key, action) in [
            (Key::ArrowLeft, Action::FocusLeft),
            (Key::ArrowRight, Action::FocusRight),
            (Key::ArrowUp, Action::FocusUp),
            (Key::ArrowDown, Action::FocusDown),
        ] {
            assert_eq!(
                d.dispatch(key, Modifiers { alt: true, ..cmd }),
                Some(action)
            );
        }
        for key in [Key::C, Key::Z] {
            assert_eq!(d.dispatch(key, Modifiers::CTRL), None);
        }
        assert_eq!(d.dispatch(Key::A, Modifiers::NONE), None);
        for (key, action) in [
            (Key::ArrowLeft, Action::ResizePaneLeft),
            (Key::ArrowRight, Action::ResizePaneRight),
            (Key::ArrowUp, Action::ResizePaneUp),
            (Key::ArrowDown, Action::ResizePaneDown),
        ] {
            assert_eq!(
                d.dispatch(key, Modifiers { ctrl: true, ..cmd }),
                Some(action)
            );
        }
        for key in [Key::H, Key::J, Key::K, Key::L] {
            assert_eq!(
                d.dispatch(
                    key,
                    Modifiers {
                        shift: true,
                        ..Modifiers::CTRL
                    }
                ),
                None
            );
        }
        assert_eq!(
            d.dispatch(Key::H, Modifiers { shift: true, ..cmd }),
            Some(Action::FlashFocusedPane)
        );
        assert_eq!(
            d.dispatch(Key::CloseCurlyBracket, Modifiers { shift: true, ..cmd }),
            Some(Action::NextTab)
        );
    }
    #[test]
    fn custom_bindings_override_defaults_and_duplicates_are_rejected() {
        let binding = Binding {
            shortcut: "Option+Cmd+X".into(),
            action: Action::SplitDown,
        };
        let d = Dispatcher::new(std::slice::from_ref(&binding)).unwrap();
        assert_eq!(
            d.dispatch(
                Key::D,
                Modifiers {
                    mac_cmd: true,
                    command: true,
                    ..Modifiers::NONE
                }
            ),
            None
        );
        assert!(Dispatcher::new(&[binding.clone(), binding]).is_err());
    }
}

#[cfg(test)]
mod ai_tests {
    use super::*;
    #[test]
    fn cmd_j_toggles_ai_without_claiming_normal_or_control_j() {
        let d = Dispatcher::new(&defaults()).unwrap();
        assert_eq!(
            d.dispatch(
                Key::J,
                Modifiers {
                    mac_cmd: true,
                    command: true,
                    ..Modifiers::NONE
                }
            ),
            Some(Action::ToggleAiUsage)
        );
        assert_eq!(d.dispatch(Key::J, Modifiers::NONE), None);
        assert_eq!(d.dispatch(Key::J, Modifiers::CTRL), None);
        let binding = Binding {
            shortcut: "Option+Cmd+J".into(),
            action: Action::ToggleAiUsage,
        };
        let custom = Dispatcher::new(&[binding]).unwrap();
        assert_eq!(
            custom.dispatch(
                Key::J,
                Modifiers {
                    mac_cmd: true,
                    command: true,
                    alt: true,
                    ..Modifiers::NONE
                }
            ),
            Some(Action::ToggleAiUsage)
        );
    }
    #[test]
    fn cmd_g_toggles_git_panel_without_claiming_normal_or_control_g() {
        let d = Dispatcher::new(&defaults()).unwrap();
        assert_eq!(
            d.dispatch(
                Key::G,
                Modifiers {
                    mac_cmd: true,
                    command: true,
                    ..Modifiers::NONE
                }
            ),
            Some(Action::ToggleGitPanel)
        );
        assert_eq!(d.dispatch(Key::G, Modifiers::NONE), None);
        assert_eq!(d.dispatch(Key::G, Modifiers::CTRL), None);
        let binding = Binding {
            shortcut: "Cmd+g".into(),
            action: Action::ToggleGitPanel,
        };
        let lower = Dispatcher::new(&[binding]).unwrap();
        assert_eq!(
            lower.dispatch(
                Key::G,
                Modifiers {
                    mac_cmd: true,
                    command: true,
                    ..Modifiers::NONE
                }
            ),
            Some(Action::ToggleGitPanel)
        );
    }
}
