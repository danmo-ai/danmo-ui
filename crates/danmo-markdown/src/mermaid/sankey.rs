//! Mermaid sankey-beta flow diagram parsing and rendering.

use std::collections::{HashMap, VecDeque};

use egui::{CornerRadius, Pos2, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::Theme;

use super::{link_interaction, DiagramDirectives, NodeStyle};

#[derive(Clone, Debug, PartialEq)]
struct Link {
    from: usize,
    to: usize,
    value: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Sankey {
    labels: Vec<String>,
    links: Vec<Link>,
    click_links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

const MAX_NODES: usize = 24;
const MAX_LINKS: usize = 48;

pub(crate) fn is_sankey(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| {
            line.split_whitespace().next().is_some_and(|first| {
                first.eq_ignore_ascii_case("sankey-beta") || first.eq_ignore_ascii_case("sankey")
            })
        })
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let sankey = parse(source)?;
    paint(ui, theme, &sankey);
    Some("sankey · 桑基图布局")
}

fn palette(theme: &Theme) -> [egui::Color32; 8] {
    let p = &theme.palette;
    [
        p.accent,
        p.success,
        p.warning,
        p.syntax.type_name,
        p.syntax.keyword,
        p.syntax.function,
        p.danger,
        p.syntax.string,
    ]
}

fn paint(ui: &mut Ui, theme: &Theme, sankey: &Sankey) {
    let label_font = theme.small_font();
    let node_width = 14.0;
    let column_gap = 168.0;
    let node_gap = 28.0;
    let max_height = 280.0;
    let labels: Vec<_> = sankey
        .labels
        .iter()
        .map(|label| {
            ui.painter().layout_no_wrap(
                label.clone(),
                label_font.clone(),
                sankey
                    .styles
                    .get(label)
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_secondary),
            )
        })
        .collect();
    let label_width = labels
        .iter()
        .map(|galley| galley.size().x)
        .fold(60.0_f32, f32::max);
    let levels = levels(sankey);
    let level_count = levels.iter().copied().max().unwrap_or(0) + 1;
    let mut columns: Vec<Vec<usize>> = vec![Vec::new(); level_count];
    for (index, level) in levels.iter().enumerate() {
        columns[*level].push(index);
    }

    let mut incoming = vec![0.0_f32; sankey.labels.len()];
    let mut outgoing = vec![0.0_f32; sankey.labels.len()];
    for link in &sankey.links {
        outgoing[link.from] += link.value;
        incoming[link.to] += link.value;
    }
    let throughput: Vec<f32> = (0..sankey.labels.len())
        .map(|index| incoming[index].max(outgoing[index]).max(0.0001))
        .collect();
    let mut max_column_units = 0.0_f32;
    let mut max_column_count = 1usize;
    for column in &columns {
        let units: f32 = column.iter().map(|index| throughput[*index]).sum();
        max_column_units = max_column_units.max(units);
        max_column_count = max_column_count.max(column.len());
    }
    let usable_height =
        (max_height - node_gap * max_column_count.saturating_sub(1) as f32).max(60.0);
    let scale = usable_height / max_column_units.max(0.0001);
    let node_heights: Vec<f32> = throughput
        .iter()
        .map(|units| (units * scale).max(4.0))
        .collect();
    let tallest_column: f32 = columns
        .iter()
        .map(|column| {
            let sum: f32 = column.iter().map(|index| node_heights[*index]).sum();
            sum + node_gap * column.len().saturating_sub(1) as f32
        })
        .fold(0.0_f32, f32::max);
    let top_padding = 24.0;
    let chart_height = tallest_column.max(40.0);
    let mut node_positions = vec![Vec2::ZERO; sankey.labels.len()];
    for (level, column) in columns.iter().enumerate() {
        let column_height: f32 = column.iter().map(|index| node_heights[*index]).sum::<f32>()
            + node_gap * column.len().saturating_sub(1) as f32;
        let mut y = top_padding + (chart_height - column_height) / 2.0;
        for index in column {
            node_positions[*index] = Vec2::new(level as f32 * column_gap, y);
            y += node_heights[*index] + node_gap;
        }
    }
    let content_width = (level_count.saturating_sub(1) as f32) * column_gap + node_width;
    let total_width = content_width + label_width.max(90.0) + 20.0;
    let total_height = top_padding + chart_height + 18.0;
    let size = Vec2::new(total_width, total_height);
    let colors = palette(theme);
    let node_colors: Vec<egui::Color32> = (0..sankey.labels.len())
        .map(|index| {
            sankey
                .styles
                .get(&sankey.labels[index])
                .and_then(|style| style.fill)
                .unwrap_or(colors[index % colors.len()])
        })
        .collect();

    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-sankey-diagram")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = rect.min + Vec2::new(4.0, 2.0);
            let painter = ui.painter();
            let mut outgoing_offset = vec![0.0_f32; sankey.labels.len()];
            let mut incoming_offset = vec![0.0_f32; sankey.labels.len()];

            for link in &sankey.links {
                let source_pos = node_positions[link.from];
                let target_pos = node_positions[link.to];
                let thickness = (link.value * scale).max(2.0);
                let source_x = origin.x + source_pos.x + node_width;
                let source_y =
                    origin.y + source_pos.y + outgoing_offset[link.from] + thickness / 2.0;
                outgoing_offset[link.from] += thickness;
                let target_x = origin.x + target_pos.x;
                let target_y = origin.y + target_pos.y + incoming_offset[link.to] + thickness / 2.0;
                incoming_offset[link.to] += thickness;
                let color = node_colors[link.from].gamma_multiply(0.38);
                let curve = 72.0_f32.min((target_x - source_x).max(24.0) * 0.5);
                let segments = 18usize;
                let mut previous: Option<(Pos2, Pos2)> = None;
                for step in 0..=segments {
                    let t = step as f32 / segments as f32;
                    let ease = 1.0 - (1.0 - t) * (1.0 - t);
                    let control1 = Pos2::new(source_x + curve, source_y);
                    let control2 = Pos2::new(target_x - curve, target_y);
                    let point = cubic_bezier(
                        Pos2::new(source_x, source_y),
                        control1,
                        control2,
                        Pos2::new(target_x, target_y),
                        ease,
                    );
                    let half = thickness / 2.0;
                    let top = Pos2::new(point.x, point.y - half);
                    let bottom = Pos2::new(point.x, point.y + half);
                    if let Some((previous_top, previous_bottom)) = previous {
                        painter.add(egui::Shape::convex_polygon(
                            vec![previous_top, previous_bottom, bottom, top],
                            color,
                            Stroke::NONE,
                        ));
                    }
                    previous = Some((top, bottom));
                }
            }

            for (index, label) in labels.iter().enumerate() {
                let pos = node_positions[index];
                let key = &sankey.labels[index];
                let style = sankey.styles.get(key);
                let bar = egui::Rect::from_min_size(
                    Pos2::new(origin.x + pos.x, origin.y + pos.y),
                    Vec2::new(node_width, node_heights[index]),
                );
                let label_x = (bar.left() + 2.0)
                    .min(origin.x + total_width - 4.0 - label.size().x)
                    .max(origin.x);
                let label_y = (bar.top() - label.size().y - 3.0).max(origin.y);
                let label_pos = Pos2::new(label_x, label_y);
                let label_rect = egui::Rect::from_min_size(label_pos, label.size());
                let interact = bar.union(label_rect);
                let highlighted = sankey
                    .click_links
                    .get(key)
                    .is_some_and(|url| link_interaction(ui, interact, ("sankey", index), url, key));
                let color = node_colors[index];
                painter.rect_filled(bar, CornerRadius::same(2), color);
                let stroke_color = style
                    .and_then(|style| style.stroke)
                    .unwrap_or(if highlighted {
                        theme.palette.accent
                    } else {
                        egui::Color32::TRANSPARENT
                    });
                if stroke_color != egui::Color32::TRANSPARENT {
                    let width = style
                        .and_then(|style| style.stroke_width)
                        .unwrap_or(if highlighted { 1.6 } else { 1.0 })
                        .clamp(0.5, 5.0);
                    painter.rect_stroke(
                        bar.expand(1.0),
                        CornerRadius::same(3),
                        Stroke::new(width, stroke_color),
                        egui::StrokeKind::Middle,
                    );
                }
                painter.galley(
                    label_pos,
                    label.clone(),
                    style
                        .and_then(|style| style.color)
                        .unwrap_or(theme.palette.label_secondary),
                );
            }
        });
}

fn cubic_bezier(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, t: f32) -> Pos2 {
    let u = 1.0 - t;
    let x = u * u * u * p0.x + 3.0 * u * u * t * p1.x + 3.0 * u * t * t * p2.x + t * t * t * p3.x;
    let y = u * u * u * p0.y + 3.0 * u * u * t * p1.y + 3.0 * u * t * t * p2.y + t * t * t * p3.y;
    Pos2::new(x, y)
}

fn parse(source: &str) -> Option<Sankey> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    if !header.split_whitespace().next().is_some_and(|first| {
        first.eq_ignore_ascii_case("sankey-beta") || first.eq_ignore_ascii_case("sankey")
    }) {
        return None;
    }
    let mut labels: Vec<String> = Vec::new();
    let mut links: Vec<Link> = Vec::new();
    let mut directives = DiagramDirectives::default();
    for line in lines {
        match directives.intercept(line) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(()) => return None,
        }
        let fields = split_csv(line)?;
        if fields.len() != 3 {
            return None;
        }
        let from = fields[0].trim();
        let to = fields[1].trim();
        let value: f32 = fields[2].trim().parse().ok()?;
        if from.is_empty() || to.is_empty() || !value.is_finite() || value <= 0.0 {
            return None;
        }
        let from_idx = intern(&mut labels, from)?;
        let to_idx = intern(&mut labels, to)?;
        if links.len() >= MAX_LINKS {
            return None;
        }
        links.push(Link {
            from: from_idx,
            to: to_idx,
            value,
        });
    }
    if links.is_empty() {
        return None;
    }
    let known = labels.clone();
    let (click_links, styles) = directives.resolve(&known)?;
    Some(Sankey {
        labels,
        links,
        click_links,
        styles,
    })
}

fn split_csv(line: &str) -> Option<Vec<String>> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    let mut quoted = false;
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                if quoted && chars.peek() == Some(&'"') {
                    current.push('"');
                    chars.next();
                } else {
                    quoted = !quoted;
                }
            }
            ',' if !quoted => {
                fields.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    if quoted {
        return None;
    }
    fields.push(current);
    Some(fields)
}

fn intern(labels: &mut Vec<String>, name: &str) -> Option<usize> {
    if let Some(index) = labels.iter().position(|label| label == name) {
        return Some(index);
    }
    if labels.len() >= MAX_NODES {
        return None;
    }
    labels.push(name.to_owned());
    Some(labels.len() - 1)
}

fn levels(sankey: &Sankey) -> Vec<usize> {
    let count = sankey.labels.len();
    let mut indegree = vec![0usize; count];
    for link in &sankey.links {
        if link.from != link.to {
            indegree[link.to] += 1;
        }
    }
    let mut level = vec![0usize; count];
    let mut queue: VecDeque<usize> = (0..count).filter(|index| indegree[*index] == 0).collect();
    let mut visited = vec![false; count];
    while let Some(node) = queue.pop_front() {
        if visited[node] {
            continue;
        }
        visited[node] = true;
        for link in &sankey.links {
            if link.from == node && link.from != link.to {
                level[link.to] = level[link.to].max(level[node] + 1);
                indegree[link.to] = indegree[link.to].saturating_sub(1);
                if indegree[link.to] == 0 {
                    queue.push_back(link.to);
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
    fn parses_sankey_links_and_quotes() {
        let sankey = parse(
            "sankey-beta
 A,B,10
 B,C,5
 \"Source A\",B,2.5",
        )
        .expect("parse");
        assert_eq!(sankey.labels.len(), 4);
        assert_eq!(sankey.links.len(), 3);
        assert_eq!(sankey.links[2].from, 3);
        assert_eq!(sankey.links[2].value, 2.5);
    }

    #[test]
    fn parses_click_links_and_node_styles() {
        let sankey = parse(
            r#"sankey-beta
 classDef hot fill:#f8e1e1,stroke:#d33,color:#900
 A,B,10
 B,C,5
 class A hot
 style B fill:#eef,stroke-width:2px
 click A "https://example.com/a""#,
        )
        .expect("parse");
        assert_eq!(
            sankey.click_links.get("A").map(String::as_str),
            Some("https://example.com/a")
        );
        assert_eq!(
            sankey.styles.get("B").and_then(|style| style.stroke_width),
            Some(2.0)
        );
        assert!(sankey
            .styles
            .get("A")
            .and_then(|style| style.fill)
            .is_some());
        assert!(parse(
            r#"sankey-beta
 A,B,1
 click Missing "https://example.com""#
        )
        .is_none());
    }

    #[test]
    fn rejects_invalid_sankey() {
        assert!(parse(
            "sankey-beta
 A,B,0"
        )
        .is_none());
        assert!(parse(
            "sankey-beta
 A,B,-1"
        )
        .is_none());
        assert!(parse(
            "sankey-beta
 A,B"
        )
        .is_none());
        assert!(parse(
            "sankey-beta
 A,B,1,2"
        )
        .is_none());
        assert!(parse(
            "flowchart LR
 A-->B"
        )
        .is_none());
        assert!(!is_sankey(
            "pie
 \"A\" : 1"
        ));
        assert!(is_sankey(
            "%% x
sankey-beta
 A,B,1"
        ));
    }

    #[test]
    fn splits_csv_quotes() {
        assert_eq!(
            split_csv("\"A, Inc\",B,1"),
            Some(vec!["A, Inc".to_owned(), "B".to_owned(), "1".to_owned()])
        );
    }
}
