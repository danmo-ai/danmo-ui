//! Text inputs, checkboxes, switches and selects.

use egui::{
    Color32, CursorIcon, Response, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2,
    WidgetInfo,
};

use danmo_ui_core::{spec, Icon, TextRole};

use crate::{motion, paint, theme};

/// A v2 form field: a 13/530 label, the control, and an 11/440 hint or
/// error line, 8 pt apart (`field-v2.css`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Field<'a> {
    label: Option<&'a str>,
    hint: Option<&'a str>,
    error: Option<&'a str>,
    info: Option<&'a str>,
    required: bool,
}

impl<'a> Field<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    /// A helper line shown when there is no error.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Replaces the hint and marks the control invalid.
    pub fn error(mut self, error: &'a str) -> Self {
        self.error = Some(error);
        self
    }

    /// An info glyph after the label, with a tooltip.
    pub fn info(mut self, info: &'a str) -> Self {
        self.info = Some(info);
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn show<R>(self, ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
        let theme = theme(ui.ctx());
        field_chrome(
            ui,
            &theme,
            self.label,
            self.hint,
            self.error,
            self.info,
            self.required,
            content,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn field_chrome<R>(
    ui: &mut Ui,
    theme: &danmo_ui_core::Theme,
    label: Option<&str>,
    hint: Option<&str>,
    error: Option<&str>,
    info: Option<&str>,
    required: bool,
    content: impl FnOnce(&mut Ui) -> R,
) -> R {
    if label.is_none() && hint.is_none() && error.is_none() && info.is_none() && !required {
        return content(ui);
    }
    let mut out = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if label.is_some() || info.is_some() || required {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if let Some(label) = label {
                    ui.label(
                        egui::RichText::new(label)
                            .font(theme.medium_font(spec::UI.size))
                            .color(theme.palette.label_primary),
                    );
                }
                if required {
                    ui.label(
                        egui::RichText::new("*")
                            .font(theme.medium_font(spec::UI.size))
                            .color(theme.palette.danger),
                    );
                }
                if let Some(info) = info {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                    Icon::Info.paint(ui.painter(), rect.shrink(2.0), theme.palette.label_tertiary);
                    crate::tooltip::Tooltip::new(info).show(&response);
                }
            });
            ui.add_space(8.0);
        }
        out = Some(content(ui));
        if let Some(error) = error {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(error)
                    .font(egui::FontId::proportional(spec::UI_MICRO.size))
                    .color(theme.palette.danger),
            );
        } else if let Some(hint) = hint {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(hint)
                    .font(egui::FontId::proportional(spec::UI_MICRO.size))
                    .color(theme.palette.label_secondary),
            );
        }
    });
    out.expect("field content")
}

/// A labelled text field, following `text-input-v2.css`.
pub struct TextInput<'a> {
    value: &'a mut String,
    label: Option<&'a str>,
    hint: Option<&'a str>,
    error: Option<&'a str>,
    info: Option<&'a str>,
    icon: Option<Icon>,
    mono: bool,
    width: Option<f32>,
    multiline: bool,
    rows: usize,
    enabled: bool,
    clearable: bool,
    large: bool,
    required: bool,
    a11y_name: Option<&'a str>,
    placeholder: Option<&'a str>,
    id_salt: Option<&'a str>,
}

impl<'a> TextInput<'a> {
    pub fn new(value: &'a mut String) -> Self {
        Self {
            value,
            label: None,
            hint: None,
            error: None,
            info: None,
            icon: None,
            mono: false,
            width: None,
            multiline: false,
            rows: 3,
            enabled: true,
            clearable: true,
            large: false,
            required: false,
            a11y_name: None,
            placeholder: None,
            id_salt: None,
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

    pub fn info(mut self, info: &'a str) -> Self {
        self.info = Some(info);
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

    /// A multi-line field. `rows` is the minimum visible line count; the
    /// field grows with its content up to `max(rows, 12)` lines.
    pub fn multiline(mut self, rows: usize) -> Self {
        self.multiline = true;
        self.rows = rows.max(1);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Show a clear button while the field has text.
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    /// The v2 large appearance (32 pt instead of 28).
    pub fn large(mut self, large: bool) -> Self {
        self.large = large;
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn accessible_name(mut self, name: &'a str) -> Self {
        self.a11y_name = Some(name);
        self
    }

    /// In-field placeholder text; unlike `hint`, it adds no external caption.
    pub fn placeholder(mut self, placeholder: &'a str) -> Self {
        self.placeholder = Some(placeholder);
        self
    }

    /// Stable id for focus tracking / keyboard navigation.
    pub fn id_salt(mut self, id_salt: &'a str) -> Self {
        self.id_salt = Some(id_salt);
        self
    }

    pub fn show(mut self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let label = self.label;
        let hint = self.hint;
        let error = self.error;
        let info = self.info;
        let required = self.required;
        field_chrome(ui, &theme, label, hint, error, info, required, |ui| {
            self.show_control(ui, &theme)
        })
    }

    fn show_control(&mut self, ui: &mut Ui, theme: &danmo_ui_core::Theme) -> Response {
        let enabled = self.enabled && ui.is_enabled();
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let lines = self
            .value
            .lines()
            .count()
            .max(self.rows)
            .clamp(1, self.rows.clamp(12, 40));
        let height = if self.multiline {
            (16.0 + lines as f32 * 18.0).max(80.0)
        } else if self.large {
            spec::control::HEIGHT_LARGE
        } else {
            spec::control::HEIGHT
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        let invalid = self.error.is_some();
        let radius = egui::CornerRadius::same(spec::control::RADIUS);

        let left = rect.left()
            + if self.icon.is_some() {
                8.0 + spec::control::ICON + 6.0
            } else {
                8.0
            };
        let show_clear = enabled && self.clearable && !self.multiline && !self.value.is_empty();
        let right = rect.right() - if show_clear { 28.0 } else { 8.0 };
        let (top, bottom) = if self.multiline {
            (rect.top() + 8.0, rect.bottom() - 8.0)
        } else {
            (rect.top() + 6.0, rect.bottom() - 6.0)
        };
        let text_rect = egui::Rect::from_min_max(
            egui::Pos2::new(left, top),
            egui::Pos2::new(right.max(left + 16.0), bottom),
        );

        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect).layout(
            if self.multiline {
                egui::Layout::top_down(egui::Align::Min)
            } else {
                egui::Layout::left_to_right(egui::Align::Center)
            },
        ));
        let font = if self.mono {
            theme.font_id(TextRole::Mono)
        } else {
            egui::FontId::proportional(spec::UI.size)
        };
        let text_color = if enabled {
            theme.palette.label_primary
        } else {
            theme.palette.label_disabled
        };
        let mut edit = if self.multiline {
            TextEdit::multiline(self.value)
                .frame(egui::Frame::NONE)
                .margin(Vec2::ZERO)
                .desired_rows(lines)
                .desired_width(f32::INFINITY)
        } else {
            TextEdit::singleline(self.value)
                .frame(egui::Frame::NONE)
                .margin(Vec2::ZERO)
                .desired_width(f32::INFINITY)
        };
        edit = edit.font(font).text_color(text_color);
        if let Some(id_salt) = self.id_salt {
            edit = edit.id_salt(id_salt);
        }
        if let Some(placeholder) = self.placeholder.or(self.hint) {
            edit = edit.hint_text(placeholder);
        }
        let hovered = enabled && response.hovered();
        let hover_t = if enabled {
            motion::hover(ui.ctx(), response.id.with("hover"), hovered)
        } else {
            0.0
        };
        let painter = ui.painter();
        if enabled {
            paint::near_shadow(painter, rect, radius, theme);
        }
        let fill = if enabled {
            theme.palette.bg_base
        } else {
            dim(theme.palette.bg_base)
        };
        painter.rect_filled(rect, radius, fill);
        if hover_t > 0.0 {
            painter.rect_filled(
                rect,
                radius,
                paint::fade(theme.palette.surface_inset, hover_t),
            );
        }
        paint::lit_top(painter, rect, radius, theme.palette.elevation_lit);

        // Add the text after the shell so its glyphs are not covered by the
        // fill (painting order is call order in egui). Multi-line values wrap
        // beyond their line count, so the editor scrolls inside the control
        // instead of painting over the widgets below it.
        let edit_response = if self.multiline {
            let scroll_id = ui.make_persistent_id((
                "danmo-textarea",
                self.id_salt,
                text_rect.left() as i32,
                text_rect.top() as i32,
            ));
            ScrollArea::vertical()
                .id_salt(scroll_id)
                .auto_shrink([false, false])
                .max_height(text_rect.height())
                .show(&mut child, |ui| ui.add_enabled(enabled, edit))
                .inner
        } else {
            child.add_enabled(enabled, edit)
        };
        let focused = enabled && (edit_response.has_focus() || response.has_focus());
        let focus_t = if enabled {
            motion::ease_bool(ui.ctx(), response.id.with("focus"), focused, 0.12)
        } else {
            0.0
        };

        if let Some(icon) = self.icon {
            icon.paint(
                painter,
                egui::Rect::from_center_size(
                    egui::Pos2::new(
                        rect.left() + 8.0 + spec::control::ICON / 2.0,
                        rect.center().y,
                    ),
                    Vec2::splat(spec::control::ICON),
                ),
                theme.palette.label_tertiary,
            );
        }

        let mut cleared = false;
        if show_clear {
            let clear_rect = egui::Rect::from_center_size(
                egui::Pos2::new(rect.right() - 5.0 - 10.0, rect.center().y),
                Vec2::splat(20.0),
            );
            let clear = ui.interact(clear_rect, response.id.with("clear"), Sense::click());
            clear.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, "清除"));
            let clear_t = motion::hover(ui.ctx(), clear.id.with("hover"), clear.hovered());
            if clear_t > 0.0 {
                painter.rect_filled(
                    clear_rect,
                    egui::CornerRadius::same(4),
                    paint::fade(theme.palette.surface_inset, clear_t),
                );
            }
            Icon::Close.paint(
                painter,
                clear_rect.shrink(5.0),
                if clear.hovered() {
                    theme.palette.label_primary
                } else {
                    theme.palette.label_tertiary
                },
            );
            if clear.clicked() {
                self.value.clear();
                cleared = true;
                edit_response.request_focus();
            }
            if clear.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }

        let stroke_color = if invalid {
            theme.palette.danger
        } else if focus_t > 0.0 {
            crate::core::mix(
                theme.palette.elevation_ring,
                theme.palette.focus_ring,
                focus_t,
            )
        } else {
            theme.palette.elevation_ring
        };
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(
                1.0,
                if enabled {
                    stroke_color
                } else {
                    dim(stroke_color)
                },
            ),
            StrokeKind::Inside,
        );

        let name = self
            .a11y_name
            .or(self.label)
            .or(self.hint)
            .or(self.placeholder)
            .unwrap_or("文本输入");
        edit_response.widget_info(|| WidgetInfo::labeled(egui::Role::TextInput, enabled, name));

        let mut response = edit_response;
        if enabled {
            response = response.on_hover_cursor(CursorIcon::Text);
        }
        if cleared || response.changed() {
            response.mark_changed();
        }
        if !enabled {
            response = response.on_hover_text("");
        }
        response
    }
}

/// A multi-line field. The auto-growing control behind `TextInput::multiline`.
pub struct TextArea<'a> {
    inner: TextInput<'a>,
}

impl<'a> TextArea<'a> {
    pub fn new(value: &'a mut String) -> Self {
        Self {
            inner: TextInput::new(value).multiline(3),
        }
    }

    pub fn rows(mut self, rows: usize) -> Self {
        self.inner = self.inner.multiline(rows);
        self
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.inner = self.inner.label(label);
        self
    }

    pub fn hint(mut self, hint: &'a str) -> Self {
        self.inner = self.inner.hint(hint);
        self
    }

    pub fn error(mut self, error: &'a str) -> Self {
        self.inner = self.inner.error(error);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.inner = self.inner.width(width);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.inner = self.inner.enabled(enabled);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        self.inner.show(ui)
    }
}

/// A disabled control is painted at 50% opacity (`button-v2` / `text-input-v2`).
fn dim(color: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (color.a() as f32 * 0.5).round() as u8,
    )
}

/// A v2 checkbox: a 16 pt box, a 13/440 label and an optional
/// 11/440 description (`checkbox-v2.css`).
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
        let label_font = egui::FontId::proportional(spec::UI.size);
        let label_ink = if enabled {
            p.label_primary
        } else {
            dim(p.label_primary)
        };
        let label = ui
            .painter()
            .layout_no_wrap(self.label.to_owned(), label_font, label_ink);
        let description = self.description.map(|description| {
            ui.painter().layout_no_wrap(
                description.to_owned(),
                egui::FontId::proportional(spec::UI_MICRO.size),
                if enabled {
                    p.label_secondary
                } else {
                    dim(p.label_secondary)
                },
            )
        });
        let text_w = label
            .size()
            .x
            .max(description.as_ref().map_or(0.0, |g| g.size().x));
        let label_h = label.size().y;
        let text_h = label_h + description.as_ref().map_or(0.0, |g| 4.0 + g.size().y);
        let box_size = 16.0;
        let gap = 8.0;
        let height = text_h.max(20.0);
        let width = box_size + gap + text_w;
        let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        if response.clicked() && enabled {
            *self.checked = !*self.checked;
            response.mark_changed();
        }
        let box_rect = egui::Rect::from_center_size(
            egui::Pos2::new(rect.left() + box_size / 2.0, rect.center().y),
            Vec2::splat(box_size),
        );
        let radius = egui::CornerRadius::same(4);
        let painter = ui.painter();
        let hovered = enabled && response.hovered();
        let hover_t = if enabled {
            motion::hover(ui.ctx(), response.id.with("hover"), hovered)
        } else {
            0.0
        };
        let checked_t = motion::toggle(ui.ctx(), response.id.with("check"), *self.checked, 0.14);
        let fill = crate::core::mix(
            if enabled { p.bg_base } else { dim(p.bg_base) },
            if enabled { p.accent } else { dim(p.accent) },
            checked_t,
        );
        painter.rect_filled(box_rect, radius, fill);
        if hover_t > 0.0 {
            painter.rect_filled(
                box_rect,
                radius,
                paint::fade(
                    p.surface_inset,
                    hover_t * if *self.checked { 0.6 } else { 1.0 },
                ),
            );
        }
        let border = crate::core::mix(
            if enabled {
                p.border_strong
            } else {
                dim(p.border_strong)
            },
            if enabled { p.accent } else { dim(p.accent) },
            checked_t,
        );
        painter.rect_stroke(
            box_rect,
            radius,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        if checked_t > 0.0 {
            let ink = if enabled {
                p.label_on_accent.gamma_multiply(checked_t)
            } else {
                dim(p.label_on_accent).gamma_multiply(checked_t)
            };
            Icon::Check.paint_with(painter, box_rect.shrink(2.5), Stroke::new(2.0, ink));
        }
        if response.has_focus() {
            painter.rect_stroke(
                box_rect.expand(1.0),
                radius,
                Stroke::new(spec::control::FOCUS_WIDTH, p.focus_ring),
                StrokeKind::Outside,
            );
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
                    dim(p.label_secondary)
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
            dim(p.label_primary)
        };
        let label = ui.painter().layout_no_wrap(
            self.label.to_owned(),
            theme.medium_font(spec::UI_COMPACT.size),
            label_ink,
        );
        let description = self.description.map(|description| {
            ui.painter().layout_no_wrap(
                description.to_owned(),
                egui::FontId::proportional(spec::UI_MICRO.size),
                if enabled {
                    p.label_secondary
                } else {
                    dim(p.label_secondary)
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
        let (rect, mut response) =
            ui.allocate_exact_size(Vec2::new(track.x + gap + text_w, height), Sense::click());
        if response.clicked() && enabled {
            *self.on = !*self.on;
            response.mark_changed();
        }
        let track_rect = egui::Rect::from_center_size(
            egui::Pos2::new(rect.left() + track.x / 2.0, rect.center().y),
            track,
        );
        let t = motion::ease_bool(ui.ctx(), response.id.with("on"), *self.on, 0.16);
        let hovered = enabled && response.hovered();
        let hover_t = if enabled {
            motion::hover(ui.ctx(), response.id.with("hover"), hovered)
        } else {
            0.0
        };
        let press_t = if enabled {
            motion::press(
                ui.ctx(),
                response.id.with("press"),
                response.is_pointer_button_down_on(),
            )
        } else {
            0.0
        };
        let radius = egui::CornerRadius::same(4);
        let painter = ui.painter();
        let off = if enabled {
            p.fill_tertiary
        } else {
            dim(p.fill_tertiary)
        };
        let on_mix = if enabled { t } else { 0.5 * t };
        let track_fill =
            crate::core::mix(off, if enabled { p.accent } else { dim(p.accent) }, on_mix);
        painter.rect_filled(track_rect, radius, track_fill);
        if hover_t > 0.0 {
            painter.rect_filled(track_rect, radius, paint::fade(p.surface_inset, hover_t));
        }
        if press_t > 0.0 {
            painter.rect_filled(
                track_rect,
                radius,
                paint::fade(p.surface_inset_hover, press_t * 0.6),
            );
        }
        paint::sheen(painter, track_rect, radius, p.elevation_lit, 6.0);
        painter.rect_stroke(
            track_rect,
            radius,
            Stroke::new(
                1.0,
                if enabled {
                    p.elevation_ring
                } else {
                    dim(p.elevation_ring)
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
                dim(p.switch_thumb)
            },
        );
        if enabled {
            paint::sheen(painter, knob_rect, knob_radius, p.elevation_lit, 6.0);
        }
        painter.rect_stroke(
            knob_rect,
            knob_radius,
            Stroke::new(1.0, p.elevation_ring),
            StrokeKind::Inside,
        );
        if response.has_focus() {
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
                    dim(p.label_secondary)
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

/// An inline editor, following rune's inline input: a 28 pt shell with an
/// optional prefix block and a bare 13/440 field.
pub struct InlineInput<'a> {
    id_salt: &'a str,
    value: &'a mut String,
    prefix: Option<&'a str>,
    width: Option<f32>,
    enabled: bool,
}

impl<'a> InlineInput<'a> {
    pub fn new(id_salt: &'a str, value: &'a mut String) -> Self {
        Self {
            id_salt,
            value,
            prefix: None,
            width: None,
            enabled: true,
        }
    }

    pub fn prefix(mut self, prefix: &'a str) -> Self {
        self.prefix = Some(prefix);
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
        let p = &theme.palette;
        let enabled = self.enabled && ui.is_enabled();
        let width = self.width.unwrap_or(280.0);
        let height = 28.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        let font = egui::FontId::proportional(spec::UI.size);
        let prefix_w = self.prefix.map_or(0.0, |prefix| {
            let g = ui
                .painter()
                .layout_no_wrap(prefix.to_owned(), font.clone(), p.label_secondary);
            (g.size().x + 16.0).max(40.0)
        });
        let field_left = rect.left() + prefix_w + if self.prefix.is_some() { 1.0 } else { 0.0 };
        let text_rect = egui::Rect::from_min_max(
            egui::Pos2::new(field_left + 8.0, rect.top() + 6.0),
            egui::Pos2::new(rect.right() - 8.0, rect.bottom() - 6.0),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(text_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let mut edit = TextEdit::singleline(self.value)
            .id_salt(self.id_salt)
            .frame(egui::Frame::NONE)
            .margin(Vec2::ZERO)
            .desired_width(f32::INFINITY)
            .font(font.clone())
            .text_color(if enabled {
                p.label_primary
            } else {
                p.label_disabled
            });
        edit = edit.hint_text("");
        let hovered = enabled && response.hovered();
        let hover_t = if enabled {
            motion::hover(ui.ctx(), response.id.with("hover"), hovered)
        } else {
            0.0
        };
        let painter = ui.painter();
        let radius = egui::CornerRadius::same(spec::control::RADIUS);
        if enabled {
            paint::near_shadow(painter, rect, radius, &theme);
        }
        painter.rect_filled(rect, radius, p.bg_base);
        if hover_t > 0.0 {
            painter.rect_filled(rect, radius, paint::fade(p.surface_inset, hover_t));
        }
        paint::lit_top(painter, rect, radius, p.elevation_lit);
        let edit_response = child.add_enabled(enabled, edit);
        let focused = enabled && edit_response.has_focus();
        let focus_t = if enabled {
            motion::ease_bool(ui.ctx(), response.id.with("focus"), focused, 0.12)
        } else {
            0.0
        };
        if let Some(prefix) = self.prefix {
            let prefix_rect = egui::Rect::from_min_max(
                rect.min,
                egui::pos2(rect.left() + prefix_w, rect.bottom()),
            );
            painter.rect_filled(prefix_rect, radius, p.bg_base);
            let g = painter.layout_no_wrap(prefix.to_owned(), font, p.label_secondary);
            painter.galley(
                egui::Pos2::new(
                    prefix_rect.left() + 8.0,
                    prefix_rect.center().y - g.size().y / 2.0,
                ),
                g,
                p.label_secondary,
            );
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(rect.left() + prefix_w, rect.top()),
                    egui::pos2(rect.left() + prefix_w + 1.0, rect.bottom()),
                ),
                egui::CornerRadius::ZERO,
                p.border_subtle,
            );
        }
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(
                1.0,
                if focus_t > 0.0 {
                    crate::core::mix(p.elevation_ring, p.focus_ring, focus_t)
                } else {
                    p.elevation_ring
                },
            ),
            StrokeKind::Inside,
        );
        edit_response
            .widget_info(|| WidgetInfo::labeled(egui::Role::TextInput, enabled, "行内输入"));
        let mut response = response;
        if enabled {
            response = response.on_hover_cursor(CursorIcon::Text);
        }
        if edit_response.changed() {
            response.mark_changed();
        }
        response
    }
}

/// A labelled dropdown, following the reference select list and trigger
/// math (`popup/menu.rs`, `composer/mod.rs`).
pub struct Select<'a, T> {
    value: &'a mut T,
    options: &'a [(T, &'a str)],
    label: Option<&'a str>,
    width: f32,
    id_salt: &'a str,
    ghost: bool,
}

impl<'a, T: Clone + PartialEq> Select<'a, T> {
    pub fn new(id_salt: &'a str, value: &'a mut T, options: &'a [(T, &'a str)]) -> Self {
        Self {
            value,
            options,
            label: None,
            width: 280.0,
            id_salt,
            ghost: false,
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

    /// Borderless, low-chrome trigger for dense toolbars / composer trays,
    /// matching the reference 28 pt ghost pill.
    pub fn ghost(mut self, ghost: bool) -> Self {
        self.ghost = ghost;
        self
    }

    pub fn show(mut self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let label = self.label;
        field_chrome(ui, &theme, label, None, None, None, false, |ui| {
            self.show_control(ui, &theme)
        })
    }

    fn show_control(&mut self, ui: &mut Ui, theme: &danmo_ui_core::Theme) -> Response {
        let p = &theme.palette;
        let current = self
            .options
            .iter()
            .find(|(value, _)| value == self.value)
            .map(|(_, label)| *label)
            .unwrap_or("—");
        let mut changed = false;
        let inline = self.ghost;
        // The reference composer ghost: 28 tall, 6 corners, 11 / 7 in, 4 gap, 16 chevron.
        // The boxed form control uses the same shell as its 28 pt TextInput.
        let (height, radius, pad_l, pad_r, gap, chevron) = if inline {
            (28.0, 6, 11.0, 7.0, 4.0, 16.0)
        } else {
            (28.0, 6, 8.0, 6.0, 4.0, 20.0)
        };
        let font = egui::FontId::proportional(spec::UI.size);
        let text_color = if inline {
            p.label_secondary
        } else {
            p.label_primary
        };
        let galley = ui
            .painter()
            .layout_no_wrap(current.to_owned(), font, text_color);
        let natural = pad_l + galley.size().x + gap + chevron + pad_r;
        let width = if inline {
            natural
        } else {
            self.width.max(natural)
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        let popup_id = ui.make_persistent_id((self.id_salt, "select-popup"));
        // Spec §2.6: every interactive control carries an accessible name; the
        // closed trigger reads its label, falling back to the selected value.
        let accessible_name = self.label.unwrap_or(current).to_owned();
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, accessible_name.clone())
        });
        let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
        let hovered = response.hovered();
        let hover_t = motion::hover(ui.ctx(), response.id.with("hover"), hovered);
        let open_t = motion::ease_bool(ui.ctx(), popup_id.with("open"), open, 0.14);
        let painter = ui.painter();
        let corners = egui::CornerRadius::same(radius);
        if inline {
            if hover_t > 0.0 {
                painter.rect_filled(
                    rect,
                    corners,
                    paint::fade(p.surface_inset, hover_t * (1.0 - open_t)),
                );
            }
            if open_t > 0.0 {
                painter.rect_filled(rect, corners, paint::fade(p.surface_inset_hover, open_t));
            }
        } else {
            paint::near_shadow(painter, rect, corners, theme);
            painter.rect_filled(rect, corners, p.bg_base);
            if hover_t > 0.0 {
                painter.rect_filled(rect, corners, paint::fade(p.surface_inset, hover_t));
            }
            paint::lit_top(painter, rect, corners, p.elevation_lit);
            painter.rect_stroke(
                rect,
                corners,
                Stroke::new(1.0, p.elevation_ring),
                StrokeKind::Inside,
            );
        }
        let focus_t = motion::ease_bool(
            ui.ctx(),
            response.id.with("focus"),
            response.has_focus() && !open,
            0.12,
        );
        if focus_t > 0.0 {
            painter.rect_stroke(
                rect,
                corners,
                Stroke::new(
                    if inline { 1.5 } else { 1.0 },
                    paint::fade(p.focus_ring, focus_t),
                ),
                StrokeKind::Inside,
            );
        }
        painter.galley(
            egui::Pos2::new(rect.left() + pad_l, rect.center().y - galley.size().y / 2.0),
            galley,
            text_color,
        );
        let chevron_rect = egui::Rect::from_center_size(
            egui::Pos2::new(rect.right() - pad_r - chevron / 2.0, rect.center().y),
            Vec2::splat(chevron),
        );
        Icon::ChevronDown.paint_rotated(
            painter,
            chevron_rect.shrink(if inline { 1.0 } else { 2.0 }),
            crate::core::mix(p.label_secondary, p.label_primary, open_t),
            open_t * std::f32::consts::PI,
        );

        // The reference select content: layer-01, radius 8 (4 inset + 4 row), 4 in,
        // rows 2 apart, 28 tall, at most 192 tall, right-aligned to the trigger.
        let frame = egui::Frame::new()
            .fill(p.bg_base)
            .stroke(Stroke::new(1.0, p.elevation_ring))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::same(4))
            .shadow(egui::epaint::Shadow {
                offset: [0, 8],
                blur: 16,
                spread: 0,
                color: p.shadow_far,
            });
        let option_font = egui::FontId::proportional(spec::UI.size);
        let longest = self
            .options
            .iter()
            .map(|(_, label)| {
                ui.painter()
                    .layout_no_wrap((*label).to_owned(), option_font.clone(), p.label_primary)
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max);
        let popup_width = (longest + 12.0 + 24.0 + 14.0)
            .clamp(160.0, 360.0)
            .max(width);
        let appear_id = popup_id.with("appear");
        if !open {
            motion::forget(ui.ctx(), appear_id);
        }
        egui::Popup::menu(&response)
            .id(popup_id)
            .width(popup_width)
            .gap(2.0)
            .align(egui::RectAlign::BOTTOM_END)
            .frame(frame)
            .show(|ui| {
                let appear = motion::appear(ui.ctx(), appear_id, motion::OVERLAY_SECONDS);
                ui.set_opacity(appear);
                ui.spacing_mut().item_spacing.y = 2.0;
                egui::ScrollArea::vertical()
                    .max_height(192.0)
                    .show(ui, |ui| {
                        for (value, label) in self.options {
                            // Floating scrollbar overlays the right edge; keep rows clear.
                            let row_w = (ui.available_width() - 8.0).max(48.0);
                            let (row_rect, row) =
                                ui.allocate_exact_size(Vec2::new(row_w, 28.0), Sense::click());
                            let row_hover =
                                motion::hover(ui.ctx(), row.id.with("hover"), row.hovered());
                            if row_hover > 0.0 {
                                ui.painter().rect_filled(
                                    row_rect,
                                    egui::CornerRadius::same(4),
                                    paint::fade(p.row_active, row_hover),
                                );
                            }
                            let selected = value == self.value;
                            let row_galley = crate::list::truncate_galley(
                                ui.painter(),
                                label,
                                &option_font,
                                p.label_primary,
                                (row_w - 12.0 - 24.0).max(24.0),
                            );
                            ui.painter().galley(
                                egui::Pos2::new(
                                    row_rect.left() + 12.0,
                                    row_rect.center().y - row_galley.size().y / 2.0,
                                ),
                                row_galley,
                                p.label_primary,
                            );
                            if selected {
                                Icon::Check.paint(
                                    ui.painter(),
                                    egui::Rect::from_center_size(
                                        egui::Pos2::new(
                                            row_rect.right() - 6.0 - 8.0,
                                            row_rect.center().y,
                                        ),
                                        Vec2::splat(16.0),
                                    ),
                                    p.label_primary,
                                );
                            }
                            row.widget_info(|| {
                                WidgetInfo::selected(egui::Role::Button, true, selected, *label)
                            });
                            if row.clicked() {
                                if !selected {
                                    *self.value = value.clone();
                                    changed = true;
                                }
                                ui.close();
                            }
                        }
                    });
            });

        let mut response = response;
        response.widget_info(|| {
            let mut info = WidgetInfo::new(egui::Role::ComboBox);
            info.enabled = true;
            info.current_text_value = Some(current.to_owned());
            info
        });
        response = response.accessible_name(self.label.unwrap_or(current));
        if changed {
            response.mark_changed();
        }
        response
    }
}
