use anyhow::{ensure, Context, Result};
use kiterm_keybindings::{Binding, Dispatcher};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

mod theme;
pub use theme::{custom_themes, load_theme, Color, Theme, ThemeColors};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    #[default]
    Compact,
    Comfortable,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorShape {
    #[default]
    Block,
    Beam,
    Underline,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub shell: String,
    pub working_directory: PathBuf,
    pub font_family: String,
    pub font_size: f32,
    pub background_opacity: f32,
    pub theme: Theme,
    pub sidebar_visible: bool,
    pub keybindings: Vec<Binding>,
    pub custom_theme: String,
    pub colors: Option<ThemeColors>,
    pub line_spacing: f32,
    pub character_spacing: f32,
    pub ui_font_family: String,
    pub ui_font_size: f32,
    pub sidebar_width: f32,
    pub sidebar_font_size: f32,
    pub header_font_size: f32,
    pub density: Density,
    pub terminal_padding: f32,
    pub divider_width: f32,
    pub full_paths: bool,
    pub cursor_shape: CursorShape,
    pub cursor_blink: bool,
    pub scrollback_lines: usize,
    pub scroll_speed: f32,
    pub scrollbar_visible: bool,
    pub pane_resize_step: f32,
    pub confirm_workspace_close: bool,
    pub confirm_quit: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            shell: kiterm_platform::default_shell(),
            working_directory: kiterm_platform::home(),
            font_family: "IosevkaTerm NF".into(),
            font_size: 14.0,
            background_opacity: 1.0,
            theme: Theme::Dark,
            sidebar_visible: true,
            keybindings: kiterm_keybindings::defaults(),
            custom_theme: "example.toml".into(),
            colors: None,
            line_spacing: 0.0,
            character_spacing: 0.0,
            ui_font_family: String::new(),
            ui_font_size: 14.0,
            sidebar_width: 210.0,
            sidebar_font_size: 14.0,
            header_font_size: 12.0,
            density: Density::Compact,
            terminal_padding: 8.0,
            divider_width: 6.0,
            full_paths: false,
            cursor_shape: CursorShape::Block,
            cursor_blink: false,
            scrollback_lines: 10_000,
            scroll_speed: 1.0,
            scrollbar_visible: true,
            pane_resize_step: 20.0,
            confirm_workspace_close: true,
            confirm_quit: true,
        }
    }
}
impl Config {
    pub fn header_height(&self) -> f32 {
        let padding = if self.density == Density::Compact {
            14.0
        } else {
            22.0
        };
        (self.header_font_size + padding).max(self.ui_font_size + padding - 2.0)
    }
    pub fn theme_colors(&self, config_dir: &Path, system_dark: bool) -> Result<ThemeColors> {
        if let Some(colors) = &self.colors {
            return Ok(colors.clone());
        }
        if self.theme == Theme::Custom {
            load_theme(&config_dir.join("themes"), &self.custom_theme)
        } else {
            Ok(self.theme.colors(system_dark))
        }
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        write_atomic(path, &toml::to_string_pretty(self)?)
    }
    /// Upgrade only the exact old shipped defaults, never user-customized bindings.
    /// Explicit TOML bindings still replace the entire list.
    pub fn upgrade_legacy_defaults(&mut self) {
        // macOS tables saved before Linux support are frozen in state and can
        // never dispatch there (⌘ is not delivered to apps on Linux): adopt the
        // Linux defaults, but only when the list is still byte-for-byte a
        // shipped macOS default set, never a customized one.
        if cfg!(target_os = "linux")
            && (self.keybindings == kiterm_keybindings::macos_defaults()
                || self.keybindings == kiterm_keybindings::legacy_defaults())
        {
            self.keybindings = kiterm_keybindings::linux_defaults();
            return;
        }
        let defaults = kiterm_keybindings::defaults();
        let mut before_find = defaults.clone();
        before_find.retain(|binding| binding.action != kiterm_keybindings::Action::Find);
        let mut before_git = before_find.clone();
        before_git.retain(|binding| binding.action != kiterm_keybindings::Action::ToggleGitPanel);
        let mut before_ai = before_git.clone();
        before_ai.retain(|binding| binding.action != kiterm_keybindings::Action::ToggleAiUsage);
        let mut previous = before_ai.clone();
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
            || self.keybindings == before_ai
            || self.keybindings == before_git
            || self.keybindings == before_find
        {
            self.keybindings = defaults;
        }
    }
    /// Create portable user-editable settings once, preserving an old explicit
    /// configuration and saved preferences. Never copy private shell dotfiles.
    pub fn initialize(directory: &Path, legacy: Option<&Path>, mut fallback: Self) -> Result<Self> {
        let path = directory.join("config.toml");
        let existing = Self::load(&path)?;
        fs::create_dir_all(directory).context("Create Kiterm configuration directory")?;
        if existing.is_none() {
            let legacy = legacy.filter(|old| *old != path && old.is_file());
            let text = if let Some(old) = legacy {
                // Validate before migration; retain comments and never remove the original.
                Self::load(old)?;
                fs::read_to_string(old)?
            } else {
                // Menlo was the old shipped default, not a Nerd Font. Explicit TOML
                // choices (including Menlo) and all other saved fonts stay untouched.
                if fallback.font_family == "Menlo" {
                    fallback.font_family = Self::default().font_family;
                }
                let mut value = toml::Value::try_from(&fallback)?;
                if let Some(table) = value.as_table_mut() {
                    // Do not freeze transient font-size/sidebar choices in TOML.
                    // Omitted settings continue to restore from saved preferences.
                    table.retain(|key, _| key == "font_family");
                }
                format!("# Kiterm preferences. Omitted fields retain saved preferences/defaults.\n# Shell additions: zshrc. Prompt preset: p10k.zsh.\n# font_size = 14.0\n# theme = \"dark\"\n# sidebar_visible = true\n# shell = \"/bin/zsh\"\n{}", toml::to_string_pretty(&value)?)
            };
            write_if_missing(&path, &text)?;
        }
        let themes = directory.join("themes");
        fs::create_dir_all(&themes)?;
        write_if_missing(
            &themes.join("example.toml"),
            &toml::to_string_pretty(&ThemeColors::default())?,
        )?;
        let shell = directory.join("zsh");
        fs::create_dir_all(&shell)?;
        for (name, text) in [
            (".zshenv", include_str!("../../../assets/shell/.zshenv")),
            (".zprofile", include_str!("../../../assets/shell/.zprofile")),
            (".zshrc", include_str!("../../../assets/shell/.zshrc")),
            (".zlogin", include_str!("../../../assets/shell/.zlogin")),
        ] {
            write_if_missing(&shell.join(name), text)?;
        }
        write_if_missing(
            &directory.join("zshrc"),
            include_str!("../../../assets/shell/zshrc"),
        )?;
        write_if_missing(
            &directory.join("p10k.zsh"),
            include_str!("../../../assets/shell/p10k.zsh"),
        )?;
        write_if_missing(
            &directory.join("setup-shell.sh"),
            include_str!("../../../scripts/setup-shell.sh"),
        )?;
        Self::parse(&fs::read_to_string(&path)?, &fallback)
    }
    /// Explicit TOML fields override saved preferences; omissions retain them.
    pub fn parse(text: &str, fallback: &Self) -> Result<Self> {
        let mut value = toml::Value::try_from(fallback)?;
        let overrides: toml::Table = toml::from_str(text).context("Invalid config TOML")?;
        if overrides.contains_key("theme") && !overrides.contains_key("colors") {
            if let Some(table) = value.as_table_mut() {
                table.remove("colors");
            }
        }
        value
            .as_table_mut()
            .context("Configuration must be a table")?
            .extend(overrides);
        let config: Self = value.try_into().context("Invalid config values")?;
        config.validate()?;
        Ok(config)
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
        for (name, value, min, max) in [
            ("background_opacity", self.background_opacity, 0.0, 1.0),
            ("line_spacing", self.line_spacing, 0.0, 24.0),
            ("character_spacing", self.character_spacing, 0.0, 12.0),
            ("ui_font_size", self.ui_font_size, 8.0, 28.0),
            ("sidebar_width", self.sidebar_width, 150.0, 500.0),
            ("sidebar_font_size", self.sidebar_font_size, 8.0, 28.0),
            ("header_font_size", self.header_font_size, 8.0, 28.0),
            ("terminal_padding", self.terminal_padding, 0.0, 40.0),
            ("divider_width", self.divider_width, 2.0, 16.0),
            ("scroll_speed", self.scroll_speed, 0.1, 10.0),
            ("pane_resize_step", self.pane_resize_step, 1.0, 200.0),
        ] {
            ensure!(
                value.is_finite() && (min..=max).contains(&value),
                "{name} must be between {min} and {max}"
            );
        }
        ensure!(
            self.scrollback_lines <= 1_000_000,
            "scrollback_lines must not exceed 1000000"
        );
        ensure!(
            !self.font_family.trim().is_empty(),
            "Font family cannot be empty"
        );
        Dispatcher::new(&self.keybindings)?;
        Ok(())
    }
}

fn write_atomic(path: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    let parent = path
        .parent()
        .context("Configuration path has no directory")?;
    fs::create_dir_all(parent)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let tmp = parent.join(format!(".kiterm-{}-{stamp}.tmp", std::process::id()));
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result.with_context(|| format!("Save {}", path.display()))
}

fn write_if_missing(path: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(mut file) => file
            .write_all(text.as_bytes())
            .with_context(|| format!("Write {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e).with_context(|| format!("Create {}", path.display())),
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
        previous.retain(|binding| binding.action != kiterm_keybindings::Action::Find);
        c.keybindings = previous.clone();
        c.upgrade_legacy_defaults();
        assert_eq!(c.keybindings, kiterm_keybindings::defaults());
        previous.retain(|binding| binding.action != kiterm_keybindings::Action::ToggleGitPanel);
        c.keybindings = previous.clone();
        c.upgrade_legacy_defaults();
        assert_eq!(c.keybindings, kiterm_keybindings::defaults());
        previous.retain(|binding| binding.action != kiterm_keybindings::Action::ToggleAiUsage);
        c.keybindings = previous.clone();
        c.upgrade_legacy_defaults();
        assert_eq!(c.keybindings, kiterm_keybindings::defaults());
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
    #[cfg(target_os = "linux")]
    #[test]
    fn frozen_macos_default_tables_become_linux_defaults() {
        for frozen in [
            kiterm_keybindings::macos_defaults(),
            kiterm_keybindings::legacy_defaults(),
        ] {
            let mut c = Config {
                keybindings: frozen,
                ..Config::default()
            };
            c.upgrade_legacy_defaults();
            assert_eq!(c.keybindings, kiterm_keybindings::linux_defaults());
        }
        // Even one customized entry keeps the whole user table untouched.
        let mut custom = kiterm_keybindings::macos_defaults();
        custom[0].shortcut = "Cmd+Shift+Space".into();
        let mut c = Config {
            keybindings: custom.clone(),
            ..Config::default()
        };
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

#[cfg(test)]
mod initialization_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn directory() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "kiterm-config-{}-{}-{id}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn first_launch_seeds_saved_preferences_without_freezing_default_shortcuts() {
        let dir = directory();
        let saved = Config {
            font_family: "Menlo".into(),
            font_size: 11.0,
            sidebar_visible: false,
            ..Config::default()
        };
        let config = Config::initialize(&dir, None, saved.clone()).unwrap();
        assert_eq!(config.font_size, 11.0);
        assert!(!config.sidebar_visible);
        assert_eq!(config.font_family, "IosevkaTerm NF");
        assert!(!fs::read_to_string(dir.join("config.toml"))
            .unwrap()
            .contains("[[keybindings]]"));
        assert!(dir.join("zsh/.zshenv").is_file());
        fs::write(dir.join("zshrc"), "# custom settings").unwrap();
        fs::write(dir.join("p10k.zsh"), "# custom prompt").unwrap();
        let mut changed = saved;
        changed.font_size = 17.0;
        changed.sidebar_visible = true;
        let reloaded = Config::initialize(&dir, None, changed).unwrap();
        assert_eq!(reloaded.font_size, 17.0);
        assert!(reloaded.sidebar_visible);
        assert_eq!(
            fs::read_to_string(dir.join("zshrc")).unwrap(),
            "# custom settings"
        );
        assert_eq!(
            fs::read_to_string(dir.join("p10k.zsh")).unwrap(),
            "# custom prompt"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn legacy_config_is_copied_verbatim_and_explicit_choices_are_preserved() {
        let dir = directory();
        let old = dir.join("old.toml");
        let source = "# User choices\nfont_family = 'Menlo'\nfont_size = 19\nkeybindings = []\n";
        fs::write(&old, source).unwrap();
        let target = dir.join("kiterm");
        let config = Config::initialize(&target, Some(&old), Config::default()).unwrap();
        assert_eq!(config.font_family, "Menlo");
        assert!(config.keybindings.is_empty());
        assert_eq!(
            fs::read_to_string(target.join("config.toml")).unwrap(),
            source
        );
        assert_eq!(fs::read_to_string(&old).unwrap(), source);
        fs::write(&old, "bad toml!\n").unwrap();
        assert!(Config::initialize(&target, Some(&old), Config::default()).is_ok());
        assert!(Config::initialize(&dir.join("other"), Some(&old), Config::default()).is_err());
        assert!(!dir.join("other/config.toml").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    fn zsh(home: &Path, config: &Path, script: &str) -> std::process::Output {
        std::process::Command::new("/bin/zsh")
            .args(["-l", "-i", "-c", script])
            .env_clear()
            .env("HOME", home)
            .env("PATH", "/usr/bin:/bin")
            .env("TERM", "xterm-256color")
            .env("KITERM_CONFIG_DIR", config)
            .env("KITERM_USER_ZDOTDIR", home.join("personal"))
            .env("ZDOTDIR", config.join("zsh"))
            .output()
            .unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn zsh_preserves_startup_order_custom_zdotdir_logout_and_kiterm_overrides() {
        if !Path::new("/bin/zsh").is_file() {
            return;
        }
        let dir = directory();
        let config = dir.join("kiterm");
        Config::initialize(&config, None, Config::default()).unwrap();
        fs::create_dir(dir.join("personal")).unwrap();
        fs::create_dir(dir.join("redirected")).unwrap();
        fs::write(
            dir.join("personal/.zshenv"),
            "typeset -ga stages=(env)\nZDOTDIR=$HOME/redirected\n",
        )
        .unwrap();
        for (file, stage) in [
            (".zprofile", "profile"),
            (".zshrc", "rc"),
            (".zlogin", "login"),
        ] {
            fs::write(
                dir.join("redirected").join(file),
                format!("stages+=({stage})\n"),
            )
            .unwrap();
        }
        fs::write(
            dir.join("redirected/.zlogout"),
            "print -r -- PERSONAL_LOGOUT\n",
        )
        .unwrap();
        fs::write(
            config.join("zshrc"),
            "stages+=(kiterm)\nKITERM_SETTING=custom\n",
        )
        .unwrap();
        let out = zsh(
            &dir,
            &config,
            "print -r -- \"STAGES=${(j:,:)stages};SETTING=$KITERM_SETTING;ZDOTDIR=$ZDOTDIR\"",
        );
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            text.contains("STAGES=env,profile,rc,kiterm,login;SETTING=custom"),
            "{text}"
        );
        assert!(
            text.contains(&format!("ZDOTDIR={}/redirected", dir.display())),
            "{text}"
        );
        assert!(text.contains("PERSONAL_LOGOUT"), "{text}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn portable_prompt_loads_optional_libraries_but_preserves_existing_p10k() {
        if !Path::new("/bin/zsh").is_file() {
            return;
        }
        let dir = directory();
        let config = dir.join("kiterm");
        Config::initialize(&config, None, Config::default()).unwrap();
        let omz = config.join("shell/oh-my-zsh");
        let theme = config.join("shell/powerlevel10k");
        fs::create_dir_all(&omz).unwrap();
        fs::create_dir_all(&theme).unwrap();
        fs::write(
            omz.join("oh-my-zsh.sh"),
            "function omz() { :; }\nOMZ_LOADED=1\n",
        )
        .unwrap();
        fs::write(
            theme.join("powerlevel10k.zsh-theme"),
            "function p10k() { :; }\nP10K_LOADED=1\n",
        )
        .unwrap();
        let script = "print -r -- \"STACK=$OMZ_LOADED,$P10K_LOADED;MODE=$POWERLEVEL9K_MODE;PRESET=$POWERLEVEL9K_CONFIG_FILE\"";
        let out = zsh(&dir, &config, script);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("STACK=1,1;MODE=nerdfont-complete"), "{text}");
        assert!(
            text.contains(&format!("PRESET={}/p10k.zsh", config.display())),
            "{text}"
        );
        fs::create_dir(dir.join("personal")).unwrap();
        fs::write(
            dir.join("personal/.zshrc"),
            "function omz() { :; }\nfunction p10k() { :; }\nPOWERLEVEL9K_MODE=personal\n",
        )
        .unwrap();
        let out = zsh(&dir, &config, script);
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("STACK=,;MODE=personal"), "{text}");
        fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;
    #[test]
    fn old_configuration_remains_valid_and_new_options_roundtrip() {
        let old = Config::parse("font_size=16\ntheme='midnight'", &Config::default()).unwrap();
        assert_eq!(old.theme, Theme::Midnight);
        assert!(old.confirm_workspace_close);
        assert!(old.confirm_quit);
        let disabled = Config::parse("confirm_quit=false", &old).unwrap();
        assert!(!disabled.confirm_quit);
        assert_eq!(old.header_height(), 26.0);
        let config = Config {
            theme: Theme::Kanagawa,
            ui_font_family: "Arial".into(),
            line_spacing: 4.0,
            character_spacing: 1.5,
            full_paths: true,
            cursor_shape: CursorShape::Underline,
            cursor_blink: true,
            scrollback_lines: 20_000,
            density: Density::Comfortable,
            colors: Some(Theme::Kanagawa.colors(true)),
            ..old
        };
        let restored: Config = toml::from_str(&toml::to_string_pretty(&config).unwrap()).unwrap();
        assert_eq!(config, restored);
        restored.validate().unwrap();
        let selected = Config::parse("theme='light'", &config).unwrap();
        assert!(
            selected.colors.is_none(),
            "Selecting a theme without a colors table must clear old overrides"
        );
    }
    #[test]
    fn invalid_settings_and_conflicting_shortcuts_are_rejected() {
        for text in [
            "font_size=0",
            "line_spacing=-1",
            "character_spacing=99",
            "sidebar_width=1",
            "divider_width=0",
            "scroll_speed=0",
            "scrollback_lines=1000001",
            "pane_resize_step=0",
        ] {
            assert!(Config::parse(text, &Config::default()).is_err(), "{text}");
        }
        let mut config = Config::default();
        config.keybindings.push(config.keybindings[0].clone());
        assert!(config.validate().is_err());
        config.keybindings.pop();
        config.line_spacing = f32::NAN;
        assert!(config.validate().is_err());
    }
    #[test]
    fn atomic_save_keeps_the_previous_file_on_invalid_configuration() {
        let directory =
            std::env::temp_dir().join(format!("kiterm-atomic-settings-{}", std::process::id()));
        let path = directory.join("config.toml");
        let mut config = Config::default();
        config.save(&path).unwrap();
        let before = fs::read_to_string(&path).unwrap();
        config.sidebar_width = 1.0;
        assert!(config.save(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
        fs::remove_dir_all(directory).unwrap();
    }
}

#[cfg(test)]
mod opacity_tests {
    use super::*;
    #[test]
    fn opacity_is_backward_compatible_roundtrips_and_rejects_invalid_values() {
        assert_eq!(
            Config::parse("theme='dark'", &Config::default())
                .unwrap()
                .background_opacity,
            1.0
        );
        for opacity in [0.0, 0.65, 1.0] {
            let config = Config {
                background_opacity: opacity,
                ..Config::default()
            };
            let restored: Config =
                toml::from_str(&toml::to_string_pretty(&config).unwrap()).unwrap();
            assert_eq!(restored.background_opacity, opacity);
            restored.validate().unwrap();
        }
        for value in ["-0.01", "1.01", "nan", "inf"] {
            assert!(
                Config::parse(&format!("background_opacity={value}"), &Config::default()).is_err()
            );
        }
    }
}

#[cfg(test)]
mod scrollbar_tests {
    use super::*;
    #[test]
    fn scrollbar_defaults_on_and_false_survives_toml() {
        let old: Config = toml::from_str("").unwrap();
        assert!(old.scrollbar_visible);
        let config: Config = toml::from_str("scrollbar_visible = false").unwrap();
        assert!(!config.scrollbar_visible);
        assert!(
            !toml::from_str::<Config>(&toml::to_string(&config).unwrap())
                .unwrap()
                .scrollbar_visible
        );
    }
}
