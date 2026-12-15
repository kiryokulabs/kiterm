use super::*;
#[derive(Default)]
pub(super) struct Search {
    pub query: String,
    pub focus: bool,
    pub editing: bool,
    pub rect: Option<egui::Rect>,
    result: Option<bool>,
    error: Option<String>,
}
impl App {
    pub(super) fn search_bar(&mut self, ui: &mut egui::Ui, pane: Uuid, rect: egui::Rect) {
        if self.blocked() || self.active_pane() != Some(pane) {
            return;
        }
        let Some(id) = self.active_terminal() else {
            return;
        };
        let Some(state) = self.searches.get_mut(&id) else {
            return;
        };
        let width = (rect.width() - 12.0).clamp(0.0, 360.0);
        let pos = egui::pos2(rect.right() - width - 6.0, rect.top() + 6.0);
        let mut close = false;
        let mut next = None;
        let response = egui::Area::new(egui::Id::new(("pane-search", id)))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .default_size(egui::vec2(width, 60.0))
            .constrain_to(rect)
            .show(ui.ctx(), |ui| {
                ui.set_width(width);
                ui.style_mut().override_font_id = Some(egui::FontId::proportional(11.5));
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                egui::Frame::NONE
                    .fill(ui_color(self.appearance.header))
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        ui_color(self.appearance.divider),
                    ))
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let edit_id = egui::Id::new(("pane-search-input", id));
                            if state.focus {
                                ui.memory_mut(|m| m.request_focus(edit_id));
                            }
                            if ui.input_mut(|i| {
                                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
                            }) {
                                close = true;
                            }
                            if ui.input_mut(|i| {
                                i.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter)
                            }) {
                                next = Some((true, false));
                            } else if ui.input_mut(|i| {
                                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                            }) {
                                next = Some((false, false));
                            }
                            let edit = ui.add(
                                egui::TextEdit::singleline(&mut state.query)
                                    .id(egui::Id::new(("pane-search-input", id)))
                                    .hint_text("Find in terminal")
                                    .char_limit(1024)
                                    .desired_width((width - 120.0).max(16.0)),
                            );
                            state.editing = edit.has_focus();
                            if state.editing {
                                state.focus = false;
                            }
                            if edit.changed() {
                                next = Some((false, true));
                            }
                            for (index, hint) in [
                                "Previous match · Shift+Enter",
                                "Next match · Enter",
                                "Close search · Esc",
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let (button_rect, button) = ui.allocate_exact_size(
                                    egui::vec2(20.0, 18.0),
                                    egui::Sense::click(),
                                );
                                let button = button.on_hover_text(hint);
                                let visuals = ui.style().interact(&button);
                                ui.painter().rect(
                                    button_rect,
                                    visuals.corner_radius,
                                    visuals.weak_bg_fill,
                                    visuals.bg_stroke,
                                    egui::StrokeKind::Inside,
                                );
                                let center = button_rect.center();
                                let stroke = visuals.fg_stroke;
                                if index < 2 {
                                    let dy = if index == 0 { 1.5 } else { -1.5 };
                                    ui.painter().add(egui::Shape::line(
                                        vec![
                                            center + egui::vec2(-3.0, dy),
                                            center + egui::vec2(0.0, -dy),
                                            center + egui::vec2(3.0, dy),
                                        ],
                                        stroke,
                                    ));
                                } else {
                                    for dy in [-2.5, 2.5] {
                                        ui.painter().line_segment(
                                            [
                                                center + egui::vec2(-2.5, dy),
                                                center + egui::vec2(2.5, -dy),
                                            ],
                                            stroke,
                                        );
                                    }
                                }
                                if button.clicked() {
                                    if index == 2 {
                                        close = true;
                                    } else {
                                        next = Some((index == 0, false));
                                    }
                                }
                            }
                        });
                        if let Some(error) = &state.error {
                            ui.colored_label(egui::Color32::LIGHT_RED, error);
                        } else if !state.query.is_empty() {
                            ui.weak(match state.result {
                                Some(true) => "Match highlighted",
                                Some(false) => "No matches",
                                None => "Searching…",
                            });
                        }
                    });
            });
        state.rect = Some(response.response.rect);
        if let Some((backwards, restart)) = next {
            state.focus = true;
            if let Some(session) = self.sessions.get_mut(&id) {
                match session.find(&state.query, backwards, restart) {
                    Ok(found) => {
                        state.result = Some(found);
                        state.error = None;
                    }
                    Err(error) => state.error = Some(format!("Search unavailable: {error}")),
                }
            }
            ui.ctx().request_repaint();
        }
        if close {
            self.searches.remove(&id);
            if let Some(session) = self.sessions.get_mut(&id) {
                let result = session.clear_search();
                self.report(result);
            }
            ui.ctx().memory_mut(|memory| {
                memory.surrender_focus(egui::Id::new(("pane-search-input", id)))
            });
            ui.ctx().request_repaint();
        }
    }
}
