use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{fs, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub [u8; 3]);
impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let [r, g, b] = self.0;
        serializer.serialize_str(&format!("#{r:02x}{g:02x}{b:02x}"))
    }
}
impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let hex = text.strip_prefix('#').unwrap_or(&text);
        if hex.len() != 6 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(serde::de::Error::custom("Expected a #RRGGBB color"));
        }
        let mut rgb = [0; 3];
        for (i, byte) in rgb.iter_mut().enumerate() {
            *byte =
                u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(serde::de::Error::custom)?;
        }
        Ok(Self(rgb))
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    Midnight,
    Kanagawa,
    Catppuccin,
    System,
    Custom,
}
impl Theme {
    pub const PRESETS: [(Self, &'static str); 6] = [
        (Self::Dark, "Kiterm Dark"),
        (Self::Light, "Kiterm Light"),
        (Self::Midnight, "Midnight"),
        (Self::Kanagawa, "Kanagawa"),
        (Self::Catppuccin, "Catppuccin Mocha"),
        (Self::System, "Follow system"),
    ];
    pub fn colors(self, system_dark: bool) -> ThemeColors {
        let mut c = ThemeColors::default();
        let (bg, fg, accent, ansi) = match self {
            Self::Light => (
                0xf7f8fa,
                0x242832,
                0x3268b4,
                [
                    0x343b58, 0xb91c3c, 0x47752b, 0x8f6400, 0x315fba, 0x8246a5, 0x227a87, 0xd4d8e2,
                    0x687187, 0xda3656, 0x5a9138, 0xb07f00, 0x5281db, 0xa363c7, 0x3499a7, 0xffffff,
                ],
            ),
            Self::Kanagawa => (
                0x1f1f28,
                0xdcd7ba,
                0x7e9cd8,
                [
                    0x090618, 0xc34043, 0x76946a, 0xc0a36e, 0x7e9cd8, 0x957fb8, 0x6a9589, 0xc8c093,
                    0x727169, 0xe82424, 0x98bb6c, 0xe6c384, 0x7fb4ca, 0x938aa9, 0x7aa89f, 0xdcd7ba,
                ],
            ),
            Self::Catppuccin => (
                0x1e1e2e,
                0xcdd6f4,
                0xcba6f7,
                [
                    0x45475a, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xbac2de,
                    0x585b70, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xa6adc8,
                ],
            ),
            Self::Midnight => (
                0x0d121d,
                0xd2d7e1,
                0x7ebef9,
                [
                    0x1d1f26, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xcdd2dc,
                    0x5c6370, 0xef7a84, 0xaed58f, 0xefd197, 0x7ebef9, 0xd496e7, 0x77cdd8, 0xf5f5f5,
                ],
            ),
            Self::System => {
                return if system_dark { Self::Dark } else { Self::Light }.colors(system_dark)
            }
            _ => return c,
        };
        c.dark = self != Self::Light;
        c.background = rgb(bg);
        c.foreground = rgb(fg);
        c.accent = rgb(accent);
        c.ansi = ansi.map(rgb);
        if c.dark {
            c.sidebar = rgb(bg);
            c.header = rgb(bg);
            c.active_header = rgb(match self {
                Self::Kanagawa => 0x2a2a37,
                Self::Catppuccin => 0x313244,
                _ => 0x182235,
            });
            c.divider = c.active_header;
            c.muted = rgb(0x9399ac);
            c.selection_background = rgb(0x3b4261);
            c.selection_foreground = c.foreground;
        } else {
            c.sidebar = rgb(0xeef0f5);
            c.header = rgb(0xe8ebf1);
            c.active_header = rgb(0xd7e2f4);
            c.divider = rgb(0xc5cad5);
            c.muted = rgb(0x626b7f);
            c.selection_background = rgb(0xc9dbf7);
            c.selection_foreground = c.foreground;
        }
        c.cursor = c.accent;
        c
    }
}
fn rgb(value: u32) -> Color {
    Color([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThemeColors {
    pub dark: bool,
    pub background: Color,
    pub foreground: Color,
    pub selection_background: Color,
    pub selection_foreground: Color,
    pub cursor: Color,
    pub ansi: [Color; 16],
    pub sidebar: Color,
    pub header: Color,
    pub active_header: Color,
    pub divider: Color,
    pub accent: Color,
    pub muted: Color,
}
impl Default for ThemeColors {
    fn default() -> Self {
        Self {
            dark: true,
            background: rgb(0x12141a),
            foreground: rgb(0xd2d7e1),
            selection_background: rgb(0x38465e),
            selection_foreground: rgb(0xf5f5f5),
            cursor: rgb(0xb4cbed),
            ansi: [
                0x1d1f26, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xcdd2dc,
                0x5c6370, 0xef7a84, 0xaed58f, 0xefd197, 0x7ebef9, 0xd496e7, 0x77cdd8, 0xf5f5f5,
            ]
            .map(rgb),
            sidebar: rgb(0x181a20),
            header: rgb(0x181a1f),
            active_header: rgb(0x23262d),
            divider: rgb(0x363c48),
            accent: rgb(0x668cbe),
            muted: rgb(0x818894),
        }
    }
}
pub fn custom_themes(directory: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    match fs::read_dir(directory) {
        Ok(entries) => {
            for entry in entries {
                let path = entry?.path();
                if path.is_file() && path.extension().is_some_and(|e| e == "toml") {
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        names.push(name.into());
                    }
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    names.sort();
    Ok(names)
}
pub fn load_theme(directory: &Path, name: &str) -> Result<ThemeColors> {
    ensure!(
        !name.is_empty()
            && Path::new(name).file_name().is_some_and(|f| f == name)
            && Path::new(name).components().count() == 1,
        "Choose a theme filename inside the themes directory"
    );
    let path = directory.join(name);
    toml::from_str(
        &fs::read_to_string(&path).with_context(|| format!("Read theme {}", path.display()))?,
    )
    .with_context(|| format!("Invalid theme {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_have_complete_distinct_palettes_and_follow_system() {
        for (theme, _) in Theme::PRESETS {
            let colors = theme.colors(true);
            assert_ne!(colors.background, colors.foreground);
            assert_eq!(colors.ansi.len(), 16);
            let restored: ThemeColors =
                toml::from_str(&toml::to_string_pretty(&colors).unwrap()).unwrap();
            assert_eq!(colors, restored);
        }
        assert_ne!(Theme::Dark.colors(true), Theme::Kanagawa.colors(true));
        assert_eq!(Theme::System.colors(false), Theme::Light.colors(false));
        assert_eq!(Theme::System.colors(true), Theme::Dark.colors(true));
    }
    #[test]
    fn hex_colors_reject_invalid_utf8_boundaries_and_custom_themes_are_scoped() {
        for value in ["#xyzxyz", "#12345", "🦀ab", "#1234567"] {
            assert!(toml::from_str::<ThemeColors>(&format!("background = '{value}'")).is_err());
        }
        let directory = std::env::temp_dir().join(format!("kiterm-themes-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        fs::write(
            directory.join("custom.toml"),
            "background='#010203'\nforeground='#fafafa'\n",
        )
        .unwrap();
        assert_eq!(custom_themes(&directory).unwrap(), ["custom.toml"]);
        assert_eq!(
            load_theme(&directory, "custom.toml").unwrap().background.0,
            [1, 2, 3]
        );
        assert!(load_theme(&directory, "../custom.toml").is_err());
        assert!(load_theme(&directory, "/tmp/custom.toml").is_err());
        fs::remove_dir_all(directory).unwrap();
    }
}
