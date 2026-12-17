//! Line operations and auto-pair editing for CodeView.

use crate::CodeView;

impl CodeView {
    /// Move the selected lines (or the caret line) one line up or down.
    pub(super) fn move_edit_lines(&mut self, up: bool) {
        let (start, end) = self.edit_line_range();
        let last = self.line_count.saturating_sub(1);
        if up {
            if start == 0 {
                return;
            }
        } else if end >= last || (end + 1 == last && self.line_text(last).is_empty()) {
            return;
        }
        let (span_start, span_end) = if up {
            (start - 1, end)
        } else {
            (start, end + 1)
        };
        let span_lines: Vec<String> = (span_start..=span_end)
            .map(|line| self.line_text(line))
            .collect();
        let new_lines: Vec<String> = if up {
            let mut lines = span_lines[1..].to_vec();
            lines.push(span_lines[0].clone());
            lines
        } else {
            let next = span_lines.last().cloned().unwrap_or_default();
            let mut lines = vec![next];
            lines.extend_from_slice(&span_lines[..span_lines.len().saturating_sub(1)]);
            lines
        };
        let replacement = new_lines.join("\n");
        let selection = self.text_selection.unwrap_or_else(|| {
            let focus = self.edit_focus_pos();
            (focus, focus)
        });
        let start_offset = self.flat_offset((span_start, 0));
        let last_chars = span_lines.last().map_or(0, |line| line.chars().count());
        let end_offset = self.flat_offset((span_end, last_chars));
        self.replace_edit_range(start_offset, end_offset, &replacement);
        let block_count = end - start + 1;
        let adjust = |pos: (usize, usize)| {
            let line = pos.0;
            if up {
                if line >= start && line <= end {
                    (line - 1, pos.1)
                } else if line == start - 1 {
                    (line + block_count, pos.1)
                } else {
                    pos
                }
            } else if line >= start && line <= end {
                (line + 1, pos.1)
            } else if line == end + 1 {
                (line.saturating_sub(block_count), pos.1)
            } else {
                pos
            }
        };
        let anchor = adjust(selection.0);
        let focus = adjust(selection.1);
        self.set_edit_selection(anchor, focus);
    }

    /// Duplicate the selected lines below themselves, moving the caret to the copy.
    pub(super) fn duplicate_edit_lines(&mut self) {
        let (start, end) = self.edit_line_range();
        let count = end - start + 1;
        let lines: Vec<String> = (start..=end).map(|line| self.line_text(line)).collect();
        let block = lines.join("\n");
        let selection = self.text_selection.unwrap_or_else(|| {
            let focus = self.edit_focus_pos();
            (focus, focus)
        });
        let (insert_offset, inserted) = if end + 1 < self.line_count {
            (self.flat_offset((end + 1, 0)), format!("{block}\n"))
        } else {
            (
                self.flat_offset((end, self.line_text(end).chars().count())),
                format!("\n{block}"),
            )
        };
        self.replace_edit_range(insert_offset, insert_offset, &inserted);
        let map = |pos: (usize, usize)| {
            if pos.0 >= start && pos.0 <= end {
                (pos.0 + count, pos.1)
            } else {
                pos
            }
        };
        let anchor = map(selection.0);
        let focus = map(selection.1);
        self.set_edit_selection(anchor, focus);
    }

    /// Delete the selected lines (or the caret line).
    pub(super) fn delete_edit_lines(&mut self) {
        let (start, end) = self.edit_line_range();
        let last = self.line_count.saturating_sub(1);
        let (start_offset, end_offset) = if end < last {
            (self.flat_offset((start, 0)), self.flat_offset((end + 1, 0)))
        } else if start > 0 {
            let prev_len = self.line_text(start - 1).chars().count();
            (
                self.flat_offset((start - 1, prev_len)),
                self.flat_offset((end, self.line_text(end).chars().count())),
            )
        } else {
            (
                0,
                self.flat_offset((end, self.line_text(end).chars().count())),
            )
        };
        self.replace_edit_range(start_offset, end_offset, "");
    }

    fn pair_close(ch: char) -> Option<char> {
        match ch {
            '(' => Some(')'),
            '[' => Some(']'),
            '{' => Some('}'),
            '"' => Some('"'),
            '\'' => Some('\''),
            '`' => Some('`'),
            _ => None,
        }
    }

    fn pair_open(ch: char) -> Option<char> {
        match ch {
            ')' => Some('('),
            ']' => Some('['),
            '}' => Some('{'),
            '"' => Some('"'),
            '\'' => Some('\''),
            '`' => Some('`'),
            _ => None,
        }
    }

    /// Insert one typed character with bracket / quote auto-pairing and skip-over.
    /// Returns false when the normal text insertion path should handle it.
    pub(super) fn insert_with_auto_pair(&mut self, text: &str) -> bool {
        let mut chars = text.chars();
        let Some(ch) = chars.next() else {
            return false;
        };
        if chars.next().is_some() || self.edit_selection_flat().is_some() {
            return false;
        }
        let focus = self.edit_focus_pos();
        let line_text = self.line_text(focus.0);
        let next = line_text.chars().nth(focus.1);
        if Self::pair_open(ch).is_some() && next == Some(ch) {
            self.set_edit_selection((focus.0, focus.1 + 1), (focus.0, focus.1 + 1));
            return true;
        }
        let Some(close) = Self::pair_close(ch) else {
            return false;
        };
        if next == Some(close) {
            return false;
        }
        let is_quote = matches!(ch, '"' | '\'' | '`');
        if is_quote && next.is_some_and(|candidate| candidate.is_alphanumeric() || candidate == '_')
        {
            return false;
        }
        let offset = self.flat_offset(focus);
        self.replace_edit_range(offset, offset, &format!("{ch}{close}"));
        let between = self.pos_from_flat(offset + 1);
        self.set_edit_selection(between, between);
        true
    }

    /// Delete a matched empty pair together with Backspace.
    pub(super) fn delete_pair_backward(&mut self) -> bool {
        if self.edit_selection_flat().is_some() {
            return false;
        }
        let caret = self.flat_offset(self.edit_focus_pos());
        if caret == 0 {
            return false;
        }
        let chars: Vec<char> = self.edit_buffer.chars().collect();
        if caret >= chars.len() {
            return false;
        }
        let previous = chars[caret - 1];
        let next = chars[caret];
        if Self::pair_close(previous) == Some(next) {
            self.replace_edit_range(caret - 1, caret + 1, "");
            return true;
        }
        false
    }
}
