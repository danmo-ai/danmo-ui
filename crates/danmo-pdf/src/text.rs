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
use hayro::hayro_syntax::object::Dict;
use hayro::hayro_syntax::Pdf;
use hayro::kurbo::{Point, Rect, Shape};

use crate::text_actual::{decode_pdf_text, MarkedFrame};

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

    /// Word range (exclusive) around a glyph on the same line, if the glyph is
    /// alphanumeric. Used by double-click word selection.
    pub fn word_range(&self, index: usize) -> Option<Range<usize>> {
        let glyph = self.glyphs.get(index)?;
        if !glyph_is_word(glyph) {
            return None;
        }
        let line = self.line_of.get(index).copied()?;
        let mut start = index;
        while start > 0
            && self.line_of.get(start - 1).copied() == Some(line)
            && glyph_is_word(&self.glyphs[start - 1])
        {
            start -= 1;
        }
        let mut end = index + 1;
        while end < self.glyphs.len()
            && self.line_of.get(end).copied() == Some(line)
            && glyph_is_word(&self.glyphs[end])
        {
            end += 1;
        }
        Some(start..end)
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
                    let dehyphenated = index > 0
                        && self.glyphs[index - 1]
                            .text
                            .chars()
                            .last()
                            .is_some_and(is_break_hyphen);
                    if !dehyphenated
                        && !cjk_run_on(&chars, glyph)
                        && chars.last().is_some_and(|c| *c != ' ')
                    {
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
            let line = self.line_of.get(index).copied().unwrap_or(0);
            let at_line_end = self
                .line_of
                .get(index + 1)
                .is_some_and(|next| *next != line);
            let glyph_chars: Vec<char> = glyph.text.chars().collect();
            for (char_index, character) in glyph_chars.iter().enumerate() {
                let last_char = char_index + 1 == glyph_chars.len();
                if at_line_end && last_char && is_break_hyphen(*character) {
                    continue;
                }
                for folded in fold_char(*character) {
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
            previous_line = Some(line);
        }
        (chars, owners)
    }
}

fn is_break_hyphen(character: char) -> bool {
    matches!(character, '-' | '\u{00AD}' | '\u{2010}' | '\u{2011}')
}

fn glyph_is_word(glyph: &TextGlyph) -> bool {
    glyph
        .text
        .chars()
        .any(|character| character.is_alphanumeric() || character == '_')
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
    // Fold case, Greek sigma, Latin ligatures and soft hyphens. Multi-character
    // expansions still point back to the owning glyph for selection/search ranges.
    let expanded = match character {
        'I' | 'i' | '\u{130}' | '\u{131}' => "i",
        'Σ' | 'σ' | 'ς' => "σ",
        'ﬀ' => "ff",
        'ﬁ' => "fi",
        'ﬂ' => "fl",
        'ﬃ' => "ffi",
        'ﬄ' => "ffl",
        'ﬅ' | 'ﬆ' => "st",
        '\u{00AD}' => "",
        _ => {
            return character
                .to_lowercase()
                .next()
                .map(|value| vec![value])
                .unwrap_or_default();
        }
    };
    expanded.chars().collect()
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
    marked: Vec<MarkedFrame>,
}

impl TextDevice {
    fn emit_glyph(&mut self, glyph: TextGlyph) {
        if let Some(frame) = self.marked.iter_mut().rev().find(|frame| frame.is_actual()) {
            frame.accumulate(&glyph);
        } else {
            self.glyphs.push(glyph);
        }
    }
}

impl TextDevice {
    fn finish(self) -> PageText {
        let glyphs = self.glyphs;
        if glyphs.is_empty() {
            return PageText::default();
        }

        // Group glyphs into lines by projected bounds along their own writing
        // direction. Works for horizontal, vertical, RTL and rotated / gently
        // curved runs without snapping direction to 90° buckets.
        let mut lines: Vec<Line> = Vec::new();
        for (index, glyph) in glyphs.iter().enumerate() {
            let direction = normalized_direction(glyph.direction);
            let normal = [-direction[1], direction[0]];
            let (cross, cross_size, along) = project_glyph(glyph, direction, normal);
            let mut best: Option<(usize, f32)> = None;
            for (line_index, line) in lines.iter().enumerate() {
                let dot = direction[0] * line.direction[0] + direction[1] * line.direction[1];
                if dot < 0.94 {
                    continue;
                }
                let distance = (line.center_cross - cross).abs();
                if distance > cross_size.max(line.cross_size) * 0.65 {
                    continue;
                }
                let gap = along_gap(along, line.along);
                if gap > cross_size.max(line.cross_size) * 2.5 {
                    continue;
                }
                if best.is_none_or(|(_, best_distance)| distance < best_distance) {
                    best = Some((line_index, distance));
                }
            }
            if let Some((line_index, _)) = best {
                let line = &mut lines[line_index];
                line.glyphs.push(index);
                line.center_cross = (line.center_cross * (line.glyphs.len() - 1) as f32 + cross)
                    / line.glyphs.len() as f32;
                line.cross_size = line.cross_size.max(cross_size);
                line.along.0 = line.along.0.min(along.0);
                line.along.1 = line.along.1.max(along.1);
                line.left = line.left.min(glyph.rect[0]);
                line.right = line.right.max(glyph.rect[2]);
                line.top = line.top.min(glyph.rect[1]);
                line.bottom = line.bottom.max(glyph.rect[3]);
            } else {
                lines.push(Line {
                    direction,
                    glyphs: vec![index],
                    center_cross: cross,
                    cross_size,
                    along,
                    left: glyph.rect[0],
                    right: glyph.rect[2],
                    top: glyph.rect[1],
                    bottom: glyph.rect[3],
                });
            }
        }

        for line in &mut lines {
            let direction = line.direction;
            line.glyphs.sort_by(|a, b| {
                let a = &glyphs[*a];
                let b = &glyphs[*b];
                let a_center = a.center();
                let b_center = b.center();
                let a_along = a_center[0] * direction[0] + a_center[1] * direction[1];
                let b_along = b_center[0] * direction[0] + b_center[1] * direction[1];
                a_along.total_cmp(&b_along)
            });
        }
        let lines = merge_flow_lines(lines, &glyphs);

        let order = order_lines(&lines);
        let mut text = PageText::default();
        let mut previous: Option<(usize, usize)> = None; // (line, glyph)
        for (new_line_index, &line_index) in order.iter().enumerate() {
            let line = &lines[line_index];
            for &glyph_index in &line.glyphs {
                let glyph = &glyphs[glyph_index];
                let space_before = previous.is_some_and(|(previous_line, previous_glyph)| {
                    if previous_line != new_line_index {
                        return false;
                    }
                    let previous = &glyphs[previous_glyph];
                    let direction = normalized_direction(previous.direction);
                    let normal = [-direction[1], direction[0]];
                    let (_, measure, along) = project_glyph(glyph, direction, normal);
                    let (_, previous_measure, previous_along) =
                        project_glyph(previous, direction, normal);
                    let gap = along.0 - previous_along.1;
                    gap > measure.max(previous_measure).max(0.1) * 0.2
                });
                text.glyphs.push(glyph.clone());
                text.line_of.push(new_line_index as u32);
                text.space_before.push(space_before);
                previous = Some((new_line_index, glyph_index));
            }
        }
        text
    }
}

fn normalized_direction(direction: [f32; 2]) -> [f32; 2] {
    let length = direction[0].hypot(direction[1]);
    if !length.is_finite() || length <= 1e-6 {
        [1.0, 0.0]
    } else {
        [direction[0] / length, direction[1] / length]
    }
}

/// Project a glyph's quad onto a line direction / normal: (cross center, cross
/// extent, along range).
fn project_glyph(
    glyph: &TextGlyph,
    direction: [f32; 2],
    normal: [f32; 2],
) -> (f32, f32, (f32, f32)) {
    let mut along_min = f32::INFINITY;
    let mut along_max = f32::NEG_INFINITY;
    let mut cross_min = f32::INFINITY;
    let mut cross_max = f32::NEG_INFINITY;
    for point in &glyph.quad {
        let along = point[0] * direction[0] + point[1] * direction[1];
        let cross = point[0] * normal[0] + point[1] * normal[1];
        along_min = along_min.min(along);
        along_max = along_max.max(along);
        cross_min = cross_min.min(cross);
        cross_max = cross_max.max(cross);
    }
    if !along_min.is_finite() || !cross_min.is_finite() {
        let center = glyph.center();
        let along = center[0] * direction[0] + center[1] * direction[1];
        let cross = center[0] * normal[0] + center[1] * normal[1];
        return (cross, 0.1, (along, along));
    }
    (
        (cross_min + cross_max) / 2.0,
        (cross_max - cross_min).max(0.1),
        (along_min, along_max),
    )
}

fn along_gap(a: (f32, f32), b: (f32, f32)) -> f32 {
    if a.0 > b.1 {
        a.0 - b.1
    } else if b.0 > a.1 {
        b.0 - a.1
    } else {
        0.0
    }
}

#[derive(Clone)]
struct Line {
    direction: [f32; 2],
    glyphs: Vec<usize>,
    center_cross: f32,
    cross_size: f32,
    along: (f32, f32),
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}

/// Merge straight line fragments that continue each other along a path.
///
/// Straight grouping keeps each fragment within ~20 degrees of its first
/// glyph, so a large arc or curved baseline splits into short pieces. Link
/// fragments whose endpoint glyphs follow each other (small forward gap,
/// small lateral offset, gradual turn) into one flow line; a closed loop
/// drops one edge to stay acyclic and readable.
fn merge_flow_lines(lines: Vec<Line>, glyphs: &[TextGlyph]) -> Vec<Line> {
    let count = lines.len();
    if count <= 1 {
        return lines;
    }
    let mut edges: Vec<(usize, usize, f32)> = Vec::new();
    for from in 0..count {
        if lines[from].glyphs.is_empty() {
            continue;
        }
        for to in 0..count {
            if from == to || lines[to].glyphs.is_empty() {
                continue;
            }
            if let Some(cost) = chunk_connection(&lines[from], &lines[to], glyphs) {
                edges.push((from, to, cost));
            }
        }
    }
    edges.sort_by(|a, b| a.2.total_cmp(&b.2));
    let mut next: Vec<Option<usize>> = vec![None; count];
    let mut incoming: Vec<Option<usize>> = vec![None; count];
    for (from, to, _) in edges {
        if next[from].is_some() || incoming[to].is_some() {
            continue;
        }
        let mut cursor = Some(to);
        let mut would_cycle = false;
        while let Some(index) = cursor {
            if index == from {
                would_cycle = true;
                break;
            }
            cursor = next[index];
        }
        if would_cycle {
            continue;
        }
        next[from] = Some(to);
        incoming[to] = Some(from);
    }
    let mut used = vec![false; count];
    let mut merged = Vec::new();
    for start in 0..count {
        if incoming[start].is_some() || used[start] {
            continue;
        }
        let mut chain = Vec::new();
        let mut cursor = Some(start);
        while let Some(index) = cursor {
            if used[index] {
                break;
            }
            used[index] = true;
            chain.push(index);
            cursor = next[index];
        }
        merged.push(merge_chain(&chain, &lines));
    }
    for start in 0..count {
        if used[start] {
            continue;
        }
        let mut chain = Vec::new();
        let mut cursor = Some(start);
        while let Some(index) = cursor {
            if used[index] {
                break;
            }
            used[index] = true;
            chain.push(index);
            cursor = next[index];
        }
        merged.push(merge_chain(&chain, &lines));
    }
    merged
}

fn chunk_connection(from: &Line, to: &Line, glyphs: &[TextGlyph]) -> Option<f32> {
    let last_index = *from.glyphs.last()?;
    let first_index = *to.glyphs.first()?;
    let last = glyphs.get(last_index)?;
    let first = glyphs.get(first_index)?;
    let from_dir = normalized_direction(last.direction);
    let to_dir = normalized_direction(first.direction);
    let normal = [-from_dir[1], from_dir[0]];
    let (from_cross, from_size, from_along) = project_glyph(last, from_dir, normal);
    let (to_cross, to_size, to_along) = project_glyph(first, from_dir, normal);
    let scale = from_size.max(to_size).max(0.1);
    let last_center = last.center();
    let first_center = first.center();
    let delta = [
        first_center[0] - last_center[0],
        first_center[1] - last_center[1],
    ];
    let forward = delta[0] * from_dir[0] + delta[1] * from_dir[1];
    let lateral = (to_cross - from_cross).abs();
    if forward < -scale * 0.6 || forward > scale * 2.6 || lateral > scale * 0.95 {
        return None;
    }
    let gap = to_along.0 - from_along.1;
    if gap < -scale * 1.2 || gap > scale * 1.8 {
        return None;
    }
    let turn = from_dir[0] * to_dir[0] + from_dir[1] * to_dir[1];
    if turn < 0.5 {
        return None;
    }
    let line_turn = from.direction[0] * to.direction[0] + from.direction[1] * to.direction[1];
    if line_turn > 0.995 && lateral > scale * 0.35 {
        return None;
    }
    Some(lateral + gap.max(0.0) * 0.5 + (1.0 - turn) * scale)
}

fn merge_chain(chain: &[usize], lines: &[Line]) -> Line {
    let mut merged = lines[chain[0]].clone();
    for &index in &chain[1..] {
        let line = &lines[index];
        merged.glyphs.extend_from_slice(&line.glyphs);
        merged.left = merged.left.min(line.left);
        merged.right = merged.right.max(line.right);
        merged.top = merged.top.min(line.top);
        merged.bottom = merged.bottom.max(line.bottom);
    }
    merged
}

fn order_lines(lines: &[Line]) -> Vec<usize> {
    let boxes: Vec<(f32, f32, f32, f32)> = lines
        .iter()
        .map(|line| (line.left, line.top, line.right, line.bottom))
        .collect();
    crate::text_order::order_lines(&boxes)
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
    fn begin_marked_content(&mut self, _tag: &[u8], properties: Option<&Dict<'_>>) {
        let actual = properties
            .and_then(|props| props.get::<hayro::hayro_syntax::object::String<'_>>(b"ActualText"))
            .map(|value| decode_pdf_text(value.as_bytes()));
        self.marked.push(MarkedFrame::new(actual));
    }

    fn end_marked_content(&mut self) {
        if let Some(frame) = self.marked.pop() {
            if let Some(glyph) = frame.into_glyph() {
                self.emit_glyph(glyph);
            }
        }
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
            self.emit_glyph(TextGlyph {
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

    fn rotated_glyph(text: &str, along: f32, cross: f32) -> TextGlyph {
        let direction = [
            std::f32::consts::FRAC_1_SQRT_2,
            std::f32::consts::FRAC_1_SQRT_2,
        ];
        let normal = [-direction[1], direction[0]];
        let center = |extra_along: f32, extra_cross: f32| {
            [
                along * direction[0]
                    + cross * normal[0]
                    + extra_along * direction[0]
                    + extra_cross * normal[0],
                along * direction[1]
                    + cross * normal[1]
                    + extra_along * direction[1]
                    + extra_cross * normal[1],
            ]
        };
        let quad = [
            center(-5.0, -5.0),
            center(5.0, -5.0),
            center(5.0, 5.0),
            center(-5.0, 5.0),
        ];
        let rect = [
            quad.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min),
            quad.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min),
            quad.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max),
            quad.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max),
        ];
        TextGlyph {
            text: text.to_owned(),
            rect,
            quad,
            direction,
        }
    }

    fn arc_glyph(text: &str, center: [f32; 2], radius: f32, angle: f32) -> TextGlyph {
        let direction = [-angle.sin(), angle.cos()];
        let normal = [-direction[1], direction[0]];
        let origin = [
            center[0] + radius * angle.cos(),
            center[1] + radius * angle.sin(),
        ];
        let corner = |along: f32, cross: f32| {
            [
                origin[0] + direction[0] * along + normal[0] * cross,
                origin[1] + direction[1] * along + normal[1] * cross,
            ]
        };
        let quad = [
            corner(-4.0, -5.0),
            corner(4.0, -5.0),
            corner(4.0, 5.0),
            corner(-4.0, 5.0),
        ];
        let rect = [
            quad.iter()
                .map(|point| point[0])
                .fold(f32::INFINITY, f32::min),
            quad.iter()
                .map(|point| point[1])
                .fold(f32::INFINITY, f32::min),
            quad.iter()
                .map(|point| point[0])
                .fold(f32::NEG_INFINITY, f32::max),
            quad.iter()
                .map(|point| point[1])
                .fold(f32::NEG_INFINITY, f32::max),
        ];
        TextGlyph {
            text: text.to_owned(),
            rect,
            quad,
            direction,
        }
    }

    fn vertical_glyph(text: &str, x: f32, y: f32, width: f32, height: f32) -> TextGlyph {
        let mut glyph = glyph(text, x, y, width, height);
        glyph.direction = [0.0, 1.0];
        glyph
    }

    fn finish(glyphs: Vec<TextGlyph>) -> PageText {
        TextDevice {
            glyphs,
            ..Default::default()
        }
        .finish()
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
    fn vertical_lines_group_and_sort_downwards() {
        let text = finish(vec![
            vertical_glyph("三", 0.0, 28.0, 12.0, 14.0),
            vertical_glyph("一", 0.0, 0.0, 12.0, 14.0),
            vertical_glyph("二", 0.0, 14.0, 12.0, 14.0),
        ]);
        assert_eq!(text.plain_text(), "一二三");
        assert_eq!(text.line_of, vec![0, 0, 0]);
    }

    #[test]
    fn word_range_expands_within_the_line() {
        let text = PageText {
            glyphs: vec![
                glyph("h", 0.0, 0.0, 10.0, 10.0),
                glyph("e", 10.0, 0.0, 10.0, 10.0),
                glyph("l", 20.0, 0.0, 10.0, 10.0),
                glyph("l", 30.0, 0.0, 10.0, 10.0),
                glyph("o", 40.0, 0.0, 10.0, 10.0),
                glyph(" ", 50.0, 0.0, 10.0, 10.0),
                glyph("w", 60.0, 0.0, 10.0, 10.0),
                glyph("o", 70.0, 0.0, 10.0, 10.0),
                glyph("r", 80.0, 0.0, 10.0, 10.0),
                glyph("l", 90.0, 0.0, 10.0, 10.0),
                glyph("d", 100.0, 0.0, 10.0, 10.0),
                glyph(".", 110.0, 0.0, 10.0, 10.0),
            ],
            line_of: vec![0; 12],
            space_before: vec![false; 12],
            truncated: false,
        };
        assert_eq!(text.word_range(1), Some(0..5));
        assert_eq!(text.word_range(5), None);
        assert_eq!(text.word_range(8), Some(6..11));
        assert_eq!(text.word_range(11), None);
    }

    #[test]
    fn rotated_text_groups_and_sorts_along_its_direction() {
        let text = finish(vec![
            rotated_glyph("B", 10.0, 0.0),
            rotated_glyph("A", 0.0, 0.0),
            rotated_glyph("C", 20.0, 0.0),
        ]);
        assert_eq!(text.plain_text(), "ABC");
        assert_eq!(text.line_of, vec![0, 0, 0]);
    }

    #[test]
    fn large_arc_text_flows_along_its_path() {
        let letters = "ABCDEFGHIJKLMN";
        let glyphs: Vec<TextGlyph> = letters
            .chars()
            .enumerate()
            .map(|(index, character)| {
                let angle = -2.1 + index as f32 * 0.28;
                arc_glyph(&character.to_string(), [120.0, 120.0], 30.0, angle)
            })
            .collect();
        let text = finish(glyphs);
        assert_eq!(text.plain_text(), letters);
        assert!(text.line_of.iter().all(|line| *line == 0));
        assert_eq!(text.find("FGHI"), vec![5..9]);
    }

    #[test]
    fn multi_column_reading_order_keeps_header_and_footer() {
        let text = finish(vec![
            glyph("header", 0.0, 0.0, 120.0, 10.0),
            glyph("left1", 0.0, 20.0, 40.0, 10.0),
            glyph("right1", 80.0, 20.0, 40.0, 10.0),
            glyph("left2", 0.0, 36.0, 40.0, 10.0),
            glyph("right2", 80.0, 36.0, 40.0, 10.0),
            glyph("footer", 0.0, 64.0, 120.0, 10.0),
        ]);
        assert_eq!(
            text.plain_text(),
            "header\nleft1\nleft2\nright1\nright2\nfooter"
        );
    }

    #[test]
    fn search_folds_ligatures_and_soft_hyphens() {
        let text = PageText {
            glyphs: vec![
                glyph("ﬁ", 0.0, 0.0, 10.0, 10.0),
                glyph("n", 10.0, 0.0, 10.0, 10.0),
                glyph("d", 20.0, 0.0, 10.0, 10.0),
            ],
            line_of: vec![0, 0, 0],
            space_before: vec![false; 3],
            truncated: false,
        };
        assert_eq!(text.find("find"), vec![0..3]);
        let query = "of\u{00AD}fice";
        let office = PageText {
            glyphs: vec![
                glyph("o", 0.0, 0.0, 10.0, 10.0),
                glyph("f", 10.0, 0.0, 10.0, 10.0),
                glyph("f", 20.0, 0.0, 10.0, 10.0),
                glyph("i", 30.0, 0.0, 10.0, 10.0),
                glyph("c", 40.0, 0.0, 10.0, 10.0),
                glyph("e", 50.0, 0.0, 10.0, 10.0),
            ],
            line_of: vec![0; 6],
            space_before: vec![false; 6],
            truncated: false,
        };
        assert_eq!(office.find(query), vec![0..6]);
    }

    #[test]
    fn search_joins_hyphenated_line_breaks() {
        let text = PageText {
            glyphs: vec![
                glyph("h", 0.0, 0.0, 10.0, 10.0),
                glyph("y", 10.0, 0.0, 10.0, 10.0),
                glyph("-", 20.0, 0.0, 10.0, 10.0),
                glyph("p", 0.0, 14.0, 10.0, 10.0),
                glyph("h", 10.0, 14.0, 10.0, 10.0),
                glyph("e", 20.0, 14.0, 10.0, 10.0),
                glyph("n", 30.0, 14.0, 10.0, 10.0),
            ],
            line_of: vec![0, 0, 0, 1, 1, 1, 1],
            space_before: vec![false; 7],
            truncated: false,
        };
        assert_eq!(text.find("hyphen"), vec![0..7]);
        assert_eq!(text.plain_text(), "hy-\nphen");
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
