//! In-place source editing for `CodeView`.

mod lines;

use egui::{Event, ImeEvent, Key, Modifiers};
use ropey::Rope;

use crate::syntax::Language;
use crate::CodeView;

/// Line comment prefix for a language, when it has one.
fn line_comment(language: Language) -> Option<&'static str> {
    match language {
        Language::Rust | Language::Go | Language::TypeScript | Language::JavaScript => Some("//"),
        Language::Python | Language::Shell | Language::Toml | Language::Yaml => Some("#"),
        Language::Markdown | Language::Json | Language::Plain => None,
    }
}

fn replace_text_case_insensitive(
    text: &str,
    query: &str,
    replacement: &str,
    all: bool,
) -> (String, usize) {
    let needle: Vec<char> = query.chars().collect();
    if needle.is_empty() {
        return (text.to_owned(), 0);
    }
    let haystack: Vec<char> = text.chars().collect();
    let mut output = String::new();
    let mut index = 0usize;
    let mut count = 0usize;
    while index < haystack.len() {
        let matches = index + needle.len() <= haystack.len()
            && (0..needle.len()).all(|offset| {
                haystack[index + offset]
                    .to_lowercase()
                    .eq(needle[offset].to_lowercase())
            });
        if matches && (all || count == 0) {
            output.push_str(replacement);
            index += needle.len();
            count += 1;
        } else {
            output.push(haystack[index]);
            index += 1;
        }
    }
    (output, count)
}

impl CodeView {
    /// Whether the raw source editor is open.
    pub fn is_editing(&self) -> bool {
        self.editing
    }

    /// Switch the view into raw source editing mode, seeded from the current source.
    pub fn begin_edit(&mut self) {
        if self.editing {
            return;
        }
        self.edit_original = self.rope.to_string();
        self.edit_buffer = self.edit_original.clone();
        self.editing = true;
        self.edit_focus = true;
        self.edit_undo.clear();
        self.edit_redo.clear();
        self.edit_preedit.clear();
        self.selected = None;
        self.anchor = None;
        self.line_anchor = None;
        let line = self.line_count.saturating_sub(1);
        let ch = self.line_text(line).chars().count();
        self.text_anchor = Some((line, ch));
        self.text_selection = Some(((line, ch), (line, ch)));
    }

    /// Leave editing mode and discard the pending buffer.
    pub fn cancel_edit(&mut self) {
        if !self.editing {
            return;
        }
        self.editing = false;
        let original = std::mem::take(&mut self.edit_original);
        self.edit_buffer.clear();
        self.edit_undo.clear();
        self.edit_redo.clear();
        self.edit_preedit.clear();
        self.edit_focus = false;
        self.selected = None;
        self.anchor = None;
        self.text_selection = None;
        self.text_anchor = None;
        self.line_anchor = None;
        self.rope = Rope::from_str(&original);
        self.heights_width = f32::NAN;
        self.refresh();
    }

    /// The raw source buffer while editing; empty otherwise.
    pub fn edit_buffer(&self) -> &str {
        &self.edit_buffer
    }

    /// Mutable access to the raw source buffer while editing.
    pub fn edit_buffer_mut(&mut self) -> &mut String {
        &mut self.edit_buffer
    }

    /// Whether the edit buffer differs from the loaded source.
    pub fn edit_changed(&self) -> bool {
        self.editing && self.edit_buffer != self.edit_original
    }

    /// Replace the active search match or every match in the edit buffer.
    /// Keeps the change as one undo step and refreshes highlights.
    pub fn replace_edit(
        &mut self,
        query: &str,
        replacement: &str,
        all: bool,
    ) -> Result<usize, String> {
        if !self.editing {
            return Err("请先进入编辑模式".to_owned());
        }
        if query.trim().is_empty() {
            return Err("查找内容不能为空".to_owned());
        }
        if all {
            let (buffer, count) =
                replace_text_case_insensitive(&self.edit_buffer, query, replacement, true);
            if count == 0 {
                return Ok(0);
            }
            self.push_edit_undo();
            self.edit_buffer = buffer;
            self.sync_edit_buffer();
            self.clamp_edit_selection();
            self.edit_preedit.clear();
            return Ok(count);
        }
        let Some(index) = self.active_match else {
            return Ok(0);
        };
        let Some((line, start, end)) = self.matches.get(index).cloned() else {
            return Ok(0);
        };
        let line_text = self.line_text(line);
        let prefix_chars = line_text
            .get(..start)
            .ok_or_else(|| "匹配位置无效".to_owned())?
            .chars()
            .count();
        let match_chars = line_text
            .get(start..end)
            .ok_or_else(|| "匹配位置无效".to_owned())?
            .chars()
            .count();
        let line_start = self
            .rope
            .line_to_char(line.min(self.rope.len_lines().saturating_sub(1)));
        let start_char = line_start + prefix_chars;
        let end_char = start_char + match_chars;
        self.replace_edit_range(start_char, end_char, replacement);
        Ok(1)
    }

    /// Accept the edit buffer into the view and return the new source text.
    pub fn commit_edit(&mut self) -> String {
        let source = std::mem::take(&mut self.edit_buffer);
        self.editing = false;
        self.edit_original.clear();
        self.edit_undo.clear();
        self.edit_redo.clear();
        self.edit_preedit.clear();
        self.edit_focus = false;
        self.set_source(source.clone());
        source
    }

    fn edit_focus_pos(&self) -> (usize, usize) {
        self.text_selection
            .map(|(_, focus)| focus)
            .unwrap_or((0, 0))
    }

    fn edit_selection_flat(&self) -> Option<(usize, usize)> {
        let (a, b) = self.text_selection?;
        if a == b {
            return None;
        }
        let (start, end) = if a <= b { (a, b) } else { (b, a) };
        Some((self.flat_offset(start), self.flat_offset(end)))
    }

    fn flat_offset(&self, pos: (usize, usize)) -> usize {
        if self.line_count == 0 {
            return 0;
        }
        let line = pos.0.min(self.line_count - 1);
        let mut offset = 0usize;
        for index in 0..line.min(self.rope.len_lines()) {
            offset += self.rope.line(index).len_chars();
        }
        let visible = self.line_text(line).chars().count();
        offset + pos.1.min(visible)
    }

    fn pos_from_flat(&self, offset: usize) -> (usize, usize) {
        let total = self.edit_buffer.chars().count();
        let mut remaining = offset.min(total);
        for line in 0..self.line_count {
            let visible = self.line_text(line).chars().count();
            if remaining <= visible {
                return (line, remaining);
            }
            let line_chars = if line < self.rope.len_lines() {
                self.rope.line(line).len_chars()
            } else {
                0
            };
            if line_chars == 0 {
                return (line, visible);
            }
            if remaining < line_chars {
                return (line, visible);
            }
            remaining -= line_chars;
        }
        let last = self.line_count.saturating_sub(1);
        (last, self.line_text(last).chars().count())
    }

    pub(crate) fn set_edit_selection(&mut self, anchor: (usize, usize), focus: (usize, usize)) {
        self.text_anchor = Some(anchor);
        self.text_selection = Some((anchor, focus));
        self.selected = None;
        self.anchor = None;
        self.line_anchor = None;
        self.edit_preedit.clear();
    }

    fn clamp_edit_selection(&mut self) {
        let Some((a, b)) = self.text_selection else {
            return;
        };
        let clamp = |view: &CodeView, pos: (usize, usize)| {
            if view.line_count == 0 {
                return (0, 0);
            }
            let line = pos.0.min(view.line_count - 1);
            let len = view.line_text(line).chars().count();
            (line, pos.1.min(len))
        };
        let a = clamp(self, a);
        let b = clamp(self, b);
        self.text_anchor = Some(a);
        self.text_selection = Some((a, b));
    }

    fn sync_edit_buffer(&mut self) {
        self.rope = Rope::from_str(&self.edit_buffer);
        self.selected = None;
        self.anchor = None;
        self.line_anchor = None;
        self.heights_width = f32::NAN;
        self.refresh();
    }

    fn push_edit_undo(&mut self) {
        self.edit_undo
            .push((self.edit_buffer.clone(), self.text_selection));
        if self.edit_undo.len() > 64 {
            self.edit_undo.remove(0);
        }
        self.edit_redo.clear();
    }

    fn replace_edit_range(&mut self, start: usize, end: usize, text: &str) {
        if start == end && text.is_empty() {
            return;
        }
        self.push_edit_undo();
        let start_byte = char_to_byte(&self.edit_buffer, start);
        let end_byte = char_to_byte(&self.edit_buffer, end.max(start));
        let replacement = text.replace("\r\n", "\n").replace('\r', "\n");
        self.edit_buffer
            .replace_range(start_byte..end_byte, &replacement);
        let new_offset = start + replacement.chars().count();
        self.sync_edit_buffer();
        let pos = self.pos_from_flat(new_offset);
        self.set_edit_selection(pos, pos);
    }

    fn insert_edit_text(&mut self, text: &str) {
        let (start, end) = match self.edit_selection_flat() {
            Some((start, end)) => (start, end),
            None => {
                let caret = self.flat_offset(self.edit_focus_pos());
                (caret, caret)
            }
        };
        self.replace_edit_range(start, end, text);
    }

    fn delete_edit_selection(&mut self) -> bool {
        let Some((start, end)) = self.edit_selection_flat() else {
            return false;
        };
        self.replace_edit_range(start, end, "");
        true
    }

    fn delete_edit_backward(&mut self) {
        if self.delete_edit_selection() {
            return;
        }
        if self.delete_pair_backward() {
            return;
        }
        let caret = self.flat_offset(self.edit_focus_pos());
        if caret > 0 {
            self.replace_edit_range(caret - 1, caret, "");
        }
    }

    fn delete_edit_forward(&mut self) {
        if self.delete_edit_selection() {
            return;
        }
        let caret = self.flat_offset(self.edit_focus_pos());
        let total = self.edit_buffer.chars().count();
        if caret < total {
            self.replace_edit_range(caret, caret + 1, "");
        }
    }

    fn edit_select_all(&mut self) {
        let last = self.line_count.saturating_sub(1);
        let end = (last, self.line_text(last).chars().count());
        self.set_edit_selection((0, 0), end);
    }

    fn copy_edit_selection(&self, ctx: &egui::Context) {
        if let Some(text) = self.selected_text() {
            if !text.is_empty() {
                ctx.copy_text(text);
            }
        }
    }

    fn cut_edit_selection(&mut self, ctx: &egui::Context) {
        self.copy_edit_selection(ctx);
        self.delete_edit_selection();
    }

    fn undo_edit(&mut self) {
        let Some((buffer, selection)) = self.edit_undo.pop() else {
            return;
        };
        self.edit_redo
            .push((self.edit_buffer.clone(), self.text_selection));
        self.edit_buffer = buffer;
        self.rope = Rope::from_str(&self.edit_buffer);
        self.selected = None;
        self.heights_width = f32::NAN;
        self.refresh();
        self.text_selection = selection;
        if let Some((anchor, _)) = selection {
            self.text_anchor = Some(anchor);
        }
        self.clamp_edit_selection();
        self.edit_preedit.clear();
    }

    fn redo_edit(&mut self) {
        let Some((buffer, selection)) = self.edit_redo.pop() else {
            return;
        };
        self.edit_undo
            .push((self.edit_buffer.clone(), self.text_selection));
        self.edit_buffer = buffer;
        self.rope = Rope::from_str(&self.edit_buffer);
        self.selected = None;
        self.heights_width = f32::NAN;
        self.refresh();
        self.text_selection = selection;
        if let Some((anchor, _)) = selection {
            self.text_anchor = Some(anchor);
        }
        self.clamp_edit_selection();
        self.edit_preedit.clear();
    }

    fn move_edit_cursor(&mut self, key: Key, modifiers: Modifiers) {
        let focus = self.edit_focus_pos();
        let anchor = self.text_anchor.unwrap_or(focus);
        let has_selection = self.text_selection.is_some_and(|(start, end)| start != end);
        let (start, end) = match self.text_selection {
            Some((a, b)) if a <= b => (a, b),
            Some((a, b)) => (b, a),
            None => (focus, focus),
        };
        let line_len = |view: &CodeView, line: usize| {
            if view.line_count == 0 {
                0
            } else {
                view.line_text(line.min(view.line_count - 1))
                    .chars()
                    .count()
            }
        };
        let target = match key {
            Key::ArrowLeft => {
                if !modifiers.shift && has_selection {
                    start
                } else if modifiers.command {
                    (focus.0, 0)
                } else {
                    let flat = self.flat_offset(focus).saturating_sub(1);
                    self.pos_from_flat(flat)
                }
            }
            Key::ArrowRight => {
                if !modifiers.shift && has_selection {
                    end
                } else if modifiers.command {
                    (focus.0, line_len(self, focus.0))
                } else {
                    let flat = self.flat_offset(focus) + 1;
                    self.pos_from_flat(flat)
                }
            }
            Key::Home => {
                if modifiers.command {
                    (0, 0)
                } else {
                    (focus.0, 0)
                }
            }
            Key::End => {
                if modifiers.command {
                    let last = self.line_count.saturating_sub(1);
                    (last, line_len(self, last))
                } else {
                    (focus.0, line_len(self, focus.0))
                }
            }
            Key::ArrowUp | Key::ArrowDown => {
                let up = key == Key::ArrowUp;
                if modifiers.command {
                    if up {
                        (0, 0)
                    } else {
                        let last = self.line_count.saturating_sub(1);
                        (last, line_len(self, last))
                    }
                } else if !modifiers.shift && has_selection {
                    if up {
                        start
                    } else {
                        end
                    }
                } else if up {
                    let line = focus.0.saturating_sub(1);
                    (line, focus.1.min(line_len(self, line)))
                } else {
                    let line = (focus.0 + 1).min(self.line_count.saturating_sub(1));
                    (line, focus.1.min(line_len(self, line)))
                }
            }
            _ => focus,
        };
        if modifiers.shift {
            self.set_edit_selection(anchor, target);
        } else {
            self.set_edit_selection(target, target);
        }
    }

    /// The line range affected by a line operation: the selected lines or the
    /// caret line, excluding a trailing line when the selection ends at column 0.
    fn edit_line_range(&self) -> (usize, usize) {
        let focus = self.edit_focus_pos();
        let last = self.line_count.saturating_sub(1);
        if self.line_count == 0 {
            return (0, 0);
        }
        let Some((a, b)) = self.text_selection.filter(|(a, b)| a != b) else {
            return (focus.0.min(last), focus.0.min(last));
        };
        let (start, end) = if a <= b { (a, b) } else { (b, a) };
        let mut end_line = end.0.min(last);
        if end.1 == 0 && end_line > start.0 {
            end_line -= 1;
        }
        let start_line = start.0.min(last).min(end_line);
        (start_line, end_line.max(start_line))
    }

    /// Rewrite whole lines as one undo step, shifting the selection with the
    /// per-line prefixes each transform added or removed.
    fn transform_edit_lines(
        &mut self,
        start_line: usize,
        end_line: usize,
        transform: impl Fn(usize, &str) -> (String, i32),
    ) {
        if self.line_count == 0 {
            return;
        }
        let last = self.line_count.saturating_sub(1);
        let start_line = start_line.min(last);
        let end_line = end_line.clamp(start_line, last);
        let lines: Vec<String> = (start_line..=end_line)
            .map(|line| self.line_text(line))
            .collect();
        let selection = self.text_selection;
        let mut replacement = String::new();
        let mut deltas = Vec::with_capacity(lines.len());
        let mut lengths = Vec::with_capacity(lines.len());
        for (offset, line) in lines.iter().enumerate() {
            let (new_line, delta) = transform(start_line + offset, line);
            if offset > 0 {
                replacement.push('\n');
            }
            replacement.push_str(&new_line);
            deltas.push(delta);
            lengths.push(new_line.chars().count());
        }
        let start_offset = self.flat_offset((start_line, 0));
        let end_chars = lines.last().map_or(0, |line| line.chars().count());
        let end_offset = self.flat_offset((end_line, end_chars));
        self.replace_edit_range(start_offset, end_offset, &replacement);
        if let Some((anchor, focus)) = selection {
            let adjust = |view: &CodeView, pos: (usize, usize)| {
                if pos.0 < start_line || pos.0 > end_line {
                    return pos;
                }
                let index = pos.0 - start_line;
                let delta = deltas[index];
                let col = if delta > 0 && pos.1 > 0 {
                    pos.1 + delta as usize
                } else if delta < 0 {
                    pos.1.saturating_sub((-delta) as usize)
                } else {
                    pos.1
                };
                let len = view.line_text(pos.0).chars().count();
                (pos.0, col.min(len))
            };
            let anchor = adjust(self, anchor);
            let focus = adjust(self, focus);
            self.set_edit_selection(anchor, focus);
        } else {
            let caret = self.edit_focus_pos();
            let caret = if caret.0 >= start_line && caret.0 <= end_line {
                let index = caret.0 - start_line;
                let delta = deltas[index];
                let col = if delta > 0 && caret.1 > 0 {
                    caret.1 + delta as usize
                } else if delta < 0 {
                    caret.1.saturating_sub((-delta) as usize)
                } else {
                    caret.1
                };
                (caret.0, col.min(lengths[index]))
            } else {
                caret
            };
            self.set_edit_selection(caret, caret);
        }
    }

    fn indent_edit_lines(&mut self, indent: bool) {
        let (start, end) = self.edit_line_range();
        self.transform_edit_lines(start, end, |_, line| {
            if line.is_empty() {
                return (String::new(), 0);
            }
            if indent {
                return (format!("    {line}"), 4);
            }
            if let Some(rest) = line.strip_prefix('\t') {
                return (rest.to_owned(), -1);
            }
            let spaces = line.chars().take_while(|ch| *ch == ' ').count().min(4);
            if spaces == 0 {
                return (line.to_owned(), 0);
            }
            (line.chars().skip(spaces).collect(), -(spaces as i32))
        });
    }

    fn newline_edit(&mut self) {
        let focus = self.edit_focus_pos();
        let line = focus.0.min(self.line_count.saturating_sub(1));
        let text = if self.line_count == 0 {
            String::new()
        } else {
            self.line_text(line)
        };
        let indent: String = text
            .chars()
            .take_while(|ch| *ch == ' ' || *ch == '\t')
            .collect();
        let before: String = text.chars().take(focus.1).collect();
        let trimmed = before.trim_end();
        let opens = match trimmed.chars().last() {
            Some('{') | Some('[') | Some('(') => true,
            Some(':') => matches!(self.language, Language::Python | Language::Yaml),
            _ => false,
        };
        let extra = if opens { "    " } else { "" };
        self.insert_edit_text(&format!("\n{indent}{extra}"));
    }

    fn toggle_edit_comment(&mut self) {
        let Some(prefix) = line_comment(self.language) else {
            return;
        };
        let (start, end) = self.edit_line_range();
        let lines: Vec<String> = (start..=end).map(|line| self.line_text(line)).collect();
        let non_empty: Vec<&String> = lines
            .iter()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let all_commented = !non_empty.is_empty()
            && non_empty
                .iter()
                .all(|line| line.trim_start().starts_with(prefix));
        let comment_space = format!("{prefix} ");
        let comment_space = comment_space.as_str();
        self.transform_edit_lines(start, end, |_, line| {
            let indent_len = line
                .chars()
                .take_while(|ch| *ch == ' ' || *ch == '\t')
                .map(char::len_utf8)
                .sum::<usize>();
            let (indent, rest) = line.split_at(indent_len);
            if all_commented {
                let Some(after) = rest.strip_prefix(prefix) else {
                    return (line.to_owned(), 0);
                };
                let after = after.strip_prefix(' ').unwrap_or(after);
                let removed = (line.chars().count() - after.chars().count()) as i32;
                return (format!("{indent}{after}"), -removed);
            }
            if rest.is_empty() && non_empty.is_empty() {
                return (
                    format!("{indent}{comment_space}"),
                    prefix.chars().count() as i32 + 1,
                );
            }
            if rest.is_empty() {
                return (line.to_owned(), 0);
            }
            (
                format!("{indent}{comment_space}{rest}"),
                prefix.chars().count() as i32 + 1,
            )
        });
    }

    pub(crate) fn handle_edit_input(&mut self, ui: &egui::Ui) {
        let events = ui.input(|input| input.events.clone());
        if events.is_empty() {
            return;
        }
        let has_copy = events.iter().any(|event| matches!(event, Event::Copy));
        let has_cut = events.iter().any(|event| matches!(event, Event::Cut));
        for event in events {
            match event {
                Event::Text(text) => {
                    let filtered = text.replace('\r', "");
                    if filtered.is_empty()
                        || filtered.trim_matches('\n').is_empty()
                        || filtered
                            .chars()
                            .all(|ch| ch.is_control() && ch != '\n' && ch != '\t')
                    {
                        continue;
                    }
                    if self.insert_with_auto_pair(&filtered) {
                        continue;
                    }
                    self.insert_edit_text(&filtered);
                }
                Event::Paste(text) => self.insert_edit_text(&text),
                Event::Copy => self.copy_edit_selection(ui.ctx()),
                Event::Cut => self.cut_edit_selection(ui.ctx()),
                Event::Ime(ime) => match ime {
                    ImeEvent::Preedit { text, .. } => self.edit_preedit = text,
                    ImeEvent::Commit(text) => {
                        self.edit_preedit.clear();
                        self.insert_edit_text(&text);
                    }
                    ImeEvent::DeleteSurrounding {
                        before_chars,
                        after_chars,
                    } => {
                        let focus = self.flat_offset(self.edit_focus_pos());
                        let total = self.edit_buffer.chars().count();
                        let before = before_chars.min(focus);
                        let after = after_chars.min(total.saturating_sub(focus));
                        self.replace_edit_range(focus - before, focus + after, "");
                    }
                    _ => {}
                },
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => match key {
                    Key::A if modifiers.command => self.edit_select_all(),
                    Key::C if modifiers.command => {
                        if !has_copy {
                            self.copy_edit_selection(ui.ctx());
                        }
                    }
                    Key::X if modifiers.command => {
                        if !has_cut {
                            self.cut_edit_selection(ui.ctx());
                        }
                    }
                    Key::Z if modifiers.command => {
                        if modifiers.shift {
                            self.redo_edit();
                        } else {
                            self.undo_edit();
                        }
                    }
                    Key::Enter => self.newline_edit(),
                    Key::Slash if modifiers.command => self.toggle_edit_comment(),
                    Key::D if modifiers.command => self.duplicate_edit_lines(),
                    Key::K if modifiers.command && modifiers.shift => self.delete_edit_lines(),
                    Key::ArrowUp if modifiers.alt => {
                        self.move_edit_lines(true);
                    }
                    Key::ArrowDown if modifiers.alt => {
                        self.move_edit_lines(false);
                    }
                    Key::Tab => {
                        if modifiers.shift {
                            self.indent_edit_lines(false);
                        } else {
                            let multiline = self
                                .edit_selection_flat()
                                .map(|_| {
                                    let (a, b) = self.text_selection.unwrap_or(((0, 0), (0, 0)));
                                    a.0 != b.0
                                })
                                .unwrap_or(false);
                            if multiline {
                                self.indent_edit_lines(true);
                            } else {
                                self.insert_edit_text("    ");
                            }
                        }
                    }
                    Key::Backspace if !modifiers.command => self.delete_edit_backward(),
                    Key::Delete if !modifiers.command => self.delete_edit_forward(),
                    Key::ArrowLeft
                    | Key::ArrowRight
                    | Key::ArrowUp
                    | Key::ArrowDown
                    | Key::Home
                    | Key::End => self.move_edit_cursor(key, modifiers),
                    _ => {}
                },
                _ => {}
            }
        }
    }
}

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}
