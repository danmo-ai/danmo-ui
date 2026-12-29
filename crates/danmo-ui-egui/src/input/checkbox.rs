use egui::{CursorIcon, Response, Sense, Stroke, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{spec, Icon, TextRole};

use crate::{motion, paint, theme};

/// A checkbox: a 16 pt box, a 13/440 label and an optional 11/440 description.
pub struct Checkbox<'a> {
    checked: &'a mut bool,
    label: &'a str,
    description: Option<&'a str>,
    enabled: bool,
}

impl<'a> Checkbox<'a> {
    pub fn new(checked: &'a mut bool, label: &'a str) -> Self {
        Self {
            checked,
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
        let label_font = theme.font_id(TextRole::Body);
        let label_ink = if enabled {
            p.label_primary
        } else {
            paint::dim(p.label_primary)
        };
        let label = ui
            .painter()
            .layout_no_wrap(self.label.to_owned(), label_font, label_ink);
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
        let box_size = spec::choice::BOX;
        let gap = 8.0;
        let height = text_h.max(20.0);
        let width = box_size + gap + text_w;
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
        if response.clicked() && enabled {
            *self.checked = !*self.checked;
            response.mark_changed();
        }
        let box_rect = egui::Rect::from_center_size(
            egui::Pos2::new(rect.left() + box_size / 2.0, rect.center().y),
            Vec2::splat(box_size),
        );
        let radius = egui::CornerRadius::same(theme.radius.xs);
        let painter = ui.painter();
        let state = paint::Interaction::of(ui, &response, enabled, &theme);
        let checked_t = if enabled {
            motion::toggle(
                ui.ctx(),
                response.id.with("check"),
                *self.checked,
                theme.motion.control,
            )
        } else {
            f32::from(*self.checked)
        };
        let ink = paint::choice_body(painter, box_rect, radius, &theme, state, checked_t, enabled);
        if checked_t > 0.0 {
            Icon::Check.paint_with(painter, box_rect.shrink(2.5), Stroke::new(2.0, ink));
        }
        if crate::focus::ring_visible(ui, enabled && response.has_focus()) {
            paint::focus_ring(painter, box_rect, radius, &theme);
        }
        let top = rect.center().y - text_h / 2.0;
        painter.galley(
            egui::Pos2::new(box_rect.right() + gap, top),
            label,
            label_ink,
        );
        if let Some(description) = description {
            painter.galley(
                egui::Pos2::new(box_rect.right() + gap, top + label_h + 4.0),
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
        let checked = *self.checked;
        let name = self.label;
        response.widget_info(|| WidgetInfo::selected(egui::Role::CheckBox, enabled, checked, name));
        response
    }
}
