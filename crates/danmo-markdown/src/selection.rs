//! Independent selection state for the Markdown surface.
//!
//! The surface owns its insertion point and anchor/focus selection instead of
//! mirroring egui's private label selection state. Pointer and keyboard input
//! update the model, rendering paints selection highlights and the caret, and
//! hosts read logical positions through `TextPosition` / `MarkdownSelection`.

use std::sync::Arc;

use egui::text::CCursor;
use egui::{
    Color32, Context, CursorIcon, Event, Galley, Key, Label, Modifiers, PointerButton, Pos2, Rect,
    Response, TextWrapMode, Ui, Vec2, WidgetInfo,
};

/// A logical position inside the rendered Markdown blocks.
///
/// `block` is the zero-based index of the selectable text block in document
/// order (paragraphs, headings, code blocks, table cells, …) and `offset` is a
/// character offset inside that block's rendered text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextPosition {
    pub block: usize,
    pub offset: usize,
}

/// Anchor and focus ends of a non-empty Markdown text selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkdownSelection {
    pub anchor: TextPosition,
    pub focus: TextPosition,
}

impl MarkdownSelection {
    pub fn is_collapsed(self) -> bool {
        self.anchor == self.focus
    }

    /// Selection bounds in document order (start, end).
    pub fn ordered(self) -> (TextPosition, TextPosition) {
        if self.anchor <= self.focus {
            (self.anchor, self.focus)
        } else {
            (self.focus, self.anchor)
        }
    }
}

#[derive(Clone)]
pub(crate) struct Block {
    text: String,
    galley: Arc<Galley>,
    pos: Pos2,
    rect: Rect,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct SelectionView {
    anchor: Option<TextPosition>,
    focus: Option<TextPosition>,
    ip: Option<TextPosition>,
}

#[derive(Default)]
pub(crate) struct SelectionModel {
    blocks: Vec<Block>,
    anchor: Option<TextPosition>,
    focus: Option<TextPosition>,
    ip: Option<TextPosition>,
    dragging: bool,
    pointer_down: bool,
    last_click_time: f64,
    last_click_pos: Option<Pos2>,
    click_streak: u32,
}

impl SelectionModel {
    pub(crate) fn view(&self) -> SelectionView {
        SelectionView {
            anchor: self.anchor,
            focus: self.focus,
            ip: self.ip,
        }
    }

    pub(crate) fn replace_blocks(&mut self, blocks: Vec<Block>) {
        self.blocks = blocks;
        if let Some(anchor) = self.anchor {
            if anchor.block >= self.blocks.len() {
                self.clear();
                return;
            }
        }
        if let Some(focus) = self.focus {
            if focus.block >= self.blocks.len() {
                self.clear();
                return;
            }
        }
        if let Some(ip) = self.ip {
            if ip.block >= self.blocks.len() {
                self.ip = self.focus;
            }
        }
    }

    pub(crate) fn clear(&mut self) {
        self.anchor = None;
        self.focus = None;
        self.ip = None;
        self.dragging = false;
    }

    pub(crate) fn selection(&self) -> Option<MarkdownSelection> {
        let (anchor, focus) = (self.anchor?, self.focus?);
        if anchor == focus || self.blocks.is_empty() {
            return None;
        }
        Some(MarkdownSelection { anchor, focus })
    }

    pub(crate) fn insertion_point(&self) -> Option<TextPosition> {
        self.ip.or(self.focus).or(self.anchor)
    }

    pub(crate) fn selected_text(&self) -> Option<String> {
        let selection = self.selection()?;
        let (start, end) = selection.ordered();
        let first = self.blocks.get(start.block)?;
        let last = self.blocks.get(end.block)?;
        if self.blocks.len() <= end.block {
            return None;
        }
        let start_offset = start.offset.min(first.text.chars().count());
        let end_offset = end.offset.min(last.text.chars().count());
        if start.block == end.block {
            if start_offset >= end_offset {
                return None;
            }
            let text = slice_chars(&first.text, start_offset, end_offset);
            return (!text.is_empty()).then_some(text);
        }
        let mut out = String::new();
        for (index, block) in self
            .blocks
            .iter()
            .enumerate()
            .take(end.block + 1)
            .skip(start.block)
        {
            if index > start.block {
                out.push('\n');
            }
            let total = block.text.chars().count();
            let (lo, hi) = if index == start.block {
                (start_offset.min(total), total)
            } else if index == end.block {
                (0, end_offset.min(total))
            } else {
                (0, total)
            };
            out.push_str(&slice_chars(&block.text, lo, hi));
        }
        (!out.is_empty()).then_some(out)
    }

    pub(crate) fn process_input(&mut self, ctx: &Context, selectable: bool) {
        if !selectable {
            self.clear();
            return;
        }
        if self.blocks.is_empty() {
            return;
        }
        let events = ctx.input(|input| input.events.clone());
        let time = ctx.input(|input| input.time);
        let wants_keyboard = ctx.egui_wants_keyboard_input();
        let widget_focused = ctx.memory(|memory| memory.focused().is_some());
        let mut copied = None;
        for event in events {
            match event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers,
                } => {
                    self.pointer_down = pressed;
                    if pressed {
                        if let Some(position) = self.position_at(pos, true) {
                            if modifiers.shift && self.anchor.is_some() {
                                self.focus = Some(position);
                                self.ip = Some(position);
                                self.dragging = true;
                            } else {
                                let streak = self.click_streak(time, pos);
                                match streak {
                                    2 => {
                                        let (start, end) = self
                                            .word_range(position)
                                            .unwrap_or((position, position));
                                        self.anchor = Some(start);
                                        self.focus = Some(end);
                                        self.ip = Some(end);
                                        self.dragging = true;
                                    }
                                    3 => {
                                        let (start, end) = self
                                            .line_range(position)
                                            .unwrap_or((position, position));
                                        self.anchor = Some(start);
                                        self.focus = Some(end);
                                        self.ip = Some(end);
                                        self.dragging = true;
                                    }
                                    _ => {
                                        self.anchor = Some(position);
                                        self.focus = Some(position);
                                        self.ip = Some(position);
                                        self.dragging = true;
                                    }
                                }
                            }
                        }
                    } else {
                        if self.dragging {
                            self.last_click_time = time;
                            self.last_click_pos = Some(pos);
                        }
                        self.dragging = false;
                    }
                }
                Event::PointerMoved(pos) => {
                    if self.dragging && self.pointer_down {
                        if let Some(position) = self.position_at(pos, false) {
                            self.focus = Some(position);
                            self.ip = Some(position);
                        }
                    }
                }
                Event::Copy => {
                    if !wants_keyboard {
                        copied = self.selected_text();
                    }
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if wants_keyboard || widget_focused {
                        continue;
                    }
                    match key {
                        Key::Escape => self.clear(),
                        Key::C if modifiers.command || modifiers.ctrl => {
                            copied = self.selected_text();
                        }
                        Key::A if modifiers.command || modifiers.ctrl => self.select_all(),
                        Key::ArrowLeft
                        | Key::ArrowRight
                        | Key::ArrowUp
                        | Key::ArrowDown
                        | Key::Home
                        | Key::End => self.handle_navigation(key, modifiers),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        if let Some(text) = copied {
            ctx.copy_text(text);
        }
    }

    fn click_streak(&mut self, time: f64, pos: Pos2) -> u32 {
        let is_repeat = self
            .last_click_pos
            .is_some_and(|last| last.distance(pos) <= 6.0 && time - self.last_click_time <= 0.3);
        if is_repeat {
            self.click_streak = (self.click_streak + 1).min(3);
        } else {
            self.click_streak = 1;
        }
        self.last_click_time = time;
        self.last_click_pos = Some(pos);
        self.click_streak
    }

    fn position_at(&self, pos: Pos2, require_inside: bool) -> Option<TextPosition> {
        if self.blocks.is_empty() {
            return None;
        }
        let index = if let Some((index, _)) = self
            .blocks
            .iter()
            .enumerate()
            .find(|(_, block)| block.rect.expand(2.0).contains(pos))
        {
            index
        } else if require_inside {
            return None;
        } else {
            self.blocks
                .iter()
                .enumerate()
                .min_by(|(_, left), (_, right)| {
                    let distance = |block: &Block| {
                        if pos.y < block.rect.top() {
                            block.rect.top() - pos.y
                        } else if pos.y > block.rect.bottom() {
                            pos.y - block.rect.bottom()
                        } else {
                            0.0
                        }
                    };
                    distance(left).total_cmp(&distance(right))
                })
                .map(|(index, _)| index)?
        };
        let block = &self.blocks[index];
        let local = Vec2::new(pos.x - block.pos.x, pos.y - block.pos.y);
        let cursor = block.galley.cursor_from_pos(local);
        let char_count = block.text.chars().count();
        Some(TextPosition {
            block: index,
            offset: cursor.index.0.min(char_count),
        })
    }

    fn word_range(&self, position: TextPosition) -> Option<(TextPosition, TextPosition)> {
        let block = self.blocks.get(position.block)?;
        let chars: Vec<char> = block.text.chars().collect();
        if chars.is_empty() {
            return Some((position, position));
        }
        let is_word = |ch: char| ch.is_alphanumeric() || ch == '_';
        let mut start = position.offset.min(chars.len());
        if start >= chars.len() || !is_word(chars[start]) {
            if start > 0 && is_word(chars[start - 1]) {
                start -= 1;
            } else if start < chars.len() {
                return Some((
                    TextPosition {
                        block: position.block,
                        offset: start,
                    },
                    TextPosition {
                        block: position.block,
                        offset: start + 1,
                    },
                ));
            } else {
                return Some((position, position));
            }
        }
        while start > 0 && is_word(chars[start - 1]) {
            start -= 1;
        }
        let mut end = position.offset.min(chars.len());
        if end <= start {
            end = start;
        }
        while end < chars.len() && is_word(chars[end]) {
            end += 1;
        }
        Some((
            TextPosition {
                block: position.block,
                offset: start,
            },
            TextPosition {
                block: position.block,
                offset: end,
            },
        ))
    }

    fn line_range(&self, position: TextPosition) -> Option<(TextPosition, TextPosition)> {
        let block = self.blocks.get(position.block)?;
        let char_count = block.text.chars().count();
        let cursor = CCursor::new(position.offset.min(char_count));
        let start = block
            .galley
            .cursor_begin_of_row(&cursor)
            .index
            .0
            .min(char_count);
        let end = block
            .galley
            .cursor_end_of_row(&cursor)
            .index
            .0
            .min(char_count);
        Some((
            TextPosition {
                block: position.block,
                offset: start,
            },
            TextPosition {
                block: position.block,
                offset: end.max(start),
            },
        ))
    }

    fn select_all(&mut self) {
        let Some(last) = self.blocks.last() else {
            return;
        };
        let anchor = TextPosition {
            block: 0,
            offset: 0,
        };
        let focus = TextPosition {
            block: self.blocks.len() - 1,
            offset: last.text.chars().count(),
        };
        self.anchor = Some(anchor);
        self.focus = Some(focus);
        self.ip = Some(focus);
        self.dragging = false;
    }

    fn handle_navigation(&mut self, key: Key, modifiers: Modifiers) {
        let Some(current) = self.focus.or(self.anchor) else {
            return;
        };
        let Some(next) = self.move_position(current, key, modifiers) else {
            return;
        };
        if modifiers.shift {
            if self.anchor.is_none() {
                self.anchor = Some(current);
            }
            self.focus = Some(next);
        } else {
            self.anchor = Some(next);
            self.focus = Some(next);
        }
        self.ip = Some(next);
    }

    fn move_position(
        &self,
        position: TextPosition,
        key: Key,
        modifiers: Modifiers,
    ) -> Option<TextPosition> {
        let block = self.blocks.get(position.block)?;
        let text_len = block.text.chars().count();
        let offset = position.offset.min(text_len);
        let word_modifier = modifiers.command || modifiers.ctrl || modifiers.alt;
        let target = match key {
            Key::ArrowLeft => {
                if word_modifier {
                    Some(TextPosition {
                        block: position.block,
                        offset: previous_word_boundary(&block.text, offset),
                    })
                } else if offset > 0 {
                    Some(TextPosition {
                        block: position.block,
                        offset: offset - 1,
                    })
                } else if position.block > 0 {
                    let previous = &self.blocks[position.block - 1];
                    Some(TextPosition {
                        block: position.block - 1,
                        offset: previous.text.chars().count(),
                    })
                } else {
                    Some(TextPosition {
                        block: position.block,
                        offset: 0,
                    })
                }
            }
            Key::ArrowRight => {
                if word_modifier {
                    Some(TextPosition {
                        block: position.block,
                        offset: next_word_boundary(&block.text, offset),
                    })
                } else if offset < text_len {
                    Some(TextPosition {
                        block: position.block,
                        offset: offset + 1,
                    })
                } else if position.block + 1 < self.blocks.len() {
                    Some(TextPosition {
                        block: position.block + 1,
                        offset: 0,
                    })
                } else {
                    Some(TextPosition {
                        block: position.block,
                        offset: text_len,
                    })
                }
            }
            Key::Home => {
                let offset = if word_modifier {
                    0
                } else {
                    block
                        .galley
                        .cursor_begin_of_row(&CCursor::new(offset))
                        .index
                        .0
                        .min(text_len)
                };
                Some(TextPosition {
                    block: position.block,
                    offset,
                })
            }
            Key::End => {
                let offset = if word_modifier {
                    text_len
                } else {
                    block
                        .galley
                        .cursor_end_of_row(&CCursor::new(offset))
                        .index
                        .0
                        .min(text_len)
                };
                Some(TextPosition {
                    block: position.block,
                    offset,
                })
            }
            Key::ArrowUp => {
                let (cursor, h_pos) = block.galley.cursor_up_one_row(&CCursor::new(offset), None);
                if h_pos.is_some() {
                    Some(TextPosition {
                        block: position.block,
                        offset: cursor.index.0.min(text_len),
                    })
                } else if position.block > 0 {
                    let previous = &self.blocks[position.block - 1];
                    Some(TextPosition {
                        block: position.block - 1,
                        offset: previous.text.chars().count(),
                    })
                } else {
                    Some(TextPosition {
                        block: position.block,
                        offset: 0,
                    })
                }
            }
            Key::ArrowDown => {
                let (cursor, h_pos) = block
                    .galley
                    .cursor_down_one_row(&CCursor::new(offset), None);
                if h_pos.is_some() {
                    Some(TextPosition {
                        block: position.block,
                        offset: cursor.index.0.min(text_len),
                    })
                } else if position.block + 1 < self.blocks.len() {
                    Some(TextPosition {
                        block: position.block + 1,
                        offset: 0,
                    })
                } else {
                    Some(TextPosition {
                        block: position.block,
                        offset: text_len,
                    })
                }
            }
            _ => None,
        }?;
        Some(target)
    }
}

fn slice_chars(text: &str, start: usize, end: usize) -> String {
    if start >= end {
        return String::new();
    }
    text.chars().skip(start).take(end - start).collect()
}

fn previous_word_boundary(text: &str, offset: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let mut index = offset.min(chars.len());
    while index > 0 && chars[index - 1].is_whitespace() {
        index -= 1;
    }
    while index > 0 && !chars[index - 1].is_whitespace() {
        index -= 1;
    }
    index
}

fn next_word_boundary(text: &str, offset: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let mut index = offset.min(chars.len());
    while index < chars.len() && !chars[index].is_whitespace() {
        index += 1;
    }
    while index < chars.len() && chars[index].is_whitespace() {
        index += 1;
    }
    index
}

/// Lay out, register and paint one selectable Markdown text block.
pub(crate) fn show_selectable_label(
    ui: &mut Ui,
    job: egui::text::LayoutJob,
    wrap_mode: TextWrapMode,
    view: &SelectionView,
    blocks: &mut Vec<Block>,
    backgrounds: &[crate::inline_bg::TextBackground],
) -> Response {
    let (galley_pos, galley, response) = Label::new(job)
        .selectable(false)
        .wrap_mode(wrap_mode)
        .layout_in_ui(ui);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, enabled, galley.text()));
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Text);
    }
    let text = galley.text().to_owned();
    let char_count = text.chars().count();
    let rect = Rect::from_min_size(galley_pos, galley.size());
    let block_index = blocks.len();
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals().clone();
        let painter = ui.painter().clone();
        if let Some((start, end)) = local_selection(view, block_index, char_count) {
            paint_selection(
                &painter,
                &galley,
                galley_pos,
                start,
                end,
                visuals.selection.bg_fill,
            );
        } else if is_collapsed(view) {
            if let Some(ip) = view.ip {
                if ip.block == block_index && ip.offset <= char_count {
                    paint_caret(
                        &painter,
                        &galley,
                        galley_pos,
                        ip.offset,
                        visuals.selection.stroke.color,
                    );
                }
            }
        }
        crate::inline_bg::paint_text_backgrounds(ui, galley_pos, &galley, backgrounds);
        painter.galley(galley_pos, galley.clone(), ui.visuals().text_color());
    }
    blocks.push(Block {
        text,
        galley,
        pos: galley_pos,
        rect,
    });
    response
}

fn is_collapsed(view: &SelectionView) -> bool {
    match (view.anchor, view.focus) {
        (Some(anchor), Some(focus)) => anchor == focus,
        _ => true,
    }
}

fn local_selection(
    view: &SelectionView,
    block_index: usize,
    char_count: usize,
) -> Option<(usize, usize)> {
    let (anchor, focus) = (view.anchor?, view.focus?);
    if anchor == focus {
        return None;
    }
    let (start, end) = if anchor <= focus {
        (anchor, focus)
    } else {
        (focus, anchor)
    };
    if block_index < start.block || block_index > end.block {
        return None;
    }
    let lo = if block_index == start.block {
        start.offset.min(char_count)
    } else {
        0
    };
    let hi = if block_index == end.block {
        end.offset.min(char_count)
    } else {
        char_count
    };
    (lo < hi).then_some((lo, hi))
}

fn paint_selection(
    painter: &egui::Painter,
    galley: &Arc<Galley>,
    origin: Pos2,
    start: usize,
    end: usize,
    color: Color32,
) {
    let mut row_start = 0usize;
    for placed in &galley.rows {
        let row_len = placed.char_count_including_newline().0;
        let row_end = row_start + row_len;
        if end <= row_start {
            break;
        }
        if end > row_start && start < row_end {
            let visible_end = row_start + placed.row.glyphs.len();
            let vis_start = start.max(row_start).min(visible_end);
            let vis_end = end.min(visible_end);
            if vis_start < vis_end {
                let x1 = galley.pos_from_cursor(CCursor::new(vis_start)).center().x;
                let x2 = galley.pos_from_cursor(CCursor::new(vis_end)).center().x;
                let left = origin.x + x1.min(x2);
                let right = origin.x + x1.max(x2).max(x1 + 1.0);
                let rect = Rect::from_min_max(
                    Pos2::new(left, origin.y + placed.min_y()),
                    Pos2::new(right, origin.y + placed.max_y()),
                );
                painter.rect_filled(rect, 0.0, color);
            }
            if end > visible_end && row_len > placed.row.glyphs.len() {
                let x = galley.pos_from_cursor(CCursor::new(visible_end)).center().x;
                let width = placed.row.size.y * 0.5;
                let rect = Rect::from_min_size(
                    Pos2::new(origin.x + x, origin.y + placed.min_y()),
                    Vec2::new(width, placed.row.size.y),
                );
                painter.rect_filled(rect, 0.0, color);
            }
        }
        row_start = row_end;
    }
}

fn paint_caret(
    painter: &egui::Painter,
    galley: &Galley,
    origin: Pos2,
    offset: usize,
    color: Color32,
) {
    let cursor = galley
        .pos_from_cursor(CCursor::new(offset))
        .translate(origin.to_vec2());
    let width = 1.5;
    let rect = Rect::from_min_max(
        Pos2::new(cursor.center().x - width / 2.0, cursor.top()),
        Pos2::new(cursor.center().x + width / 2.0, cursor.bottom()),
    );
    painter.rect_filled(rect, 0.0, color);
}
