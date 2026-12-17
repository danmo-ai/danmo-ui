//! Virtualized code surface with character selection and in-place editing.
//!
//! Only visible lines are laid out. The same component renders line numbers,
//! syntax highlighting, search matches and selection, and switches to an
//! in-place editable canvas (caret, keyboard editing and IME) without opening
//! a separate text box.

pub mod diff;
mod edit;
mod highlights;
pub mod syntax;

use std::path::Path;

use egui::{
    Align, Color32, FontId, Key, Modifiers, Rect, ScrollArea, Sense, Stroke, TextFormat, Ui, Vec2,
};
use ropey::Rope;

use danmo_document_core::{
    DocumentError, DocumentErrorCode, DocumentKind, DocumentMeta, DocumentView, EngineSnapshot,
    LoadState,
};
use danmo_ui_core::{Icon, TextRole, Theme};
use danmo_ui_egui::{Button, IconButton, TextInput, ThemeExt};

use crate::highlights::{highlight_source, LineHighlights};
use crate::syntax::TokenKind;

pub use crate::syntax::{Language, Token, TokenKind as SyntaxTokenKind};

type EditHistoryEntry = (String, Option<((usize, usize), (usize, usize))>);

/// Highlight source into per-line token spans.
///
/// Reuses the code surface's tree-sitter / fallback tokenizer so Markdown code
/// fences and the Code surface share one token model.
pub fn highlight_lines(source: &str, language: Language) -> Vec<Vec<Token>> {
    highlight_source(source, language).lines
}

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
    /// Every match as (line, byte start, byte end), in line order.
    matches: Vec<(usize, usize, usize)>,
    active_match: Option<usize>,
    state: LoadState,
    /// The file is not text this surface can show; its size in bytes.
    binary: Option<u64>,
    selected: Option<(usize, usize)>,
    anchor: Option<usize>,
    /// Character-level selection: ((line, char), (line, char)).
    text_selection: Option<((usize, usize), (usize, usize))>,
    text_anchor: Option<(usize, usize)>,
    /// Gutter drags select whole lines; this is their anchor.
    line_anchor: Option<usize>,
    wrap: bool,
    /// Row heights and their prefix sums, for wrapped and unwrapped layouts.
    heights: Vec<f32>,
    offsets: Vec<f32>,
    heights_width: f32,
    font_size: f32,
    show_gutter: bool,
    scroll_to_line: Option<usize>,
    line_count: usize,
    max_columns: f32,
    highlights: LineHighlights,
    editing: bool,
    edit_buffer: String,
    edit_original: String,
    edit_focus: bool,
    edit_undo: Vec<EditHistoryEntry>,
    edit_redo: Vec<EditHistoryEntry>,
    edit_preedit: String,
    search_open: bool,
    search_focus: bool,
    search_case_sensitive: bool,
    search_whole_word: bool,
    replace_open: bool,
    replace_with: String,
    replace_status: Option<String>,
    goto_open: bool,
    goto_focus: bool,
    goto_input: String,
    goto_status: Option<String>,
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
            matches: Vec::new(),
            active_match: None,
            state: LoadState::Ready,
            binary: None,
            selected: None,
            anchor: None,
            text_selection: None,
            text_anchor: None,
            line_anchor: None,
            wrap: false,
            heights: Vec::new(),
            offsets: Vec::new(),
            heights_width: 0.0,
            font_size: 13.0,
            show_gutter: true,
            scroll_to_line: None,
            line_count: 0,
            max_columns: 0.0,
            highlights: LineHighlights { lines: Vec::new() },
            editing: false,
            edit_buffer: String::new(),
            edit_original: String::new(),
            edit_focus: false,
            edit_undo: Vec::new(),
            edit_redo: Vec::new(),
            edit_preedit: String::new(),
            search_open: false,
            search_focus: false,
            search_case_sensitive: false,
            search_whole_word: false,
            replace_open: false,
            replace_with: String::new(),
            replace_status: None,
            goto_open: false,
            goto_focus: false,
            goto_input: String::new(),
            goto_status: None,
        };
        view.refresh();
        view
    }

    /// Opens a file for reading; a file that cannot be read, or is not text, becomes an
    /// empty view that reports why through load_state or binary_size.
    pub fn from_path(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref();
        let language = Language::from_path(path);
        let title = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("code")
            .to_owned();
        let kind = DocumentKind::Code {
            language: language.label().to_owned(),
        };
        let mut view = Self::new(String::new(), language);
        view.title = title.clone();
        view.meta = DocumentMeta::new(title.clone(), title, kind).with_path(path);
        match std::fs::read(path) {
            Ok(bytes) => {
                if is_binary(&bytes) {
                    view.binary = Some(bytes.len() as u64);
                } else {
                    view.set_source(String::from_utf8_lossy(&bytes).into_owned());
                }
            }
            Err(error) => {
                view.state = LoadState::Failed(DocumentError::new(
                    match error.kind() {
                        std::io::ErrorKind::NotFound => DocumentErrorCode::NotFound,
                        std::io::ErrorKind::PermissionDenied => DocumentErrorCode::PermissionDenied,
                        _ => DocumentErrorCode::Io,
                    },
                    error.to_string(),
                ));
            }
        }
        view
    }

    /// How the file is doing: ready, or why it could not be opened.
    pub fn load_state(&self) -> &LoadState {
        &self.state
    }

    /// The size of a file this surface will not render as text.
    pub fn binary_size(&self) -> Option<u64> {
        self.binary
    }

    /// Set the state a host's asynchronous loader reached.
    pub fn set_load_state(&mut self, state: LoadState) {
        self.state = state;
    }

    pub fn set_source(&mut self, source: impl Into<String>) {
        self.rope = Rope::from_str(&source.into());
        self.selected = None;
        self.anchor = None;
        self.text_selection = None;
        self.text_anchor = None;
        self.editing = false;
        self.edit_buffer.clear();
        self.edit_original.clear();
        self.edit_undo.clear();
        self.edit_redo.clear();
        self.edit_preedit.clear();
        self.edit_focus = false;
        self.heights_width = f32::NAN;
        self.refresh();
    }

    /// The character-level selection, if any.
    pub fn text_selection(&self) -> Option<((usize, usize), (usize, usize))> {
        self.text_selection
    }

    pub fn source(&self) -> String {
        if self.editing {
            self.edit_original.clone()
        } else {
            self.rope.to_string()
        }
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

    /// Wrap long lines to the view's width instead of scrolling horizontally.
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    pub fn set_wrap(&mut self, wrap: bool) {
        if self.wrap != wrap {
            self.wrap = wrap;
            self.heights.clear();
            self.offsets.clear();
            self.heights_width = 0.0;
        }
    }

    pub fn is_wrapped(&self) -> bool {
        self.wrap
    }

    pub fn line_count(&self) -> usize {
        self.line_count
    }

    /// Materialize every match so the view can count and step through them.
    pub fn set_search(&mut self, query: impl Into<String>) {
        self.search = query.into();
        self.matches.clear();
        self.active_match = None;
        if self.search.is_empty() {
            return;
        }
        for index in 0..self.line_count {
            let line = self.line_text(index);
            for (start, end) in find_ranges_with_options(
                &line,
                &self.search,
                self.search_case_sensitive,
                self.search_whole_word,
            ) {
                self.matches.push((index, start, end));
            }
        }
        self.active_match = (!self.matches.is_empty()).then_some(0);
    }

    /// Whether search treats letter case as significant.
    pub fn search_case_sensitive(&self) -> bool {
        self.search_case_sensitive
    }

    /// Change case sensitivity and re-materialize current matches.
    pub fn set_search_case_sensitive(&mut self, case_sensitive: bool) {
        if self.search_case_sensitive == case_sensitive {
            return;
        }
        self.search_case_sensitive = case_sensitive;
        if !self.search.is_empty() {
            let query = self.search.clone();
            self.set_search(query);
        }
    }

    /// Whether search only matches whole words.
    pub fn search_whole_word(&self) -> bool {
        self.search_whole_word
    }

    /// Change whole-word matching and re-materialize current matches.
    pub fn set_search_whole_word(&mut self, whole_word: bool) {
        if self.search_whole_word == whole_word {
            return;
        }
        self.search_whole_word = whole_word;
        if !self.search.is_empty() {
            let query = self.search.clone();
            self.set_search(query);
        }
    }

    /// The active match as (1-based position, total).
    pub fn active_match(&self) -> Option<(usize, usize)> {
        self.active_match
            .map(|index| (index + 1, self.matches.len()))
    }

    /// The line of the active match.
    pub fn active_match_line(&self) -> Option<usize> {
        self.matches
            .get(self.active_match?)
            .map(|matched| matched.0)
    }

    /// Step to the next match and scroll it into view; returns its line.
    pub fn next_match(&mut self) -> Option<usize> {
        self.step_match(true)
    }

    /// Step to the previous match and scroll it into view; returns its line.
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
        let line = self.matches[next].0;
        self.scroll_to_line(line);
        Some(line)
    }

    /// Drop the query and its matches.
    pub fn clear_search(&mut self) {
        self.search.clear();
        self.matches.clear();
        self.active_match = None;
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    /// Whether the in-surface search bar is open.
    pub fn search_open(&self) -> bool {
        self.search_open
    }

    /// Open the search bar and focus its query field.
    pub fn open_search(&mut self) {
        self.search_open = true;
        self.search_focus = true;
    }

    /// Close the search bar and drop highlights.
    pub fn close_search(&mut self) {
        self.search_open = false;
        self.search_focus = false;
        self.replace_open = false;
        self.replace_status = None;
        self.clear_search();
    }

    /// Whether the replacement controls are shown under the search bar.
    pub fn replace_open(&self) -> bool {
        self.replace_open
    }

    /// Show or hide the replacement controls.
    pub fn set_replace_open(&mut self, open: bool) {
        self.replace_open = open;
    }

    pub fn search_hits(&self) -> usize {
        self.matches.len()
    }

    pub fn scroll_to_line(&mut self, line: usize) {
        self.scroll_to_line = Some(line);
    }

    /// Whether the go-to-line bar is open.
    pub fn goto_open(&self) -> bool {
        self.goto_open
    }

    /// Open the go-to-line bar and focus its field.
    pub fn open_goto(&mut self) {
        self.goto_open = true;
        self.goto_focus = true;
        self.goto_input.clear();
        self.goto_status = None;
    }

    /// Close the go-to-line bar.
    pub fn close_goto(&mut self) {
        self.goto_open = false;
        self.goto_focus = false;
        self.goto_input.clear();
        self.goto_status = None;
    }

    /// Jump to a one-based line number, selecting or placing the caret there.
    pub fn go_to_line(&mut self, line: usize) -> bool {
        if self.line_count == 0 || line == 0 || line > self.line_count {
            return false;
        }
        let index = line - 1;
        if self.editing {
            self.set_edit_selection((index, 0), (index, 0));
            self.edit_preedit.clear();
            self.edit_focus = true;
        } else {
            let len = self.line_text(index).chars().count();
            self.selected = Some((index, index));
            self.line_anchor = Some(index);
            self.text_anchor = Some((index, 0));
            self.text_selection = Some(((index, 0), (index, len)));
        }
        self.scroll_to_line(index);
        true
    }

    /// The edit caret while editing as (line, character), zero-based.
    pub fn edit_caret(&self) -> (usize, usize) {
        self.text_selection
            .map(|(_, focus)| focus)
            .unwrap_or((0, 0))
    }

    /// Positions of the bracket pair at or immediately before the caret.
    pub fn matching_brackets(&self) -> Option<((usize, usize), (usize, usize))> {
        if self.line_count == 0 {
            return None;
        }
        let focus = self
            .text_selection
            .map(|(_, focus)| focus)
            .unwrap_or((0, 0));
        if focus.0 >= self.line_count {
            return None;
        }
        let chars: Vec<char> = self.line_text(focus.0).chars().collect();
        let before = focus
            .1
            .checked_sub(1)
            .and_then(|col| chars.get(col).map(|ch| (col, *ch)));
        let at = chars.get(focus.1).map(|ch| (focus.1, *ch));
        for (col, ch) in [before, at].into_iter().flatten() {
            if let Some(other) = self.find_matching_bracket(focus.0, col, ch) {
                return Some(((focus.0, col), other));
            }
        }
        None
    }

    fn find_matching_bracket(&self, line: usize, col: usize, ch: char) -> Option<(usize, usize)> {
        let open_pair = |c: char| match c {
            '(' => Some(')'),
            '[' => Some(']'),
            '{' => Some('}'),
            _ => None,
        };
        let close_pair = |c: char| match c {
            ')' => Some('('),
            ']' => Some('['),
            '}' => Some('{'),
            _ => None,
        };
        if open_pair(ch).is_some() {
            let mut stack = vec![ch];
            for (index, text) in (line..self.line_count).map(|index| (index, self.line_text(index)))
            {
                let start = if index == line { col + 1 } else { 0 };
                for (char_index, candidate) in text.chars().enumerate().skip(start) {
                    if open_pair(candidate).is_some() {
                        stack.push(candidate);
                    } else if close_pair(candidate).is_some() {
                        if let Some(top) = stack.pop() {
                            if open_pair(top) != Some(candidate) {
                                return None;
                            }
                            if stack.is_empty() {
                                return Some((index, char_index));
                            }
                        }
                    }
                }
            }
        } else if close_pair(ch).is_some() {
            let mut stack = vec![ch];
            for index in (0..=line).rev() {
                let text = self.line_text(index);
                let chars: Vec<char> = text.chars().collect();
                let end = if index == line { col } else { chars.len() };
                for char_index in (0..end).rev() {
                    let candidate = chars[char_index];
                    if close_pair(candidate).is_some() {
                        stack.push(candidate);
                    } else if open_pair(candidate).is_some() {
                        if let Some(top) = stack.pop() {
                            if close_pair(top) != Some(candidate) {
                                return None;
                            }
                            if stack.is_empty() {
                                return Some((index, char_index));
                            }
                        }
                    }
                }
            }
        }
        None
    }

    pub fn selected_range(&self) -> Option<(usize, usize)> {
        self.selected
    }

    pub fn selected_text(&self) -> Option<String> {
        if let Some(((start_line, start_char), (end_line, end_char))) = self.text_selection {
            let ((start_line, start_char), (end_line, end_char)) =
                if (start_line, start_char) <= (end_line, end_char) {
                    ((start_line, start_char), (end_line, end_char))
                } else {
                    ((end_line, end_char), (start_line, start_char))
                };
            let mut text = String::new();
            for index in start_line..=end_line.min(self.line_count.saturating_sub(1)) {
                let line = self.rope.line(index).to_string();
                let chars: Vec<char> = line.chars().collect();
                let from = if index == start_line { start_char } else { 0 };
                let to = if index == end_line {
                    end_char.min(chars.len())
                } else {
                    chars.len()
                };
                if from < to {
                    text.extend(&chars[from..to]);
                }
            }
            return Some(text);
        }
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

    /// The character range the selection covers on one line.
    fn selection_on_line(&self, index: usize) -> Option<(usize, usize)> {
        let ((start_line, start_char), (end_line, end_char)) = self.text_selection?;
        let ((start_line, start_char), (end_line, end_char)) =
            if (start_line, start_char) <= (end_line, end_char) {
                ((start_line, start_char), (end_line, end_char))
            } else {
                ((end_line, end_char), (start_line, start_char))
            };
        if index < start_line || index > end_line {
            return None;
        }
        let chars = self.line_text(index).chars().count();
        let start = if index == start_line { start_char } else { 0 };
        let end = if index == end_line {
            end_char.min(chars)
        } else {
            chars
        };
        (start < end).then_some((start, end))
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

    /// The materialized matches on one line.
    fn line_matches(&self, index: usize) -> Vec<(usize, usize)> {
        self.matches
            .iter()
            .filter(|(line, _, _)| *line == index)
            .map(|(_, start, end)| (*start, *end))
            .collect()
    }

    pub fn show(&mut self, ui: &mut Ui) {
        if let Some(size) = self.binary {
            let description = format!("{} · 不支持文本预览", file_size(size));
            danmo_ui_egui::EmptyState::new(danmo_ui_core::Icon::File, "二进制文件")
                .description(&description)
                .show(ui);
            return;
        }
        if let LoadState::Failed(error) = &self.state {
            danmo_ui_egui::EmptyState::new(danmo_ui_core::Icon::Alert, "无法打开文件")
                .description(&error.message)
                .show(ui);
            return;
        }
        if ui.input(|input| input.modifiers.command && input.key_pressed(Key::F)) {
            self.open_search();
        }
        if ui.input(|input| input.modifiers.command && input.key_pressed(Key::G)) {
            self.open_goto();
        }
        if self.search_open {
            self.show_search_bar(ui);
        }
        if self.goto_open {
            self.show_goto_bar(ui);
        }
        let theme = ui.danmo_theme();
        let font = FontId::monospace(self.font_size);
        let canvas_id = ui.make_persistent_id(("danmo-code-view-canvas", self.title.as_str()));
        if self.editing {
            if self.edit_focus {
                ui.memory_mut(|memory| memory.request_focus(canvas_id));
                self.edit_focus = false;
            }
            if ui.memory(|memory| memory.has_focus(canvas_id)) {
                self.handle_edit_input(ui);
            }
        }
        let editing = self.editing;
        let edit_focused = editing && ui.memory(|memory| memory.has_focus(canvas_id));
        let color = if editing {
            theme.palette.label_primary
        } else {
            theme.palette.label_secondary
        };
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
        let text_width = if self.wrap {
            (ui.available_width() - gutter_w - 20.0).max(120.0)
        } else {
            f32::INFINITY
        };
        self.ensure_metrics(ui, &font, &color, text_width, row_h);
        let total_w = if self.wrap {
            ui.available_width()
        } else {
            (gutter_w + self.max_columns * char_w + 40.0).max(ui.available_width())
        };
        let total_h = self.offsets.last().copied().unwrap_or(row_h).max(row_h);
        let mut copy_requested = false;

        ScrollArea::both()
            .id_salt(("danmo-code-view", self.title.as_str()))
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::hover());
                let response = ui.interact(rect, canvas_id, Sense::click_and_drag());
                let text_x = rect.left() + gutter_w + 10.0;

                if response.clicked() || response.drag_started() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if editing {
                            response.request_focus();
                            self.edit_preedit.clear();
                        }
                        let line = self.line_at(pos.y, rect.top());
                        if pos.x < rect.left() + gutter_w {
                            if editing {
                                let len = self.line_text(line).chars().count();
                                self.set_edit_selection((line, 0), (line, len));
                            } else {
                                self.line_anchor = Some(line);
                                self.selected = Some((line, line));
                                self.text_selection = None;
                                self.text_anchor = None;
                            }
                        } else {
                            let shift = ui.input(|input| input.modifiers.shift);
                            let character = self.char_at(
                                &theme,
                                &ui.painter().clone(),
                                line,
                                pos.x - text_x,
                                pos.y - (rect.top() + self.offsets[line]),
                                &font,
                                row_h,
                                text_width,
                            );
                            let anchor = if shift {
                                self.text_anchor.unwrap_or((line, character))
                            } else {
                                (line, character)
                            };
                            if editing {
                                self.set_edit_selection(anchor, (line, character));
                            } else {
                                self.text_anchor = Some(anchor);
                                self.text_selection = Some((anchor, (line, character)));
                                self.selected = Some((line, line));
                            }
                        }
                    }
                } else if response.dragged() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let line = self.line_at(pos.y, rect.top());
                        if !editing {
                            if let Some(anchor) = self.line_anchor {
                                if pos.x < rect.left() + gutter_w {
                                    self.selected = Some((anchor.min(line), anchor.max(line)));
                                    self.text_selection = None;
                                }
                            } else if let (Some(anchor), false) =
                                (self.text_anchor, pos.x < rect.left() + gutter_w)
                            {
                                let character = self.char_at(
                                    &theme,
                                    &ui.painter().clone(),
                                    line,
                                    pos.x - text_x,
                                    pos.y - (rect.top() + self.offsets[line]),
                                    &font,
                                    row_h,
                                    text_width,
                                );
                                self.text_selection = Some((anchor, (line, character)));
                                let lines = (anchor.0, line);
                                self.selected = Some((lines.0.min(lines.1), lines.0.max(lines.1)));
                            }
                        } else if let (Some(anchor), false) =
                            (self.text_anchor, pos.x < rect.left() + gutter_w)
                        {
                            let character = self.char_at(
                                &theme,
                                &ui.painter().clone(),
                                line,
                                pos.x - text_x,
                                pos.y - (rect.top() + self.offsets[line]),
                                &font,
                                row_h,
                                text_width,
                            );
                            self.set_edit_selection(anchor, (line, character));
                        }
                    }
                }

                if !editing
                    && response.hovered()
                    && ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::C))
                {
                    copy_requested = self.selected.is_some() || self.text_selection.is_some();
                }

                // `viewport` is content-relative (min.y = scroll offset), while
                // `rect.top()` is already shifted up by that offset. Passing it as
                // the origin double-counts the scroll and leaves a blank band at
                // the top of the pane (the whole pane at large offsets).
                let first = self.line_at(viewport.min.y, 0.0);
                let last = (self.line_at(viewport.max.y, 0.0) + 1).min(self.line_count);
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

                let bracket_pair = self.matching_brackets();
                let hover_line = ui
                    .input(|input| input.pointer.hover_pos())
                    .filter(|pos| rect.contains(*pos))
                    .map(|pos| self.line_at(pos.y, rect.top()));

                for index in first..last {
                    let top = rect.top() + self.offsets[index];
                    let height = self.heights[index];
                    let row = Rect::from_min_size(
                        egui::Pos2::new(rect.left(), top),
                        Vec2::new(rect.width(), height),
                    );
                    if !editing
                        && self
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

                    let matches = self.line_matches(index);
                    let active = self
                        .active_match
                        .and_then(|active| self.matches.get(active))
                        .filter(|(line, _, _)| *line == index)
                        .map(|(_, start, end)| (*start, *end));
                    let job = line_job(
                        &theme,
                        &self.line_text(index),
                        self.highlights.tokens(index),
                        font.clone(),
                        row_h,
                        &Overlays {
                            emphasis: None,
                            emphasis_color: Color32::TRANSPARENT,
                            search: &matches,
                            active,
                        },
                        if self.wrap { Some(text_width) } else { None },
                    );
                    let galley = painter.layout_job(job);
                    if let Some((start, end)) = self.selection_on_line(index) {
                        let from = galley.pos_from_cursor(egui::text::CCursor::new(start));
                        let to = galley.pos_from_cursor(egui::text::CCursor::new(end));
                        let selection = egui::Rect::from_min_max(
                            egui::Pos2::new(text_x + from.min.x, top + from.min.y),
                            egui::Pos2::new(text_x + to.max.x, top + to.max.y),
                        );
                        painter.rect_filled(
                            selection,
                            egui::CornerRadius::ZERO,
                            theme.palette.accent_tint,
                        );
                    }
                    let text_top = if galley.size().y > row_h + 0.5 {
                        top
                    } else {
                        top + (row_h - galley.size().y) / 2.0
                    };
                    if let Some((first, second)) = bracket_pair {
                        for (match_line, match_col) in [first, second] {
                            if match_line != index {
                                continue;
                            }
                            let from = galley.pos_from_cursor(egui::text::CCursor::new(match_col));
                            let to =
                                galley.pos_from_cursor(egui::text::CCursor::new(match_col + 1));
                            let highlight = egui::Rect::from_min_max(
                                egui::Pos2::new(text_x + from.min.x, text_top + from.min.y),
                                egui::Pos2::new(text_x + to.max.x, text_top + to.max.y),
                            )
                            .expand2(Vec2::new(1.0, 0.5));
                            painter.rect_filled(
                                highlight,
                                egui::CornerRadius::same(2),
                                theme.palette.accent_tint,
                            );
                            painter.rect_stroke(
                                highlight,
                                egui::CornerRadius::same(2),
                                Stroke::new(1.0, theme.palette.accent),
                                egui::StrokeKind::Inside,
                            );
                        }
                    }
                    if let Some((focus_line, focus_char)) =
                        self.text_selection.map(|(_, focus)| focus)
                    {
                        if editing && edit_focused && focus_line == index {
                            let line_chars = self.line_text(index).chars().count();
                            let cursor = galley.pos_from_cursor(egui::text::CCursor::new(
                                focus_char.min(line_chars),
                            ));
                            let caret = Rect::from_min_size(
                                egui::Pos2::new(text_x + cursor.min.x, text_top + cursor.min.y),
                                Vec2::new(1.5, row_h),
                            );
                            painter.rect_filled(
                                caret,
                                egui::CornerRadius::ZERO,
                                theme.palette.accent,
                            );
                            if !self.edit_preedit.is_empty() {
                                let preedit = painter.layout_no_wrap(
                                    self.edit_preedit.clone(),
                                    font.clone(),
                                    theme.palette.accent,
                                );
                                let preedit_pos =
                                    egui::Pos2::new(caret.right() + 1.0, text_top + cursor.min.y);
                                painter.galley(preedit_pos, preedit, theme.palette.accent);
                            }
                            if !ui.clip_rect().intersects(caret.expand(12.0)) {
                                ui.scroll_to_rect(
                                    caret.expand2(Vec2::new(64.0, row_h * 2.0)),
                                    Some(Align::Center),
                                );
                            }
                        }
                    }
                    painter.galley(egui::Pos2::new(text_x, text_top), galley, color);
                }

                if let Some(line) = self.scroll_to_line.take() {
                    let line = line.min(self.line_count.saturating_sub(1));
                    let top = rect.top() + self.offsets[line];
                    ui.scroll_to_rect(
                        Rect::from_min_size(
                            egui::Pos2::new(rect.left(), top),
                            Vec2::new(rect.width(), self.heights[line]),
                        ),
                        Some(Align::TOP),
                    );
                }

                let response = response.on_hover_cursor(egui::CursorIcon::Text);
                if editing {
                    let enabled = ui.is_enabled();
                    let value = self.edit_buffer.clone();
                    let mut info = egui::WidgetInfo::text_edit(enabled, &value, &value, "");
                    info.label = Some("源码编辑".to_owned());
                    response.widget_info(move || info.clone());
                } else {
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Document, true, self.title.clone())
                    });
                }
            });

        if copy_requested {
            if let Some(text) = self.selected_text() {
                ui.ctx().copy_text(text);
            }
        }
    }

    fn show_goto_bar(&mut self, ui: &mut Ui) {
        let theme = ui.danmo_theme();
        let mut value = std::mem::take(&mut self.goto_input);
        let mut submit = false;
        let mut close = false;
        let status = self.goto_status.clone();
        let placeholder = format!("行号 1–{}", self.line_count.max(1));
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let response = TextInput::new(&mut value)
                        .placeholder(&placeholder)
                        .accessible_name("跳转到行")
                        .width(140.0)
                        .show(ui);
                    if self.goto_focus {
                        response.request_focus();
                        self.goto_focus = false;
                    }
                    if response.changed() {
                        self.goto_status = None;
                    }
                    let (enter, escape) = ui.input(|input| {
                        (
                            input.key_pressed(Key::Enter) && response.has_focus(),
                            input.key_pressed(Key::Escape),
                        )
                    });
                    if enter {
                        submit = true;
                    }
                    if escape {
                        close = true;
                    }
                    if Button::new("跳转")
                        .size(danmo_ui_egui::ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        submit = true;
                    }
                    if IconButton::new(Icon::Close, "关闭跳转")
                        .size(danmo_ui_egui::ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        close = true;
                    }
                    if let Some(status) = &status {
                        ui.label(
                            egui::RichText::new(status)
                                .font(theme.small_font())
                                .color(theme.palette.danger),
                        );
                    }
                });
            });
        self.goto_input = value;
        if submit {
            let line = self.goto_input.trim().parse::<usize>().ok();
            match line {
                Some(line) if self.go_to_line(line) => {
                    self.goto_open = false;
                    self.goto_focus = false;
                    self.goto_input.clear();
                    self.goto_status = None;
                }
                _ => {
                    self.goto_status =
                        Some(format!("请输入 1–{} 之间的行号", self.line_count.max(1)));
                }
            }
        }
        if close {
            self.close_goto();
        }
    }

    fn show_search_bar(&mut self, ui: &mut Ui) {
        let theme = ui.danmo_theme();
        let mut query = self.search.clone();
        let mut next = false;
        let mut previous = false;
        let mut close = false;
        let total = self.matches.len();
        let active = self.active_match.map(|index| index + 1);
        let mut replace = self.replace_with.clone();
        let replace_status = self.replace_status.clone();
        let editing = self.editing;
        let replace_open = self.replace_open;
        let mut toggle_replace = false;
        let mut toggle_case = false;
        let mut toggle_word = false;
        let mut replace_current = false;
        let mut replace_all = false;
        egui::Frame::new()
            .fill(theme.palette.bg_page)
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let response = TextInput::new(&mut query)
                        .placeholder("查找源码…")
                        .accessible_name("查找源码")
                        .icon(Icon::Search)
                        .width(220.0)
                        .show(ui);
                    if self.search_focus {
                        response.request_focus();
                        self.search_focus = false;
                    }
                    if response.changed() {
                        self.set_search(query.clone());
                    }
                    let (enter, escape, shift) = ui.input(|input| {
                        (
                            input.key_pressed(Key::Enter) && response.has_focus(),
                            input.key_pressed(Key::Escape),
                            input.modifiers.shift,
                        )
                    });
                    if enter {
                        if shift {
                            previous = true;
                        } else {
                            next = true;
                        }
                    }
                    if escape {
                        close = true;
                    }
                    if !self.search.is_empty() {
                        let label = if total == 0 {
                            "无匹配".to_owned()
                        } else {
                            format!("{}/{}", active.unwrap_or(1), total)
                        };
                        ui.label(
                            egui::RichText::new(label)
                                .font(theme.small_font())
                                .color(theme.palette.label_tertiary),
                        );
                    }
                    if IconButton::new(Icon::ChevronUp, "上一个匹配")
                        .size(danmo_ui_egui::ControlSize::Small)
                        .enabled(total > 0)
                        .show(ui)
                        .clicked()
                    {
                        previous = true;
                    }
                    if IconButton::new(Icon::ChevronDown, "下一个匹配")
                        .size(danmo_ui_egui::ControlSize::Small)
                        .enabled(total > 0)
                        .show(ui)
                        .clicked()
                    {
                        next = true;
                    }
                    if IconButton::new(Icon::Edit, "替换")
                        .size(danmo_ui_egui::ControlSize::Small)
                        .selected(replace_open)
                        .show(ui)
                        .clicked()
                    {
                        toggle_replace = true;
                    }
                    if IconButton::new(Icon::Search, "区分大小写")
                        .size(danmo_ui_egui::ControlSize::Small)
                        .selected(self.search_case_sensitive)
                        .show(ui)
                        .clicked()
                    {
                        toggle_case = true;
                    }
                    if IconButton::new(Icon::List, "全词匹配")
                        .size(danmo_ui_egui::ControlSize::Small)
                        .selected(self.search_whole_word)
                        .show(ui)
                        .clicked()
                    {
                        toggle_word = true;
                    }
                    if IconButton::new(Icon::Close, "关闭查找")
                        .size(danmo_ui_egui::ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        close = true;
                    }
                    if replace_open {
                        TextInput::new(&mut replace)
                            .placeholder("替换为…")
                            .accessible_name("替换为")
                            .width(160.0)
                            .show(ui);
                        let can_replace = editing && !self.search.trim().is_empty();
                        if Button::new("替换当前")
                            .size(danmo_ui_egui::ControlSize::Small)
                            .enabled(can_replace)
                            .show(ui)
                            .clicked()
                        {
                            replace_current = true;
                        }
                        if Button::new("全部替换")
                            .size(danmo_ui_egui::ControlSize::Small)
                            .enabled(can_replace)
                            .show(ui)
                            .clicked()
                        {
                            replace_all = true;
                        }
                        if !editing {
                            ui.label(
                                egui::RichText::new("进入编辑模式后可替换")
                                    .font(theme.small_font())
                                    .color(theme.palette.label_quaternary),
                            );
                        }
                        if let Some(status) = &replace_status {
                            ui.label(
                                egui::RichText::new(status)
                                    .font(theme.small_font())
                                    .color(theme.palette.label_tertiary),
                            );
                        }
                    }
                });
            });
        self.replace_with = replace;
        if toggle_replace {
            self.replace_open = !self.replace_open;
        }
        if toggle_case {
            self.set_search_case_sensitive(!self.search_case_sensitive);
        }
        if toggle_word {
            self.set_search_whole_word(!self.search_whole_word);
        }
        if next {
            self.next_match();
        } else if previous {
            self.prev_match();
        }
        if replace_current || replace_all {
            let query = self.search.clone();
            let replacement = self.replace_with.clone();
            match self.replace_edit(&query, &replacement, replace_all) {
                Ok(0) => self.replace_status = Some("未找到匹配".to_owned()),
                Ok(count) => self.replace_status = Some(format!("已替换 {count} 处")),
                Err(error) => self.replace_status = Some(error),
            }
        }
        if close {
            self.close_search();
        }
    }

    /// Measure every line, once per width, so wrapped rows virtualize by offset.
    fn ensure_metrics(
        &mut self,
        ui: &mut Ui,
        font: &FontId,
        color: &Color32,
        width: f32,
        row_h: f32,
    ) {
        let wanted = if self.wrap { width } else { -1.0 };
        if self.offsets.len() == self.line_count + 1 && self.heights_width == wanted {
            return;
        }
        let theme = ui.danmo_theme();
        let painter = ui.painter().clone();
        self.heights.clear();
        self.offsets.clear();
        let mut offset = 0.0;
        self.heights.reserve(self.line_count);
        self.offsets.reserve(self.line_count + 1);
        self.offsets.push(0.0);
        for index in 0..self.line_count {
            let height = if self.wrap {
                let job = line_job(
                    &theme,
                    &self.line_text(index),
                    self.highlights.tokens(index),
                    font.clone(),
                    row_h,
                    &Overlays::default(),
                    Some(width),
                );
                painter.layout_job(job).size().y.max(row_h)
            } else {
                row_h
            };
            self.heights.push(height);
            offset += height;
            self.offsets.push(offset);
        }
        self.heights_width = wanted;
        let _ = color;
    }

    /// The line a viewport y falls on, by the measured offsets.
    fn line_at(&self, y: f32, top: f32) -> usize {
        if self.line_count == 0 {
            return 0;
        }
        let y = (y - top).max(0.0);
        let mut low = 0usize;
        let mut high = self.line_count;
        while low + 1 < high {
            let mid = low + (high - low) / 2;
            if self.offsets.get(mid).copied().unwrap_or(0.0) <= y {
                low = mid;
            } else {
                high = mid;
            }
        }
        low
    }

    #[allow(clippy::too_many_arguments)]
    fn char_at(
        &self,
        theme: &Theme,
        painter: &egui::Painter,
        line: usize,
        x: f32,
        y: f32,
        font: &FontId,
        row_h: f32,
        width: f32,
    ) -> usize {
        let text = self.line_text(line);
        if text.is_empty() {
            return 0;
        }
        let job = line_job(
            theme,
            &text,
            self.highlights.tokens(line),
            font.clone(),
            row_h,
            &Overlays::default(),
            if self.wrap { Some(width) } else { None },
        );
        let galley = painter.layout_job(job);
        let cursor = galley.cursor_from_pos(egui::Vec2::new(x.max(0.0), y.max(0.0)));
        usize::from(cursor.index).min(text.chars().count())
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

fn file_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} B")
    }
}

/// A file this surface should not render as text: NUL bytes, or mostly control bytes.
fn is_binary(bytes: &[u8]) -> bool {
    let sample = &bytes[..bytes.len().min(8192)];
    if sample.contains(&0) {
        return true;
    }
    let control = sample
        .iter()
        .filter(|byte| !matches!(byte, b'\n' | b'\r' | b'\t') && (**byte < 0x20))
        .count();
    control * 10 > sample.len()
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

/// Background marks one line carries: the changed words of a diff row, and search hits.
#[derive(Default)]
pub(crate) struct Overlays<'a> {
    pub emphasis: Option<(usize, usize)>,
    pub emphasis_color: Color32,
    pub search: &'a [(usize, usize)],
    pub active: Option<(usize, usize)>,
}

pub(crate) fn line_job(
    theme: &Theme,
    line: &str,
    tokens: &[crate::syntax::Token],
    font: FontId,
    row_h: f32,
    overlays: &Overlays<'_>,
    wrap: Option<f32>,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap.unwrap_or(f32::INFINITY);
    let marks = marks(theme, line.len(), overlays);

    let mut push = |start: usize, end: usize, color: Color32| {
        append_segment(&mut job, line, start, end, color, &marks, &font, row_h);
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

/// Non-overlapping (start, end, background, foreground) marks for one line.
fn marks(
    theme: &Theme,
    len: usize,
    overlays: &Overlays<'_>,
) -> Vec<(usize, usize, Color32, Color32)> {
    let mut marks = Vec::new();
    if let Some((start, end)) = overlays.emphasis {
        let (start, end) = (start.min(len), end.min(len));
        if start < end {
            let mut pieces = vec![(start, end)];
            for (search_start, search_end) in overlays.search {
                pieces = pieces
                    .into_iter()
                    .flat_map(|(from, to)| subtract(from, to, *search_start, *search_end))
                    .collect();
            }
            for (from, to) in pieces {
                marks.push((
                    from,
                    to,
                    overlays.emphasis_color,
                    theme.palette.label_primary,
                ));
            }
        }
    }
    for (start, end) in overlays.search {
        let (start, end) = (start.min(&len).to_owned(), end.min(&len).to_owned());
        if start < end {
            let active = overlays.active == Some((start, end));
            let (background, foreground) = if active {
                (theme.palette.accent, theme.palette.bg_base)
            } else {
                (theme.palette.warning_surface, theme.palette.label_primary)
            };
            marks.push((start, end, background, foreground));
        }
    }
    marks.sort_by_key(|mark| mark.0);
    marks
}

/// `[from, to)` without `[cut_from, cut_to)`.
fn subtract(from: usize, to: usize, cut_from: usize, cut_to: usize) -> Vec<(usize, usize)> {
    if cut_to <= from || cut_from >= to {
        return vec![(from, to)];
    }
    let mut pieces = Vec::new();
    if cut_from > from {
        pieces.push((from, cut_from.min(to)));
    }
    if cut_to < to {
        pieces.push((cut_to.max(from), to));
    }
    pieces
}

#[allow(clippy::too_many_arguments)]
fn append_segment(
    job: &mut egui::text::LayoutJob,
    line: &str,
    start: usize,
    end: usize,
    color: Color32,
    marks: &[(usize, usize, Color32, Color32)],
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
    for (mark_start, mark_end, background, foreground) in marks {
        let from = (*mark_start).max(start);
        let to = (*mark_end).min(end);
        if from >= to {
            continue;
        }
        if from > cursor {
            job.append(&line[cursor..from], 0.0, format.clone());
        }
        let mut highlight = format.clone();
        highlight.background = *background;
        highlight.color = *foreground;
        job.append(&line[from..to], 0.0, highlight);
        cursor = to;
    }
    if cursor < end {
        job.append(&line[cursor..end], 0.0, format);
    }
}

/// Find byte ranges in a segment using absolute search ranges for the line.
fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

pub(crate) fn find_ranges_with_options(
    haystack: &str,
    needle: &str,
    case_sensitive: bool,
    whole_word: bool,
) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    if needle.is_empty() || haystack.is_empty() {
        return ranges;
    }
    let lower_storage;
    let (search_text, search_needle): (&str, &str) =
        if !case_sensitive && haystack.is_ascii() && needle.is_ascii() {
            lower_storage = haystack.to_ascii_lowercase();
            (&lower_storage, needle)
        } else {
            (haystack, needle)
        };
    let needle_lower;
    let search_needle = if !case_sensitive && search_text == haystack && haystack.is_ascii() {
        needle_lower = needle.to_ascii_lowercase();
        needle_lower.as_str()
    } else if !case_sensitive && haystack.is_ascii() && needle.is_ascii() {
        needle_lower = needle.to_ascii_lowercase();
        needle_lower.as_str()
    } else {
        search_needle
    };
    let mut cursor = 0usize;
    while cursor < search_text.len() {
        let Some(position) = search_text[cursor..].find(search_needle) else {
            break;
        };
        let start = cursor + position;
        let end = start + search_needle.len();
        let boundary_ok = !whole_word
            || (!haystack[..start]
                .chars()
                .next_back()
                .is_some_and(is_word_char)
                && !haystack[end..].chars().next().is_some_and(is_word_char));
        if boundary_ok {
            ranges.push((start, end));
            cursor = end.max(start + 1);
        } else {
            let step = search_text[start..]
                .chars()
                .next()
                .map(char::len_utf8)
                .unwrap_or(1);
            cursor = start + step;
        }
    }
    ranges
}

pub(crate) fn find_ranges(haystack: &str, needle: &str) -> Vec<(usize, usize)> {
    find_ranges_with_options(haystack, needle, false, false)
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
    fn character_selection_copies_a_slice() {
        let mut view = CodeView::new("hello world\nsecond\n", Language::Plain);
        view.text_selection = Some(((0, 6), (0, 11)));
        assert_eq!(view.selected_text().unwrap(), "world");
        view.text_selection = Some(((0, 9), (1, 3)));
        assert_eq!(view.selected_text().unwrap(), "ld\nsec");
    }

    #[test]
    fn search_hits_count_all_lines() {
        let mut view = CodeView::new("alpha\nbeta alpha\n", Language::Plain);
        view.set_search("alpha");
        assert_eq!(view.search_hits(), 2);
    }

    #[test]
    fn search_matches_materialize_and_step() {
        let mut view = CodeView::new("alpha beta\nalpha gamma\n", Language::Plain);
        view.set_search("alpha");
        assert_eq!(view.active_match(), Some((1, 2)));
        assert_eq!(view.next_match(), Some(1));
        assert_eq!(view.active_match(), Some((2, 2)));
        assert_eq!(view.prev_match(), Some(0));
        view.clear_search();
        assert_eq!(view.search_hits(), 0);
        assert_eq!(view.active_match(), None);
    }

    #[test]
    fn binary_files_are_detected() {
        assert!(is_binary(b"\x00\x01\x02"));
        assert!(!is_binary(b"fn main() {}\n"));
    }

    #[test]
    fn edits_and_commits_raw_source() {
        let mut view = CodeView::new("fn main() {}\n", Language::Rust);
        assert!(!view.is_editing());
        view.begin_edit();
        assert!(view.is_editing());
        assert_eq!(view.edit_buffer(), "fn main() {}\n");
        assert!(!view.edit_changed());
        view.edit_buffer_mut().push_str("// edited\n");
        assert!(view.edit_changed());
        let committed = view.commit_edit();
        assert_eq!(committed, "fn main() {}\n// edited\n");
        assert!(!view.is_editing());
        assert_eq!(view.source(), committed);
        view.begin_edit();
        view.edit_buffer_mut().clear();
        view.cancel_edit();
        assert_eq!(view.source(), committed);
        assert!(!view.is_editing());
    }
}
