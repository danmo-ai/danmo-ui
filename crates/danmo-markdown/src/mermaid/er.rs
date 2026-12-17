//! Mermaid entity-relationship diagram parsing and layout.

use std::collections::VecDeque;

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{apply_node_style, merge_node_style, parse_node_style, NodeStyle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cardinality {
    ExactlyOne,
    ZeroOrOne,
    OneOrMore,
    ZeroOrMore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    TopDown,
    LeftToRight,
}

#[derive(Clone, Debug, PartialEq)]
struct Entity {
    id: String,
    attributes: Vec<String>,
    url: Option<String>,
    style: NodeStyle,
}

#[derive(Clone, Debug, PartialEq)]
struct Relation {
    from: usize,
    to: usize,
    from_card: Cardinality,
    to_card: Cardinality,
    label: String,
    dashed: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Diagram {
    direction: Direction,
    entities: Vec<Entity>,
    relations: Vec<Relation>,
}

const MAX_ENTITIES: usize = 20;
const MAX_ATTRIBUTES: usize = 16;
const MAX_RELATIONS: usize = 48;

pub(crate) fn is_er_diagram(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| line.eq_ignore_ascii_case("erDiagram"))
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let diagram = parse(source)?;
    if diagram.entities.is_empty() {
        return None;
    }
    paint(ui, theme, &diagram);
    Some("er · 实体关系布局")
}

fn paint(ui: &mut Ui, theme: &Theme, diagram: &Diagram) {
    let name_font = theme.font_id(TextRole::Caption);
    let attribute_font = theme.small_font();
    let header_height = 30.0;
    let attribute_height = 18.0;
    let gap = 52.0;
    let horizontal_gap = 44.0;

    let name_galleys: Vec<_> = diagram
        .entities
        .iter()
        .map(|entity| {
            ui.painter().layout_no_wrap(
                entity.id.clone(),
                name_font.clone(),
                entity.style.color.unwrap_or(theme.palette.label_primary),
            )
        })
        .collect();
    let attribute_galleys: Vec<Vec<_>> = diagram
        .entities
        .iter()
        .map(|entity| {
            entity
                .attributes
                .iter()
                .map(|attribute| {
                    ui.painter().layout_no_wrap(
                        attribute.clone(),
                        attribute_font.clone(),
                        entity.style.color.unwrap_or(theme.palette.label_secondary),
                    )
                })
                .collect()
        })
        .collect();
    let widths: Vec<f32> = diagram
        .entities
        .iter()
        .enumerate()
        .map(|(index, _entity)| {
            let name_w = name_galleys[index].size().x + 32.0;
            let attr_w = attribute_galleys[index]
                .iter()
                .map(|galley| galley.size().x + 24.0)
                .fold(0.0, f32::max);
            name_w.max(attr_w).clamp(120.0, 260.0)
        })
        .collect();
    let heights: Vec<f32> = diagram
        .entities
        .iter()
        .map(|entity| {
            if entity.attributes.is_empty() {
                header_height
            } else {
                header_height + 8.0 + entity.attributes.len() as f32 * attribute_height + 4.0
            }
        })
        .collect();

    let levels = levels(diagram);
    let level_count = levels.iter().copied().max().unwrap_or(0) + 1;
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); level_count];
    for (index, level) in levels.iter().enumerate() {
        buckets[*level].push(index);
    }
    let mut positions = vec![Vec2::ZERO; diagram.entities.len()];
    let mut total = Vec2::ZERO;
    match diagram.direction {
        Direction::TopDown => {
            let mut y = 0.0;
            for bucket in &buckets {
                let row_h = bucket
                    .iter()
                    .map(|index| heights[*index])
                    .fold(0.0_f32, f32::max);
                let row_w: f32 = bucket.iter().map(|index| widths[*index]).sum::<f32>()
                    + horizontal_gap * bucket.len().saturating_sub(1) as f32;
                let mut x = (total.x.max(row_w) - row_w) / 2.0;
                for index in bucket {
                    let offset = (row_h - heights[*index]) / 2.0;
                    positions[*index] = Vec2::new(x, y + offset);
                    x += widths[*index] + horizontal_gap;
                }
                total.x = total.x.max(row_w);
                y += row_h + gap;
            }
            total.y = (y - gap).max(0.0);
        }
        Direction::LeftToRight => {
            let mut x = 0.0;
            for bucket in &buckets {
                let column_w = bucket
                    .iter()
                    .map(|index| widths[*index])
                    .fold(0.0_f32, f32::max);
                let column_h: f32 = bucket.iter().map(|index| heights[*index]).sum::<f32>()
                    + gap * 0.6 * bucket.len().saturating_sub(1) as f32;
                let mut y = (total.y.max(column_h) - column_h) / 2.0;
                for index in bucket {
                    let offset = (column_w - widths[*index]) / 2.0;
                    positions[*index] = Vec2::new(x + offset, y);
                    y += heights[*index] + gap * 0.6;
                }
                total.y = total.y.max(column_h);
                x += column_w + gap * 1.4;
            }
            total.x = (x - gap * 1.4).max(0.0);
        }
    }
    let size = Vec2::new(total.x.max(160.0) + 8.0, total.y.max(80.0) + 8.0);

    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-er-diagram")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = rect.min + Vec2::splat(4.0);
            let painter = ui.painter();
            let rects: Vec<Rect> = positions
                .iter()
                .enumerate()
                .map(|(index, pos)| {
                    Rect::from_min_size(origin + *pos, Vec2::new(widths[index], heights[index]))
                })
                .collect();

            for relation in &diagram.relations {
                let from = rects[relation.from];
                let to = rects[relation.to];
                if from == to {
                    continue;
                }
                let start = rect_edge(from, to.center());
                let end = rect_edge(to, from.center());
                let line = Stroke::new(1.3, theme.palette.accent);
                if relation.dashed {
                    dashed_line(painter, start, end, line);
                } else {
                    painter.line_segment([start, end], line);
                }
                let start_dir = (end - start).normalized();
                let end_dir = -start_dir;
                draw_cardinality(painter, start, start_dir, relation.from_card, theme);
                draw_cardinality(painter, end, end_dir, relation.to_card, theme);
                if !relation.label.is_empty() {
                    let galley = painter.layout_no_wrap(
                        relation.label.clone(),
                        attribute_font.clone(),
                        theme.palette.label_secondary,
                    );
                    let mid = start + (end - start) * 0.5;
                    let normal = Vec2::new(-start_dir.y, start_dir.x);
                    let offset = if normal.y.abs() > 0.5 {
                        Vec2::new(8.0, 0.0)
                    } else {
                        Vec2::new(0.0, -11.0)
                    };
                    let center = mid + offset;
                    let bg = Rect::from_center_size(
                        center,
                        Vec2::new(galley.size().x + 8.0, galley.size().y + 2.0),
                    );
                    painter.rect_filled(bg, CornerRadius::same(3), theme.palette.surface_inset);
                    painter.galley(
                        Pos2::new(
                            center.x - galley.size().x / 2.0,
                            center.y - galley.size().y / 2.0,
                        ),
                        galley,
                        theme.palette.label_secondary,
                    );
                }
            }

            for (index, entity_rect) in rects.iter().enumerate() {
                let entity = &diagram.entities[index];
                let mut highlighted = false;
                if let Some(url) = &entity.url {
                    let id = ui.scope_id().with(("danmo-mermaid-er-link", index));
                    let response = ui
                        .interact(*entity_rect, id, Sense::click())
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
                            format!("{}（{}）", entity.id, url),
                        )
                    });
                    highlighted = response.hovered() || response.has_focus();
                }
                painter.rect_filled(
                    *entity_rect,
                    CornerRadius::same(theme.radius.control),
                    entity.style.fill.unwrap_or(if highlighted {
                        theme.palette.accent_surface
                    } else {
                        theme.palette.surface_inset
                    }),
                );
                let header = Rect::from_min_size(
                    entity_rect.min,
                    Vec2::new(entity_rect.width(), header_height),
                );
                let header_radius = CornerRadius {
                    nw: theme.radius.control,
                    ne: theme.radius.control,
                    sw: 0,
                    se: 0,
                };
                painter.rect_filled(
                    header,
                    header_radius,
                    entity.style.fill.unwrap_or(if highlighted {
                        theme.palette.accent_tint
                    } else {
                        theme.palette.accent_surface
                    }),
                );
                if !entity.attributes.is_empty() {
                    painter.line_segment(
                        [
                            Pos2::new(entity_rect.left(), entity_rect.top() + header_height),
                            Pos2::new(entity_rect.right(), entity_rect.top() + header_height),
                        ],
                        Stroke::new(1.0, theme.palette.border_subtle),
                    );
                }
                painter.rect_stroke(
                    *entity_rect,
                    CornerRadius::same(theme.radius.control),
                    Stroke::new(
                        entity
                            .style
                            .stroke_width
                            .unwrap_or(if highlighted { 1.5 } else { 1.0 })
                            .clamp(0.5, 6.0),
                        entity.style.stroke.unwrap_or(if highlighted {
                            theme.palette.accent
                        } else {
                            theme.palette.accent_border
                        }),
                    ),
                    egui::StrokeKind::Inside,
                );
                let name = &name_galleys[index];
                painter.galley(
                    Pos2::new(
                        entity_rect.left() + 12.0,
                        entity_rect.top() + (header_height - name.size().y) / 2.0,
                    ),
                    name.clone(),
                    theme.palette.label_primary,
                );
                let mut y = entity_rect.top() + header_height + 8.0;
                for attribute in &attribute_galleys[index] {
                    painter.galley(
                        Pos2::new(entity_rect.left() + 12.0, y),
                        attribute.clone(),
                        theme.palette.label_secondary,
                    );
                    y += attribute_height;
                }
            }
        });
}

fn rect_edge(rect: Rect, toward: Pos2) -> Pos2 {
    let center = rect.center();
    let delta = toward - center;
    if delta.length_sq() < 0.001 {
        return center;
    }
    let half = rect.size() / 2.0;
    let scale_x = if delta.x.abs() > 0.001 {
        half.x / delta.x.abs()
    } else {
        f32::INFINITY
    };
    let scale_y = if delta.y.abs() > 0.001 {
        half.y / delta.y.abs()
    } else {
        f32::INFINITY
    };
    let scale = scale_x.min(scale_y);
    center + delta * scale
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

fn draw_cardinality(
    painter: &egui::Painter,
    start: Pos2,
    dir: Vec2,
    cardinality: Cardinality,
    theme: &Theme,
) {
    let normal = Vec2::new(-dir.y, dir.x);
    let at = |distance: f32, side: f32| start + dir * distance + normal * side;
    let stroke = Stroke::new(1.4, theme.palette.accent);
    let bar = |distance: f32| {
        painter.line_segment([at(distance, -6.0), at(distance, 6.0)], stroke);
    };
    let circle = |distance: f32| {
        painter.circle_filled(at(distance, 0.0), 3.2, theme.palette.surface_inset);
        painter.circle_stroke(at(distance, 0.0), 3.2, stroke);
    };
    let crow = |apex: f32, base: f32| {
        let tip = at(apex, 0.0);
        painter.line_segment([tip, at(base, 6.0)], stroke);
        painter.line_segment([tip, at(base, 0.0)], stroke);
        painter.line_segment([tip, at(base, -6.0)], stroke);
    };
    match cardinality {
        Cardinality::ExactlyOne => {
            bar(6.0);
            bar(11.0);
        }
        Cardinality::ZeroOrOne => {
            circle(6.0);
            bar(12.0);
        }
        Cardinality::OneOrMore => {
            bar(5.0);
            crow(14.0, 7.0);
        }
        Cardinality::ZeroOrMore => {
            circle(5.0);
            crow(15.0, 8.0);
        }
    }
}

fn parse(source: &str) -> Option<Diagram> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    if !header.eq_ignore_ascii_case("erDiagram") {
        return None;
    }
    let mut direction = Direction::TopDown;
    let mut entities: Vec<Entity> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let mut relations: Vec<Relation> = Vec::new();
    let mut clicks: Vec<(String, String)> = Vec::new();
    let mut class_defs: Vec<(String, String)> = Vec::new();
    let mut class_assignments: Vec<(Vec<String>, String)> = Vec::new();
    let mut node_styles: Vec<(String, String)> = Vec::new();
    let mut open_entity: Option<usize> = None;

    for line in lines {
        let lower = line.to_ascii_lowercase();
        if let Some(index) = open_entity {
            if line == "}" {
                open_entity = None;
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.is_empty() {
                continue;
            }
            if entities[index].attributes.len() >= MAX_ATTRIBUTES {
                return None;
            }
            let text = if parts.len() >= 2 {
                let mut out = format!("{} {}", parts[0], parts[1]);
                if parts.len() > 2 {
                    out.push_str("  ");
                    out.push_str(&parts[2..].join(" "));
                }
                out
            } else {
                parts[0].to_owned()
            };
            entities[index].attributes.push(text);
            continue;
        }
        if let Some(rest) = lower.strip_prefix("direction ") {
            let _ = rest;
            direction = if lower.contains("lr") {
                Direction::LeftToRight
            } else {
                Direction::TopDown
            };
            continue;
        }
        if line.ends_with('{') {
            let id = line.trim_end_matches('{').trim();
            let id = id.trim_matches('"').trim();
            if id.is_empty() {
                return None;
            }
            let index = intern(&mut entities, &mut ids, id)?;
            open_entity = Some(index);
            continue;
        }
        if let Some((left, left_card, right_card, right, label, dashed)) = parse_relation(line) {
            let from = intern(&mut entities, &mut ids, &left)?;
            let to = intern(&mut entities, &mut ids, &right)?;
            relations.push(Relation {
                from,
                to,
                from_card: left_card,
                to_card: right_card,
                label,
                dashed,
            });
            if relations.len() > MAX_RELATIONS {
                return None;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("click ") {
            let (id, url) = super::parse_click(rest)?;
            if clicks.len() >= MAX_ENTITIES || clicks.iter().any(|(known, _)| *known == id) {
                return None;
            }
            clicks.push((id, url));
            continue;
        }
        if let Some(rest) = line.strip_prefix("classDef ") {
            let (name, style) = super::split_once_whitespace_pub(rest)?;
            class_defs.push((name.to_owned(), style.to_owned()));
            continue;
        }
        if let Some(rest) = line.strip_prefix("class ") {
            let (ids, class_name) = super::split_last_whitespace_pub(rest)?;
            let ids: Vec<String> = ids
                .split(',')
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
                .collect();
            if ids.is_empty() || class_name.is_empty() {
                return None;
            }
            class_assignments.push((ids, class_name.to_owned()));
            continue;
        }
        if let Some(rest) = line.strip_prefix("style ") {
            let (id, style) = super::split_once_whitespace_pub(rest)?;
            node_styles.push((id.to_owned(), style.to_owned()));
            continue;
        }
        return None;
    }
    let mut definitions: Vec<(String, NodeStyle)> = Vec::new();
    for (name, raw) in class_defs {
        definitions.push((name, parse_node_style(&raw)?));
    }
    for (ids_group, class_name) in class_assignments {
        let (_, defined) = definitions.iter().find(|(name, _)| *name == class_name)?;
        for id in ids_group {
            let index = ids.iter().position(|known| *known == id)?;
            merge_node_style(&mut entities[index].style, defined);
        }
    }
    for (id, raw) in node_styles {
        let index = ids.iter().position(|known| *known == id)?;
        apply_node_style(&mut entities[index].style, &raw)?;
    }
    for (id, url) in clicks {
        let index = ids.iter().position(|known| *known == id)?;
        entities[index].url = Some(url);
    }
    if open_entity.is_some() || entities.is_empty() || entities.len() > MAX_ENTITIES {
        return None;
    }
    Some(Diagram {
        direction,
        entities,
        relations,
    })
}

fn parse_relation(line: &str) -> Option<(String, Cardinality, Cardinality, String, String, bool)> {
    let (head, label) = match line.find(':') {
        Some(position) => (&line[..position], line[position + 1..].trim()),
        None => (line, ""),
    };
    let solid = head.find("--");
    let dashed = head.find("..");
    let (position, length, dashed) = match (solid, dashed) {
        (Some(a), Some(b)) if b < a => (b, 2, true),
        (Some(a), _) => (a, 2, false),
        (None, Some(b)) => (b, 2, true),
        (None, None) => return None,
    };
    let left_part = head[..position].trim();
    let right_part = head[position + length..].trim();
    let left_tokens: Vec<&str> = left_part.split_whitespace().collect();
    let right_tokens: Vec<&str> = right_part.split_whitespace().collect();
    if left_tokens.len() < 2 || right_tokens.len() < 2 {
        return None;
    }
    let left_entity = left_tokens[..left_tokens.len() - 1].join(" ");
    let left_marker = left_tokens[left_tokens.len() - 1];
    let right_marker = right_tokens[0];
    let right_entity = right_tokens[1..].join(" ");
    let left_card = parse_cardinality(left_marker)?;
    let right_card = parse_cardinality(right_marker)?;
    Some((
        left_entity,
        left_card,
        right_card,
        right_entity,
        label.to_owned(),
        dashed,
    ))
}

fn parse_cardinality(token: &str) -> Option<Cardinality> {
    let token = token.trim();
    if token == "||" || token == "| |" {
        return Some(Cardinality::ExactlyOne);
    }
    let has_one_bar = token.contains('|');
    let has_many = token.contains('{') || token.contains('}');
    let has_zero = token.contains('o');
    match (has_many, has_zero) {
        (true, true) => Some(Cardinality::ZeroOrMore),
        (true, false) => Some(Cardinality::OneOrMore),
        (false, true) if has_one_bar => Some(Cardinality::ZeroOrOne),
        _ => None,
    }
}

fn intern(entities: &mut Vec<Entity>, ids: &mut Vec<String>, id: &str) -> Option<usize> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    if let Some(index) = ids.iter().position(|known| known == id) {
        return Some(index);
    }
    if entities.len() >= MAX_ENTITIES {
        return None;
    }
    ids.push(id.to_owned());
    entities.push(Entity {
        id: id.to_owned(),
        attributes: Vec::new(),
        url: None,
        style: NodeStyle::default(),
    });
    Some(entities.len() - 1)
}

fn levels(diagram: &Diagram) -> Vec<usize> {
    let mut indegree = vec![0usize; diagram.entities.len()];
    for relation in &diagram.relations {
        if relation.from != relation.to {
            indegree[relation.to] += 1;
        }
    }
    let mut level = vec![0usize; diagram.entities.len()];
    let mut queue: VecDeque<usize> = (0..diagram.entities.len())
        .filter(|index| indegree[*index] == 0)
        .collect();
    let mut visited = vec![false; diagram.entities.len()];
    while let Some(node) = queue.pop_front() {
        if visited[node] {
            continue;
        }
        visited[node] = true;
        for relation in &diagram.relations {
            if relation.from == node && relation.from != relation.to {
                level[relation.to] = level[relation.to].max(level[node] + 1);
                indegree[relation.to] = indegree[relation.to].saturating_sub(1);
                if indegree[relation.to] == 0 {
                    queue.push_back(relation.to);
                }
            }
        }
    }
    let fallback = level.iter().copied().max().unwrap_or(0) + 1;
    for (index, seen) in visited.iter().enumerate() {
        if !seen {
            level[index] = fallback;
        }
    }
    level
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_entities_attributes_and_relations() {
        let diagram = parse(
            "erDiagram
  CUSTOMER {
    string id PK
    string name
  }
  ORDER {
    string id PK
    int customer_id FK
  }
  CUSTOMER ||--o{ ORDER : places
  ORDER ||..|{ LINE_ITEM : contains",
        )
        .expect("parse");
        assert_eq!(diagram.entities.len(), 3);
        assert_eq!(diagram.entities[0].id, "CUSTOMER");
        assert_eq!(diagram.entities[0].attributes[0], "string id  PK");
        assert_eq!(diagram.relations.len(), 2);
        assert_eq!(diagram.relations[0].from_card, Cardinality::ExactlyOne);
        assert_eq!(diagram.relations[0].to_card, Cardinality::ZeroOrMore);
        assert_eq!(diagram.relations[0].label, "places");
        assert!(!diagram.relations[0].dashed);
        assert!(diagram.relations[1].dashed);
        assert_eq!(diagram.relations[1].to_card, Cardinality::OneOrMore);
    }

    #[test]
    fn parses_entity_classes_and_styles() {
        let diagram = parse(
            "erDiagram\n classDef hot fill:#f8e1e1,stroke:#d33,color:#900\n CUSTOMER ||--o{ ORDER : places\n class CUSTOMER hot\n style ORDER fill:#eef,stroke-width:2px",
        )
        .expect("parse");
        assert_eq!(
            diagram.entities[0].style.fill,
            Some(egui::Color32::from_rgb(0xf8, 0xe1, 0xe1))
        );
        assert_eq!(diagram.entities[1].style.stroke_width, Some(2.0));
        assert!(
            parse("erDiagram\n CUSTOMER ||--o{ ORDER : places\n style MISSING fill:#fff").is_none()
        );
        assert!(
            parse("erDiagram\n CUSTOMER ||--o{ ORDER : places\n style ORDER fill:rgb(1,2,3)")
                .is_none()
        );
    }

    #[test]
    fn parses_click_links() {
        let diagram = parse("erDiagram\n CUSTOMER ||--o{ ORDER : places\n click CUSTOMER \"https://example.com/customer\"\n click ORDER href \"https://example.com/order\"").expect("parse");
        assert_eq!(
            diagram.entities[0].url.as_deref(),
            Some("https://example.com/customer")
        );
        assert_eq!(
            diagram.entities[1].url.as_deref(),
            Some("https://example.com/order")
        );
        assert!(parse(
            "erDiagram\n CUSTOMER ||--o{ ORDER : places\n click CUSTOMER \"javascript:alert(1)\""
        )
        .is_none());
        assert!(parse(
            "erDiagram\n CUSTOMER ||--o{ ORDER : places\n click MISSING \"https://example.com\""
        )
        .is_none());
    }

    #[test]
    fn rejects_unknown_er_lines() {
        assert!(parse(
            "erDiagram
  CUSTOMER ||--o{ ORDER"
        )
        .is_some());
        assert!(parse(
            "erDiagram
  bogus line"
        )
        .is_none());
        assert!(parse(
            "classDiagram
  A <|-- B"
        )
        .is_none());
        assert!(!is_er_diagram(
            "flowchart LR
 A --> B"
        ));
        assert!(is_er_diagram(
            "%% comment
erDiagram
 CUSTOMER ||--o{ ORDER : places"
        ));
    }

    #[test]
    fn cardinality_tokens_cover_all_markers() {
        assert_eq!(parse_cardinality("||"), Some(Cardinality::ExactlyOne));
        assert_eq!(parse_cardinality("|o"), Some(Cardinality::ZeroOrOne));
        assert_eq!(parse_cardinality("o|"), Some(Cardinality::ZeroOrOne));
        assert_eq!(parse_cardinality("}o"), Some(Cardinality::ZeroOrMore));
        assert_eq!(parse_cardinality("o{"), Some(Cardinality::ZeroOrMore));
        assert_eq!(parse_cardinality("}|"), Some(Cardinality::OneOrMore));
        assert_eq!(parse_cardinality("|{"), Some(Cardinality::OneOrMore));
        assert_eq!(parse_cardinality("??"), None);
    }
}
