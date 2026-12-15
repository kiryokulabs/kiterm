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
    MoveWorkspace { id: Uuid, target: Uuid, after: bool },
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
    let workspace_hints = ctx.input(|input| {
        if input.focused && input.viewport().focused.unwrap_or(true) {
            kiterm_keybindings::held_workspace_hints(&config.keybindings, input.modifiers)
        } else {
            Vec::new()
        }
    });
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
                    .inner_margin(egui::Margin {
                        left: 8,
                        right: 8,
                        top: 0,
                        bottom: 8,
                    })
                    .stroke(egui::Stroke::new(1.0_f32, color(colors.divider))),
            )
            .show(ctx, |ui| {
                ui.style_mut().override_font_id =
                    Some(egui::FontId::proportional(config.sidebar_font_size));
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (action, tooltip) in [
                            (Action::ToggleSidebar, "Toggle sidebar"),
                            (Action::NewWorkspace, "New workspace"),
                            (Action::ToggleAiUsage, "AI usage"),
                            (Action::ToggleGitPanel, "Git activity"),
                        ] {
                            if sidebar_control(ui, action, tooltip, config, colors) {
                                commands.push(Command::Action(action));
                            }
                        }
                    });
                });
                ui.add_space(4.0);
                let font_size = (config.sidebar_font_size - 2.0).max(8.0);
                let bold = egui::FontFamily::Name("sidebar-bold".into());
                let family = if ctx.fonts(|fonts| fonts.families().contains(&bold)) {
                    bold
                } else {
                    egui::FontFamily::Proportional
                };
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (i, w) in manager.workspaces.iter().enumerate() {
                            let active = manager.active_workspace == Some(w.id);
                            let height = font_size
                                + if config.density == kiterm_config::Density::Comfortable {
                                    16.0
                                } else {
                                    12.0
                                };
                            let (row, response) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), height),
                                egui::Sense::click_and_drag(),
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
                            let hint = workspace_hints
                                .iter()
                                .find(|(number, _)| *number < 9 && usize::from(*number) == i + 1)
                                .or_else(|| {
                                    if i + 1 == manager.workspaces.len() {
                                        workspace_hints.iter().find(|(number, _)| *number == 9)
                                    } else {
                                        None
                                    }
                                });
                            let mut job = egui::text::LayoutJob::simple(
                                w.name.clone(),
                                egui::FontId::new(font_size, family.clone()),
                                text_color,
                                (row.width() - 24.0 - if hint.is_some() { 24.0 } else { 0.0 })
                                    .max(0.0),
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
                            if let Some((_, number)) = hint {
                                ui.painter().with_clip_rect(row).text(
                                    egui::pos2(row.right() - 8.0, row.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    number,
                                    egui::FontId::monospace(font_size),
                                    color(colors.muted),
                                );
                            }
                            let mut select_actions = Vec::new();
                            if i < 8 {
                                select_actions.push(Action::SelectWorkspace((i + 1) as u8));
                            }
                            if i + 1 == manager.workspaces.len() {
                                select_actions.push(Action::SelectWorkspace(9));
                            }
                            let response = response.on_hover_text(kiterm_keybindings::action_hint(
                                &config.keybindings,
                                &select_actions,
                                &format!(
                                    "{}\n{}\n{} terminals",
                                    w.directory.display(),
                                    w.description,
                                    w.panes.iter().map(|p| p.tabs.len()).sum::<usize>()
                                ),
                            ));
                            response.dnd_set_drag_payload(w.id);
                            if let Some(source) = response
                                .dnd_hover_payload::<Uuid>()
                                .filter(|id| **id != w.id)
                            {
                                let after = ctx
                                    .pointer_hover_pos()
                                    .is_some_and(|pos| pos.y > row.center().y);
                                let y = if after { row.bottom() } else { row.top() };
                                ui.painter().line_segment(
                                    [egui::pos2(row.left(), y), egui::pos2(row.right(), y)],
                                    egui::Stroke::new(2.0_f32, color(colors.accent)),
                                );
                                if response.dnd_release_payload::<Uuid>().is_some() {
                                    commands.push(Command::MoveWorkspace {
                                        id: *source,
                                        target: w.id,
                                        after,
                                    });
                                }
                            }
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
        let panel = egui::SidePanel::left(egui::Id::new(("collapsed-sidebar", ctx.viewport_id())))
            .exact_width(44.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .fill(color(colors.sidebar))
                    .inner_margin(egui::Margin {
                        left: 6,
                        right: 6,
                        top: 1,
                        bottom: 9,
                    })
                    .stroke(egui::Stroke::NONE),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - 24.0) / 2.0).max(0.0));
                    if sidebar_control(ui, Action::ToggleSidebar, "Show sidebar", config, colors) {
                        commands.push(Command::Action(Action::ToggleSidebar));
                    }
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (i, w) in manager.workspaces.iter().enumerate() {
                            let active = manager.active_workspace == Some(w.id);
                            let (row, response) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 28.0),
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
                                    color(if active {
                                        colors.accent
                                    } else {
                                        colors.foreground
                                    })
                                    .gamma_multiply(if active { 0.13 } else { 0.05 }),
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
                            let hint = workspace_hints
                                .iter()
                                .find(|(number, _)| *number < 9 && usize::from(*number) == i + 1)
                                .or_else(|| {
                                    if i + 1 == manager.workspaces.len() {
                                        workspace_hints.iter().find(|(number, _)| *number == 9)
                                    } else {
                                        None
                                    }
                                });
                            let center = row.center()
                                - egui::vec2(if hint.is_some() { 4.0 } else { 0.0 }, 0.0);
                            // Stacked windows identify a workspace, distinct from the terminal icon.
                            let icon = egui::Rect::from_center_size(
                                center + egui::vec2(-1.0, 1.0),
                                egui::vec2(12.0, 9.0),
                            );
                            let stroke = egui::Stroke::new(
                                1.0_f32,
                                color(if active {
                                    colors.foreground
                                } else {
                                    colors.muted
                                }),
                            );
                            ui.painter().add(egui::Shape::line(
                                vec![
                                    icon.left_top() + egui::vec2(3.0, -3.0),
                                    icon.right_top() + egui::vec2(3.0, -3.0),
                                    icon.right_bottom() + egui::vec2(3.0, -3.0),
                                ],
                                stroke,
                            ));
                            ui.painter()
                                .rect_stroke(icon, 1.0, stroke, egui::StrokeKind::Inside);
                            if let Some((_, number)) = hint {
                                ui.painter().with_clip_rect(row).text(
                                    egui::pos2(row.right() - 1.0, row.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    number,
                                    egui::FontId::monospace(10.0),
                                    color(colors.muted),
                                );
                            }
                            let mut actions = Vec::new();
                            if i < 8 {
                                actions.push(Action::SelectWorkspace((i + 1) as u8));
                            }
                            if i + 1 == manager.workspaces.len() {
                                actions.push(Action::SelectWorkspace(9));
                            }
                            if response
                                .on_hover_text(kiterm_keybindings::action_hint(
                                    &config.keybindings,
                                    &actions,
                                    &format!("{}\n{}", w.name, w.directory.display()),
                                ))
                                .clicked()
                            {
                                commands.push(Command::SelectWorkspace(w.id));
                            }
                        }
                    });
            });
        ctx.layer_painter(panel.response.layer_id)
            .with_clip_rect(panel.response.rect)
            .vline(
                panel.response.rect.right() - 0.5,
                panel.response.rect.y_range(),
                egui::Stroke::new(1.0_f32, color(colors.divider)),
            );
    }
    commands
}

fn sidebar_control(
    ui: &mut egui::Ui,
    action: Action,
    tooltip: &str,
    config: &Config,
    colors: &ThemeColors,
) -> bool {
    let (area, response) = ui.allocate_exact_size(
        egui::vec2(24.0, config.header_height() - 2.0),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(area.shrink(2.0), 2.0, ui.visuals().widgets.hovered.bg_fill);
    }
    let tint = color(if response.hovered() {
        colors.foreground
    } else {
        colors.muted
    });
    let stroke = egui::Stroke::new(1.0_f32, tint);
    if matches!(action, Action::ToggleAiUsage | Action::ToggleGitPanel) {
        let icon = egui::Rect::from_center_size(area.center(), egui::vec2(14.0, 14.0));
        if action == Action::ToggleAiUsage {
            ai_usage::draw_ai_icon(painter, icon, tint, 1.0);
        } else {
            git_panel::draw_git_icon(painter, icon, tint, 1.0);
        }
    } else {
        let icon = egui::Rect::from_center_size(area.center(), egui::vec2(12.0, 10.0));
        painter.rect_stroke(icon, 1.0, stroke, egui::StrokeKind::Inside);
        let point = |x, y| icon.min + egui::vec2(icon.width() * x, icon.height() * y);
        if action == Action::ToggleSidebar {
            painter.line_segment([point(0.3, 0.0), point(0.3, 1.0)], stroke);
            painter.add(egui::Shape::line(
                vec![point(0.75, 0.3), point(0.55, 0.5), point(0.75, 0.7)],
                stroke,
            ));
        } else {
            painter.add(egui::Shape::line(
                vec![point(0.2, 0.3), point(0.4, 0.5), point(0.2, 0.7)],
                stroke,
            ));
            painter.line_segment([point(0.55, 0.7), point(0.8, 0.7)], stroke);
        }
    }
    response
        .on_hover_text(kiterm_keybindings::action_hint(
            &config.keybindings,
            &[action],
            tooltip,
        ))
        .clicked()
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
        egui::Stroke::new(1.0_f32, color(colors.divider)),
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
                    (Action::SplitDown, "Split down"),
                    (Action::SplitRight, "Split right"),
                    (Action::NewTab, "New terminal"),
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
                    let stroke = egui::Stroke::new(1.0_f32, tint);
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
                    if response
                        .on_hover_text(kiterm_keybindings::action_hint(
                            &config.keybindings,
                            &[action],
                            tooltip,
                        ))
                        .clicked()
                    {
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
    let shares_sidebar_edge =
        !config.sidebar_visible && (rect.left() - ui.clip_rect().left()).abs() < 0.5;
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
                            let label = if let Some(remote) = &tab.remote {
                                remote.clone()
                            } else if config.full_paths {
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
                            if shares_sidebar_edge
                                && (button.response.rect.left() - rect.left()).abs() < 0.5
                            {
                                // The rail already owns this boundary. Keep the other tab edges.
                                let border = button.response.rect.shrink(1.0);
                                let stroke = egui::Stroke::new(1.0_f32, color(colors.divider));
                                ui.painter().line_segment(
                                    [egui::pos2(rect.left(), border.top()), border.right_top()],
                                    stroke,
                                );
                                ui.painter().line_segment(
                                    [border.right_top(), border.right_bottom()],
                                    stroke,
                                );
                                ui.painter().line_segment(
                                    [
                                        border.right_bottom(),
                                        egui::pos2(rect.left(), border.bottom()),
                                    ],
                                    stroke,
                                );
                            } else {
                                ui.painter().rect_stroke(
                                    button.response.rect.shrink(0.5),
                                    1.0,
                                    egui::Stroke::new(1.0_f32, color(colors.divider)),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if selected {
                                if let Some(tint) = selection {
                                    ui.painter().line_segment(
                                        [
                                            button.response.rect.left_top() + egui::vec2(0.0, 1.0),
                                            button.response.rect.right_top() + egui::vec2(0.0, 1.0),
                                        ],
                                        egui::Stroke::new(2.0_f32, *tint),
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
                                let stroke = egui::Stroke::new(1.0_f32, tint);
                                painter.rect_stroke(icon, 1.0, stroke, egui::StrokeKind::Inside);
                                painter.add(egui::Shape::line(
                                    vec![point(0.2, 0.3), point(0.4, 0.5), point(0.2, 0.7)],
                                    stroke,
                                ));
                                painter.line_segment([point(0.55, 0.7), point(0.8, 0.7)], stroke);
                            }
                            let response = button.response.on_hover_text(
                                tab.remote
                                    .clone()
                                    .unwrap_or_else(|| tab.directory.display().to_string()),
                            );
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
    #[test]
    fn sidebar_header_uses_left_aligned_vector_icons_and_keeps_both_actions() {
        let ctx = Context::default();
        let mut manager = WorkspaceManager::default();
        manager.create("Project".into(), "/tmp".into());
        let config = Config::default();
        let colors = ThemeColors::default();
        let render = |events: Vec<egui::Event>| {
            let mut commands = Vec::new();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 600.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| commands = chrome(ctx, &manager, &config, &colors),
            );
            (output, commands)
        };
        render(vec![]);
        let output = render(vec![]).0;
        let mut icons: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(shape)
                    if shape.rect.size() == egui::vec2(12.0, 10.0) && shape.stroke.width == 1.0 =>
                {
                    Some(shape.rect)
                }
                _ => None,
            })
            .collect();
        icons.sort_by(|a, b| a.center().x.total_cmp(&b.center().x));
        assert_eq!(icons.len(), 2);
        let sidebar = egui::containers::panel::PanelState::load(
            &ctx,
            egui::Id::new(("workspaces", ctx.viewport_id())),
        )
        .unwrap()
        .rect;
        assert!(
            icons
                .iter()
                .all(|icon| icon.left() > sidebar.left() + 8.0
                    && icon.right() < sidebar.left() + 60.0)
        );
        assert_eq!(
            icons[0].center().y,
            sidebar.top() + config.header_height() / 2.0
        );
        assert_eq!(icons[0].center().y, icons[1].center().y);
        assert!(!output.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="+"||t.galley.job.text=="‹")));
        for (icon, action) in icons
            .iter()
            .zip([Action::ToggleSidebar, Action::NewWorkspace])
        {
            let pos = icon.center();
            render(vec![egui::Event::PointerMoved(pos)]);
            let mut commands = Vec::new();
            for pressed in [true, false] {
                commands.extend(
                    render(vec![egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }])
                    .1,
                );
            }
            assert!(commands
                .iter()
                .any(|command| matches!(command,Command::Action(value) if *value==action)));
        }
    }
    #[test]
    fn sidebar_controls_align_with_pane_header_at_different_header_sizes() {
        for (density, header_font_size, ui_font_size) in [
            (kiterm_config::Density::Compact, 12.0, 14.0),
            (kiterm_config::Density::Comfortable, 12.0, 14.0),
            (kiterm_config::Density::Compact, 24.0, 28.0),
        ] {
            let ctx = Context::default();
            let config = Config {
                density,
                header_font_size,
                ui_font_size,
                ..Default::default()
            };
            let colors = ThemeColors::default();
            let mut manager = WorkspaceManager::default();
            manager.create("Project".into(), "/tmp".into());
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 600.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    chrome(ctx, &manager, &config, &colors);
                },
            );
            let icons: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect.rect.size() == egui::vec2(12.0, 10.0)
                            && rect.stroke.width == 1.0 =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(icons.len(), 2);
            for icon in icons {
                assert_eq!(icon.center().y, config.header_height() / 2.0);
                assert!(icon.left() < 60.0);
            }
        }
    }
    #[test]
    fn workspace_badges_follow_modifiers_custom_bindings_focus_and_sidebar_visibility() {
        fn render(
            ctx: &Context,
            manager: &WorkspaceManager,
            config: &Config,
            modifiers: egui::Modifiers,
            focused: bool,
        ) -> egui::FullOutput {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 600.0),
                    )),
                    modifiers,
                    focused,
                    ..Default::default()
                },
                |ctx| {
                    chrome(ctx, manager, config, &ThemeColors::default());
                },
            )
        }
        fn badges(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
            output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(text) if text.galley.job.text.parse::<u8>().is_ok() => {
                        Some((
                            text.galley.job.text.clone(),
                            egui::Rect::from_min_size(text.pos, text.galley.size()),
                        ))
                    }
                    _ => None,
                })
                .collect()
        }
        let ctx = Context::default();
        let mut manager = WorkspaceManager::default();
        let first = manager.create(
            "Project Alpha with a long name that must be truncated".into(),
            "/tmp".into(),
        );
        for n in 2..=10 {
            manager.create(format!("Project {n}"), "/tmp".into());
        }
        let last = manager.workspaces.last().unwrap().id;
        let mut config = Config::default();
        // Derive the workspace-hint modifiers from the platform's own table:
        // ⌘ on macOS, Ctrl+Shift on Linux. Hardcoding one shape breaks the other.
        let cmd = kiterm_keybindings::binding_for(
            &config.keybindings,
            kiterm_keybindings::Action::SelectWorkspace(1),
        )
        .expect("defaults bind workspace selection")
        .1;
        assert!(badges(&render(
            &ctx,
            &manager,
            &config,
            egui::Modifiers::NONE,
            true
        ))
        .is_empty());
        let output = render(&ctx, &manager, &config, cmd, true);
        let shown = badges(&output);
        assert_eq!(
            shown
                .iter()
                .map(|(text, _)| text.as_str())
                .collect::<Vec<_>>(),
            vec!["1", "2", "3", "4", "5", "6", "7", "8", "9"]
        );
        let last_name = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(text) if text.galley.job.text == "Project 10" => {
                    Some(text.pos.y + text.galley.size().y / 2.0)
                }
                _ => None,
            })
            .unwrap();
        assert!(
            (shown.last().unwrap().1.center().y - last_name).abs() < 1.0,
            "9 must identify the last workspace, not the ninth"
        );
        let name = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(text) if text.galley.job.text.starts_with("Project Alpha") => {
                    Some(text)
                }
                _ => None,
            })
            .unwrap();
        assert!(name.galley.elided);
        assert!(name.pos.x + name.galley.size().x < shown[0].1.left() - 4.0);
        assert!(badges(&render(
            &ctx,
            &manager,
            &config,
            egui::Modifiers::NONE,
            true
        ))
        .is_empty());
        assert!(badges(&render(
            &ctx,
            &manager,
            &config,
            egui::Modifiers::CTRL,
            true
        ))
        .is_empty());
        for binding in &mut config.keybindings {
            if let Action::SelectWorkspace(n) = binding.action {
                binding.shortcut = format!("Option+{n}");
            }
        }
        assert!(badges(&render(&ctx, &manager, &config, cmd, true)).is_empty());
        assert_eq!(
            badges(&render(&ctx, &manager, &config, egui::Modifiers::ALT, true)).len(),
            9
        );
        assert!(badges(&render(
            &ctx,
            &manager,
            &config,
            egui::Modifiers::ALT,
            false
        ))
        .is_empty());
        manager.reorder(first, last, true);
        let output = render(&ctx, &manager, &config, egui::Modifiers::ALT, true);
        let shown = badges(&output);
        let last_name = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(text) if text.galley.job.text.starts_with("Project Alpha") => {
                    Some(text.pos.y + text.galley.size().y / 2.0)
                }
                _ => None,
            })
            .unwrap();
        assert!((shown.last().unwrap().1.center().y - last_name).abs() < 1.0);
        config.sidebar_visible = false;
        assert_eq!(
            badges(&render(&ctx, &manager, &config, egui::Modifiers::ALT, true)).len(),
            9
        );
    }
    #[test]
    fn collapsed_sidebar_has_selectable_workspace_icons_and_the_same_toggle_glyph() {
        let ctx = Context::default();
        let mut manager = WorkspaceManager::default();
        manager.create("A".into(), "/tmp".into());
        let b = manager.create("B".into(), "/tmp".into());
        let c = manager.create("C".into(), "/tmp".into());
        manager.select(b);
        let colors = ThemeColors::default();
        let mut config = Config {
            sidebar_visible: false,
            ..Default::default()
        };
        let render = |config: &Config, events| {
            let mut commands = Vec::new();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 600.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| commands = chrome(ctx, &manager, config, &colors),
            );
            (output, commands)
        };
        render(&config, vec![]);
        let output = render(&config, vec![]).0;
        let icons: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(rect) if rect.rect.size() == egui::vec2(12.0, 9.0) => Some(rect),
                _ => None,
            })
            .collect();
        assert_eq!(icons.len(), 3);
        assert_eq!(icons[1].stroke.color, color(colors.foreground));
        let rail = egui::containers::panel::PanelState::load(
            &ctx,
            egui::Id::new(("collapsed-sidebar", ctx.viewport_id())),
        )
        .unwrap()
        .rect;
        assert_eq!(rail.width(), 44.0);
        assert!(icons.iter().all(|icon| rail.contains_rect(icon.rect)));
        let toggle = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(rect) if rect.rect.size() == egui::vec2(12.0, 10.0) => {
                    Some(rect.rect)
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(toggle.center().y, config.header_height() / 2.0);
        assert!(!output
            .shapes
            .iter()
            .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="›")));
        for (pos, workspace) in [(icons[2].rect.center(), Some(c)), (toggle.center(), None)] {
            render(&config, vec![egui::Event::PointerMoved(pos)]);
            let mut commands = Vec::new();
            for pressed in [true, false] {
                commands.extend(
                    render(
                        &config,
                        vec![egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        }],
                    )
                    .1,
                );
            }
            if let Some(id) = workspace {
                assert!(commands.iter().any(
                    |command| matches!(command,Command::SelectWorkspace(value) if *value==id)
                ));
            } else {
                assert!(commands
                    .iter()
                    .any(|command| matches!(command, Command::Action(Action::ToggleSidebar))));
            }
        }
        config.sidebar_visible = true;
        let expanded = render(&config, vec![]).0;
        let expanded_toggle = expanded
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(rect) if rect.rect.size() == egui::vec2(12.0, 10.0) => {
                    Some(rect.rect)
                }
                _ => None,
            })
            .min_by(|a, b| a.left().total_cmp(&b.left()))
            .unwrap();
        let glyph = |output: &egui::FullOutput, rect: egui::Rect| {
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Path(path)
                        if path.points.len() == 3
                            && path.points.iter().all(|p| rect.contains(*p)) =>
                    {
                        Some(
                            path.points
                                .iter()
                                .map(|point| *point - rect.min)
                                .collect::<Vec<_>>(),
                        )
                    }
                    _ => None,
                })
                .unwrap()
        };
        let collapsed_glyph = glyph(&output, toggle);
        let expanded_glyph = glyph(&expanded, expanded_toggle);
        for (a, b) in collapsed_glyph.iter().zip(expanded_glyph) {
            assert!((*a - b).length() < 0.01);
        }
    }
    #[test]
    fn collapsed_sidebar_divider_is_one_thin_stroke() {
        let ctx = Context::default();
        let config = Config {
            sidebar_visible: false,
            ..Default::default()
        };
        let manager = WorkspaceManager::default();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                ..Default::default()
            },
            |ctx| {
                chrome(ctx, &manager, &config, &ThemeColors::default());
            },
        );
        let rail = egui::containers::panel::PanelState::load(
            &ctx,
            egui::Id::new(("collapsed-sidebar", ctx.viewport_id())),
        )
        .unwrap()
        .rect;
        let strokes: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.stroke.width > 0.0
                        && rect.rect.height() > 100.0
                        && (rect.rect.right() - rail.right()).abs() <= 1.0 =>
                {
                    Some(rect.stroke.width)
                }
                egui::Shape::LineSegment { points, stroke }
                    if stroke.width > 0.0
                        && (points[0].x - points[1].x).abs() < 0.1
                        && (points[0].x - rail.right()).abs() <= 1.0
                        && (points[0].y - points[1].y).abs() > 100.0 =>
                {
                    Some(stroke.width)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            strokes,
            vec![1.0],
            "The rail must paint exactly one divider stroke"
        );
    }
}
