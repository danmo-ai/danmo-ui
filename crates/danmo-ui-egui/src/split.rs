//! Resizable two-pane split layout.

use egui::{CursorIcon, Key, Modifiers, Response, Sense, Stroke, Ui, UiBuilder, Vec2};

use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

pub struct SplitPane<'a> {
    id_salt: &'a str,
    orientation: Orientation,
    first: &'a mut f32,
    min_first: f32,
    min_second: f32,
    divider: f32,
}

impl<'a> SplitPane<'a> {
    pub fn horizontal(id_salt: &'a str, first: &'a mut f32) -> Self {
        Self {
            id_salt,
            orientation: Orientation::Horizontal,
            first,
            min_first: 180.0,
            min_second: 240.0,
            divider: 7.0,
        }
    }

    pub fn vertical(id_salt: &'a str, first: &'a mut f32) -> Self {
        Self {
            id_salt,
            orientation: Orientation::Vertical,
            first,
            min_first: 120.0,
            min_second: 120.0,
            divider: 7.0,
        }
    }

    pub fn min_first(mut self, min: f32) -> Self {
        self.min_first = min;
        self
    }

    pub fn min_second(mut self, min: f32) -> Self {
        self.min_second = min;
        self
    }

    pub fn divider(mut self, width: f32) -> Self {
        self.divider = width;
        self
    }

    pub fn show<R1, R2>(
        self,
        ui: &mut Ui,
        first_ui: impl FnOnce(&mut Ui) -> R1,
        second_ui: impl FnOnce(&mut Ui) -> R2,
    ) -> (egui::InnerResponse<R1>, egui::InnerResponse<R2>) {
        let theme = theme(ui.ctx());
        let rect = ui.available_rect_before_wrap();
        let (_, _) = ui.allocate_exact_size(rect.size(), Sense::hover());

        let horizontal = self.orientation == Orientation::Horizontal;
        let total = if horizontal {
            rect.width()
        } else {
            rect.height()
        };
        let max_first = (total - self.min_second - self.divider).max(self.min_first);
        let mut first = self.first.clamp(self.min_first, max_first);

        let (first_rect, second_rect, divider_rect) = if horizontal {
            let split = rect.left() + first;
            (
                egui::Rect::from_min_max(rect.min, egui::Pos2::new(split, rect.max.y)),
                egui::Rect::from_min_max(
                    egui::Pos2::new(split + self.divider, rect.min.y),
                    rect.max,
                ),
                egui::Rect::from_min_size(
                    egui::Pos2::new(split, rect.top()),
                    Vec2::new(self.divider, rect.height()),
                ),
            )
        } else {
            let split = rect.top() + first;
            (
                egui::Rect::from_min_max(rect.min, egui::Pos2::new(rect.max.x, split)),
                egui::Rect::from_min_max(
                    egui::Pos2::new(rect.left(), split + self.divider),
                    rect.max,
                ),
                egui::Rect::from_min_size(
                    egui::Pos2::new(rect.left(), split),
                    Vec2::new(rect.width(), self.divider),
                ),
            )
        };

        let divider_response = ui
            .interact(
                divider_rect,
                ui.scope_id().with(("danmo-split", self.id_salt)),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(if horizontal {
                CursorIcon::ResizeHorizontal
            } else {
                CursorIcon::ResizeVertical
            });
        divider_response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, true, "调整分栏"));
        let active = divider_response.hovered()
            || divider_response.dragged()
            || divider_response.has_focus();
        if divider_response.dragged() {
            let delta = if horizontal {
                divider_response.drag_delta().x
            } else {
                divider_response.drag_delta().y
            };
            first = (first + delta).clamp(self.min_first, max_first);
            *self.first = first;
            ui.ctx().request_repaint();
        }
        if divider_response.has_focus() {
            let (decrease, increase) = if horizontal {
                (Key::ArrowLeft, Key::ArrowRight)
            } else {
                (Key::ArrowUp, Key::ArrowDown)
            };
            let mut delta = 0.0;
            let (shift_decrease, shift_increase) = ui.input_mut(|input| {
                (
                    input.consume_key(Modifiers::SHIFT, decrease),
                    input.consume_key(Modifiers::SHIFT, increase),
                )
            });
            if shift_decrease {
                delta -= 8.0;
            }
            if shift_increase {
                delta += 8.0;
            }
            let (plain_decrease, plain_increase) = ui.input_mut(|input| {
                (
                    input.consume_key(Modifiers::NONE, decrease),
                    input.consume_key(Modifiers::NONE, increase),
                )
            });
            if plain_decrease {
                delta -= 24.0;
            }
            if plain_increase {
                delta += 24.0;
            }
            if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Home)) {
                first = self.min_first;
                *self.first = first;
                ui.ctx().request_repaint();
            } else if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::End)) {
                first = max_first;
                *self.first = first;
                ui.ctx().request_repaint();
            }
            if delta != 0.0 {
                first = (first + delta).clamp(self.min_first, max_first);
                *self.first = first;
                ui.ctx().request_repaint();
            }
        }

        let painter = ui.painter();
        let (line_a, line_b) = if horizontal {
            (
                egui::Pos2::new(divider_rect.center().x, rect.top()),
                egui::Pos2::new(divider_rect.center().x, rect.bottom()),
            )
        } else {
            (
                egui::Pos2::new(rect.left(), divider_rect.center().y),
                egui::Pos2::new(rect.right(), divider_rect.center().y),
            )
        };
        let active_t = crate::motion::ease_bool(
            ui.ctx(),
            divider_response.id.with("active"),
            active,
            theme.motion.fast,
        );
        painter.line_segment(
            [line_a, line_b],
            Stroke::new(
                1.0 + active_t,
                crate::core::mix(
                    theme.palette.border_hairline,
                    theme.palette.accent,
                    active_t,
                ),
            ),
        );
        if active_t > 0.0 {
            painter.rect_filled(
                divider_rect.shrink(2.0),
                egui::CornerRadius::same(danmo_ui_core::spec::radius::MARK),
                theme.palette.surface_inset_hover.gamma_multiply(active_t),
            );
        }

        let first_response = ui.scope_builder(
            UiBuilder::new()
                .max_rect(first_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
            first_ui,
        );
        let second_response = ui.scope_builder(
            UiBuilder::new()
                .max_rect(second_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
            second_ui,
        );
        (first_response, second_response)
    }
}

/// Thin divider used between stacked sections without resizing.
pub fn separator(ui: &mut Ui, orientation: Orientation) -> Response {
    let theme = crate::theme(ui.ctx());
    let length = if orientation == Orientation::Horizontal {
        ui.available_height()
    } else {
        ui.available_width()
    };
    let size = if orientation == Orientation::Horizontal {
        Vec2::new(1.0, length)
    } else {
        Vec2::new(length, 1.0)
    };
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::ZERO,
        theme.palette.border_hairline,
    );
    response
}
