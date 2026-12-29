use egui::{CursorIcon, Response, ScrollArea, Sense, TextEdit, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{spec, Icon, TextRole};

use super::field::field_chrome;
use crate::{motion, paint, theme};

/// A labelled text field.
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
    search: bool,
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
            search: false,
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

    /// Quiet filter chrome: a neutral wash without a resting border. Focus
    /// feedback remains unchanged.
    pub fn quiet(mut self, quiet: bool) -> Self {
        self.quiet = quiet;
        self
    }

    /// Capsule search field with a neutral fill. Shows a search icon unless
    /// another icon is set. Ignored for multi-line fields.
    pub fn search(mut self, search: bool) -> Self {
        self.search = search;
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
        let search = self.search && !self.multiline;
        let quiet = self.quiet || search;
        let icon = self.icon.or(search.then_some(Icon::Search));
        let radius = if search {
            paint::capsule(rect)
        } else if self.large || self.multiline {
            egui::CornerRadius::same(spec::control::RADIUS_LARGE)
        } else {
            egui::CornerRadius::same(spec::control::RADIUS)
        };
        let inset = if search {
            spec::field::SEARCH_INSET_X
        } else {
            spec::field::INSET_X
        };

        let left = rect.left()
            + if icon.is_some() {
                inset + spec::control::ICON + spec::field::ICON_GAP
            } else {
                inset
            };
        let show_clear = enabled && self.clearable && !self.multiline && !self.value.is_empty();
        let right = rect.right()
            - if show_clear {
                spec::field::CLEAR + 8.0
            } else {
                inset
            };
        let (top, bottom) = if self.multiline {
            (
                rect.top() + spec::field::INSET_X,
                rect.bottom() - spec::field::INSET_X,
            )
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
        paint::field_fill(painter, rect, radius, theme, quiet, enabled, hover_t);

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

        if let Some(icon) = icon {
            icon.paint(
                painter,
                egui::Rect::from_center_size(
                    egui::Pos2::new(
                        rect.left() + inset + spec::control::ICON / 2.0,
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
            let side = spec::field::CLEAR;
            let clear_rect = egui::Rect::from_center_size(
                egui::Pos2::new(rect.right() - 5.0 - side / 2.0, rect.center().y),
                Vec2::splat(side),
            );
            let clear = ui.interact(clear_rect, response.id.with("clear"), Sense::click());
            clear.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, "清除"));
            let clear_radius = if search {
                paint::capsule(clear_rect)
            } else {
                egui::CornerRadius::same(theme.radius.xs)
            };
            let state = paint::Interaction::of(ui, &clear, true, theme);
            painter.rect_filled(clear_rect, clear_radius, state.ghost_fill(theme));
            if crate::focus::ring_visible(ui, clear.has_focus()) {
                paint::focus_ring_inside(painter, clear_rect, clear_radius, theme);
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

        paint::field_border(
            painter, rect, radius, theme, quiet, enabled, invalid, hover_t, focus_t,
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
