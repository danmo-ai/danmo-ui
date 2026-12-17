//! Mermaid class diagram parsing and layout.

use std::collections::VecDeque;

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{apply_node_style, merge_node_style, parse_node_style, NodeStyle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    TopDown,
    LeftToRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RelationKind {
    Inheritance,
    Realization,
    Composition,
    Aggregation,
    Association,
    Dependency,
    Link,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Marker {
    None,
    HollowTriangle,
    FilledDiamond,
    HollowDiamond,
    OpenArrow,
}

impl RelationKind {
    fn dashed(self) -> bool {
        matches!(self, Self::Realization | Self::Dependency)
    }

    /// Marker end relative to the layout edge (left -> right in source order).
    fn marker(self) -> (Marker, bool) {
        match self {
            Self::Inheritance | Self::Realization => (Marker::HollowTriangle, true),
            Self::Composition => (Marker::FilledDiamond, true),
            Self::Aggregation => (Marker::HollowDiamond, true),
            Self::Association | Self::Dependency => (Marker::OpenArrow, false),
            Self::Link => (Marker::None, false),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Class {
    id: String,
    annotation: Option<String>,
    members: Vec<String>,
    url: Option<String>,
    style: NodeStyle,
}

#[derive(Clone, Debug, PartialEq)]
struct Relation {
    from: usize,
    to: usize,
    kind: RelationKind,
    label: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Diagram {
    direction: Direction,
    classes: Vec<Class>,
    relations: Vec<Relation>,
}

const MAX_CLASSES: usize = 24;
const MAX_MEMBERS: usize = 12;
const MAX_RELATIONS: usize = 64;

pub(crate) fn is_class_diagram(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| line.eq_ignore_ascii_case("classDiagram"))
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let diagram = parse(source)?;
    if diagram.classes.is_empty() {
        return None;
    }
    paint(ui, theme, &diagram);
    Some("class · 类图布局")
}

fn paint(ui: &mut Ui, theme: &Theme, diagram: &Diagram) {
    let name_font = theme.font_id(TextRole::Caption);
    let member_font = theme.small_font();
    let header_height = 30.0;
    let member_height = 18.0;
    let gap = 44.0;
    let horizontal_gap = 36.0;

    let name_galleys: Vec<_> = diagram
        .classes
        .iter()
        .map(|class| {
            let label = match class.annotation.as_deref() {
                Some(annotation) if !annotation.is_empty() => {
                    format!("{}  «{}»", class.id, annotation)
                }
                _ => class.id.clone(),
            };
            ui.painter().layout_no_wrap(
                label,
                name_font.clone(),
                class.style.color.unwrap_or(theme.palette.label_primary),
            )
        })
        .collect();
    let member_galleys: Vec<Vec<_>> = diagram
        .classes
        .iter()
        .map(|class| {
            class
                .members
                .iter()
                .map(|member| {
                    ui.painter().layout_no_wrap(
                        member.clone(),
                        member_font.clone(),
                        class.style.color.unwrap_or(theme.palette.label_secondary),
                    )
                })
                .collect()
        })
        .collect();
    let widths: Vec<f32> = diagram
        .classes
        .iter()
        .enumerate()
        .map(|(index, _class)| {
            let name_w = name_galleys[index].size().x + 32.0;
            let member_w = member_galleys[index]
                .iter()
                .map(|galley| galley.size().x + 24.0)
                .fold(0.0, f32::max);
            name_w.max(member_w).clamp(110.0, 240.0)
        })
        .collect();
    let heights: Vec<f32> = diagram
        .classes
        .iter()
        .map(|class| {
            if class.members.is_empty() {
                header_height
            } else {
                header_height + 8.0 + class.members.len() as f32 * member_height + 4.0
            }
        })
        .collect();

    let levels = levels(diagram);
    let level_count = levels.iter().copied().max().unwrap_or(0) + 1;
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); level_count];
    for (index, level) in levels.iter().enumerate() {
        buckets[*level].push(index);
    }
    let mut positions = vec![Vec2::ZERO; diagram.classes.len()];
    let mut total = Vec2::ZERO;
    match diagram.direction {
        Direction::TopDown => {
            let mut y = 0.0;
            for bucket in &buckets {
                let mut x = 0.0;
                let mut row_h = 0.0_f32;
                for index in bucket {
                    positions[*index] = Vec2::new(x, y);
                    x += widths[*index] + horizontal_gap;
                    row_h = row_h.max(heights[*index]);
                }
                total.x = total.x.max((x - horizontal_gap).max(0.0));
                y += row_h + gap;
            }
            total.y = (y - gap).max(0.0);
        }
        Direction::LeftToRight => {
            let mut x = 0.0;
            for bucket in &buckets {
                let mut y = 0.0;
                let mut column_w = 0.0_f32;
                for index in bucket {
                    positions[*index] = Vec2::new(x, y);
                    y += heights[*index] + gap * 0.6;
                    column_w = column_w.max(widths[*index] + 120.0);
                }
                total.y = total.y.max((y - gap * 0.6).max(0.0));
                x += column_w;
            }
            total.x = (x - 120.0).max(0.0);
        }
    }
    let size = Vec2::new(total.x.max(140.0) + 8.0, total.y.max(60.0) + 8.0);

    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-class-diagram")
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
                if relation.kind.dashed() {
                    dashed_line(painter, start, end, Stroke::new(1.3, theme.palette.accent));
                } else {
                    painter.line_segment([start, end], Stroke::new(1.3, theme.palette.accent));
                }
                let (marker, at_start) = relation.kind.marker();
                match marker {
                    Marker::None => {}
                    Marker::HollowTriangle => {
                        let anchor = if at_start { start } else { end };
                        let toward = if at_start {
                            (start - end).normalized()
                        } else {
                            (end - start).normalized()
                        };
                        hollow_triangle(painter, anchor, toward, theme);
                    }
                    Marker::FilledDiamond => {
                        let anchor = if at_start { start } else { end };
                        let toward = if at_start {
                            (start - end).normalized()
                        } else {
                            (end - start).normalized()
                        };
                        diamond(painter, anchor, toward, theme, true);
                    }
                    Marker::HollowDiamond => {
                        let anchor = if at_start { start } else { end };
                        let toward = if at_start {
                            (start - end).normalized()
                        } else {
                            (end - start).normalized()
                        };
                        diamond(painter, anchor, toward, theme, false);
                    }
                    Marker::OpenArrow => {
                        let (anchor, direction) = if at_start {
                            (start, (start - end).normalized())
                        } else {
                            (end, (end - start).normalized())
                        };
                        open_arrow(painter, anchor, direction, theme);
                    }
                }
                if !relation.label.is_empty() {
                    let galley = painter.layout_no_wrap(
                        relation.label.clone(),
                        member_font.clone(),
                        theme.palette.label_secondary,
                    );
                    let mid = start + (end - start) * 0.5;
                    let delta = end - start;
                    let direction = delta.normalized();
                    let normal = Vec2::new(-direction.y, direction.x);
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

            for (index, class_rect) in rects.iter().enumerate() {
                let class = &diagram.classes[index];
                let mut highlighted = false;
                if let Some(url) = &class.url {
                    let id = ui.scope_id().with(("danmo-mermaid-class-link", index));
                    let response = ui
                        .interact(*class_rect, id, Sense::click())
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
                            format!("{}（{}）", class.id, url),
                        )
                    });
                    highlighted = response.hovered() || response.has_focus();
                }
                painter.rect_filled(
                    *class_rect,
                    CornerRadius::same(theme.radius.control),
                    class.style.fill.unwrap_or(if highlighted {
                        theme.palette.accent_surface
                    } else {
                        theme.palette.surface_inset
                    }),
                );
                let header = Rect::from_min_size(
                    class_rect.min,
                    Vec2::new(class_rect.width(), header_height),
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
                    class.style.fill.unwrap_or(if highlighted {
                        theme.palette.accent_tint
                    } else {
                        theme.palette.accent_surface
                    }),
                );
                if !class.members.is_empty() {
                    painter.line_segment(
                        [
                            Pos2::new(class_rect.left(), class_rect.top() + header_height),
                            Pos2::new(class_rect.right(), class_rect.top() + header_height),
                        ],
                        Stroke::new(1.0, theme.palette.border_subtle),
                    );
                }
                painter.rect_stroke(
                    *class_rect,
                    CornerRadius::same(theme.radius.control),
                    Stroke::new(
                        class
                            .style
                            .stroke_width
                            .unwrap_or(if highlighted { 1.5 } else { 1.0 })
                            .clamp(0.5, 6.0),
                        class.style.stroke.unwrap_or(if highlighted {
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
                        class_rect.left() + 12.0,
                        class_rect.top() + (header_height - name.size().y) / 2.0,
                    ),
                    name.clone(),
                    theme.palette.label_primary,
                );
                let mut y = class_rect.top() + header_height + 8.0;
                for member in &member_galleys[index] {
                    painter.galley(
                        Pos2::new(class_rect.left() + 12.0, y),
                        member.clone(),
                        theme.palette.label_secondary,
                    );
                    y += member_height;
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

fn hollow_triangle(painter: &egui::Painter, anchor: Pos2, toward: Vec2, theme: &Theme) {
    let normal = Vec2::new(-toward.y, toward.x);
    let base = anchor - toward * 12.0;
    painter.add(egui::Shape::convex_polygon(
        vec![anchor, base + normal * 6.0, base - normal * 6.0],
        theme.palette.surface_inset,
        Stroke::new(1.3, theme.palette.accent),
    ));
}

fn diamond(painter: &egui::Painter, anchor: Pos2, toward: Vec2, theme: &Theme, filled: bool) {
    let normal = Vec2::new(-toward.y, toward.x);
    let middle = anchor - toward * 8.0;
    let back = anchor - toward * 16.0;
    let points = vec![anchor, middle + normal * 4.0, back, middle - normal * 4.0];
    if filled {
        painter.add(egui::Shape::convex_polygon(
            points,
            theme.palette.accent,
            Stroke::NONE,
        ));
    } else {
        painter.add(egui::Shape::convex_polygon(
            points,
            theme.palette.surface_inset,
            Stroke::new(1.3, theme.palette.accent),
        ));
    }
}

fn open_arrow(painter: &egui::Painter, anchor: Pos2, direction: Vec2, theme: &Theme) {
    let normal = Vec2::new(-direction.y, direction.x);
    let back = anchor - direction * 9.0;
    let stroke = Stroke::new(1.4, theme.palette.accent);
    painter.line_segment([anchor, back + normal * 4.5], stroke);
    painter.line_segment([anchor, back - normal * 4.5], stroke);
}

fn parse(source: &str) -> Option<Diagram> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    if !header.eq_ignore_ascii_case("classDiagram") {
        return None;
    }
    let mut direction = Direction::TopDown;
    let mut classes: Vec<Class> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let mut relations: Vec<Relation> = Vec::new();
    let mut clicks: Vec<(String, String)> = Vec::new();
    let mut class_defs: Vec<(String, String)> = Vec::new();
    let mut class_assignments: Vec<(Vec<String>, String)> = Vec::new();
    let mut node_styles: Vec<(String, String)> = Vec::new();
    let mut open_class: Option<usize> = None;

    for line in lines {
        let lower = line.to_ascii_lowercase();
        if let Some(index) = open_class {
            if line == "}" {
                open_class = None;
                continue;
            }
            if line.starts_with("<<") {
                let annotation = line.trim_start_matches("<<").trim_end_matches(">>").trim();
                if !annotation.is_empty() {
                    classes[index].annotation = Some(annotation.to_owned());
                }
                continue;
            }
            if line.starts_with("note ") || line.starts_with("style ") {
                continue;
            }
            let member = line.trim_end_matches(';').trim();
            if !member.is_empty() {
                if classes[index].members.len() >= MAX_MEMBERS {
                    return None;
                }
                classes[index].members.push(member.to_owned());
            }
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
        if let Some(rest) = line.strip_prefix("click ") {
            let (id, url) = super::parse_click(rest)?;
            if clicks.len() >= MAX_CLASSES || clicks.iter().any(|(known, _)| *known == id) {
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
        if let Some(rest) = line.strip_prefix("cssClass ") {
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
        if lower.starts_with("note ") || lower.starts_with("link ") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("class ") {
            let mut body = rest.trim();
            if let Some(position) = body.find(":::") {
                body = body[..position].trim();
            }
            let mut opens = false;
            if let Some(position) = body.find('{') {
                let after = body[position + 1..].trim();
                if after.is_empty() {
                    opens = true;
                } else {
                    // Single-line class block: collect members separated by ';' or '}'.
                    let inner = after.trim_end_matches('}').trim();
                    if !after.ends_with('}') {
                        opens = true;
                    }
                    let id = body[..position].trim();
                    let index = intern(&mut classes, &mut ids, id)?;
                    for member in inner.split(';') {
                        let member = member.trim();
                        if !member.is_empty() {
                            if classes[index].members.len() >= MAX_MEMBERS {
                                return None;
                            }
                            classes[index].members.push(member.to_owned());
                        }
                    }
                    if opens {
                        open_class = Some(index);
                    }
                    continue;
                }
            }
            let id = if body.contains('{') {
                body[..body.find('{').unwrap_or(body.len())].trim()
            } else {
                body.trim()
            };
            if id.is_empty() {
                return None;
            }
            let index = intern(&mut classes, &mut ids, id)?;
            if opens || body.ends_with('{') {
                open_class = Some(index);
            }
            continue;
        }
        if line == "}" {
            continue;
        }
        if let Some(relation) = parse_relation(line) {
            let from = intern(&mut classes, &mut ids, relation.0)?;
            let to = intern(&mut classes, &mut ids, relation.1)?;
            relations.push(Relation {
                from,
                to,
                kind: relation.2,
                label: relation.3.to_owned(),
            });
            if relations.len() > MAX_RELATIONS {
                return None;
            }
            continue;
        }
        if lower.starts_with("namespace ") || lower.starts_with("end namespace") {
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
            merge_node_style(&mut classes[index].style, defined);
        }
    }
    for (id, raw) in node_styles {
        let index = ids.iter().position(|known| *known == id)?;
        apply_node_style(&mut classes[index].style, &raw)?;
    }
    for (id, url) in clicks {
        let index = ids.iter().position(|known| *known == id)?;
        classes[index].url = Some(url);
    }
    if classes.is_empty() || classes.len() > MAX_CLASSES || open_class.is_some() {
        return None;
    }
    Some(Diagram {
        direction,
        classes,
        relations,
    })
}

fn parse_relation(line: &str) -> Option<(&str, &str, RelationKind, &str)> {
    let (head, label) = match line.find(':') {
        Some(position) => (&line[..position], line[position + 1..].trim()),
        None => (line, ""),
    };
    const RELATIONS: [(&str, RelationKind); 9] = [
        ("<|--", RelationKind::Inheritance),
        ("<|..", RelationKind::Realization),
        ("*--", RelationKind::Composition),
        ("o--", RelationKind::Aggregation),
        ("<--", RelationKind::Association),
        ("-->", RelationKind::Association),
        ("..>", RelationKind::Dependency),
        ("--", RelationKind::Link),
        ("..", RelationKind::Link),
    ];
    let mut best: Option<(usize, usize, RelationKind)> = None;
    for (token, kind) in RELATIONS {
        if let Some(position) = head.find(token) {
            if best.is_none_or(|(best_pos, _, _)| position < best_pos) {
                best = Some((position, token.len(), kind));
            }
        }
    }
    let (position, length, kind) = best?;
    let from = head[..position].trim();
    let to = head[position + length..].trim();
    let to = to.trim_matches('"').trim();
    if from.is_empty() || to.is_empty() {
        return None;
    }
    Some((from, to, kind, label))
}

fn intern(classes: &mut Vec<Class>, ids: &mut Vec<String>, id: &str) -> Option<usize> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    if let Some(index) = ids.iter().position(|known| known == id) {
        return Some(index);
    }
    if classes.len() >= MAX_CLASSES {
        return None;
    }
    ids.push(id.to_owned());
    classes.push(Class {
        id: id.to_owned(),
        annotation: None,
        members: Vec::new(),
        url: None,
        style: NodeStyle::default(),
    });
    Some(classes.len() - 1)
}

fn levels(diagram: &Diagram) -> Vec<usize> {
    let mut indegree = vec![0usize; diagram.classes.len()];
    for relation in &diagram.relations {
        if relation.from != relation.to {
            indegree[relation.to] += 1;
        }
    }
    let mut level = vec![0usize; diagram.classes.len()];
    let mut queue: VecDeque<usize> = (0..diagram.classes.len())
        .filter(|index| indegree[*index] == 0)
        .collect();
    let mut visited = vec![false; diagram.classes.len()];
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
    fn parses_classes_members_and_relations() {
        let diagram = parse(
            "classDiagram
  direction LR
  class Animal {
    +String name
    +eat()
  }
  class Dog
  Animal <|-- Dog
  Dog --> Food : likes
  Dog *-- Toy : owns",
        )
        .expect("parse");
        assert_eq!(diagram.direction, Direction::LeftToRight);
        assert_eq!(diagram.classes.len(), 4);
        assert_eq!(diagram.classes[0].id, "Animal");
        assert_eq!(diagram.classes[0].members, vec!["+String name", "+eat()"]);
        assert_eq!(diagram.relations.len(), 3);
        assert_eq!(diagram.relations[0].kind, RelationKind::Inheritance);
        assert_eq!(diagram.relations[1].kind, RelationKind::Association);
        assert_eq!(diagram.relations[1].label, "likes");
        assert_eq!(diagram.relations[2].kind, RelationKind::Composition);
        assert_eq!(levels(&diagram), vec![0, 1, 2, 2]);
    }

    #[test]
    fn parses_class_and_node_styles() {
        let diagram = parse(
            "classDiagram\n classDef hot fill:#f8e1e1,stroke:#d33,color:#900\n class Service\n Service --> Repo\n cssClass Service hot\n style Repo fill:#eef,stroke-width:2px",
        )
        .expect("parse");
        assert_eq!(
            diagram.classes[0].style.fill,
            Some(egui::Color32::from_rgb(0xf8, 0xe1, 0xe1))
        );
        assert_eq!(
            diagram.classes[0].style.color,
            Some(egui::Color32::from_rgb(0x99, 0x00, 0x00))
        );
        assert_eq!(diagram.classes[1].style.stroke_width, Some(2.0));
        assert!(parse("classDiagram\n class Service\n style Missing fill:#fff").is_none());
        assert!(parse("classDiagram\n class Service\n style Service fill:rgb(1,2,3)").is_none());
    }

    #[test]
    fn parses_click_links() {
        let diagram = parse("classDiagram\n class Service\n Service --> Repo\n click Service \"https://example.com/service\"\n click Repo href \"https://example.com/repo\"").expect("parse");
        assert_eq!(
            diagram.classes[0].url.as_deref(),
            Some("https://example.com/service")
        );
        assert_eq!(
            diagram.classes[1].url.as_deref(),
            Some("https://example.com/repo")
        );
        assert!(
            parse("classDiagram\n class Service\n click Service \"javascript:alert(1)\"").is_none()
        );
        assert!(
            parse("classDiagram\n class Service\n click Missing \"https://example.com\"").is_none()
        );
    }

    #[test]
    fn parses_class_annotations() {
        let diagram = parse(
            "classDiagram
 class Shape {
   <<interface>>
   +area()
 }
 Shape <|-- Circle",
        )
        .expect("parse");
        assert_eq!(diagram.classes[0].annotation.as_deref(), Some("interface"));
        assert_eq!(diagram.classes[0].members, vec!["+area()"]);
        assert_eq!(diagram.classes[1].annotation, None);
    }

    #[test]
    fn parses_inline_members_and_implicit_classes() {
        let diagram = parse(
            "classDiagram
 class Foo { +int x; +bar() }
 Foo --> Bar",
        )
        .expect("parse");
        assert_eq!(diagram.classes[0].id, "Foo");
        assert_eq!(diagram.classes[0].members, vec!["+int x", "+bar()"]);
        assert_eq!(diagram.classes[1].id, "Bar");
        assert_eq!(diagram.relations.len(), 1);
    }

    #[test]
    fn rejects_unknown_lines() {
        assert!(parse(
            "classDiagram
  Foo --> Bar
  bogus ???"
        )
        .is_none());
        assert!(parse(
            "sequenceDiagram
 A->>B: hi"
        )
        .is_none());
        assert!(!is_class_diagram(
            "flowchart LR
 A-->B"
        ));
        assert!(is_class_diagram(
            "%% comment
classDiagram
 A <|-- B"
        ));
    }
}
