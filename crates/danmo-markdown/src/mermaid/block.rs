//! Mermaid block-beta parsing and grid layout.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{apply_node_style, merge_node_style, parse_node_style, NodeStyle};

#[derive(Clone, Debug, PartialEq)]
enum Item {
    Node { id: String, span: usize },
    Space { span: usize },
    Group(Group),
}

#[derive(Clone, Debug, PartialEq)]
struct Group {
    label: Option<String>,
    columns: usize,
    items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq)]
struct BlockEdge {
    from: String,
    to: String,
    arrow: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct BlockDiagram {
    nodes: Vec<(String, String)>,
    root: Group,
    edges: Vec<BlockEdge>,
    links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

const MAX_NODES: usize = 64;
const MAX_EDGES: usize = 64;
const MAX_DEPTH: usize = 6;
const MAX_COLUMNS: usize = 12;
const NODE_HEIGHT: f32 = 34.0;
const GAP: f32 = 14.0;
const PAD: f32 = 12.0;
const HEADER_HEIGHT: f32 = 24.0;

pub(crate) fn is_block(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| {
            line.split_whitespace().next().is_some_and(|first| {
                first.eq_ignore_ascii_case("block-beta") || first.eq_ignore_ascii_case("block")
            })
        })
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let diagram = parse(source)?;
    if diagram.nodes.is_empty() {
        return None;
    }
    paint(ui, theme, &diagram);
    Some("block · 块图布局")
}

enum Placed {
    Node {
        id: String,
        rect: Rect,
    },
    Group {
        label: Option<String>,
        rect: Rect,
        children: Vec<Placed>,
    },
}

struct Layout {
    root: Placed,
    rects: HashMap<String, Rect>,
    size: Vec2,
}

fn paint(ui: &mut Ui, theme: &Theme, diagram: &BlockDiagram) {
    let font = theme.font_id(TextRole::Caption);
    let group_font = theme.small_font();
    let labels: HashMap<String, Arc<egui::Galley>> = diagram
        .nodes
        .iter()
        .map(|(id, label)| {
            let color = diagram
                .styles
                .get(id)
                .and_then(|style| style.color)
                .unwrap_or(theme.palette.label_primary);
            let galley = ui
                .painter()
                .layout(label.clone(), font.clone(), color, 164.0);
            (id.clone(), galley)
        })
        .collect();
    let max_label = labels
        .values()
        .map(|galley| galley.size().x)
        .fold(72.0_f32, f32::max);
    let max_height = labels
        .values()
        .map(|galley| galley.size().y)
        .fold(NODE_HEIGHT, |acc, height| acc.max(height + 14.0));
    let cell_width = (max_label + 32.0).clamp(96.0, 198.0);
    let root_width = group_width(&diagram.root, cell_width);
    let mut rects = HashMap::new();
    let (root, root_height) = place_group(
        &diagram.root,
        Pos2::new(4.0, 4.0),
        root_width,
        max_height,
        &mut rects,
    );
    let layout = Layout {
        root,
        rects,
        size: Vec2::new(root_width + 8.0, root_height + 8.0),
    };

    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-block-diagram")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(layout.size, Sense::hover());
            let offset = rect.min.to_vec2();
            paint_groups(&layout.root, offset, ui, theme, group_font);
            for edge in &diagram.edges {
                let (Some(from), Some(to)) =
                    (layout.rects.get(&edge.from), layout.rects.get(&edge.to))
                else {
                    continue;
                };
                let start = edge_point(*from, to.center()) + offset;
                let end = edge_point(*to, from.center()) + offset;
                let stroke = Stroke::new(1.4, theme.palette.accent_border);
                if edge.arrow {
                    ui.painter().line_segment([start, end], stroke);
                    paint_arrow_head(ui.painter(), end, start, theme.palette.accent_border);
                } else {
                    paint_dashed(ui.painter(), start, end, stroke);
                }
            }
            paint_nodes(
                &layout.root,
                offset,
                ui,
                theme,
                &labels,
                &diagram.links,
                &diagram.styles,
            );
        });
}

fn group_width(group: &Group, cell_width: f32) -> f32 {
    let columns = group.columns.max(1) as f32;
    columns * cell_width + (columns - 1.0) * GAP + PAD * 2.0
}

fn header_height(group: &Group) -> f32 {
    if group.label.is_some() {
        HEADER_HEIGHT
    } else {
        0.0
    }
}

fn place_group(
    group: &Group,
    origin: Pos2,
    width: f32,
    node_height: f32,
    rects: &mut HashMap<String, Rect>,
) -> (Placed, f32) {
    let inner_width = width - PAD * 2.0;
    let columns = group.columns.max(1);
    let col_width = (inner_width - GAP * (columns.saturating_sub(1) as f32)) / columns as f32;
    let content_x = origin.x + PAD;
    let mut y = origin.y + PAD + header_height(group);
    let mut col = 0usize;
    let mut row_height = 0.0_f32;
    let mut row_top = y;
    let mut row_active = false;
    let mut bottom = y;
    let mut children = Vec::new();

    let flush = |y: &mut f32, col: &mut usize, row_height: &mut f32, row_active: &mut bool| {
        if *row_active {
            *y += *row_height + GAP;
            *col = 0;
            *row_height = 0.0;
            *row_active = false;
        }
    };

    for item in &group.items {
        match item {
            Item::Group(child) => {
                flush(&mut y, &mut col, &mut row_height, &mut row_active);
                let child_width = inner_width;
                let (placed, child_height) = place_group(
                    child,
                    Pos2::new(content_x, y),
                    child_width,
                    node_height,
                    rects,
                );
                children.push(placed);
                bottom = bottom.max(y + child_height);
                y += child_height + GAP;
            }
            Item::Node { id, span } => {
                let span = (*span).clamp(1, columns);
                if col + span > columns {
                    flush(&mut y, &mut col, &mut row_height, &mut row_active);
                }
                if !row_active {
                    row_top = y;
                    row_active = true;
                }
                let cell_x = content_x + col as f32 * (col_width + GAP);
                let cell_w = col_width * span as f32 + GAP * (span.saturating_sub(1) as f32);
                let rect =
                    Rect::from_min_size(Pos2::new(cell_x, row_top), Vec2::new(cell_w, node_height));
                rects.insert(id.clone(), rect);
                children.push(Placed::Node {
                    id: id.clone(),
                    rect,
                });
                row_height = row_height.max(node_height);
                col += span;
                bottom = bottom.max(row_top + row_height);
            }
            Item::Space { span } => {
                let span = (*span).clamp(1, columns);
                if col + span > columns {
                    flush(&mut y, &mut col, &mut row_height, &mut row_active);
                }
                if !row_active {
                    row_top = y;
                    row_active = true;
                }
                row_height = row_height.max(node_height);
                col += span;
                bottom = bottom.max(row_top + row_height);
            }
        }
        if col >= columns {
            flush(&mut y, &mut col, &mut row_height, &mut row_active);
        }
    }
    flush(&mut y, &mut col, &mut row_height, &mut row_active);
    let height = (bottom + PAD - origin.y).max(header_height(group) + PAD * 2.0);
    (
        Placed::Group {
            label: group.label.clone(),
            rect: Rect::from_min_size(origin, Vec2::new(width, height)),
            children,
        },
        height,
    )
}

fn paint_groups(placed: &Placed, offset: Vec2, ui: &Ui, theme: &Theme, group_font: egui::FontId) {
    if let Placed::Group {
        label,
        rect,
        children,
    } = placed
    {
        let rect = rect.translate(offset);
        let radius = CornerRadius::same(theme.radius.control);
        ui.painter()
            .rect_filled(rect, radius, theme.palette.surface_inset);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, theme.palette.border_subtle),
            egui::StrokeKind::Inside,
        );
        if let Some(name) = label {
            let galley = ui.painter().layout_no_wrap(
                name.clone(),
                group_font.clone(),
                theme.palette.label_tertiary,
            );
            ui.painter().galley(
                rect.min + Vec2::new(PAD, (HEADER_HEIGHT - galley.size().y) / 2.0),
                galley,
                theme.palette.label_tertiary,
            );
        }
        for child in children {
            paint_groups(child, offset, ui, theme, group_font.clone());
        }
    }
}

fn paint_nodes(
    placed: &Placed,
    offset: Vec2,
    ui: &Ui,
    theme: &Theme,
    labels: &HashMap<String, Arc<egui::Galley>>,
    links: &HashMap<String, String>,
    styles: &HashMap<String, NodeStyle>,
) {
    match placed {
        Placed::Group { children, .. } => {
            for child in children {
                paint_nodes(child, offset, ui, theme, labels, links, styles);
            }
        }
        Placed::Node { id, rect } => {
            let rect = rect.translate(offset);
            let mut highlighted = false;
            if let Some(url) = links.get(id) {
                let link_id = ui
                    .scope_id()
                    .with(("danmo-mermaid-block-link", id.as_str()));
                let response = ui
                    .interact(rect, link_id, Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let shortcut = response.has_focus()
                    && ui.input(|input| {
                        input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
                    });
                if response.clicked() || shortcut {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url.clone()));
                }
                let label = labels
                    .get(id.as_str())
                    .map(|galley| galley.text().to_owned())
                    .unwrap_or_else(|| id.clone());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Link, true, format!("{label}（{url}）"))
                });
                highlighted = response.hovered() || response.has_focus();
            }
            let style = styles.get(id).copied().unwrap_or_default();
            let radius = CornerRadius::same(theme.radius.control);
            ui.painter().rect_filled(
                rect,
                radius,
                style.fill.unwrap_or(if highlighted {
                    theme.palette.accent_tint
                } else {
                    theme.palette.accent_surface
                }),
            );
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(
                    style
                        .stroke_width
                        .unwrap_or(if highlighted { 1.5 } else { 1.0 })
                        .clamp(0.5, 6.0),
                    style.stroke.unwrap_or(if highlighted {
                        theme.palette.accent
                    } else {
                        theme.palette.accent_border
                    }),
                ),
                egui::StrokeKind::Inside,
            );
            if let Some(galley) = labels.get(id.as_str()) {
                let clip = ui
                    .painter()
                    .with_clip_rect(rect.shrink2(Vec2::new(6.0, 2.0)));
                clip.galley(
                    Pos2::new(
                        rect.center().x - galley.size().x / 2.0,
                        rect.center().y - galley.size().y / 2.0,
                    ),
                    galley.clone(),
                    styles
                        .get(id)
                        .and_then(|style| style.color)
                        .unwrap_or(theme.palette.label_primary),
                );
            }
        }
    }
}

fn edge_point(rect: Rect, toward: Pos2) -> Pos2 {
    let center = rect.center();
    let delta = toward - center;
    if delta.x.abs() < 1e-4 && delta.y.abs() < 1e-4 {
        return center;
    }
    let scale_x = if delta.x.abs() > 1e-4 {
        (rect.width() / 2.0) / delta.x.abs()
    } else {
        f32::INFINITY
    };
    let scale_y = if delta.y.abs() > 1e-4 {
        (rect.height() / 2.0) / delta.y.abs()
    } else {
        f32::INFINITY
    };
    let scale = scale_x.min(scale_y);
    center + delta * scale
}

fn paint_arrow_head(painter: &egui::Painter, tip: Pos2, from: Pos2, color: egui::Color32) {
    let direction = (tip - from).normalized();
    let normal = Vec2::new(-direction.y, direction.x);
    let base = tip - direction * 8.0;
    painter.add(egui::Shape::convex_polygon(
        vec![tip, base + normal * 4.0, base - normal * 4.0],
        color,
        Stroke::NONE,
    ));
}

fn paint_dashed(painter: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    let delta = b - a;
    let length = delta.length();
    if length < 0.5 {
        return;
    }
    let direction = delta / length;
    let dash = 5.0;
    let gap = 4.0;
    let mut cursor = 0.0;
    while cursor < length {
        let end = (cursor + dash).min(length);
        painter.line_segment([a + direction * cursor, a + direction * end], stroke);
        cursor += dash + gap;
    }
}

fn parse(source: &str) -> Option<BlockDiagram> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    if !header.split_whitespace().next().is_some_and(|first| {
        first.eq_ignore_ascii_case("block-beta") || first.eq_ignore_ascii_case("block")
    }) {
        return None;
    }
    let mut stack: Vec<Group> = vec![Group {
        label: None,
        columns: 3,
        items: Vec::new(),
    }];
    let mut nodes: Vec<(String, String)> = Vec::new();
    let mut edges: Vec<BlockEdge> = Vec::new();
    let mut clicks: Vec<(String, String)> = Vec::new();
    let mut class_defs: Vec<(String, String)> = Vec::new();
    let mut class_assignments: Vec<(Vec<String>, String)> = Vec::new();
    let mut node_styles: Vec<(String, String)> = Vec::new();
    for line in lines {
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = line.strip_prefix("click ") {
            let (id, url) = super::parse_click(rest)?;
            if clicks.len() >= MAX_NODES || clicks.iter().any(|(known, _)| *known == id) {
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
        if let Some(rest) = lower.strip_prefix("columns ") {
            let count: usize = rest.trim().parse().ok()?;
            if count == 0 || count > MAX_COLUMNS {
                return None;
            }
            stack.last_mut()?.columns = count;
            continue;
        }
        if line.eq_ignore_ascii_case("end") {
            if stack.len() <= 1 {
                return None;
            }
            let finished = stack.pop()?;
            stack.last_mut()?.items.push(Item::Group(finished));
            continue;
        }
        if let Some(stripped) = line.strip_prefix("block:") {
            if stack.len() > MAX_DEPTH {
                return None;
            }
            let rest = stripped.trim();
            let (id, label) = parse_node_token(rest)?;
            let label = if label.is_empty() { id } else { label };
            stack.push(Group {
                label: Some(label),
                columns: 3,
                items: Vec::new(),
            });
            continue;
        }
        if line.contains("-->") || line.contains("---") {
            let (arrow, sep) = if line.contains("-->") {
                (true, "-->")
            } else {
                (false, "---")
            };
            let (left, right) = line.split_once(sep)?;
            let from = left.trim();
            let to = right.trim();
            if from.is_empty()
                || to.is_empty()
                || to.contains(char::is_whitespace)
                || from.contains(char::is_whitespace)
            {
                return None;
            }
            if edges.len() >= MAX_EDGES {
                return None;
            }
            edges.push(BlockEdge {
                from: from.to_owned(),
                to: to.to_owned(),
                arrow,
            });
            continue;
        }
        let tokens = split_items(line)?;
        if tokens.is_empty() {
            return None;
        }
        let current = stack.last_mut()?;
        for token in tokens {
            let token = token.trim();
            if token.eq_ignore_ascii_case("space") {
                current.items.push(Item::Space { span: 1 });
                continue;
            }
            let (base, span) = split_span(token)?;
            let (id, label) = parse_node_token(base)?;
            let label = if label.is_empty() { id.clone() } else { label };
            if let Some(existing) = nodes.iter_mut().find(|(node_id, _)| *node_id == id) {
                if existing.1 == existing.0 && label != id {
                    existing.1 = label.clone();
                }
            } else {
                if nodes.len() >= MAX_NODES {
                    return None;
                }
                nodes.push((id.clone(), label));
            }
            current.items.push(Item::Node { id, span });
        }
    }
    if stack.len() != 1 {
        return None;
    }
    let root = stack.pop()?;
    let known: Vec<&str> = nodes.iter().map(|(id, _)| id.as_str()).collect();
    for edge in &edges {
        if !known.contains(&edge.from.as_str()) || !known.contains(&edge.to.as_str()) {
            return None;
        }
    }
    let mut links = HashMap::new();
    for (id, url) in clicks {
        if !known.contains(&id.as_str()) {
            return None;
        }
        links.insert(id, url);
    }
    let mut definitions: Vec<(String, NodeStyle)> = Vec::new();
    for (name, raw) in class_defs {
        definitions.push((name, parse_node_style(&raw)?));
    }
    let mut styles: HashMap<String, NodeStyle> = HashMap::new();
    for (ids_group, class_name) in class_assignments {
        let (_, defined) = definitions.iter().find(|(name, _)| *name == class_name)?;
        for id in ids_group {
            if !known.contains(&id.as_str()) {
                return None;
            }
            let style = styles.entry(id).or_default();
            merge_node_style(style, defined);
        }
    }
    for (id, raw) in node_styles {
        if !known.contains(&id.as_str()) {
            return None;
        }
        let style = styles.entry(id).or_default();
        apply_node_style(style, &raw)?;
    }
    Some(BlockDiagram {
        nodes,
        root,
        edges,
        links,
        styles,
    })
}

fn split_span(token: &str) -> Option<(&str, usize)> {
    let Some((base, span)) = token.rsplit_once(':') else {
        return Some((token, 1));
    };
    if let Ok(span) = span.trim().parse::<usize>() {
        if base.is_empty() || span == 0 || span > MAX_COLUMNS {
            return None;
        }
        return Some((base, span));
    }
    Some((token, 1))
}

fn split_items(line: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quoted = false;
    for ch in line.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                current.push(ch);
            }
            '[' | '(' | '{' if !quoted => {
                depth += 1;
                current.push(ch);
            }
            ']' | ')' | '}' if !quoted => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
                current.push(ch);
            }
            ch if ch.is_whitespace() && !quoted && depth == 0 => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if quoted || depth != 0 {
        return None;
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Some(tokens)
}

fn parse_node_token(token: &str) -> Option<(String, String)> {
    let token = token.trim();
    if token.is_empty() {
        return None;
    }
    let id_end = token.find(['[', '(', '{']).unwrap_or(token.len());
    let id = token[..id_end].trim();
    if id.is_empty()
        || !id
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '-')
    {
        return None;
    }
    let rest = &token[id_end..];
    if rest.is_empty() {
        return Some((id.to_owned(), String::new()));
    }
    let (open, close) = if rest.starts_with("((") && rest.ends_with("))") {
        ("((", "))")
    } else if rest.starts_with("[[") && rest.ends_with("]]") {
        ("[[", "]]")
    } else if rest.starts_with('[') && rest.ends_with(']') {
        ("[", "]")
    } else if rest.starts_with('(') && rest.ends_with(')') {
        ("(", ")")
    } else if rest.starts_with("{{") && rest.ends_with("}}") {
        ("{{", "}}")
    } else if rest.starts_with('{') && rest.ends_with('}') {
        ("{", "}")
    } else {
        return None;
    };
    let inner = &rest[open.len()..rest.len() - close.len()];
    let inner = inner.trim();
    let inner = inner
        .strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'))
        .unwrap_or(inner)
        .trim();
    if inner.is_empty() {
        return None;
    }
    Some((id.to_owned(), inner.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_columns_nested_groups_spans_and_edges() {
        let diagram = parse(
            "block-beta\n  columns 3\n  a[\"Frontend\"] b space\n  block:api[\"API\"]\n    columns 2\n    c(\"Auth\") d{{Cache}}:2\n  end\n  a --> c\n  b --- d",
        )
        .expect("parse");
        assert_eq!(diagram.nodes.len(), 4);
        assert_eq!(diagram.nodes[0].1, "Frontend");
        assert_eq!(diagram.root.columns, 3);
        assert_eq!(diagram.root.items.len(), 4);
        assert!(
            matches!(&diagram.root.items[3], Item::Group(group) if group.label.as_deref() == Some("API") && group.columns == 2)
        );
        assert_eq!(diagram.edges.len(), 2);
        assert!(diagram.edges[0].arrow);
        assert!(!diagram.edges[1].arrow);
    }

    #[test]
    fn parses_block_classes_and_styles() {
        let diagram = parse(
            "block-beta\n columns 2\n classDef hot fill:#f8e1e1,stroke:#d33,color:#900\n a[\"A\"] b[\"B\"]\n class a hot\n style b fill:#eef,stroke-width:2px",
        )
        .expect("parse");
        assert_eq!(
            diagram.styles.get("a").and_then(|style| style.fill),
            Some(egui::Color32::from_rgb(0xf8, 0xe1, 0xe1))
        );
        assert_eq!(
            diagram.styles.get("b").and_then(|style| style.stroke_width),
            Some(2.0)
        );
        assert!(parse("block-beta\n a b\n style missing fill:#fff").is_none());
        assert!(parse("block-beta\n a b\n classDef hot fill:#fff\n class a cold").is_none());
    }

    #[test]
    fn parses_click_links() {
        let diagram = parse(
            "block-beta\n a[\"Start\"] b[\"End\"]\n click a \"https://example.com/start\"\n click b href \"https://example.com/end\"",
        )
        .expect("parse");
        assert_eq!(
            diagram.links.get("a").map(String::as_str),
            Some("https://example.com/start")
        );
        assert_eq!(
            diagram.links.get("b").map(String::as_str),
            Some("https://example.com/end")
        );
        assert!(parse("block-beta\n a b\n click a \"javascript:alert(1)\"").is_none());
        assert!(parse("block-beta\n a b\n click missing \"https://example.com\"").is_none());
    }

    #[test]
    fn rejects_invalid_block_diagram() {
        assert!(parse("block-beta\n  columns 0\n  a").is_none());
        assert!(parse("block-beta\n  block:g\n  a").is_none());
        assert!(parse("block-beta\n  end").is_none());
        assert!(parse("block-beta\n  a --> missing").is_none());
        assert!(parse("block-beta\n  a[broken").is_none());
        assert!(parse("flowchart LR\n A-->B").is_none());
        assert!(!is_block("pie\n \"A\" : 1"));
        assert!(is_block("%% x\nblock-beta\n a"));
    }
}
