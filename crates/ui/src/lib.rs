use egui::{Context, RichText};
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
    ClosePane(Uuid),
}
pub fn chrome(ctx: &Context, manager: &WorkspaceManager, sidebar: bool) -> Vec<Command> {
    let mut commands = Vec::new();
    if sidebar {
        egui::SidePanel::left(egui::Id::new(("workspaces", ctx.viewport_id())))
            .default_width(210.0)
            .min_width(150.0)
            .show(ctx, |ui| {
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("‹").weak()).frame(false))
                        .on_hover_text("Toggle sidebar · ⌘B")
                        .clicked()
                    {
                        commands.push(Command::Action(Action::ToggleSidebar));
                    }
                    ui.label(RichText::new("WORKSPACES").small().strong());
                    if ui
                        .add(egui::Button::new(RichText::new("+").weak()).frame(false))
                        .on_hover_text("New workspace · ⌘N")
                        .clicked()
                    {
                        commands.push(Command::Action(Action::NewWorkspace));
                    }
                });
                ui.add_space(8.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, w) in manager.workspaces.iter().enumerate() {
                        let active = manager.active_workspace == Some(w.id);
                        let label = format!("{}  {}", if active { "●" } else { "○" }, w.name);
                        let response = ui.selectable_label(active, label).on_hover_text(format!(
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
                                commands.push(Command::Action(Action::EditWorkspaceDescription));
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
/// Local terminal tabs, not workspace-wide layout tabs. Focus is header-only.
pub fn pane_header(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    pane: &Pane,
    background: egui::Color32,
    multiple_panes: bool,
    enabled: bool,
    home: &Path,
) -> Vec<Command> {
    let mut commands = Vec::new();
    ui.painter().rect_filled(rect, 0.0, background);
    ui.painter().line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 51, 58)),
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
    let controls = if multiple_panes { 48.0 } else { 24.0 };
    let control_rect = egui::Rect::from_min_max(
        egui::pos2((rect.right() - controls).max(rect.left()), rect.top()),
        rect.max,
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(("pane-controls", pane.id))
            .max_rect(control_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
        |ui| {
            if !enabled {
                ui.disable();
            }
            if multiple_panes
                && ui
                    .add(
                        egui::Button::new(RichText::new("×").weak())
                            .small()
                            .frame(false),
                    )
                    .on_hover_text("Close pane · Ctrl+D")
                    .clicked()
            {
                commands.push(Command::ClosePane(pane.id));
            }
            if ui
                .add(egui::Button::new(RichText::new("+").weak()).frame(false))
                .on_hover_text("New terminal · ⌘T")
                .clicked()
            {
                commands.push(Command::NewTab(pane.id));
            }
        },
    );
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
                            let label = tab
                                .directory
                                .strip_prefix(home)
                                .map(|relative| {
                                    if relative.as_os_str().is_empty() {
                                        "~".into()
                                    } else {
                                        format!("~/{}", relative.display())
                                    }
                                })
                                .unwrap_or_else(|_| tab.directory.display().to_string());
                            let text = RichText::new(label).size(12.0).color(if selected {
                                egui::Color32::from_rgb(217, 221, 230)
                            } else {
                                egui::Color32::from_rgb(129, 136, 148)
                            });
                            let response = ui
                                .add(egui::Button::new(text).frame(false))
                                .on_hover_text(tab.directory.display().to_string());
                            if selected && changed {
                                response.scroll_to_me(None);
                            }
                            if response.clicked() {
                                commands.push(Command::SelectTab(pane.id, tab.id));
                            }
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("×").weak())
                                        .small()
                                        .frame(false),
                                )
                                .on_hover_text("Close terminal · ⌘W")
                                .clicked()
                            {
                                commands.push(Command::CloseTab(pane.id, tab.id));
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
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -20.0))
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

#[cfg(test)]
mod toast_tests {
    use super::*;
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
