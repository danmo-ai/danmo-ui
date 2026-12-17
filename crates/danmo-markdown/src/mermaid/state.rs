//! Mermaid state diagram parsing and layout.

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
enum NodeKind {
    State,
    Start,
    End,
}

#[derive(Clone, Debug, PartialEq)]
struct StateNode {
    label: String,
    kind: NodeKind,
    url: Option<String>,
    style: NodeStyle,
}

#[derive(Clone, Debug, PartialEq)]
struct Transition {
    from: usize,
    to: usize,
    label: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Diagram {
    direction: Direction,
    nodes: Vec<StateNode>,
    transitions: Vec<Transition>,
}

const MAX_STATES: usize = 30;
const MAX_TRANSITIONS: usize = 80;

pub(crate) fn is_state_diagram(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| {
            line.eq_ignore_ascii_case("stateDiagram")
                || line.eq_ignore_ascii_case("stateDiagram-v2")
        })
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let diagram = parse(source)?;
    if diagram.nodes.is_empty() {
        return None;
    }
    paint(ui, theme, &diagram);
    Some("state · 状态布局")
}

fn paint(ui: &mut Ui, theme: &Theme, diagram: &Diagram) {
    let font = theme.font_id(TextRole::Caption);
    let edge_font = theme.small_font();
    let height = 34.0;
    let pseudo = 18.0;
    let gap = 44.0;
    let horizontal_gap = 40.0;

    let labels: Vec<Option<_>> = diagram
        .nodes
        .iter()
        .map(|node| {
            (node.kind == NodeKind::State).then(|| {
                ui.painter().layout_no_wrap(
                    node.label.clone(),
                    font.clone(),
                    node.style.color.unwrap_or(theme.palette.label_primary),
                )
            })
        })
        .collect();
    let widths: Vec<f32> = diagram
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| match node.kind {
            NodeKind::State => (labels[index]
                .as_ref()
                .map_or(56.0, |galley| galley.size().x)
                + 32.0)
                .clamp(84.0, 200.0),
            NodeKind::Start | NodeKind::End => pseudo,
        })
        .collect();
    let heights: Vec<f32> = diagram
        .nodes
        .iter()
        .map(|node| match node.kind {
            NodeKind::State => height,
            NodeKind::Start | NodeKind::End => pseudo,
        })
        .collect();

    let levels = levels(diagram);
    let level_count = levels.iter().copied().max().unwrap_or(0) + 1;
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); level_count];
    for (index, level) in levels.iter().enumerate() {
        buckets[*level].push(index);
    }
    let mut positions = vec![Vec2::ZERO; diagram.nodes.len()];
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
                x += column_w + gap * 1.6;
            }
            total.x = (x - gap * 1.6).max(0.0);
        }
    }
    let size = Vec2::new(total.x.max(140.0) + 8.0, total.y.max(80.0) + 8.0);

    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-state-diagram")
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

            for transition in &diagram.transitions {
                if transition.from == transition.to {
                    let from = rects[transition.from];
                    let top = Pos2::new(from.right(), from.center().y - 5.0);
                    let bottom = Pos2::new(from.right(), from.center().y + 5.0);
                    let loop_x = from.right() + 26.0;
                    let points = [
                        top,
                        Pos2::new(loop_x, top.y),
                        Pos2::new(loop_x, bottom.y),
                        bottom,
                    ];
                    let stroke = Stroke::new(1.3, theme.palette.accent);
                    for pair in points.windows(2) {
                        painter.line_segment([pair[0], pair[1]], stroke);
                    }
                    arrow_head(painter, bottom, Vec2::new(-1.0, 0.0), theme.palette.accent);
                    if !transition.label.is_empty() {
                        let galley = painter.layout_no_wrap(
                            transition.label.clone(),
                            edge_font.clone(),
                            theme.palette.label_secondary,
                        );
                        painter.galley(
                            Pos2::new(loop_x + 8.0, from.center().y - galley.size().y / 2.0),
                            galley,
                            theme.palette.label_secondary,
                        );
                    }
                    continue;
                }
                let start = rect_edge(rects[transition.from], rects[transition.to].center());
                let end = rect_edge(rects[transition.to], rects[transition.from].center());
                painter.line_segment([start, end], Stroke::new(1.3, theme.palette.accent));
                let direction = (end - start).normalized();
                arrow_head(painter, end, direction, theme.palette.accent);
                if !transition.label.is_empty() {
                    let galley = painter.layout_no_wrap(
                        transition.label.clone(),
                        edge_font.clone(),
                        theme.palette.label_secondary,
                    );
                    let mid = start + (end - start) * 0.5;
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

            for (index, state_rect) in rects.iter().enumerate() {
                let state = &diagram.nodes[index];
                let mut highlighted = false;
                if state.kind == NodeKind::State {
                    if let Some(url) = &state.url {
                        let id = ui.scope_id().with(("danmo-mermaid-state-link", index));
                        let response = ui
                            .interact(*state_rect, id, Sense::click())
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
                                format!("{}（{}）", state.label, url),
                            )
                        });
                        highlighted = response.hovered() || response.has_focus();
                    }
                }
                match state.kind {
                    NodeKind::State => {
                        painter.rect_filled(
                            *state_rect,
                            CornerRadius::same(theme.radius.control),
                            state.style.fill.unwrap_or(if highlighted {
                                theme.palette.accent_surface
                            } else {
                                theme.palette.surface_inset
                            }),
                        );
                        painter.rect_stroke(
                            *state_rect,
                            CornerRadius::same(theme.radius.control),
                            Stroke::new(
                                state
                                    .style
                                    .stroke_width
                                    .unwrap_or(if highlighted { 1.5 } else { 1.0 })
                                    .clamp(0.5, 6.0),
                                state.style.stroke.unwrap_or(if highlighted {
                                    theme.palette.accent
                                } else {
                                    theme.palette.accent_border
                                }),
                            ),
                            egui::StrokeKind::Inside,
                        );
                        if let Some(Some(galley)) = labels.get(index) {
                            painter.galley(
                                Pos2::new(
                                    state_rect.left() + 16.0,
                                    state_rect.center().y - galley.size().y / 2.0,
                                ),
                                galley.clone(),
                                theme.palette.label_primary,
                            );
                        }
                    }
                    NodeKind::Start => {
                        painter.circle_filled(state_rect.center(), 7.0, theme.palette.accent);
                    }
                    NodeKind::End => {
                        painter.circle_stroke(
                            state_rect.center(),
                            8.0,
                            Stroke::new(1.5, theme.palette.accent),
                        );
                        painter.circle_filled(state_rect.center(), 4.5, theme.palette.accent);
                    }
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
    if rect.width() <= 20.0 && rect.height() <= 20.0 {
        // Pseudo states are drawn as circles, so use the actual circle radius.
        let radius = rect.width().min(rect.height()) / 2.0;
        return center + delta.normalized() * radius;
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

fn arrow_head(painter: &egui::Painter, tip: Pos2, direction: Vec2, color: egui::Color32) {
    let normal = Vec2::new(-direction.y, direction.x);
    let back = tip - direction * 7.0;
    painter.add(egui::Shape::convex_polygon(
        vec![tip, back + normal * 4.0, back - normal * 4.0],
        color,
        Stroke::NONE,
    ));
}

fn parse(source: &str) -> Option<Diagram> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    if !header.eq_ignore_ascii_case("stateDiagram")
        && !header.eq_ignore_ascii_case("stateDiagram-v2")
    {
        return None;
    }
    let mut direction = Direction::TopDown;
    let mut nodes: Vec<StateNode> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let mut transitions: Vec<Transition> = Vec::new();
    let mut clicks: Vec<(String, String)> = Vec::new();
    let mut class_defs: Vec<(String, String)> = Vec::new();
    let mut class_assignments: Vec<(Vec<String>, String)> = Vec::new();
    let mut node_styles: Vec<(String, String)> = Vec::new();

    for line in lines {
        let lower = line.to_ascii_lowercase();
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
            if clicks.len() >= MAX_STATES || clicks.iter().any(|(known, _)| *known == id) {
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
        if lower.starts_with("note ") {
            continue;
        }
        if line == "}" || line.ends_with('{') {
            return None;
        }
        if let Some(rest) = line.strip_prefix("state ") {
            let body = rest.trim();
            if body.contains('{') || body.contains("<<") {
                return None;
            }
            if let Some(quote_start) = body.find('"') {
                let after = &body[quote_start + 1..];
                let quote_end = after.find('"')?;
                let label = after[..quote_end].trim();
                let alias_part = after[quote_end + 1..].trim();
                let id = alias_part.strip_prefix("as ")?.trim();
                if id.is_empty() || label.is_empty() {
                    return None;
                }
                intern(&mut nodes, &mut ids, id, label, NodeKind::State)?;
            } else {
                intern(&mut nodes, &mut ids, body, body, NodeKind::State)?;
            }
            continue;
        }
        if let Some((left, right, label)) = split_transition(line) {
            let from = intern_special(&mut nodes, &mut ids, left, true)?;
            let to = intern_special(&mut nodes, &mut ids, right, false)?;
            transitions.push(Transition { from, to, label });
            if nodes.len() > MAX_STATES || transitions.len() > MAX_TRANSITIONS {
                return None;
            }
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
            merge_node_style(&mut nodes[index].style, defined);
        }
    }
    for (id, raw) in node_styles {
        let index = ids.iter().position(|known| *known == id)?;
        apply_node_style(&mut nodes[index].style, &raw)?;
    }
    for (id, url) in clicks {
        let index = ids.iter().position(|known| *known == id)?;
        nodes[index].url = Some(url);
    }
    if nodes.is_empty() {
        return None;
    }
    Some(Diagram {
        direction,
        nodes,
        transitions,
    })
}

fn split_transition(line: &str) -> Option<(&str, &str, String)> {
    let (head, label) = match line.find(':') {
        Some(position) => (&line[..position], line[position + 1..].trim()),
        None => (line, ""),
    };
    let position = head.find("-->")?;
    let from = head[..position].trim();
    let to = head[position + 3..].trim();
    if from.is_empty() || to.is_empty() {
        return None;
    }
    Some((from, to, label.to_owned()))
}

fn intern_special(
    nodes: &mut Vec<StateNode>,
    ids: &mut Vec<String>,
    id: &str,
    is_source: bool,
) -> Option<usize> {
    if id == "[*]" {
        let key = if is_source { "__start__" } else { "__end__" };
        let kind = if is_source {
            NodeKind::Start
        } else {
            NodeKind::End
        };
        let label = if is_source { "start" } else { "end" };
        return intern(nodes, ids, key, label, kind);
    }
    intern(nodes, ids, id, id, NodeKind::State)
}

fn intern(
    nodes: &mut Vec<StateNode>,
    ids: &mut Vec<String>,
    id: &str,
    label: &str,
    kind: NodeKind,
) -> Option<usize> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    if let Some(index) = ids.iter().position(|known| known == id) {
        return Some(index);
    }
    if nodes.len() >= MAX_STATES {
        return None;
    }
    ids.push(id.to_owned());
    nodes.push(StateNode {
        label: label.trim().to_owned(),
        kind,
        url: None,
        style: NodeStyle::default(),
    });
    Some(nodes.len() - 1)
}

fn levels(diagram: &Diagram) -> Vec<usize> {
    let mut indegree = vec![0usize; diagram.nodes.len()];
    for transition in &diagram.transitions {
        if transition.from != transition.to {
            indegree[transition.to] += 1;
        }
    }
    let mut level = vec![0usize; diagram.nodes.len()];
    let mut queue: VecDeque<usize> = (0..diagram.nodes.len())
        .filter(|index| indegree[*index] == 0)
        .collect();
    let mut visited = vec![false; diagram.nodes.len()];
    while let Some(node) = queue.pop_front() {
        if visited[node] {
            continue;
        }
        visited[node] = true;
        for transition in &diagram.transitions {
            if transition.from == node && transition.from != transition.to {
                level[transition.to] = level[transition.to].max(level[node] + 1);
                indegree[transition.to] = indegree[transition.to].saturating_sub(1);
                if indegree[transition.to] == 0 {
                    queue.push_back(transition.to);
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
    fn parses_states_transitions_and_pseudo_states() {
        let diagram = parse(
            "stateDiagram-v2
  direction LR
  state \"等待中\" as Idle
  [*] --> Idle
  Idle --> Running : start
  Running --> Idle : stop
  Running --> [*]",
        )
        .expect("parse");
        assert_eq!(diagram.direction, Direction::LeftToRight);
        assert_eq!(diagram.nodes.len(), 4);
        assert_eq!(diagram.nodes[0].label, "等待中");
        assert_eq!(diagram.nodes[1].kind, NodeKind::Start);
        assert_eq!(diagram.nodes[3].kind, NodeKind::End);
        assert_eq!(diagram.transitions.len(), 4);
        assert_eq!(diagram.transitions[1].label, "start");
    }

    #[test]
    fn implicit_states_and_self_transition() {
        let diagram = parse(
            "stateDiagram
 A --> B : go
 B --> B : retry",
        )
        .expect("parse");
        assert_eq!(diagram.nodes.len(), 2);
        assert_eq!(diagram.transitions[1].from, diagram.transitions[1].to);
    }

    #[test]
    fn parses_state_classes_and_styles() {
        let diagram = parse(
            "stateDiagram-v2\n classDef hot fill:#f8e1e1,stroke:#d33,color:#900\n [*] --> Draft\n Draft --> Done\n class Draft hot\n style Done fill:#eef,stroke-width:2px",
        )
        .expect("parse");
        let draft = diagram
            .nodes
            .iter()
            .find(|node| node.label == "Draft")
            .expect("draft");
        let done = diagram
            .nodes
            .iter()
            .find(|node| node.label == "Done")
            .expect("done");
        assert_eq!(
            draft.style.fill,
            Some(egui::Color32::from_rgb(0xf8, 0xe1, 0xe1))
        );
        assert_eq!(done.style.stroke_width, Some(2.0));
        assert!(parse("stateDiagram-v2\n Draft\n style Missing fill:#fff").is_none());
        assert!(parse("stateDiagram-v2\n Draft\n style Draft fill:rgb(1,2,3)").is_none());
    }

    #[test]
    fn parses_click_links() {
        let diagram = parse("stateDiagram-v2\n [*] --> Draft\n Draft --> Done\n click Draft \"https://example.com/draft\"\n click Done href \"https://example.com/done\"").expect("parse");
        let draft = diagram
            .nodes
            .iter()
            .find(|node| node.label == "Draft")
            .expect("draft");
        let done = diagram
            .nodes
            .iter()
            .find(|node| node.label == "Done")
            .expect("done");
        assert_eq!(draft.url.as_deref(), Some("https://example.com/draft"));
        assert_eq!(done.url.as_deref(), Some("https://example.com/done"));
        assert!(parse("stateDiagram-v2\n Draft\n click Draft \"javascript:alert(1)\"").is_none());
        assert!(parse("stateDiagram-v2\n Draft\n click Missing \"https://example.com\"").is_none());
    }

    #[test]
    fn rejects_unsupported_state_syntax() {
        assert!(parse(
            "stateDiagram-v2
 state Composite {
 A --> B
 }"
        )
        .is_none());
        assert!(parse(
            "classDiagram
 A <|-- B"
        )
        .is_none());
        assert!(parse(
            "stateDiagram-v2
 bogus -->"
        )
        .is_none());
        assert!(!is_state_diagram(
            "flowchart LR
 A --> B"
        ));
        assert!(is_state_diagram(
            "%% x
stateDiagram-v2
 [*] --> A"
        ));
    }
}
