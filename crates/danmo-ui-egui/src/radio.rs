//! Radio group, following the v2 `radio-v2.css` spec.

use egui::{CursorIcon, Sense, Stroke, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{spec, TextRole};

use crate::{motion, paint, theme};

pub struct RadioGroup<'a, T> {
    id_salt: &'a str,
    value: &'a mut T,
    options: &'a [(T, &'a str)],
    descriptions: Option<&'a [&'a str]>,
    horizontal: bool,
    label: Option<&'a str>,
    enabled: bool,
}

impl<'a, T: Clone + PartialEq> RadioGroup<'a, T> {
    pub fn new(id_salt: &'a str, value: &'a mut T, options: &'a [(T, &'a str)]) -> Self {
        Self {
            id_salt,
            value,
            options,
            descriptions: None,
            horizontal: false,
            label: None,
            enabled: true,
        }
    }

    /// An 11/440 description under each option's label, in the same order.
    pub fn descriptions(mut self, descriptions: &'a [&'a str]) -> Self {
        self.descriptions = Some(descriptions);
        self
    }

    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Returns true when the selected value changed.
    pub fn show(self, ui: &mut Ui) -> bool {
        let theme = theme(ui.ctx());
        let enabled = self.enabled && ui.is_enabled();
        let palette = theme.palette;
        if let Some(label) = self.label {
            ui.label(
                egui::RichText::new(label)
                    .font(theme.medium_font(spec::UI.size))
                    .color(palette.label_primary),
            );
            ui.add_space(8.0);
        }
        let mut changed = false;
        let mut draw = |ui: &mut Ui| {
            for (index, (value, label)) in self.options.iter().enumerate() {
                let label_ink = if enabled {
                    palette.label_primary
                } else {
                    paint::dim(palette.label_primary)
                };
                let galley = ui.painter().layout_no_wrap(
                    (*label).to_owned(),
                    theme.font_id(TextRole::Body),
                    label_ink,
                );
                let label_h = galley.size().y;
                let description = self
                    .descriptions
                    .and_then(|d| d.get(index))
                    .map(|description| {
                        ui.painter().layout_no_wrap(
                            (*description).to_owned(),
                            theme.small_font(),
                            if enabled {
                                palette.label_secondary
                            } else {
                                paint::dim(palette.label_secondary)
                            },
                        )
                    });
                let text_w = galley
                    .size()
                    .x
                    .max(description.as_ref().map_or(0.0, |g| g.size().x));
                let text_h = label_h + description.as_ref().map_or(0.0, |g| 4.0 + g.size().y);
                let row_h = text_h.max(20.0);
                let width = 16.0 + 8.0 + text_w + if self.horizontal { 16.0 } else { 0.0 };
                let sense = if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, row_h), sense);
                let selected = value == self.value;
                if response.clicked() && enabled && !selected {
                    *self.value = value.clone();
                    changed = true;
                    response.mark_changed();
                }
                let hovered = enabled && response.hovered();
                let circle = egui::Rect::from_center_size(
                    egui::Pos2::new(rect.left() + 8.0, rect.center().y),
                    Vec2::splat(16.0),
                );
                let painter = ui.painter();
                let select_t = if enabled {
                    motion::toggle(
                        ui.ctx(),
                        response.id.with("selected"),
                        selected,
                        theme.motion.control,
                    )
                } else {
                    f32::from(selected)
                };
                let hover_t = if enabled {
                    motion::hover(
                        ui.ctx(),
                        response.id.with("hover"),
                        hovered && !selected,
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
                let base = if enabled {
                    crate::core::mix(palette.bg_base, palette.accent_fill, select_t)
                } else {
                    crate::core::mix(
                        paint::dim(palette.bg_base),
                        paint::dim(palette.accent_fill),
                        select_t,
                    )
                };
                painter.circle_filled(circle.center(), 8.0, base);
                if hover_t > 0.0 {
                    painter.circle_filled(
                        circle.center(),
                        8.0,
                        paint::fade(palette.surface_inset, hover_t * (1.0 - press_t)),
                    );
                }
                if press_t > 0.0 {
                    painter.circle_filled(
                        circle.center(),
                        8.0,
                        paint::fade(palette.surface_inset_hover, press_t),
                    );
                }
                let ring_color = if enabled {
                    crate::core::mix(palette.border_strong, palette.accent_fill, select_t)
                } else {
                    paint::dim(palette.border_strong)
                };
                painter.circle_stroke(circle.center(), 7.5, Stroke::new(1.0, ring_color));
                if select_t > 0.0 {
                    let dot = if enabled {
                        palette.switch_thumb
                    } else {
                        paint::dim(palette.switch_thumb)
                    };
                    painter.circle_filled(
                        circle.center(),
                        3.0 * select_t,
                        paint::fade(dot, select_t),
                    );
                }
                if crate::focus::ring_visible(ui, enabled && response.has_focus()) {
                    painter.circle_stroke(
                        circle.center(),
                        9.0,
                        Stroke::new(spec::control::FOCUS_WIDTH, palette.focus_ring),
                    );
                }
                let top = rect.center().y - text_h / 2.0;
                painter.galley(
                    egui::Pos2::new(circle.right() + 8.0, top),
                    galley,
                    label_ink,
                );
                if let Some(description) = description {
                    painter.galley(
                        egui::Pos2::new(circle.right() + 8.0, top + label_h + 4.0),
                        description,
                        if enabled {
                            palette.label_secondary
                        } else {
                            paint::dim(palette.label_secondary)
                        },
                    );
                }
                response.widget_info(|| {
                    WidgetInfo::selected(egui::Role::RadioButton, enabled, selected, *label)
                });
                if enabled {
                    response.on_hover_cursor(CursorIcon::PointingHand);
                }
                if self.horizontal {
                    ui.add_space(16.0);
                } else {
                    ui.add_space(8.0);
                }
            }
        };
        let id_salt = self.id_salt;
        if self.horizontal {
            ui.push_id(id_salt, |ui| ui.horizontal(|ui| draw(ui)));
        } else {
            ui.push_id(id_salt, |ui| ui.vertical(|ui| draw(ui)));
        }
        changed
    }
}
