use egui::{CursorIcon, Response, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{spec, TextRole};

use crate::{motion, paint, theme};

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
        let font = theme.font_id(TextRole::Body);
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
                paint::dim(p.label_primary)
            });
        edit = edit.hint_text("");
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
        let radius = egui::CornerRadius::same(spec::control::RADIUS);
        if enabled {
            paint::near_shadow(painter, rect, radius, &theme);
        }
        painter.rect_filled(
            rect,
            radius,
            if enabled {
                p.bg_base
            } else {
                paint::dim(p.bg_base)
            },
        );
        if hover_t > 0.0 {
            painter.rect_filled(rect, radius, paint::fade(p.surface_inset, hover_t));
        }
        if enabled {
            paint::lit_top_for_theme(&theme, painter, rect, radius, p.elevation_lit);
        }
        let edit_response = child.add_enabled(enabled, edit);
        let focused = enabled && edit_response.has_focus();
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
                    crate::core::mix(p.border_strong, p.focus_ring, focus_t)
                } else {
                    p.border_strong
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
