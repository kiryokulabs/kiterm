//! GPU text and cell painting through egui's native wgpu backend. No workspace dependency.
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, Ui, Vec2};
use kiterm_terminal::{CursorStyle, Snapshot};

/// Embedded fallback keeps prompt icons working on machines without Nerd Fonts.
pub fn fonts(primary: Option<(Vec<u8>, u32)>) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "kiterm-nerd".into(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../../../assets/fonts/HackNerdFontMono-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "kiterm-marks".into(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../../../assets/fonts/KitermMarks.ttf"
        ))),
    );
    let monospace = fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default();
    monospace.insert(0, "kiterm-nerd".into());
    monospace.push("kiterm-marks".into());
    if let Some((bytes, index)) = primary {
        let mut font = egui::FontData::from_owned(bytes);
        font.index = index;
        fonts
            .font_data
            .insert("terminal".into(), std::sync::Arc::new(font));
        monospace.insert(0, "terminal".into());
    }
    let preview = monospace.clone();
    fonts
        .families
        .insert(egui::FontFamily::Name("settings-preview".into()), preview);
    fonts
}

pub fn fonts_with_ui(
    primary: Option<(Vec<u8>, u32)>,
    interface: Option<(Vec<u8>, u32)>,
) -> egui::FontDefinitions {
    let mut definitions = fonts(primary);
    if let Some((bytes, index)) = interface {
        let mut data = egui::FontData::from_owned(bytes);
        data.index = index;
        definitions
            .font_data
            .insert("interface".into(), std::sync::Arc::new(data));
        definitions
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "interface".into());
    }
    definitions
}
#[derive(Clone)]
pub struct PaintStyle {
    pub cursor_visible: bool,
    pub font: FontId,
    pub background: [u8; 3],
    pub selection_background: [u8; 3],
    pub selection_foreground: [u8; 3],
    pub cursor: [u8; 3],
}

pub fn cell_size(ui: &Ui, font_size: f32) -> Vec2 {
    cell_size_spaced(ui, &FontId::monospace(font_size), 0.0, 0.0)
}
pub fn cell_size_spaced(ui: &Ui, font: &FontId, line_spacing: f32, character_spacing: f32) -> Vec2 {
    let galley = ui
        .painter()
        .layout_no_wrap("M".into(), font.clone(), Color32::WHITE);
    Vec2::new(
        galley.size().x.ceil() + character_spacing,
        galley.size().y.ceil().max(font.size * 1.3).ceil() + line_spacing,
    )
}

fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}
/// A single default-background layer is painted by the caller. Repainting it
/// here (or in every default-colored cell) would hide compositor transparency.
pub fn background_color(rgb: [u8; 3], opacity: f32) -> Color32 {
    let [r, g, b] = rgb;
    Color32::from_rgba_unmultiplied(r, g, b, (opacity.clamp(0.0, 1.0) * 255.0).round() as u8)
}

// Alacritty stores zero-width marks after the base character. Some monospace
// fonts give those marks a full advance: anchor every mark after the base,
// rather than letting multiple accents march into neighboring terminal cells.
fn paint_cell_text(painter: &egui::Painter, pos: Pos2, text: &str, font: &FontId, color: Color32) {
    let mut chars = text.chars();
    let Some(base) = chars.next() else { return };
    let galley = painter.layout_no_wrap(base.to_string(), font.clone(), color);
    let advance = galley
        .rows
        .first()
        .and_then(|row| row.glyphs.first())
        .map_or(0.0, |glyph| glyph.advance_width);
    painter.galley(pos, galley, color);
    for mark in chars {
        painter.text(
            pos + Vec2::new(advance, 0.0),
            Align2::LEFT_TOP,
            mark.to_string(),
            font.clone(),
            color,
        );
    }
}

/// Paint non-default cell backgrounds and foreground over the caller's single base layer.
pub fn paint(ui: &Ui, rect: Rect, cell: Vec2, snapshot: &Snapshot, style: &PaintStyle) {
    let font_size = style.font.size;
    let painter = ui.painter().with_clip_rect(rect);
    for c in &snapshot.cells {
        let pos = rect.min + Vec2::new(c.col as f32 * cell.x, c.row as f32 * cell.y);
        let area = Rect::from_min_size(
            pos,
            Vec2::new(cell.x * if c.wide { 2.0 } else { 1.0 }, cell.y),
        );
        let background = if c.selected {
            color(style.selection_background)
        } else {
            color(c.background)
        };
        if c.selected || c.background != style.background {
            painter.rect_filled(area, 0.0, background);
        }
        if !c.text.trim().is_empty() {
            paint_cell_text(
                &painter,
                pos + Vec2::new(0.0, (cell.y - font_size * 1.2).max(0.0) / 2.0),
                &c.text,
                &style.font,
                color(if c.selected {
                    style.selection_foreground
                } else {
                    c.foreground
                }),
            );
        }
        let stroke = Stroke::new(1.0_f32, color(c.foreground));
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
    if let Some((row, col)) = snapshot.cursor.filter(|_| style.cursor_visible) {
        let pos = rect.min + Vec2::new(col as f32 * cell.x, row as f32 * cell.y);
        let area = match snapshot.cursor_shape {
            CursorStyle::Beam => Rect::from_min_size(pos, Vec2::new(2.0, cell.y)),
            CursorStyle::Underline => {
                Rect::from_min_size(pos + Vec2::new(0.0, cell.y - 2.0), Vec2::new(cell.x, 2.0))
            }
            _ => Rect::from_min_size(pos, cell),
        };
        painter.rect_filled(area, 0.0, color(style.cursor));
        if snapshot.cursor_shape == CursorStyle::Block {
            if let Some(c) = snapshot.cells.iter().find(|c| c.row == row && c.col == col) {
                paint_cell_text(
                    &painter,
                    pos + Vec2::new(0.0, (cell.y - font_size * 1.2).max(0.0) / 2.0),
                    &c.text,
                    &style.font,
                    color(c.background),
                );
            }
        }
    }
}

#[cfg(test)]
mod font_tests {
    use super::*;

    #[test]
    fn latin_accents_and_combining_marks_fit_one_terminal_cell() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts(None));
        let origin = Pos2::new(30.0, 30.0);
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let font = FontId::monospace(14.0);
                ctx.fonts(|fonts| {
                    for c in "áéíóúàèìòùäëïöüñç\u{301}\u{308}\u{303}".chars() {
                        assert!(fonts.has_glyph(&font, c), "Missing accent {c}");
                    }
                });
                paint_cell_text(
                    ui.painter(),
                    origin,
                    "e\u{301}\u{308}",
                    &font,
                    Color32::WHITE,
                );
            });
        });
        let glyphs: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(text)
                    if ["e", "\u{301}", "\u{308}"].contains(&text.galley.job.text.as_str()) =>
                {
                    Some(text)
                }
                _ => None,
            })
            .collect();
        assert_eq!(glyphs.len(), 3);
        assert_eq!(
            glyphs[1].pos, glyphs[2].pos,
            "Marks must share the same base anchor"
        );
        for mark in &glyphs[1..] {
            let glyph = mark.galley.rows[0].glyphs[0];
            let left = mark.pos.x + glyph.pos.x + glyph.uv_rect.offset.x;
            let right = left + glyph.uv_rect.size.x;
            assert!(
                left >= origin.x && right <= origin.x + 9.0,
                "Accent ink must remain above the base cell: {left}..{right}"
            );
        }
    }

    #[test]
    fn bundled_font_renders_powerlevel10k_icons_without_system_fonts() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts(None));
        let _ = ctx.run(Default::default(), |ctx| {
            ctx.fonts(|f| {
                let id = FontId::monospace(14.0);
                // Apple, directory, git, branch and Powerline separators.
                for c in ['\u{f179}', '\u{f115}', '\u{f113}', '\u{e0a0}', '\u{e0b0}'] {
                    assert!(f.has_glyph(&id, c), "Missing Nerd Font glyph {c}");
                }
            });
        });
    }

    #[test]
    fn custom_font_keeps_priority_with_nerd_font_as_fallback() {
        let definitions = fonts(Some((
            include_bytes!("../../../assets/fonts/HackNerdFontMono-Regular.ttf").to_vec(),
            0,
        )));
        let family = &definitions.families[&egui::FontFamily::Monospace];
        assert_eq!(&family[..2], ["terminal", "kiterm-nerd"]);
    }
}

#[cfg(test)]
mod appearance_tests {
    use super::*;
    #[test]
    fn spacing_changes_cell_geometry_by_the_requested_amount() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let font = FontId::monospace(14.0);
                let base = cell_size_spaced(ui, &font, 0.0, 0.0);
                let spaced = cell_size_spaced(ui, &font, 3.0, 1.5);
                assert_eq!(spaced - base, Vec2::new(1.5, 3.0));
            });
        });
    }
    #[test]
    fn interface_font_is_separate_and_terminal_nerd_fallback_is_preserved() {
        let font = include_bytes!("../../../assets/fonts/HackNerdFontMono-Regular.ttf").to_vec();
        let defs = fonts_with_ui(Some((font.clone(), 0)), Some((font, 0)));
        assert_eq!(
            defs.families[&egui::FontFamily::Proportional][0],
            "interface"
        );
        assert_eq!(defs.families[&egui::FontFamily::Monospace][0], "terminal");
        assert!(defs.families[&egui::FontFamily::Monospace].contains(&"kiterm-nerd".into()));
    }
}

#[cfg(test)]
mod opacity_tests {
    use super::*;
    #[test]
    fn opacity_uses_premultiplied_colors_and_preserves_endpoints() {
        assert_eq!(background_color([20, 40, 60], 0.0), Color32::TRANSPARENT);
        assert_eq!(
            background_color([20, 40, 60], 1.0),
            Color32::from_rgb(20, 40, 60)
        );
        assert_eq!(background_color([20, 40, 60], 0.5).a(), 128);
        assert_eq!(background_color([20, 40, 60], -1.0).a(), 0);
        assert_eq!(background_color([20, 40, 60], 2.0).a(), 255);
    }
    #[test]
    fn default_cells_do_not_cover_transparency_but_application_backgrounds_and_text_stay_solid() {
        let ctx = egui::Context::default();
        let style = PaintStyle {
            cursor_visible: true,
            font: FontId::monospace(14.0),
            background: [18, 20, 26],
            selection_background: [56, 70, 94],
            selection_foreground: [245, 245, 245],
            cursor: [180, 203, 237],
        };
        let cells = (0..3)
            .map(|col| kiterm_terminal::Cell {
                row: 0,
                col,
                text: "X".into(),
                foreground: [210, 215, 225],
                background: if col == 1 {
                    [9, 8, 7]
                } else {
                    style.background
                },
                underline: false,
                strikeout: false,
                wide: false,
                selected: col == 2,
            })
            .collect();
        let snapshot = Snapshot {
            scroll: Default::default(),
            cols: 3,
            rows: 1,
            cells,
            cursor: None,
            cursor_shape: CursorStyle::Block,
        };
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    paint(
                        ui,
                        Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 40.0)),
                        Vec2::new(10.0, 20.0),
                        &snapshot,
                        &style,
                    );
                });
        });
        fn gather(shape: &egui::epaint::Shape, rects: &mut Vec<Color32>, texts: &mut Vec<Color32>) {
            match shape {
                egui::epaint::Shape::Rect(r) => rects.push(r.fill),
                egui::epaint::Shape::Text(t) => texts.push(t.fallback_color),
                egui::epaint::Shape::Vec(shapes) => {
                    for shape in shapes {
                        gather(shape, rects, texts);
                    }
                }
                _ => {}
            }
        }
        let (mut rects, mut texts) = (Vec::new(), Vec::new());
        for shape in out.shapes {
            gather(&shape.shape, &mut rects, &mut texts);
        }
        assert!(
            !rects.contains(&color(style.background)),
            "No opaque full-area/default cell repaint"
        );
        assert!(rects.contains(&color([9, 8, 7])));
        assert!(rects.contains(&color(style.selection_background)));
        assert!(!texts.is_empty());
        assert!(texts.iter().all(|c| c.a() == 255));
    }
}
