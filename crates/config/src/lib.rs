use anyhow::{ensure, Context, Result};
use kiterm_keybindings::{Binding, Dispatcher};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Midnight,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub shell: String,
    pub working_directory: PathBuf,
    pub font_family: String,
    pub font_size: f32,
    pub theme: Theme,
    pub sidebar_visible: bool,
    pub keybindings: Vec<Binding>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            shell: kiterm_platform::default_shell(),
            working_directory: kiterm_platform::home(),
            font_family: "Menlo".into(),
            font_size: 14.0,
            theme: Theme::Dark,
            sidebar_visible: true,
            keybindings: kiterm_keybindings::defaults(),
        }
    }
}
impl Config {
    /// Upgrade only the exact old shipped defaults, never user-customized bindings.
    /// Explicit TOML bindings still replace the entire list.
    pub fn upgrade_legacy_defaults(&mut self) {
        let defaults = kiterm_keybindings::defaults();
        let mut previous = defaults.clone();
        previous.retain(|binding| binding.action != kiterm_keybindings::Action::ReopenLastClosed);
        let previous_close_pane = previous.clone();
        previous.retain(|binding| binding.action != kiterm_keybindings::Action::ClosePane);
        let previous_arrows = previous.clone();
        for binding in &mut previous {
            use kiterm_keybindings::Action;
            let shortcut = match binding.action {
                Action::ResizePaneLeft => "Ctrl+Shift+H",
                Action::ResizePaneDown => "Ctrl+Shift+J",
                Action::ResizePaneUp => "Ctrl+Shift+K",
                Action::ResizePaneRight => "Ctrl+Shift+L",
                _ => continue,
            };
            binding.shortcut = shortcut.into();
        }
        if self.keybindings == kiterm_keybindings::legacy_defaults()
            || self.keybindings == previous
            || self.keybindings == previous_arrows
            || self.keybindings == previous_close_pane
        {
            self.keybindings = defaults;
        }
    }
    pub fn load(path: &Path) -> Result<Option<Self>> {
        match fs::read_to_string(path) {
            Ok(text) => {
                let config: Self = toml::from_str(&text).context("Invalid config TOML")?;
                config.validate()?;
                Ok(Some(config))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.font_size.is_finite() && (8.0..=48.0).contains(&self.font_size),
            "font_size must be between 8 and 48"
        );
        ensure!(!self.shell.trim().is_empty(), "Shell cannot be empty");
        ensure!(
            self.working_directory.is_absolute(),
            "working_directory must be absolute"
        );
        Dispatcher::new(&self.keybindings)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toml_round_trip_and_validation() {
        let config = Config::default();
        let text = toml::to_string_pretty(&config).unwrap();
        let restored: Config = toml::from_str(&text).unwrap();
        restored.validate().unwrap();
        assert_eq!(config.keybindings.len(), restored.keybindings.len());
        let mut invalid = restored;
        invalid.font_size = f32::NAN;
        assert!(invalid.validate().is_err());
    }
}

#[cfg(test)]
mod migration_tests {
    use super::*;
    #[test]
    fn upgrade_only_exact_legacy_defaults() {
        let mut c = Config {
            keybindings: kiterm_keybindings::legacy_defaults(),
            ..Config::default()
        };
        c.upgrade_legacy_defaults();
        assert_eq!(c.keybindings, kiterm_keybindings::defaults());
        let mut previous = kiterm_keybindings::defaults();
        previous.retain(|binding| binding.action != kiterm_keybindings::Action::ReopenLastClosed);
        c.keybindings = previous.clone();
        c.upgrade_legacy_defaults();
        assert_eq!(c.keybindings, kiterm_keybindings::defaults());
        previous.retain(|binding| binding.action != kiterm_keybindings::Action::ClosePane);
        c.keybindings = previous.clone();
        c.upgrade_legacy_defaults();
        assert_eq!(c.keybindings, kiterm_keybindings::defaults());
        for binding in &mut previous {
            use kiterm_keybindings::Action;
            binding.shortcut = match binding.action {
                Action::ResizePaneLeft => "Ctrl+Shift+H".into(),
                Action::ResizePaneDown => "Ctrl+Shift+J".into(),
                Action::ResizePaneUp => "Ctrl+Shift+K".into(),
                Action::ResizePaneRight => "Ctrl+Shift+L".into(),
                _ => binding.shortcut.clone(),
            };
        }
        c.keybindings = previous.clone();
        c.upgrade_legacy_defaults();
        assert_eq!(c.keybindings, kiterm_keybindings::defaults());
        previous[0].shortcut = "Option+Cmd+Comma".into();
        c.keybindings = previous.clone();
        c.upgrade_legacy_defaults();
        assert_eq!(c.keybindings, previous);
        c.keybindings = kiterm_keybindings::defaults();
        c.keybindings.pop();
        let custom = c.keybindings.clone();
        c.upgrade_legacy_defaults();
        assert_eq!(c.keybindings, custom);
    }
}

#[cfg(test)]
mod action_id_tests {
    use super::*;
    #[test]
    fn cmux_style_action_ids_and_option_modifier_are_accepted() {
        let config:Config=toml::from_str("[[keybindings]]\nshortcut='Cmd+D'\naction='splitRight'\n[[keybindings]]\nshortcut='Option+Cmd+Left'\naction='focusLeft'\n[[keybindings]]\nshortcut='Ctrl+Cmd+Left'\naction='resizePaneLeft'").unwrap();
        config.validate().unwrap();
        assert_eq!(
            config.keybindings[0].action,
            kiterm_keybindings::Action::SplitRight
        );
    }
}
