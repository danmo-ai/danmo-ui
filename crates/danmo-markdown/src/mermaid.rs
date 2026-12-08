//! Minimal Mermaid flowchart renderer.
//!
//! Supports the common `flowchart LR|TD` subset: `A[Label] --> B[Label]`,
//! plain ids and `--` edges. Anything else falls back to the source card in
//! `render_mermaid`.

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    LeftToRight,
    TopDown,
}

#[derive(Clone, Debug, PartialEq)]
struct Node {
    id: String,
    label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Edge {
    from: usize,
    to: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct Diagram {
    direction: Direction,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

/// Render a parsed diagram. Returns `false` when the source is unsupported.
pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> bool {
    let Some(diagram) = parse(source) else {
        return false;
    };
    if diagram.nodes.is_empty() {
        return false;
    }

    let font = theme.font_id(TextRole::Caption);
    let node_padding = 24.0;
    let node_height = 34.0;
    let gap = 28.0;

    let labels: Vec<_> = diagram
        .nodes
        .iter()
        .map(|node| {
            ui.painter().layout_no_wrap(
                node.label.clone(),
                font.clone(),
                theme.palette.label_primary,
            )
        })
        .collect();
    let widths: Vec<f32> = labels
        .iter()
        .map(|galley| (galley.size().x + node_padding).clamp(72.0, 220.0))
        .collect();

    let levels = levels(&diagram);
    let level_count = levels.iter().copied().max().unwrap_or(0) + 1;

    // Group nodes by level.
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); level_count];
    for (index, level) in levels.iter().enumerate() {
        buckets[*level].push(index);
    }

    let mut positions = vec![Vec2::ZERO; diagram.nodes.len()];
    let mut total = Vec2::ZERO;
    match diagram.direction {
        Direction::LeftToRight => {
            let mut x = 0.0;
            for bucket in &buckets {
                let column_width = bucket
                    .iter()
                    .map(|index| widths[*index])
                    .fold(0.0, f32::max);
                let mut y = 0.0;
                for index in bucket {
                    let width = widths[*index];
                    positions[*index] = Vec2::new(x + (column_width - width) / 2.0, y);
                    y += node_height + gap;
                }
                total.x = x + column_width;
                total.y = total.y.max((y - gap).max(0.0));
                x += column_width + gap * 1.4;
            }
        }
        Direction::TopDown => {
            let mut y = 0.0;
            for bucket in &buckets {
                let mut x = 0.0;
                for index in bucket {
                    positions[*index] = Vec2::new(x, y);
                    x += widths[*index] + gap;
                }
                total.x = total.x.max((x - gap).max(0.0));
                total.y = y + node_height;
                y += node_height + gap;
            }
        }
    }

    let size = Vec2::new(total.x.max(120.0) + 8.0, total.y.max(node_height) + 8.0);
    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-diagram")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = rect.min + Vec2::splat(4.0);
            let painter = ui.painter();
            let node_rects: Vec<Rect> = positions
                .iter()
                .enumerate()
                .map(|(index, pos)| {
                    Rect::from_min_size(origin + *pos, Vec2::new(widths[index], node_height))
                })
                .collect();

            for edge in &diagram.edges {
                let from = node_rects[edge.from];
                let to = node_rects[edge.to];
                let (start, end) = match diagram.direction {
                    Direction::LeftToRight => (
                        Pos2::new(from.right(), from.center().y),
                        Pos2::new(to.left(), to.center().y),
                    ),
                    Direction::TopDown => (
                        Pos2::new(from.center().x, from.bottom()),
                        Pos2::new(to.center().x, to.top()),
                    ),
                };
                painter.line_segment([start, end], Stroke::new(1.4, theme.palette.accent));
                let direction = (end - start).normalized();
                let normal = Vec2::new(-direction.y, direction.x);
                let tip = end;
                let a = tip - direction * 7.0 + normal * 4.0;
                let b = tip - direction * 7.0 - normal * 4.0;
                painter.add(egui::Shape::convex_polygon(
                    vec![tip, a, b],
                    theme.palette.accent,
                    Stroke::NONE,
                ));
            }

            for (index, node_rect) in node_rects.iter().enumerate() {
                painter.rect_filled(
                    *node_rect,
                    CornerRadius::same(theme.radius.control),
                    theme.palette.surface_inset,
                );
                painter.rect_stroke(
                    *node_rect,
                    CornerRadius::same(theme.radius.control),
                    Stroke::new(1.0, theme.palette.accent_border),
                    egui::StrokeKind::Inside,
                );
                let galley = &labels[index];
                painter.galley(
                    Pos2::new(
                        node_rect.center().x - galley.size().x / 2.0,
                        node_rect.center().y - galley.size().y / 2.0,
                    ),
                    galley.clone(),
                    theme.palette.label_primary,
                );
            }
        });
    true
}

fn parse(source: &str) -> Option<Diagram> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let header = lines.next()?;
    let lower = header.to_ascii_lowercase();
    let direction = if lower.starts_with("flowchart") || lower.starts_with("graph") {
        if lower.contains("lr") {
            Direction::LeftToRight
        } else {
            Direction::TopDown
        }
    } else {
        return None;
    };

    let mut nodes: Vec<Node> = Vec::new();
    let mut edges: Vec<Edge> = Vec::new();
    for line in lines {
        if line.starts_with("%%")
            || line.starts_with("style ")
            || line.starts_with("classDef ")
            || line.starts_with("click ")
            || line.starts_with("subgraph")
            || line == "end"
        {
            if line.starts_with("subgraph")
                || line.starts_with("style ")
                || line.starts_with("classDef ")
                || line.starts_with("click ")
            {
                return None;
            }
            continue;
        }
        let (left, right) = if let Some((left, right)) = line.split_once("-->") {
            (left.trim(), Some(right.trim()))
        } else if let Some((left, right)) = line.split_once("---") {
            (left.trim(), Some(right.trim()))
        } else {
            (line, None)
        };
        if left.is_empty() {
            continue;
        }
        let from = intern(&mut nodes, left)?;
        if let Some(right) = right {
            if right.is_empty() {
                continue;
            }
            let to = intern(&mut nodes, right)?;
            edges.push(Edge { from, to });
        }
        if nodes.len() > 40 || edges.len() > 80 {
            return None;
        }
    }
    if nodes.is_empty() {
        return None;
    }
    Some(Diagram {
        direction,
        nodes,
        edges,
    })
}

fn intern(nodes: &mut Vec<Node>, token: &str) -> Option<usize> {
    let token = token.trim().trim_end_matches(';');
    if token.is_empty() {
        return None;
    }
    let (id, label) = if let Some(open) = token.find(['[', '(', '{']) {
        let close = token.rfind([']', ')', '}']).unwrap_or(token.len());
        let id = token[..open].trim();
        let label = token[open + 1..close].trim().trim_matches('"').trim();
        (id, if label.is_empty() { id } else { label })
    } else {
        (token, token)
    };
    if id.is_empty() {
        return None;
    }
    if let Some(index) = nodes.iter().position(|node| node.id == id) {
        if nodes[index].label == nodes[index].id && label != id {
            nodes[index].label = label.to_owned();
        }
        Some(index)
    } else {
        nodes.push(Node {
            id: id.to_owned(),
            label: label.to_owned(),
        });
        Some(nodes.len() - 1)
    }
}

fn levels(diagram: &Diagram) -> Vec<usize> {
    let mut indegree = vec![0usize; diagram.nodes.len()];
    for edge in &diagram.edges {
        indegree[edge.to] += 1;
    }
    let mut level = vec![0usize; diagram.nodes.len()];
    let mut queue: Vec<usize> = (0..diagram.nodes.len())
        .filter(|index| indegree[*index] == 0)
        .collect();
    let mut visited = vec![false; diagram.nodes.len()];
    while let Some(node) = queue.pop() {
        if visited[node] {
            continue;
        }
        visited[node] = true;
        for edge in diagram.edges.iter().filter(|edge| edge.from == node) {
            level[edge.to] = level[edge.to].max(level[node] + 1);
            indegree[edge.to] = indegree[edge.to].saturating_sub(1);
            if indegree[edge.to] == 0 {
                queue.push(edge.to);
            }
        }
    }
    // Cycles: place any leftover nodes after the deepest level.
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
    fn parses_flowchart_edges_and_labels() {
        let diagram = parse("flowchart LR\n  A[输入] --> B{判断}\n  B --> C[输出]").unwrap();
        assert_eq!(diagram.direction, Direction::LeftToRight);
        assert_eq!(diagram.nodes.len(), 3);
        assert_eq!(diagram.nodes[1].label, "判断");
        assert_eq!(diagram.edges.len(), 2);
    }

    #[test]
    fn rejects_unsupported_diagrams() {
        assert!(parse("sequenceDiagram\n A->>B: hi").is_none());
        assert!(parse("flowchart TD\n subgraph x\n A\n end").is_none());
        assert!(parse("").is_none());
    }

    #[test]
    fn levels_follow_edges() {
        let diagram = parse("graph TD\nA --> B\nB --> C\nA --> C").unwrap();
        assert_eq!(levels(&diagram), vec![0, 1, 2]);
    }
}
