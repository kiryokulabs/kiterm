//! GPU text and cell painting through egui's native wgpu backend. No workspace dependency.
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, Ui, Vec2};
use kiterm_terminal::{CursorStyle, Snapshot};

pub fn cell_size(ui: &Ui, font_size: f32) -> Vec2 {
    let galley =
        ui.painter()
            .layout_no_wrap("M".into(), FontId::monospace(font_size), Color32::WHITE);
    Vec2::new(
        galley.size().x.ceil(),
        galley.size().y.ceil().max(font_size * 1.3).ceil(),
    )
}
fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}
pub fn paint(ui: &Ui, rect: Rect, cell: Vec2, font_size: f32, snapshot: &Snapshot) {
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, Color32::from_rgb(18, 20, 26));
    for c in &snapshot.cells {
        let pos = rect.min + Vec2::new(c.col as f32 * cell.x, c.row as f32 * cell.y);
        let area = Rect::from_min_size(
            pos,
            Vec2::new(cell.x * if c.wide { 2.0 } else { 1.0 }, cell.y),
        );
        let background = if c.selected {
            Color32::from_rgb(56, 70, 94)
        } else {
            color(c.background)
        };
        painter.rect_filled(area, 0.0, background);
        if !c.text.trim().is_empty() {
            painter.text(
                pos + Vec2::new(0.0, (cell.y - font_size * 1.2).max(0.0) / 2.0),
                Align2::LEFT_TOP,
                &c.text,
                FontId::monospace(font_size),
                color(c.foreground),
            );
        }
        let stroke = Stroke::new(1.0, color(c.foreground));
        if c.underline {
            painter.line_segment(
                [
                    Pos2::new(area.left(), area.bottom() - 2.0),
                    Pos2::new(area.right(), area.bottom() - 2.0),
                ],
                stroke,
            );
        }
        if c.strikeout {
            painter.line_segment([area.left_center(), area.right_center()], stroke);
        }
    }
    if let Some((row, col)) = snapshot.cursor {
        let pos = rect.min + Vec2::new(col as f32 * cell.x, row as f32 * cell.y);
        let area = match snapshot.cursor_shape {
            CursorStyle::Beam => Rect::from_min_size(pos, Vec2::new(2.0, cell.y)),
            CursorStyle::Underline => {
                Rect::from_min_size(pos + Vec2::new(0.0, cell.y - 2.0), Vec2::new(cell.x, 2.0))
            }
            _ => Rect::from_min_size(pos, cell),
        };
        painter.rect_stroke(
            area,
            0.0,
            Stroke::new(1.3, Color32::from_rgb(180, 203, 237)),
            egui::StrokeKind::Inside,
        );
    }
}
