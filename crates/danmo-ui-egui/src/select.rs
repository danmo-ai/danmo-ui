//! Segmented control.

use egui::{CornerRadius, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use danmo_ui_core::TextRole;

use crate::theme;

/// A single-choice segmented control.
pub struct Segmented<'a, T> {
    id_salt: &'a str,
    value: &'a mut T,
    options: &'a [(T, &'a str)],
    full_width: bool,
}

impl<'a, T: Clone + PartialEq> Segmented<'a, T> {
    pub fn new(id_salt: &'a str, value: &'a mut T, options: &'a [(T, &'a str)]) -> Self {
        Self {
            id_salt,
            value,
            options,
            full_width: false,
        }
    }

    pub fn full_width(mut self, full_width: bool) -> Self {
        self.full_width = full_width;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let height = 28.0;
        let pad_x = 12.0;
        let font = theme.font_id(TextRole::Nav);
        let galleys: Vec<_> = self
            .options
            .iter()
            .map(|(_, label)| {
                ui.painter().layout_no_wrap(
                    (*label).to_owned(),
                    font.clone(),
                    theme.palette.label_secondary,
                )
            })
            .collect();
        let natural: Vec<f32> = galleys
            .iter()
            .map(|g| (g.size().x + pad_x * 2.0).max(48.0))
            .collect();
        let available = ui.available_width();
        let total_w = if self.full_width {
            available
        } else {
            natural.iter().sum::<f32>() + 8.0
        };
        let (rect, mut response) =
            ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());
        let radius = CornerRadius::same(theme.radius.control);
        ui.painter()
            .rect_filled(rect, radius, theme.palette.fill_secondary);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, theme.palette.border_subtle),
            StrokeKind::Inside,
        );

        let inner = rect.shrink(2.0);
        let widths: Vec<f32> = if self.full_width {
            let each = inner.width() / self.options.len().max(1) as f32;
            vec![each; self.options.len()]
        } else {
            natural
        };

        let mut x = inner.left();
        let mut changed = false;
        for (index, (value, label)) in self.options.iter().enumerate() {
            let w = widths.get(index).copied().unwrap_or(0.0);
            let seg_rect = egui::Rect::from_min_size(
                egui::Pos2::new(x, inner.top()),
                Vec2::new(w, inner.height()),
            );
            let id = ui.scope_id().with((self.id_salt, index));
            let seg_response = ui.interact(seg_rect, id, Sense::click());
            let selected = value == self.value;
            let hovered = seg_response.hovered();
            if selected {
                let selected_fill = if theme.mode.is_dark() {
                    theme.palette.fill_quaternary
                } else {
                    theme.palette.bg_elevated
                };
                ui.painter().rect_filled(
                    seg_rect.shrink(1.0),
                    CornerRadius::same(theme.radius.button),
                    selected_fill,
                );
                ui.painter().rect_stroke(
                    seg_rect.shrink(1.0),
                    CornerRadius::same(theme.radius.button),
                    Stroke::new(1.0, theme.palette.border_subtle),
                    StrokeKind::Inside,
                );
            } else if hovered {
                ui.painter().rect_filled(
                    seg_rect.shrink(1.0),
                    CornerRadius::same(theme.radius.button),
                    theme.palette.surface_inset_hover,
                );
            }
            if seg_response.has_focus() {
                ui.painter().rect_stroke(
                    seg_rect,
                    CornerRadius::same(theme.radius.button),
                    Stroke::new(1.5, theme.palette.focus_ring),
                    StrokeKind::Inside,
                );
            }
            let color = if selected {
                theme.palette.label_primary
            } else {
                theme.palette.label_secondary
            };
            let galley = ui
                .painter()
                .layout_no_wrap((*label).to_owned(), font.clone(), color);
            ui.painter().galley(
                egui::Pos2::new(
                    seg_rect.center().x - galley.size().x / 2.0,
                    seg_rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                color,
            );
            if seg_response.clicked() && !selected {
                *self.value = value.clone();
                changed = true;
            }
            seg_response.widget_info(|| {
                WidgetInfo::selected(egui::Role::RadioButton, true, selected, *label)
            });
            x += w;
        }

        if changed {
            response.mark_changed();
        }
        response
    }
}
