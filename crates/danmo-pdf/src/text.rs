//! Text layer extraction and selection.
//!
//! The glyph model and the line/search/selection approach are adapted from
//! PdfCraft's `pdfcraft-render` text layer (`crates/render/src/text.rs` and its
//! submodules), Copyright (c) 2026 ArtCraft Team and the PdfCraft contributors,
//! licensed MIT OR Apache-2.0. This is a targeted port onto hayro 0.10, not a
//! fork: it keeps only the parts needed by the Danmo PDF surface (glyph boxes,
//! line grouping, search, nearest-glyph selection).
//!
//! Upstream revision: a9aadfd146e2bdf661f8c63dd8c540ac97b4de32.
//! See `THIRD_PARTY_NOTICES.md` for the license text.

use std::ops::Range;

use hayro::hayro_interpret::font::{Glyph, GlyphRun};
use hayro::hayro_interpret::hayro_cmap::{BfString, WritingMode};
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::{
    interpret_page, BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image,
    ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask,
};
use hayro::hayro_syntax::Pdf;
use hayro::kurbo::{Point, Rect, Shape};

/// One glyph with its Unicode text and box in page view space.
#[derive(Clone, Debug, PartialEq)]
pub struct TextGlyph {
    /// The glyph's Unicode text (one character, or several for a ligature).
    pub text: String,
    /// Bounding box in page view space (points, origin top-left, y down).
    pub rect: [f32; 4],
    /// The glyph's em box: four corners in page view space.
    pub quad: [[f32; 2]; 4],
    /// Unit vector of the writing direction.
    pub direction: [f32; 2],
}

impl TextGlyph {
    pub fn center(&self) -> [f32; 2] {
        [
            (self.rect[0] + self.rect[2]) / 2.0,
            (self.rect[1] + self.rect[3]) / 2.0,
        ]
    }

    pub fn height(&self) -> f32 {
        (self.rect[3] - self.rect[1]).abs().max(0.1)
    }
}

/// The text of one page in reading order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageText {
    pub glyphs: Vec<TextGlyph>,
    /// For each glyph: its line index (lines in reading order).
    pub line_of: Vec<u32>,
    /// Whether a word gap precedes the glyph on the same line.
    pub space_before: Vec<bool>,
    /// The interpreter cut the page content at its limits.
    pub truncated: bool,
}

impl PageText {
    pub fn is_empty(&self) -> bool {
        self.glyphs.is_empty()
    }

    /// Text of a glyph range with spaces and line breaks reconstructed.
    pub fn text_of(&self, range: Range<usize>) -> String {
        let start = range.start.min(self.glyphs.len());
        let end = range.end.min(self.glyphs.len());
        let mut text = String::new();
        let mut previous_line = None;
        for index in start..end {
            let Some(glyph) = self.glyphs.get(index) else {
                break;
            };
            if index != start {
                if previous_line != Some(self.line_of[index]) {
                    text.push('\n');
                } else if self.space_before.get(index).copied().unwrap_or(false) {
                    text.push(' ');
                }
            }
            text.push_str(&glyph.text);
            previous_line = Some(self.line_of[index]);
        }
        text
    }

    pub fn plain_text(&self) -> String {
        self.text_of(0..self.glyphs.len())
    }

    /// Case-insensitive literal search. Returns glyph ranges of every match.
    pub fn find(&self, needle: &str) -> Vec<Range<usize>> {
        self.find_limited(needle, usize::MAX)
    }

    pub fn find_limited(&self, needle: &str, limit: usize) -> Vec<Range<usize>> {
        if limit == 0 || needle.trim().is_empty() || self.glyphs.is_empty() {
            return Vec::new();
        }
        let needle: Vec<char> = normalize_query(needle).chars().collect();
        if needle.is_empty() {
            return Vec::new();
        }
        let (chars, owners) = self.normalized_chars();
        let mut hits = Vec::new();
        let mut index = 0;
        while index + needle.len() <= chars.len() {
            let matches = chars[index..index + needle.len()]
                .iter()
                .zip(needle.iter())
                .all(|(a, b)| a == b);
            if matches {
                let owners = &owners[index..index + needle.len()];
                if let (Some(start), Some(end)) = (
                    owners.first().copied().flatten(),
                    owners.last().copied().flatten(),
                ) {
                    hits.push(start..end + 1);
                    if hits.len() >= limit {
                        break;
                    }
                    index += needle.len();
                    continue;
                }
            }
            index += 1;
        }
        hits
    }

    /// Index of the first glyph whose box contains a page view-space point.
    pub fn glyph_at(&self, x: f32, y: f32) -> Option<usize> {
        self.glyphs.iter().position(|glyph| {
            x >= glyph.rect[0] && x <= glyph.rect[2] && y >= glyph.rect[1] && y <= glyph.rect[3]
        })
    }

    /// Index of the glyph nearest to a page view-space point, preferring the glyph's quad.
    pub fn nearest(&self, x: f32, y: f32) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (index, glyph) in self.glyphs.iter().enumerate() {
            if point_in_quad(&glyph.quad, x, y) {
                return Some(index);
            }
            let center = glyph.center();
            let distance = (center[0] - x).powi(2) + (center[1] - y).powi(2) * 4.0;
            if best.is_none_or(|(_, best_distance)| distance < best_distance) {
                best = Some((index, distance));
            }
        }
        best.map(|(index, _)| index)
    }

    pub fn selection_text(&self, start: usize, end: usize) -> String {
        let (start, end) = ordered(start, end);
        self.text_of(start..end + 1)
    }

    fn normalized_chars(&self) -> (Vec<char>, Vec<Option<usize>>) {
        let mut chars = Vec::new();
        let mut owners = Vec::new();
        let mut previous_line = None;
        for (index, glyph) in self.glyphs.iter().enumerate() {
            if let Some(previous_line) = previous_line {
                let line = self.line_of[index];
                if line != previous_line {
                    if !cjk_run_on(&chars, glyph) && chars.last().is_some_and(|c| *c != ' ') {
                        chars.push(' ');
                        owners.push(None);
                    }
                } else if self.space_before.get(index).copied().unwrap_or(false)
                    && chars.last().is_some_and(|c| *c != ' ')
                {
                    chars.push(' ');
                    owners.push(None);
                }
            }
            for character in glyph.text.chars() {
                for folded in fold_char(character) {
                    if folded.is_whitespace() {
                        if chars.last().is_some_and(|c| *c != ' ') {
                            chars.push(' ');
                            owners.push(None);
                        }
                    } else {
                        chars.push(folded);
                        owners.push(Some(index));
                    }
                }
            }
            previous_line = Some(self.line_of[index]);
        }
        (chars, owners)
    }
}

fn ordered(a: usize, b: usize) -> (usize, usize) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

fn point_in_quad(quad: &[[f32; 2]; 4], x: f32, y: f32) -> bool {
    let (mut positive, mut negative) = (false, false);
    for (index, a) in quad.iter().enumerate() {
        let b = quad[(index + 1) % 4];
        let cross = (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
        positive |= cross > 0.0;
        negative |= cross < 0.0;
        if cross.is_nan() {
            return false;
        }
    }
    positive != negative
}

fn normalize_query(query: &str) -> String {
    let mut normalized = String::new();
    for character in query.chars() {
        for folded in fold_char(character) {
            if folded.is_whitespace() {
                if normalized.chars().last().is_some_and(|last| last != ' ') {
                    normalized.push(' ');
                }
            } else {
                normalized.push(folded);
            }
        }
    }
    normalized.trim().to_owned()
}

fn fold_char(character: char) -> Vec<char> {
    // One folded character for one source character keeps glyph ownership simple.
    // Turkish dotted/dotless i and Greek sigma get the same treatment as PdfCraft's fold.
    let folded = match character {
        'I' | 'i' | '\u{130}' | '\u{131}' => 'i',
        'Σ' | 'σ' | 'ς' => 'σ',
        _ => character,
    };
    folded
        .to_lowercase()
        .next()
        .map(|value| vec![value])
        .unwrap_or_default()
}

fn cjk_run_on(chars: &[char], glyph: &TextGlyph) -> bool {
    let previous = chars.iter().rev().find(|c| !c.is_whitespace());
    let next = glyph.text.chars().next();
    previous.is_some_and(|c| is_cjk(*c)) && next.is_some_and(is_cjk)
}

fn is_cjk(character: char) -> bool {
    matches!(
        character,
        '\u{2E80}'..='\u{9FFF}'
            | '\u{AC00}'..='\u{D7AF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FE30}'..='\u{FE6F}'
            | '\u{FF00}'..='\u{FFEF}'
    )
}

/// Extract one page's text layer.
pub(crate) fn extract_page_text(
    pdf: &Pdf,
    page_index: usize,
    settings: &InterpreterSettings,
) -> Option<PageText> {
    let pages = pdf.pages();
    let page = pages.get(page_index)?;
    let (width, height) = page.render_dimensions();
    let cache = InterpreterCache::new();
    let initial = page.initial_transform(true).to_kurbo();
    let target = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
    let mut context = Context::new(initial, target, &cache, page.xref(), settings.clone());
    let mut device = TextDevice::default();
    interpret_page(page, &mut context, &mut device);
    Some(device.finish())
}

#[derive(Default)]
struct TextDevice {
    glyphs: Vec<TextGlyph>,
}

impl TextDevice {
    fn finish(self) -> PageText {
        let glyphs = self.glyphs;
        if glyphs.is_empty() {
            return PageText::default();
        }

        // Group glyphs into lines by writing direction and vertical proximity. This is the
        // single-column/simple-layout subset of PdfCraft's flow layout.
        let mut lines: Vec<Line> = Vec::new();
        for (index, glyph) in glyphs.iter().enumerate() {
            let quarter = quarter_turn(glyph.direction);
            let height = glyph.height();
            let center = glyph.center();
            let mut best: Option<(usize, f32)> = None;
            for (line_index, line) in lines.iter().enumerate() {
                if line.quarter != quarter {
                    continue;
                }
                let distance = (line.center_height - center[1]).abs();
                if distance <= height * 0.65 && best.is_none_or(|(_, best)| distance < best) {
                    best = Some((line_index, distance));
                }
            }
            if let Some((line_index, _)) = best {
                let line = &mut lines[line_index];
                line.glyphs.push(index);
                line.center_height = (line.center_height * (line.glyphs.len() - 1) as f32
                    + center[1])
                    / line.glyphs.len() as f32;
                line.top = line.top.min(glyph.rect[1]);
                line.bottom = line.bottom.max(glyph.rect[3]);
            } else {
                lines.push(Line {
                    quarter,
                    glyphs: vec![index],
                    center_height: center[1],
                    top: glyph.rect[1],
                    bottom: glyph.rect[3],
                });
            }
        }

        for line in &mut lines {
            line.glyphs.sort_by(|a, b| {
                let a = &glyphs[*a];
                let b = &glyphs[*b];
                let a_along = if line.quarter == 2 {
                    -a.rect[0]
                } else {
                    a.rect[0]
                };
                let b_along = if line.quarter == 2 {
                    -b.rect[0]
                } else {
                    b.rect[0]
                };
                a_along
                    .total_cmp(&b_along)
                    .then(a.rect[1].total_cmp(&b.rect[1]))
            });
        }
        lines.sort_by(|a, b| {
            a.top.total_cmp(&b.top).then(
                a.glyphs
                    .first()
                    .map_or(0.0, |i| glyphs[*i].rect[0])
                    .total_cmp(&b.glyphs.first().map_or(0.0, |i| glyphs[*i].rect[0])),
            )
        });

        let mut text = PageText::default();
        let mut previous: Option<(usize, usize)> = None; // (line, glyph)
        for (line_index, line) in lines.iter().enumerate() {
            for &glyph_index in &line.glyphs {
                let glyph = &glyphs[glyph_index];
                let space_before = previous.is_some_and(|(previous_line, previous_glyph)| {
                    if previous_line != line_index {
                        return false;
                    }
                    let previous = &glyphs[previous_glyph];
                    let gap = if line.quarter == 2 {
                        previous.rect[0] - glyph.rect[2]
                    } else {
                        glyph.rect[0] - previous.rect[2]
                    };
                    gap > glyph.height() * 0.2
                });
                text.glyphs.push(glyph.clone());
                text.line_of.push(line_index as u32);
                text.space_before.push(space_before);
                previous = Some((line_index, glyph_index));
            }
        }
        text
    }
}

struct Line {
    quarter: usize,
    glyphs: Vec<usize>,
    center_height: f32,
    top: f32,
    bottom: f32,
}

impl<'a> Device<'a> for TextDevice {
    fn draw_path(&mut self, _: &hayro::kurbo::BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        if matches!(mode, DrawMode::Invisible) {
            return;
        }
        let vertical = run.writing_mode() == WritingMode::Vertical;
        for positioned in run.glyphs() {
            let text = match positioned.as_unicode() {
                Some(BfString::Char(character)) => character.to_string(),
                Some(BfString::String(value)) => value,
                None => continue,
            };
            if text.is_empty() || text.chars().all(char::is_control) {
                continue;
            }
            let transform = props.transform * positioned.transform();
            let coefficients = transform.as_coeffs();
            let (dx, dy) = if vertical {
                (-coefficients[2], -coefficients[3])
            } else {
                (coefficients[0], coefficients[1])
            };
            let length = dx.hypot(dy);
            if !length.is_finite() || length <= 0.0 {
                continue;
            }
            let direction = [dx / length, dy / length];
            let advance = match &**positioned {
                Glyph::Outline(glyph) => glyph
                    .advance_width()
                    .filter(|value| value.is_finite() && *value > 0.0)
                    .map(f64::from)
                    .unwrap_or_else(|| glyph.outline().bounding_box().width().max(500.0)),
                Glyph::Type3(glyph) => glyph
                    .advance_width()
                    .filter(|value| value.is_finite() && *value > 0.0)
                    .map(f64::from)
                    .unwrap_or(600.0),
            };
            let em = Rect::new(0.0, -200.0, advance, 800.0);
            let corners = if vertical {
                [
                    (em.x0, em.y1),
                    (em.x0, em.y0),
                    (em.x1, em.y0),
                    (em.x1, em.y1),
                ]
            } else {
                [
                    (em.x0, em.y0),
                    (em.x1, em.y0),
                    (em.x1, em.y1),
                    (em.x0, em.y1),
                ]
            }
            .map(|(x, y)| transform * Point::new(x, y));
            if corners.iter().any(|point| !point.is_finite()) {
                continue;
            }
            let rect = corners.iter().fold(
                Rect::new(
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                ),
                |bounds, point| {
                    Rect::new(
                        bounds.x0.min(point.x),
                        bounds.y0.min(point.y),
                        bounds.x1.max(point.x),
                        bounds.y1.max(point.y),
                    )
                },
            );
            if rect.width() > 10_000.0 || rect.height() > 10_000.0 {
                continue;
            }
            self.glyphs.push(TextGlyph {
                text,
                rect: [
                    rect.x0 as f32,
                    rect.y0 as f32,
                    rect.x1 as f32,
                    rect.y1 as f32,
                ],
                quad: corners.map(|point| [point.x as f32, point.y as f32]),
                direction: [direction[0] as f32, direction[1] as f32],
            });
        }
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

fn quarter_turn(direction: [f32; 2]) -> usize {
    let (dx, dy) = (direction[0], direction[1]);
    if dx.abs() >= dy.abs() {
        if dx >= 0.0 {
            0
        } else {
            2
        }
    } else if dy > 0.0 {
        1
    } else {
        3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(text: &str, x: f32, y: f32, width: f32, height: f32) -> TextGlyph {
        let rect = [x, y, x + width, y + height];
        TextGlyph {
            text: text.to_owned(),
            rect,
            quad: [
                [x, y],
                [x + width, y],
                [x + width, y + height],
                [x, y + height],
            ],
            direction: [1.0, 0.0],
        }
    }

    #[test]
    fn text_of_inserts_spaces_and_lines() {
        let text = PageText {
            glyphs: vec![
                glyph("H", 0.0, 0.0, 10.0, 10.0),
                glyph("i", 10.0, 0.0, 5.0, 10.0),
                glyph("a", 30.0, 20.0, 10.0, 10.0),
            ],
            line_of: vec![0, 0, 1],
            space_before: vec![false, false, false],
            truncated: false,
        };
        assert_eq!(text.plain_text(), "Hi\na");
        assert_eq!(text.text_of(0..2), "Hi");
    }

    #[test]
    fn search_maps_to_glyph_ranges() {
        let text = PageText {
            glyphs: vec![
                glyph("m", 0.0, 0.0, 10.0, 10.0),
                glyph("o", 10.0, 0.0, 10.0, 10.0),
                glyph("d", 20.0, 0.0, 10.0, 10.0),
                glyph("e", 30.0, 0.0, 10.0, 10.0),
                glyph("l", 40.0, 0.0, 10.0, 10.0),
            ],
            line_of: vec![0, 0, 0, 0, 0],
            space_before: vec![false; 5],
            truncated: false,
        };
        assert_eq!(text.find("model"), vec![0..5]);
        assert!(text.find("zzz").is_empty());
    }

    #[test]
    fn chinese_line_break_runs_on() {
        let text = PageText {
            glyphs: vec![
                glyph("模", 0.0, 0.0, 20.0, 20.0),
                glyph("型", 20.0, 0.0, 20.0, 20.0),
                glyph("目", 0.0, 20.0, 20.0, 20.0),
                glyph("录", 20.0, 20.0, 20.0, 20.0),
            ],
            line_of: vec![0, 0, 1, 1],
            space_before: vec![false; 4],
            truncated: false,
        };
        assert_eq!(text.find("模型目录"), vec![0..4]);
    }

    #[test]
    fn nearest_prefers_quad() {
        let text = PageText {
            glyphs: vec![
                glyph("a", 0.0, 0.0, 10.0, 10.0),
                glyph("b", 100.0, 100.0, 10.0, 10.0),
            ],
            line_of: vec![0, 1],
            space_before: vec![false; 2],
            truncated: false,
        };
        assert_eq!(text.nearest(5.0, 5.0), Some(0));
        assert_eq!(text.glyph_at(105.0, 105.0), Some(1));
    }
}
