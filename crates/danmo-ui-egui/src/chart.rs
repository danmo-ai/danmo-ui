//! Charts built on `egui_plot`, themed with Danmo tokens.
//!
//! Products should use these instead of painting charts by hand: the plot
//! engine provides axes, grid, hover read-outs and zoom/drag handling, while
//! this module keeps colours and typography on the design system.

use egui::{Response, Ui, Vec2};
use egui_plot::{AxisHints, Bar, BarChart as PlotBars, Line, Plot, PlotPoints};

use danmo_ui_core::{TextRole, Theme};

use crate::feedback::Tone;
use crate::theme;

/// One labelled value. `label` is shown on hover and in tooltips.
#[derive(Clone, Debug)]
pub struct ChartPoint {
    pub label: String,
    pub value: f64,
}

impl ChartPoint {
    pub fn new(label: impl Into<String>, value: impl Into<f64>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// Vertical bars, one per point. Good for daily usage or per-item totals.
pub struct BarChart<'a> {
    id_salt: &'a str,
    name: &'a str,
    points: &'a [ChartPoint],
    height: f32,
    tone: Tone,
    axes: bool,
    interactive: bool,
}

impl<'a> BarChart<'a> {
    pub fn new(id_salt: &'a str, points: &'a [ChartPoint]) -> Self {
        Self {
            id_salt,
            name: "series",
            points,
            height: 160.0,
            tone: Tone::Accent,
            axes: true,
            interactive: false,
        }
    }

    pub fn name(mut self, name: &'a str) -> Self {
        self.name = name;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn axes(mut self, axes: bool) -> Self {
        self.axes = axes;
        self
    }

    /// Allow drag / zoom / scroll (off by default so charts behave like widgets).
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let color = series_color(&theme, self.tone);
        let points = self.points;
        let bars: Vec<Bar> = points
            .iter()
            .enumerate()
            .map(|(index, point)| {
                Bar::new(index as f64 + 0.5, point.value)
                    .width(0.72)
                    .name(point.label.clone())
                    .fill(color)
                    .stroke(egui::Stroke::NONE)
            })
            .collect();
        let name = self.name.to_owned();
        let labels: Vec<String> = points.iter().map(|point| point.label.clone()).collect();
        let summary = chart_summary(
            "柱状图",
            &name,
            points.len(),
            points
                .iter()
                .map(|point| point.value)
                .fold(0.0_f64, f64::max),
        );
        let response = plot_base(ui, self.id_salt, self.height, self.axes, self.interactive)
            .x_axis_formatter(move |mark, _| {
                let index = mark.value.floor() as usize;
                labels.get(index).cloned().unwrap_or_default()
            })
            .y_axis_formatter(|mark, _| compact(mark.value))
            .show(ui, |plot_ui| {
                plot_ui.bar_chart(PlotBars::new(name, bars).color(color).element_formatter(
                    Box::new(|bar, _| format!("{} · {}", bar.name, compact(bar.value))),
                ));
            })
            .response;
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, summary.clone()));
        response
    }
}

/// One labelled point with several stacked segments (oldest at the bottom).
#[derive(Clone, Debug)]
pub struct StackedPoint {
    pub label: String,
    pub values: Vec<f64>,
}

impl StackedPoint {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            values: Vec::new(),
        }
    }

    pub fn push(mut self, value: impl Into<f64>) -> Self {
        self.values.push(value.into());
        self
    }
}

/// Vertical bars split into stacked segments, one colour per series.
pub struct StackedBarChart<'a> {
    id_salt: &'a str,
    name: &'a str,
    points: &'a [StackedPoint],
    series: &'a [(&'a str, Tone)],
    height: f32,
    axes: bool,
    interactive: bool,
    categorical: bool,
}

impl<'a> StackedBarChart<'a> {
    pub fn new(
        id_salt: &'a str,
        points: &'a [StackedPoint],
        series: &'a [(&'a str, Tone)],
    ) -> Self {
        Self {
            id_salt,
            name: "series",
            points,
            series,
            categorical: false,
            height: 160.0,
            axes: true,
            interactive: false,
        }
    }

    pub fn name(mut self, name: &'a str) -> Self {
        self.name = name;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn axes(mut self, axes: bool) -> Self {
        self.axes = axes;
        self
    }

    /// Allow drag / zoom / scroll (off by default so charts behave like widgets).
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Colour series by position from the categorical chart palette, ignoring
    /// their tones.
    pub fn categorical(mut self, categorical: bool) -> Self {
        self.categorical = categorical;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let colors: Vec<egui::Color32> = self
            .series
            .iter()
            .enumerate()
            .map(|(index, (_, tone))| {
                if self.categorical {
                    theme.palette.series(index)
                } else {
                    series_color(&theme, *tone)
                }
            })
            .collect();
        let mut bars: Vec<Bar> = Vec::new();
        for (index, point) in self.points.iter().enumerate() {
            let mut base = 0.0;
            for (series_index, (series_name, _)) in self.series.iter().enumerate() {
                let value = point.values.get(series_index).copied().unwrap_or(0.0);
                if value <= 0.0 {
                    continue;
                }
                let color = colors
                    .get(series_index)
                    .copied()
                    .unwrap_or(theme.palette.accent);
                bars.push(
                    Bar::new(index as f64 + 0.5, value)
                        .width(0.72)
                        .base_offset(base)
                        .name(format!("{} · {series_name}", point.label))
                        .fill(color)
                        .stroke(egui::Stroke::NONE),
                );
                base += value;
            }
        }
        let labels: Vec<String> = self
            .points
            .iter()
            .map(|point| point.label.clone())
            .collect();
        let name = self.name.to_owned();
        let summary = chart_summary(
            "堆叠柱状图",
            &name,
            self.points.len(),
            self.points
                .iter()
                .map(|point| point.values.iter().sum::<f64>())
                .fold(0.0_f64, f64::max),
        );
        let legend: Vec<(String, egui::Color32)> = self
            .series
            .iter()
            .enumerate()
            .map(|(index, (label, tone))| {
                let color = colors
                    .get(index)
                    .copied()
                    .unwrap_or_else(|| series_color(&theme, *tone));
                ((*label).to_owned(), color)
            })
            .collect();
        let response = plot_base(ui, self.id_salt, self.height, self.axes, self.interactive)
            .x_axis_formatter(move |mark, _| {
                let index = mark.value.floor() as usize;
                labels.get(index).cloned().unwrap_or_default()
            })
            .y_axis_formatter(|mark, _| compact(mark.value))
            .show(ui, |plot_ui| {
                plot_ui.bar_chart(PlotBars::new(name, bars).element_formatter(Box::new(
                    |bar, _| format!("{} · {}", bar.name, compact(bar.value)),
                )));
            })
            .response;
        if !legend.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(12.0, 4.0);
                let font = theme.font_id(TextRole::Caption);
                for (label, color) in &legend {
                    let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot.center(), 3.0, *color);
                    ui.label(
                        egui::RichText::new(label)
                            .font(font.clone())
                            .color(theme.palette.label_secondary),
                    );
                }
            });
        }
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, summary.clone()));
        response
    }
}

/// A line (optionally filled) through the points.
pub struct LineChart<'a> {
    id_salt: &'a str,
    name: &'a str,
    points: &'a [ChartPoint],
    height: f32,
    tone: Tone,
    axes: bool,
    filled: bool,
    interactive: bool,
}

impl<'a> LineChart<'a> {
    pub fn new(id_salt: &'a str, points: &'a [ChartPoint]) -> Self {
        Self {
            id_salt,
            name: "series",
            points,
            height: 160.0,
            tone: Tone::Accent,
            axes: true,
            filled: true,
            interactive: false,
        }
    }

    pub fn name(mut self, name: &'a str) -> Self {
        self.name = name;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn axes(mut self, axes: bool) -> Self {
        self.axes = axes;
        self
    }

    pub fn filled(mut self, filled: bool) -> Self {
        self.filled = filled;
        self
    }

    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let color = series_color(&theme, self.tone);
        let points = self.points;
        let series = PlotPoints::new(
            points
                .iter()
                .enumerate()
                .map(|(index, point)| [index as f64, point.value])
                .collect(),
        );
        let labels: Vec<String> = points.iter().map(|point| point.label.clone()).collect();
        let name = self.name.to_owned();
        let fill = if self.filled { 0.18 } else { 0.0 };
        let summary = chart_summary(
            "折线图",
            &name,
            points.len(),
            points
                .iter()
                .map(|point| point.value)
                .fold(0.0_f64, f64::max),
        );
        let response = plot_base(ui, self.id_salt, self.height, self.axes, self.interactive)
            .x_axis_formatter(move |mark, _| {
                let index = mark.value.round() as usize;
                labels.get(index).cloned().unwrap_or_default()
            })
            .y_axis_formatter(|mark, _| compact(mark.value))
            .show(ui, |plot_ui| {
                plot_ui.line(Line::new(name, series).color(color).width(2.0).fill(fill));
            })
            .response;
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, summary.clone()));
        response
    }
}

/// Compact inline trend for list rows and cards.
pub struct Sparkline<'a> {
    values: &'a [f64],
    width: f32,
    height: f32,
    tone: Tone,
}

impl<'a> Sparkline<'a> {
    pub fn new(values: &'a [f64]) -> Self {
        Self {
            values,
            width: 96.0,
            height: 24.0,
            tone: Tone::Accent,
        }
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let color = series_color(&theme, self.tone);
        let series = PlotPoints::new(
            self.values
                .iter()
                .enumerate()
                .map(|(index, value)| [index as f64, *value])
                .collect(),
        );
        let fill = 0.2;
        Plot::new(ui.make_persistent_id("danmo-sparkline"))
            .width(self.width)
            .height(self.height)
            .show_axes([false, false])
            .show_grid([false, false])
            .show_background(false)
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .include_y(0.0)
            .show(ui, |plot_ui| {
                plot_ui.line(
                    Line::new("trend", series)
                        .color(color)
                        .width(1.2)
                        .fill(fill),
                );
            })
            .response
    }
}

/// Chart colour for a tone. Series order is blue, orange, green, purple, pink.
fn series_color(theme: &Theme, tone: Tone) -> egui::Color32 {
    let p = &theme.palette;
    match tone {
        Tone::Accent => p.series(0),
        Tone::Warning => p.series(1),
        Tone::Success => p.series(2),
        Tone::Danger => p.series(4),
        Tone::Neutral => p.label_tertiary,
    }
}

fn plot_base<'a>(
    ui: &mut Ui,
    id_salt: &'a str,
    height: f32,
    axes: bool,
    interactive: bool,
) -> Plot<'a> {
    let theme: Theme = theme(ui.ctx());
    let axis = |hints: AxisHints<'a>| {
        hints
            .tick_label_color(theme.palette.label_tertiary)
            .tick_label_font(theme.small_font())
    };
    let plot = Plot::new(ui.make_persistent_id(id_salt));
    let plot = if axes {
        plot.custom_x_axes(vec![axis(AxisHints::new_x())])
            .custom_y_axes(vec![axis(AxisHints::new_y())])
    } else {
        plot
    };
    plot.grid_color(theme.palette.label_quaternary)
        .cursor_color(theme.palette.label_tertiary)
        .height(height)
        .show_axes([axes, axes])
        .show_grid([false, true])
        .show_background(false)
        .allow_drag(interactive)
        .allow_zoom(interactive)
        .allow_scroll(interactive)
        .include_y(0.0)
}

fn chart_summary(kind: &str, name: &str, count: usize, max: f64) -> String {
    if name.is_empty() {
        format!("{kind}，{count} 个数据点，最大值 {}", compact(max))
    } else {
        format!(
            "{kind}「{name}」，{count} 个数据点，最大值 {}",
            compact(max)
        )
    }
}

/// `1.2M` style axis labels.
fn compact(value: f64) -> String {
    let magnitude = value.abs();
    if magnitude >= 1_000_000_000.0 {
        format!("{:.1}B", value / 1_000_000_000.0)
    } else if magnitude >= 1_000_000.0 {
        format!("{:.1}M", value / 1_000_000.0)
    } else if magnitude >= 1_000.0 {
        format!("{:.0}K", value / 1_000.0)
    } else {
        format!("{value:.0}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;

    fn points() -> Vec<ChartPoint> {
        vec![
            ChartPoint::new("12/01", 120_000.0),
            ChartPoint::new("12/02", 640_000.0),
            ChartPoint::new("12/03", 310_000.0),
        ]
    }

    #[test]
    fn bar_and_line_charts_render() {
        let values = points();
        let mut harness = Harness::builder().with_size([480.0, 320.0]).build_ui(|ui| {
            crate::install(ui.ctx());
            BarChart::new("chart-bars", &values)
                .name("tokens")
                .height(120.0)
                .show(ui);
            LineChart::new("chart-line", &values).height(120.0).show(ui);
            Sparkline::new(&[1.0, 3.0, 2.0, 5.0]).show(ui);
        });
        harness.run_steps(3);
        let image = harness.render().expect("chart renders");
        assert!(image.width() > 0);
    }

    #[test]
    fn stacked_chart_renders() {
        let points = vec![
            StackedPoint::new("12/01").push(120_000.0).push(4_000.0),
            StackedPoint::new("12/02").push(640_000.0).push(12_000.0),
        ];
        let mut harness = Harness::builder().with_size([480.0, 320.0]).build_ui(|ui| {
            crate::install(ui.ctx());
            StackedBarChart::new(
                "chart-stacked",
                &points,
                &[("in", Tone::Accent), ("out", Tone::Neutral)],
            )
            .height(120.0)
            .show(ui);
        });
        harness.run_steps(3);
        use egui_kittest::kittest::Queryable;
        assert!(
            harness.query_by_label_contains("堆叠柱状图").is_some(),
            "stacked chart exposes an accessible summary"
        );
        assert!(
            harness.query_by_label("in").is_some(),
            "legend names series"
        );
        let image = harness.render().expect("stacked chart renders");
        assert!(image.width() > 0);
    }

    #[test]
    fn compact_axis_labels() {
        assert_eq!(compact(999.0), "999");
        assert_eq!(compact(15_000.0), "15K");
        assert_eq!(compact(2_500_000.0), "2.5M");
    }
}
