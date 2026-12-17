//! Mermaid xychart-beta parsing and rendering.

use egui::{CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use danmo_ui_core::{TextRole, Theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SeriesKind {
    Bar,
    Line,
}

#[derive(Clone, Debug, PartialEq)]
struct Series {
    name: Option<String>,
    kind: SeriesKind,
    values: Vec<f64>,
}

impl Series {
    fn display_name(&self) -> &str {
        match (&self.name, self.kind) {
            (Some(name), _) => name.as_str(),
            (None, SeriesKind::Bar) => "bar",
            (None, SeriesKind::Line) => "line",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct XyChart {
    title: Option<String>,
    x_title: Option<String>,
    y_title: Option<String>,
    x_labels: Vec<String>,
    y_min: Option<f64>,
    y_max: Option<f64>,
    series: Vec<Series>,
}

const MAX_SERIES: usize = 6;
const MAX_POINTS: usize = 32;
const PLOT_HEIGHT: f32 = 210.0;

pub(crate) fn is_xychart(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .is_some_and(|line| {
            line.split_whitespace().next().is_some_and(|first| {
                first.eq_ignore_ascii_case("xychart-beta") || first.eq_ignore_ascii_case("xychart")
            })
        })
}

pub(crate) fn show(ui: &mut Ui, theme: &Theme, source: &str) -> Option<&'static str> {
    let chart = parse(source)?;
    paint(ui, theme, &chart);
    Some("xychart · 坐标图布局")
}

fn palette(theme: &Theme) -> [egui::Color32; 8] {
    let p = &theme.palette;
    [
        p.accent,
        p.syntax.function,
        p.success,
        p.warning,
        p.danger,
        p.syntax.keyword,
        p.syntax.type_name,
        p.syntax.number,
    ]
}

fn format_axis(value: f64) -> String {
    if value.abs() < 1e-9 {
        return "0".to_owned();
    }
    let rounded = value.round();
    if (value - rounded).abs() < 1e-6 {
        if rounded.abs() >= 10_000.0 {
            format!("{:.0}", rounded)
        } else {
            format!("{rounded:.0}")
        }
    } else if value.abs() >= 100.0 {
        format!("{value:.1}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    } else {
        format!("{value:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

fn paint(ui: &mut Ui, theme: &Theme, chart: &XyChart) {
    let title_galley = chart.title.as_ref().map(|title| {
        ui.painter().layout_no_wrap(
            title.clone(),
            theme.font_id(TextRole::Nav),
            theme.palette.label_primary,
        )
    });
    let title_height = title_galley
        .as_ref()
        .map_or(0.0, |galley| galley.size().y + 8.0);
    let legend_height = if chart.series.len() > 1 { 20.0 } else { 0.0 };
    let y_title_height = if chart.y_title.is_some() { 17.0 } else { 0.0 };
    let x_title_height = if chart.x_title.is_some() { 17.0 } else { 0.0 };

    let data_min = chart
        .series
        .iter()
        .flat_map(|series| series.values.iter().copied())
        .fold(f64::INFINITY, f64::min);
    let data_max = chart
        .series
        .iter()
        .flat_map(|series| series.values.iter().copied())
        .fold(f64::NEG_INFINITY, f64::max);
    let auto_min = if data_min.is_finite() {
        if data_min >= 0.0 {
            0.0
        } else {
            data_min * 1.08
        }
    } else {
        0.0
    };
    let auto_max = if data_max.is_finite() {
        if data_max > 0.0 {
            data_max * 1.08
        } else if data_max == 0.0 {
            1.0
        } else {
            0.0
        }
    } else {
        1.0
    };
    let min = chart.y_min.unwrap_or(auto_min);
    let mut max = chart.y_max.unwrap_or(auto_max);
    if max <= min {
        max = min + 1.0;
    }
    if chart.y_min.is_none() && chart.y_max.is_none() && min == max {
        max = min + 1.0;
    }
    let range = max - min;

    let ticks = 4usize;
    let tick_values: Vec<f64> = (0..=ticks)
        .map(|index| min + range * index as f64 / ticks as f64)
        .collect();
    let tick_labels: Vec<String> = tick_values
        .iter()
        .map(|value| format_axis(*value))
        .collect();
    let font = theme.small_font();
    let tick_galleys: Vec<_> = tick_labels
        .iter()
        .map(|label| {
            ui.painter()
                .layout_no_wrap(label.clone(), font.clone(), theme.palette.label_tertiary)
        })
        .collect();
    let max_tick_width = tick_galleys
        .iter()
        .map(|galley| galley.size().x)
        .fold(0.0_f32, f32::max);
    let left_gutter = (max_tick_width + 16.0).clamp(38.0, 82.0);
    let right_gutter = 10.0;
    let bottom_gutter = 24.0 + x_title_height;
    let width = ui.available_width().clamp(300.0, 560.0);
    let total_height =
        4.0 + title_height + legend_height + y_title_height + PLOT_HEIGHT + bottom_gutter + 6.0;

    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, total_height), Sense::hover());
    let origin = rect.min + Vec2::new(4.0, 2.0);
    let painter = ui.painter();
    let mut cursor_y = origin.y;
    if let Some(galley) = &title_galley {
        let x = origin.x + (width - galley.size().x) / 2.0;
        painter.galley(
            Pos2::new(x, cursor_y),
            galley.clone(),
            theme.palette.label_primary,
        );
        cursor_y += title_height;
    }
    let colors = palette(theme);
    if legend_height > 0.0 {
        let mut x = origin.x + 4.0;
        for (index, series) in chart.series.iter().enumerate() {
            let color = colors[index % colors.len()];
            let galley = painter.layout_no_wrap(
                series.display_name().to_owned(),
                font.clone(),
                theme.palette.label_secondary,
            );
            if x + 14.0 + galley.size().x > origin.x + width {
                break;
            }
            let center = Pos2::new(x + 4.0, cursor_y + 9.0);
            if series.kind == SeriesKind::Line {
                painter.line_segment(
                    [center - Vec2::new(4.0, 0.0), center + Vec2::new(4.0, 0.0)],
                    Stroke::new(2.0, color),
                );
                painter.circle_filled(center, 2.5, color);
            } else {
                painter.rect_filled(
                    Rect::from_center_size(center, Vec2::new(8.0, 8.0)),
                    CornerRadius::same(1),
                    color,
                );
            }
            painter.galley(
                Pos2::new(x + 13.0, cursor_y + 9.0 - galley.size().y / 2.0),
                galley.clone(),
                theme.palette.label_secondary,
            );
            x += 13.0 + galley.size().x + 12.0;
        }
        cursor_y += legend_height;
    }
    let plot_left = origin.x + left_gutter;
    let plot_top = cursor_y + y_title_height;
    let plot_width = (width - left_gutter - right_gutter).max(80.0);
    let plot_rect = Rect::from_min_size(
        Pos2::new(plot_left, plot_top),
        Vec2::new(plot_width, PLOT_HEIGHT),
    );
    if let Some(y_title) = &chart.y_title {
        let galley =
            painter.layout_no_wrap(y_title.clone(), font.clone(), theme.palette.label_secondary);
        painter.galley(
            Pos2::new(plot_left, cursor_y + 1.0),
            galley,
            theme.palette.label_secondary,
        );
    }
    painter.rect_filled(
        plot_rect,
        CornerRadius::same(theme.radius.control),
        theme.palette.surface_inset,
    );
    painter.rect_stroke(
        plot_rect,
        CornerRadius::same(theme.radius.control),
        Stroke::new(1.0, theme.palette.border_subtle),
        egui::StrokeKind::Inside,
    );
    let map_y = |value: f64| {
        let t = ((value - min) / range).clamp(0.0, 1.0) as f32;
        plot_rect.bottom() - t * plot_rect.height()
    };
    for (index, galley) in tick_galleys.iter().enumerate() {
        let y = plot_rect.bottom() - plot_rect.height() * index as f32 / ticks as f32;
        if index > 0 && index < ticks {
            painter.line_segment(
                [
                    Pos2::new(plot_rect.left(), y),
                    Pos2::new(plot_rect.right(), y),
                ],
                Stroke::new(1.0, theme.palette.border_hairline),
            );
        }
        painter.galley(
            Pos2::new(
                plot_rect.left() - 7.0 - galley.size().x,
                y - galley.size().y / 2.0,
            ),
            galley.clone(),
            theme.palette.label_tertiary,
        );
    }
    let categories = chart.x_labels.len().max(1);
    let band = plot_rect.width() / categories as f32;
    let center_x = |index: usize| plot_rect.left() + (index as f32 + 0.5) * band;
    let baseline_value = 0.0_f64.clamp(min, max);
    let baseline_y = map_y(baseline_value);

    let bar_count = chart
        .series
        .iter()
        .filter(|series| series.kind == SeriesKind::Bar)
        .count();
    let mut bar_index = 0usize;
    for (series_index, series) in chart.series.iter().enumerate() {
        let color = colors[series_index % colors.len()];
        match series.kind {
            SeriesKind::Bar => {
                let group_width = band * 0.62;
                let bar_width = (group_width / bar_count.max(1) as f32).max(1.0);
                let offset = -group_width / 2.0 + bar_index as f32 * bar_width;
                for (index, value) in series.values.iter().enumerate() {
                    let slot_left = center_x(index) + offset;
                    let bar_draw_width = (bar_width - 1.5).max(1.0);
                    let x0 = slot_left + (bar_width - bar_draw_width) / 2.0;
                    let value_y = map_y(*value);
                    let top = baseline_y.min(value_y);
                    let height = (baseline_y - value_y).abs().max(1.0);
                    let bar =
                        Rect::from_min_size(Pos2::new(x0, top), Vec2::new(bar_draw_width, height));
                    painter.rect_filled(bar, CornerRadius::same(2), color);
                }
                bar_index += 1;
            }
            SeriesKind::Line => {
                let points: Vec<Pos2> = series
                    .values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| Pos2::new(center_x(index), map_y(*value)))
                    .collect();
                if points.len() >= 2 {
                    painter.add(egui::Shape::line(points.clone(), Stroke::new(1.8, color)));
                }
                for point in points {
                    painter.circle_filled(point, 3.2, color);
                    painter.circle_stroke(point, 3.2, Stroke::new(1.0, theme.palette.bg_base));
                }
            }
        }
    }

    let label_color = theme.palette.label_tertiary;
    for (index, label) in chart.x_labels.iter().enumerate() {
        let galley = painter.layout_no_wrap(label.clone(), font.clone(), label_color);
        let x = center_x(index) - galley.size().x / 2.0;
        painter.galley(Pos2::new(x, plot_rect.bottom() + 6.0), galley, label_color);
    }
    if let Some(x_title) = &chart.x_title {
        let galley =
            painter.layout_no_wrap(x_title.clone(), font.clone(), theme.palette.label_secondary);
        let x = plot_rect.center().x - galley.size().x / 2.0;
        painter.galley(
            Pos2::new(x, plot_rect.bottom() + 24.0),
            galley,
            theme.palette.label_secondary,
        );
    }
}

fn trim_quotes(text: &str) -> &str {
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

fn take_quoted(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    let quote = text.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let mut escaped = false;
    let offset = quote.len_utf8();
    for (index, ch) in text[offset..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == quote {
            let end = offset + index;
            return Some((text[offset..end].to_owned(), &text[end + ch.len_utf8()..]));
        }
    }
    None
}

fn parse_string_list(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    let start = text.find('[')?;
    let end = text.rfind(']')?;
    if end < start || !text[end + 1..].trim().is_empty() {
        return None;
    }
    let inner = text[start + 1..end].trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    let mut items = Vec::new();
    for part in inner.split(',') {
        let item = trim_quotes(part.trim());
        if item.is_empty() {
            return None;
        }
        items.push(item.to_owned());
    }
    if items.len() > MAX_POINTS {
        return None;
    }
    Some(items)
}

fn parse_number(token: &str) -> Option<f64> {
    let value: f64 = token.trim().parse().ok()?;
    value.is_finite().then_some(value)
}

fn parse_number_list(text: &str) -> Option<Vec<f64>> {
    let text = text.trim();
    let start = text.find('[')?;
    let end = text.rfind(']')?;
    if end < start || !text[end + 1..].trim().is_empty() {
        return None;
    }
    let inner = text[start + 1..end].trim();
    if inner.is_empty() {
        return None;
    }
    let mut values = Vec::new();
    for part in inner.split(',') {
        values.push(parse_number(part)?);
        if values.len() > MAX_POINTS {
            return None;
        }
    }
    Some(values)
}

fn parse(source: &str) -> Option<XyChart> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("%%"));
    let header = lines.next()?;
    let mut header_words = header.splitn(2, char::is_whitespace);
    let first = header_words.next()?;
    if !first.eq_ignore_ascii_case("xychart-beta") && !first.eq_ignore_ascii_case("xychart") {
        return None;
    }
    let mut title = None;
    if let Some(rest) = header_words.next() {
        let rest = rest.trim();
        if !rest.is_empty() {
            let rest = rest.strip_prefix("title ")?.trim();
            if rest.is_empty() {
                return None;
            }
            title = Some(trim_quotes(rest).to_owned());
        }
    }
    let mut x_title = None;
    let mut x_labels: Option<Vec<String>> = None;
    let mut y_title = None;
    let mut y_range: Option<(f64, f64)> = None;
    let mut series: Vec<Series> = Vec::new();
    for line in lines {
        if let Some(rest) = line.strip_prefix("title ") {
            let rest = rest.trim();
            if rest.is_empty() {
                return None;
            }
            title = Some(trim_quotes(rest).to_owned());
            continue;
        }
        if let Some(rest) = line.strip_prefix("x-axis") {
            if x_labels.is_some() {
                return None;
            }
            let mut rest = rest.trim();
            if rest.starts_with('"') || rest.starts_with('\'') {
                let (label, after) = take_quoted(rest)?;
                x_title = Some(label);
                rest = after.trim();
            }
            let labels = parse_string_list(rest)?;
            if labels.is_empty() {
                return None;
            }
            x_labels = Some(labels);
            continue;
        }
        if let Some(rest) = line.strip_prefix("y-axis") {
            if y_range.is_some() || y_title.is_some() {
                return None;
            }
            let mut rest = rest.trim();
            if rest.starts_with('"') || rest.starts_with('\'') {
                let (label, after) = take_quoted(rest)?;
                y_title = Some(label);
                rest = after.trim();
            }
            if rest.is_empty() {
                continue;
            }
            let (low, high) = rest.split_once("-->")?;
            let low = parse_number(low)?;
            let high = parse_number(high)?;
            if high <= low {
                return None;
            }
            y_range = Some((low, high));
            continue;
        }
        let kind = if let Some(rest) = line.strip_prefix("bar") {
            if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
                return None;
            }
            Some((SeriesKind::Bar, rest))
        } else if let Some(rest) = line.strip_prefix("line") {
            if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
                return None;
            }
            Some((SeriesKind::Line, rest))
        } else {
            None
        };
        if let Some((kind, rest)) = kind {
            if series.len() >= MAX_SERIES {
                return None;
            }
            let mut rest = rest.trim_start();
            let mut name = None;
            if rest.starts_with('"') || rest.starts_with('\'') {
                let (label, after) = take_quoted(rest)?;
                name = Some(label);
                rest = after.trim_start();
            }
            let values = parse_number_list(rest)?;
            series.push(Series { name, kind, values });
            continue;
        }
        return None;
    }
    if series.is_empty() {
        return None;
    }
    let categories = x_labels
        .as_ref()
        .map(Vec::len)
        .or_else(|| series.iter().map(|series| series.values.len()).max())
        .filter(|count| *count > 0)?;
    if series.iter().any(|series| series.values.len() > categories) {
        return None;
    }
    let x_labels =
        x_labels.unwrap_or_else(|| (1..=categories).map(|index| index.to_string()).collect());
    Some(XyChart {
        title,
        x_title,
        y_title,
        x_labels,
        y_min: y_range.map(|range| range.0),
        y_max: y_range.map(|range| range.1),
        series,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_axes_series_and_title() {
        let chart = parse(
            r#"xychart-beta
    title "Sales Revenue"
    x-axis [jan, feb, mar, apr]
    y-axis "Revenue" 100 --> 500
    bar [120, 250, 380, 450]
    line "Trend" [130, 260, 360, 480]
"#,
        )
        .expect("parse xychart");
        assert_eq!(chart.title.as_deref(), Some("Sales Revenue"));
        assert_eq!(chart.x_labels, vec!["jan", "feb", "mar", "apr"]);
        assert_eq!(chart.y_title.as_deref(), Some("Revenue"));
        assert_eq!((chart.y_min, chart.y_max), (Some(100.0), Some(500.0)));
        assert_eq!(chart.series.len(), 2);
        assert_eq!(chart.series[0].kind, SeriesKind::Bar);
        assert_eq!(chart.series[0].values, vec![120.0, 250.0, 380.0, 450.0]);
        assert_eq!(chart.series[1].kind, SeriesKind::Line);
        assert_eq!(chart.series[1].display_name(), "Trend");
    }

    #[test]
    fn parses_generated_labels_and_header_title() {
        let chart = parse(
            "xychart-beta title \"Load\"
    x-axis \"Month\" [A, B]
    bar [1, 2]",
        )
        .expect("parse auto");
        assert_eq!(chart.title.as_deref(), Some("Load"));
        assert_eq!(chart.x_title.as_deref(), Some("Month"));
        assert_eq!(chart.y_min, None);
        assert_eq!(chart.y_max, None);
        let generated = parse(
            "xychart-beta
    line [1, 2, 3]",
        )
        .expect("generated labels");
        assert_eq!(generated.x_labels, vec!["1", "2", "3"]);
    }

    #[test]
    fn rejects_invalid_xychart_input() {
        assert!(!is_xychart(
            "flowchart LR
 A-->B"
        ));
        assert!(is_xychart(
            "%% note
xychart-beta
 bar [1, 2]"
        ));
        assert!(parse("xychart-beta").is_none());
        assert!(parse("xychart-beta\n bar [1, x]").is_none());
        assert!(parse("xychart-beta\n bar [1, 2]\n line [1, 2, 3, 4]\n x-axis [A, B]").is_none());
        assert!(parse("xychart-beta\n bar [1, 2]\n y-axis 10 --> 5").is_none());
        assert!(parse("xychart-beta\n bar [1, 2]\n x-axis [A, B]\n x-axis [C, D]").is_none());
        assert!(parse("xychart-beta\n bar [1, 2]\n bogus line").is_none());
        assert!(parse("xychart-beta\n bar []").is_none());
        assert!(parse("xychart-beta\n x-axis [A, B]").is_none());
    }

    #[test]
    fn formats_axis_values() {
        assert_eq!(format_axis(0.0), "0");
        assert_eq!(format_axis(5000.0), "5000");
        assert_eq!(format_axis(12.5), "12.5");
        assert_eq!(format_axis(1.25), "1.25");
    }
}
