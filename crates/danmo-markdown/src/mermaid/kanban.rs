//! Mermaid kanban board parsing and rendering.

use std::collections::HashMap;

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{link_interaction, DiagramDirectives, NodeStyle};

#[derive(Clone, Debug, PartialEq)]
struct Card {
    id: String,
    label: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Column {
    id: String,
    title: String,
    cards: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq)]
struct Kanban {
    columns: Vec<Column>,
    links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

const MAX_COLUMNS: usize = 8;
const MAX_CARDS: usize = 64;
const CARD_GAP: f32 = 8.0;
const COLUMN_GAP: f32 = 14.0;
const COLUMN_PADDING: f32 = 10.0;

pub(crate) fn is_kanban(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| {
            line.split_whitespace()
                .next()
                .is_some_and(|first| first.eq_ignore_ascii_case("kanban"))
        })
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let board = parse(source)?;
    paint(ui, theme, &board);
    Some("kanban · 看板布局")
}

fn trim_quotes(text: &str) -> &str {
    let bytes = text.as_bytes();
    if bytes.len() >= 2 {
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return &text[1..text.len() - 1];
        }
    }
    text
}

fn parse_node(content: &str) -> Option<(String, String, Option<String>)> {
    let mut core = content.trim();
    if let Some(position) = core.find("@{") {
        if core.trim_end().ends_with('}') {
            core = core[..position].trim_end();
        }
    }
    let (core, class_name) = if let Some((left, right)) = core.rsplit_once(":::") {
        let class_name = right.trim();
        if class_name.is_empty()
            || class_name.contains(char::is_whitespace)
            || left.trim().is_empty()
        {
            return None;
        }
        (left.trim(), Some(class_name.to_owned()))
    } else {
        (core, None)
    };
    if core.is_empty() {
        return None;
    }
    let (id, label) = {
        let first = core.chars().next()?;
        if matches!(first, '[' | '(' | '{') {
            let close = match first {
                '[' => ']',
                '(' => ')',
                _ => '}',
            };
            let rest = &core[first.len_utf8()..];
            let end = rest.rfind(close)?;
            if !rest[end + close.len_utf8()..].trim().is_empty() {
                return None;
            }
            let label = trim_quotes(rest[..end].trim());
            if label.is_empty() {
                return None;
            }
            (label.to_owned(), label.to_owned())
        } else {
            let open = core.find(['[', '(', '{']);
            if let Some(position) = open {
                let open_char = core[position..].chars().next()?;
                let close = match open_char {
                    '[' => ']',
                    '(' => ')',
                    _ => '}',
                };
                let end = core.rfind(close)?;
                if end <= position || !core[end + close.len_utf8()..].trim().is_empty() {
                    return None;
                }
                let id = trim_quotes(core[..position].trim());
                let label = trim_quotes(core[position + open_char.len_utf8()..end].trim());
                if id.is_empty() || label.is_empty() {
                    return None;
                }
                (id.to_owned(), label.to_owned())
            } else {
                let label = trim_quotes(core);
                if label.is_empty() {
                    return None;
                }
                (label.to_owned(), label.to_owned())
            }
        }
    };
    Some((id, label, class_name))
}

fn parse(source: &str) -> Option<Kanban> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    if !header.eq_ignore_ascii_case("kanban") {
        return None;
    }
    let mut directives = DiagramDirectives::default();
    let mut inline_classes: Vec<(String, String)> = Vec::new();
    let mut columns: Vec<Column> = Vec::new();
    let mut column_indent: Option<usize> = None;
    let mut total_cards = 0usize;
    for raw in source
        .lines()
        .map(|line| line.trim_end())
        .filter(|line| !line.trim().is_empty() && !line.trim().starts_with("%%"))
        .skip(1)
    {
        let line = raw.trim();
        match directives.intercept(line) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(()) => return None,
        }
        let indent: usize = raw
            .chars()
            .take_while(|ch| *ch == ' ' || *ch == '\t')
            .map(|ch| if ch == '\t' { 4 } else { 1 })
            .sum();
        let (id, label, class_name) = parse_node(line)?;
        if let Some(class_name) = class_name {
            inline_classes.push((id.clone(), class_name));
        }
        let base_indent = *column_indent.get_or_insert(indent);
        if indent <= base_indent {
            if columns.len() >= MAX_COLUMNS {
                return None;
            }
            columns.push(Column {
                id,
                title: label,
                cards: Vec::new(),
            });
        } else {
            let column = columns.last_mut()?;
            if total_cards >= MAX_CARDS || column.cards.len() >= 16 {
                return None;
            }
            column.cards.push(Card { id, label });
            total_cards += 1;
        }
    }
    if columns.is_empty() {
        return None;
    }
    let mut known: Vec<String> = Vec::new();
    for column in &columns {
        known.push(column.id.clone());
        for card in &column.cards {
            known.push(card.id.clone());
        }
    }
    let (links, styles) = directives.resolve_with_classes(&known, &inline_classes)?;
    Some(Kanban {
        columns,
        links,
        styles,
    })
}

fn paint(ui: &mut Ui, theme: &Theme, board: &Kanban) {
    let card_font = theme.font_id(TextRole::Caption);
    let title_font = theme.font_id(TextRole::Nav);
    let available = ui.available_width().max(280.0);
    let ideal_width =
        ((available - 16.0 - COLUMN_GAP * (board.columns.len().saturating_sub(1) as f32))
            / board.columns.len().max(1) as f32)
            .clamp(150.0, 220.0);
    let column_width = ideal_width.max(150.0);
    let text_width = column_width - COLUMN_PADDING * 2.0;

    let painter = ui.painter();
    let header_galleys: Vec<_> = board
        .columns
        .iter()
        .map(|column| {
            let color = board
                .styles
                .get(&column.id)
                .and_then(|style| style.color)
                .unwrap_or(theme.palette.label_primary);
            painter.layout(column.title.clone(), title_font.clone(), color, text_width)
        })
        .collect();
    let card_galleys: Vec<Vec<_>> = board
        .columns
        .iter()
        .map(|column| {
            column
                .cards
                .iter()
                .map(|card| {
                    let color = board
                        .styles
                        .get(&card.id)
                        .and_then(|style| style.color)
                        .unwrap_or(theme.palette.label_secondary);
                    painter.layout(
                        card.label.clone(),
                        card_font.clone(),
                        color,
                        text_width - 8.0,
                    )
                })
                .collect()
        })
        .collect();

    let column_height: f32 = board
        .columns
        .iter()
        .enumerate()
        .map(|(column_index, column)| {
            let header_height = header_galleys[column_index].size().y + 18.0;
            let cards_height: f32 = card_galleys[column_index]
                .iter()
                .map(|galley| galley.size().y + 16.0)
                .sum::<f32>()
                + CARD_GAP * column.cards.len().saturating_sub(1) as f32;
            header_height + 8.0 + cards_height + COLUMN_PADDING
        })
        .fold(90.0_f32, f32::max);
    let total_width = COLUMN_PADDING * 2.0
        + column_width * board.columns.len() as f32
        + COLUMN_GAP * board.columns.len().saturating_sub(1) as f32;
    let total_height = column_height.max(90.0) + 8.0;

    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-kanban-board")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(total_width, total_height), Sense::hover());
            let origin = rect.min + Vec2::new(COLUMN_PADDING, 4.0);
            let painter = ui.painter();
            for (column_index, column) in board.columns.iter().enumerate() {
                let x = origin.x + column_index as f32 * (column_width + COLUMN_GAP);
                let column_rect = Rect::from_min_size(
                    Pos2::new(x, origin.y),
                    Vec2::new(column_width, total_height - 8.0),
                );
                let column_style = board.styles.get(&column.id);
                let column_highlighted = board.links.get(&column.id).is_some_and(|url| {
                    link_interaction(
                        ui,
                        column_rect,
                        ("kanban-column", column_index),
                        url,
                        &column.title,
                    )
                });
                let column_fill = column_style
                    .and_then(|style| style.fill)
                    .unwrap_or(theme.palette.surface_inset);
                let column_stroke = if column_highlighted {
                    theme.palette.accent
                } else {
                    column_style
                        .and_then(|style| style.stroke)
                        .unwrap_or(theme.palette.border_subtle)
                };
                let column_stroke_width = column_style
                    .and_then(|style| style.stroke_width)
                    .unwrap_or(1.0)
                    .clamp(0.5, 5.0);
                painter.rect_filled(
                    column_rect,
                    CornerRadius::same(theme.radius.control),
                    column_fill,
                );
                painter.rect_stroke(
                    column_rect,
                    CornerRadius::same(theme.radius.control),
                    Stroke::new(column_stroke_width, column_stroke),
                    egui::StrokeKind::Inside,
                );
                let header = &header_galleys[column_index];
                let header_color = column_style
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_primary);
                painter.galley(
                    Pos2::new(x + COLUMN_PADDING, origin.y + 9.0),
                    header.clone(),
                    header_color,
                );
                let header_bottom = origin.y + header.size().y + 18.0;
                painter.line_segment(
                    [
                        Pos2::new(x + COLUMN_PADDING, header_bottom),
                        Pos2::new(x + column_width - COLUMN_PADDING, header_bottom),
                    ],
                    Stroke::new(1.0, theme.palette.border_hairline),
                );
                let mut y = header_bottom + 8.0;
                for (card_index, card) in column.cards.iter().enumerate() {
                    let galley = &card_galleys[column_index][card_index];
                    let card_height = galley.size().y + 16.0;
                    let card_rect = Rect::from_min_size(
                        Pos2::new(x + COLUMN_PADDING, y),
                        Vec2::new(column_width - COLUMN_PADDING * 2.0, card_height),
                    );
                    let card_style = board.styles.get(&card.id);
                    let card_highlighted = board.links.get(&card.id).is_some_and(|url| {
                        link_interaction(
                            ui,
                            card_rect,
                            ("kanban-card", column_index, card_index),
                            url,
                            &card.label,
                        )
                    });
                    let card_fill = if card_highlighted {
                        theme.palette.accent_tint
                    } else {
                        card_style
                            .and_then(|style| style.fill)
                            .unwrap_or(theme.palette.bg_base)
                    };
                    let card_stroke = if card_highlighted {
                        theme.palette.accent
                    } else {
                        card_style
                            .and_then(|style| style.stroke)
                            .unwrap_or(theme.palette.border_hairline)
                    };
                    let card_stroke_width = card_style
                        .and_then(|style| style.stroke_width)
                        .unwrap_or(1.0)
                        .clamp(0.5, 5.0);
                    painter.rect_filled(
                        card_rect,
                        CornerRadius::same(theme.radius.button.min(6)),
                        card_fill,
                    );
                    painter.rect_stroke(
                        card_rect,
                        CornerRadius::same(theme.radius.button.min(6)),
                        Stroke::new(card_stroke_width, card_stroke),
                        egui::StrokeKind::Inside,
                    );
                    let card_color = card_style
                        .and_then(|style| style.color)
                        .unwrap_or(theme.palette.label_secondary);
                    painter.galley(
                        Pos2::new(card_rect.left() + 8.0, card_rect.top() + 8.0),
                        galley.clone(),
                        card_color,
                    );
                    y += card_height + CARD_GAP;
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_columns_cards_and_plain_labels() {
        let board = parse(
            "kanban
  todo[Todo]
    task1[Design]
    [Write docs]
  done[Done]
    task3[Ship]",
        )
        .expect("parse kanban");
        assert_eq!(board.columns.len(), 2);
        assert_eq!(board.columns[0].id, "todo");
        assert_eq!(board.columns[0].title, "Todo");
        assert_eq!(board.columns[0].cards.len(), 2);
        assert_eq!(board.columns[0].cards[0].id, "task1");
        assert_eq!(board.columns[0].cards[0].label, "Design");
        assert_eq!(board.columns[0].cards[1].id, "Write docs");
        assert_eq!(board.columns[1].cards[0].label, "Ship");
    }

    #[test]
    fn parses_unindented_columns_and_metadata() {
        let board = parse(
            "kanban
  Todo
    [Task A]@{ assigned: 'alice', priority: 'High' }
  Doing
    t2[Task B]",
        )
        .expect("parse");
        assert_eq!(board.columns.len(), 2);
        assert_eq!(board.columns[0].cards[0].label, "Task A");
        assert_eq!(board.columns[1].cards[0].label, "Task B");
    }

    #[test]
    fn parses_links_and_styles_including_inline_class() {
        let board = parse(
            r#"kanban
  todo[Todo]
    task1[Design]:::hot
  done[Done]
    task2[Ship]
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  style done stroke-width:2px
  click task1 "https://example.com/design"
  click todo "https://example.com/todo""#,
        )
        .expect("parse directives");
        assert_eq!(
            board.links.get("task1").map(String::as_str),
            Some("https://example.com/design")
        );
        assert_eq!(
            board.links.get("todo").map(String::as_str),
            Some("https://example.com/todo")
        );
        assert!(board
            .styles
            .get("task1")
            .and_then(|style| style.fill)
            .is_some());
        assert_eq!(
            board
                .styles
                .get("done")
                .and_then(|style| style.stroke_width),
            Some(2.0)
        );
    }

    #[test]
    fn rejects_invalid_kanban_input() {
        assert!(!is_kanban(
            r#"flowchart LR
 A-->B"#
        ));
        assert!(is_kanban(
            r#"%% note
kanban
  todo[Todo]"#
        ));
        assert!(parse("kanban").is_none());
        assert!(parse("kanban title").is_none());
        assert!(parse(
            r#"kanban
  todo[Todo]
    task1[Broken"#
        )
        .is_none());
        assert!(parse(
            r#"kanban
  todo[Todo]
    task1[Design]
  click missing "https://example.com""#
        )
        .is_none());
        assert!(parse(
            r#"kanban
  todo[Todo]
    task1[Design]:::unknown
  classDef hot fill:#f8e1e1"#
        )
        .is_none());
    }
}
