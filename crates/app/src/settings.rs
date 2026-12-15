use super::*;
use egui::AtomExt;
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
        let sections = [
            (Section::Appearance, "Appearance"),
            (Section::Fonts, "Fonts"),
            (Section::Interface, "Interface"),
            (Section::Behavior, "Behavior"),
            (Section::Shortcuts, "Shortcuts"),
            (Section::Toml, "Advanced TOML"),
        ];
        let window_id = egui::Id::new(("settings", ctx.viewport_id()));
        if let Some(mut state) =
            egui::collapsing_header::CollapsingState::load(ctx, window_id.with("collapsing"))
        {
            state.set_open(true);
            state.store(ctx);
        }
        egui::Window::new(egui::RichText::new("Settings").size(16.0))
            .id(window_id)
            .collapsible(false)
            .open(&mut open)
            .default_size([820.0, 660.0])
            .min_size([560.0, 360.0])
            .max_size(
                (ctx.screen_rect().size() - egui::vec2(48.0, 80.0)).max(egui::vec2(560.0, 360.0)),
            )
            .frame(
                egui::Frame::window(&ctx.style())
                    .inner_margin(16.0)
                    .corner_radius(6.0),
            )
            .show(ctx, |ui| {
                {
                    let style = ui.style_mut();
                    style.override_font_id = None;
                    style.override_text_style = None;
                    for (text_style, size) in [
                        (egui::TextStyle::Body, 13.0),
                        (egui::TextStyle::Button, 13.0),
                        (egui::TextStyle::Small, 11.0),
                        (egui::TextStyle::Heading, 16.0),
                    ] {
                        style
                            .text_styles
                            .insert(text_style, egui::FontId::proportional(size));
                    }
                    style
                        .text_styles
                        .insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.0));
                    style.spacing.item_spacing = egui::vec2(12.0, 10.0);
                    style.spacing.button_padding = egui::vec2(10.0, 6.0);
                    style.spacing.interact_size.y = 30.0;
                    style.spacing.text_edit_width = 200.0;
                    style.spacing.slider_width = 140.0;
                    style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(3);
                    style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(3);
                    style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(3);
                }
                let body_height = (ui.available_height() - 84.0).max(180.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), body_height),
                    egui::Layout::left_to_right(egui::Align::TOP),
                    |ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(132.0, body_height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                for (section, name) in sections {
                                    let icon_id = ui.id().with(("settings-category-icon", name));
                                    let label_width =
                                        132.0 - 20.0 - 14.0 - ui.spacing().icon_spacing;
                                    let button = egui::Button::new((
                                        egui::Atom::custom(icon_id, egui::vec2(14.0, 14.0)),
                                        egui::RichText::new(name)
                                            .atom_size(egui::vec2(
                                                label_width,
                                                ui.text_style_height(&egui::TextStyle::Button),
                                            ))
                                            .atom_max_width(label_width),
                                    ))
                                    .selected(self.section == section)
                                    .min_size(egui::vec2(132.0, 34.0))
                                    .frame(true)
                                    .frame_when_inactive(self.section == section)
                                    .atom_ui(ui);
                                    if let Some(icon) = button.rect(icon_id) {
                                        let painter = ui.painter();
                                        let stroke = egui::Stroke::new(
                                            1.0_f32,
                                            if self.section == section {
                                                ui.visuals().strong_text_color()
                                            } else {
                                                ui.visuals().weak_text_color()
                                            },
                                        );
                                        let point = |x, y| icon.min + egui::vec2(x, y);
                                        match section {
                                            Section::Appearance => {
                                                painter.circle_stroke(icon.center(), 4.0, stroke);
                                                for direction in [
                                                    egui::vec2(-1.0, 0.0),
                                                    egui::vec2(1.0, 0.0),
                                                    egui::vec2(0.0, -1.0),
                                                    egui::vec2(0.0, 1.0),
                                                ] {
                                                    painter.line_segment(
                                                        [
                                                            icon.center() + direction * 5.5,
                                                            icon.center() + direction * 7.0,
                                                        ],
                                                        stroke,
                                                    );
                                                }
                                            }
                                            Section::Fonts => {
                                                painter.line_segment(
                                                    [point(2.0, 3.0), point(12.0, 3.0)],
                                                    stroke,
                                                );
                                                painter.line_segment(
                                                    [point(7.0, 3.0), point(7.0, 12.0)],
                                                    stroke,
                                                );
                                                painter.line_segment(
                                                    [point(4.0, 12.0), point(10.0, 12.0)],
                                                    stroke,
                                                );
                                            }
                                            Section::Interface => {
                                                painter.rect_stroke(
                                                    icon.shrink2(egui::vec2(1.0, 2.0)),
                                                    1.0,
                                                    stroke,
                                                    egui::StrokeKind::Inside,
                                                );
                                                painter.line_segment(
                                                    [point(5.0, 2.0), point(5.0, 12.0)],
                                                    stroke,
                                                );
                                            }
                                            Section::Behavior => {
                                                for (y, x) in [(3.0, 5.0), (7.0, 9.0), (11.0, 5.0)]
                                                {
                                                    painter.line_segment(
                                                        [point(1.0, y), point(13.0, y)],
                                                        stroke,
                                                    );
                                                    painter.circle_filled(
                                                        point(x, y),
                                                        2.0,
                                                        stroke.color,
                                                    );
                                                }
                                            }
                                            Section::Shortcuts => {
                                                painter.rect_stroke(
                                                    icon.shrink2(egui::vec2(0.0, 2.0)),
                                                    2.0,
                                                    stroke,
                                                    egui::StrokeKind::Inside,
                                                );
                                                for x in [3.0, 7.0, 11.0] {
                                                    painter.line_segment(
                                                        [point(x, 5.0), point(x, 7.0)],
                                                        stroke,
                                                    );
                                                }
                                                painter.line_segment(
                                                    [point(4.0, 10.0), point(10.0, 10.0)],
                                                    stroke,
                                                );
                                            }
                                            Section::Toml => {
                                                painter.add(egui::Shape::line(
                                                    vec![
                                                        point(5.0, 3.0),
                                                        point(1.0, 7.0),
                                                        point(5.0, 11.0),
                                                    ],
                                                    stroke,
                                                ));
                                                painter.add(egui::Shape::line(
                                                    vec![
                                                        point(9.0, 3.0),
                                                        point(13.0, 7.0),
                                                        point(9.0, 11.0),
                                                    ],
                                                    stroke,
                                                ));
                                            }
                                        }
                                    }
                                    if button.response.on_hover_text(name).clicked() {
                                        self.section = section;
                                    }
                                }
                            },
                        );
                        ui.separator();
                        ui.vertical(|ui| {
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

                            ui.heading(
                                sections
                                    .iter()
                                    .find(|(section, _)| *section == self.section)
                                    .map(|(_, name)| *name)
                                    .unwrap_or("Settings"),
                            );
                            ui.add_space(4.0);
                            egui::ScrollArea::vertical()
                                .id_salt("settings-content")
                                .auto_shrink([false, false])
                                .max_height((body_height - 40.0).max(120.0))
                                .show(ui, |ui| {
                                    if matches!(self.section, Section::Appearance | Section::Fonts)
                                    {
                                        self.preview(ui);
                                    }
                                    match self.section {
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
                                    }
                                    if let Err(e) = self.candidate() {
                                        ui.colored_label(
                                            ui.visuals().error_fg_color,
                                            format!("{e:#}"),
                                        );
                                    }
                                    if let Some(error) = &self.error {
                                        ui.colored_label(ui.visuals().error_fg_color, error);
                                    }
                                });
                        });
                    },
                );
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

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        result.save = ui
                            .add_enabled(
                                self.candidate().is_ok(),
                                egui::Button::new(egui::RichText::new("Save and apply").strong())
                                    .fill(ui.visuals().selection.bg_fill),
                            )
                            .clicked();
                        result.close = ui.button("Cancel").clicked();
                    });
                });
                ui.weak(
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
        egui::Grid::new("appearance-fields")
            .num_columns(2)
            .spacing([20.0, 12.0])
            .show(ui, |ui| {
                ui.label("Theme");
                egui::ComboBox::from_id_salt("theme-picker")
                    .width(190.0)
                    .truncate()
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
                                    self.draft.theme == Theme::Custom
                                        && self.draft.custom_theme == *name,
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
                ui.end_row();
                let mut percent = self.draft.background_opacity * 100.0;
                ui.label("Terminal background opacity");
                ui.add(egui::Slider::new(&mut percent, 0.0..=100.0).suffix("%"));
                self.draft.background_opacity = percent / 100.0;
                ui.end_row();
            });
        ui.add_space(8.0);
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
        egui::Grid::new("font-fields")
            .num_columns(2)
            .spacing([20.0, 12.0])
            .show(ui, |ui| {
                font_picker(
                    ui,
                    "Terminal font",
                    &mut self.draft.font_family,
                    &self.fonts,
                    &mut self.search,
                    false,
                );
                ui.end_row();
                ui.label("Terminal size");
                ui.add(egui::Slider::new(&mut self.draft.font_size, 8.0..=48.0));
                ui.end_row();
                ui.label("Extra line spacing");
                ui.add(egui::Slider::new(&mut self.draft.line_spacing, 0.0..=24.0));
                ui.end_row();
                ui.label("Extra character spacing");
                ui.add(egui::Slider::new(
                    &mut self.draft.character_spacing,
                    0.0..=12.0,
                ));
                ui.end_row();
                font_picker(
                    ui,
                    "Interface font",
                    &mut self.draft.ui_font_family,
                    &self.fonts,
                    &mut self.search,
                    true,
                );
                ui.end_row();
                ui.label("Interface size");
                ui.add(egui::Slider::new(&mut self.draft.ui_font_size, 8.0..=28.0));
                ui.end_row();
            });
        ui.add_space(8.0);
        ui.small("Sizes/spacing are logical pixels. Use a monospaced terminal font. Missing glyphs use the embedded Nerd Font.");
        ui.small("Interface font changes apply when saved. Ligatures are not enabled.");
    }
    fn interface(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.draft.sidebar_visible, "Show sidebar");
        ui.checkbox(
            &mut self.draft.scrollbar_visible,
            "Show terminal scrollbar while scrolling",
        );
        egui::Grid::new("interface-fields")
            .num_columns(2)
            .spacing([20.0, 12.0])
            .show(ui, |ui| {
                ui.label("Sidebar width");
                ui.add(egui::Slider::new(
                    &mut self.draft.sidebar_width,
                    150.0..=500.0,
                ));
                ui.end_row();
                ui.label("Sidebar text size");
                ui.add(egui::Slider::new(
                    &mut self.draft.sidebar_font_size,
                    8.0..=28.0,
                ));
                ui.end_row();
                ui.label("Pane header text size");
                ui.add(egui::Slider::new(
                    &mut self.draft.header_font_size,
                    8.0..=28.0,
                ));
                ui.end_row();
                ui.label("Density");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.draft.density, Density::Compact, "Compact");
                    ui.selectable_value(
                        &mut self.draft.density,
                        Density::Comfortable,
                        "Comfortable",
                    );
                });
                ui.end_row();
                ui.label("Terminal padding");
                ui.add(egui::Slider::new(
                    &mut self.draft.terminal_padding,
                    0.0..=40.0,
                ));
                ui.end_row();
                ui.label("Divider thickness");
                ui.add(egui::Slider::new(&mut self.draft.divider_width, 2.0..=16.0));
                ui.end_row();
            });
        ui.checkbox(
            &mut self.draft.full_paths,
            "Show full paths in pane headers",
        );
        ui.small("Focused panes are indicated by their header, never a terminal border.");
    }
    fn behavior(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("behavior-fields")
            .num_columns(2)
            .spacing([20.0, 12.0])
            .show(ui, |ui| {
                ui.label("Default cursor");
                ui.horizontal(|ui| {
                    for (shape, name) in [
                        (CursorShape::Block, "Block"),
                        (CursorShape::Beam, "Beam"),
                        (CursorShape::Underline, "Underline"),
                    ] {
                        ui.selectable_value(&mut self.draft.cursor_shape, shape, name);
                    }
                });
                ui.end_row();
                ui.label("Scrollback lines");
                ui.add(
                    egui::DragValue::new(&mut self.draft.scrollback_lines)
                        .range(0..=1_000_000)
                        .speed(100),
                );
                ui.end_row();
                ui.label("Scroll speed");
                ui.add(egui::Slider::new(&mut self.draft.scroll_speed, 0.1..=10.0));
                ui.end_row();
                ui.label("Keyboard resize step");
                ui.add(egui::Slider::new(
                    &mut self.draft.pane_resize_step,
                    1.0..=200.0,
                ));
                ui.end_row();
            });
        ui.checkbox(&mut self.draft.cursor_blink, "Blink cursor");
        ui.small("Applications such as Vim can request their own cursor shape.");
        ui.small("Reducing scrollback discards the oldest lines in existing terminals.");
        ui.add_space(8.0);
        ui.label("Default shell (executable path)");
        ui.add_sized(
            [ui.available_width(), 30.0],
            egui::TextEdit::singleline(&mut self.draft.shell),
        );
        ui.label("Default working directory (absolute path)");
        let mut directory = self.draft.working_directory.display().to_string();
        if ui
            .add_sized(
                [ui.available_width(), 30.0],
                egui::TextEdit::singleline(&mut directory),
            )
            .changed()
        {
            self.draft.working_directory = directory.into();
        }
        ui.small("Shell changes apply to new terminals. Workspace terminals inherit their workspace directory.");
        ui.checkbox(
            &mut self.draft.confirm_workspace_close,
            "Confirm before closing a workspace",
        );
        if !self.draft.confirm_workspace_close {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Closing a workspace will terminate all its sessions without asking.",
            );
        }
        ui.checkbox(
            &mut self.draft.confirm_quit,
            "Confirm before quitting Kiterm",
        );
        if !self.draft.confirm_quit {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Quitting Kiterm will terminate sessions in all windows without asking.",
            );
        }
    }
    fn shortcuts(&mut self, ui: &mut egui::Ui) {
        ui.label(if cfg!(target_os = "linux") {
            "Modifier names: Ctrl, Shift, Alt (Option). Cmd (⌘) only fires on macOS; Linux defaults use Ctrl+Shift and Ctrl+Alt groups. Example: Ctrl+Shift+Alt+D"
        } else {
            "Modifier names: Cmd, Ctrl, Shift, Option. Example: Option+Cmd+Left"
        });
        let mut actions = Vec::new();
        for binding in kiterm_keybindings::defaults() {
            if !actions.contains(&binding.action) {
                actions.push(binding.action);
            }
        }
        let mut remove = None;
        for (index, binding) in self.draft.keybindings.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [150.0, 30.0],
                    egui::TextEdit::singleline(&mut binding.shortcut)
                        .font(egui::TextStyle::Monospace),
                );
                egui::ComboBox::from_id_salt(("binding", index))
                    .width(170.0)
                    .truncate()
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
        ui.weak("Preview");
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
                    Color32::from_gray(if self.preview.dark {
                        if (row + col) % 2 == 0 {
                            55
                        } else {
                            65
                        }
                    } else if (row + col) % 2 == 0 {
                        205
                    } else {
                        215
                    }),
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
            scroll: Default::default(),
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
                cursor_visible: true,
                font,
                background: self.preview.background.0,
                selection_background: self.preview.selection_background.0,
                selection_foreground: self.preview.selection_foreground.0,
                cursor: self.preview.cursor.0,
            },
        );
        painter.rect_stroke(
            rect,
            3.0,
            egui::Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color),
            egui::StrokeKind::Inside,
        );
        ui.add_space(12.0);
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
        .width(190.0)
        .truncate()
        .selected_text(if value.is_empty() {
            "Default UI font"
        } else {
            value.as_str()
        })
        .show_ui(ui, |ui| {
            ui.add_sized(
                [ui.available_width(), 30.0],
                egui::TextEdit::singleline(search).hint_text("Search installed fonts"),
            );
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
