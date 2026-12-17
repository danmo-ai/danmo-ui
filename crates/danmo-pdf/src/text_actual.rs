//! Marked-content ActualText support for the PDF text layer.

use crate::TextGlyph;

/// Decode a PDF text string: UTF-16BE with BOM, UTF-8, or Latin-1 fallback.
pub(crate) fn decode_pdf_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (pairs, _) = bytes[2..].as_chunks::<2>();
        let units: Vec<u16> = pairs.iter().map(|pair| u16::from_be_bytes(*pair)).collect();
        return char::decode_utf16(units).filter_map(Result::ok).collect();
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    bytes.iter().map(|byte| char::from(*byte)).collect()
}

#[derive(Clone, Debug)]
struct ActualBounds {
    rect: [f32; 4],
    quad: [[f32; 2]; 4],
    direction: [f32; 2],
}

/// One marked-content frame; frames with ActualText replace the glyphs drawn
/// inside them with a single synthetic glyph spanning the union of bounds.
pub(crate) struct MarkedFrame {
    actual: Option<String>,
    bounds: Option<ActualBounds>,
}

impl MarkedFrame {
    pub(crate) fn new(actual: Option<String>) -> Self {
        Self {
            actual,
            bounds: None,
        }
    }

    pub(crate) fn is_actual(&self) -> bool {
        self.actual.is_some()
    }

    pub(crate) fn accumulate(&mut self, glyph: &TextGlyph) {
        match &mut self.bounds {
            None => {
                self.bounds = Some(ActualBounds {
                    rect: glyph.rect,
                    quad: glyph.quad,
                    direction: glyph.direction,
                });
            }
            Some(bounds) => {
                let rect = [
                    bounds.rect[0].min(glyph.rect[0]),
                    bounds.rect[1].min(glyph.rect[1]),
                    bounds.rect[2].max(glyph.rect[2]),
                    bounds.rect[3].max(glyph.rect[3]),
                ];
                bounds.rect = rect;
                bounds.quad = [
                    [rect[0], rect[1]],
                    [rect[2], rect[1]],
                    [rect[2], rect[3]],
                    [rect[0], rect[3]],
                ];
            }
        }
    }

    pub(crate) fn into_glyph(self) -> Option<TextGlyph> {
        let text = self.actual?;
        if text.is_empty() {
            return None;
        }
        let bounds = self.bounds?;
        Some(TextGlyph {
            text,
            rect: bounds.rect,
            quad: bounds.quad,
            direction: bounds.direction,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(text: &str, x: f32, y: f32) -> TextGlyph {
        TextGlyph {
            text: text.to_owned(),
            rect: [x, y, x + 10.0, y + 10.0],
            quad: [[x, y], [x + 10.0, y], [x + 10.0, y + 10.0], [x, y + 10.0]],
            direction: [1.0, 0.0],
        }
    }

    #[test]
    fn decodes_utf16_and_utf8_actual_text() {
        assert_eq!(
            decode_pdf_text(&[0xFE, 0xFF, 0x00, 0x66, 0x00, 0x69, 0x00, 0x6E, 0x00, 0x64]),
            "find"
        );
        assert_eq!(decode_pdf_text("ﬁnd".as_bytes()), "ﬁnd");
        assert_eq!(decode_pdf_text(&[0x41, 0x42]), "AB");
        assert_eq!(
            decode_pdf_text(&[0xFE, 0xFF, 0x4E, 0x2D, 0x65, 0x87]),
            "中文"
        );
    }

    #[test]
    fn actual_text_frame_unions_glyph_bounds() {
        let mut frame = MarkedFrame::new(Some("ﬁnd".to_owned()));
        frame.accumulate(&glyph("ﬁ", 0.0, 2.0));
        frame.accumulate(&glyph("nd", 20.0, 4.0));
        let out = frame.into_glyph().expect("actual glyph");
        assert_eq!(out.text, "ﬁnd");
        assert_eq!(out.rect, [0.0, 2.0, 30.0, 14.0]);
        assert_eq!(out.quad[0], [0.0, 2.0]);
        assert_eq!(out.quad[2], [30.0, 14.0]);
        assert!(MarkedFrame::new(Some(String::new())).into_glyph().is_none());
        let mut plain = MarkedFrame::new(None);
        plain.accumulate(&glyph("x", 0.0, 0.0));
        assert!(plain.into_glyph().is_none());
    }
}
