mod ai_usage;
pub use ai_usage::{ai_usage_panel, AiUsageView};
mod footer;
pub use footer::{status_footer, FOOTER_HEIGHT};
mod git_panel;
pub use git_panel::{git_panel, GitPanelView};

use egui::{AtomExt, Context, RichText};
use kiterm_config::{Config, ThemeColors};
use kiterm_keybindings::Action;
use kiterm_workspace::{Pane, WorkspaceManager};
use std::path::Path;
use uuid::Uuid;

pub enum Command {
    Action(Action),
    SelectWorkspace(Uuid),
    FocusPane(Uuid),
    SelectTab(Uuid, Uuid),
    CloseTab(Uuid, Uuid),
    NewTab(Uuid),
    PaneAction(Uuid, Action),
    ClosePane(Uuid),
    SidebarWidth(f32),
}
pub fn chrome(
    ctx: &Context,
    manager: &WorkspaceManager,
    config: &Config,
    colors: &ThemeColors,
) -> Vec<Command> {
    let sidebar = config.sidebar_visible;
    let mut commands = Vec::new();
    if sidebar {
        let id = egui::Id::new(("workspaces", ctx.viewport_id()));
        if let Some(mut state) = egui::containers::panel::PanelState::load(ctx, id) {
            state.rect.max.x = state.rect.min.x + config.sidebar_width;
            ctx.data_mut(|data| data.insert_persisted(id, state));
        }
        let panel = egui::SidePanel::left(id)
            .default_width(config.sidebar_width)
            .max_width(500.0)
            .min_width(150.0)
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .fill(color(colors.sidebar))
                    .inner_margin(8.0)
                    .stroke(egui::Stroke::new(1.0, color(colors.divider))),
            )
            .show(ctx, |ui| {
                ui.style_mut().override_font_id =
                    Some(egui::FontId::proportional(config.sidebar_font_size));
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("‹").weak()).frame(false))
                        .on_hover_text("Toggle sidebar · ⌘B")
                        .clicked()
                    {
                        commands.push(Command::Action(Action::ToggleSidebar));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(RichText::new("+").weak()).frame(false))
                            .on_hover_text("New workspace · ⌘N")
                            .clicked()
                        {
                            commands.push(Command::Action(Action::NewWorkspace));
                        }
                    });
                });
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (i, w) in manager.workspaces.iter().enumerate() {
                            let active = manager.active_workspace == Some(w.id);
                            let height = (config.sidebar_font_size + 16.0).max(
                                if config.density == kiterm_config::Density::Comfortable {
                                    40.0
                                } else {
                                    34.0
                                },
                            );
                            let (row, response) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), height),
                                egui::Sense::click(),
                            );
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::WidgetType::SelectableLabel,
                                    ui.is_enabled(),
                                    active,
                                    &w.name,
                                )
                            });
                            if active || response.hovered() {
                                ui.painter().rect_filled(
                                    row,
                                    3.0,
                                    if active {
                                        color(colors.accent).gamma_multiply(0.13)
                                    } else {
                                        color(colors.foreground).gamma_multiply(0.05)
                                    },
                                );
                            }
                            if active {
                                ui.painter().rect_filled(
                                    egui::Rect::from_min_size(
                                        row.min + egui::vec2(0.0, 7.0),
                                        egui::vec2(2.0, row.height() - 14.0),
                                    ),
                                    0.0,
                                    color(colors.accent),
                                );
                            }
                            let text_color = color(if active {
                                colors.foreground
                            } else {
                                colors.muted
                            });
                            let mut job = egui::text::LayoutJob::simple(
                                w.name.clone(),
                                egui::FontId::proportional(config.sidebar_font_size),
                                text_color,
                                (row.width() - 24.0).max(0.0),
                            );
                            job.wrap.max_rows = 1;
                            job.wrap.break_anywhere = true;
                            job.wrap.overflow_character = Some('…');
                            let galley = ui.painter().layout_job(job);
                            let position = egui::pos2(
                                row.left() + 12.0,
                                row.center().y - galley.size().y / 2.0,
                            );
                            ui.painter()
                                .with_clip_rect(row)
                                .galley(position, galley, text_color);
                            let response = response.on_hover_text(format!(
                                "{}\n{}\n{} terminals · ⌘{}",
                                w.directory.display(),
                                w.description,
                                w.panes.iter().map(|p| p.tabs.len()).sum::<usize>(),
                                i + 1
                            ));
                            if response.clicked() {
                                commands.push(Command::SelectWorkspace(w.id));
                            }
                            response.context_menu(|ui| {
                                if ui.button("Rename").clicked() {
                                    commands.push(Command::SelectWorkspace(w.id));
                                    commands.push(Command::Action(Action::RenameWorkspace));
                                    ui.close();
                                }
                                if ui.button("Edit description").clicked() {
                                    commands.push(Command::SelectWorkspace(w.id));
                                    commands
                                        .push(Command::Action(Action::EditWorkspaceDescription));
                                    ui.close();
                                }
                                if ui.button("Close workspace").clicked() {
                                    commands.push(Command::SelectWorkspace(w.id));
                                    commands.push(Command::Action(Action::CloseWorkspace));
                                    ui.close();
                                }
                            });
                        }
                    });
            });
        if (panel.response.rect.width() - config.sidebar_width).abs() > 0.5 {
            commands.push(Command::SidebarWidth(panel.response.rect.width()));
        }
    }
    if !sidebar {
        egui::SidePanel::left(egui::Id::new(("collapsed-sidebar", ctx.viewport_id())))
            .exact_width(24.0)
            .resizable(false)
            .show(ctx, |ui| {
                if ui
                    .add(egui::Button::new(RichText::new("›").weak()).frame(false))
                    .on_hover_text("Show sidebar · ⌘B")
                    .clicked()
                {
                    commands.push(Command::Action(Action::ToggleSidebar));
                }
            });
    }
    commands
}

pub const PANE_HEADER_HEIGHT: f32 = 26.0;
const MAX_TERMINAL_TAB_WIDTH: f32 = 240.0;
pub struct PaneHeaderStyle<'a> {
    pub background: egui::Color32,
    pub selection: Option<egui::Color32>,
    pub config: &'a Config,
    pub colors: &'a ThemeColors,
    pub home: &'a Path,
}
/// Local terminal tabs, not workspace-wide layout tabs. Focus is header-only.
pub fn pane_header(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    pane: &Pane,
    _multiple_panes: bool,
    enabled: bool,
    style: &PaneHeaderStyle<'_>,
) -> Vec<Command> {
    let PaneHeaderStyle {
        background,
        selection,
        config,
        colors,
        home,
    } = style;
    let mut commands = Vec::new();
    ui.painter().rect_filled(rect, 0.0, *background);
    ui.painter().line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(1.0, color(colors.divider)),
    );
    if enabled
        && ui
            .interact(
                rect,
                egui::Id::new(("pane-header-background", pane.id)),
                egui::Sense::click(),
            )
            .clicked()
    {
        commands.push(Command::FocusPane(pane.id));
    }
    let control_width = 24.0 + (config.ui_font_size - 14.0).max(0.0) * 0.75;
    let controls = control_width * 3.0;
    let control_rect = egui::Rect::from_min_max(
        egui::pos2((rect.right() - controls).max(rect.left()), rect.top()),
        rect.max,
    );
    if enabled
        && ui
            .ctx()
            .pointer_hover_pos()
            .is_some_and(|pos| rect.contains(pos))
    {
        ui.scope_builder(
            egui::UiBuilder::new()
                .id_salt(("pane-controls", pane.id))
                .max_rect(control_rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (action, tooltip) in [
                    (Action::SplitDown, "Split down · ⌘⇧D"),
                    (Action::SplitRight, "Split right · ⌘D"),
                    (Action::NewTab, "New terminal · ⌘T"),
                ] {
                    let (area, response) = ui.allocate_exact_size(
                        egui::vec2(control_width, rect.height()),
                        egui::Sense::click(),
                    );
                    let tint = color(if response.hovered() {
                        colors.foreground
                    } else {
                        colors.muted
                    });
                    let icon = egui::Rect::from_center_size(area.center(), egui::vec2(12.0, 10.0));
                    let painter = ui.painter();
                    if response.hovered() {
                        painter.rect_filled(
                            area.shrink(2.0),
                            2.0,
                            ui.visuals().widgets.hovered.bg_fill,
                        );
                    }
                    let stroke = egui::Stroke::new(1.0, tint);
                    painter.rect_stroke(icon, 1.0, stroke, egui::StrokeKind::Inside);
                    match action {
                        Action::SplitRight => {
                            painter.line_segment([icon.center_top(), icon.center_bottom()], stroke);
                        }
                        Action::SplitDown => {
                            painter.line_segment([icon.left_center(), icon.right_center()], stroke);
                        }
                        _ => {
                            let point =
                                |x, y| icon.min + egui::vec2(icon.width() * x, icon.height() * y);
                            painter.add(egui::Shape::line(
                                vec![point(0.2, 0.3), point(0.4, 0.5), point(0.2, 0.7)],
                                stroke,
                            ));
                            painter.line_segment([point(0.55, 0.7), point(0.8, 0.7)], stroke);
                        }
                    }
                    if response.on_hover_text(tooltip).clicked() {
                        commands.push(if action == Action::NewTab {
                            Command::NewTab(pane.id)
                        } else {
                            Command::PaneAction(pane.id, action)
                        });
                    }
                }
            },
        );
    }
    let tabs_rect =
        egui::Rect::from_min_max(rect.min, egui::pos2(control_rect.left(), rect.bottom()));
    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(("pane-tabs", pane.id))
            .max_rect(tabs_rect),
        |ui| {
            if !enabled {
                ui.disable();
            }
            let changed = ui.data_mut(|data| {
                let key = egui::Id::new(("selected-terminal", pane.id));
                let previous = data.get_temp::<Uuid>(key);
                data.insert_temp(key, pane.active_tab);
                previous != Some(pane.active_tab)
            });
            egui::ScrollArea::horizontal()
                .id_salt(pane.id)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for tab in &pane.tabs {
                            let selected = tab.id == pane.active_tab;
                            let label = if config.full_paths {
                                tab.directory.display().to_string()
                            } else {
                                tab.directory
                                    .strip_prefix(home)
                                    .map(|relative| {
                                        if relative.as_os_str().is_empty() {
                                            "~".into()
                                        } else {
                                            format!("~/{}", relative.display())
                                        }
                                    })
                                    .unwrap_or_else(|_| tab.directory.display().to_string())
                            };
                            let tint = if selected {
                                color(colors.foreground)
                            } else {
                                color(colors.muted)
                            };
                            let text = RichText::new(label)
                                .size(config.header_font_size)
                                .color(tint);
                            let icon_size = config.header_font_size.max(10.0);
                            let icon_id = egui::Id::new(("terminal-tab-icon", tab.id));
                            let button = egui::Button::new((
                                egui::Atom::custom(
                                    icon_id,
                                    egui::vec2(icon_size + 14.0, icon_size),
                                ),
                                text.atom_max_width(
                                    (tabs_rect.width().min(MAX_TERMINAL_TAB_WIDTH)
                                        - icon_size
                                        - 22.0
                                        - ui.spacing().icon_spacing * 2.0)
                                        .max(1.0)
                                        .floor(),
                                ),
                                egui::Atom::custom(icon_id.with("padding"), egui::vec2(8.0, 0.0)),
                            ))
                            .frame(false)
                            .min_size(egui::vec2(0.0, rect.height()))
                            .atom_ui(ui);
                            ui.painter().rect_stroke(
                                button.response.rect.shrink(0.5),
                                1.0,
                                egui::Stroke::new(1.0, color(colors.divider)),
                                egui::StrokeKind::Inside,
                            );
                            if selected {
                                if let Some(tint) = selection {
                                    ui.painter().line_segment(
                                        [
                                            button.response.rect.left_top() + egui::vec2(0.0, 1.0),
                                            button.response.rect.right_top() + egui::vec2(0.0, 1.0),
                                        ],
                                        egui::Stroke::new(2.0, *tint),
                                    );
                                }
                            }
                            if let Some(area) = button.rect(icon_id) {
                                let icon = egui::Rect::from_min_size(
                                    egui::pos2(
                                        area.left() + 8.0,
                                        area.center().y - icon_size * 5.0 / 12.0,
                                    ),
                                    egui::vec2(icon_size, icon_size * 5.0 / 6.0),
                                );
                                let painter = ui.painter();
                                let point = |x, y| {
                                    icon.min + egui::vec2(icon.width() * x, icon.height() * y)
                                };
                                let stroke = egui::Stroke::new(1.0, tint);
                                painter.rect_stroke(icon, 1.0, stroke, egui::StrokeKind::Inside);
                                painter.add(egui::Shape::line(
                                    vec![point(0.2, 0.3), point(0.4, 0.5), point(0.2, 0.7)],
                                    stroke,
                                ));
                                painter.line_segment([point(0.55, 0.7), point(0.8, 0.7)], stroke);
                            }
                            let response = button
                                .response
                                .on_hover_text(tab.directory.display().to_string());
                            if selected && changed {
                                response.scroll_to_me(None);
                            }
                            if response.clicked() {
                                commands.push(Command::SelectTab(pane.id, tab.id));
                            }
                        }
                    });
                });
        },
    );
    commands
}

/// Reusable, non-interactive notification. A new message replaces the previous
/// toast in its owner; styling and the three-second lifetime live here.
pub struct Toast {
    message: String,
    expires_at: f64,
}
impl Toast {
    pub fn new(ctx: &Context, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            expires_at: ctx.input(|i| i.time) + 3.0,
        }
    }
    /// Returns false once expired so the owner can discard it. Schedules its own
    /// repaint deadline, including when no terminal output or input arrives.
    pub fn show(&self, ctx: &Context) -> bool {
        let remaining = self.expires_at - ctx.input(|i| i.time);
        if remaining <= 0.0 {
            return false;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(remaining));
        egui::Area::new(egui::Id::new(("toast", ctx.viewport_id())))
            .anchor(
                egui::Align2::CENTER_BOTTOM,
                egui::vec2(0.0, -FOOTER_HEIGHT - 12.0),
            )
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.set_max_width(420.0);
                        ui.label(&self.message);
                    });
            });
        true
    }
}

fn color(value: kiterm_config::Color) -> egui::Color32 {
    let [r, g, b] = value.0;
    egui::Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod toast_tests {
    use super::*;
    #[test]
    fn pane_tabs_have_one_vector_terminal_icon_before_each_unmodified_path() {
        for font_size in [12.0, 20.0] {
            let ctx = Context::default();
            let home = Path::new("/home/developer");
            let mut pane = Pane::new(home.into());
            for name in ["project-a", "project-b", "project-c"] {
                pane.add_tab(home.join(name));
            }
            let config = Config {
                header_font_size: font_size,
                ..Default::default()
            };
            let colors = ThemeColors::default();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1200.0, 800.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let rect =
                            egui::Rect::from_min_size(ui.min_rect().min, egui::vec2(1150.0, 40.0));
                        let commands = pane_header(
                            ui,
                            rect,
                            &pane,
                            false,
                            true,
                            &PaneHeaderStyle {
                                background: color(colors.header),
                                selection: None,
                                config: &config,
                                colors: &colors,
                                home,
                            },
                        );
                        assert!(commands.is_empty());
                    });
                },
            );
            let icons: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::epaint::Shape::Path(path) if path.points.len() == 3 => Some(path),
                    _ => None,
                })
                .collect();
            assert_eq!(icons.len(), 4);
            let boxes: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::epaint::Shape::Rect(r)
                        if (r.rect.width() - font_size).abs() < 0.01
                            && (r.rect.height() - font_size * 5.0 / 6.0).abs() < 0.01 =>
                    {
                        Some(r)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(boxes.len(), 4);
            let borders: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::epaint::Shape::Rect(r)
                        if r.stroke.width == 1.0
                            && r.rect.height() > 30.0
                            && r.stroke.color == color(colors.divider) =>
                    {
                        Some(r)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(
                borders.len(),
                4,
                "Each terminal tab must have its own boundary"
            );
            for pair in borders.windows(2) {
                assert!(pair[0].rect.right() < pair[1].rect.left());
            }

            for (index, path) in ["~", "~/project-a", "~/project-b", "~/project-c"]
                .iter()
                .enumerate()
            {
                let text = output
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::epaint::Shape::Text(t) if t.galley.job.text == *path => Some(t),
                        _ => None,
                    })
                    .unwrap();
                let points = &icons[index].points;
                if index == 0 {
                    assert!(points[0].x >= 16.0, "Keep 8px padding from the header edge");
                }
                assert!(points[1].x + font_size * 0.6 + 6.0 <= text.pos.x + 0.01);
                assert!(
                    (points[1].y - 28.0).abs() < 0.1,
                    "Icon must be vertically centered"
                );
                assert_eq!(boxes[index].fill, egui::Color32::TRANSPARENT);
                assert_eq!(boxes[index].stroke.width, 1.0);
                assert!((points[1].x - boxes[index].rect.left() - font_size * 0.4).abs() < 0.01);
                let border = borders[index].rect;
                assert!(boxes[index].rect.left() - border.left() >= 7.0);
                assert!(border.right() - (text.pos.x + text.galley.size().x) >= 7.0);
                assert!(
                    text.pos.y >= border.top()
                        && text.pos.y + text.galley.size().y <= border.bottom()
                );
                assert_eq!(icons[index].stroke.width, 1.0);
                assert_eq!(
                    icons[index].stroke.color,
                    egui::epaint::ColorMode::Solid(color(if index == 3 {
                        colors.foreground
                    } else {
                        colors.muted
                    }))
                );
            }
        }
    }
    #[test]
    fn long_paths_are_ellipsized_and_selection_only_spans_the_active_tab() {
        for width in [640.0, 1200.0] {
            for font_size in [12.0, 20.0] {
                let ctx = Context::default();
                let home = Path::new("/home/developer");
                let mut pane = Pane::new(home.join("proyectos/".repeat(20)).join("aplicación"));
                pane.add_tab(home.join("otro-directorio/".repeat(20)).join("terminal"));
                let config = Config {
                    header_font_size: font_size,
                    full_paths: true,
                    ..Default::default()
                };
                let colors = ThemeColors::default();
                for active in 0..2 {
                    pane.active_tab = pane.tabs[active].id;
                    let output = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, 800.0),
                            )),
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                let rect = egui::Rect::from_min_size(
                                    ui.min_rect().min,
                                    egui::vec2(width - 16.0, 40.0),
                                );
                                pane_header(
                                    ui,
                                    rect,
                                    &pane,
                                    false,
                                    true,
                                    &PaneHeaderStyle {
                                        background: color(colors.header),
                                        selection: Some(color(colors.foreground)),
                                        config: &config,
                                        colors: &colors,
                                        home,
                                    },
                                );
                            });
                        },
                    );
                    let borders: Vec<_> = output
                        .shapes
                        .iter()
                        .filter_map(|s| match &s.shape {
                            egui::epaint::Shape::Rect(r)
                                if r.rect.height() > 30.0
                                    && r.stroke.width == 1.0
                                    && r.stroke.color == color(colors.divider) =>
                            {
                                Some(r.rect)
                            }
                            _ => None,
                        })
                        .collect();
                    assert_eq!(borders.len(), 2);
                    for (index, tab) in pane.tabs.iter().enumerate() {
                        assert!(borders[index].width() <= MAX_TERMINAL_TAB_WIDTH);
                        let label = output
                            .shapes
                            .iter()
                            .find_map(|s| match &s.shape {
                                egui::epaint::Shape::Text(t)
                                    if t.galley.job.text == tab.directory.display().to_string() =>
                                {
                                    Some(t)
                                }
                                _ => None,
                            })
                            .unwrap();
                        assert!(label.galley.elided);
                        assert_eq!(label.galley.rows.len(), 1);
                        assert!(label.pos.x + label.galley.size().x < borders[index].right());
                    }
                    let lines: Vec<_> = output
                        .shapes
                        .iter()
                        .filter_map(|s| match &s.shape {
                            egui::epaint::Shape::LineSegment { points, stroke }
                                if stroke.width == 2.0 =>
                            {
                                Some(points)
                            }
                            _ => None,
                        })
                        .collect();
                    assert_eq!(lines.len(), 1);
                    assert!((lines[0][0].x - borders[active].left() + 0.5).abs() < 0.1);
                    assert!((lines[0][1].x - borders[active].right() - 0.5).abs() < 0.1);
                    assert!(lines[0][1].x - lines[0][0].x <= MAX_TERMINAL_TAB_WIDTH);
                }
            }
        }
    }
    #[test]
    fn workspace_sidebar_has_padded_rows_without_redundant_title_and_keeps_selection() {
        let ctx = Context::default();
        let mut manager = WorkspaceManager::default();
        let first = manager.create("Project Alpha".into(), "/tmp".into());
        let second = manager.create(
            "Project Beta with a very long workspace name".into(),
            "/tmp".into(),
        );
        manager.select(first);
        let config = Config::default();
        let colors = ThemeColors::default();
        let input = |events| egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let out = ctx.run(input(Vec::new()), |ctx| {
            chrome(ctx, &manager, &config, &colors);
        });
        let labels: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::epaint::Shape::Text(t) => Some(t),
                _ => None,
            })
            .collect();
        assert!(!labels.iter().any(|t| t.galley.job.text == "WORKSPACES"));
        let a = labels
            .iter()
            .find(|t| t.galley.job.text == "Project Alpha")
            .unwrap();
        let b = labels
            .iter()
            .find(|t| t.galley.job.text.starts_with("Project Beta"))
            .unwrap();
        assert_eq!(a.pos.x, b.pos.x);
        assert!(a.pos.x >= 20.0);
        assert!(a.pos.y + a.galley.size().y + 10.0 < b.pos.y);
        assert!(b.galley.elided);
        assert!(out.shapes.iter().any(|s| matches!(&s.shape,
            egui::epaint::Shape::Rect(r) if r.rect.width()==2.0 && r.fill==color(colors.accent))));
        let pos = egui::pos2(100.0, b.pos.y + b.galley.size().y / 2.0);
        let mut commands = Vec::new();
        let _ = ctx.run(input(vec![egui::Event::PointerMoved(pos)]), |ctx| {
            chrome(ctx, &manager, &config, &colors);
        });
        for pressed in [true, false] {
            let _ = ctx.run(
                input(vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }]),
                |ctx| commands.extend(chrome(ctx, &manager, &config, &colors)),
            );
        }
        assert!(commands
            .iter()
            .any(|command| matches!(command,Command::SelectWorkspace(id) if *id==second)));
    }
    #[test]
    fn generic_messages_expire_at_three_seconds_and_can_be_replaced() {
        let ctx = Context::default();
        let mut toast = None;
        let _ = ctx.run(
            egui::RawInput {
                time: Some(10.0),
                ..Default::default()
            },
            |ctx| {
                let notification = Toast::new(ctx, "Another feature's message");
                assert_eq!(notification.expires_at, 13.0);
                assert!(notification.show(ctx));
                toast = Some(notification);
            },
        );
        let _ = ctx.run(
            egui::RawInput {
                time: Some(12.999),
                ..Default::default()
            },
            |ctx| assert!(toast.as_ref().unwrap().show(ctx)),
        );
        let _ = ctx.run(
            egui::RawInput {
                time: Some(13.0),
                ..Default::default()
            },
            |ctx| {
                assert!(!toast.as_ref().unwrap().show(ctx));
                let replacement = Toast::new(ctx, String::from("Replacement message"));
                assert_eq!(replacement.expires_at, 16.0);
                assert!(replacement.show(ctx));
            },
        );
    }
}
