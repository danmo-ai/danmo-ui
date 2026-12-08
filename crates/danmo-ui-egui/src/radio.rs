//! Radio group.

use egui::{CursorIcon, Sense, Stroke, Ui, Vec2, WidgetInfo};

use danmo_ui_core::TextRole;

use crate::{rich_text, theme};

pub struct RadioGroup<'a, T> {
    id_salt: &'a str,
    value: &'a mut T,
    options: &'a [(T, &'a str)],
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
            horizontal: false,
            label: None,
            enabled: true,
        }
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
        if let Some(label) = self.label {
            ui.label(rich_text(
                &theme,
                TextRole::Caption,
                theme.palette.label_secondary,
                label,
            ));
            ui.add_space(4.0);
        }
        let mut changed = false;
        let mut draw = |ui: &mut Ui| {
            for (index, (value, label)) in self.options.iter().enumerate() {
                let font = theme.font_id(TextRole::Nav);
                let galley = ui.painter().layout_no_wrap(
                    (*label).to_owned(),
                    font,
                    theme.palette.label_primary,
                );
                let width = 20.0 + 8.0 + galley.size().x + if self.horizontal { 14.0 } else { 0.0 };
                let (rect, mut response) =
                    ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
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
                painter.circle_filled(
                    circle.center(),
                    8.0,
                    if enabled {
                        theme.palette.fill_secondary
                    } else {
                        theme.palette.surface_inset
                    },
                );
                painter.circle_stroke(
                    circle.center(),
                    8.0,
                    Stroke::new(
                        1.0,
                        if hovered {
                            theme.palette.border_strong
                        } else {
                            theme.palette.border
                        },
                    ),
                );
                if selected {
                    painter.circle_filled(
                        circle.center(),
                        4.5,
                        if enabled {
                            theme.palette.accent
                        } else {
                            theme.palette.label_quaternary
                        },
                    );
                }
                if response.has_focus() {
                    painter.circle_stroke(
                        circle.center(),
                        10.0,
                        Stroke::new(1.5, theme.palette.focus_ring),
                    );
                }
                painter.galley(
                    egui::Pos2::new(
                        circle.right() + 8.0,
                        rect.center().y - galley.size().y / 2.0,
                    ),
                    galley,
                    theme.palette.label_primary,
                );
                response.widget_info(|| {
                    WidgetInfo::selected(egui::Role::RadioButton, enabled, selected, *label)
                });
                if enabled {
                    response.on_hover_cursor(CursorIcon::PointingHand);
                }
                if self.horizontal {
                    ui.add_space(14.0);
                }
                let _ = index;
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
