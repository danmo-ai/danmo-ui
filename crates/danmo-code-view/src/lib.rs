//! Virtualized code reading surface.
//!
//! Only visible lines are laid out. Selection is line-based (the useful unit
//! for agent review); character-level selection belongs to the future editor,
//! not this read-only surface.

pub mod diff;
mod highlights;
pub mod syntax;

use std::path::Path;

use egui::{
    Align, Color32, FontId, Key, Modifiers, Rect, ScrollArea, Sense, Stroke, TextFormat, Ui, Vec2,
};
use ropey::Rope;

use danmo_document_core::{DocumentKind, DocumentMeta, DocumentView, EngineSnapshot};
use danmo_ui_core::{TextRole, Theme};
use danmo_ui_egui::ThemeExt;

use crate::highlights::{highlight_source, LineHighlights};
use crate::syntax::TokenKind;

pub use crate::syntax::{Language, Token, TokenKind as SyntaxTokenKind};

fn token_color(theme: &Theme, kind: TokenKind) -> Color32 {
    let syntax = &theme.palette.syntax;
    match kind {
        TokenKind::Plain => theme.palette.label_secondary,
        TokenKind::Keyword => syntax.keyword,
        TokenKind::String => syntax.string,
        TokenKind::Number => syntax.number,
        TokenKind::Comment => syntax.comment,
        TokenKind::Function => syntax.function,
        TokenKind::TypeName => syntax.type_name,
    }
}

pub use diff::{DiffMode, DiffStats, DiffView};

pub struct CodeView {
    rope: Rope,
    language: Language,
    title: String,
    meta: DocumentMeta,
    search: String,
    search_hits: usize,
    selected: Option<(usize, usize)>,
    anchor: Option<usize>,
    font_size: f32,
    show_gutter: bool,
    scroll_to_line: Option<usize>,
    line_count: usize,
    max_columns: f32,
    highlights: LineHighlights,
}

impl CodeView {
    pub fn new(source: impl Into<String>, language: Language) -> Self {
        let rope = Rope::from_str(&source.into());
        let mut view = Self {
            rope,
            language,
            title: format!("untitled.{}", language.label().to_lowercase()),
            meta: DocumentMeta::new(
                "code",
                "Code",
                DocumentKind::Code {
                    language: language.label().to_owned(),
                },
            ),
            search: String::new(),
            search_hits: 0,
            selected: None,
            anchor: None,
            font_size: 13.0,
            show_gutter: true,
            scroll_to_line: None,
            line_count: 0,
            max_columns: 0.0,
            highlights: LineHighlights { lines: Vec::new() },
        };
        view.refresh();
        view
    }

    pub fn from_path(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let path = path.as_ref();
        let source = std::fs::read_to_string(path)?;
        let language = Language::from_path(path);
        let mut view = Self::new(source, language);
        view.title = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("code")
            .to_owned();
        view.meta = DocumentMeta::new(
            view.title.clone(),
            view.title.clone(),
            DocumentKind::Code {
                language: language.label().to_owned(),
            },
        )
        .with_path(path);
        Ok(view)
    }

    pub fn set_source(&mut self, source: impl Into<String>) {
        self.rope = Rope::from_str(&source.into());
        self.selected = None;
        self.anchor = None;
        self.refresh();
    }

    pub fn source(&self) -> String {
        self.rope.to_string()
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn set_language(&mut self, language: Language) {
        self.language = language;
        self.meta.kind = DocumentKind::Code {
            language: language.label().to_owned(),
        };
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
        self.meta.title = self.title.clone();
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size.clamp(9.0, 24.0);
        self
    }

    pub fn gutter(mut self, show: bool) -> Self {
        self.show_gutter = show;
        self
    }

    pub fn line_count(&self) -> usize {
        self.line_count
    }

    pub fn set_search(&mut self, query: impl Into<String>) {
        self.search = query.into();
        self.search_hits = if self.search.is_empty() {
            0
        } else {
            (0..self.line_count)
                .map(|index| self.line_ranges(index).len())
                .sum()
        };
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn search_hits(&self) -> usize {
        self.search_hits
    }

    pub fn scroll_to_line(&mut self, line: usize) {
        self.scroll_to_line = Some(line);
    }

    pub fn selected_range(&self) -> Option<(usize, usize)> {
        self.selected
    }

    pub fn selected_text(&self) -> Option<String> {
        let (start, end) = self.selected?;
        let mut text = String::new();
        for index in start..=end.min(self.line_count.saturating_sub(1)) {
            text.push_str(&self.rope.line(index).to_string());
        }
        Some(text)
    }

    fn refresh(&mut self) {
        self.line_count = self.rope.len_lines();
        self.highlights = highlight_source(&self.rope.to_string(), self.language);
        self.max_columns = (0..self.line_count)
            .map(|index| visual_width(&self.line_text(index)))
            .fold(0.0_f32, f32::max);
        if !self.search.is_empty() {
            let query = self.search.clone();
            self.set_search(query);
        }
    }

    fn line_text(&self, index: usize) -> String {
        if index >= self.line_count {
            return String::new();
        }
        self.rope
            .line(index)
            .to_string()
            .trim_end_matches('\n')
            .trim_end_matches('\r')
            .to_owned()
    }

    fn line_ranges(&self, index: usize) -> Vec<(usize, usize)> {
        if self.search.is_empty() {
            return Vec::new();
        }
        let line = self.line_text(index);
        find_ranges(&line, &self.search)
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let theme = ui.danmo_theme();
        let font = FontId::monospace(self.font_size);
        let color = theme.palette.label_secondary;
        let char_w = ui
            .painter()
            .layout_no_wrap("0".to_owned(), font.clone(), color)
            .size()
            .x
            .max(4.0);
        let row_h = (self.font_size * 1.55).round().max(16.0);
        let digits = self.line_count.max(1).to_string().len();
        let gutter_w = if self.show_gutter {
            digits as f32 * char_w + 22.0
        } else {
            0.0
        };
        let total_w = (gutter_w + self.max_columns * char_w + 40.0).max(ui.available_width());
        let total_h = self.line_count.max(1) as f32 * row_h;

        let mut copy_requested = false;

        ScrollArea::both()
            .id_salt(("danmo-code-view", self.title.as_str()))
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::click_and_drag());

                if response.clicked() || response.drag_started() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let line = line_at(pos, rect, row_h, self.line_count);
                        self.anchor = Some(line);
                        self.selected = Some((line, line));
                    }
                } else if response.dragged() {
                    if let (Some(pos), Some(anchor)) =
                        (response.interact_pointer_pos(), self.anchor)
                    {
                        let line = line_at(pos, rect, row_h, self.line_count);
                        self.selected = Some((anchor.min(line), anchor.max(line)));
                    }
                }

                if response.hovered()
                    && ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::C))
                {
                    copy_requested = self.selected.is_some();
                }

                let first = (viewport.min.y / row_h).floor().max(0.0) as usize;
                let last = ((viewport.max.y / row_h).ceil() as usize).min(self.line_count);
                let painter = ui.painter().with_clip_rect(ui.clip_rect());

                if gutter_w > 0.0 {
                    painter.rect_filled(
                        Rect::from_min_size(rect.min, Vec2::new(gutter_w, total_h)),
                        egui::CornerRadius::ZERO,
                        theme.palette.bg_base,
                    );
                    painter.line_segment(
                        [
                            egui::Pos2::new(rect.left() + gutter_w - 0.5, rect.top()),
                            egui::Pos2::new(rect.left() + gutter_w - 0.5, rect.bottom()),
                        ],
                        Stroke::new(1.0, theme.palette.border_hairline),
                    );
                }

                let hover_line = ui
                    .input(|input| input.pointer.hover_pos())
                    .filter(|pos| rect.contains(*pos))
                    .map(|pos| line_at(pos, rect, row_h, self.line_count));

                for index in first..last {
                    let top = rect.top() + index as f32 * row_h;
                    let row = Rect::from_min_size(
                        egui::Pos2::new(rect.left(), top),
                        Vec2::new(rect.width(), row_h),
                    );
                    if self
                        .selected
                        .is_some_and(|(start, end)| index >= start && index <= end)
                    {
                        painter.rect_filled(
                            row,
                            egui::CornerRadius::ZERO,
                            theme.palette.accent_tint,
                        );
                    } else if hover_line == Some(index) {
                        painter.rect_filled(
                            row,
                            egui::CornerRadius::ZERO,
                            theme.palette.surface_inset,
                        );
                    }

                    if gutter_w > 0.0 {
                        let number_color = if self
                            .selected
                            .is_some_and(|(start, end)| index >= start && index <= end)
                        {
                            theme.palette.label_secondary
                        } else {
                            theme.palette.label_quaternary
                        };
                        let galley = painter.layout_no_wrap(
                            (index + 1).to_string(),
                            theme.font_id(TextRole::MonoSmall),
                            number_color,
                        );
                        painter.galley(
                            egui::Pos2::new(
                                rect.left() + gutter_w - 10.0 - galley.size().x,
                                top + (row_h - galley.size().y) / 2.0,
                            ),
                            galley,
                            number_color,
                        );
                    }

                    let text_x = rect.left() + gutter_w + 10.0;
                    let job = line_job(
                        &theme,
                        &self.line_text(index),
                        self.highlights.tokens(index),
                        font.clone(),
                        row_h,
                        &self.line_ranges(index),
                    );
                    let galley = painter.layout_job(job);
                    painter.galley(
                        egui::Pos2::new(text_x, top + (row_h - galley.size().y) / 2.0),
                        galley,
                        color,
                    );
                }

                if let Some(line) = self.scroll_to_line.take() {
                    let y = rect.top() + line as f32 * row_h;
                    ui.scroll_to_rect(
                        Rect::from_min_size(
                            egui::Pos2::new(rect.left(), y),
                            Vec2::new(rect.width(), row_h),
                        ),
                        Some(Align::TOP),
                    );
                }

                let response = response.on_hover_cursor(egui::CursorIcon::Text);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Document, true, self.title.clone())
                });
            });

        if copy_requested {
            if let Some(text) = self.selected_text() {
                ui.ctx().copy_text(text);
            }
        }
    }
}

impl DocumentView for CodeView {
    fn meta(&self) -> &DocumentMeta {
        &self.meta
    }

    fn snapshot(&self) -> Option<EngineSnapshot> {
        Some(EngineSnapshot::new(1, self.rope.to_string().into_bytes()))
    }

    fn restore(&mut self, snapshot: EngineSnapshot) {
        if let Ok(text) = String::from_utf8(snapshot.bytes) {
            self.set_source(text);
        }
    }

    fn show(&mut self, ui: &mut Ui) {
        CodeView::show(self, ui);
    }
}

fn line_at(pos: egui::Pos2, rect: Rect, row_h: f32, line_count: usize) -> usize {
    let line = ((pos.y - rect.top()) / row_h).floor();
    line.clamp(0.0, line_count.saturating_sub(1) as f32) as usize
}

fn visual_width(line: &str) -> f32 {
    line.chars()
        .map(|ch| if is_wide(ch) { 2.0 } else { 1.0 })
        .sum()
}

fn is_wide(ch: char) -> bool {
    matches!(
        ch,
        '\u{1100}'..='\u{115F}'
            | '\u{2E80}'..='\u{A4CF}'
            | '\u{AC00}'..='\u{D7A3}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FE30}'..='\u{FE6F}'
            | '\u{FF00}'..='\u{FF60}'
            | '\u{FFE0}'..='\u{FFE6}'
    )
}

pub(crate) fn line_job(
    theme: &Theme,
    line: &str,
    tokens: &[crate::syntax::Token],
    font: FontId,
    row_h: f32,
    search: &[(usize, usize)],
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;

    let mut push = |start: usize, end: usize, color: Color32| {
        append_segment(
            &mut job, line, start, end, color, search, theme, &font, row_h,
        );
    };

    let mut cursor = 0;
    for token in tokens {
        let start = token.range.start.min(line.len());
        let end = token.range.end.min(line.len());
        if start >= end || start < cursor {
            continue;
        }
        if start > cursor {
            push(cursor, start, theme.palette.label_secondary);
        }
        push(start, end, token_color(theme, token.kind));
        cursor = end;
    }
    if cursor < line.len() {
        push(cursor, line.len(), theme.palette.label_secondary);
    }
    job
}

#[allow(clippy::too_many_arguments)]
fn append_segment(
    job: &mut egui::text::LayoutJob,
    line: &str,
    start: usize,
    end: usize,
    color: Color32,
    search: &[(usize, usize)],
    theme: &Theme,
    font: &FontId,
    row_h: f32,
) {
    if start >= end {
        return;
    }
    let format = TextFormat {
        font_id: font.clone(),
        color,
        line_height: Some(row_h),
        ..Default::default()
    };
    let mut cursor = start;
    for (range_start, range_end) in search {
        let match_start = (*range_start).max(start);
        let match_end = (*range_end).min(end);
        if match_start >= match_end {
            continue;
        }
        if match_start > cursor {
            job.append(&line[cursor..match_start], 0.0, format.clone());
        }
        let mut highlight = format.clone();
        highlight.background = theme.palette.warning_surface;
        highlight.color = theme.palette.label_primary;
        job.append(&line[match_start..match_end], 0.0, highlight);
        cursor = match_end;
    }
    if cursor < end {
        job.append(&line[cursor..end], 0.0, format);
    }
}

/// Find byte ranges in a segment using absolute search ranges for the line.
fn find_ranges(haystack: &str, needle: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    if needle.is_empty() || haystack.is_empty() {
        return ranges;
    }
    if haystack.is_ascii() && needle.is_ascii() {
        let lower = haystack.to_ascii_lowercase();
        let needle = needle.to_ascii_lowercase();
        let mut cursor = 0;
        while let Some(pos) = lower[cursor..].find(&needle) {
            let start = cursor + pos;
            let end = start + needle.len();
            ranges.push((start, end));
            cursor = end.max(start + 1);
            if cursor >= lower.len() {
                break;
            }
        }
    } else {
        let mut cursor = 0;
        while let Some(pos) = haystack[cursor..].find(needle) {
            let start = cursor + pos;
            let end = start + needle.len();
            ranges.push((start, end));
            cursor = end.max(start + 1);
            if cursor >= haystack.len() {
                break;
            }
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_ranges_are_byte_safe() {
        let text = "fn 名字() { let x = \"中文\"; }";
        let ranges = find_ranges(text, "中文");
        assert_eq!(ranges.len(), 1);
        assert_eq!(&text[ranges[0].0..ranges[0].1], "中文");
    }

    #[test]
    fn wide_characters_take_two_columns() {
        assert_eq!(visual_width("abc"), 3.0);
        assert_eq!(visual_width("中文"), 4.0);
    }

    #[test]
    fn line_text_strips_newlines() {
        let view = CodeView::new("a\r\nb\n", Language::Plain);
        assert_eq!(view.line_text(0), "a");
        assert_eq!(view.line_text(1), "b");
    }

    #[test]
    fn selected_text_joins_lines() {
        let mut view = CodeView::new("one\ntwo\nthree\n", Language::Plain);
        view.selected = Some((0, 1));
        assert_eq!(view.selected_text().unwrap(), "one\ntwo\n");
    }

    #[test]
    fn search_hits_count_all_lines() {
        let mut view = CodeView::new("alpha\nbeta alpha\n", Language::Plain);
        view.set_search("alpha");
        assert_eq!(view.search_hits(), 2);
    }
}
