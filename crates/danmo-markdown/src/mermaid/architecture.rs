//! Mermaid architecture-beta diagram parsing and rendering.

use std::collections::HashMap;

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{link_interaction, DiagramDirectives, NodeStyle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Port {
    Left,
    Right,
    Top,
    Bottom,
}

impl Port {
    fn parse(token: &str) -> Option<Self> {
        match token.trim().to_ascii_uppercase().as_str() {
            "L" => Some(Self::Left),
            "R" => Some(Self::Right),
            "T" => Some(Self::Top),
            "B" => Some(Self::Bottom),
            _ => None,
        }
    }

    fn direction(self) -> Vec2 {
        match self {
            Self::Left => Vec2::new(-1.0, 0.0),
            Self::Right => Vec2::new(1.0, 0.0),
            Self::Top => Vec2::new(0.0, -1.0),
            Self::Bottom => Vec2::new(0.0, 1.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Node {
    id: String,
    label: String,
    icon: Option<String>,
    group: Option<String>,
    junction: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Group {
    id: String,
    label: String,
    icon: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Edge {
    from: String,
    from_port: Port,
    to: String,
    to_port: Port,
}

#[derive(Clone, Debug, PartialEq)]
struct Architecture {
    groups: Vec<Group>,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

const MAX_GROUPS: usize = 12;
const MAX_NODES: usize = 48;
const MAX_EDGES: usize = 96;
const CARD_WIDTH: f32 = 136.0;
const CARD_HEIGHT: f32 = 48.0;
const NODE_GAP: f32 = 14.0;
const GROUP_PADDING: f32 = 12.0;
const GROUP_HEADER: f32 = 22.0;

pub(crate) fn is_architecture(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| {
            line.split_whitespace().next().is_some_and(|first| {
                first.eq_ignore_ascii_case("architecture-beta")
                    || first.eq_ignore_ascii_case("architecture")
            })
        })
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let architecture = parse(source)?;
    paint(ui, theme, &architecture);
    Some("architecture · 架构布局")
}

fn trim_quotes(text: &str) -> &str {
    let text = text.trim();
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

fn parse_parenthesized(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    let rest = text.strip_prefix('(')?;
    let end = rest.find(')')?;
    let value = rest[..end].trim();
    if value.is_empty() {
        return None;
    }
    Some((trim_quotes(value).to_owned(), &rest[end + 1..]))
}

fn parse_bracketed(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    let rest = text.strip_prefix('[')?;
    let end = rest.find(']')?;
    let value = trim_quotes(rest[..end].trim());
    if value.is_empty() {
        return None;
    }
    Some((value.to_owned(), &rest[end + 1..]))
}

fn parse_node_header(content: &str) -> Option<(String, Option<String>, String, Option<String>)> {
    let content = content.trim();
    let open = content.find('(').or_else(|| content.find('['));
    let id_end = open.unwrap_or_else(|| content.find(char::is_whitespace).unwrap_or(content.len()));
    let id = trim_quotes(content[..id_end].trim());
    if id.is_empty() || id.contains(char::is_whitespace) {
        return None;
    }
    let mut rest = content[id_end..].trim_start();
    let mut icon = None;
    if rest.starts_with('(') {
        let (value, after) = parse_parenthesized(rest)?;
        icon = Some(value);
        rest = after.trim_start();
    }
    let mut label = id.to_owned();
    if rest.starts_with('[') {
        let (value, after) = parse_bracketed(rest)?;
        label = value;
        rest = after.trim_start();
    }
    let group = if rest.is_empty() {
        None
    } else {
        let rest = rest.strip_prefix("in ")?;
        let group = trim_quotes(rest.trim());
        if group.is_empty() || group.contains(char::is_whitespace) {
            return None;
        }
        Some(group.to_owned())
    };
    Some((id.to_owned(), icon, label, group))
}

fn parse_edge(raw: &str, nodes: &[Node], groups: &[Group]) -> Option<Edge> {
    let line = raw.trim();
    let (left, right) = if let Some((left, right)) = line.split_once("-->") {
        (left.trim(), right.trim())
    } else {
        let (left, right) = line.split_once("--")?;
        (left.trim(), right.trim())
    };
    let known = |id: &str| {
        nodes.iter().any(|node| node.id == id) || groups.iter().any(|group| group.id == id)
    };
    let parse_end = |text: &str, default_port: Port| -> Option<(String, Port)> {
        let Some((a, b)) = text.split_once(':') else {
            let id = trim_quotes(text);
            return known(id).then(|| (id.to_owned(), default_port));
        };
        let (a, b) = (a.trim(), b.trim());
        if known(a) {
            return Some((a.to_owned(), Port::parse(b)?));
        }
        if known(b) {
            return Some((b.to_owned(), Port::parse(a)?));
        }
        None
    };
    let (from, from_port) = parse_end(left, Port::Right)?;
    let (to, to_port) = parse_end(right, Port::Left)?;
    Some(Edge {
        from,
        from_port,
        to,
        to_port,
    })
}

fn parse(source: &str) -> Option<Architecture> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    let first = header.split_whitespace().next()?;
    if !first.eq_ignore_ascii_case("architecture-beta")
        && !first.eq_ignore_ascii_case("architecture")
    {
        return None;
    }
    if !header[first.len()..].trim().is_empty() {
        return None;
    }
    let mut directives = DiagramDirectives::default();
    let mut groups: Vec<Group> = Vec::new();
    let mut nodes: Vec<Node> = Vec::new();
    let mut raw_edges: Vec<String> = Vec::new();
    let mut edges: Vec<Edge> = Vec::new();
    for line in lines {
        match directives.intercept(line) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(()) => return None,
        }
        if let Some(rest) = line.strip_prefix("group ") {
            if groups.len() >= MAX_GROUPS {
                return None;
            }
            let (id, icon, label, nested) = parse_node_header(rest)?;
            if nested.is_some()
                || groups.iter().any(|group| group.id == id)
                || nodes.iter().any(|node| node.id == id)
            {
                return None;
            }
            groups.push(Group { id, label, icon });
            continue;
        }
        if let Some(rest) = line.strip_prefix("service ") {
            if nodes.len() >= MAX_NODES {
                return None;
            }
            let (id, icon, label, group) = parse_node_header(rest)?;
            if let Some(group) = &group {
                if !groups.iter().any(|candidate| candidate.id == *group) {
                    return None;
                }
            }
            if groups.iter().any(|candidate| candidate.id == id)
                || nodes.iter().any(|node| node.id == id)
            {
                return None;
            }
            nodes.push(Node {
                id,
                label,
                icon,
                group,
                junction: false,
            });
            continue;
        }
        if let Some(rest) = line.strip_prefix("junction ") {
            if nodes.len() >= MAX_NODES {
                return None;
            }
            let (id, _, _, group) = parse_node_header(rest)?;
            if let Some(group) = &group {
                if !groups.iter().any(|candidate| candidate.id == *group) {
                    return None;
                }
            }
            if groups.iter().any(|candidate| candidate.id == id)
                || nodes.iter().any(|node| node.id == id)
            {
                return None;
            }
            nodes.push(Node {
                id: id.clone(),
                label: id,
                icon: None,
                group,
                junction: true,
            });
            continue;
        }
        if raw_edges.len() >= MAX_EDGES {
            return None;
        }
        raw_edges.push(line.to_owned());
    }
    if nodes.is_empty() {
        return None;
    }
    for raw in raw_edges {
        edges.push(parse_edge(&raw, &nodes, &groups)?);
    }
    let mut known: Vec<String> = Vec::new();
    known.extend(groups.iter().map(|group| group.id.clone()));
    known.extend(nodes.iter().map(|node| node.id.clone()));
    let (links, styles) = directives.resolve(&known)?;
    Some(Architecture {
        groups,
        nodes,
        edges,
        links,
        styles,
    })
}

struct Placed {
    rect: Rect,
    node_index: Option<usize>,
    group_index: Option<usize>,
}

fn card_size(node: &Node) -> Vec2 {
    if node.junction {
        Vec2::new(24.0, 24.0)
    } else {
        Vec2::new(CARD_WIDTH, CARD_HEIGHT)
    }
}

fn layout(architecture: &Architecture) -> (Vec<Placed>, Vec<Pos2>, Vec<Option<usize>>, Vec2) {
    let mut placed: Vec<Placed> = Vec::new();
    let mut node_positions: Vec<Pos2> = vec![Pos2::ZERO; architecture.nodes.len()];
    let mut group_index_by_id: HashMap<&str, usize> = HashMap::new();
    for (index, group) in architecture.groups.iter().enumerate() {
        group_index_by_id.insert(group.id.as_str(), index);
    }
    let mut group_members: Vec<Vec<usize>> = vec![Vec::new(); architecture.groups.len()];
    let mut ungrouped: Vec<usize> = Vec::new();
    for (index, node) in architecture.nodes.iter().enumerate() {
        match &node.group {
            Some(group) => {
                if let Some(group_index) = group_index_by_id.get(group.as_str()) {
                    group_members[*group_index].push(index);
                } else {
                    ungrouped.push(index);
                }
            }
            None => ungrouped.push(index),
        }
    }
    let mut top_items: Vec<(bool, usize, Vec2)> = Vec::new();
    for (group_index, members) in group_members.iter().enumerate() {
        let per_row = members.len().clamp(1, 3);
        let rows = members.len().div_ceil(per_row).max(1);
        let width = per_row as f32 * CARD_WIDTH
            + (per_row.saturating_sub(1)) as f32 * NODE_GAP
            + GROUP_PADDING * 2.0;
        let height = GROUP_HEADER
            + rows as f32 * CARD_HEIGHT
            + rows.saturating_sub(1) as f32 * NODE_GAP
            + GROUP_PADDING;
        top_items.push((true, group_index, Vec2::new(width.max(160.0), height)));
    }
    for node_index in ungrouped {
        let size = card_size(&architecture.nodes[node_index]);
        top_items.push((false, node_index, Vec2::new(size.x.max(120.0), size.y)));
    }
    let max_width = 640.0;
    let mut x = 0.0;
    let mut y = 0.0;
    let mut row_height = 0.0;
    let mut placements: Vec<(usize, Rect)> = Vec::new();
    let mut total = Vec2::ZERO;
    for (is_group, index, size) in top_items {
        if x > 0.0 && x + size.x > max_width {
            x = 0.0;
            y += row_height + NODE_GAP * 1.5;
            row_height = 0.0;
        }
        let rect = Rect::from_min_size(Pos2::new(x, y), size);
        placements.push((
            if is_group {
                index
            } else {
                architecture.groups.len() + index
            },
            rect,
        ));
        if is_group {
            placed.push(Placed {
                rect,
                node_index: None,
                group_index: Some(index),
            });
        } else {
            placed.push(Placed {
                rect,
                node_index: Some(index),
                group_index: None,
            });
            node_positions[index] = rect.center();
        }
        x += size.x + NODE_GAP;
        row_height = row_height.max(size.y);
        total.x = total.x.max(x - NODE_GAP);
        total.y = total.y.max(rect.bottom());
    }
    for (group_index, members) in group_members.iter().enumerate() {
        let group_rect = placed
            .iter()
            .find(|placed| placed.group_index == Some(group_index))
            .map(|placed| placed.rect);
        let Some(group_rect) = group_rect else {
            continue;
        };
        let per_row = members.len().clamp(1, 3);
        for (member_position, node_index) in members.iter().enumerate() {
            let row = member_position / per_row;
            let col = member_position % per_row;
            let center = Pos2::new(
                group_rect.left()
                    + GROUP_PADDING
                    + col as f32 * (CARD_WIDTH + NODE_GAP)
                    + CARD_WIDTH / 2.0,
                group_rect.top()
                    + GROUP_HEADER
                    + row as f32 * (CARD_HEIGHT + NODE_GAP)
                    + CARD_HEIGHT / 2.0,
            );
            node_positions[*node_index] = center;
        }
    }
    (placed, node_positions, Vec::new(), total)
}

fn port_point(rect: Rect, port: Port) -> Pos2 {
    match port {
        Port::Left => rect.left_center(),
        Port::Right => rect.right_center(),
        Port::Top => rect.center_top(),
        Port::Bottom => rect.center_bottom(),
    }
}

fn cubic_bezier(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, t: f32) -> Pos2 {
    let u = 1.0 - t;
    let x = u * u * u * p0.x + 3.0 * u * u * t * p1.x + 3.0 * u * t * t * p2.x + t * t * t * p3.x;
    let y = u * u * u * p0.y + 3.0 * u * u * t * p1.y + 3.0 * u * t * t * p2.y + t * t * t * p3.y;
    Pos2::new(x, y)
}

fn node_rect(architecture: &Architecture, index: usize, center: Pos2) -> Rect {
    let size = card_size(&architecture.nodes[index]);
    Rect::from_center_size(center, size)
}

fn paint(ui: &mut Ui, theme: &Theme, architecture: &Architecture) {
    let (placed, centers, _, total) = layout(architecture);
    let size = Vec2::new(total.x.max(280.0) + 8.0, total.y.max(120.0) + 8.0);
    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-architecture-diagram")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = rect.min + Vec2::new(4.0, 4.0);
            let painter = ui.painter();
            let mut node_rects: Vec<Rect> = vec![Rect::NOTHING; architecture.nodes.len()];
            let mut group_rects: Vec<Rect> = vec![Rect::NOTHING; architecture.groups.len()];
            for placed_item in &placed {
                if let Some(index) = placed_item.group_index {
                    group_rects[index] = placed_item.rect.translate(origin.to_vec2());
                }
                if let Some(index) = placed_item.node_index {
                    node_rects[index] = placed_item.rect.translate(origin.to_vec2());
                }
            }
            for (group_index, group) in architecture.groups.iter().enumerate() {
                let group_rect = group_rects[group_index];
                if group_rect == Rect::NOTHING {
                    continue;
                }
                let style = architecture.styles.get(&group.id);
                let highlighted = architecture.links.get(&group.id).is_some_and(|url| {
                    link_interaction(
                        ui,
                        group_rect,
                        ("architecture-group", group_index),
                        url,
                        &group.label,
                    )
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
                painter.rect_filled(group_rect, CornerRadius::same(theme.radius.control), fill);
                painter.rect_stroke(
                    group_rect,
                    CornerRadius::same(theme.radius.control),
                    Stroke::new(
                        style
                            .and_then(|style| style.stroke_width)
                            .unwrap_or(1.0)
                            .clamp(0.5, 5.0),
                        border,
                    ),
                    egui::StrokeKind::Inside,
                );
                let label_color = style
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_primary);
                let title = painter.layout_no_wrap(
                    group.label.clone(),
                    theme.font_id(TextRole::Caption),
                    label_color,
                );
                painter.galley(
                    Pos2::new(group_rect.left() + GROUP_PADDING, group_rect.top() + 5.0),
                    title,
                    label_color,
                );
            }
            let edge_color = theme.palette.label_tertiary;
            for edge in &architecture.edges {
                let from_index = architecture
                    .nodes
                    .iter()
                    .position(|node| node.id == edge.from);
                let to_index = architecture
                    .nodes
                    .iter()
                    .position(|node| node.id == edge.to);
                let (Some(from_index), Some(to_index)) = (from_index, to_index) else {
                    continue;
                };
                let from_rect = node_rects[from_index];
                let to_rect = node_rects[to_index];
                let start = port_point(from_rect, edge.from_port);
                let end = port_point(to_rect, edge.to_port);
                let start_dir = edge.from_port.direction();
                let end_dir = edge.to_port.direction();
                let p1 = start + start_dir * 46.0;
                let p2 = end + end_dir * 46.0;
                let stroke = Stroke::new(1.4, edge_color);
                let points: Vec<Pos2> = (0..=24)
                    .map(|step| cubic_bezier(start, p1, p2, end, step as f32 / 24.0))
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
            for (index, node) in architecture.nodes.iter().enumerate() {
                let center = centers[index] + origin.to_vec2();
                let node_rect = if node_rects[index] != Rect::NOTHING {
                    node_rects[index]
                } else {
                    node_rect(architecture, index, center)
                };
                let style = architecture.styles.get(&node.id);
                let highlighted = architecture.links.get(&node.id).is_some_and(|url| {
                    link_interaction(
                        ui,
                        node_rect.expand(if node.junction { 8.0 } else { 0.0 }),
                        ("architecture-node", index),
                        url,
                        &node.label,
                    )
                });
                if node.junction {
                    let color = if highlighted {
                        theme.palette.accent
                    } else {
                        style
                            .and_then(|style| style.stroke)
                            .or_else(|| style.and_then(|style| style.fill))
                            .unwrap_or(theme.palette.label_tertiary)
                    };
                    let radius = 5.0;
                    painter.rect_filled(
                        Rect::from_center_size(node_rect.center(), Vec2::splat(radius * 2.0)),
                        CornerRadius::same(2),
                        color,
                    );
                    continue;
                }
                let fill = if highlighted {
                    theme.palette.accent_tint
                } else {
                    style
                        .and_then(|style| style.fill)
                        .unwrap_or(theme.palette.bg_base)
                };
                let border = if highlighted {
                    theme.palette.accent
                } else {
                    style
                        .and_then(|style| style.stroke)
                        .unwrap_or(theme.palette.border_subtle)
                };
                painter.rect_filled(node_rect, CornerRadius::same(theme.radius.control), fill);
                painter.rect_stroke(
                    node_rect,
                    CornerRadius::same(theme.radius.control),
                    Stroke::new(
                        style
                            .and_then(|style| style.stroke_width)
                            .unwrap_or(1.0)
                            .clamp(0.5, 5.0),
                        border,
                    ),
                    egui::StrokeKind::Inside,
                );
                let text_color = style
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_primary);
                let label = painter.layout(
                    node.label.clone(),
                    theme.small_font(),
                    text_color,
                    node_rect.width() - 16.0,
                );
                let label_pos = Pos2::new(
                    node_rect.center().x - label.size().x / 2.0,
                    node_rect.center().y - label.size().y / 2.0,
                );
                painter.galley(label_pos, label, text_color);
                if let Some(icon) = &node.icon {
                    let _ = icon;
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_groups_services_and_edges() {
        let diagram = parse(
            r#"architecture-beta
  group api(cloud)[API]
  service db(database)[Database] in api
  service server(server)[Server] in api
  junction j1 in api
  db:L -- R:server
  db --> server
"#,
        )
        .expect("parse architecture");
        assert_eq!(diagram.groups.len(), 1);
        assert_eq!(diagram.groups[0].id, "api");
        assert_eq!(diagram.groups[0].label, "API");
        assert_eq!(diagram.nodes.len(), 3);
        assert_eq!(diagram.nodes[0].label, "Database");
        assert_eq!(diagram.nodes[0].group.as_deref(), Some("api"));
        assert!(diagram.nodes[2].junction);
        assert_eq!(diagram.edges.len(), 2);
        assert_eq!(diagram.edges[0].from, "db");
        assert_eq!(diagram.edges[0].from_port, Port::Left);
        assert_eq!(diagram.edges[0].to_port, Port::Right);
        assert_eq!(diagram.edges[1].from_port, Port::Right);
    }

    #[test]
    fn parses_directives() {
        let diagram = parse(
            r#"architecture-beta
  service db(database)[Database]
  service server(server)[Server]
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  class db hot
  style server stroke-width:2px
  click db "https://example.com/db"
  server:R -- L:db
"#,
        )
        .expect("parse directives");
        assert_eq!(
            diagram.links.get("db").map(String::as_str),
            Some("https://example.com/db")
        );
        assert!(diagram
            .styles
            .get("db")
            .and_then(|style| style.fill)
            .is_some());
        assert_eq!(
            diagram
                .styles
                .get("server")
                .and_then(|style| style.stroke_width),
            Some(2.0)
        );
    }

    #[test]
    fn rejects_invalid_architecture_input() {
        assert!(!is_architecture(
            "flowchart LR
 A-->B"
        ));
        assert!(is_architecture(
            r#"%% note
architecture-beta
  service db(database)[Database]"#
        ));
        assert!(parse("architecture-beta").is_none());
        assert!(parse(
            r#"architecture-beta
  service db(database)[Database] in missing"#
        )
        .is_none());
        assert!(parse(
            r#"architecture-beta
  service db(database)[Database]
  service db(server)[Duplicate]"#
        )
        .is_none());
        assert!(parse(
            r#"architecture-beta
  service db(database)[Database]
  db:X -- L:missing"#
        )
        .is_none());
        assert!(parse(
            r#"architecture-beta
  group api(cloud)[API]
  group api(cloud)[Duplicate]"#
        )
        .is_none());
        assert!(parse(
            r#"architecture-beta
  service db(database)[Database]
  bogus line"#
        )
        .is_none());
    }
}
