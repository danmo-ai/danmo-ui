//! Mermaid quadrant chart parsing and rendering.

use std::collections::HashMap;

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{link_interaction, DiagramDirectives, NodeStyle};

#[derive(Clone, Debug, PartialEq)]
struct Quadrant {
    title: Option<String>,
    x_low: String,
    x_high: String,
    y_low: String,
    y_high: String,
    labels: [Option<String>; 4],
    points: Vec<(String, f32, f32)>,
    links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

const MAX_POINTS: usize = 40;

pub(crate) fn is_quadrant(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| {
            line.split_whitespace()
                .next()
                .is_some_and(|first| first.eq_ignore_ascii_case("quadrantChart"))
        })
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let chart = parse(source)?;
    paint(ui, theme, &chart);
    Some("quadrant · 象限布局")
}

fn paint(ui: &mut Ui, theme: &Theme, chart: &Quadrant) {
    let title_font = theme.font_id(TextRole::Nav);
    let axis_font = theme.font_id(TextRole::Caption);
    let label_font = theme.small_font();
    let title_galley = chart.title.as_ref().map(|title| {
        ui.painter()
            .layout_no_wrap(title.clone(), title_font, theme.palette.label_primary)
    });
    let title_height = title_galley.as_ref().map_or(0.0, |g| g.size().y + 10.0);
    let available = ui.available_width().max(280.0);
    let left_gutter = 64.0;
    let bottom_gutter = 26.0;
    let chart_size = (available - left_gutter - 16.0).clamp(170.0, 300.0);
    let total_width = left_gutter + chart_size + 16.0;
    let total_height = title_height + chart_size + bottom_gutter + 8.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_width, total_height), Sense::hover());
    let origin = rect.min + Vec2::new(4.0, 2.0);
    let painter = ui.painter();
    if let Some(galley) = &title_galley {
        painter.galley(origin, galley.clone(), theme.palette.label_primary);
    }
    let chart_rect = Rect::from_min_size(
        Pos2::new(origin.x + left_gutter, origin.y + title_height),
        Vec2::splat(chart_size),
    );
    painter.rect_filled(
        chart_rect,
        CornerRadius::same(theme.radius.control),
        theme.palette.surface_inset,
    );
    painter.rect_stroke(
        chart_rect,
        CornerRadius::same(theme.radius.control),
        Stroke::new(1.0, theme.palette.border_subtle),
        egui::StrokeKind::Inside,
    );
    let middle_x = chart_rect.center().x;
    let middle_y = chart_rect.center().y;
    painter.line_segment(
        [
            Pos2::new(middle_x, chart_rect.top()),
            Pos2::new(middle_x, chart_rect.bottom()),
        ],
        Stroke::new(1.0, theme.palette.border_subtle),
    );
    painter.line_segment(
        [
            Pos2::new(chart_rect.left(), middle_y),
            Pos2::new(chart_rect.right(), middle_y),
        ],
        Stroke::new(1.0, theme.palette.border_subtle),
    );

    let quadrant_label = painter.with_clip_rect(chart_rect.shrink(2.0));
    let draw_quadrant_label = |text: &str, top: bool, right: bool| {
        let galley = quadrant_label.layout_no_wrap(
            text.to_owned(),
            label_font.clone(),
            theme.palette.label_quaternary,
        );
        let x = if right {
            chart_rect.right() - 8.0 - galley.size().x
        } else {
            chart_rect.left() + 8.0
        };
        let y = if top {
            chart_rect.top() + 8.0
        } else {
            chart_rect.bottom() - 8.0 - galley.size().y
        };
        quadrant_label.galley(Pos2::new(x, y), galley, theme.palette.label_quaternary);
    };
    // quadrant-1 top-right, quadrant-2 top-left, quadrant-3 bottom-left, quadrant-4 bottom-right
    if let Some(label) = &chart.labels[0] {
        draw_quadrant_label(label, true, true);
    }
    if let Some(label) = &chart.labels[1] {
        draw_quadrant_label(label, true, false);
    }
    if let Some(label) = &chart.labels[2] {
        draw_quadrant_label(label, false, false);
    }
    if let Some(label) = &chart.labels[3] {
        draw_quadrant_label(label, false, true);
    }

    let axis_galley = |text: &str| {
        painter.layout_no_wrap(
            text.to_owned(),
            axis_font.clone(),
            theme.palette.label_tertiary,
        )
    };
    let x_low = axis_galley(&chart.x_low);
    let x_high = axis_galley(&chart.x_high);
    painter.galley(
        Pos2::new(chart_rect.left(), chart_rect.bottom() + 6.0),
        x_low,
        theme.palette.label_tertiary,
    );
    painter.galley(
        Pos2::new(
            chart_rect.right() - x_high.size().x,
            chart_rect.bottom() + 6.0,
        ),
        x_high,
        theme.palette.label_tertiary,
    );
    let y_high = axis_galley(&chart.y_high);
    painter.galley(
        Pos2::new(chart_rect.left() - 8.0 - y_high.size().x, chart_rect.top()),
        y_high,
        theme.palette.label_tertiary,
    );
    let y_low = axis_galley(&chart.y_low);
    painter.galley(
        Pos2::new(
            chart_rect.left() - 8.0 - y_low.size().x,
            chart_rect.bottom() - y_low.size().y,
        ),
        y_low,
        theme.palette.label_tertiary,
    );

    let point_clip = painter.with_clip_rect(chart_rect.shrink(1.0));
    for (index, (name, x, y)) in chart.points.iter().enumerate() {
        let style = chart.styles.get(name);
        let center = Pos2::new(
            chart_rect.left() + x * chart_rect.width(),
            chart_rect.bottom() - y * chart_rect.height(),
        );
        let galley = point_clip.layout_no_wrap(
            name.clone(),
            label_font.clone(),
            style
                .and_then(|style| style.color)
                .unwrap_or(theme.palette.label_secondary),
        );
        let right_x = center.x + 7.0;
        let label_x = if right_x + galley.size().x <= chart_rect.right() - 4.0 {
            right_x
        } else {
            (center.x - 7.0 - galley.size().x).max(chart_rect.left() + 4.0)
        };
        let label_y = (center.y - galley.size().y / 2.0).clamp(
            chart_rect.top() + 2.0,
            chart_rect.bottom() - galley.size().y - 2.0,
        );
        let label_pos = Pos2::new(label_x, label_y);
        let interact_rect = Rect::from_min_max(
            Pos2::new(center.x - 7.0, (center.y - 7.0).min(label_y)),
            Pos2::new(
                (center.x + 7.0).max(label_x + galley.size().x),
                (center.y + 7.0).max(label_y + galley.size().y),
            ),
        );
        let highlighted = chart
            .links
            .get(name)
            .is_some_and(|url| link_interaction(ui, interact_rect, ("quadrant", index), url, name));
        let fill = style
            .and_then(|style| style.fill)
            .unwrap_or(theme.palette.accent);
        let stroke_color = style
            .and_then(|style| style.stroke)
            .unwrap_or(if highlighted {
                theme.palette.accent
            } else {
                theme.palette.bg_base
            });
        let stroke_width = style
            .and_then(|style| style.stroke_width)
            .unwrap_or(if highlighted { 1.8 } else { 1.0 })
            .clamp(0.5, 5.0);
        point_clip.circle_filled(center, 4.5, fill);
        point_clip.circle_stroke(center, 4.5, Stroke::new(stroke_width, stroke_color));
        if highlighted {
            point_clip.circle_stroke(center, 7.0, Stroke::new(1.0, theme.palette.accent));
        }
        point_clip.galley(
            label_pos,
            galley,
            style
                .and_then(|style| style.color)
                .unwrap_or(theme.palette.label_secondary),
        );
    }
}

fn parse(source: &str) -> Option<Quadrant> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    if !header
        .split_whitespace()
        .next()
        .is_some_and(|first| first.eq_ignore_ascii_case("quadrantChart"))
    {
        return None;
    }
    let mut chart = Quadrant {
        title: None,
        x_low: "Low".to_owned(),
        x_high: "High".to_owned(),
        y_low: "Low".to_owned(),
        y_high: "High".to_owned(),
        labels: [None, None, None, None],
        points: Vec::new(),
        links: HashMap::new(),
        styles: HashMap::new(),
    };
    let mut directives = DiagramDirectives::default();
    for line in lines {
        match directives.intercept(line) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(()) => return None,
        }
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = line.strip_prefix("title ") {
            let rest = rest.trim();
            if chart.title.is_none() && !rest.is_empty() {
                chart.title = Some(rest.to_owned());
            }
            continue;
        }
        if lower.starts_with("x-axis") || lower.starts_with("y-axis") {
            let rest = line[6..].trim();
            let (low, high) = rest.split_once("-->")?;
            let low = low.trim();
            let high = high.trim();
            if low.is_empty() || high.is_empty() {
                return None;
            }
            if lower.starts_with("x-axis") {
                chart.x_low = low.to_owned();
                chart.x_high = high.to_owned();
            } else {
                chart.y_low = low.to_owned();
                chart.y_high = high.to_owned();
            }
            continue;
        }
        if let Some(rest) = lower.strip_prefix("quadrant-") {
            let _ = rest;
            let (digit, label) = line["quadrant-".len()..].split_once(char::is_whitespace)?;
            let index: usize = digit.parse().ok()?;
            if !(1..=4).contains(&index) {
                return None;
            }
            let label = label.trim();
            if !label.is_empty() {
                chart.labels[index - 1] = Some(label.to_owned());
            }
            continue;
        }
        let (name, rest) = line.split_once(':')?;
        let name = name.trim();
        let rest = rest
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .trim();
        let (x, y) = rest.split_once(',')?;
        let x: f32 = x.trim().parse().ok()?;
        let y: f32 = y.trim().parse().ok()?;
        if name.is_empty()
            || !x.is_finite()
            || !y.is_finite()
            || !(0.0..=1.0).contains(&x)
            || !(0.0..=1.0).contains(&y)
        {
            return None;
        }
        if chart.points.len() >= MAX_POINTS {
            return None;
        }
        chart.points.push((name.to_owned(), x, y));
    }
    let known: Vec<String> = chart
        .points
        .iter()
        .map(|(name, _, _)| name.clone())
        .collect();
    let (links, styles) = directives.resolve(&known)?;
    chart.links = links;
    chart.styles = styles;
    Some(chart)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_axes_quadrants_and_points() {
        let chart = parse(
            "quadrantChart
  title Reach
  x-axis Low --> High
  y-axis Cold --> Hot
  quadrant-1 Expand
  quadrant-4 Improve
  A: [0.3, 0.6]
  B: [0.85, 0.2]",
        )
        .expect("parse");
        assert_eq!(chart.title.as_deref(), Some("Reach"));
        assert_eq!(
            (chart.x_low.as_str(), chart.x_high.as_str()),
            ("Low", "High")
        );
        assert_eq!(
            (chart.y_low.as_str(), chart.y_high.as_str()),
            ("Cold", "Hot")
        );
        assert_eq!(chart.labels[0].as_deref(), Some("Expand"));
        assert_eq!(chart.labels[3].as_deref(), Some("Improve"));
        assert_eq!(chart.points.len(), 2);
        assert_eq!(chart.points[1].0, "B");
    }

    #[test]
    fn parses_click_links_and_point_styles() {
        let chart = parse(
            r#"quadrantChart
  classDef hot fill:#f8e1e1,stroke:#d33,color:#900
  A: [0.3, 0.6]
  B: [0.85, 0.2]
  class A hot
  style B fill:#eef,stroke-width:2px
  click A "https://example.com/a""#,
        )
        .expect("parse");
        assert_eq!(
            chart.links.get("A").map(String::as_str),
            Some("https://example.com/a")
        );
        assert_eq!(
            chart.styles.get("B").and_then(|style| style.stroke_width),
            Some(2.0)
        );
        assert!(chart.styles.get("A").and_then(|style| style.fill).is_some());
        assert!(parse(
            r#"quadrantChart
  A: [0.3, 0.6]
  click Missing "https://example.com""#
        )
        .is_none());
    }

    #[test]
    fn rejects_invalid_quadrant_chart() {
        assert!(parse(
            "quadrantChart
  x-axis broken"
        )
        .is_none());
        assert!(parse(
            "quadrantChart
  A: [1.2, 0.4]"
        )
        .is_none());
        assert!(parse(
            "quadrantChart
  A: nope"
        )
        .is_none());
        assert!(parse(
            "flowchart LR
 A-->B"
        )
        .is_none());
        assert!(!is_quadrant(
            "pie
 \"A\" : 1"
        ));
        assert!(is_quadrant(
            "%% x
quadrantChart
 A: [0.5, 0.5]"
        ));
    }
}
