//! Mermaid sequence diagram parsing and layout.

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoteSide {
    Left,
    Right,
    Over,
}

#[derive(Clone, Debug, PartialEq)]
enum Item {
    Message {
        from: usize,
        to: usize,
        label: String,
        dotted: bool,
        activate_to: bool,
        deactivate_from: bool,
        number: Option<usize>,
    },
    Note {
        side: NoteSide,
        from: usize,
        to: usize,
        text: String,
    },
    Block {
        label: String,
        divider: bool,
    },
    Activation {
        participant: usize,
        activate: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
struct Sequence {
    participants: Vec<String>,
    urls: Vec<Option<String>>,
    items: Vec<Item>,
}

const MAX_PARTICIPANTS: usize = 12;
const MAX_ITEMS: usize = 160;

/// Whether the first meaningful line is a Mermaid sequence diagram header.
pub(crate) fn is_sequence(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| line.eq_ignore_ascii_case("sequenceDiagram"))
}

/// Render a sequence diagram. Returns the layout caption when supported.
pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let sequence = parse(source)?;
    if sequence.participants.is_empty() {
        return None;
    }
    paint(ui, theme, &sequence);
    Some("sequence · 时序布局")
}

fn paint(ui: &mut Ui, theme: &Theme, sequence: &Sequence) {
    let name_font = theme.font_id(TextRole::Caption);
    let text_font = theme.small_font();
    let box_height = 34.0;
    let box_pad = 24.0;
    let box_gap = 72.0;

    let name_galleys: Vec<_> = sequence
        .participants
        .iter()
        .map(|label| {
            ui.painter().layout_no_wrap(
                label.clone(),
                name_font.clone(),
                theme.palette.label_primary,
            )
        })
        .collect();
    let widths: Vec<f32> = name_galleys
        .iter()
        .map(|galley| (galley.size().x + box_pad).clamp(88.0, 190.0))
        .collect();
    let mut boxes = Vec::with_capacity(widths.len());
    let mut cursor = 0.0;
    for width in &widths {
        boxes.push(Rect::from_min_size(
            Pos2::new(cursor, 0.0),
            Vec2::new(*width, box_height),
        ));
        cursor += *width + box_gap;
    }
    let lifelines: Vec<f32> = boxes.iter().map(|rect| rect.center().x).collect();
    let content_width = (boxes.last().map_or(0.0, |rect| rect.right())).max(160.0);

    let text_galleys: Vec<_> = sequence
        .items
        .iter()
        .map(|item| match item {
            Item::Message { label, number, .. } => {
                let text = match number {
                    Some(number) if label.is_empty() => format!("{number}."),
                    Some(number) => format!("{number}. {label}"),
                    None => label.clone(),
                };
                ui.painter()
                    .layout_no_wrap(text, text_font.clone(), theme.palette.label_secondary)
            }
            Item::Note { text, .. } => ui.painter().layout_no_wrap(
                text.clone(),
                text_font.clone(),
                theme.palette.label_primary,
            ),
            Item::Block { label, .. } => ui.painter().layout_no_wrap(
                label.clone(),
                name_font.clone(),
                theme.palette.label_secondary,
            ),
            Item::Activation { .. } => ui.painter().layout_no_wrap(
                String::new(),
                text_font.clone(),
                theme.palette.label_secondary,
            ),
        })
        .collect();

    let mut row_y = box_height + 18.0;
    let mut rows = Vec::with_capacity(sequence.items.len());
    for (item, galley) in sequence.items.iter().zip(&text_galleys) {
        let height = match item {
            Item::Message { from, to, .. } => {
                if from == to {
                    44.0
                } else {
                    38.0
                }
            }
            Item::Note { .. } => (galley.size().y + 18.0).max(28.0),
            Item::Block { .. } => 26.0,
            Item::Activation { .. } => 0.0,
        };
        rows.push((row_y, height));
        if !matches!(item, Item::Activation { .. }) {
            row_y += height + 10.0;
        }
    }
    let total_height = (row_y + 6.0).max(box_height + 40.0);
    let mut activation_bars: Vec<(usize, f32, f32, usize)> = Vec::new();
    let mut stacks: Vec<Vec<(f32, usize)>> = vec![Vec::new(); sequence.participants.len()];
    for (index, item) in sequence.items.iter().enumerate() {
        let row_top = rows[index].0;
        match item {
            Item::Message {
                from,
                to,
                activate_to,
                deactivate_from,
                ..
            } => {
                let line_y = row_top + 27.0;
                if *activate_to {
                    let depth = stacks[*to].len();
                    stacks[*to].push((line_y, depth));
                }
                if *deactivate_from {
                    if let Some((start, depth)) = stacks[*from].pop() {
                        activation_bars.push((*from, start, line_y, depth));
                    }
                }
            }
            Item::Activation {
                participant,
                activate,
            } => {
                if *activate {
                    let depth = stacks[*participant].len();
                    stacks[*participant].push((row_top, depth));
                } else if let Some((start, depth)) = stacks[*participant].pop() {
                    activation_bars.push((*participant, start, row_top, depth));
                }
            }
            _ => {}
        }
    }
    for (participant, stack) in stacks.iter_mut().enumerate() {
        for (start, depth) in stack.drain(..) {
            activation_bars.push((participant, start, total_height - 6.0, depth));
        }
    }
    let size = Vec2::new(content_width + 8.0, total_height + 8.0);

    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-sequence-diagram")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = rect.min + Vec2::splat(4.0);
            let painter = ui.painter();
            let translate = |rect_local: Rect| rect_local.translate(origin.to_vec2());
            let lifeline_top = origin.y + box_height;
            let lifeline_bottom = origin.y + total_height - 6.0;
            for x in &lifelines {
                let x = origin.x + *x;
                painter.line_segment(
                    [Pos2::new(x, lifeline_top), Pos2::new(x, lifeline_bottom)],
                    Stroke::new(1.0, theme.palette.border),
                );
            }

            for (participant, start, end, depth) in &activation_bars {
                let x = origin.x + lifelines[*participant] + *depth as f32 * 3.0;
                let bar = Rect::from_min_max(
                    Pos2::new(x - 4.0, origin.y + *start),
                    Pos2::new(x + 4.0, origin.y + end.max(start + 8.0)),
                );
                painter.rect_filled(
                    bar,
                    CornerRadius::same(theme.radius.xs),
                    theme.palette.accent_surface,
                );
                painter.rect_stroke(
                    bar,
                    CornerRadius::same(theme.radius.xs),
                    Stroke::new(1.0, theme.palette.accent),
                    egui::StrokeKind::Inside,
                );
            }

            for (index, rect_local) in boxes.iter().enumerate() {
                let rect = translate(*rect_local);
                let mut highlighted = false;
                if let Some(url) = sequence.urls.get(index).and_then(Option::as_ref) {
                    let id = ui.scope_id().with(("danmo-mermaid-sequence-link", index));
                    let response = ui
                        .interact(rect, id, Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    let shortcut = response.has_focus()
                        && ui.input(|input| {
                            input.key_pressed(egui::Key::Enter)
                                || input.key_pressed(egui::Key::Space)
                        });
                    if response.clicked() || shortcut {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url.clone()));
                    }
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Link,
                            true,
                            format!("{}（{}）", sequence.participants[index], url),
                        )
                    });
                    highlighted = response.hovered() || response.has_focus();
                }
                painter.rect_filled(
                    rect,
                    CornerRadius::same(theme.radius.control),
                    if highlighted {
                        theme.palette.accent_surface
                    } else {
                        theme.palette.surface_inset
                    },
                );
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(theme.radius.control),
                    Stroke::new(
                        if highlighted { 1.5 } else { 1.0 },
                        if highlighted {
                            theme.palette.accent
                        } else {
                            theme.palette.accent_border
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                let galley = &name_galleys[index];
                painter.galley(
                    Pos2::new(
                        rect.center().x - galley.size().x / 2.0,
                        rect.center().y - galley.size().y / 2.0,
                    ),
                    galley.clone(),
                    theme.palette.label_primary,
                );
            }

            for (index, item) in sequence.items.iter().enumerate() {
                let (y_local, height) = rows[index];
                let y = origin.y + y_local;
                let galley = &text_galleys[index];
                match item {
                    Item::Message {
                        from,
                        to,
                        label,
                        dotted,
                        ..
                    } => {
                        let x1 = origin.x + lifelines[*from];
                        let x2 = origin.x + lifelines[*to];
                        let stroke = Stroke::new(1.4, theme.palette.accent);
                        if from == to {
                            let top = y + 12.0;
                            let bottom = y + 30.0;
                            let loop_x = x1 + 26.0;
                            let points = [
                                Pos2::new(x1, top),
                                Pos2::new(loop_x, top),
                                Pos2::new(loop_x, bottom),
                                Pos2::new(x1, bottom),
                            ];
                            for pair in points.windows(2) {
                                if *dotted {
                                    dashed_line(painter, pair[0], pair[1], stroke);
                                } else {
                                    painter.line_segment([pair[0], pair[1]], stroke);
                                }
                            }
                            arrow_head(
                                painter,
                                points[3],
                                Vec2::new(-1.0, 0.0),
                                theme.palette.accent,
                            );
                            if !label.is_empty() {
                                painter.galley(
                                    Pos2::new(
                                        loop_x + 10.0,
                                        top + (bottom - top) / 2.0 - galley.size().y / 2.0,
                                    ),
                                    galley.clone(),
                                    theme.palette.label_secondary,
                                );
                            }
                        } else {
                            let line_y = y + 27.0;
                            let start = Pos2::new(x1, line_y);
                            let end = Pos2::new(x2, line_y);
                            if *dotted {
                                dashed_line(painter, start, end, stroke);
                            } else {
                                painter.line_segment([start, end], stroke);
                            }
                            let direction = (end - start).normalized();
                            arrow_head(painter, end, direction, theme.palette.accent);
                            if !label.is_empty() {
                                let mid = (x1 + x2) / 2.0;
                                painter.galley(
                                    Pos2::new(mid - galley.size().x / 2.0, y),
                                    galley.clone(),
                                    theme.palette.label_secondary,
                                );
                            }
                        }
                    }
                    Item::Note { side, from, to, .. } => {
                        let width = (galley.size().x + 16.0).max(56.0);
                        let box_height = galley.size().y + 12.0;
                        let left = match side {
                            NoteSide::Left => {
                                let right = origin.x + lifelines[*from] - 8.0;
                                (right - width).max(origin.x + 2.0)
                            }
                            NoteSide::Right => (origin.x + lifelines[*from] + 8.0)
                                .min(origin.x + content_width - width - 2.0)
                                .max(origin.x + 2.0),
                            NoteSide::Over => {
                                let a = origin.x + lifelines[*from];
                                let b = origin.x + lifelines[*to];
                                let span = (a - b).abs() + 16.0;
                                let box_width = width.max(span);
                                let center = (a + b) / 2.0;
                                let max_left = origin.x + content_width - box_width - 2.0;
                                (center - box_width / 2.0)
                                    .clamp(origin.x + 2.0, max_left.max(origin.x + 2.0))
                            }
                        };
                        let note_rect = Rect::from_min_size(
                            Pos2::new(left, y + (height - box_height) / 2.0),
                            Vec2::new(
                                if matches!(side, NoteSide::Over) {
                                    let a = origin.x + lifelines[*from];
                                    let b = origin.x + lifelines[*to];
                                    width.max((a - b).abs() + 16.0)
                                } else {
                                    width
                                },
                                box_height,
                            ),
                        );
                        painter.rect_filled(
                            note_rect,
                            CornerRadius::same(theme.radius.xs),
                            theme.palette.bg_elevated,
                        );
                        painter.rect_stroke(
                            note_rect,
                            CornerRadius::same(theme.radius.xs),
                            Stroke::new(1.0, theme.palette.border_subtle),
                            egui::StrokeKind::Inside,
                        );
                        painter.galley(
                            Pos2::new(
                                note_rect.left() + 8.0,
                                note_rect.center().y - galley.size().y / 2.0,
                            ),
                            galley.clone(),
                            theme.palette.label_primary,
                        );
                    }
                    Item::Block { divider, .. } => {
                        let band = Rect::from_min_size(
                            Pos2::new(origin.x + 2.0, y + 2.0),
                            Vec2::new(content_width - 4.0, 22.0),
                        );
                        let fill = if *divider {
                            theme.palette.surface_inset
                        } else {
                            theme.palette.accent_surface
                        };
                        painter.rect_filled(band, CornerRadius::same(theme.radius.xs), fill);
                        let bar = Rect::from_min_size(band.min, Vec2::new(2.0, band.height()));
                        painter.rect_filled(
                            bar,
                            CornerRadius::same(1),
                            if *divider {
                                theme.palette.border_strong
                            } else {
                                theme.palette.accent
                            },
                        );
                        painter.galley(
                            Pos2::new(band.left() + 10.0, band.center().y - galley.size().y / 2.0),
                            galley.clone(),
                            theme.palette.label_secondary,
                        );
                    }
                    Item::Activation { .. } => {}
                }
            }
        });
}

fn dashed_line(painter: &egui::Painter, start: Pos2, end: Pos2, stroke: Stroke) {
    let delta = end - start;
    let length = delta.length();
    if length <= 0.5 {
        return;
    }
    let dir = delta / length;
    let mut offset = 0.0;
    while offset < length {
        let segment_end = (offset + 5.0).min(length);
        painter.line_segment([start + dir * offset, start + dir * segment_end], stroke);
        offset += 9.0;
    }
}

fn arrow_head(painter: &egui::Painter, tip: Pos2, direction: Vec2, color: egui::Color32) {
    let normal = Vec2::new(-direction.y, direction.x);
    let back = tip - direction * 7.0;
    painter.add(egui::Shape::convex_polygon(
        vec![tip, back + normal * 4.0, back - normal * 4.0],
        color,
        Stroke::NONE,
    ));
}

fn parse(source: &str) -> Option<Sequence> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    if !header.eq_ignore_ascii_case("sequenceDiagram") {
        return None;
    }
    let mut participants: Vec<String> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let mut items: Vec<Item> = Vec::new();
    let mut clicks: Vec<(String, String)> = Vec::new();
    let mut autonumber: Option<(usize, usize)> = None;

    for line in lines {
        let lower = line.to_ascii_lowercase();
        if lower == "autonumber" {
            autonumber = Some((1, 1));
            continue;
        }
        if let Some(rest) = lower.strip_prefix("autonumber ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.first() == Some(&"off") {
                autonumber = None;
            } else {
                let start: usize = parts.first()?.parse().ok()?;
                let step: usize = parts
                    .get(1)
                    .map(|value| value.parse().ok())
                    .unwrap_or(Some(1))?;
                autonumber = Some((start, step.max(1)));
            }
            continue;
        }
        if lower.starts_with("activate ") {
            let id = line["activate ".len()..].trim();
            let participant = intern(&mut participants, &mut ids, id, None)?;
            items.push(Item::Activation {
                participant,
                activate: true,
            });
            if items.len() > MAX_ITEMS {
                return None;
            }
            continue;
        }
        if lower.starts_with("deactivate ") {
            let id = line["deactivate ".len()..].trim();
            let participant = intern(&mut participants, &mut ids, id, None)?;
            items.push(Item::Activation {
                participant,
                activate: false,
            });
            if items.len() > MAX_ITEMS {
                return None;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("click ") {
            let (id, url) = super::parse_click(rest)?;
            if clicks.len() >= MAX_PARTICIPANTS || clicks.iter().any(|(known, _)| *known == id) {
                return None;
            }
            clicks.push((id, url));
            continue;
        }
        if let Some(rest) = lower
            .strip_prefix("participant ")
            .or_else(|| lower.strip_prefix("actor "))
        {
            let _ = rest;
            let offset = if lower.starts_with("participant ") {
                "participant ".len()
            } else {
                "actor ".len()
            };
            let body = line[offset..].trim();
            let body_lower = body.to_ascii_lowercase();
            let (id, label) = match body_lower.find(" as ") {
                Some(pos) => (body[..pos].trim(), Some(body[pos + " as ".len()..].trim())),
                None => (body, None),
            };
            if id.is_empty() {
                return None;
            }
            intern(&mut participants, &mut ids, id, label)?;
            continue;
        }
        if lower.starts_with("note ") {
            let body = &line["note ".len()..];
            let colon = body.find(':')?;
            let target = body[..colon].trim();
            let text = body[colon + 1..].trim();
            if text.is_empty() {
                return None;
            }
            let target_lower = target.to_ascii_lowercase();
            let (side, id_a, id_b) = if let Some(rest) = target_lower.strip_prefix("left of ") {
                (
                    NoteSide::Left,
                    target[target.len() - rest.len()..].trim(),
                    None,
                )
            } else if let Some(rest) = target_lower.strip_prefix("right of ") {
                (
                    NoteSide::Right,
                    target[target.len() - rest.len()..].trim(),
                    None,
                )
            } else {
                let rest = target_lower.strip_prefix("over ")?;
                let slice = target[target.len() - rest.len()..].trim();
                if let Some((a, b)) = slice.split_once(',') {
                    (NoteSide::Over, a.trim(), Some(b.trim()))
                } else {
                    (NoteSide::Over, slice, None)
                }
            };
            let from = intern(&mut participants, &mut ids, id_a, None)?;
            let to = match id_b {
                Some(id_b) => intern(&mut participants, &mut ids, id_b, None)?,
                None => from,
            };
            items.push(Item::Note {
                side,
                from,
                to,
                text: text.to_owned(),
            });
        } else if lower == "end" || lower.starts_with("title ") {
            continue;
        } else if lower == "else"
            || lower.starts_with("else ")
            || lower == "and"
            || lower.starts_with("and ")
        {
            items.push(Item::Block {
                label: line.to_owned(),
                divider: true,
            });
        } else if ["loop", "alt", "opt", "par", "critical", "break", "rect"]
            .iter()
            .any(|keyword| lower == *keyword || lower.starts_with(&format!("{keyword} ")))
        {
            items.push(Item::Block {
                label: line.to_owned(),
                divider: false,
            });
        } else {
            let parts = split_message(line)?;
            let from = intern(&mut participants, &mut ids, parts.from, None)?;
            let to = intern(&mut participants, &mut ids, parts.to, None)?;
            let number = if let Some((current, step)) = autonumber {
                autonumber = Some((current + step, step));
                Some(current)
            } else {
                None
            };
            items.push(Item::Message {
                from,
                to,
                label: parts.label.to_owned(),
                dotted: parts.dotted,
                activate_to: parts.activate_to,
                deactivate_from: parts.deactivate_from,
                number,
            });
        }
        if participants.len() > MAX_PARTICIPANTS || items.len() > MAX_ITEMS {
            return None;
        }
    }
    let mut urls = vec![None; participants.len()];
    for (id, url) in clicks {
        let index = ids.iter().position(|known| *known == id)?;
        urls[index] = Some(url);
    }
    if participants.is_empty() {
        return None;
    }
    Some(Sequence {
        participants,
        urls,
        items,
    })
}

struct MessageParts<'a> {
    from: &'a str,
    to: &'a str,
    label: &'a str,
    dotted: bool,
    activate_to: bool,
    deactivate_from: bool,
}

fn split_message(line: &str) -> Option<MessageParts<'_>> {
    let head_end = line.find(':').unwrap_or(line.len());
    let head = &line[..head_end];
    const ARROWS: [(&str, bool); 6] = [
        ("-->>", true),
        ("->>", false),
        ("-->", true),
        ("->", false),
        ("--x", true),
        ("-x", false),
    ];
    let mut best: Option<(usize, usize, bool)> = None;
    for (token, dotted) in ARROWS {
        if let Some(position) = head.find(token) {
            if best.is_none_or(|(best_pos, _, _)| position < best_pos) {
                best = Some((position, token.len(), dotted));
            }
        }
    }
    let (position, length, dotted) = best?;
    let from = head[..position].trim();
    let mut to = head[position + length..].trim();
    let mut activate_to = false;
    let mut deactivate_from = false;
    if let Some(rest) = to.strip_prefix('+') {
        activate_to = true;
        to = rest.trim();
    } else if let Some(rest) = to.strip_prefix('-') {
        deactivate_from = true;
        to = rest.trim();
    }
    if from.is_empty() || to.is_empty() {
        return None;
    }
    let label = line.get(head_end + 1..).unwrap_or("").trim();
    Some(MessageParts {
        from,
        to,
        label,
        dotted,
        activate_to,
        deactivate_from,
    })
}

fn intern(
    participants: &mut Vec<String>,
    ids: &mut Vec<String>,
    id: &str,
    label: Option<&str>,
) -> Option<usize> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    if let Some(index) = ids.iter().position(|known| known == id) {
        if let Some(label) = label {
            if !label.is_empty() {
                participants[index] = label.to_owned();
            }
        }
        return Some(index);
    }
    ids.push(id.to_owned());
    participants.push(
        label
            .filter(|label| !label.is_empty())
            .unwrap_or(id)
            .to_owned(),
    );
    Some(participants.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_participants_messages_notes_and_blocks() {
        let sequence = parse(
            "sequenceDiagram
  participant A as Alice
  actor B as Bob
  A->>B: Hello
  B-->>A: Hi
  Note over A,B: handshake
  loop every minute
    A->>A: tick
  end
  alt ok
    B->>A: done
  else retry
    B->>A: again
  end",
        )
        .expect("parse");
        assert_eq!(sequence.participants, vec!["Alice", "Bob"]);
        assert_eq!(sequence.items.len(), 9);
        assert!(matches!(
            &sequence.items[0],
            Item::Message {
                from: 0,
                to: 1,
                dotted: false,
                ..
            }
        ));
        assert!(matches!(
            &sequence.items[1],
            Item::Message {
                from: 1,
                to: 0,
                dotted: true,
                ..
            }
        ));
        assert!(matches!(
            &sequence.items[2],
            Item::Note {
                side: NoteSide::Over,
                from: 0,
                to: 1,
                ..
            }
        ));
        assert!(matches!(
            &sequence.items[3],
            Item::Block { divider: false, .. }
        ));
        assert!(matches!(
            &sequence.items[7],
            Item::Block { divider: true, .. }
        ));
    }

    #[test]
    fn implicit_participants_keep_encounter_order() {
        let sequence = parse(
            "sequenceDiagram
  C->>A: ping
  A-->>C: pong",
        )
        .expect("parse");
        assert_eq!(sequence.participants, vec!["C", "A"]);
        assert_eq!(sequence.items.len(), 2);
    }

    #[test]
    fn parses_participant_click_links() {
        let sequence = parse("sequenceDiagram\n participant A as Alice\n actor B\n A->>B: hi\n click A \"https://example.com/alice\"\n click B href \"https://example.com/bob\"").expect("parse");
        assert_eq!(
            sequence.urls[0].as_deref(),
            Some("https://example.com/alice")
        );
        assert_eq!(sequence.urls[1].as_deref(), Some("https://example.com/bob"));
        assert!(parse("sequenceDiagram\n A->>B: hi\n click A \"javascript:alert(1)\"").is_none());
        assert!(
            parse("sequenceDiagram\n A->>B: hi\n click Missing \"https://example.com\"").is_none()
        );
    }

    #[test]
    fn rejects_unknown_sequence_syntax() {
        assert!(parse(
            "sequenceDiagram
  participant A
  bogus line"
        )
        .is_none());
        assert!(!is_sequence(
            "flowchart LR
 A-->B"
        ));
        assert!(is_sequence(
            "%% comment
sequenceDiagram
 A->>B: hi"
        ));
    }

    #[test]
    fn split_message_handles_all_arrows_and_self_messages() {
        let solid = split_message("A->B: solid").expect("solid");
        assert_eq!(
            (solid.from, solid.to, solid.label, solid.dotted),
            ("A", "B", "solid", false)
        );
        let reply = split_message("A-->>B: reply").expect("reply");
        assert_eq!(
            (reply.from, reply.to, reply.label, reply.dotted),
            ("A", "B", "reply", true)
        );
        let own = split_message("A->>A: self").expect("self");
        assert_eq!(
            (own.from, own.to, own.label, own.dotted),
            ("A", "A", "self", false)
        );
        let activate = split_message("A->>+B: start").expect("activate");
        assert_eq!(
            (activate.to, activate.activate_to, activate.deactivate_from),
            ("B", true, false)
        );
        let deactivate = split_message("B-->>-A: done").expect("deactivate");
        assert_eq!(
            (
                deactivate.to,
                deactivate.activate_to,
                deactivate.deactivate_from
            ),
            ("A", false, true)
        );
        assert!(split_message("no arrow").is_none());
    }

    #[test]
    fn parses_autonumber_and_activations() {
        let sequence = parse(
            "sequenceDiagram
  autonumber
  Alice->>+Bob: request
  Bob-->>-Alice: response
  activate Bob
  deactivate Bob",
        )
        .expect("parse");
        assert!(matches!(
            &sequence.items[0],
            Item::Message {
                activate_to: true,
                deactivate_from: false,
                number: Some(1),
                ..
            }
        ));
        assert!(matches!(
            &sequence.items[1],
            Item::Message {
                activate_to: false,
                deactivate_from: true,
                number: Some(2),
                ..
            }
        ));
        assert!(matches!(
            &sequence.items[2],
            Item::Activation { activate: true, .. }
        ));
        assert!(matches!(
            &sequence.items[3],
            Item::Activation {
                activate: false,
                ..
            }
        ));
        let stepped = parse(
            "sequenceDiagram
  autonumber 10 5
  A->>B: one
  B->>A: two",
        )
        .expect("parse stepped");
        assert!(matches!(
            &stepped.items[0],
            Item::Message {
                number: Some(10),
                ..
            }
        ));
        assert!(matches!(
            &stepped.items[1],
            Item::Message {
                number: Some(15),
                ..
            }
        ));
    }
}
