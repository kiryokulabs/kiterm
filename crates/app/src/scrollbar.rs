use anyhow::Result;
use egui::{Color32, Id, Rect, Sense, Ui};
use kiterm_terminal::{ScrollState, Session};
use uuid::Uuid;

#[derive(Clone, Default)]
struct State {
    offset: usize,
    activity: Option<f64>,
    grab: Option<f32>,
}
fn track(rect: Rect) -> Rect {
    Rect::from_min_max(
        egui::pos2((rect.right() - 10.0).max(rect.left()), rect.top() + 4.0),
        egui::pos2(
            rect.right() - 2.0,
            (rect.bottom() - 4.0).max(rect.top() + 4.0),
        ),
    )
}
fn thumb(rect: Rect, scroll: ScrollState) -> Rect {
    let track = track(rect);
    let height = (track.height() * scroll.rows as f32
        / (scroll.rows + scroll.history).max(1) as f32)
        .max(18.0)
        .min(track.height());
    let fraction = 1.0 - scroll.offset.min(scroll.history) as f32 / scroll.history.max(1) as f32;
    Rect::from_min_size(
        egui::pos2(
            track.center().x - 1.5,
            track.top() + fraction * (track.height() - height),
        ),
        egui::vec2(3.0, height),
    )
}
fn opacity(activity: Option<f64>, now: f64) -> f32 {
    activity.map_or(0.0, |time| {
        ((1.3 - (now - time)) / 0.3).clamp(0.0, 1.0) as f32
    })
}
/// Interaction only: paint later so terminal cell backgrounds cannot cover the overlay.
pub(super) fn interact(
    ui: &mut Ui,
    id: Uuid,
    rect: Rect,
    session: &mut Session,
) -> Result<(bool, f32)> {
    let key = Id::new(("terminal-scrollbar", id));
    let now = ui.input(|i| i.time);
    let scroll = session.scroll_state()?;
    let mut state = ui
        .ctx()
        .data_mut(|data| data.get_temp::<State>(key))
        .unwrap_or_default();
    if scroll.history == 0 {
        ui.ctx().data_mut(|data| data.remove::<State>(key));
        return Ok((false, 0.0));
    }
    let wheeling = ui.input(|i| {
        i.smooth_scroll_delta.y != 0.0 && i.pointer.hover_pos().is_some_and(|p| rect.contains(p))
    });
    if scroll.offset != state.offset || wheeling {
        state.activity = Some(now);
    }
    state.offset = scroll.offset;
    let mut used = false;
    if opacity(state.activity, now) > 0.0 || state.grab.is_some() {
        let response = ui.interact(track(rect), key, Sense::click_and_drag());
        let thumb = thumb(rect, scroll);
        used = response.hovered() || response.dragged() || response.clicked();
        if response.drag_started() {
            let press = ui
                .input(|i| i.pointer.press_origin())
                .unwrap_or(thumb.center());
            state.grab = Some((press.y - thumb.top()).clamp(0.0, thumb.height()));
        }
        if response.hovered() || response.dragged() || response.drag_stopped() {
            state.activity = Some(now);
        }
        if response.dragged() || response.clicked() {
            if let Some(pos) = response.interact_pointer_pos() {
                if response.dragged() || !thumb.contains(pos) {
                    let travel = track(rect).height() - thumb.height();
                    let grab = state.grab.unwrap_or(thumb.height() / 2.0);
                    let fraction =
                        ((pos.y - grab - track(rect).top()) / travel.max(1.0)).clamp(0.0, 1.0);
                    session
                        .scroll_to(((1.0 - fraction) * scroll.history as f32).round() as usize)?;
                    state.offset = session.scroll_state()?.offset;
                    state.activity = Some(now);
                    ui.ctx().request_repaint();
                }
            }
        }
        if response.drag_stopped() {
            state.grab = None;
        }
    }
    let alpha = opacity(state.activity, now);
    if alpha > 0.0 {
        let age = now - state.activity.unwrap_or(now);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(if age < 1.0 {
                1.0 - age
            } else {
                1.0 / 60.0
            }));
    }
    ui.ctx().data_mut(|data| data.insert_temp(key, state));
    Ok((used, alpha))
}
pub(super) fn paint(ui: &Ui, rect: Rect, scroll: ScrollState, color: Color32, alpha: f32) {
    if alpha > 0.0 && scroll.history > 0 {
        ui.painter().with_clip_rect(rect).rect_filled(
            thumb(rect, scroll),
            1.5,
            color.gamma_multiply(alpha * 0.55),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thumb_is_thin_proportional_and_has_correct_top_bottom_positions() {
        let rect = Rect::from_min_size(egui::pos2(20.0, 40.0), egui::vec2(300.0, 200.0));
        let bottom = thumb(
            rect,
            ScrollState {
                history: 1000,
                offset: 0,
                rows: 40,
            },
        );
        let top = thumb(
            rect,
            ScrollState {
                history: 1000,
                offset: 1000,
                rows: 40,
            },
        );
        assert_eq!(bottom.width(), 3.0);
        assert_eq!(bottom.height(), 18.0);
        assert_eq!(bottom.bottom(), track(rect).bottom());
        assert_eq!(top.top(), track(rect).top());
        assert!(rect.contains_rect(bottom) && rect.contains_rect(top));
        let short = thumb(
            rect,
            ScrollState {
                history: 40,
                offset: 0,
                rows: 40,
            },
        );
        assert_eq!(short.height(), track(rect).height() / 2.0);
    }
    #[test]
    fn scrollbar_starts_hidden_and_fades_without_permanent_animation() {
        assert_eq!(opacity(None, 0.0), 0.0);
        assert_eq!(opacity(Some(1.0), 1.5), 1.0);
        assert!((opacity(Some(1.0), 2.15) - 0.5).abs() < 0.001);
        assert_eq!(opacity(Some(1.0), 2.4), 0.0);
    }
}
