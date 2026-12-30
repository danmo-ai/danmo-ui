//! Continuous backgrounds for inline Markdown marks.
//!
//! egui paints `TextFormat::background` from each glyph's font box. Those fills
//! sit flush on the text, and mixed CJK / Latin fallback metrics can split one
//! span into several blocks. Paint one padded chip per span and line instead.

use egui::{Color32, CornerRadius, Galley, Pos2, Rect, Ui, Vec2};

/// Character range in a laid-out label that should receive a background chip.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextBackground {
    pub start: usize,
    pub end: usize,
    pub color: Color32,
}

const PAD_X: f32 = 3.0;
const PAD_Y: f32 = 1.0;
const RADIUS: u8 = 4;

/// Paint one rounded chip per background range on each wrapped line.
pub(crate) fn paint_text_backgrounds(
    ui: &Ui,
    galley_pos: Pos2,
    galley: &Galley,
    backgrounds: &[TextBackground],
) {
    if backgrounds.is_empty() {
        return;
    }
    let painter = ui.painter();
    let mut char_index = 0usize;
    for placed in galley.rows.iter() {
        for background in backgrounds {
            if background.end <= background.start || background.color == Color32::TRANSPARENT {
                continue;
            }
            let mut chip: Option<Rect> = None;
            let mut index = char_index;
            for glyph in placed.glyphs.iter() {
                let next = index + 1;
                if index >= background.start && index < background.end {
                    let rect = glyph
                        .font_rect()
                        .translate(galley_pos.to_vec2() + placed.pos.to_vec2());
                    chip = Some(match chip {
                        Some(existing) => existing.union(rect),
                        None => rect,
                    });
                }
                index = next;
            }
            if let Some(rect) = chip {
                let rect = rect.expand2(Vec2::new(PAD_X, PAD_Y));
                painter.rect_filled(rect, CornerRadius::same(RADIUS), background.color);
            }
        }
        char_index += placed.glyphs.len();
        if placed.ends_with_newline {
            char_index += 1;
        }
    }
}
