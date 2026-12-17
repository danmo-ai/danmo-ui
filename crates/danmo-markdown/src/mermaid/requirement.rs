//! Mermaid requirement diagram parsing and rendering.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{CornerRadius, Galley, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{link_interaction, DiagramDirectives, NodeStyle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RequirementKind {
    Requirement,
    Functional,
    Interface,
    Performance,
    Physical,
    DesignConstraint,
    Element,
}

impl RequirementKind {
    fn parse(token: &str) -> Option<Self> {
        match token.to_ascii_lowercase().as_str() {
            "requirement" => Some(Self::Requirement),
            "functionalrequirement" => Some(Self::Functional),
            "interfacerequirement" => Some(Self::Interface),
            "performancerequirement" => Some(Self::Performance),
            "physicalrequirement" => Some(Self::Physical),
            "designconstraint" => Some(Self::DesignConstraint),
            "element" => Some(Self::Element),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Requirement => "Requirement",
            Self::Functional => "Functional Requirement",
            Self::Interface => "Interface Requirement",
            Self::Performance => "Performance Requirement",
            Self::Physical => "Physical Requirement",
            Self::DesignConstraint => "Design Constraint",
            Self::Element => "Element",
        }
    }

    fn is_element(self) -> bool {
        matches!(self, Self::Element)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    key: String,
    kind: RequirementKind,
    fields: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
struct Relation {
    from: usize,
    to: usize,
    label: String,
}

#[derive(Clone, Debug, PartialEq)]
struct RequirementDiagram {
    entries: Vec<Entry>,
    relations: Vec<Relation>,
    links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

struct EntryDraft {
    key: String,
    kind: RequirementKind,
    fields: Vec<(String, String)>,
}

const MAX_ENTRIES: usize = 48;
const MAX_RELATIONS: usize = 96;
const CARD_WIDTH: f32 = 236.0;
const H_GAP: f32 = 28.0;
const V_GAP: f32 = 56.0;
const PADDING: f32 = 6.0;

pub(crate) fn is_requirement(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| {
            line.split_whitespace()
                .next()
                .is_some_and(|first| first.eq_ignore_ascii_case("requirementDiagram"))
        })
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let diagram = parse(source)?;
    paint(ui, theme, &diagram);
    Some("requirement · 需求图布局")
}

fn paint(ui: &mut Ui, theme: &Theme, diagram: &RequirementDiagram) {
    let painter = ui.painter();
    let kind_font = theme.small_font();
    let key_font = theme.font_id(TextRole::Nav);
    let field_font = theme.small_font();
    let field_wrap = CARD_WIDTH - 20.0;
    let cards: Vec<CardPaint> = diagram
        .entries
        .iter()
        .map(|entry| {
            let style = diagram.styles.get(&entry.key);
            let key_color = style
                .and_then(|style| style.color)
                .unwrap_or(theme.palette.label_primary);
            let field_color = style
                .and_then(|style| style.color)
                .unwrap_or(theme.palette.label_secondary);
            let kind_color = if entry.kind.is_element() {
                theme.palette.syntax.type_name
            } else {
                theme.palette.accent
            };
            let kind = painter.layout_no_wrap(
                entry.kind.label().to_owned(),
                kind_font.clone(),
                kind_color,
            );
            let key = painter.layout(entry.key.clone(), key_font.clone(), key_color, field_wrap);
            let fields: Vec<Arc<Galley>> = entry
                .fields
                .iter()
                .map(|(name, value)| {
                    painter.layout(
                        format!("{name}: {value}"),
                        field_font.clone(),
                        field_color,
                        field_wrap,
                    )
                })
                .collect();
            let mut height = 20.0 + kind.size().y + 4.0 + key.size().y;
            if !fields.is_empty() {
                height += 6.0;
                for (index, galley) in fields.iter().enumerate() {
                    height += galley.size().y;
                    if index + 1 < fields.len() {
                        height += 2.0;
                    }
                }
            }
            CardPaint {
                kind,
                key,
                fields,
                height,
            }
        })
        .collect();

    let levels = levels(diagram);
    let row_count = levels.iter().copied().max().unwrap_or(0) + 1;
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); row_count];
    for (index, level) in levels.iter().enumerate() {
        rows[(*level).min(row_count - 1)].push(index);
    }
    let row_widths: Vec<f32> = rows
        .iter()
        .map(|row| {
            if row.is_empty() {
                0.0
            } else {
                row.len() as f32 * CARD_WIDTH + (row.len() - 1) as f32 * H_GAP
            }
        })
        .collect();
    let max_width = row_widths.iter().copied().fold(CARD_WIDTH, f32::max);
    let row_heights: Vec<f32> = rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|&index| cards[index].height)
                .fold(0.0, f32::max)
        })
        .collect();
    let total_height: f32 = row_heights.iter().sum::<f32>()
        + V_GAP * row_count.saturating_sub(1) as f32
        + PADDING * 2.0;

    let mut rects: Vec<Rect> = vec![Rect::NOTHING; diagram.entries.len()];
    let mut y = PADDING;
    for (row_index, row) in rows.iter().enumerate() {
        let offset_x = (max_width - row_widths[row_index]) / 2.0;
        let mut x = PADDING + offset_x;
        for &index in row {
            rects[index] = Rect::from_min_size(
                Pos2::new(x, PADDING + y),
                Vec2::new(CARD_WIDTH, cards[index].height),
            );
            x += CARD_WIDTH + H_GAP;
        }
        y += row_heights[row_index] + V_GAP;
    }

    let size = Vec2::new(max_width + PADDING * 2.0, total_height.max(60.0));
    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-requirement-diagram")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = rect.min;
            let painter = ui.painter();
            let edge_color = theme.palette.label_tertiary;
            for relation in &diagram.relations {
                let from = rects[relation.from].translate(origin.to_vec2());
                let to = rects[relation.to].translate(origin.to_vec2());
                let curve = edge_curve(from, to);
                let stroke = Stroke::new(1.4, edge_color);
                let points: Vec<Pos2> = (0..=24)
                    .map(|step| {
                        cubic_bezier(curve.0, curve.1, curve.2, curve.3, step as f32 / 24.0)
                    })
                    .collect();
                painter.add(egui::Shape::line(points.clone(), stroke));
                let last = points[points.len() - 1];
                let previous = points[points.len() - 2];
                let direction = (last - previous).normalized();
                let base = last - direction * 8.0;
                let normal = direction.rot90() * 4.0;
                painter.line_segment([last, base + normal], stroke);
                painter.line_segment([last, base - normal], stroke);
            }

            for (index, entry) in diagram.entries.iter().enumerate() {
                let card_rect = rects[index].translate(origin.to_vec2());
                let style = diagram.styles.get(&entry.key);
                let highlighted = diagram.links.get(&entry.key).is_some_and(|url| {
                    link_interaction(ui, card_rect, ("requirement", index), url, &entry.key)
                });
                let fill = if highlighted {
                    theme.palette.accent_tint
                } else {
                    style
                        .and_then(|style| style.fill)
                        .unwrap_or(theme.palette.surface_inset)
                };
                let border = if highlighted {
                    theme.palette.accent
                } else {
                    style
                        .and_then(|style| style.stroke)
                        .unwrap_or(theme.palette.border_subtle)
                };
                let border_width = if highlighted {
                    1.6
                } else {
                    style
                        .and_then(|style| style.stroke_width)
                        .unwrap_or(1.0)
                        .clamp(0.5, 5.0)
                };
                painter.rect_filled(card_rect, CornerRadius::same(theme.radius.control), fill);
                painter.rect_stroke(
                    card_rect,
                    CornerRadius::same(theme.radius.control),
                    Stroke::new(border_width, border),
                    egui::StrokeKind::Inside,
                );
                let card = &cards[index];
                let text_color = style
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_primary);
                let mut cursor_y = card_rect.top() + 10.0;
                let kind_color = if entry.kind.is_element() {
                    theme.palette.syntax.type_name
                } else {
                    theme.palette.accent
                };
                let kind_pos = Pos2::new(card_rect.left() + 10.0, cursor_y);
                painter.galley(kind_pos, card.kind.clone(), kind_color);
                cursor_y += card.kind.size().y + 4.0;
                painter.galley(
                    Pos2::new(card_rect.left() + 10.0, cursor_y),
                    card.key.clone(),
                    text_color,
                );
                cursor_y += card.key.size().y;
                if !card.fields.is_empty() {
                    cursor_y += 6.0;
                    let field_color = style
                        .and_then(|style| style.color)
                        .unwrap_or(theme.palette.label_secondary);
                    for galley in &card.fields {
                        painter.galley(
                            Pos2::new(card_rect.left() + 10.0, cursor_y),
                            galley.clone(),
                            field_color,
                        );
                        cursor_y += galley.size().y + 2.0;
                    }
                }
            }

            for relation in &diagram.relations {
                if relation.label.is_empty() {
                    continue;
                }
                let from = rects[relation.from].translate(origin.to_vec2());
                let to = rects[relation.to].translate(origin.to_vec2());
                let curve = edge_curve(from, to);
                let mid = cubic_bezier(curve.0, curve.1, curve.2, curve.3, 0.5);
                let galley = painter.layout_no_wrap(
                    relation.label.clone(),
                    theme.small_font(),
                    theme.palette.label_secondary,
                );
                let label_rect = Rect::from_center_size(mid, galley.size() + Vec2::new(12.0, 4.0));
                painter.rect_filled(label_rect, CornerRadius::same(3), theme.palette.bg_base);
                painter.rect_stroke(
                    label_rect,
                    CornerRadius::same(3),
                    Stroke::new(1.0, theme.palette.border_subtle),
                    egui::StrokeKind::Inside,
                );
                painter.galley(
                    Pos2::new(
                        label_rect.center().x - galley.size().x / 2.0,
                        label_rect.center().y - galley.size().y / 2.0,
                    ),
                    galley,
                    theme.palette.label_secondary,
                );
            }
        });
}

struct CardPaint {
    kind: Arc<Galley>,
    key: Arc<Galley>,
    fields: Vec<Arc<Galley>>,
    height: f32,
}

fn edge_curve(from: Rect, to: Rect) -> (Pos2, Pos2, Pos2, Pos2) {
    if to.top() >= from.bottom() - 2.0 {
        let start = from.center_bottom();
        let end = to.center_top();
        let handle = ((end.y - start.y) * 0.45).max(18.0);
        (
            start,
            Pos2::new(start.x, start.y + handle),
            Pos2::new(end.x, end.y - handle),
            end,
        )
    } else if to.bottom() <= from.top() + 2.0 {
        let start = from.center_top();
        let end = to.center_bottom();
        let handle = ((start.y - end.y) * 0.45).max(18.0);
        (
            start,
            Pos2::new(start.x, start.y - handle),
            Pos2::new(end.x, end.y + handle),
            end,
        )
    } else if to.center().x >= from.center().x {
        let start = from.right_center();
        let end = to.left_center();
        let handle = ((end.x - start.x) * 0.45).max(18.0);
        (
            start,
            Pos2::new(start.x + handle, start.y),
            Pos2::new(end.x - handle, end.y),
            end,
        )
    } else {
        let start = from.left_center();
        let end = to.right_center();
        let handle = ((start.x - end.x) * 0.45).max(18.0);
        (
            start,
            Pos2::new(start.x - handle, start.y),
            Pos2::new(end.x + handle, end.y),
            end,
        )
    }
}

fn cubic_bezier(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, t: f32) -> Pos2 {
    let u = 1.0 - t;
    let x = u * u * u * p0.x + 3.0 * u * u * t * p1.x + 3.0 * u * t * t * p2.x + t * t * t * p3.x;
    let y = u * u * u * p0.y + 3.0 * u * u * t * p1.y + 3.0 * u * t * t * p2.y + t * t * t * p3.y;
    Pos2::new(x, y)
}

fn levels(diagram: &RequirementDiagram) -> Vec<usize> {
    let count = diagram.entries.len();
    let mut incoming: Vec<Vec<usize>> = vec![Vec::new(); count];
    for relation in &diagram.relations {
        if relation.from != relation.to {
            incoming[relation.to].push(relation.from);
        }
    }
    let mut memo = vec![usize::MAX; count];
    let mut visiting = vec![true; count];
    for node in 0..count {
        level_of(node, &incoming, &mut memo, &mut visiting);
    }
    memo.into_iter().map(|level| level.min(32)).collect()
}

fn level_of(
    node: usize,
    incoming: &[Vec<usize>],
    memo: &mut [usize],
    visiting: &mut [bool],
) -> usize {
    if memo[node] != usize::MAX {
        return memo[node];
    }
    if !visiting[node] {
        return 0;
    }
    visiting[node] = false;
    let level = incoming[node]
        .iter()
        .map(|&from| level_of(from, incoming, memo, visiting) + 1)
        .max()
        .unwrap_or(0)
        .min(32);
    visiting[node] = true;
    memo[node] = level;
    level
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

fn parse(source: &str) -> Option<RequirementDiagram> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    let mut header_words = header.split_whitespace();
    let first = header_words.next()?;
    if !first.eq_ignore_ascii_case("requirementDiagram") || header_words.next().is_some() {
        return None;
    }
    let mut directives = DiagramDirectives::default();
    let mut entries: Vec<Entry> = Vec::new();
    let mut relations_raw: Vec<(String, String, String)> = Vec::new();
    let mut current: Option<EntryDraft> = None;
    for line in lines {
        if let Some(draft) = current.as_mut() {
            if line == "}" {
                let draft = current.take()?;
                entries.push(Entry {
                    key: draft.key,
                    kind: draft.kind,
                    fields: draft.fields,
                });
                continue;
            }
            let (name, value) = line.split_once(':')?;
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            if name.is_empty()
                || value.is_empty()
                || !name
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                || draft.fields.iter().any(|(existing, _)| *existing == name)
            {
                return None;
            }
            draft.fields.push((name, value.to_owned()));
            continue;
        }
        match directives.intercept(line) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(()) => return None,
        }
        if let Some(open) = line.strip_suffix('{') {
            let header = open.trim();
            let mut words = header.splitn(2, char::is_whitespace);
            let kind = RequirementKind::parse(words.next()?)?;
            let key = trim_quotes(words.next()?.trim());
            if key.is_empty() || entries.iter().any(|entry| entry.key == key) {
                return None;
            }
            current = Some(EntryDraft {
                key: key.to_owned(),
                kind,
                fields: Vec::new(),
            });
            continue;
        }
        if let Some(rest) = line.strip_prefix("direction ") {
            let direction = rest.trim().to_ascii_lowercase();
            if matches!(direction.as_str(), "tb" | "td" | "lr" | "rl" | "bt") {
                continue;
            }
            return None;
        }
        if line.contains("->") {
            let (left, right) = line.rsplit_once("->")?;
            let to = trim_quotes(right.trim());
            let (from_raw, label) = left.trim_end().split_once(" - ")?;
            let from = trim_quotes(from_raw.trim());
            let label = label.trim();
            if from.is_empty() || to.is_empty() || label.is_empty() {
                return None;
            }
            relations_raw.push((from.to_owned(), label.to_owned(), to.to_owned()));
            continue;
        }
        return None;
    }
    if current.is_some() || entries.is_empty() {
        return None;
    }
    if entries.len() > MAX_ENTRIES || relations_raw.len() > MAX_RELATIONS {
        return None;
    }
    let mut relations = Vec::with_capacity(relations_raw.len());
    for (from, label, to) in relations_raw {
        let from = entries.iter().position(|entry| entry.key == from)?;
        let to = entries.iter().position(|entry| entry.key == to)?;
        relations.push(Relation { from, to, label });
    }
    let known: Vec<String> = entries.iter().map(|entry| entry.key.clone()).collect();
    let (links, styles) = directives.resolve(&known)?;
    Some(RequirementDiagram {
        entries,
        relations,
        links,
        styles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_entries_fields_and_relations() {
        let diagram = parse(
            r#"requirementDiagram
  requirement test_req {
    id: 1
    text: the test text.
    risk: high
    verifymethod: test
  }
  functionalRequirement dash_req {
    id: 2
    text: supports dashboard
    risk: medium
    verifymethod: inspection
  }
  element test_entity {
    type: simulation
  }
  test_entity - satisfies -> test_req
  dash_req - traces -> test_req
"#,
        )
        .expect("parse requirement diagram");
        assert_eq!(diagram.entries.len(), 3);
        assert_eq!(diagram.entries[0].key, "test_req");
        assert_eq!(diagram.entries[0].kind, RequirementKind::Requirement);
        assert_eq!(diagram.entries[0].fields[2], ("risk".into(), "high".into()));
        assert_eq!(diagram.entries[1].kind, RequirementKind::Functional);
        assert_eq!(diagram.entries[2].kind, RequirementKind::Element);
        assert_eq!(diagram.relations.len(), 2);
        assert_eq!(diagram.relations[0].from, 2);
        assert_eq!(diagram.relations[0].to, 0);
        assert_eq!(diagram.relations[0].label, "satisfies");
    }

    #[test]
    fn parses_directives_and_links() {
        let diagram = parse(
            r#"requirementDiagram
  requirement req {
    id: 1
    text: login
  }
  element ui {
    type: UI
  }
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  class req hot
  style ui stroke-width:2px
  click req "https://example.com/req"
  ui - satisfies -> req
"#,
        )
        .expect("parse directives");
        assert_eq!(
            diagram.links.get("req").map(String::as_str),
            Some("https://example.com/req")
        );
        assert!(diagram
            .styles
            .get("req")
            .and_then(|style| style.fill)
            .is_some());
        assert_eq!(
            diagram
                .styles
                .get("ui")
                .and_then(|style| style.stroke_width),
            Some(2.0)
        );
    }

    #[test]
    fn rejects_invalid_requirement_input() {
        assert!(!is_requirement("flowchart LR\n A-->B"));
        assert!(is_requirement(
            "%% comment\nrequirementDiagram\n requirement r {\n }"
        ));
        assert!(parse("requirementDiagram").is_none());
        assert!(parse(
            r#"requirementDiagram
  requirement r {
    id: 1
"#
        )
        .is_none());
        assert!(parse(
            r#"requirementDiagram
  requirement r {
    id 1
  }"#
        )
        .is_none());
        assert!(parse(
            r#"requirementDiagram
  requirement r {
    id: 1
  }
  r - satisfies -> missing"#
        )
        .is_none());
        assert!(parse(
            r#"requirementDiagram
  requirement r {
    id: 1
  }
  click missing "https://example.com""#
        )
        .is_none());
        assert!(parse(
            r#"requirementDiagram
  requirement r {
    id: 1
  }
  bogus line"#
        )
        .is_none());
        assert!(parse(
            r#"requirementDiagram
  requirement r {
    id: 1
  }
  requirement r {
    id: 2
  }"#
        )
        .is_none());
    }

    #[test]
    fn computes_levels_and_handles_cycles() {
        let diagram = parse(
            r#"requirementDiagram
  requirement a {
    id: 1
  }
  requirement b {
    id: 2
  }
  a - derives -> b
  b - traces -> a
"#,
        )
        .expect("cycle");
        let computed = levels(&diagram);
        assert_eq!(computed.len(), 2);
        assert!(computed[0] <= 32 && computed[1] <= 32);
        let acyclic = parse(
            r#"requirementDiagram
  element e {
    type: test
  }
  requirement a {
    id: 1
  }
  requirement b {
    id: 2
  }
  e - verifies -> a
  a - contains -> b
"#,
        )
        .expect("acyclic");
        assert_eq!(levels(&acyclic), vec![0, 1, 2]);
    }
}
