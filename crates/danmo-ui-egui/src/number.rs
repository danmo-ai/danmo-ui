//! Number input with stepper buttons.

use egui::{CornerRadius, Response, Stroke, Ui, Vec2};

use crate::{rich_text, theme, ControlSize, IconButton};
use danmo_ui_core::{Icon, TextRole};

pub struct InputNumber<'a> {
    value: &'a mut f64,
    min: f64,
    max: f64,
    step: f64,
    precision: Option<usize>,
    label: Option<&'a str>,
    width: Option<f32>,
    enabled: bool,
}

impl<'a> InputNumber<'a> {
    pub fn new(value: &'a mut f64) -> Self {
        Self {
            value,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            step: 1.0,
            precision: None,
            label: None,
            width: None,
            enabled: true,
        }
    }

    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = max.max(min);
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        if step > 0.0 {
            self.step = step;
        }
        self
    }

    pub fn precision(mut self, precision: usize) -> Self {
        self.precision = Some(precision);
        self
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let enabled = self.enabled && ui.is_enabled();
        if let Some(label) = self.label {
            ui.label(rich_text(
                &theme,
                TextRole::Caption,
                theme.palette.label_secondary,
                label,
            ));
            ui.add_space(4.0);
        }
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let frame = egui::Frame::new()
            .fill(if enabled {
                theme.palette.fill_secondary
            } else {
                theme.palette.surface_inset
            })
            .stroke(Stroke::new(1.0, theme.palette.border_subtle))
            .corner_radius(CornerRadius::same(theme.radius.input))
            .inner_margin(egui::Margin::symmetric(4, 3));
        let inner = ui
            .allocate_ui_with_layout(
                egui::Vec2::new(width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    frame
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let mut value = *self.value;
                                let minus = IconButton::new(Icon::Minus, "减少")
                                    .size(ControlSize::Small)
                                    .enabled(enabled)
                                    .show(ui);
                                if minus.clicked() {
                                    value = clamp(value - self.step, self.min, self.max);
                                }
                                let text = format_value(value, self.precision);
                                let mut edit_text = text.clone();
                                let edit = ui.add_enabled(
                                    enabled,
                                    egui::TextEdit::singleline(&mut edit_text)
                                        .frame(egui::Frame::NONE)
                                        .desired_width(f32::INFINITY)
                                        .margin(Vec2::ZERO)
                                        .align(egui::Align2::CENTER_CENTER)
                                        .text_color(if enabled {
                                            theme.palette.label_primary
                                        } else {
                                            theme.palette.label_disabled
                                        })
                                        .font(theme.font_id(TextRole::Mono)),
                                );
                                if edit.changed() {
                                    if let Ok(parsed) = edit_text.trim().parse::<f64>() {
                                        value = clamp(parsed, self.min, self.max);
                                    }
                                }
                                let plus = IconButton::new(Icon::Plus, "增加")
                                    .size(ControlSize::Small)
                                    .enabled(enabled)
                                    .show(ui);
                                if plus.clicked() {
                                    value = clamp(value + self.step, self.min, self.max);
                                }
                                let changed = value != *self.value;
                                if changed {
                                    *self.value = value;
                                }
                                (edit, changed)
                            })
                            .inner
                        })
                        .inner
                },
            )
            .inner;
        let (mut response, changed) = inner;
        if changed || response.changed() {
            response.mark_changed();
        }
        let name = self.label.unwrap_or("数字输入");
        response = response.accessible_name(name);
        response
    }
}

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.clamp(min, max)
}

fn format_value(value: f64, precision: Option<usize>) -> String {
    match precision {
        Some(precision) => format!("{value:.precision$}"),
        None => {
            if value.fract().abs() < f64::EPSILON {
                format!("{value:.0}")
            } else {
                format!("{value}")
            }
        }
    }
}
