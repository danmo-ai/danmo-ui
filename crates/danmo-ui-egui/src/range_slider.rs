//! A two-thumb range slider.

use egui::{CornerRadius, CursorIcon, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, WidgetInfo};

use danmo_ui_core::TextRole;

use crate::{motion, paint, rich_text, theme};

/// Inclusive numeric range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RangeValue {
    pub start: f64,
    pub end: f64,
}

impl RangeValue {
    pub fn new(start: f64, end: f64) -> Self {
        let (start, end) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        Self { start, end }
    }
}

/// A slider with independent start and end thumbs.
pub struct RangeSlider<'a> {
    value: &'a mut RangeValue,
    min: f64,
    max: f64,
    step: f64,
    label: Option<&'a str>,
    width: f32,
    enabled: bool,
}

impl<'a> RangeSlider<'a> {
    pub fn new(value: &'a mut RangeValue) -> Self {
        Self {
            value,
            min: 0.0,
            max: 100.0,
            step: 1.0,
            label: None,
            width: 240.0,
            enabled: true,
        }
    }

    pub fn range(mut self, min: f64, max: f64) -> Self {
        if min < max {
            self.min = min;
            self.max = max;
        }
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = step.max(f64::EPSILON);
        self
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(80.0);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let palette = theme.palette;
        let enabled = self.enabled && ui.is_enabled();
        // A disabled parent Ui already applies the shared opacity to its layer.
        let state_color = |color| {
            if self.enabled {
                color
            } else {
                paint::dim(color)
            }
        };
        if let Some(label) = self.label {
            ui.horizontal(|ui| {
                ui.label(rich_text(
                    &theme,
                    TextRole::Caption,
                    state_color(palette.label_secondary),
                    label,
                ));
                if ui.available_width() > 60.0 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(rich_text(
                            &theme,
                            TextRole::Caption,
                            state_color(palette.label_tertiary),
                            format_range(*self.value),
                        ));
                    });
                }
            });
            ui.add_space(4.0);
        }

        let width = self.width.min(ui.available_width());
        let sense = if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, 24.0), sense);
        if !enabled && response.has_focus() {
            response.surrender_focus();
        }
        let track = Rect::from_center_size(
            rect.center(),
            Vec2::new((rect.width() - 18.0).max(10.0), 4.0),
        );
        let span = (self.max - self.min).max(f64::EPSILON);
        let to_x = |value: f64| {
            track.left()
                + (((value.clamp(self.min, self.max) - self.min) / span) as f32) * track.width()
        };
        let from_x = |x: f32| {
            let t = ((x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
            snap(self.min + t as f64 * span, self.min, self.max, self.step)
        };

        let start_x = to_x(self.value.start);
        let end_x = to_x(self.value.end);
        let id = response.id;
        let mut active = ui.data(|data| data.get_temp::<usize>(id.with("thumb")));
        let pointer_pressed = response.is_pointer_button_down_on()
            && ui.input(|input| input.pointer.primary_pressed());
        if enabled && (response.drag_started() || response.clicked() || pointer_pressed) {
            if let Some(pos) = response.interact_pointer_pos() {
                let near_start = (pos.x - start_x).abs();
                let near_end = (pos.x - end_x).abs();
                let chosen = if near_start < 8.0 && near_start <= near_end {
                    0
                } else if near_end < 8.0 {
                    1
                } else if (pos.x - start_x).abs() <= (pos.x - end_x).abs() {
                    0
                } else {
                    1
                };
                active = Some(chosen);
                ui.data_mut(|data| data.insert_temp(id.with("thumb"), chosen));
            }
        }
        if enabled && response.dragged() {
            if let Some(pos) = response.interact_pointer_pos() {
                let value = from_x(pos.x);
                let active = active.unwrap_or(0);
                if active == 0 {
                    self.value.start = value.min(self.value.end);
                } else {
                    self.value.end = value.max(self.value.start);
                }
                response.mark_changed();
            }
        }
        if crate::focus::ring_visible(ui, enabled && response.has_focus()) {
            let delta = if ui.input(|input| input.key_pressed(egui::Key::ArrowLeft)) {
                -1.0
            } else if ui.input(|input| input.key_pressed(egui::Key::ArrowRight)) {
                1.0
            } else {
                0.0
            };
            if delta != 0.0 {
                if active.unwrap_or(0) == 0 {
                    self.value.start = snap(
                        self.value.start + delta * self.step,
                        self.min,
                        self.value.end,
                        self.step,
                    );
                } else {
                    self.value.end = snap(
                        self.value.end + delta * self.step,
                        self.value.start,
                        self.max,
                        self.step,
                    );
                }
                response.mark_changed();
            }
        }

        let painter = ui.painter();
        let hover_t = if enabled {
            motion::hover(
                ui.ctx(),
                response.id.with("hover"),
                response.hovered() || response.dragged(),
                theme.motion.hover,
            )
        } else {
            0.0
        };
        let pressed = enabled && (response.dragged() || response.is_pointer_button_down_on());
        let press_t = [0, 1].map(|index| {
            if enabled {
                motion::press(
                    ui.ctx(),
                    response.id.with("press").with(index),
                    pressed && active == Some(index),
                    theme.motion.press,
                )
            } else {
                0.0
            }
        });
        let selected_press = active.map_or(0.0, |index| press_t[index]);
        painter.rect_filled(
            track,
            CornerRadius::same(2),
            state_color(palette.fill_tertiary),
        );
        let selected = Rect::from_min_max(
            Pos2::new(to_x(self.value.start), track.top()),
            Pos2::new(to_x(self.value.end), track.bottom()),
        );
        let selected_color =
            crate::core::mix(palette.accent, palette.accent_pressed, selected_press);
        painter.rect_filled(selected, CornerRadius::same(2), state_color(selected_color));
        paint::lit_top_for_theme(
            &theme,
            painter,
            selected,
            CornerRadius::same(2),
            state_color(palette.elevation_lit),
        );
        for (index, x) in [to_x(self.value.start), to_x(self.value.end)]
            .into_iter()
            .enumerate()
        {
            let center = Pos2::new(x, track.center().y);
            let radius = 6.5 + hover_t * 0.5 + press_t[index];
            let knob_rect = egui::Rect::from_center_size(center, Vec2::splat(radius * 2.0));
            paint::near_shadow_color(
                painter,
                knob_rect,
                CornerRadius::same(radius.round() as u8),
                state_color(palette.shadow),
            );
            painter.circle_filled(center, radius + 1.0, state_color(palette.bg_elevated));
            painter.circle_filled(center, radius, state_color(palette.switch_thumb));
            let stroke_color =
                crate::core::mix(palette.accent, palette.accent_pressed, press_t[index]);
            painter.circle_stroke(center, radius, Stroke::new(1.0, state_color(stroke_color)));
        }
        if crate::focus::ring_visible(ui, enabled && response.has_focus()) {
            painter.rect_stroke(
                rect.shrink(2.0),
                CornerRadius::same(theme.radius.button),
                Stroke::new(1.5, palette.focus_ring),
                egui::StrokeKind::Inside,
            );
        }
        if enabled {
            response = response.on_hover_cursor(CursorIcon::ResizeHorizontal);
        }
        let label = self.label.unwrap_or("范围");
        response.widget_info(|| {
            WidgetInfo::labeled(
                egui::Role::Slider,
                enabled,
                format!("{label} {}", format_range(*self.value)),
            )
        });
        response
    }
}

fn format_range(value: RangeValue) -> String {
    format!("{} – {}", trim(value.start), trim(value.end))
}

fn trim(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.2}")
    }
}

fn snap(value: f64, min: f64, max: f64, step: f64) -> f64 {
    let snapped = ((value - min) / step).round() * step + min;
    snapped.clamp(min, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapping_stays_in_range() {
        assert_eq!(snap(12.4, 0.0, 100.0, 5.0), 10.0);
        assert_eq!(snap(13.0, 0.0, 100.0, 5.0), 15.0);
        assert_eq!(snap(-10.0, 0.0, 100.0, 5.0), 0.0);
        assert_eq!(snap(130.0, 0.0, 100.0, 5.0), 100.0);
    }

    #[test]
    fn range_value_orders_endpoints() {
        assert_eq!(
            RangeValue::new(8.0, 2.0),
            RangeValue {
                start: 2.0,
                end: 8.0
            }
        );
    }
}
