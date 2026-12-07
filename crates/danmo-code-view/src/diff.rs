//! Unified and split diffs for agent change review.

use egui::{Align, Color32, CornerRadius, FontId, Rect, ScrollArea, Sense, Ui, Vec2};

use danmo_ui_core::TextRole;
use danmo_ui_egui::{rich_text, ThemeExt};
use similar::{ChangeTag, TextDiff};

use crate::highlights::{highlight_source, LineHighlights};
use crate::line_job;
use crate::syntax::{Language, Token};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffMode {
    #[default]
    Unified,
    Split,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiffStats {
    pub additions: usize,
    pub deletions: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowKind {
    Equal,
    Delete,
    Insert,
}

#[derive(Clone, Debug)]
struct DiffRow {
    kind: RowKind,
    old_line: Option<usize>,
    new_line: Option<usize>,
    old_text: String,
    new_text: String,
}

#[derive(Clone, Debug)]
struct UnifiedLine {
    kind: RowKind,
    old_line: Option<usize>,
    new_line: Option<usize>,
    text: String,
}

pub struct DiffView {
    old: String,
    new: String,
    language: Language,
    mode: DiffMode,
    rows: Vec<DiffRow>,
    unified: Vec<UnifiedLine>,
    stats: DiffStats,
    font_size: f32,
    max_columns: f32,
    show_header: bool,
    old_highlights: LineHighlights,
    new_highlights: LineHighlights,
}

impl DiffView {
    pub fn new(old: impl Into<String>, new: impl Into<String>, language: Language) -> Self {
        let mut view = Self {
            old: old.into(),
            new: new.into(),
            language,
            mode: DiffMode::Unified,
            rows: Vec::new(),
            unified: Vec::new(),
            stats: DiffStats::default(),
            font_size: 12.5,
            max_columns: 0.0,
            show_header: true,
            old_highlights: LineHighlights { lines: Vec::new() },
            new_highlights: LineHighlights { lines: Vec::new() },
        };
        view.rebuild();
        view
    }

    pub fn set_sources(&mut self, old: impl Into<String>, new: impl Into<String>) {
        self.old = old.into();
        self.new = new.into();
        self.rebuild();
    }

    pub fn mode(mut self, mode: DiffMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn header(mut self, show: bool) -> Self {
        self.show_header = show;
        self
    }

    pub fn stats(&self) -> DiffStats {
        self.stats
    }

    pub fn is_empty(&self) -> bool {
        self.stats.additions == 0 && self.stats.deletions == 0
    }

    fn rebuild(&mut self) {
        use similar::DiffTag;
        let diff = TextDiff::from_lines(&self.old, &self.new);
        let mut rows = Vec::new();
        let mut unified = Vec::new();
        let mut stats = DiffStats::default();

        for op in diff.ops() {
            match op.tag() {
                DiffTag::Equal => {
                    for change in diff.iter_changes(op) {
                        let text = trim_line(change.value());
                        let old_line = change.old_index().map(|index| index + 1);
                        let new_line = change.new_index().map(|index| index + 1);
                        rows.push(DiffRow {
                            kind: RowKind::Equal,
                            old_line,
                            new_line,
                            old_text: text.clone(),
                            new_text: text.clone(),
                        });
                        unified.push(UnifiedLine {
                            kind: RowKind::Equal,
                            old_line,
                            new_line,
                            text,
                        });
                    }
                }
                DiffTag::Delete => {
                    for change in diff.iter_changes(op) {
                        let text = trim_line(change.value());
                        let old_line = change.old_index().map(|index| index + 1);
                        stats.deletions += 1;
                        rows.push(DiffRow {
                            kind: RowKind::Delete,
                            old_line,
                            new_line: None,
                            old_text: text.clone(),
                            new_text: String::new(),
                        });
                        unified.push(UnifiedLine {
                            kind: RowKind::Delete,
                            old_line,
                            new_line: None,
                            text,
                        });
                    }
                }
                DiffTag::Insert => {
                    for change in diff.iter_changes(op) {
                        let text = trim_line(change.value());
                        let new_line = change.new_index().map(|index| index + 1);
                        stats.additions += 1;
                        rows.push(DiffRow {
                            kind: RowKind::Insert,
                            old_line: None,
                            new_line,
                            old_text: String::new(),
                            new_text: text.clone(),
                        });
                        unified.push(UnifiedLine {
                            kind: RowKind::Insert,
                            old_line: None,
                            new_line,
                            text,
                        });
                    }
                }
                DiffTag::Replace => {
                    let mut deletes: Vec<(usize, String)> = Vec::new();
                    let mut inserts: Vec<(usize, String)> = Vec::new();
                    for change in diff.iter_changes(op) {
                        let text = trim_line(change.value());
                        match change.tag() {
                            ChangeTag::Delete => {
                                stats.deletions += 1;
                                if let Some(index) = change.old_index() {
                                    deletes.push((index + 1, text));
                                }
                            }
                            ChangeTag::Insert => {
                                stats.additions += 1;
                                if let Some(index) = change.new_index() {
                                    inserts.push((index + 1, text));
                                }
                            }
                            ChangeTag::Equal => {}
                        }
                    }
                    for offset in 0..deletes.len().max(inserts.len()) {
                        let delete = deletes.get(offset);
                        let insert = inserts.get(offset);
                        rows.push(DiffRow {
                            kind: if delete.is_some() {
                                RowKind::Delete
                            } else {
                                RowKind::Insert
                            },
                            old_line: delete.map(|(line, _)| *line),
                            new_line: insert.map(|(line, _)| *line),
                            old_text: delete.map(|(_, text)| text.clone()).unwrap_or_default(),
                            new_text: insert.map(|(_, text)| text.clone()).unwrap_or_default(),
                        });
                    }
                    for (old_line, text) in deletes {
                        unified.push(UnifiedLine {
                            kind: RowKind::Delete,
                            old_line: Some(old_line),
                            new_line: None,
                            text,
                        });
                    }
                    for (new_line, text) in inserts {
                        unified.push(UnifiedLine {
                            kind: RowKind::Insert,
                            old_line: None,
                            new_line: Some(new_line),
                            text,
                        });
                    }
                }
            }
        }

        self.old_highlights = highlight_source(&self.old, self.language);
        self.new_highlights = highlight_source(&self.new, self.language);
        self.max_columns = rows
            .iter()
            .flat_map(|row| [visual_width(&row.old_text), visual_width(&row.new_text)])
            .fold(0.0_f32, f32::max)
            .max(
                unified
                    .iter()
                    .map(|row| visual_width(&row.text))
                    .fold(0.0, f32::max),
            );
        self.rows = rows;
        self.unified = unified;
        self.stats = stats;
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let theme = ui.danmo_theme();
        if self.show_header {
            ui.horizontal(|ui| {
                danmo_ui_egui::Badge::new(format!("+{}", self.stats.additions))
                    .tone(danmo_ui_egui::Tone::Success)
                    .show(ui);
                danmo_ui_egui::Badge::new(format!("-{}", self.stats.deletions))
                    .tone(danmo_ui_egui::Tone::Danger)
                    .show(ui);
                ui.add_space(6.0);
                ui.label(rich_text(
                    &theme,
                    TextRole::Caption,
                    theme.palette.label_tertiary,
                    self.language.label(),
                ));
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    let options = [(DiffMode::Split, "分栏"), (DiffMode::Unified, "统一")];
                    let mut mode = self.mode;
                    if danmo_ui_egui::Segmented::new("danmo-diff-mode", &mut mode, &options)
                        .show(ui)
                        .changed()
                    {
                        self.mode = mode;
                    }
                });
            });
            ui.add_space(6.0);
        }

        if self.is_empty() {
            danmo_ui_egui::EmptyState::new(danmo_ui_core::Icon::Check, "没有改动")
                .description("工作区与快照一致")
                .show(ui);
            return;
        }

        match self.mode {
            DiffMode::Unified => self.show_unified(ui),
            DiffMode::Split => self.show_split(ui),
        }
    }

    fn show_unified(&mut self, ui: &mut Ui) {
        let theme = ui.danmo_theme();
        let font = FontId::monospace(self.font_size);
        let row_h = (self.font_size * 1.6).round().max(16.0);
        let char_w = ui
            .painter()
            .layout_no_wrap("0".to_owned(), font.clone(), theme.palette.label_secondary)
            .size()
            .x
            .max(4.0);
        let max_line = self
            .unified
            .iter()
            .filter_map(|line| line.old_line.max(line.new_line))
            .max()
            .unwrap_or(1);
        let digit_w = max_line.to_string().len() as f32 * char_w;
        let gutter = 40.0 + digit_w * 2.0;
        let total_w = (gutter + self.max_columns * char_w + 40.0).max(ui.available_width());
        let total_h = self.unified.len().max(1) as f32 * row_h;

        ScrollArea::both()
            .id_salt("danmo-diff-unified")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::hover());
                let first = (viewport.min.y / row_h).floor().max(0.0) as usize;
                let last = ((viewport.max.y / row_h).ceil() as usize).min(self.unified.len());
                let painter = ui.painter().with_clip_rect(ui.clip_rect());

                for (index, line) in self.unified.iter().enumerate().take(last).skip(first) {
                    let top = rect.top() + index as f32 * row_h;
                    let row = Rect::from_min_size(
                        egui::Pos2::new(rect.left(), top),
                        Vec2::new(rect.width(), row_h),
                    );
                    let (bg, sign, sign_color) = match line.kind {
                        RowKind::Equal => (Color32::TRANSPARENT, "", theme.palette.label_tertiary),
                        RowKind::Delete => {
                            (theme.palette.danger_surface, "-", theme.palette.danger)
                        }
                        RowKind::Insert => {
                            (theme.palette.success_surface, "+", theme.palette.success)
                        }
                    };
                    if bg != Color32::TRANSPARENT {
                        painter.rect_filled(row, CornerRadius::ZERO, bg);
                    }
                    paint_gutter(
                        &painter,
                        rect,
                        row,
                        row_h,
                        &theme,
                        line.old_line,
                        line.new_line,
                        digit_w,
                    );
                    let sign_galley = painter.layout_no_wrap(
                        sign.to_owned(),
                        theme.font_id(TextRole::MonoSmall),
                        sign_color,
                    );
                    painter.galley(
                        egui::Pos2::new(
                            rect.left() + 24.0 + digit_w * 2.0,
                            top + (row_h - sign_galley.size().y) / 2.0,
                        ),
                        sign_galley,
                        sign_color,
                    );
                    let tokens = match line.kind {
                        RowKind::Delete => self
                            .old_highlights
                            .tokens(line.old_line.unwrap_or(1).saturating_sub(1)),
                        RowKind::Insert => self
                            .new_highlights
                            .tokens(line.new_line.unwrap_or(1).saturating_sub(1)),
                        RowKind::Equal => self
                            .new_highlights
                            .tokens(line.new_line.unwrap_or(1).saturating_sub(1)),
                    };
                    let job = line_job(&theme, &line.text, tokens, font.clone(), row_h, &[]);
                    let galley = painter.layout_job(job);
                    painter.galley(
                        egui::Pos2::new(
                            rect.left() + gutter,
                            top + (row_h - galley.size().y) / 2.0,
                        ),
                        galley,
                        theme.palette.label_secondary,
                    );
                }
            });
    }

    fn show_split(&mut self, ui: &mut Ui) {
        let theme = ui.danmo_theme();
        let font = FontId::monospace(self.font_size);
        let row_h = (self.font_size * 1.6).round().max(16.0);
        let row_count = self.rows.len().max(1);
        let total_h = row_count as f32 * row_h;
        let width = ui.available_width();
        let char_w = ui
            .painter()
            .layout_no_wrap("0".to_owned(), font.clone(), theme.palette.label_secondary)
            .size()
            .x
            .max(4.0);
        let half = (38.0 + self.max_columns * char_w + 16.0).max((width - 7.0) / 2.0);
        let total_w = half * 2.0 + 7.0;

        ScrollArea::both()
            .id_salt("danmo-diff-split")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::hover());
                let first = (viewport.min.y / row_h).floor().max(0.0) as usize;
                let last = ((viewport.max.y / row_h).ceil() as usize).min(self.rows.len());
                let painter = ui.painter().with_clip_rect(ui.clip_rect());
                let left_rect = Rect::from_min_max(
                    rect.min,
                    egui::Pos2::new(rect.left() + half, rect.bottom()),
                );
                let right_rect = Rect::from_min_max(
                    egui::Pos2::new(rect.left() + half + 7.0, rect.top()),
                    rect.max,
                );
                painter.rect_filled(
                    Rect::from_min_max(
                        egui::Pos2::new(rect.left() + half + 3.0, rect.top()),
                        egui::Pos2::new(rect.left() + half + 4.0, rect.bottom()),
                    ),
                    CornerRadius::ZERO,
                    theme.palette.border_hairline,
                );

                for (index, row) in self.rows.iter().enumerate().take(last).skip(first) {
                    let top = rect.top() + index as f32 * row_h;
                    let row_rect = Rect::from_min_size(
                        egui::Pos2::new(rect.left(), top),
                        Vec2::new(rect.width(), row_h),
                    );
                    if (row.kind == RowKind::Delete || row.old_text != row.new_text)
                        && !row.old_text.is_empty()
                    {
                        painter.rect_filled(
                            Rect::from_min_size(
                                egui::Pos2::new(left_rect.left(), top),
                                Vec2::new(left_rect.width(), row_h),
                            ),
                            CornerRadius::ZERO,
                            theme.palette.danger_surface,
                        );
                    }
                    if (row.kind == RowKind::Insert || row.old_text != row.new_text)
                        && !row.new_text.is_empty()
                    {
                        painter.rect_filled(
                            Rect::from_min_size(
                                egui::Pos2::new(right_rect.left(), top),
                                Vec2::new(right_rect.width(), row_h),
                            ),
                            CornerRadius::ZERO,
                            theme.palette.success_surface,
                        );
                    }
                    let _ = row_rect;
                    paint_split_side(
                        ui,
                        &painter,
                        left_rect,
                        top,
                        row_h,
                        row.old_line,
                        &row.old_text,
                        &theme,
                        font.clone(),
                        !row.old_text.is_empty(),
                        self.old_highlights
                            .tokens(row.old_line.unwrap_or(1).saturating_sub(1)),
                    );
                    paint_split_side(
                        ui,
                        &painter,
                        right_rect,
                        top,
                        row_h,
                        row.new_line,
                        &row.new_text,
                        &theme,
                        font.clone(),
                        !row.new_text.is_empty(),
                        self.new_highlights
                            .tokens(row.new_line.unwrap_or(1).saturating_sub(1)),
                    );
                }
            });
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_gutter(
    painter: &egui::Painter,
    rect: Rect,
    row: Rect,
    row_h: f32,
    theme: &danmo_ui_core::Theme,
    old_line: Option<usize>,
    new_line: Option<usize>,
    digit_w: f32,
) {
    let font = theme.font_id(TextRole::MonoSmall);
    let old_right = rect.left() + 8.0 + digit_w;
    let new_right = old_right + 8.0 + digit_w;
    for (right, number) in [(old_right, old_line), (new_right, new_line)] {
        if let Some(number) = number {
            let galley = painter.layout_no_wrap(
                number.to_string(),
                font.clone(),
                theme.palette.label_quaternary,
            );
            painter.galley(
                egui::Pos2::new(
                    right - galley.size().x,
                    row.top() + (row_h - galley.size().y) / 2.0,
                ),
                galley,
                theme.palette.label_quaternary,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_split_side(
    _ui: &Ui,
    painter: &egui::Painter,
    side: Rect,
    top: f32,
    row_h: f32,
    line_no: Option<usize>,
    text: &str,
    theme: &danmo_ui_core::Theme,
    font: FontId,
    enabled: bool,
    tokens: &[Token],
) {
    if !enabled || text.is_empty() {
        return;
    }
    let number_galley = line_no.map(|number| {
        painter.layout_no_wrap(
            number.to_string(),
            theme.font_id(TextRole::MonoSmall),
            theme.palette.label_quaternary,
        )
    });
    if let Some(galley) = number_galley {
        painter.galley(
            egui::Pos2::new(
                side.left() + 30.0 - galley.size().x,
                top + (row_h - galley.size().y) / 2.0,
            ),
            galley,
            theme.palette.label_quaternary,
        );
    }
    let job = line_job(theme, text, tokens, font, row_h, &[]);
    let galley = painter.layout_job(job);
    let clipped = painter.with_clip_rect(Rect::from_min_max(
        egui::Pos2::new(side.left() + 38.0, top),
        egui::Pos2::new(side.right(), top + row_h),
    ));
    clipped.galley(
        egui::Pos2::new(side.left() + 38.0, top + (row_h - galley.size().y) / 2.0),
        galley,
        theme.palette.label_secondary,
    );
}

fn trim_line(text: &str) -> String {
    text.trim_end_matches('\n')
        .trim_end_matches('\r')
        .to_owned()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_additions_and_deletions() {
        let diff = DiffView::new("a\nb\nc\n", "a\nB\nc\nd\n", Language::Plain);
        let stats = diff.stats();
        assert_eq!(stats.additions, 2);
        assert_eq!(stats.deletions, 1);
    }

    #[test]
    fn identical_sources_have_no_changes() {
        let diff = DiffView::new("same\n", "same\n", Language::Plain);
        assert!(diff.is_empty());
    }

    #[test]
    fn split_rows_pair_replacements() {
        let diff = DiffView::new("one\ntwo\nthree\n", "one\nTWO\nthree\n", Language::Plain);
        assert!(diff
            .rows
            .iter()
            .any(|row| row.old_text == "two" && row.new_text == "TWO"));
    }

    #[test]
    fn chinese_lines_are_wide() {
        assert_eq!(visual_width("中文"), 4.0);
    }
}
