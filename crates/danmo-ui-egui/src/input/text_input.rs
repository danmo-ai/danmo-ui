use egui::{
    CursorIcon, Response, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo,
};

use danmo_ui_core::{spec, Icon, TextRole};

use super::field::field_chrome;
use crate::{motion, paint, theme};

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
    password: bool,
    quiet: bool,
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
            password: false,
            quiet: false,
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

    /// Mask a single-line secret such as an API key or channel token.
    pub fn password(mut self, password: bool) -> Self {
        self.password = password;
        self
    }

    /// Quiet search/filter chrome: an inset fill and hairline instead of the
    /// elevated form-field shell. Focus feedback remains unchanged.
    pub fn quiet(mut self, quiet: bool) -> Self {
        self.quiet = quiet;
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
            theme.font_id(TextRole::Body)
        };
        let text_color = if enabled {
            theme.palette.label_primary
        } else {
            paint::dim(theme.palette.label_primary)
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
        if self.password && !self.multiline {
            edit = edit.password(true);
        }
        if let Some(id_salt) = self.id_salt {
            edit = edit.id_salt(id_salt);
        }
        if let Some(placeholder) = self.placeholder.or(self.hint) {
            edit = edit.hint_text(placeholder);
        }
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
        let painter = ui.painter();
        if enabled && !self.quiet {
            paint::near_shadow(painter, rect, radius, theme);
        }
        let fill = if self.quiet {
            theme.palette.surface_inset
        } else {
            theme.palette.bg_base
        };
        painter.rect_filled(rect, radius, if enabled { fill } else { paint::dim(fill) });
        if hover_t > 0.0 {
            painter.rect_filled(
                rect,
                radius,
                paint::fade(theme.palette.surface_inset, hover_t),
            );
        }
        if enabled && !self.quiet {
            paint::lit_top_for_theme(theme, painter, rect, radius, theme.palette.elevation_lit);
        }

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
            motion::ease_bool(
                ui.ctx(),
                response.id.with("focus"),
                focused,
                theme.motion.fast,
            )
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
                if enabled {
                    theme.palette.label_tertiary
                } else {
                    paint::dim(theme.palette.label_tertiary)
                },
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
            let clear_t = motion::hover(
                ui.ctx(),
                clear.id.with("hover"),
                clear.hovered(),
                theme.motion.hover,
            );
            let clear_press = motion::press(
                ui.ctx(),
                clear.id.with("press"),
                clear.is_pointer_button_down_on(),
                theme.motion.press,
            );
            if clear_t > 0.0 {
                painter.rect_filled(
                    clear_rect,
                    egui::CornerRadius::same(4),
                    paint::fade(theme.palette.surface_inset, clear_t * (1.0 - clear_press)),
                );
            }
            if clear_press > 0.0 {
                painter.rect_filled(
                    clear_rect,
                    egui::CornerRadius::same(4),
                    paint::fade(theme.palette.surface_inset_hover, clear_press),
                );
            }
            if crate::focus::ring_visible(ui, clear.has_focus()) {
                painter.rect_stroke(
                    clear_rect,
                    egui::CornerRadius::same(4),
                    Stroke::new(2.0, theme.palette.focus_ring),
                    StrokeKind::Inside,
                );
            }
            Icon::Close.paint(
                painter,
                clear_rect.shrink(5.0),
                if clear.is_pointer_button_down_on() || clear.hovered() {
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
                theme.palette.border_strong,
                theme.palette.focus_ring,
                focus_t,
            )
        } else if self.quiet {
            theme.palette.border_hairline
        } else {
            theme.palette.border_strong
        };
        if invalid && focus_t > 0.0 {
            painter.rect_stroke(
                rect.expand(1.0),
                radius,
                Stroke::new(1.0, paint::fade(theme.palette.focus_ring, focus_t)),
                StrokeKind::Outside,
            );
        }
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(
                1.0,
                if enabled {
                    stroke_color
                } else {
                    paint::dim(stroke_color)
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
