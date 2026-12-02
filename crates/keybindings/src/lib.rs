use anyhow::{bail, Result};
use egui::{Key, Modifiers};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    #[serde(alias = "openSettings")]
    OpenSettings,
    #[serde(alias = "findInPane")]
    Find,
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
/// Describe only active bindings; an unbound action has no shortcut suffix.
pub fn action_hint(bindings: &[Binding], actions: &[Action], label: &str) -> String {
    let shortcuts = bindings
        .iter()
        .filter(|binding| actions.contains(&binding.action))
        .map(|binding| binding.shortcut.as_str())
        .collect::<Vec<_>>()
        .join(" / ");
    if shortcuts.is_empty() {
        label.to_owned()
    } else {
        format!("{label} · {shortcuts}")
    }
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
/// Numeric workspace shortcuts enabled by exactly the modifiers currently held.
/// Reuse the dispatcher so hints cannot disagree with custom bindings or tab shortcuts.
pub fn held_workspace_hints(bindings: &[Binding], modifiers: Modifiers) -> Vec<(u8, String)> {
    if !(modifiers.mac_cmd || modifiers.ctrl || modifiers.alt || modifiers.shift) {
        return Vec::new();
    }
    let Ok(dispatcher) = Dispatcher::new(bindings) else {
        return Vec::new();
    };
    [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
    ]
    .into_iter()
    .enumerate()
    .filter_map(|(index, key)| match dispatcher.dispatch(key, modifiers) {
        Some(Action::SelectWorkspace(number @ 1..=9)) => Some((number, (index + 1).to_string())),
        _ => None,
    })
    .collect()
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
            ("Cmd+F", Find),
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

#[cfg(test)]
mod hint_tests {
    use super::*;
    #[test]
    fn hints_use_only_active_bindings_and_update_when_remapped_or_removed() {
        let mut bindings = vec![
            Binding {
                shortcut: "Option+Cmd+b".into(),
                action: Action::ToggleSidebar,
            },
            Binding {
                shortcut: "Ctrl+Alt+B".into(),
                action: Action::ToggleSidebar,
            },
            Binding {
                shortcut: "Cmd+N".into(),
                action: Action::NewWorkspace,
            },
        ];
        let actions = [Action::ToggleSidebar];
        assert_eq!(
            action_hint(&bindings, &actions, "Toggle sidebar"),
            "Toggle sidebar · Option+Cmd+b / Ctrl+Alt+B"
        );
        bindings[0].shortcut = "Ctrl+Cmd+B".into();
        assert_eq!(
            action_hint(&bindings, &actions, "Show sidebar"),
            "Show sidebar · Ctrl+Cmd+B / Ctrl+Alt+B"
        );
        bindings.retain(|b| b.action != Action::ToggleSidebar);
        assert_eq!(
            action_hint(&bindings, &actions, "Toggle sidebar"),
            "Toggle sidebar"
        );
        assert_eq!(
            action_hint(&[], &actions, "Toggle sidebar"),
            "Toggle sidebar"
        );
    }
    #[test]
    fn workspace_hints_can_show_both_position_and_last_workspace_bindings() {
        let bindings = vec![
            Binding {
                shortcut: "Option+Cmd+2".into(),
                action: Action::SelectWorkspace(2),
            },
            Binding {
                shortcut: "Ctrl+9".into(),
                action: Action::SelectWorkspace(9),
            },
            Binding {
                shortcut: "Cmd+1".into(),
                action: Action::SelectWorkspace(1),
            },
        ];
        assert_eq!(
            action_hint(
                &bindings,
                &[Action::SelectWorkspace(2), Action::SelectWorkspace(9)],
                "2 terminals"
            ),
            "2 terminals · Option+Cmd+2 / Ctrl+9"
        );
        assert_eq!(action_hint(&bindings, &[], "2 terminals"), "2 terminals");
    }
}

#[cfg(test)]
mod workspace_hint_tests {
    use super::*;
    #[test]
    fn held_modifiers_match_workspace_dispatch_not_tab_shortcuts() {
        let cmd = Modifiers {
            mac_cmd: true,
            command: true,
            ..Modifiers::NONE
        };
        let expected = (1..=9).map(|n| (n, n.to_string())).collect::<Vec<_>>();
        assert_eq!(held_workspace_hints(&defaults(), cmd), expected);
        for modifiers in [
            Modifiers::NONE,
            Modifiers::ALT,
            Modifiers::CTRL,
            Modifiers { shift: true, ..cmd },
        ] {
            assert!(held_workspace_hints(&defaults(), modifiers).is_empty());
        }
    }
    #[test]
    fn custom_option_and_combined_bindings_show_only_their_real_numeric_keys() {
        let bindings = vec![
            Binding {
                shortcut: "Option+7".into(),
                action: Action::SelectWorkspace(1),
            },
            Binding {
                shortcut: "Option+9".into(),
                action: Action::SelectWorkspace(9),
            },
            Binding {
                shortcut: "Option+2".into(),
                action: Action::SelectTab(2),
            },
            Binding {
                shortcut: "Option+Cmd+3".into(),
                action: Action::SelectWorkspace(3),
            },
        ];
        assert_eq!(
            held_workspace_hints(&bindings, Modifiers::ALT),
            vec![(1, "7".into()), (9, "9".into())]
        );
        assert_eq!(
            held_workspace_hints(
                &bindings,
                Modifiers {
                    alt: true,
                    mac_cmd: true,
                    command: true,
                    ..Modifiers::NONE
                }
            ),
            vec![(3, "3".into())]
        );
        assert!(held_workspace_hints(
            &bindings,
            Modifiers {
                mac_cmd: true,
                command: true,
                ..Modifiers::NONE
            }
        )
        .is_empty());
        assert!(held_workspace_hints(&[], Modifiers::ALT).is_empty());
    }
}

#[cfg(test)]
mod find_tests {
    use super::*;
    #[test]
    fn find_is_configurable_and_does_not_consume_shell_control_f() {
        let cmd = Modifiers {
            mac_cmd: true,
            command: true,
            ..Modifiers::NONE
        };
        let dispatcher = Dispatcher::new(&defaults()).unwrap();
        assert_eq!(dispatcher.dispatch(Key::F, cmd), Some(Action::Find));
        assert_eq!(dispatcher.dispatch(Key::F, Modifiers::CTRL), None);
        let dispatcher = Dispatcher::new(&[Binding {
            shortcut: "Option+F".into(),
            action: Action::Find,
        }])
        .unwrap();
        assert_eq!(
            dispatcher.dispatch(Key::F, Modifiers::ALT),
            Some(Action::Find)
        );
        assert_eq!(dispatcher.dispatch(Key::F, cmd), None);
    }
}
