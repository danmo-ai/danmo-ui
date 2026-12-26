use egui::{CursorIcon, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use danmo_ui_core::spec;

use crate::{motion, paint, theme};

/// A v2 switch: a 24×16 track with a 12 pt thumb, a 13/530 label and an
/// optional 11/440 description (`switch-v2.css`).
pub struct Switch<'a> {
    on: &'a mut bool,
    label: &'a str,
    description: Option<&'a str>,
    enabled: bool,
}

impl<'a> Switch<'a> {
    pub fn new(on: &'a mut bool, label: &'a str) -> Self {
        Self {
            on,
            label,
            description: None,
            enabled: true,
        }
    }

    pub fn description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let enabled = self.enabled && ui.is_enabled();
        let p = &theme.palette;
        let label_ink = if enabled {
            p.label_primary
        } else {
            paint::dim(p.label_primary)
        };
        let label = ui.painter().layout_no_wrap(
            self.label.to_owned(),
            theme.medium_font(spec::UI_COMPACT.size),
            label_ink,
        );
        let description = self.description.map(|description| {
            ui.painter().layout_no_wrap(
                description.to_owned(),
                theme.small_font(),
                if enabled {
                    p.label_secondary
                } else {
                    paint::dim(p.label_secondary)
                },
            )
        });
        let text_w = label
            .size()
            .x
            .max(description.as_ref().map_or(0.0, |g| g.size().x));
        let label_h = label.size().y;
        let text_h = label_h + description.as_ref().map_or(0.0, |g| 4.0 + g.size().y);
        let track = Vec2::new(24.0, 16.0);
        let gap = 8.0;
        let height = text_h.max(20.0);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) =
            ui.allocate_exact_size(Vec2::new(track.x + gap + text_w, height), sense);
        if response.clicked() && enabled {
            *self.on = !*self.on;
            response.mark_changed();
        }
        let track_rect = egui::Rect::from_center_size(
            egui::Pos2::new(rect.left() + track.x / 2.0, rect.center().y),
            track,
        );
        let t = if enabled {
            motion::ease_bool(
                ui.ctx(),
                response.id.with("on"),
                *self.on,
                theme.motion.control,
            )
        } else {
            f32::from(*self.on)
        };
        let hovered = enabled && response.hovered();
        let hover_t = if enabled {
            motion::hover(
                ui.ctx(),
                response.id.with("hover"),
                hovered,
                theme.motion.hover,
            )
        } else {
            0.0
        };
        let press_t = if enabled {
            motion::press(
                ui.ctx(),
                response.id.with("press"),
                response.is_pointer_button_down_on(),
                theme.motion.press,
            )
        } else {
            0.0
        };
        let radius = egui::CornerRadius::same(4);
        let painter = ui.painter();
        let off = if enabled {
            p.fill_tertiary
        } else {
            paint::dim(p.fill_tertiary)
        };
        let on_mix = t;
        let track_fill = crate::core::mix(
            off,
            if enabled {
                p.accent_fill
            } else {
                paint::dim(p.accent_fill)
            },
            on_mix,
        );
        painter.rect_filled(track_rect, radius, track_fill);
        if hover_t > 0.0 {
            painter.rect_filled(
                track_rect,
                radius,
                paint::fade(p.surface_inset, hover_t * (1.0 - press_t)),
            );
        }
        if press_t > 0.0 {
            painter.rect_filled(
                track_rect,
                radius,
                paint::fade(p.surface_inset_hover, press_t * 0.6),
            );
        }
        if enabled {
            paint::sheen_for_theme(&theme, painter, track_rect, radius, p.elevation_lit, 6.0);
        }
        painter.rect_stroke(
            track_rect,
            radius,
            Stroke::new(
                1.0,
                if enabled {
                    p.elevation_ring
                } else {
                    paint::dim(p.elevation_ring)
                },
            ),
            StrokeKind::Inside,
        );
        // The thumb grows a point towards the middle under the pointer and
        // while pressed, like the reference web switch.
        let stretch = hover_t + press_t * 1.0;
        let knob_w = 12.0 + stretch.min(2.0);
        let knob_radius = egui::CornerRadius::same((2.0 + stretch.min(1.0)).round() as u8);
        let x_off = track_rect.left() + 2.0;
        let x_on = track_rect.right() - 2.0 - knob_w;
        let knob_rect = egui::Rect::from_min_size(
            egui::Pos2::new(
                x_off + (x_on - x_off) * t.clamp(0.0, 1.0),
                track_rect.center().y - 6.0,
            ),
            Vec2::new(knob_w, 12.0),
        );
        if enabled {
            paint::near_shadow(painter, knob_rect, knob_radius, &theme);
        }
        painter.rect_filled(
            knob_rect,
            knob_radius,
            if enabled {
                p.switch_thumb
            } else {
                paint::dim(p.switch_thumb)
            },
        );
        if enabled {
            paint::sheen_for_theme(
                &theme,
                painter,
                knob_rect,
                knob_radius,
                p.elevation_lit,
                6.0,
            );
        }
        painter.rect_stroke(
            knob_rect,
            knob_radius,
            Stroke::new(
                1.0,
                if enabled {
                    p.elevation_ring
                } else {
                    paint::dim(p.elevation_ring)
                },
            ),
            StrokeKind::Inside,
        );
        if crate::focus::ring_visible(ui, enabled && response.has_focus()) {
            painter.rect_stroke(
                track_rect.expand(1.0),
                radius,
                Stroke::new(spec::control::FOCUS_WIDTH, p.focus_ring),
                StrokeKind::Outside,
            );
        }
        let top = rect.center().y - text_h / 2.0;
        painter.galley(
            egui::Pos2::new(track_rect.right() + gap, top),
            label,
            label_ink,
        );
        if let Some(description) = description {
            painter.galley(
                egui::Pos2::new(track_rect.right() + gap, top + label_h + 4.0),
                description,
                if enabled {
                    p.label_secondary
                } else {
                    paint::dim(p.label_secondary)
                },
            );
        }
        if enabled {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        let on = *self.on;
        let name = if self.label.is_empty() {
            "切换"
        } else {
            self.label
        };
        response.widget_info(|| WidgetInfo::selected(egui::Role::Switch, enabled, on, name));
        response
    }
}
