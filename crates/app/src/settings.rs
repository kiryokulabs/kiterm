use super::*;
use kiterm_config::{CursorShape, Density, ThemeColors};

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Appearance,
    Fonts,
    Interface,
    Behavior,
    Shortcuts,
    Toml,
}
pub(super) struct Settings {
    pub draft: Config,
    directory: PathBuf,
    section: Section,
    fonts: Vec<String>,
    themes: Vec<String>,
    preview: ThemeColors,
    search: String,
    raw: String,
    pub error: Option<String>,
}
pub(super) struct SettingsResponse {
    pub save: bool,
    pub close: bool,
    pub font_changed: bool,
}
impl Settings {
    pub fn new(config: Config, dark: bool, directory: &std::path::Path) -> Result<Self> {
        let (preview, mut error) = match config.theme_colors(directory, dark) {
            Ok(colors) => (colors, None),
            Err(e) => (Theme::Dark.colors(dark), Some(format!("{e:#}"))),
        };
        let themes = match kiterm_config::custom_themes(&directory.join("themes")) {
            Ok(names) => names,
            Err(e) => {
                error = Some(format!("{e:#}"));
                Vec::new()
            }
        };
        Ok(Self {
            preview,
            directory: directory.to_owned(),
            raw: toml::to_string_pretty(&config)?,
            draft: config,
            section: Section::Appearance,
            fonts: kiterm_platform::font_families(),
            themes,
            search: String::new(),
            error,
        })
    }
    pub fn candidate(&self) -> Result<Config> {
        if self.section == Section::Toml {
            Config::parse(&self.raw, &self.draft)
        } else {
            self.draft.validate()?;
            Ok(self.draft.clone())
        }
    }
    pub fn show(&mut self, ctx: &egui::Context) -> SettingsResponse {
        let mut result = SettingsResponse {
            save: false,
            close: false,
            font_changed: false,
        };
        let mut open = true;
        let old_font = self.draft.font_family.clone();
        let old_theme = (self.draft.theme, self.draft.custom_theme.clone());
        let old_colors = self.draft.colors.clone();
        if self.draft.theme == Theme::System && self.draft.colors.is_none() {
            self.preview = Theme::System.colors(ctx.system_theme() != Some(egui::Theme::Light));
        }
        let old_section = self.section;
        egui::Window::new("Settings")
            .id(egui::Id::new(("settings", ctx.viewport_id())))
            .open(&mut open)
            .default_size([780.0, 660.0])
            .min_size([620.0, 420.0])
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (section, name) in [
                        (Section::Appearance, "Appearance"),
                        (Section::Fonts, "Fonts"),
                        (Section::Interface, "Interface"),
                        (Section::Behavior, "Behavior"),
                        (Section::Shortcuts, "Shortcuts"),
                        (Section::Toml, "Advanced TOML"),
                    ] {
                        ui.selectable_value(&mut self.section, section, name);
                    }
                });
                if self.section != old_section {
                    if old_section == Section::Toml {
                        match Config::parse(&self.raw, &self.draft) {
                            Ok(config) => {
                                self.draft = config;
                                self.error = None;
                            }
                            Err(e) => {
                                self.error = Some(format!("{e:#}"));
                                self.section = old_section;
                            }
                        }
                    } else if self.section == Section::Toml {
                        match toml::to_string_pretty(&self.draft) {
                            Ok(raw) => self.raw = raw,
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                ui.separator();
                if matches!(self.section, Section::Appearance | Section::Fonts) {
                    self.preview(ui);
                }
                egui::ScrollArea::vertical()
                    .id_salt("settings-content")
                    .max_height(
                        (ui.available_height()
                            - ui.text_style_height(&egui::TextStyle::Body) * 5.0
                            - 32.0)
                            .max(80.0),
                    )
                    .show(ui, |ui| match self.section {
                        Section::Appearance => self.appearance(ui),
                        Section::Fonts => self.fonts(ui),
                        Section::Interface => self.interface(ui),
                        Section::Behavior => self.behavior(ui),
                        Section::Shortcuts => self.shortcuts(ui),
                        Section::Toml => {
                            ui.add(
                                egui::TextEdit::multiline(&mut self.raw)
                                    .code_editor()
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(18),
                            );
                        }
                    });
                if let Err(e) = self.candidate() {
                    ui.colored_label(Color32::LIGHT_RED, format!("{e:#}"));
                }
                if let Some(error) = &self.error {
                    ui.colored_label(Color32::LIGHT_RED, error);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Reset defaults").clicked() {
                        self.draft = Config::default();
                        self.preview = self.draft.theme.colors(true);
                        if let Ok(raw) = toml::to_string_pretty(&self.draft) {
                            self.raw = raw;
                        }
                        self.error = None;
                    }
                    result.close = ui.button("Cancel").clicked();
                    result.save = ui
                        .add_enabled(
                            self.candidate().is_ok(),
                            egui::Button::new("Save and apply"),
                        )
                        .clicked();
                });
                ui.small(
                    "Changes are staged until saved. Existing terminal processes stay running.",
                );
            });
        if old_theme != (self.draft.theme, self.draft.custom_theme.clone())
            || old_colors != self.draft.colors
        {
            match self.draft.theme_colors(
                &self.directory,
                ctx.system_theme() != Some(egui::Theme::Light),
            ) {
                Ok(colors) => {
                    self.preview = colors;
                    self.error = None;
                }
                Err(e) => self.error = Some(format!("{e:#}")),
            }
        }
        result.close |= !open;
        result.font_changed = old_font != self.draft.font_family;
        result
    }
    fn appearance(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("theme-picker")
            .width(260.0)
            .selected_text(if self.draft.theme == Theme::Custom {
                format!("Custom: {}", self.draft.custom_theme)
            } else {
                Theme::PRESETS
                    .iter()
                    .find(|(t, _)| *t == self.draft.theme)
                    .map(|(_, n)| (*n).to_owned())
                    .unwrap_or_else(|| "Theme".into())
            })
            .show_ui(ui, |ui| {
                for (theme, name) in Theme::PRESETS {
                    if ui
                        .selectable_value(&mut self.draft.theme, theme, name)
                        .clicked()
                    {
                        self.draft.colors = None;
                    }
                }
                for name in &self.themes {
                    if ui
                        .selectable_label(
                            self.draft.theme == Theme::Custom && self.draft.custom_theme == *name,
                            format!("Custom: {name}"),
                        )
                        .clicked()
                    {
                        self.draft.theme = Theme::Custom;
                        self.draft.custom_theme = name.clone();
                        self.draft.colors = None;
                    }
                }
            });
        let mut percent = self.draft.background_opacity * 100.0;
        ui.add(
            egui::Slider::new(&mut percent, 0.0..=100.0)
                .text("Terminal background opacity")
                .suffix("%"),
        );
        self.draft.background_opacity = percent / 100.0;
        ui.small("100% is opaque; 0% is transparent. Text and interface remain solid.");
        ui.small("Non-default application background colors stay opaque.");
        ui.small("Terminal colors and Powerlevel10k are independent; shell-defined truecolors are preserved.");
        let mut changed = false;
        egui::CollapsingHeader::new("Terminal colors").show(ui, |ui| {
            egui::Grid::new("terminal-colors").show(ui, |ui| {
                for (name, value) in [
                    ("Background", &mut self.preview.background),
                    ("Text", &mut self.preview.foreground),
                    (
                        "Selection background",
                        &mut self.preview.selection_background,
                    ),
                    ("Selection text", &mut self.preview.selection_foreground),
                    ("Cursor", &mut self.preview.cursor),
                ] {
                    ui.label(name);
                    changed |= ui.color_edit_button_srgb(&mut value.0).changed();
                    ui.end_row();
                }
            });
            ui.label("ANSI palette (normal 0–7, bright 8–15)");
            ui.horizontal_wrapped(|ui| {
                for (index, color) in self.preview.ansi.iter_mut().enumerate() {
                    ui.label(index.to_string());
                    changed |= ui.color_edit_button_srgb(&mut color.0).changed();
                }
            });
        });
        egui::CollapsingHeader::new("Interface colors").show(ui, |ui| {
            changed |= ui
                .checkbox(&mut self.preview.dark, "Dark interface controls")
                .changed();
            egui::Grid::new("interface-colors").show(ui, |ui| {
                for (name, value) in [
                    ("Sidebar", &mut self.preview.sidebar),
                    ("Pane header", &mut self.preview.header),
                    ("Focused header", &mut self.preview.active_header),
                    ("Dividers", &mut self.preview.divider),
                    ("Accent / active state", &mut self.preview.accent),
                    ("Muted text", &mut self.preview.muted),
                ] {
                    ui.label(name);
                    changed |= ui.color_edit_button_srgb(&mut value.0).changed();
                    ui.end_row();
                }
            });
        });
        if changed {
            self.draft.colors = Some(self.preview.clone());
        }
        if self.draft.colors.is_some() {
            ui.small(
                "Color overrides take precedence over the selected theme, including Follow system.",
            );
        }
        if ui.button("Reset color overrides").clicked() {
            self.draft.colors = None;
            match self.draft.theme_colors(
                &self.directory,
                ui.ctx().system_theme() != Some(egui::Theme::Light),
            ) {
                Ok(colors) => self.preview = colors,
                Err(e) => self.error = Some(format!("{e:#}")),
            }
        }
        ui.label(format!(
            "Custom themes: {}",
            self.directory.join("themes").display()
        ));
        if ui.button("Refresh custom themes").clicked() {
            match kiterm_config::custom_themes(&self.directory.join("themes")) {
                Ok(names) => self.themes = names,
                Err(e) => self.error = Some(format!("{e:#}")),
            }
        }
    }
    fn fonts(&mut self, ui: &mut egui::Ui) {
        font_picker(
            ui,
            "Terminal font",
            &mut self.draft.font_family,
            &self.fonts,
            &mut self.search,
            false,
        );
        ui.add(egui::Slider::new(&mut self.draft.font_size, 8.0..=48.0).text("Terminal size"));
        ui.add(
            egui::Slider::new(&mut self.draft.line_spacing, 0.0..=24.0).text("Extra line spacing"),
        );
        ui.add(
            egui::Slider::new(&mut self.draft.character_spacing, 0.0..=12.0)
                .text("Extra character spacing"),
        );
        ui.separator();
        font_picker(
            ui,
            "Interface font",
            &mut self.draft.ui_font_family,
            &self.fonts,
            &mut self.search,
            true,
        );
        ui.add(egui::Slider::new(&mut self.draft.ui_font_size, 8.0..=28.0).text("Interface size"));
        ui.small("Sizes/spacing are logical pixels. Use a monospaced terminal font. Missing glyphs use the embedded Nerd Font.");
        ui.small("Interface font changes apply when saved. Ligatures are not enabled.");
    }
    fn interface(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.draft.sidebar_visible, "Show sidebar");
        ui.add(
            egui::Slider::new(&mut self.draft.sidebar_width, 150.0..=500.0).text("Sidebar width"),
        );
        ui.add(
            egui::Slider::new(&mut self.draft.sidebar_font_size, 8.0..=28.0)
                .text("Sidebar text size"),
        );
        ui.add(
            egui::Slider::new(&mut self.draft.header_font_size, 8.0..=28.0)
                .text("Pane header text size"),
        );
        ui.horizontal(|ui| {
            ui.label("Density");
            ui.selectable_value(&mut self.draft.density, Density::Compact, "Compact");
            ui.selectable_value(&mut self.draft.density, Density::Comfortable, "Comfortable");
        });
        ui.add(
            egui::Slider::new(&mut self.draft.terminal_padding, 0.0..=40.0)
                .text("Terminal padding"),
        );
        ui.add(
            egui::Slider::new(&mut self.draft.divider_width, 2.0..=16.0).text("Divider thickness"),
        );
        ui.checkbox(
            &mut self.draft.full_paths,
            "Show full paths in pane headers",
        );
        ui.small("Focused panes are indicated by their header, never a terminal border.");
    }
    fn behavior(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Default cursor");
            for (shape, name) in [
                (CursorShape::Block, "Block"),
                (CursorShape::Beam, "Beam"),
                (CursorShape::Underline, "Underline"),
            ] {
                ui.selectable_value(&mut self.draft.cursor_shape, shape, name);
            }
        });
        ui.checkbox(&mut self.draft.cursor_blink, "Blink cursor");
        ui.small("Applications such as Vim can request their own cursor shape.");
        ui.horizontal(|ui| {
            ui.label("Scrollback lines");
            ui.add(
                egui::DragValue::new(&mut self.draft.scrollback_lines)
                    .range(0..=1_000_000)
                    .speed(100),
            );
        });
        ui.small("Reducing scrollback discards the oldest lines in existing terminals.");
        ui.add(egui::Slider::new(&mut self.draft.scroll_speed, 0.1..=10.0).text("Scroll speed"));
        ui.add(
            egui::Slider::new(&mut self.draft.pane_resize_step, 1.0..=200.0)
                .text("Keyboard resize step"),
        );
        ui.label("Default shell (executable path)");
        ui.text_edit_singleline(&mut self.draft.shell);
        ui.label("Default working directory (absolute path)");
        let mut directory = self.draft.working_directory.display().to_string();
        if ui.text_edit_singleline(&mut directory).changed() {
            self.draft.working_directory = directory.into();
        }
        ui.small("Shell changes apply to new terminals. Workspace terminals inherit their workspace directory.");
        ui.checkbox(
            &mut self.draft.confirm_workspace_close,
            "Confirm before closing a workspace",
        );
        if !self.draft.confirm_workspace_close {
            ui.colored_label(
                Color32::YELLOW,
                "Closing a workspace will terminate all its sessions without asking.",
            );
        }
    }
    fn shortcuts(&mut self, ui: &mut egui::Ui) {
        ui.label("Modifier names: Cmd, Ctrl, Shift, Option. Example: Option+Cmd+Left");
        let mut actions = Vec::new();
        for binding in kiterm_keybindings::defaults() {
            if !actions.contains(&binding.action) {
                actions.push(binding.action);
            }
        }
        let mut remove = None;
        for (index, binding) in self.draft.keybindings.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut binding.shortcut).desired_width(180.0));
                egui::ComboBox::from_id_salt(("binding", index))
                    .selected_text(format!("{:?}", binding.action))
                    .show_ui(ui, |ui| {
                        for action in &actions {
                            ui.selectable_value(
                                &mut binding.action,
                                *action,
                                format!("{action:?}"),
                            );
                        }
                    });
                if ui.small_button("×").clicked() {
                    remove = Some(index);
                }
            });
        }
        if let Some(index) = remove {
            self.draft.keybindings.remove(index);
        }
        ui.horizontal(|ui| {
            if ui.button("Add shortcut").clicked() {
                self.draft.keybindings.push(kiterm_keybindings::Binding {
                    shortcut: String::new(),
                    action: Action::NewTab,
                });
            }
            if ui.button("Reset shortcuts").clicked() {
                self.draft.keybindings = kiterm_keybindings::defaults();
            }
        });
    }
    fn preview(&self, ui: &mut egui::Ui) {
        ui.label("Preview");
        let font = egui::FontId::new(
            self.draft.font_size,
            egui::FontFamily::Name("settings-preview".into()),
        );
        let cell = kiterm_renderer::cell_size_spaced(
            ui,
            &font,
            self.draft.line_spacing,
            self.draft.character_spacing,
        );
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(
                ui.available_width(),
                (cell.y * 3.0 + 16.0).clamp(85.0, 160.0),
            ),
            egui::Sense::hover(),
        );
        // Checkerboard represents the desktop behind the terminal; the settings
        // window itself remains opaque so its controls stay readable.
        let painter = ui.painter().with_clip_rect(rect);
        for row in 0..(rect.height() / 12.0).ceil() as usize {
            for col in 0..(rect.width() / 12.0).ceil() as usize {
                let tile = Rect::from_min_size(
                    rect.min + Vec2::new(col as f32 * 12.0, row as f32 * 12.0),
                    Vec2::splat(12.0),
                );
                painter.rect_filled(
                    tile,
                    0.0,
                    Color32::from_gray(if (row + col) % 2 == 0 { 100 } else { 140 }),
                );
            }
        }
        painter.rect_filled(
            rect,
            0.0,
            kiterm_renderer::background_color(
                self.preview.background.0,
                self.draft.background_opacity,
            ),
        );
        let mut cells = Vec::new();
        for (row, text) in [
            "  ~/projects/kiterm   main",
            "$ cargo test  ✓  é ñ λ",
            "Ready ❯ 0123456789",
        ]
        .iter()
        .enumerate()
        {
            for (col, c) in text.chars().enumerate() {
                cells.push(kiterm_terminal::Cell {
                    row,
                    col,
                    text: c.to_string(),
                    foreground: if row == 1 {
                        self.preview.ansi[2].0
                    } else {
                        self.preview.foreground.0
                    },
                    background: self.preview.background.0,
                    underline: false,
                    strikeout: false,
                    wide: false,
                    selected: row == 2 && col < 5,
                });
            }
        }
        let snapshot = kiterm_terminal::Snapshot {
            cols: 80,
            rows: 3,
            cells,
            cursor: Some((2, 8)),
            cursor_shape: cursor_shape(self.draft.cursor_shape),
        };
        kiterm_renderer::paint(
            ui,
            rect.shrink(8.0),
            cell,
            &snapshot,
            &kiterm_renderer::PaintStyle {
                font,
                background: self.preview.background.0,
                selection_background: self.preview.selection_background.0,
                selection_foreground: self.preview.selection_foreground.0,
                cursor: self.preview.cursor.0,
            },
        );
        ui.add_space(6.0);
    }
}
fn font_picker(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    fonts: &[String],
    search: &mut String,
    system: bool,
) {
    ui.label(label);
    egui::ComboBox::from_id_salt(label)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(300.0)
        .selected_text(if value.is_empty() {
            "Default UI font"
        } else {
            value.as_str()
        })
        .show_ui(ui, |ui| {
            ui.add(egui::TextEdit::singleline(search).hint_text("Search installed fonts"));
            if system
                && ui
                    .selectable_value(value, String::new(), "Default UI font")
                    .clicked()
            {
                ui.close();
            }
            let query = search.to_lowercase();
            for name in fonts
                .iter()
                .filter(|name| name.to_lowercase().contains(&query))
            {
                if ui.selectable_value(value, name.clone(), name).clicked() {
                    ui.close();
                }
            }
        });
}
