//! Mermaid pie chart parsing and rendering.

use std::collections::HashMap;

use egui::{Pos2, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

use super::{link_interaction, DiagramDirectives, NodeStyle};

#[derive(Clone, Debug, PartialEq)]
struct Slice {
    label: String,
    value: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct Pie {
    title: Option<String>,
    slices: Vec<Slice>,
    links: HashMap<String, String>,
    styles: HashMap<String, NodeStyle>,
}

const MAX_SLICES: usize = 12;

pub(crate) fn is_pie(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| {
            let mut words = line.split_whitespace();
            words
                .next()
                .is_some_and(|first| first.eq_ignore_ascii_case("pie"))
        })
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let pie = parse(source)?;
    paint(ui, theme, &pie);
    Some("pie · 饼图布局")
}

fn palette(theme: &Theme) -> [egui::Color32; 9] {
    let p = &theme.palette;
    [
        p.accent,
        p.success,
        p.warning,
        p.danger,
        p.syntax.keyword,
        p.syntax.function,
        p.syntax.type_name,
        p.syntax.number,
        p.syntax.string,
    ]
}

fn paint(ui: &mut Ui, theme: &Theme, pie: &Pie) {
    let total: f64 = pie.slices.iter().map(|slice| slice.value).sum();
    if total <= 0.0 {
        return;
    }
    let title_font = theme.font_id(TextRole::Nav);
    let row_font = theme.small_font();
    let title_galley = pie.title.as_ref().map(|title| {
        ui.painter()
            .layout_no_wrap(title.clone(), title_font, theme.palette.label_primary)
    });
    let rows: Vec<_> = pie
        .slices
        .iter()
        .map(|slice| {
            let percent = slice.value / total * 100.0;
            let style = pie.styles.get(&slice.label);
            let label = ui.painter().layout_no_wrap(
                slice.label.clone(),
                row_font.clone(),
                style
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_secondary),
            );
            let value_text = format!("{}  {:.1}%", format_value(slice.value), percent);
            let value = ui.painter().layout_no_wrap(
                value_text,
                row_font.clone(),
                style
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_tertiary),
            );
            (label, value)
        })
        .collect();
    let legend_width = rows
        .iter()
        .map(|(label, value)| 18.0 + label.size().x + 18.0 + value.size().x)
        .fold(120.0_f32, f32::max);
    let title_height = title_galley.as_ref().map_or(0.0, |g| g.size().y + 10.0);
    let legend_height = rows.len() as f32 * 20.0;
    let desired_radius = 72.0;
    let natural_width = desired_radius * 2.0 + 24.0 + legend_width;
    let available = ui.available_width().max(240.0);
    let radius = if natural_width <= available {
        desired_radius
    } else {
        ((available - 24.0 - legend_width) / 2.0).clamp(36.0, desired_radius)
    };
    let content_height = (radius * 2.0).max(legend_height).max(80.0);
    let total_width = radius * 2.0 + 24.0 + legend_width + 8.0;
    let size = Vec2::new(total_width, title_height + content_height + 8.0);

    egui::ScrollArea::horizontal()
        .id_salt("danmo-mermaid-pie-diagram")
        .max_width(ui.available_width())
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = rect.min + Vec2::new(4.0, 2.0);
            let painter = ui.painter();
            if let Some(galley) = &title_galley {
                painter.galley(origin, galley.clone(), theme.palette.label_primary);
            }
            let center = Pos2::new(
                origin.x + radius + 4.0,
                origin.y + title_height + content_height / 2.0,
            );
            let colors = palette(theme);
            let mut angle = -std::f32::consts::FRAC_PI_2;
            for (index, slice) in pie.slices.iter().enumerate() {
                let sweep = (slice.value / total) as f32 * std::f32::consts::TAU;
                let style = pie.styles.get(&slice.label);
                let color = style
                    .and_then(|style| style.fill)
                    .unwrap_or(colors[index % colors.len()]);
                let steps = ((sweep / (std::f32::consts::TAU / 72.0)).ceil() as usize).max(2);
                let mut previous = center + Vec2::new(angle.cos(), angle.sin()) * radius;
                let start_angle = angle;
                for step in 1..=steps {
                    let current_angle = start_angle + sweep * step as f32 / steps as f32;
                    let current =
                        center + Vec2::new(current_angle.cos(), current_angle.sin()) * radius;
                    painter.add(egui::Shape::convex_polygon(
                        vec![center, previous, current],
                        color,
                        Stroke::NONE,
                    ));
                    previous = current;
                }
                if pie.slices.len() > 1 {
                    let boundary = center + Vec2::new(angle.cos(), angle.sin()) * radius;
                    let stroke_color = style
                        .and_then(|style| style.stroke)
                        .unwrap_or(theme.palette.bg_page);
                    let stroke_width = style
                        .and_then(|style| style.stroke_width)
                        .unwrap_or(1.2)
                        .clamp(0.5, 5.0);
                    painter
                        .line_segment([center, boundary], Stroke::new(stroke_width, stroke_color));
                }
                angle += sweep;
            }
            painter.circle_stroke(
                center,
                radius,
                Stroke::new(1.0, theme.palette.border_subtle),
            );

            let legend_x = origin.x + radius * 2.0 + 24.0;
            let mut row_y =
                origin.y + title_height + (content_height - legend_height).max(0.0) / 2.0;
            for (index, slice) in pie.slices.iter().enumerate() {
                let (label, value) = &rows[index];
                let style = pie.styles.get(&slice.label);
                let row_rect = egui::Rect::from_min_size(
                    Pos2::new(legend_x, row_y),
                    Vec2::new(legend_width, 18.0),
                );
                let highlighted = pie.links.get(&slice.label).is_some_and(|url| {
                    link_interaction(ui, row_rect, ("pie", index), url, &slice.label)
                });
                if highlighted {
                    painter.rect_filled(
                        row_rect.expand2(Vec2::new(2.0, 1.0)),
                        egui::CornerRadius::same(3),
                        theme.palette.accent_tint,
                    );
                }
                let color = style
                    .and_then(|style| style.fill)
                    .unwrap_or(colors[index % colors.len()]);
                let dot_center = Pos2::new(legend_x + 4.0, row_y + 9.0);
                painter.circle_filled(dot_center, 4.0, color);
                if let Some(stroke) = style.and_then(|style| style.stroke) {
                    painter.circle_stroke(
                        dot_center,
                        4.5,
                        Stroke::new(
                            style
                                .and_then(|style| style.stroke_width)
                                .unwrap_or(1.0)
                                .clamp(0.5, 4.0),
                            stroke,
                        ),
                    );
                }
                let label_color = style
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_secondary);
                let value_color = style
                    .and_then(|style| style.color)
                    .unwrap_or(theme.palette.label_tertiary);
                painter.galley(
                    Pos2::new(legend_x + 16.0, row_y + 9.0 - label.size().y / 2.0),
                    label.clone(),
                    label_color,
                );
                painter.galley(
                    Pos2::new(
                        legend_x + legend_width - value.size().x,
                        row_y + 9.0 - value.size().y / 2.0,
                    ),
                    value.clone(),
                    value_color,
                );
                row_y += 20.0;
            }
        });
}

fn format_value(value: f64) -> String {
    if (value - value.round()).abs() < 1e-6 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

fn parse(source: &str) -> Option<Pie> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    let words: Vec<&str> = header.split_whitespace().collect();
    if !words
        .first()
        .is_some_and(|first| first.eq_ignore_ascii_case("pie"))
    {
        return None;
    }
    let mut title = None;
    let header_rest = header[words[0].len()..].trim();
    if !header_rest.is_empty() {
        let lower = header_rest.to_ascii_lowercase();
        if let Some(rest) = header_rest.strip_prefix("title ") {
            let rest = rest.trim();
            if !rest.is_empty() {
                title = Some(rest.to_owned());
            }
        } else if let Some(position) = lower.find("title ") {
            let rest = header_rest[position + "title ".len()..].trim();
            if !rest.is_empty() {
                title = Some(rest.to_owned());
            }
        } else if header_rest
            .split_whitespace()
            .any(|word| word.eq_ignore_ascii_case("showData"))
        {
            // Option only.
        } else {
            return None;
        }
    }
    let mut slices = Vec::new();
    let mut directives = DiagramDirectives::default();
    for line in lines {
        match directives.intercept(line) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(()) => return None,
        }
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = line.strip_prefix("title ") {
            let _ = lower;
            if title.is_none() && !rest.trim().is_empty() {
                title = Some(rest.trim().to_owned());
                continue;
            }
        }
        let (raw_label, raw_value) = line.rsplit_once(':')?;
        let label = raw_label.trim().trim_matches('"').trim_matches('\'').trim();
        if label.is_empty() {
            return None;
        }
        let value: f64 = raw_value.trim().parse().ok()?;
        if !value.is_finite() || value < 0.0 {
            return None;
        }
        if slices.len() >= MAX_SLICES {
            return None;
        }
        slices.push(Slice {
            label: label.to_owned(),
            value,
        });
    }
    if slices.is_empty() || slices.iter().map(|slice| slice.value).sum::<f64>() <= 0.0 {
        return None;
    }
    let known: Vec<String> = slices.iter().map(|slice| slice.label.clone()).collect();
    let (links, styles) = directives.resolve(&known)?;
    Some(Pie {
        title,
        slices,
        links,
        styles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_title_slices_and_quotes() {
        let pie = parse(
            "pie title Pets
  \"Dogs\" : 386
  \"Cats\" : 85
  'Rats' : 15",
        )
        .expect("parse");
        assert_eq!(pie.title.as_deref(), Some("Pets"));
        assert_eq!(pie.slices.len(), 3);
        assert_eq!(pie.slices[0].label, "Dogs");
        assert_eq!(pie.slices[0].value, 386.0);
        assert_eq!(pie.slices[2].label, "Rats");
    }

    #[test]
    fn parses_next_line_title_and_options() {
        let pie = parse(
            "pie showData
 title Revenue
 \"A\" : 12.5
 \"B\" : 7.5",
        )
        .expect("parse");
        assert_eq!(pie.title.as_deref(), Some("Revenue"));
        assert_eq!(pie.slices.len(), 2);
    }

    #[test]
    fn rejects_invalid_pie_input() {
        assert!(parse("pie title Empty").is_none());
        assert!(parse(
            "pie
 \"A\" : -1"
        )
        .is_none());
        assert!(parse(
            "pie
 \"A\" : nope"
        )
        .is_none());
        assert!(parse(
            "pie
 bogus line"
        )
        .is_none());
        assert!(!is_pie(
            "flowchart LR
 A-->B"
        ));
        assert!(is_pie(
            "%% comment
pie title X
 \"A\" : 1"
        ));
    }

    #[test]
    fn parses_click_links_and_slice_styles() {
        let pie = parse(
            r#"pie title Pets
 classDef hot fill:#f8e1e1,stroke:#d33,color:#900
 "Dogs" : 60
 "Cats" : 40
 class Dogs hot
 style Cats fill:#eef,stroke-width:2px
 click Dogs "https://example.com/dogs""#,
        )
        .expect("parse");
        assert_eq!(
            pie.links.get("Dogs").map(String::as_str),
            Some("https://example.com/dogs")
        );
        assert_eq!(
            pie.styles.get("Cats").and_then(|style| style.stroke_width),
            Some(2.0)
        );
        assert!(pie
            .styles
            .get("Dogs")
            .and_then(|style| style.fill)
            .is_some());
        assert!(parse(
            r#"pie
 "A" : 1
 click Missing "https://example.com""#
        )
        .is_none());
        assert!(parse(
            r#"pie
 "A" : 1
 style A fill:not-a-color"#
        )
        .is_none());
    }

    #[test]
    fn formats_values() {
        assert_eq!(format_value(386.0), "386");
        assert_eq!(format_value(12.5), "12.5");
        assert_eq!(format_value(1.25), "1.25");
    }
}
