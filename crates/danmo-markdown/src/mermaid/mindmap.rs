//! Mermaid mindmap parsing and tree layout.

use std::collections::HashMap;

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{link_interaction, DiagramDirectives, NodeStyle};

#[derive(Clone, Debug, PartialEq)]
struct Node {
    id: String,
    label: String,
    children: Vec<usize>,
    depth: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct Mindmap {
    nodes: Vec<Node>,
    root: usize,
    links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

const MAX_NODES: usize = 80;
const MAX_DEPTH: usize = 16;

pub(crate) fn is_mindmap(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| line.eq_ignore_ascii_case("mindmap"))
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let mindmap = parse(source)?;
    paint(ui, theme, &mindmap);
    Some("mindmap · 思维导图布局")
}

struct Layout {
    galleys: Vec<std::sync::Arc<egui::Galley>>,
    widths: Vec<f32>,
    heights: Vec<f32>,
    positions: Vec<Vec2>,
    total: Vec2,
}

const NODE_HEIGHT: f32 = 28.0;
const PAD_X: f32 = 14.0;
const GAP_X: f32 = 34.0;
const GAP_Y: f32 = 10.0;

fn paint(ui: &mut Ui, theme: &Theme, mindmap: &Mindmap) {
    let font = theme.font_id(TextRole::Caption);
    let galleys: Vec<_> = mindmap
        .nodes
        .iter()
        .map(|node| {
            let color = mindmap
                .styles
                .get(&node.id)
                .and_then(|style| style.color)
                .unwrap_or(theme.palette.label_primary);
            ui.painter()
                .layout_no_wrap(node.label.clone(), font.clone(), color)
        })
        .collect();
    let widths: Vec<f32> = galleys
        .iter()
        .map(|galley| (galley.size().x + PAD_X * 2.0).clamp(56.0, 210.0))
        .collect();
    let heights: Vec<f32> = mindmap
        .nodes
        .iter()
        .map(|node| if node.depth == 0 { 32.0 } else { NODE_HEIGHT })
        .collect();
    let mut subtree_heights = vec![0.0_f32; mindmap.nodes.len()];
    for index in 0..mindmap.nodes.len() {
        compute_subtree_height(mindmap, index, &heights, &mut subtree_heights);
    }
    let mut positions = vec![Vec2::ZERO; mindmap.nodes.len()];
    let mut max_right = 0.0_f32;
    place(
        mindmap,
        mindmap.root,
        0.0,
        0.0,
        &widths,
        &heights,
        &subtree_heights,
        &mut positions,
        &mut max_right,
    );
    let total = Vec2::new(max_right + 8.0, subtree_heights[mindmap.root] + 8.0);
    let layout = Layout {
        galleys,
        widths,
        heights,
        positions,
        total,
    };

    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-mindmap-diagram")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) =
                ui.allocate_exact_size(layout.total.max(Vec2::new(120.0, 60.0)), Sense::hover());
            let origin = rect.min + Vec2::splat(4.0);
            let painter = ui.painter();
            let rects: Vec<Rect> = layout
                .positions
                .iter()
                .enumerate()
                .map(|(index, pos)| {
                    Rect::from_center_size(
                        origin + *pos,
                        Vec2::new(layout.widths[index], layout.heights[index]),
                    )
                })
                .collect();
            for (index, node) in mindmap.nodes.iter().enumerate() {
                let parent = rects[index];
                for child in &node.children {
                    let child_rect = rects[*child];
                    let start = Pos2::new(parent.right(), parent.center().y);
                    let end = Pos2::new(child_rect.left(), child_rect.center().y);
                    let middle_x = start.x + (end.x - start.x) * 0.5;
                    let stroke = Stroke::new(1.2, theme.palette.accent_border);
                    painter.line_segment([start, Pos2::new(middle_x, start.y)], stroke);
                    painter.line_segment(
                        [Pos2::new(middle_x, start.y), Pos2::new(middle_x, end.y)],
                        stroke,
                    );
                    painter.line_segment([Pos2::new(middle_x, end.y), end], stroke);
                }
            }
            for (index, node_rect) in rects.iter().enumerate() {
                let node = &mindmap.nodes[index];
                let style = mindmap.styles.get(&node.id);
                let highlighted = mindmap.links.get(&node.id).is_some_and(|url| {
                    link_interaction(ui, *node_rect, ("mindmap", index), url, &node.label)
                });
                let (default_fill, default_stroke) = if node.depth == 0 {
                    (theme.palette.accent_surface, theme.palette.accent)
                } else {
                    (theme.palette.surface_inset, theme.palette.accent_border)
                };
                let fill = style
                    .and_then(|style| style.fill)
                    .unwrap_or(if highlighted {
                        theme.palette.accent_tint
                    } else {
                        default_fill
                    });
                let stroke_color = style
                    .and_then(|style| style.stroke)
                    .unwrap_or(if highlighted {
                        theme.palette.accent
                    } else {
                        default_stroke
                    });
                let stroke_width = style
                    .and_then(|style| style.stroke_width)
                    .unwrap_or(if highlighted { 1.5 } else { 1.0 })
                    .clamp(0.5, 6.0);
                let radius = CornerRadius::same(if node.depth == 0 {
                    10
                } else {
                    theme.radius.control
                });
                painter.rect_filled(*node_rect, radius, fill);
                painter.rect_stroke(
                    *node_rect,
                    radius,
                    Stroke::new(stroke_width, stroke_color),
                    egui::StrokeKind::Inside,
                );
                let galley = &layout.galleys[index];
                let label_clip = painter.with_clip_rect(node_rect.shrink2(Vec2::new(4.0, 0.0)));
                label_clip.galley(
                    Pos2::new(
                        node_rect.left() + PAD_X,
                        node_rect.center().y - galley.size().y / 2.0,
                    ),
                    galley.clone(),
                    style
                        .and_then(|style| style.color)
                        .unwrap_or(theme.palette.label_primary),
                );
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn compute_subtree_height(
    mindmap: &Mindmap,
    index: usize,
    heights: &[f32],
    subtree_heights: &mut [f32],
) -> f32 {
    let node = &mindmap.nodes[index];
    if node.children.is_empty() {
        subtree_heights[index] = heights[index];
        return subtree_heights[index];
    }
    let mut total = 0.0;
    for (position, child) in node.children.iter().enumerate() {
        if position > 0 {
            total += GAP_Y;
        }
        total += compute_subtree_height(mindmap, *child, heights, subtree_heights);
    }
    subtree_heights[index] = total.max(heights[index]);
    subtree_heights[index]
}

#[allow(clippy::too_many_arguments)]
fn place(
    mindmap: &Mindmap,
    index: usize,
    x: f32,
    top: f32,
    widths: &[f32],
    heights: &[f32],
    subtree_heights: &[f32],
    positions: &mut [Vec2],
    max_right: &mut f32,
) -> f32 {
    let node = &mindmap.nodes[index];
    let height = heights[index];
    if node.children.is_empty() {
        let center_y = top + subtree_heights[index] / 2.0;
        positions[index] = Vec2::new(x + widths[index] / 2.0, center_y);
        *max_right = max_right.max(x + widths[index]);
        return center_y;
    }
    let mut cursor = top;
    let mut first_center = None;
    let mut last_center = 0.0;
    for child in &node.children {
        let child_height = subtree_heights[*child];
        let child_center = place(
            mindmap,
            *child,
            x + widths[index] + GAP_X,
            cursor,
            widths,
            heights,
            subtree_heights,
            positions,
            max_right,
        );
        if first_center.is_none() {
            first_center = Some(child_center);
        }
        last_center = child_center;
        cursor += child_height + GAP_Y;
    }
    let center_y = ((first_center.unwrap_or(top) + last_center) / 2.0).clamp(
        top + height / 2.0,
        top + subtree_heights[index] - height / 2.0,
    );
    positions[index] = Vec2::new(x + widths[index] / 2.0, center_y);
    *max_right = max_right.max(x + widths[index]);
    center_y
}

fn parse(source: &str) -> Option<Mindmap> {
    let mut lines = source
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim().starts_with("%%"));
    let header = lines.next()?.trim();
    if !header.eq_ignore_ascii_case("mindmap") {
        return None;
    }
    let mut nodes: Vec<Node> = Vec::new();
    let mut root = None;
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut directives = DiagramDirectives::default();
    let mut inline_classes: Vec<(String, String)> = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.starts_with("::icon") {
            continue;
        }
        match directives.intercept(trimmed) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(()) => return None,
        }
        let mut indent = 0usize;
        for ch in line.chars() {
            match ch {
                ' ' => indent += 1,
                '\t' => indent += 4,
                _ => break,
            }
        }
        let mut text = trimmed;
        let mut class_suffixes: Vec<String> = Vec::new();
        if let Some(position) = text.find(":::") {
            let suffixes = text[position + 3..].trim();
            if suffixes.is_empty() {
                return None;
            }
            for class_name in suffixes.split(',').map(str::trim) {
                if class_name.is_empty() {
                    return None;
                }
                class_suffixes.push(class_name.to_owned());
            }
            text = &text[..position];
        }
        let (id, label) = node_token(text.trim())?;
        if nodes.len() >= MAX_NODES {
            return None;
        }
        let index = nodes.len();
        while let Some((top_indent, _)) = stack.last() {
            if *top_indent >= indent {
                stack.pop();
            } else {
                break;
            }
        }
        let depth = if let Some((_, parent)) = stack.last() {
            let parent = *parent;
            let depth = nodes[parent].depth + 1;
            if depth > MAX_DEPTH {
                return None;
            }
            nodes[parent].children.push(index);
            depth
        } else {
            if root.is_some() {
                return None;
            }
            root = Some(index);
            0
        };
        for class_name in class_suffixes {
            inline_classes.push((id.clone(), class_name));
        }
        nodes.push(Node {
            id,
            label,
            children: Vec::new(),
            depth,
        });
        stack.push((indent, index));
    }
    let known: Vec<String> = nodes.iter().map(|node| node.id.clone()).collect();
    let (links, styles) = directives.resolve_with_classes(&known, &inline_classes)?;
    Some(Mindmap {
        nodes,
        root: root?,
        links,
        styles,
    })
}

fn node_token(text: &str) -> Option<(String, String)> {
    let normalized = text
        .replace("<br/>", " ")
        .replace("<br>", " ")
        .replace("<br />", " ");
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return None;
    }
    let shapes: [(&str, &str); 5] = [
        ("((", "))"),
        ("{{", "}}"),
        ("[", "]"),
        ("(", ")"),
        (")", "("),
    ];
    for (open, close) in shapes {
        if let Some(start) = trimmed.find(open) {
            if trimmed.ends_with(close) && trimmed.len() >= start + open.len() + close.len() {
                let inner = trimmed[start + open.len()..trimmed.len() - close.len()].trim();
                if !inner.is_empty() {
                    let id = trimmed[..start].trim();
                    let id = if id.is_empty() { inner } else { id };
                    return Some((id.to_owned(), inner.to_owned()));
                }
            }
        }
    }
    Some((trimmed.to_owned(), trimmed.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_indented_tree() {
        let mindmap = parse(
            "mindmap
  root((Mindmap))
    Origins
      Long history
    Research
      Tools",
        )
        .expect("parse");
        assert_eq!(mindmap.nodes.len(), 5);
        assert_eq!(mindmap.nodes[mindmap.root].label, "Mindmap");
        assert_eq!(mindmap.nodes[mindmap.root].children, vec![1, 3]);
        assert_eq!(mindmap.nodes[1].children, vec![2]);
        assert_eq!(mindmap.nodes[2].depth, 2);
    }

    #[test]
    fn strips_shapes_icons_and_class_suffixes() {
        let mindmap = parse(
            "mindmap
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  root((Root)):::hot
    A[Square]
    B(Rounded)
      ::icon(fa fa-book)
    C{{Hex}}",
        )
        .expect("parse");
        let labels: Vec<&str> = mindmap
            .nodes
            .iter()
            .map(|node| node.label.as_str())
            .collect();
        assert_eq!(labels, vec!["Root", "Square", "Rounded", "Hex"]);
        assert!(mindmap
            .styles
            .get("root")
            .and_then(|style| style.fill)
            .is_some());
    }

    #[test]
    fn parses_click_links_and_styles() {
        let mindmap = parse(
            r#"mindmap
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  root((Mindmap))
    origins[Origins]:::hot
    tools[Tools]
  class tools hot
  style origins stroke-width:2px
  click origins "https://example.com/origins""#,
        )
        .expect("parse");
        assert_eq!(
            mindmap.links.get("origins").map(String::as_str),
            Some("https://example.com/origins")
        );
        assert_eq!(
            mindmap
                .styles
                .get("origins")
                .and_then(|style| style.stroke_width),
            Some(2.0)
        );
        assert!(mindmap
            .styles
            .get("tools")
            .and_then(|style| style.fill)
            .is_some());
        assert!(parse(
            r#"mindmap
  root
  click missing "https://example.com""#
        )
        .is_none());
        assert!(parse(
            r#"mindmap
  root:::unknown"#
        )
        .is_none());
    }

    #[test]
    fn rejects_invalid_mindmaps() {
        assert!(parse(
            "mindmap
  A
  B"
        )
        .is_none());
        assert!(parse(
            "flowchart LR
 A-->B"
        )
        .is_none());
        assert!(!is_mindmap(
            "pie
 \"A\" : 1"
        ));
        assert!(is_mindmap(
            "%% comment
mindmap
  Root"
        ));
    }
}
