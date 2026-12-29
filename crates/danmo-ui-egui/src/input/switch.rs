use egui::{CursorIcon, Response, Sense, Ui, Vec2, WidgetInfo};

use danmo_ui_core::spec;

use crate::{motion, paint, theme};

/// A switch: a 36×20 capsule track, a 13/440 label and an optional 11/440
/// description.
pub struct Switch<'a> {
    on: &'a mut bool,
    label: &'a str,
    description: Option<&'a str>,
    enabled: bool,
    a11y_name: Option<&'a str>,
}

impl<'a> Switch<'a> {
    pub fn new(on: &'a mut bool, label: &'a str) -> Self {
        Self {
            on,
            label,
            description: None,
            enabled: true,
            a11y_name: None,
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

    /// Accessible name for a switch whose visible label lives elsewhere.
    pub fn accessible_name(mut self, name: &'a str) -> Self {
        self.a11y_name = Some(name);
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
            theme.font_id(danmo_ui_core::TextRole::Body),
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
        let track = Vec2::new(spec::choice::SWITCH_WIDTH, spec::choice::SWITCH_HEIGHT);
        let gap = if self.label.is_empty() { 0.0 } else { 8.0 };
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
        let state = paint::Interaction::of(ui, &response, enabled, &theme);
        let radius = paint::capsule(track_rect);
        let painter = ui.painter();
        let track_fill = if enabled {
            let off = state.blend(p.track_fill, p.control_fill_pressed, p.control_fill_pressed);
            crate::core::mix(off, paint::accent_state(&theme, state), t)
        } else {
            paint::disabled_on(p.track_fill, egui::Color32::TRANSPARENT, p.bg_page)
        };
        painter.rect_filled(track_rect, radius, track_fill);
        // The knob stretches towards the middle while pressed.
        let inset = spec::choice::SWITCH_INSET;
        let knob_h = track.y - inset * 2.0;
        let knob_w = knob_h + 4.0 + state.press * 3.0;
        let x_off = track_rect.left() + inset;
        let x_on = track_rect.right() - inset - knob_w;
        let knob_rect = egui::Rect::from_min_size(
            egui::Pos2::new(
                x_off + (x_on - x_off) * t.clamp(0.0, 1.0),
                track_rect.top() + inset,
            ),
            Vec2::new(knob_w, knob_h),
        );
        paint::knob(painter, knob_rect, &theme, enabled);
        if crate::focus::ring_visible(ui, enabled && response.has_focus()) {
            paint::focus_ring(painter, track_rect, radius, &theme);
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
        let name = if let Some(name) = self.a11y_name {
            name
        } else if self.label.is_empty() {
            "切换"
        } else {
            self.label
        };
        response.widget_info(|| WidgetInfo::selected(egui::Role::Switch, enabled, on, name));
        response
    }
}
