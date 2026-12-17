//! Unified and split diffs for agent change review.

use egui::{
    Align, Color32, CornerRadius, FontId, Key, Pos2, Rect, ScrollArea, Sense, Stroke, Ui, Vec2,
};

use danmo_ui_core::{Icon, TextRole};
use danmo_ui_egui::{rich_text, ThemeExt};
use similar::{ChangeTag, TextDiff};

use crate::highlights::{highlight_source, LineHighlights};
use crate::syntax::{Language, Token};
use crate::{find_ranges, line_job, Overlays};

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

/// Unchanged lines one separator reveals at a time.
const EXPAND_STEP: usize = 20;

/// How an unchanged range between hunks is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fold {
    Folded { top: usize, bottom: usize },
    Expanded,
}

impl Fold {
    fn shown(self, len: usize) -> (usize, usize) {
        match self {
            Self::Folded { top, bottom } => (top, bottom),
            Self::Expanded => (len, 0),
        }
    }

    fn reveal(self, len: usize, up: bool, all: bool) -> Self {
        if all {
            return Self::Expanded;
        }
        let (mut top, mut bottom) = self.shown(len);
        let hidden = len.saturating_sub(top + bottom);
        let step = hidden.min(EXPAND_STEP);
        if up {
            top += step;
        } else {
            bottom += step;
        }
        if top + bottom >= len {
            Self::Expanded
        } else {
            Self::Folded { top, bottom }
        }
    }
}

/// One row of the on-screen list: a document row, or a folded range's separator.
enum Visible {
    Row(usize),
    Separator { gap: usize, hidden: usize },
}

/// Which line of a split row a match sits on; unified rows have one side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Unified,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DiffMatch {
    index: usize,
    side: Side,
    start: usize,
    end: usize,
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
    old_emphasis: Option<(usize, usize)>,
    new_emphasis: Option<(usize, usize)>,
}

#[derive(Clone, Debug)]
struct UnifiedLine {
    kind: RowKind,
    old_line: Option<usize>,
    new_line: Option<usize>,
    text: String,
    /// The changed words of a replacement line pair.
    emphasis: Option<(usize, usize)>,
}

pub struct DiffView {
    old: String,
    new: String,
    language: Language,
    mode: DiffMode,
    rows: Vec<DiffRow>,
    unified: Vec<UnifiedLine>,
    /// Unchanged ranges between hunks: (first row, length) in each row list.
    gaps_unified: Vec<(usize, usize)>,
    gaps_split: Vec<(usize, usize)>,
    folds: Vec<Fold>,
    search: String,
    matches: Vec<DiffMatch>,
    active_match: Option<usize>,
    /// Selected row in the visible list, for review navigation and copy.
    selected: Option<usize>,
    anchor: Option<usize>,
    scroll_to_row: Option<usize>,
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
            gaps_unified: Vec::new(),
            gaps_split: Vec::new(),
            search: String::new(),
            matches: Vec::new(),
            active_match: None,
            folds: Vec::new(),
            selected: None,
            anchor: None,
            scroll_to_row: None,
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
        self.rematch();
        self
    }

    /// Switch view mode, re-materializing search hits for it.
    /// Build a review view from a unified git patch. Missing inter-hunk context
    /// is represented by empty equal lines so hunk alignment and add/del stats
    /// stay useful even though the full file texts are not available.
    pub fn from_patch(patch: &str, language: Language) -> Self {
        let mut old = String::new();
        let mut new = String::new();
        let mut old_line = 0usize;
        for line in patch.lines() {
            if line.starts_with("@@") {
                if let Some((old_start, _new_start)) = parse_hunk_header(line) {
                    while old_line + 1 < old_start {
                        old.push('\n');
                        new.push('\n');
                        old_line += 1;
                    }
                    old_line = old_start.saturating_sub(1);
                }
                continue;
            }
            if line.starts_with("+++") || line.starts_with("---") || line.starts_with("diff ") {
                continue;
            }
            if let Some(rest) = line.strip_prefix('+') {
                new.push_str(rest);
                new.push('\n');
            } else if let Some(rest) = line.strip_prefix('-') {
                old.push_str(rest);
                old.push('\n');
                old_line += 1;
            } else if let Some(rest) = line.strip_prefix(' ') {
                old.push_str(rest);
                old.push('\n');
                new.push_str(rest);
                new.push('\n');
                old_line += 1;
            }
        }
        Self::new(old, new, language)
    }

    pub fn set_mode(&mut self, mode: DiffMode) {
        if self.mode != mode {
            self.mode = mode;
            self.rematch();
        }
    }

    /// Highlight every occurrence of `query` in the diff's lines.
    pub fn set_search(&mut self, query: impl Into<String>) {
        self.search = query.into();
        self.rematch();
    }

    fn rematch(&mut self) {
        self.matches.clear();
        self.active_match = None;
        if self.search.is_empty() {
            return;
        }
        match self.mode {
            DiffMode::Unified => {
                for (index, line) in self.unified.iter().enumerate() {
                    for (start, end) in find_ranges(&line.text, &self.search) {
                        self.matches.push(DiffMatch {
                            index,
                            side: Side::Unified,
                            start,
                            end,
                        });
                    }
                }
            }
            DiffMode::Split => {
                for (index, row) in self.rows.iter().enumerate() {
                    for (start, end) in find_ranges(&row.old_text, &self.search) {
                        self.matches.push(DiffMatch {
                            index,
                            side: Side::Left,
                            start,
                            end,
                        });
                    }
                    for (start, end) in find_ranges(&row.new_text, &self.search) {
                        self.matches.push(DiffMatch {
                            index,
                            side: Side::Right,
                            start,
                            end,
                        });
                    }
                }
            }
        }
        self.matches.sort_by_key(|hit| (hit.index, hit.start));
        self.active_match = (!self.matches.is_empty()).then_some(0);
    }

    pub fn search_hits(&self) -> usize {
        self.matches.len()
    }

    pub fn active_match(&self) -> Option<(usize, usize)> {
        self.active_match
            .map(|index| (index + 1, self.matches.len()))
    }

    pub fn next_match(&mut self) -> Option<usize> {
        self.step_match(true)
    }

    pub fn prev_match(&mut self) -> Option<usize> {
        self.step_match(false)
    }

    fn step_match(&mut self, forward: bool) -> Option<usize> {
        if self.matches.is_empty() {
            return None;
        }
        let len = self.matches.len();
        let next = match self.active_match {
            Some(index) if forward => (index + 1) % len,
            Some(index) => (index + len - 1) % len,
            None => 0,
        };
        self.active_match = Some(next);
        let index = self.matches[next].index;
        let position = self.reveal_index(index)?;
        self.selected = Some(position);
        self.anchor = Some(position);
        self.scroll_to_row = Some(position);
        Some(index)
    }

    /// Expand the fold hiding `index`, then its position in the visible list.
    fn reveal_index(&mut self, index: usize) -> Option<usize> {
        let mode = self.mode;
        let gaps = self.gaps(mode).to_vec();
        for (gap, (start, len)) in gaps.iter().enumerate() {
            if index >= *start && index < start + len {
                self.folds[gap] = Fold::Expanded;
                break;
            }
        }
        self.visible(mode)
            .iter()
            .position(|row| matches!(row, Visible::Row(position) if *position == index))
    }

    pub fn clear_search(&mut self) {
        self.search.clear();
        self.matches.clear();
        self.active_match = None;
    }

    fn matches_for(&self, index: usize, side: Side) -> Vec<(usize, usize)> {
        self.matches
            .iter()
            .filter(|hit| hit.index == index && hit.side == side)
            .map(|hit| (hit.start, hit.end))
            .collect()
    }

    fn active_for(&self, index: usize, side: Side) -> Option<(usize, usize)> {
        self.active_match
            .and_then(|active| self.matches.get(active))
            .filter(|hit| hit.index == index && hit.side == side)
            .map(|hit| (hit.start, hit.end))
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
                            old_emphasis: None,
                            new_emphasis: None,
                        });
                        unified.push(UnifiedLine {
                            kind: RowKind::Equal,
                            old_line,
                            new_line,
                            text,
                            emphasis: None,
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
                            old_emphasis: None,
                            new_emphasis: None,
                        });
                        unified.push(UnifiedLine {
                            kind: RowKind::Delete,
                            old_line,
                            new_line: None,
                            text,
                            emphasis: None,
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
                            old_emphasis: None,
                            new_emphasis: None,
                        });
                        unified.push(UnifiedLine {
                            kind: RowKind::Insert,
                            old_line: None,
                            new_line,
                            text,
                            emphasis: None,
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
                    // Word-level spans for each paired replacement line.
                    let spans: Vec<WordSpans> = (0..deletes.len().max(inserts.len()))
                        .map(|offset| match (deletes.get(offset), inserts.get(offset)) {
                            (Some((_, old)), Some((_, new))) => word_spans(old, new),
                            _ => (None, None),
                        })
                        .collect();
                    for (offset, (old_emphasis, new_emphasis)) in spans.iter().enumerate() {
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
                            old_emphasis: *old_emphasis,
                            new_emphasis: *new_emphasis,
                        });
                    }
                    for (index, (old_line, text)) in deletes.into_iter().enumerate() {
                        unified.push(UnifiedLine {
                            kind: RowKind::Delete,
                            old_line: Some(old_line),
                            new_line: None,
                            text,
                            emphasis: spans.get(index).and_then(|spans| spans.0),
                        });
                    }
                    for (index, (new_line, text)) in inserts.into_iter().enumerate() {
                        unified.push(UnifiedLine {
                            kind: RowKind::Insert,
                            old_line: None,
                            new_line: Some(new_line),
                            text,
                            emphasis: spans.get(index).and_then(|spans| spans.1),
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
        self.gaps_unified = equal_runs(
            self.unified
                .iter()
                .map(|line| line.kind)
                .collect::<Vec<_>>()
                .as_slice(),
        );
        self.gaps_split = equal_runs(
            self.rows
                .iter()
                .map(|row| row.kind)
                .collect::<Vec<_>>()
                .as_slice(),
        );
        self.folds = vec![Fold::Folded { top: 0, bottom: 0 }; self.gaps_unified.len()];
        self.selected = None;
        self.anchor = None;
    }

    fn gaps(&self, mode: DiffMode) -> &[(usize, usize)] {
        match mode {
            DiffMode::Unified => &self.gaps_unified,
            DiffMode::Split => &self.gaps_split,
        }
    }

    fn unit_len(&self, mode: DiffMode) -> usize {
        match mode {
            DiffMode::Unified => self.unified.len(),
            DiffMode::Split => self.rows.len(),
        }
    }

    /// Document rows and folded-range separators in display order.
    fn visible(&self, mode: DiffMode) -> Vec<Visible> {
        let gaps = self.gaps(mode);
        let unit_len = self.unit_len(mode);
        let mut rows = Vec::with_capacity(unit_len);
        let mut gap = 0;
        let mut index = 0;
        while index < unit_len {
            if let Some(&(start, len)) = gaps.get(gap) {
                if index == start {
                    let fold = self.folds.get(gap).copied().unwrap_or(Fold::Expanded);
                    let (top, bottom) = fold.shown(len);
                    let hidden = len.saturating_sub(top + bottom);
                    for row in start..(start + top).min(start + len) {
                        rows.push(Visible::Row(row));
                    }
                    if hidden > 0 {
                        rows.push(Visible::Separator { gap, hidden });
                    }
                    for row in (start + len).saturating_sub(bottom)..start + len {
                        rows.push(Visible::Row(row));
                    }
                    index = start + len;
                    gap += 1;
                    continue;
                }
            }
            rows.push(Visible::Row(index));
            index += 1;
        }
        rows
    }

    fn reveal(&mut self, gap: usize, up: bool, all: bool) {
        let Some(&(_, len)) = self.gaps_unified.get(gap) else {
            return;
        };
        if let Some(fold) = self.folds.get_mut(gap) {
            *fold = fold.reveal(len, up, all);
        }
    }

    /// Show every unchanged range, or fold it back to separators.
    pub fn set_all_folded(&mut self, folded: bool) {
        for (index, (_, len)) in self.gaps_unified.clone().into_iter().enumerate() {
            self.folds[index] = if folded {
                Fold::Folded { top: 0, bottom: 0 }
            } else {
                Fold::Expanded
            };
            let _ = len;
        }
    }

    pub fn all_folded(&self) -> bool {
        !self.folds.is_empty()
            && self
                .folds
                .iter()
                .all(|fold| matches!(fold, Fold::Folded { top: 0, bottom: 0 }))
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
                        self.set_mode(mode);
                    }
                    if !self.gaps_unified.is_empty() {
                        ui.separator();
                        let folded = self.all_folded();
                        let label = if folded {
                            "展开全部未修改行"
                        } else {
                            "折叠未修改行"
                        };
                        let icon = if folded {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronUp
                        };
                        if danmo_ui_egui::IconButton::new(icon, label)
                            .size(danmo_ui_egui::ControlSize::Small)
                            .selected(folded)
                            .show(ui)
                            .clicked()
                        {
                            self.set_all_folded(!folded);
                        }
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

        self.handle_keys(ui);
        match self.mode {
            DiffMode::Unified => self.show_unified(ui),
            DiffMode::Split => self.show_split(ui),
        }
    }

    /// Review navigation: next/previous change, line step, copy, clear.
    fn handle_keys(&mut self, ui: &mut Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (next_hunk, prev_hunk, down, up, copy, escape) = ui.input(|input| {
            (
                input.key_pressed(Key::CloseBracket) && !input.modifiers.command,
                input.key_pressed(Key::OpenBracket) && !input.modifiers.command,
                input.key_pressed(Key::J) && !input.modifiers.command,
                input.key_pressed(Key::K) && !input.modifiers.command,
                input.modifiers.command && input.key_pressed(Key::C),
                input.key_pressed(Key::Escape),
            )
        });
        if escape {
            self.selected = None;
            self.anchor = None;
            return;
        }
        let visible = self.visible(self.mode);
        if visible.is_empty() {
            return;
        }
        let is_change = |position: usize| match visible.get(position) {
            Some(Visible::Row(index)) => {
                Self::row_kind(self.mode, &self.unified, &self.rows, *index)
                    .is_some_and(|kind| kind != RowKind::Equal)
            }
            _ => false,
        };
        let mut target = self.selected;
        if next_hunk {
            target = (0..visible.len())
                .skip(self.selected.map_or(0, |selected| selected + 1))
                .find(|position| is_change(*position))
                .or_else(|| {
                    (0..visible.len())
                        .rev()
                        .find(|position| is_change(*position))
                });
        } else if prev_hunk {
            let start = self.selected.unwrap_or(visible.len());
            target = (0..start.min(visible.len()))
                .rev()
                .find(|position| is_change(*position))
                .or_else(|| (0..visible.len()).find(|position| is_change(*position)));
        } else if down || up {
            let current = self.selected.unwrap_or(0);
            target = Some(if down {
                (current + 1).min(visible.len() - 1)
            } else {
                current.saturating_sub(1)
            });
        }
        if let Some(target) = target {
            self.selected = Some(target);
            self.anchor = Some(target);
            self.scroll_to_row = Some(target);
        }
        if copy {
            if let Some(position) = self.selected {
                if let Some(text) = self.row_copy_text(&visible, position) {
                    ui.ctx().copy_text(text);
                }
            }
        }
    }

    fn row_kind(
        mode: DiffMode,
        unified: &[UnifiedLine],
        rows: &[DiffRow],
        index: usize,
    ) -> Option<RowKind> {
        match mode {
            DiffMode::Unified => unified.get(index).map(|line| line.kind),
            DiffMode::Split => rows.get(index).map(|row| row.kind),
        }
    }

    fn row_copy_text(&self, visible: &[Visible], position: usize) -> Option<String> {
        let Some(Visible::Row(index)) = visible.get(position) else {
            return None;
        };
        match self.mode {
            DiffMode::Unified => self.unified.get(*index).map(|line| line.text.clone()),
            DiffMode::Split => self.rows.get(*index).map(|row| {
                if row.old_text.is_empty() {
                    row.new_text.clone()
                } else if row.new_text.is_empty() {
                    row.old_text.clone()
                } else {
                    format!("{}\t{}", row.old_text, row.new_text)
                }
            }),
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
        let visible = self.visible(DiffMode::Unified);
        let total_h = visible.len().max(1) as f32 * row_h;
        let mut reveal: Option<(usize, bool, bool)> = None;

        ScrollArea::both()
            .id_salt("danmo-diff-unified")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::click_and_drag());
                let first = (viewport.min.y / row_h).floor().max(0.0) as usize;
                let last = ((viewport.max.y / row_h).ceil() as usize).min(visible.len());
                let painter = ui.painter().with_clip_rect(ui.clip_rect());
                let accessible = (first..last)
                    .filter_map(|position| self.row_copy_text(&visible, position))
                    .collect::<Vec<_>>()
                    .join("\n");
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Label, true, accessible.clone())
                });

                if response.clicked() || response.drag_started() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let row = ((pos.y - rect.top()) / row_h)
                            .floor()
                            .clamp(0.0, visible.len().saturating_sub(1) as f32)
                            as usize;
                        self.anchor = Some(row);
                        self.selected = Some(row);
                    }
                } else if response.dragged() {
                    if let (Some(pos), Some(anchor)) =
                        (response.interact_pointer_pos(), self.anchor)
                    {
                        let row = ((pos.y - rect.top()) / row_h)
                            .floor()
                            .clamp(0.0, visible.len().saturating_sub(1) as f32)
                            as usize;
                        self.selected = Some(anchor.min(row));
                    }
                }

                for (position, item) in visible.iter().enumerate().take(last).skip(first) {
                    let top = rect.top() + position as f32 * row_h;
                    let row_rect = Rect::from_min_size(
                        egui::Pos2::new(rect.left(), top),
                        Vec2::new(rect.width(), row_h),
                    );
                    match item {
                        Visible::Separator { gap, hidden } => {
                            paint_separator(
                                ui,
                                &painter,
                                row_rect,
                                row_h,
                                &theme,
                                *hidden,
                                *gap,
                                &mut reveal,
                            );
                        }
                        Visible::Row(index) => {
                            let line = &self.unified[*index];
                            let (bg, sign, sign_color) = match line.kind {
                                RowKind::Equal => {
                                    (Color32::TRANSPARENT, "", theme.palette.label_tertiary)
                                }
                                RowKind::Delete => {
                                    (theme.palette.danger_surface, "-", theme.palette.danger)
                                }
                                RowKind::Insert => {
                                    (theme.palette.success_surface, "+", theme.palette.success)
                                }
                            };
                            if bg != Color32::TRANSPARENT {
                                painter.rect_filled(row_rect, CornerRadius::ZERO, bg);
                            }
                            if self.selected == Some(position) {
                                painter.rect_filled(
                                    row_rect,
                                    CornerRadius::ZERO,
                                    theme.palette.accent_tint,
                                );
                            }
                            paint_gutter(
                                &painter,
                                rect,
                                row_rect,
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
                                _ => self
                                    .new_highlights
                                    .tokens(line.new_line.unwrap_or(1).saturating_sub(1)),
                            };
                            let emphasis_color = match line.kind {
                                RowKind::Delete => tint(theme.palette.danger, 70),
                                RowKind::Insert => tint(theme.palette.success, 70),
                                RowKind::Equal => Color32::TRANSPARENT,
                            };
                            let search = self.matches_for(*index, Side::Unified);
                            let active = self.active_for(*index, Side::Unified);
                            let job = line_job(
                                &theme,
                                &line.text,
                                tokens,
                                font.clone(),
                                row_h,
                                &Overlays {
                                    emphasis: line.emphasis,
                                    emphasis_color,
                                    search: &search,
                                    active,
                                },
                                None,
                            );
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
                    }
                }

                if let Some(row) = self.scroll_to_row.take() {
                    let top = rect.top() + row as f32 * row_h;
                    ui.scroll_to_rect(
                        Rect::from_min_size(
                            egui::Pos2::new(rect.left(), top),
                            Vec2::new(rect.width(), row_h),
                        ),
                        Some(Align::TOP),
                    );
                }
            });

        if let Some((gap, up, all)) = reveal {
            self.reveal(gap, up, all);
        }
    }
    fn show_split(&mut self, ui: &mut Ui) {
        let theme = ui.danmo_theme();
        let font = FontId::monospace(self.font_size);
        let row_h = (self.font_size * 1.6).round().max(16.0);
        let visible = self.visible(DiffMode::Split);
        let total_h = visible.len().max(1) as f32 * row_h;
        let width = ui.available_width();
        let char_w = ui
            .painter()
            .layout_no_wrap("0".to_owned(), font.clone(), theme.palette.label_secondary)
            .size()
            .x
            .max(4.0);
        let half = (38.0 + self.max_columns * char_w + 16.0).max((width - 7.0) / 2.0);
        let total_w = half * 2.0 + 7.0;
        let mut reveal: Option<(usize, bool, bool)> = None;

        ScrollArea::both()
            .id_salt("danmo-diff-split")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::click_and_drag());
                let first = (viewport.min.y / row_h).floor().max(0.0) as usize;
                let last = ((viewport.max.y / row_h).ceil() as usize).min(visible.len());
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

                if response.clicked() || response.drag_started() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let row = ((pos.y - rect.top()) / row_h)
                            .floor()
                            .clamp(0.0, visible.len().saturating_sub(1) as f32)
                            as usize;
                        self.anchor = Some(row);
                        self.selected = Some(row);
                    }
                } else if response.dragged() {
                    if let (Some(pos), Some(anchor)) =
                        (response.interact_pointer_pos(), self.anchor)
                    {
                        let row = ((pos.y - rect.top()) / row_h)
                            .floor()
                            .clamp(0.0, visible.len().saturating_sub(1) as f32)
                            as usize;
                        self.selected = Some(anchor.min(row));
                    }
                }

                for (position, item) in visible.iter().enumerate().take(last).skip(first) {
                    let top = rect.top() + position as f32 * row_h;
                    let row_rect = Rect::from_min_size(
                        egui::Pos2::new(rect.left(), top),
                        Vec2::new(rect.width(), row_h),
                    );
                    match item {
                        Visible::Separator { gap, hidden } => {
                            paint_separator(
                                ui,
                                &painter,
                                row_rect,
                                row_h,
                                &theme,
                                *hidden,
                                *gap,
                                &mut reveal,
                            );
                        }
                        Visible::Row(index) => {
                            let row = &self.rows[*index];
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
                            if self.selected == Some(position) {
                                painter.rect_filled(
                                    row_rect,
                                    CornerRadius::ZERO,
                                    theme.palette.accent_tint,
                                );
                            }
                            let left_search = self.matches_for(*index, Side::Left);
                            let left_active = self.active_for(*index, Side::Left);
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
                                row.old_emphasis,
                                tint(theme.palette.danger, 70),
                                &left_search,
                                left_active,
                            );
                            let right_search = self.matches_for(*index, Side::Right);
                            let right_active = self.active_for(*index, Side::Right);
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
                                row.new_emphasis,
                                tint(theme.palette.success, 70),
                                &right_search,
                                right_active,
                            );
                        }
                    }
                }

                if let Some(row) = self.scroll_to_row.take() {
                    let top = rect.top() + row as f32 * row_h;
                    ui.scroll_to_rect(
                        Rect::from_min_size(
                            egui::Pos2::new(rect.left(), top),
                            Vec2::new(rect.width(), row_h),
                        ),
                        Some(Align::TOP),
                    );
                }
            });

        if let Some((gap, up, all)) = reveal {
            self.reveal(gap, up, all);
        }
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

fn parse_hunk_header(line: &str) -> Option<(usize, usize)> {
    let body = line.trim_start_matches('@').trim();
    let mut parts = body.split_whitespace();
    let old = parts.next()?.strip_prefix('-')?;
    let new = parts.next()?.strip_prefix('+')?;
    let old_start = old.split(',').next()?.parse().ok()?;
    let new_start = new.split(',').next()?.parse().ok()?;
    Some((old_start, new_start))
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
    emphasis: Option<(usize, usize)>,
    emphasis_color: Color32,
    search: &[(usize, usize)],
    active: Option<(usize, usize)>,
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
    let job = line_job(
        theme,
        text,
        tokens,
        font,
        row_h,
        &Overlays {
            emphasis,
            emphasis_color,
            search,
            active,
        },
        None,
    );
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

/// The first-to-last changed word on each side of a replaced line pair.
type WordSpans = (Option<(usize, usize)>, Option<(usize, usize)>);

fn word_spans(old: &str, new: &str) -> WordSpans {
    const LIMIT: usize = 1000;
    if old.is_empty()
        || new.is_empty()
        || old.encode_utf16().count() > LIMIT
        || new.encode_utf16().count() > LIMIT
    {
        return (None, None);
    }
    let diff = TextDiff::from_words(old, new);
    let (mut old_pos, mut new_pos) = (0usize, 0usize);
    let mut old_span: Option<(usize, usize)> = None;
    let mut new_span: Option<(usize, usize)> = None;
    for change in diff.iter_all_changes() {
        let len = change.value().len();
        match change.tag() {
            ChangeTag::Equal => {
                old_pos += len;
                new_pos += len;
            }
            ChangeTag::Delete => {
                let span = old_span.get_or_insert((old_pos, old_pos));
                span.1 = old_pos + len;
                old_pos += len;
            }
            ChangeTag::Insert => {
                let span = new_span.get_or_insert((new_pos, new_pos));
                span.1 = new_pos + len;
                new_pos += len;
            }
        }
    }
    (old_span, new_span)
}

/// A folded range: how many lines are hidden, and buttons that reveal them.
#[allow(clippy::too_many_arguments)]
fn paint_separator(
    ui: &mut Ui,
    painter: &egui::Painter,
    row: Rect,
    row_h: f32,
    theme: &danmo_ui_core::Theme,
    hidden: usize,
    gap: usize,
    reveal: &mut Option<(usize, bool, bool)>,
) {
    painter.rect_filled(row, CornerRadius::ZERO, theme.palette.surface_inset);
    painter.line_segment(
        [row.left_top(), row.right_top()],
        Stroke::new(1.0, theme.palette.border_hairline),
    );
    let chevron = Vec2::splat(13.0);
    Icon::ChevronUp.paint(
        painter,
        Rect::from_center_size(Pos2::new(row.left() + 16.0, row.center().y), chevron),
        theme.palette.label_tertiary,
    );
    Icon::ChevronDown.paint(
        painter,
        Rect::from_center_size(Pos2::new(row.right() - 16.0, row.center().y), chevron),
        theme.palette.label_tertiary,
    );
    let label = painter.layout_no_wrap(
        format!("{hidden} 行未修改 · 双击展开"),
        theme.font_id(TextRole::Caption),
        theme.palette.label_tertiary,
    );
    painter.galley(
        Pos2::new(
            row.center().x - label.size().x / 2.0,
            row.top() + (row_h - label.size().y) / 2.0,
        ),
        label,
        theme.palette.label_tertiary,
    );
    let response = ui.interact(row, ui.scope_id().with(("diff-gap", gap)), Sense::click());
    if response.double_clicked() {
        *reveal = Some((gap, false, true));
    } else if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            *reveal = Some((gap, pos.x < row.center().x - 40.0, false));
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

/// Runs of unchanged rows longer than one line, as (first row, length).
fn equal_runs(kinds: &[RowKind]) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut index = 0;
    while index < kinds.len() {
        if kinds[index] != RowKind::Equal {
            index += 1;
            continue;
        }
        let start = index;
        while index < kinds.len() && kinds[index] == RowKind::Equal {
            index += 1;
        }
        if index - start > 1 {
            runs.push((start, index - start));
        }
    }
    runs
}

fn tint(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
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
    fn from_patch_keeps_add_del_stats() {
        let patch = "@@ -1,2 +1,3 @@\n context\n-old\n+new\n+extra\n";
        let view = DiffView::from_patch(patch, Language::Plain);
        assert_eq!(view.stats().additions, 2);
        assert_eq!(view.stats().deletions, 1);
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
    fn search_materializes_and_steps() {
        let mut view = DiffView::new("alpha\nbeta\n", "alpha gamma\nbeta\n", Language::Plain);
        view.set_search("alpha");
        assert_eq!(view.search_hits(), 2);
        assert_eq!(view.active_match(), Some((1, 2)));
        assert!(view.next_match().is_some());
        assert_eq!(view.active_match(), Some((2, 2)));
        view.clear_search();
        assert_eq!(view.search_hits(), 0);
    }

    #[test]
    fn chinese_lines_are_wide() {
        assert_eq!(visual_width("中文"), 4.0);
    }

    #[test]
    fn long_unchanged_ranges_fold_and_step() {
        let old: String = (0..60).map(|index| format!("line {index}\n")).collect();
        let new = format!("{old}added\n");
        let mut view = DiffView::new(old, new, Language::Plain);
        assert_eq!(view.gaps_unified.len(), 1);
        let folded = view.visible(DiffMode::Unified).len();
        assert!(folded < view.unified.len());
        assert!(view
            .visible(DiffMode::Unified)
            .iter()
            .any(|row| matches!(row, Visible::Separator { hidden: 60, .. })));

        view.reveal(0, false, false);
        assert!(matches!(view.folds[0], Fold::Folded { top: 0, bottom: 20 }));
        view.reveal(0, false, true);
        assert_eq!(view.visible(DiffMode::Unified).len(), view.unified.len());
        view.set_all_folded(true);
        assert_eq!(view.visible(DiffMode::Unified).len(), folded);
    }

    #[test]
    fn replacement_lines_mark_the_changed_words() {
        let view = DiffView::new("let value = 1;\n", "let value = 2;\n", Language::Plain);
        let row = view
            .rows
            .iter()
            .find(|row| !row.old_text.is_empty() && !row.new_text.is_empty())
            .expect("replacement row");
        let (old_span, new_span) = (row.old_emphasis.unwrap(), row.new_emphasis.unwrap());
        assert!(row.old_text[old_span.0..old_span.1].starts_with('1'));
        assert!(row.new_text[new_span.0..new_span.1].starts_with('2'));
    }
}
