//! Mermaid packet-beta bit-field diagram parsing and rendering.

use std::collections::HashMap;

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{link_interaction, DiagramDirectives, NodeStyle};

#[derive(Clone, Debug, PartialEq)]
struct Field {
    start: u32,
    end: u32,
    label: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Packet {
    title: Option<String>,
    fields: Vec<Field>,
    links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

const MAX_FIELDS: usize = 32;
const MAX_BITS: u32 = 4096;
const ROW_GAP: f32 = 10.0;
const FIELD_GAP: f32 = 6.0;

pub(crate) fn is_packet(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| {
            line.split_whitespace().next().is_some_and(|first| {
                first.eq_ignore_ascii_case("packet-beta") || first.eq_ignore_ascii_case("packet")
            })
        })
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let packet = parse(source)?;
    paint(ui, theme, &packet);
    Some("packet · 报文布局")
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

fn parse_range(text: &str) -> Option<(u32, u32)> {
    let text = text.trim();
    let (start, end) = if let Some((start, end)) = text.split_once('-') {
        (
            start.trim().parse::<u32>().ok()?,
            end.trim().parse::<u32>().ok()?,
        )
    } else {
        let start = text.parse::<u32>().ok()?;
        (start, start)
    };
    if end < start || end >= MAX_BITS {
        return None;
    }
    Some((start, end))
}

fn parse(source: &str) -> Option<Packet> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    let first = header.split_whitespace().next()?;
    if !first.eq_ignore_ascii_case("packet-beta") && !first.eq_ignore_ascii_case("packet") {
        return None;
    }
    let rest = header[first.len()..].trim();
    let mut title = None;
    if !rest.is_empty() {
        let rest = rest.strip_prefix("title ")?.trim();
        if rest.is_empty() {
            return None;
        }
        title = Some(trim_quotes(rest).to_owned());
    }
    let mut directives = DiagramDirectives::default();
    let mut inline_classes: Vec<(String, String)> = Vec::new();
    let mut fields: Vec<Field> = Vec::new();
    let mut expected_start = 0u32;
    for line in lines {
        match directives.intercept(line) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(()) => return None,
        }
        if let Some(rest) = line.strip_prefix("title ") {
            let rest = rest.trim();
            if rest.is_empty() {
                return None;
            }
            title = Some(trim_quotes(rest).to_owned());
            continue;
        }
        if fields.len() >= MAX_FIELDS {
            return None;
        }
        let (range, raw_label) = line.split_once(':')?;
        let (start, end) = parse_range(range)?;
        if start != expected_start {
            return None;
        }
        let raw_label = raw_label.trim();
        let (label_text, class_name) = if let Some((left, right)) = raw_label.rsplit_once(":::") {
            let right = right.trim();
            if right.is_empty() || right.contains(char::is_whitespace) {
                return None;
            }
            (left.trim(), Some(right.to_owned()))
        } else {
            (raw_label, None)
        };
        let label = trim_quotes(label_text);
        if label.is_empty() {
            return None;
        }
        if let Some(class_name) = class_name {
            inline_classes.push((label.to_owned(), class_name));
        }
        fields.push(Field {
            start,
            end,
            label: label.to_owned(),
        });
        expected_start = end + 1;
    }
    if fields.is_empty() {
        return None;
    }
    let known: Vec<String> = fields.iter().map(|field| field.label.clone()).collect();
    let (links, styles) = directives.resolve_with_classes(&known, &inline_classes)?;
    Some(Packet {
        title,
        fields,
        links,
        styles,
    })
}

fn paint(ui: &mut Ui, theme: &Theme, packet: &Packet) {
    let title_galley = packet.title.as_ref().map(|title| {
        ui.painter().layout_no_wrap(
            title.clone(),
            theme.font_id(TextRole::Nav),
            theme.palette.label_primary,
        )
    });
    let title_height = title_galley
        .as_ref()
        .map_or(0.0, |galley| galley.size().y + 8.0);
    let font = theme.small_font();
    let total_bits = packet
        .fields
        .iter()
        .map(|field| field.end - field.start + 1)
        .sum::<u32>()
        .max(1) as f32;
    let available = ui.available_width().clamp(300.0, 620.0);
    let field_widths: Vec<f32> = packet
        .fields
        .iter()
        .map(|field| {
            let bits = (field.end - field.start + 1) as f32;
            let label_width = ui
                .painter()
                .layout_no_wrap(
                    field.label.clone(),
                    font.clone(),
                    theme.palette.label_primary,
                )
                .size()
                .x;
            ((bits / total_bits) * available)
                .max(label_width + 24.0)
                .clamp(72.0, 260.0)
        })
        .collect();
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut current_width = 0.0;
    for (index, width) in field_widths.iter().enumerate() {
        let needed = if current.is_empty() {
            *width
        } else {
            current_width + FIELD_GAP + width
        };
        if !current.is_empty() && needed > available {
            rows.push(std::mem::take(&mut current));
            current_width = 0.0;
        }
        current.push(index);
        current_width = if current.len() == 1 {
            *width
        } else {
            current_width + FIELD_GAP + width
        };
    }
    if !current.is_empty() {
        rows.push(current);
    }
    let row_widths: Vec<f32> = rows
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .map(|(index, field)| {
                    field_widths[*field] + if index == 0 { 0.0 } else { FIELD_GAP }
                })
                .sum()
        })
        .collect();
    let max_row_width = row_widths.iter().copied().fold(0.0_f32, f32::max);
    let field_height = 48.0;
    let total_height = 4.0
        + title_height
        + rows.len() as f32 * field_height
        + rows.len().saturating_sub(1) as f32 * ROW_GAP
        + 6.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(
            max_row_width.max(available.min(300.0)).max(220.0),
            total_height,
        ),
        Sense::hover(),
    );
    let origin = rect.min + Vec2::new(2.0, 2.0);
    let painter = ui.painter();
    let mut cursor_y = origin.y;
    if let Some(galley) = &title_galley {
        let x = origin.x + (rect.width() - galley.size().x) / 2.0;
        painter.galley(
            Pos2::new(x, cursor_y),
            galley.clone(),
            theme.palette.label_primary,
        );
        cursor_y += title_height;
    }
    for (row_index, row) in rows.iter().enumerate() {
        let mut x = origin.x;
        let y = cursor_y + row_index as f32 * (field_height + ROW_GAP);
        for field_index in row {
            let field = &packet.fields[*field_index];
            let width = field_widths[*field_index];
            let field_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(width, field_height));
            let style = packet.styles.get(&field.label);
            let highlighted = packet.links.get(&field.label).is_some_and(|url| {
                link_interaction(
                    ui,
                    field_rect,
                    ("packet-field", *field_index),
                    url,
                    &field.label,
                )
            });
            let fill = if highlighted {
                theme.palette.accent_tint
            } else {
                style
                    .and_then(|style| style.fill)
                    .unwrap_or(theme.palette.surface_inset)
            };
            let stroke_color = if highlighted {
                theme.palette.accent
            } else {
                style
                    .and_then(|style| style.stroke)
                    .unwrap_or(theme.palette.border_subtle)
            };
            let stroke_width = style
                .and_then(|style| style.stroke_width)
                .unwrap_or(1.0)
                .clamp(0.5, 5.0);
            painter.rect_filled(field_rect, CornerRadius::same(theme.radius.control), fill);
            painter.rect_stroke(
                field_rect,
                CornerRadius::same(theme.radius.control),
                Stroke::new(stroke_width, stroke_color),
                egui::StrokeKind::Inside,
            );
            let range = if field.start == field.end {
                field.start.to_string()
            } else {
                format!("{}-{}", field.start, field.end)
            };
            let range_galley =
                painter.layout_no_wrap(range, font.clone(), theme.palette.label_tertiary);
            let label_color = style
                .and_then(|style| style.color)
                .unwrap_or(theme.palette.label_primary);
            let label_galley =
                painter.layout_no_wrap(field.label.clone(), font.clone(), label_color);
            let content_width = range_galley.size().x + 8.0 + label_galley.size().x;
            let start_x = field_rect.left() + ((width - content_width) / 2.0).max(8.0);
            let center_y = field_rect.center().y;
            painter.galley(
                Pos2::new(start_x, center_y - range_galley.size().y / 2.0),
                range_galley.clone(),
                theme.palette.label_tertiary,
            );
            painter.galley(
                Pos2::new(
                    start_x + range_galley.size().x + 8.0,
                    center_y - label_galley.size().y / 2.0,
                ),
                label_galley,
                label_color,
            );
            x += width + FIELD_GAP;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_contiguous_fields_and_title() {
        let packet = parse(
            r#"packet-beta title "TCP Header"
  0-15: "Source Port"
  16-31: "Destination Port"
  32-63: "Sequence Number"
"#,
        )
        .expect("parse packet");
        assert_eq!(packet.title.as_deref(), Some("TCP Header"));
        assert_eq!(packet.fields.len(), 3);
        assert_eq!((packet.fields[0].start, packet.fields[0].end), (0, 15));
        assert_eq!(packet.fields[1].label, "Destination Port");
        assert_eq!(packet.fields[2].end, 63);
    }

    #[test]
    fn parses_single_bits_links_and_styles() {
        let packet = parse(
            r#"packet-beta
  0: "FIN":::hot
  1: "SYN"
  2-7: "Reserved"
  8-15: "Window"
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  style Window stroke-width:2px
  click SYN "https://example.com/syn"
"#,
        )
        .expect("parse directives");
        assert_eq!(packet.fields.len(), 4);
        assert_eq!(
            packet.links.get("SYN").map(String::as_str),
            Some("https://example.com/syn")
        );
        assert!(packet
            .styles
            .get("FIN")
            .and_then(|style| style.fill)
            .is_some());
        assert_eq!(
            packet
                .styles
                .get("Window")
                .and_then(|style| style.stroke_width),
            Some(2.0)
        );
    }

    #[test]
    fn rejects_invalid_packet_input() {
        assert!(!is_packet(
            "flowchart LR
 A-->B"
        ));
        assert!(is_packet(
            r#"%% note
packet-beta title "X"
  0-7: "A""#
        ));
        assert!(parse("packet-beta").is_none());
        assert!(parse(
            r#"packet-beta
  8-15: "Starts Late""#
        )
        .is_none());
        assert!(parse(
            r#"packet-beta
  15-0: "Broken""#
        )
        .is_none());
        assert!(parse(
            r#"packet-beta
  0-7: "A"
  8-15: "B"
  click Missing "https://example.com""#
        )
        .is_none());
        assert!(parse(
            r#"packet-beta
  0-7: "A"
  bogus line"#
        )
        .is_none());
    }
}
