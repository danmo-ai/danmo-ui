//! Slider control.

use egui::{CornerRadius, CursorIcon, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use danmo_ui_core::TextRole;

use crate::{motion, paint, rich_text, theme};

pub struct Slider<'a> {
    value: &'a mut f32,
    min: f32,
    max: f32,
    step: Option<f32>,
    label: Option<&'a str>,
    show_value: bool,
    width: Option<f32>,
    enabled: bool,
}

impl<'a> Slider<'a> {
    pub fn new(value: &'a mut f32) -> Self {
        Self {
            value,
            min: 0.0,
            max: 100.0,
            step: None,
            label: None,
            show_value: true,
            width: None,
            enabled: true,
        }
    }

    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max.max(min);
        self
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = (step > 0.0).then_some(step);
        self
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn show_value(mut self, show: bool) -> Self {
        self.show_value = show;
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
        let available_width = ui.available_width().max(1.0);
        let requested_width = self
            .width
            .unwrap_or(available_width)
            .clamp(1.0, available_width);
        let value_text = format_number(*self.value, self.step);
        // Without a caption the value is an inline suffix on the track row, as
        // on the Web form, so a slider lines up with adjacent inputs instead of
        // pushing its track down by an extra value row.
        let inline_value = self.show_value && self.label.is_none();
        let value_font = theme.font_id(TextRole::MonoSmall);
        let value_width = if inline_value {
            ui.painter()
                .layout_no_wrap(
                    value_text.clone(),
                    value_font.clone(),
                    theme.palette.label_tertiary,
                )
                .size()
                .x
                .max(36.0)
        } else {
            0.0
        };
        let value_gap = if inline_value { 10.0 } else { 0.0 };
        let width = (requested_width - value_width - value_gap).max(1.0);
        if !inline_value && (self.label.is_some() || self.show_value) {
            ui.scope(|ui| {
                ui.set_width(requested_width);
                ui.horizontal(|ui| {
                    if let Some(label) = self.label {
                        ui.label(rich_text(
                            &theme,
                            TextRole::Caption,
                            theme.palette.label_secondary,
                            label,
                        ));
                    }
                    if self.show_value {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(rich_text(
                                &theme,
                                TextRole::MonoSmall,
                                theme.palette.label_tertiary,
                                value_text.clone(),
                            ));
                        });
                    }
                });
            });
            ui.add_space(2.0);
        }

        let row_height = 28.0;
        let sense = if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let (rect, mut response, value_rect) = if inline_value {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = value_gap;
                let (rect, response) = ui.allocate_exact_size(Vec2::new(width, row_height), sense);
                let value_rect = ui
                    .allocate_exact_size(Vec2::new(value_width, row_height), Sense::hover())
                    .0;
                (rect, response, Some(value_rect))
            })
            .inner
        } else {
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(requested_width, row_height), sense);
            (rect, response, None)
        };
        let knob_radius = 7.0;
        let track = egui::Rect::from_center_size(
            rect.center(),
            Vec2::new((rect.width() - knob_radius * 2.0).max(1.0), 4.0),
        );
        let radius = CornerRadius::same(2);
        let painter = ui.painter();
        painter.rect_filled(
            track,
            radius,
            if enabled {
                theme.palette.fill_tertiary
            } else {
                paint::dim(theme.palette.fill_tertiary)
            },
        );
        if let Some(value_rect) = value_rect {
            painter.text(
                egui::Pos2::new(value_rect.right(), value_rect.center().y),
                egui::Align2::RIGHT_CENTER,
                &value_text,
                value_font,
                theme.palette.label_tertiary,
            );
        }

        let mut value = *self.value;
        let mut changed = false;
        if enabled {
            if let Some(pos) = response.interact_pointer_pos() {
                if response.clicked() || response.dragged() {
                    let fraction = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
                    let next = self.min + fraction * (self.max - self.min);
                    value = quantize(next, self.min, self.max, self.step);
                    changed = true;
                }
            }
            if response.has_focus() {
                let delta = if ui.input(|input| input.key_pressed(egui::Key::ArrowLeft)) {
                    -1.0
                } else if ui.input(|input| input.key_pressed(egui::Key::ArrowRight)) {
                    1.0
                } else {
                    0.0
                };
                if delta != 0.0 {
                    value = quantize(
                        value + delta * self.step.unwrap_or(1.0),
                        self.min,
                        self.max,
                        self.step,
                    );
                    changed = true;
                }
            }
        }
        if changed {
            *self.value = value;
            response.mark_changed();
        }

        let fraction =
            ((value - self.min) / (self.max - self.min).max(f32::EPSILON)).clamp(0.0, 1.0);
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
        let press_t = if enabled {
            motion::press(
                ui.ctx(),
                response.id.with("press"),
                response.dragged() || response.is_pointer_button_down_on(),
                theme.motion.press,
            )
        } else {
            0.0
        };
        let filled = egui::Rect::from_min_size(
            track.min,
            Vec2::new(track.width() * fraction, track.height()),
        );
        let fill_color = if enabled {
            crate::core::mix(theme.palette.accent, theme.palette.accent_pressed, press_t)
        } else {
            paint::dim(theme.palette.accent)
        };
        painter.rect_filled(filled, radius, fill_color);
        if enabled {
            paint::lit_top_for_theme(&theme, painter, filled, radius, theme.palette.elevation_lit);
        }
        let knob_x = track.left() + track.width() * fraction;
        let knob = egui::Pos2::new(knob_x, track.center().y);
        let live_radius = knob_radius + hover_t * 0.5 + press_t * 0.5;
        let knob_rect = egui::Rect::from_center_size(knob, Vec2::splat(live_radius * 2.0));
        if enabled {
            paint::near_shadow(
                painter,
                knob_rect,
                CornerRadius::same(live_radius.round() as u8),
                &theme,
            );
        }
        painter.circle_filled(
            knob,
            live_radius,
            if enabled {
                theme.palette.switch_thumb
            } else {
                paint::dim(theme.palette.switch_thumb)
            },
        );
        painter.circle_stroke(
            knob,
            live_radius,
            Stroke::new(
                1.5,
                if enabled {
                    crate::core::mix(theme.palette.accent, theme.palette.accent_pressed, press_t)
                } else {
                    paint::dim(theme.palette.accent)
                },
            ),
        );
        if crate::focus::ring_visible(ui, enabled && response.has_focus()) {
            painter.rect_stroke(
                rect,
                CornerRadius::same(theme.radius.button),
                Stroke::new(1.5, theme.palette.focus_ring),
                StrokeKind::Inside,
            );
        }
        if enabled {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        let name = self.label.unwrap_or("滑块");
        let value = *self.value;
        response.widget_info(|| {
            WidgetInfo::labeled(egui::Role::Slider, enabled, format!("{name}: {value:.2}"))
        });
        response
    }
}

fn quantize(value: f32, min: f32, max: f32, step: Option<f32>) -> f32 {
    let value = value.clamp(min, max);
    match step {
        Some(step) => (min + ((value - min) / step).round() * step).clamp(min, max),
        None => value,
    }
}

fn format_number(value: f32, step: Option<f32>) -> String {
    if step.is_some_and(|step| step.fract().abs() < f32::EPSILON) {
        format!("{value:.0}")
    } else {
        format!("{value:.2}")
    }
}
