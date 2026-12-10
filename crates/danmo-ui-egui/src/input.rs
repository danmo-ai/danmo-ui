//! Text inputs, checkboxes, switches and selects.

use egui::{
    Color32, CornerRadius, CursorIcon, Response, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2,
    WidgetInfo,
};

use danmo_ui_core::{Icon, TextRole};

use crate::{rich_text, theme};

/// Label + framed text field + optional hint/error.
pub struct TextInput<'a> {
    value: &'a mut String,
    label: Option<&'a str>,
    hint: Option<&'a str>,
    error: Option<&'a str>,
    icon: Option<Icon>,
    mono: bool,
    width: Option<f32>,
    multiline: bool,
    rows: usize,
    enabled: bool,
    clearable: bool,
    a11y_name: Option<&'a str>,
}

impl<'a> TextInput<'a> {
    pub fn new(value: &'a mut String) -> Self {
        Self {
            value,
            label: None,
            hint: None,
            error: None,
            icon: None,
            mono: false,
            width: None,
            multiline: false,
            rows: 4,
            enabled: true,
            clearable: true,
            a11y_name: None,
        }
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    pub fn error(mut self, error: &'a str) -> Self {
        self.error = Some(error);
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn multiline(mut self, rows: usize) -> Self {
        self.multiline = true;
        self.rows = rows;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Show a clear button while the field has text. On by default for single-line
    /// fields; the button keeps focus in the field after emptying it.
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    /// Accessible name for inputs that are labelled by a surrounding row.
    pub fn accessible_name(mut self, name: &'a str) -> Self {
        self.a11y_name = Some(name);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        if let Some(width) = self.width {
            ui.set_width(width);
        }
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

        let border = if self.error.is_some() {
            theme.palette.danger_border
        } else {
            theme.palette.border_subtle
        };
        let frame = egui::Frame::new()
            .fill(if enabled {
                theme.palette.fill_secondary
            } else {
                theme.palette.surface_inset
            })
            .stroke(Stroke::new(1.0, border))
            .corner_radius(CornerRadius::same(theme.radius.input))
            .inner_margin(egui::Margin::symmetric(
                10,
                if self.multiline { 8 } else { 7 },
            ));

        let font = if self.mono {
            theme.font_id(TextRole::Mono)
        } else {
            theme.font_id(TextRole::Body)
        };

        // Reserve the clear button's slot up front so the text area does not jump
        // when the first character arrives. Multi-line fields keep the full width.
        let clear_slot = if self.clearable && !self.multiline {
            22.0
        } else {
            0.0
        };
        let mut cleared = false;

        let frame_response = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Keep the leading icon and the trailing clear button in a
            // predictable order even when the field sits in an RTL row. Use a
            // row-sized region; `with_layout` would stretch to the full height.
            let row = Vec2::new(ui.available_width(), ui.spacing().interact_size.y);
            ui.allocate_ui_with_layout(
                row,
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    if let Some(icon) = self.icon {
                        let icon_rect = egui::Rect::from_center_size(
                            egui::Pos2::new(ui.cursor().min.x + 8.0, ui.cursor().min.y + 9.0),
                            Vec2::splat(14.0),
                        );
                        icon.paint(ui.painter(), icon_rect, theme.palette.label_tertiary);
                        ui.add_space(20.0);
                    }
                    let edit_width = if clear_slot > 0.0 {
                        (ui.available_width() - clear_slot).max(24.0)
                    } else {
                        f32::INFINITY
                    };
                    let mut edit = TextEdit::singleline(self.value)
                        .frame(egui::Frame::NONE)
                        .font(font.clone())
                        .text_color(if enabled {
                            theme.palette.label_primary
                        } else {
                            theme.palette.label_disabled
                        })
                        .desired_width(edit_width)
                        .margin(Vec2::ZERO)
                        .align(egui::Align2::LEFT_CENTER);
                    if self.multiline {
                        edit = TextEdit::multiline(self.value)
                            .frame(egui::Frame::NONE)
                            .font(font)
                            .text_color(if enabled {
                                theme.palette.label_primary
                            } else {
                                theme.palette.label_disabled
                            })
                            .desired_width(f32::INFINITY)
                            .desired_rows(self.rows)
                            .margin(Vec2::ZERO);
                    }
                    if let Some(hint) = self.hint {
                        edit = edit.hint_text(hint);
                    }
                    let edit_response = ui.add_enabled(enabled, edit);

                    if clear_slot > 0.0 && enabled && !self.value.is_empty() {
                        let (clear_rect, clear_response) =
                            ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                        let hovered = clear_response.hovered();
                        if hovered {
                            ui.painter().rect_filled(
                                clear_rect,
                                CornerRadius::same(theme.radius.button),
                                theme.palette.surface_inset_hover,
                            );
                        }
                        Icon::Close.paint(
                            ui.painter(),
                            clear_rect.shrink(4.0),
                            if hovered {
                                theme.palette.label_primary
                            } else {
                                theme.palette.label_tertiary
                            },
                        );
                        let clear_response = clear_response
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("清除");
                        clear_response
                            .widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, "清除"));
                        if clear_response.clicked() {
                            self.value.clear();
                            cleared = true;
                            edit_response.request_focus();
                        }
                    }
                    edit_response
                },
            )
            .inner
        });

        let mut response = frame_response.inner;
        let rect = frame_response.response.rect;
        let frame_hovered = frame_response.response.hovered();
        let painter = ui.painter();
        if cleared {
            response.mark_changed();
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(1.5),
                CornerRadius::same(theme.radius.input),
                Stroke::new(1.5, theme.palette.focus_ring),
                StrokeKind::Outside,
            );
        } else if frame_hovered || response.hovered() {
            painter.rect_stroke(
                rect,
                CornerRadius::same(theme.radius.input),
                Stroke::new(1.0, theme.palette.border_strong),
                StrokeKind::Inside,
            );
        }

        if let Some(name) = self.a11y_name.or(self.label).or(self.hint) {
            response = response.accessible_name(name);
        }

        if let Some(error) = self.error {
            ui.add_space(4.0);
            let color = theme.palette.danger;
            ui.label(egui::RichText::new(error).size(12.0).color(color));
        }
        response
    }
}

/// A checkbox with a label.
pub struct Checkbox<'a> {
    checked: &'a mut bool,
    label: &'a str,
    enabled: bool,
}

impl<'a> Checkbox<'a> {
    pub fn new(checked: &'a mut bool, label: &'a str) -> Self {
        Self {
            checked,
            label,
            enabled: true,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let enabled = self.enabled && ui.is_enabled();
        let font = theme.font_id(TextRole::Nav);
        let galley = ui.painter().layout_no_wrap(
            self.label.to_owned(),
            font,
            if enabled {
                theme.palette.label_primary
            } else {
                theme.palette.label_disabled
            },
        );
        let box_size = 16.0;
        let gap = 8.0;
        let width = box_size + gap + galley.size().x;
        let height = 22.0_f32.max(galley.size().y);
        let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        if response.clicked() && enabled {
            *self.checked = !*self.checked;
            response.mark_changed();
        }
        let box_rect = egui::Rect::from_center_size(
            egui::Pos2::new(rect.left() + box_size / 2.0, rect.center().y),
            Vec2::splat(box_size),
        );
        let radius = CornerRadius::same(4);
        let painter = ui.painter();
        let hovered = enabled && response.hovered();
        if *self.checked {
            painter.rect_filled(
                box_rect,
                radius,
                if enabled {
                    theme.palette.accent
                } else {
                    theme.palette.fill_tertiary
                },
            );
            Icon::Check.paint_with(
                painter,
                box_rect.shrink(2.5),
                Stroke::new(
                    2.0,
                    if enabled {
                        theme.palette.label_on_accent
                    } else {
                        theme.palette.label_disabled
                    },
                ),
            );
        } else {
            painter.rect_filled(box_rect, radius, theme.palette.fill_secondary);
            painter.rect_stroke(
                box_rect,
                radius,
                Stroke::new(
                    1.0,
                    if hovered {
                        theme.palette.border_strong
                    } else {
                        theme.palette.border
                    },
                ),
                StrokeKind::Inside,
            );
        }
        if response.has_focus() {
            painter.rect_stroke(
                box_rect.expand(2.0),
                radius,
                Stroke::new(1.5, theme.palette.focus_ring),
                StrokeKind::Outside,
            );
        }
        painter.galley(
            egui::Pos2::new(
                box_rect.right() + gap,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            theme.palette.label_primary,
        );
        if enabled {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        let checked = *self.checked;
        response.widget_info(|| {
            WidgetInfo::selected(egui::Role::CheckBox, enabled, checked, self.label)
        });
        response
    }
}

/// An iOS-style switch.
pub struct Switch<'a> {
    on: &'a mut bool,
    label: &'a str,
    enabled: bool,
}

impl<'a> Switch<'a> {
    pub fn new(on: &'a mut bool, label: &'a str) -> Self {
        Self {
            on,
            label,
            enabled: true,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let enabled = self.enabled && ui.is_enabled();
        let font = theme.font_id(TextRole::Nav);
        let galley = ui.painter().layout_no_wrap(
            self.label.to_owned(),
            font,
            if enabled {
                theme.palette.label_primary
            } else {
                theme.palette.label_disabled
            },
        );
        let track = Vec2::new(34.0, 20.0);
        let gap = 9.0;
        let height = 24.0_f32.max(galley.size().y);
        let (rect, mut response) = ui.allocate_exact_size(
            Vec2::new(track.x + gap + galley.size().x, height),
            Sense::click(),
        );
        if response.clicked() && enabled {
            *self.on = !*self.on;
            response.mark_changed();
        }
        let track_rect = egui::Rect::from_center_size(
            egui::Pos2::new(rect.left() + track.x / 2.0, rect.center().y),
            track,
        );
        let t = ui
            .ctx()
            .animate_bool_with_time(response.id, *self.on, theme.motion.fast);
        let radius = CornerRadius::same(theme.radius.pill);
        let painter = ui.painter();
        let off = Color32::from_rgba_unmultiplied(
            theme.palette.label_primary.r(),
            theme.palette.label_primary.g(),
            theme.palette.label_primary.b(),
            40,
        );
        let fill = crate::core::mix(off, theme.palette.accent, t);
        painter.rect_filled(
            track_rect,
            radius,
            if enabled {
                fill
            } else {
                theme.palette.fill_tertiary
            },
        );
        let knob_radius = 8.0;
        let travel = track_rect.width() - 2.0 * (knob_radius + 2.0);
        let knob_x = track_rect.left() + 2.0 + knob_radius + travel * t;
        painter.circle_filled(
            egui::Pos2::new(knob_x, track_rect.center().y),
            knob_radius,
            if enabled {
                Color32::WHITE
            } else {
                theme.palette.label_disabled
            },
        );
        if response.has_focus() {
            painter.rect_stroke(
                track_rect.expand(2.0),
                radius,
                Stroke::new(1.5, theme.palette.focus_ring),
                StrokeKind::Outside,
            );
        }
        painter.galley(
            egui::Pos2::new(
                track_rect.right() + gap,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            theme.palette.label_primary,
        );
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

/// A labelled dropdown. Selecting an option marks the response changed.
pub struct Select<'a, T> {
    value: &'a mut T,
    options: &'a [(T, &'a str)],
    label: Option<&'a str>,
    width: f32,
    id_salt: &'a str,
}

impl<'a, T: Clone + PartialEq> Select<'a, T> {
    pub fn new(id_salt: &'a str, value: &'a mut T, options: &'a [(T, &'a str)]) -> Self {
        Self {
            value,
            options,
            label: None,
            width: 220.0,
            id_salt,
        }
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        if let Some(label) = self.label {
            ui.label(rich_text(
                &theme,
                TextRole::Caption,
                theme.palette.label_secondary,
                label,
            ));
            ui.add_space(4.0);
        }
        let current = self
            .options
            .iter()
            .find(|(value, _)| value == self.value)
            .map(|(_, label)| *label)
            .unwrap_or("—");
        let mut changed = false;
        let response = egui::ComboBox::from_id_salt(self.id_salt)
            .width(self.width)
            .selected_text(rich_text(
                &theme,
                TextRole::Body,
                theme.palette.label_primary,
                current,
            ))
            .show_ui(ui, |ui| {
                for (value, label) in self.options {
                    if ui
                        .selectable_label(
                            value == self.value,
                            rich_text(&theme, TextRole::Body, theme.palette.label_primary, *label),
                        )
                        .clicked()
                    {
                        *self.value = value.clone();
                        changed = true;
                    }
                }
            })
            .response;
        let mut response = response;
        response = response.accessible_name(self.label.unwrap_or(current));
        if changed {
            response.mark_changed();
        }
        response
    }
}
