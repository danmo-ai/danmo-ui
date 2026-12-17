//! Mermaid renderers with shared click-link and style directives across diagram types.
//!
//! Flowcharts support the common `flowchart LR|TD` subset (`A[Label] --> B[Label]`,
//! plain ids and `--` edges). Sequence diagrams support participants / actors,
//! `->>` / `-->>` / `->` / `-->` messages (including self messages), notes and
//! loop / alt / opt block labels. Class diagrams support classes with member
//! blocks, inheritance / realization / composition / aggregation / association /
//! dependency relations and labels. State diagrams support `[*]` pseudo states,
//! labelled transitions, aliases and `direction`. Requirement diagrams support
//! requirements / elements with fields and labelled relations. xychart-beta
//! renders bar and line series over axes. Kanban boards render columns of
//! cards. Packet diagrams render bit-field rows. Architecture diagrams render
//! grouped services and connections. Anything else falls back to the source
//! card in `render_mermaid`.

mod architecture;
mod block;
mod class;
mod directives;
mod er;
mod gantt;
mod gitgraph;
mod journey;
mod kanban;
mod mindmap;
mod packet;
mod pie;
mod quadrant;
mod requirement;
mod sankey;
mod sequence;
mod state;
mod timeline;
mod xychart;

pub(crate) use directives::{link_interaction, DiagramDirectives};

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
    url: Option<String>,
    style: NodeStyle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct NodeStyle {
    pub(crate) fill: Option<egui::Color32>,
    pub(crate) stroke: Option<egui::Color32>,
    pub(crate) color: Option<egui::Color32>,
    pub(crate) stroke_width: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct EdgeStyle {
    stroke: Option<egui::Color32>,
    stroke_width: Option<f32>,
    dashed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Edge {
    from: usize,
    to: usize,
    label: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Subgraph {
    title: String,
    nodes: Vec<usize>,
    depth: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct Diagram {
    direction: Direction,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    edge_styles: Vec<EdgeStyle>,
    subgraphs: Vec<Subgraph>,
}

/// Render a parsed diagram. Returns the layout caption when supported.
pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    if sequence::is_sequence(source) {
        return sequence::show(ui, theme, source);
    }
    if class::is_class_diagram(source) {
        return class::show(ui, theme, source);
    }
    if state::is_state_diagram(source) {
        return state::show(ui, theme, source);
    }
    if er::is_er_diagram(source) {
        return er::show(ui, theme, source);
    }
    if pie::is_pie(source) {
        return pie::show(ui, theme, source);
    }
    if gantt::is_gantt(source) {
        return gantt::show(ui, theme, source);
    }
    if mindmap::is_mindmap(source) {
        return mindmap::show(ui, theme, source);
    }
    if timeline::is_timeline(source) {
        return timeline::show(ui, theme, source);
    }
    if journey::is_journey(source) {
        return journey::show(ui, theme, source);
    }
    if quadrant::is_quadrant(source) {
        return quadrant::show(ui, theme, source);
    }
    if gitgraph::is_git_graph(source) {
        return gitgraph::show(ui, theme, source);
    }
    if sankey::is_sankey(source) {
        return sankey::show(ui, theme, source);
    }
    if block::is_block(source) {
        return block::show(ui, theme, source);
    }
    if requirement::is_requirement(source) {
        return requirement::show(ui, theme, source);
    }
    if xychart::is_xychart(source) {
        return xychart::show(ui, theme, source);
    }
    if kanban::is_kanban(source) {
        return kanban::show(ui, theme, source);
    }
    if packet::is_packet(source) {
        return packet::show(ui, theme, source);
    }
    if architecture::is_architecture(source) {
        return architecture::show(ui, theme, source);
    }
    let diagram = parse(source)?;
    if diagram.nodes.is_empty() {
        return None;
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
                node.style.color.unwrap_or(theme.palette.label_primary),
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

    let padding = if diagram.subgraphs.is_empty() {
        4.0
    } else {
        22.0
    };
    let size = Vec2::new(
        total.x.max(120.0) + padding * 2.0,
        total.y.max(node_height) + padding * 2.0,
    );
    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-diagram")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = rect.min + Vec2::splat(padding);
            let painter = ui.painter();
            let node_rects: Vec<Rect> = positions
                .iter()
                .enumerate()
                .map(|(index, pos)| {
                    Rect::from_min_size(origin + *pos, Vec2::new(widths[index], node_height))
                })
                .collect();

            // Subgraph frames sit behind edges and nodes, outer groups first.
            let mut groups: Vec<(&Subgraph, Rect)> = diagram
                .subgraphs
                .iter()
                .filter_map(|group| {
                    let mut rect: Option<Rect> = None;
                    for node in &group.nodes {
                        let node_rect = *node_rects.get(*node)?;
                        rect = Some(match rect {
                            Some(current) => current.union(node_rect),
                            None => node_rect,
                        });
                    }
                    let rect = rect?;
                    Some((
                        group,
                        Rect::from_min_max(
                            Pos2::new(rect.left() - 12.0, rect.top() - 20.0),
                            Pos2::new(rect.right() + 12.0, rect.bottom() + 12.0),
                        ),
                    ))
                })
                .collect();
            groups.sort_by_key(|(group, _)| group.depth);
            let group_font = theme.small_font();
            for (group, frame) in groups {
                painter.rect_filled(
                    frame,
                    CornerRadius::same(theme.radius.control),
                    theme.palette.surface_inset,
                );
                painter.rect_stroke(
                    frame,
                    CornerRadius::same(theme.radius.control),
                    Stroke::new(1.0, theme.palette.border_subtle),
                    egui::StrokeKind::Inside,
                );
                if !group.title.is_empty() {
                    let label = painter.layout_no_wrap(
                        group.title.clone(),
                        group_font.clone(),
                        theme.palette.label_secondary,
                    );
                    painter.galley(
                        Pos2::new(frame.left() + 8.0, frame.top() + 2.0),
                        label,
                        theme.palette.label_secondary,
                    );
                }
            }

            for (edge_index, edge) in diagram.edges.iter().enumerate() {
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
                let style = diagram
                    .edge_styles
                    .get(edge_index)
                    .copied()
                    .unwrap_or_default();
                let color = style.stroke.unwrap_or(theme.palette.accent);
                let width = style.stroke_width.unwrap_or(1.4).clamp(0.5, 6.0);
                let direction = (end - start).normalized();
                let line_end = end - direction * 8.0;
                if style.dashed {
                    paint_dashed_line(painter, start, line_end, Stroke::new(width, color));
                } else {
                    painter.line_segment([start, end], Stroke::new(width, color));
                }
                let normal = Vec2::new(-direction.y, direction.x);
                let tip = end;
                let a = tip - direction * 7.0 + normal * 4.0;
                let b = tip - direction * 7.0 - normal * 4.0;
                painter.add(egui::Shape::convex_polygon(
                    vec![tip, a, b],
                    color,
                    Stroke::NONE,
                ));
                if let Some(label) = &edge.label {
                    let galley = painter.layout_no_wrap(
                        label.clone(),
                        theme.small_font(),
                        theme.palette.label_secondary,
                    );
                    let center = start + (end - start) * 0.5;
                    let chip = Rect::from_center_size(center, galley.size() + Vec2::new(10.0, 4.0));
                    painter.rect_filled(
                        chip,
                        CornerRadius::same(theme.radius.button),
                        theme.palette.bg_base,
                    );
                    painter.rect_stroke(
                        chip,
                        CornerRadius::same(theme.radius.button),
                        Stroke::new(1.0, theme.palette.border_subtle),
                        egui::StrokeKind::Inside,
                    );
                    painter.galley(
                        Pos2::new(
                            chip.center().x - galley.size().x / 2.0,
                            chip.center().y - galley.size().y / 2.0,
                        ),
                        galley,
                        theme.palette.label_secondary,
                    );
                }
            }

            for (index, node_rect) in node_rects.iter().enumerate() {
                let node = &diagram.nodes[index];
                let mut highlighted = false;
                if let Some(url) = &node.url {
                    let id = ui.scope_id().with(("danmo-mermaid-link", index));
                    let response = ui
                        .interact(*node_rect, id, Sense::click())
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
                            format!("{}（{}）", node.label, url),
                        )
                    });
                    highlighted = response.hovered() || response.has_focus();
                }
                let fill = node.style.fill.unwrap_or(if highlighted {
                    theme.palette.accent_surface
                } else {
                    theme.palette.surface_inset
                });
                let stroke_color = node.style.stroke.unwrap_or(if highlighted {
                    theme.palette.accent
                } else {
                    theme.palette.accent_border
                });
                let stroke_width = node
                    .style
                    .stroke_width
                    .unwrap_or(if highlighted { 1.5 } else { 1.0 })
                    .clamp(0.5, 6.0);
                painter.rect_filled(*node_rect, CornerRadius::same(theme.radius.control), fill);
                painter.rect_stroke(
                    *node_rect,
                    CornerRadius::same(theme.radius.control),
                    Stroke::new(stroke_width, stroke_color),
                    egui::StrokeKind::Inside,
                );
                let galley = &labels[index];
                painter.galley(
                    Pos2::new(
                        node_rect.center().x - galley.size().x / 2.0,
                        node_rect.center().y - galley.size().y / 2.0,
                    ),
                    galley.clone(),
                    node.style.color.unwrap_or(theme.palette.label_primary),
                );
            }
        });
    Some("flowchart · 自动布局")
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
    let mut clicks: Vec<(String, String)> = Vec::new();
    let mut class_defs: Vec<(String, String)> = Vec::new();
    let mut class_assignments: Vec<(Vec<String>, String)> = Vec::new();
    let mut inline_classes: Vec<(String, String)> = Vec::new();
    let mut node_styles: Vec<(String, String)> = Vec::new();
    let mut link_styles: Vec<(Option<usize>, String)> = Vec::new();
    let mut subgraphs: Vec<Subgraph> = Vec::new();
    let mut open_groups: Vec<usize> = Vec::new();
    for line in lines {
        if line.starts_with("%%") {
            continue;
        }
        if line == "end" {
            open_groups.pop();
            continue;
        }
        if line == "subgraph"
            || line.starts_with("subgraph ")
            || line.starts_with("subgraph\t")
            || line.starts_with("subgraph[")
        {
            if subgraphs.len() >= 20 || open_groups.len() >= 4 {
                return None;
            }
            let title = parse_subgraph_title(line["subgraph".len()..].trim())?;
            let index = subgraphs.len();
            subgraphs.push(Subgraph {
                title,
                nodes: Vec::new(),
                depth: open_groups.len(),
            });
            open_groups.push(index);
            continue;
        }
        if let Some(rest) = line.strip_prefix("click ") {
            let (id, url) = parse_click(rest)?;
            if clicks.len() >= 40 || clicks.iter().any(|(existing, _)| *existing == id) {
                return None;
            }
            clicks.push((id, url));
            continue;
        }
        if let Some(rest) = line.strip_prefix("classDef ") {
            let (name, style) = split_once_whitespace(rest)?;
            class_defs.push((name.to_owned(), style.to_owned()));
            continue;
        }
        if let Some(rest) = line.strip_prefix("class ") {
            let (ids, class_name) = split_last_whitespace(rest)?;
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
            let (id, style) = split_once_whitespace(rest)?;
            node_styles.push((id.to_owned(), style.to_owned()));
            continue;
        }
        if let Some(rest) = line.strip_prefix("linkStyle ") {
            let (targets, style) = split_once_whitespace(rest)?;
            let style = style.to_owned();
            if targets.eq_ignore_ascii_case("default") {
                link_styles.push((None, style));
            } else {
                for target in targets.split(',').map(str::trim).filter(|t| !t.is_empty()) {
                    let index: usize = target.parse().ok()?;
                    link_styles.push((Some(index), style.clone()));
                }
            }
            continue;
        }
        let (left, label, right) = parse_flow_link(line)?;
        if left.is_empty() {
            continue;
        }
        let from = intern(&mut nodes, left, &mut inline_classes)?;
        for group in &open_groups {
            let members = &mut subgraphs[*group].nodes;
            if !members.contains(&from) {
                members.push(from);
            }
        }
        if let Some(right) = right {
            if right.is_empty() {
                continue;
            }
            let to = intern(&mut nodes, right, &mut inline_classes)?;
            for group in &open_groups {
                let members = &mut subgraphs[*group].nodes;
                if !members.contains(&to) {
                    members.push(to);
                }
            }
            edges.push(Edge {
                from,
                to,
                label: label.map(str::to_owned),
            });
        }
        if nodes.len() > 40 || edges.len() > 80 || subgraphs.len() > 20 {
            return None;
        }
    }
    if !open_groups.is_empty() {
        return None;
    }
    for (id, url) in clicks {
        let node = nodes.iter_mut().find(|node| node.id == id)?;
        node.url = Some(url);
    }
    let mut definitions: Vec<(String, NodeStyle)> = Vec::new();
    for (name, raw) in class_defs {
        let mut style = NodeStyle::default();
        apply_node_style(&mut style, &raw)?;
        definitions.push((name, style));
    }
    let mut pending = class_assignments
        .into_iter()
        .flat_map(|(ids, class_name)| ids.into_iter().map(move |id| (id, class_name.clone())))
        .collect::<Vec<_>>();
    pending.extend(inline_classes);
    for (id, class_name) in pending {
        let (_, defined) = definitions.iter().find(|(name, _)| *name == class_name)?;
        let node = nodes.iter_mut().find(|node| node.id == id)?;
        merge_node_style(&mut node.style, defined);
    }
    for (id, raw) in node_styles {
        let node = nodes.iter_mut().find(|node| node.id == id)?;
        apply_node_style(&mut node.style, &raw)?;
    }
    let mut indexed_styles: Vec<(usize, EdgeStyle)> = Vec::new();
    let mut default_edge = EdgeStyle::default();
    for (target, raw) in link_styles {
        let mut style = EdgeStyle::default();
        apply_edge_style(&mut style, &raw)?;
        if let Some(index) = target {
            if index >= edges.len() {
                return None;
            }
            indexed_styles.push((index, style));
        } else {
            merge_edge_style(&mut default_edge, style);
        }
    }
    let edge_styles: Vec<EdgeStyle> = (0..edges.len())
        .map(|index| {
            let mut style = default_edge;
            for (target, extra) in &indexed_styles {
                if *target == index {
                    merge_edge_style(&mut style, *extra);
                }
            }
            style
        })
        .collect();
    if nodes.is_empty() {
        return None;
    }
    Some(Diagram {
        direction,
        nodes,
        edges,
        edge_styles,
        subgraphs,
    })
}

fn parse_subgraph_title(rest: &str) -> Option<String> {
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    if let Some(open) = rest.find('[') {
        if !rest.ends_with(']') {
            return None;
        }
        let title = rest[open + 1..rest.len() - 1]
            .trim()
            .trim_matches('"')
            .trim();
        if title.is_empty() {
            return None;
        }
        return Some(title.to_owned());
    }
    let title = rest.trim_matches('"').trim();
    (!title.is_empty()).then(|| title.to_owned())
}

fn parse_flow_link(line: &str) -> Option<(&str, Option<&str>, Option<&str>)> {
    let line = line.trim();
    for arrow in ["-->", "---"] {
        if let Some((left_raw, right_raw)) = line.split_once(arrow) {
            let mut left = left_raw.trim();
            let mut right = right_raw.trim();
            let mut label = None;
            if let Some(rest) = right.strip_prefix('|') {
                let (name, remainder) = rest.split_once('|')?;
                let name = name.trim();
                if name.is_empty() {
                    return None;
                }
                label = Some(name);
                right = remainder.trim();
            } else if !left.contains('[')
                && !left.contains('{')
                && !left.contains('(')
                && left.contains("--")
            {
                let (node_part, name) = left.rsplit_once("--")?;
                let node = node_part.trim();
                let name = name.trim();
                if !node.is_empty() && !name.is_empty() {
                    left = node;
                    label = Some(name);
                }
            }
            return Some((left, label, Some(right)));
        }
    }
    Some((line, None, None))
}

fn paint_dashed_line(painter: &egui::Painter, start: Pos2, end: Pos2, stroke: Stroke) {
    let delta = end - start;
    let length = delta.length();
    if length < 0.5 {
        return;
    }
    let direction = delta / length;
    let mut cursor = 0.0;
    while cursor < length {
        let segment_end = (cursor + 5.0).min(length);
        painter.line_segment(
            [start + direction * cursor, start + direction * segment_end],
            stroke,
        );
        cursor += 9.0;
    }
}

fn split_once_whitespace(text: &str) -> Option<(&str, &str)> {
    let trimmed = text.trim();
    let split = trimmed.find(char::is_whitespace)?;
    let first = trimmed[..split].trim();
    let second = trimmed[split..].trim();
    (!first.is_empty() && !second.is_empty()).then_some((first, second))
}

fn split_last_whitespace(text: &str) -> Option<(&str, &str)> {
    let trimmed = text.trim();
    let split = trimmed.rfind(char::is_whitespace)?;
    let first = trimmed[..split].trim();
    let second = trimmed[split..].trim();
    (!first.is_empty() && !second.is_empty()).then_some((first, second))
}

fn parse_style_color(value: &str) -> Option<egui::Color32> {
    let value = value.trim().trim_matches('"');
    if value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("transparent") {
        return Some(egui::Color32::TRANSPARENT);
    }
    let hex = value.strip_prefix('#')?;
    let parse = |slice: &str| u8::from_str_radix(slice, 16).ok();
    match hex.len() {
        3 => {
            let r = parse(&hex[0..1])?;
            let g = parse(&hex[1..2])?;
            let b = parse(&hex[2..3])?;
            Some(egui::Color32::from_rgb(r * 17, g * 17, b * 17))
        }
        6 => Some(egui::Color32::from_rgb(
            parse(&hex[0..2])?,
            parse(&hex[2..4])?,
            parse(&hex[4..6])?,
        )),
        8 => Some(egui::Color32::from_rgba_unmultiplied(
            parse(&hex[0..2])?,
            parse(&hex[2..4])?,
            parse(&hex[4..6])?,
            parse(&hex[6..8])?,
        )),
        _ => None,
    }
}

pub(crate) fn split_once_whitespace_pub(text: &str) -> Option<(&str, &str)> {
    split_once_whitespace(text)
}

pub(crate) fn split_last_whitespace_pub(text: &str) -> Option<(&str, &str)> {
    split_last_whitespace(text)
}

pub(crate) fn parse_node_style(raw: &str) -> Option<NodeStyle> {
    let mut style = NodeStyle::default();
    apply_node_style(&mut style, raw)?;
    Some(style)
}

pub(crate) fn apply_node_style(style: &mut NodeStyle, raw: &str) -> Option<()> {
    for declaration in raw.split(',').map(str::trim).filter(|d| !d.is_empty()) {
        let (key, value) = declaration.split_once(':')?;
        match key.trim().to_ascii_lowercase().as_str() {
            "fill" => style.fill = Some(parse_style_color(value)?),
            "stroke" => style.stroke = Some(parse_style_color(value)?),
            "color" => style.color = Some(parse_style_color(value)?),
            "stroke-width" => {
                let value = value.trim().trim_end_matches("px").trim();
                let width: f32 = value.parse().ok()?;
                if !width.is_finite() || width <= 0.0 {
                    return None;
                }
                style.stroke_width = Some(width);
            }
            "font-size" | "stroke-dasharray" | "opacity" => {}
            _ => return None,
        }
    }
    Some(())
}

pub(crate) fn merge_node_style(target: &mut NodeStyle, source: &NodeStyle) {
    if source.fill.is_some() {
        target.fill = source.fill;
    }
    if source.stroke.is_some() {
        target.stroke = source.stroke;
    }
    if source.color.is_some() {
        target.color = source.color;
    }
    if source.stroke_width.is_some() {
        target.stroke_width = source.stroke_width;
    }
}

fn apply_edge_style(style: &mut EdgeStyle, raw: &str) -> Option<()> {
    for declaration in raw.split(',').map(str::trim).filter(|d| !d.is_empty()) {
        let (key, value) = declaration.split_once(':')?;
        match key.trim().to_ascii_lowercase().as_str() {
            "stroke" => style.stroke = Some(parse_style_color(value)?),
            "stroke-width" => {
                let value = value.trim().trim_end_matches("px").trim();
                let width: f32 = value.parse().ok()?;
                if !width.is_finite() || width <= 0.0 {
                    return None;
                }
                style.stroke_width = Some(width);
            }
            "stroke-dasharray" => {
                let value = value.trim();
                style.dashed = !(value == "0" || value.eq_ignore_ascii_case("none"));
            }
            "color" | "font-size" | "opacity" => {}
            _ => return None,
        }
    }
    Some(())
}

fn merge_edge_style(target: &mut EdgeStyle, source: EdgeStyle) {
    if source.stroke.is_some() {
        target.stroke = source.stroke;
    }
    if source.stroke_width.is_some() {
        target.stroke_width = source.stroke_width;
    }
    target.dashed |= source.dashed;
}

pub(crate) fn parse_click(rest: &str) -> Option<(String, String)> {
    let tokens = split_click_tokens(rest)?;
    let id = tokens.first()?.trim();
    if id.is_empty() {
        return None;
    }
    let rest = match tokens.get(1).map(String::as_str) {
        Some("href") => tokens.get(2)?,
        Some("call") | Some("callback") => return None,
        Some(_) => tokens.get(1)?,
        None => return None,
    };
    let url = rest.trim();
    let supported =
        url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:");
    if !supported {
        return None;
    }
    Some((id.to_owned(), url.to_owned()))
}

fn split_click_tokens(rest: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                if quoted {
                    tokens.push(std::mem::take(&mut current));
                    quoted = false;
                } else if !current.trim().is_empty() {
                    return None;
                } else {
                    current.clear();
                    quoted = true;
                }
            }
            '\\' if quoted => {
                let next = chars.next()?;
                current.push(next);
            }
            ch if ch.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if quoted {
        return None;
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Some(tokens)
}

fn intern(
    nodes: &mut Vec<Node>,
    token: &str,
    inline_classes: &mut Vec<(String, String)>,
) -> Option<usize> {
    let token = token.trim().trim_end_matches(';');
    if token.is_empty() {
        return None;
    }
    let (token, class_name) = if let Some((token, class_name)) = token.split_once(":::") {
        let class_name = class_name.trim();
        if class_name.is_empty() {
            return None;
        }
        (token.trim(), Some(class_name.to_owned()))
    } else {
        (token, None)
    };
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
    let index = if let Some(index) = nodes.iter().position(|node| node.id == id) {
        if nodes[index].label == nodes[index].id && label != id {
            nodes[index].label = label.to_owned();
        }
        index
    } else {
        nodes.push(Node {
            id: id.to_owned(),
            label: label.to_owned(),
            url: None,
            style: NodeStyle::default(),
        });
        nodes.len() - 1
    };
    if let Some(class_name) = class_name {
        inline_classes.push((id.to_owned(), class_name));
    }
    Some(index)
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
        assert!(parse("classDiagram\n A <|-- B").is_none());
        assert!(parse("stateDiagram-v2\n A --> B").is_none());
        assert!(parse("flowchart TD\n subgraph x\n A").is_none());
        assert!(parse("flowchart TD\n subgraph\n A\n end").is_none());
        assert!(parse("flowchart TD\n subgraph x\n A\n end").is_some());
        assert!(parse("").is_none());
    }

    #[test]
    fn sequence_diagrams_are_routed_to_the_sequence_renderer() {
        assert!(sequence::is_sequence("\n  sequenceDiagram\n A->>B: hi"));
        assert!(!sequence::is_sequence("flowchart LR\n A-->B"));
    }

    #[test]
    fn parses_class_styles_node_styles_and_link_styles() {
        let diagram = parse(
            "flowchart LR\n  classDef hot fill:#f8e1e1,stroke:#d33,color:#900\n  A[Start]:::hot --> B[End]\n  style B fill:#eef,stroke-width:2px\n  class A hot\n  linkStyle default stroke:#888\n  linkStyle 0 stroke:#0a0,stroke-dasharray:5",
        )
        .expect("parse");
        assert_eq!(
            diagram.nodes[0].style.fill,
            Some(egui::Color32::from_rgb(0xf8, 0xe1, 0xe1))
        );
        assert_eq!(
            diagram.nodes[0].style.color,
            Some(egui::Color32::from_rgb(0x99, 0x00, 0x00))
        );
        assert_eq!(
            diagram.nodes[1].style.fill,
            Some(egui::Color32::from_rgb(0xee, 0xee, 0xff))
        );
        assert_eq!(diagram.nodes[1].style.stroke_width, Some(2.0));
        let edge = diagram.edge_styles[0];
        assert_eq!(edge.stroke, Some(egui::Color32::from_rgb(0x00, 0xaa, 0x00)));
        assert!(edge.dashed);
        let default =
            parse("flowchart LR\n A --> B\n linkStyle default stroke:#888").expect("parse");
        assert_eq!(
            default.edge_styles[0].stroke,
            Some(egui::Color32::from_rgb(0x88, 0x88, 0x88))
        );
    }

    #[test]
    fn rejects_invalid_style_syntax() {
        assert!(parse("flowchart LR\n A --> B\n style A fill:rgb(1,2,3)").is_none());
        assert!(parse("flowchart LR\n A --> B\n style missing fill:#fff").is_none());
        assert!(parse("flowchart LR\n A --> B\n classDef hot fill:#fff\n class A cold").is_none());
        assert!(parse("flowchart LR\n A --> B\n linkStyle 3 stroke:#fff").is_none());
        assert!(parse("flowchart LR\n A --> B\n linkStyle default bogus").is_none());
    }

    #[test]
    fn parses_click_links() {
        let diagram = parse(
            "flowchart LR\n  A[文档] --> B[完成]\n  click A \"https://example.com/docs\"\n  click B href \"https://example.com/done\" \"完成页\"",
        )
        .expect("parse");
        assert_eq!(
            diagram.nodes[0].url.as_deref(),
            Some("https://example.com/docs")
        );
        assert_eq!(
            diagram.nodes[1].url.as_deref(),
            Some("https://example.com/done")
        );
        assert!(parse("flowchart LR\n A --> B\n click A \"javascript:alert(1)\"").is_none());
        assert!(parse("flowchart LR\n A --> B\n click A call callback()").is_none());
        assert!(parse("flowchart LR\n A --> B\n click missing \"https://example.com\"").is_none());
        assert!(parse("flowchart LR\n A --> B\n click A \"https://example.com\"\n click A \"https://example.com\"").is_none());
    }

    #[test]
    fn parses_subgraphs_and_edge_labels() {
        let diagram = parse(
            "flowchart LR\n subgraph core [Core]\n A[Load] -->|ok| B[Parse]\n subgraph inner [Inner]\n B -- failed --> C[Retry]\n end\n end\n C --- Drop",
        )
        .expect("parse");
        assert_eq!(diagram.subgraphs.len(), 2);
        assert_eq!(diagram.subgraphs[0].title, "Core");
        assert_eq!(diagram.subgraphs[0].depth, 0);
        assert_eq!(diagram.subgraphs[1].title, "Inner");
        assert_eq!(diagram.subgraphs[1].depth, 1);
        assert_eq!(diagram.subgraphs[0].nodes.len(), 3);
        assert_eq!(diagram.subgraphs[1].nodes.len(), 2);
        assert_eq!(diagram.edges.len(), 3);
        assert_eq!(diagram.edges[0].label.as_deref(), Some("ok"));
        assert_eq!(diagram.edges[1].label.as_deref(), Some("failed"));
        assert_eq!(diagram.edges[2].label, None);
        let plain = parse("graph TD\n A[One --- two] --> B\n subgraph group\n C\n end").unwrap();
        assert_eq!(plain.nodes.len(), 3);
        assert_eq!(plain.subgraphs[0].title, "group");
        assert_eq!(plain.subgraphs[0].nodes.len(), 1);
        assert!(parse("flowchart LR\n A -->|unclosed B").is_none());
        assert!(parse("flowchart LR\n subgraph deep\n subgraph deeper\n subgraph too deep\n subgraph four\n subgraph five\n A\n end\n end\n end\n end\n end").is_none());
    }

    #[test]
    fn levels_follow_edges() {
        let diagram = parse("graph TD\nA --> B\nB --> C\nA --> C").unwrap();
        assert_eq!(levels(&diagram), vec![0, 1, 2]);
    }
}
