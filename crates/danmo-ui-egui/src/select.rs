//! Segmented control.

use egui::{CornerRadius, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{spec, TextRole};

use crate::{motion, paint, theme};

/// A single-choice segmented control.
pub struct Segmented<'a, T> {
    id_salt: &'a str,
    value: &'a mut T,
    options: &'a [(T, &'a str)],
    full_width: bool,
    _quiet: bool,
    enabled: bool,
}

impl<'a, T: Clone + PartialEq> Segmented<'a, T> {
    pub fn new(id_salt: &'a str, value: &'a mut T, options: &'a [(T, &'a str)]) -> Self {
        Self {
            id_salt,
            value,
            options,
            full_width: false,
            _quiet: false,
            enabled: true,
        }
    }

    pub fn full_width(mut self, full_width: bool) -> Self {
        self.full_width = full_width;
        self
    }

    /// Accepted for existing call sites. Selection uses the same inset track
    /// and raised thumb either way.
    pub fn quiet(mut self, quiet: bool) -> Self {
        self._quiet = quiet;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn value_index(&self) -> Option<usize> {
        self.options
            .iter()
            .position(|(value, _)| value == self.value)
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        crate::focus::sync(ui.ctx());
        let theme = theme(ui.ctx());
        let enabled = self.enabled && ui.is_enabled();
        let height = 28.0;
        let pad_x = 12.0;
        let font = theme.font_id(TextRole::Body);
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
        let radius = CornerRadius::same(spec::control::RADIUS);
        let (track, thumb_fill) = segmented_chrome(&theme);
        ui.painter().rect_filled(
            rect,
            radius,
            if enabled { track } else { paint::dim(track) },
        );
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, theme.palette.border_hairline),
            StrokeKind::Inside,
        );

        let inner = rect.shrink(2.0);
        let widths: Vec<f32> = if self.full_width {
            let each = inner.width() / self.options.len().max(1) as f32;
            vec![each; self.options.len()]
        } else {
            natural
        };

        if let Some(selected) = self.value_index().filter(|index| *index < widths.len()) {
            let mut target_x = inner.left();
            for w in &widths[..selected] {
                target_x += w;
            }
            let thumb_id = ui.make_persistent_id((self.id_salt, "segmented-thumb"));
            let thumb_x = if enabled {
                motion::spring(
                    ui.ctx(),
                    thumb_id.with("x"),
                    target_x,
                    danmo_ui_core::motion::SNAPPY,
                )
            } else {
                target_x
            };
            let thumb_w = if enabled {
                motion::spring(
                    ui.ctx(),
                    thumb_id.with("w"),
                    widths[selected],
                    danmo_ui_core::motion::SNAPPY,
                )
            } else {
                widths[selected]
            };
            let thumb = egui::Rect::from_min_size(
                egui::Pos2::new(thumb_x, inner.top()),
                Vec2::new(thumb_w.max(0.0), inner.height()),
            )
            .shrink(1.0);
            ui.painter().rect_filled(
                thumb,
                CornerRadius::same(spec::control::RADIUS),
                if enabled {
                    thumb_fill
                } else {
                    paint::dim(thumb_fill)
                },
            );
            ui.painter().rect_stroke(
                thumb,
                CornerRadius::same(theme.radius.button),
                Stroke::new(1.0, theme.palette.border_hairline),
                StrokeKind::Inside,
            );
        }
        let mut x = inner.left();
        let mut changed = false;
        let mut focused_index = None;
        for (index, (value, label)) in self.options.iter().enumerate() {
            let w = widths.get(index).copied().unwrap_or(0.0);
            let seg_rect = egui::Rect::from_min_size(
                egui::Pos2::new(x, inner.top()),
                Vec2::new(w, inner.height()),
            );
            let id = ui.scope_id().with((self.id_salt, index));
            let sense = if !enabled {
                Sense::hover()
            } else if index == self.value_index().unwrap_or(usize::MAX) {
                Sense::click()
            } else {
                Sense::CLICK
            };
            let seg_response = ui.interact(seg_rect, id, sense);
            let selected = value == self.value;
            let hovered = enabled && seg_response.hovered();
            let hover_t = if enabled {
                motion::hover(
                    ui.ctx(),
                    seg_response.id.with("hover"),
                    hovered && !selected,
                    theme.motion.hover,
                )
            } else {
                0.0
            };
            let press_t = if enabled {
                motion::press(
                    ui.ctx(),
                    seg_response.id.with("press"),
                    seg_response.is_pointer_button_down_on(),
                    theme.motion.press,
                )
            } else {
                0.0
            };
            if hover_t > 0.0 {
                ui.painter().rect_filled(
                    seg_rect.shrink(1.0),
                    CornerRadius::same(theme.radius.button),
                    paint::fade(theme.palette.surface_inset, hover_t * (1.0 - press_t)),
                );
            }
            if press_t > 0.0 {
                ui.painter().rect_filled(
                    seg_rect.shrink(1.0),
                    CornerRadius::same(theme.radius.button),
                    paint::fade(theme.palette.surface_inset_hover, press_t),
                );
            }
            if enabled && seg_response.has_focus() {
                focused_index = Some(index);
                if crate::focus::ring_visible(ui, true) {
                    ui.painter().rect_stroke(
                        seg_rect,
                        CornerRadius::same(theme.radius.button),
                        Stroke::new(1.5, theme.palette.focus_ring),
                        StrokeKind::Inside,
                    );
                }
            }
            let color = if !enabled {
                paint::dim(if selected {
                    theme.palette.label_primary
                } else {
                    theme.palette.label_secondary
                })
            } else if selected {
                theme.palette.label_primary
            } else {
                theme.palette.label_secondary
            };
            let galley = if selected {
                ui.painter()
                    .layout_no_wrap((*label).to_owned(), font.clone(), color)
            } else {
                galleys[index].clone()
            };
            ui.painter().galley(
                egui::Pos2::new(
                    seg_rect.center().x - galley.size().x / 2.0,
                    seg_rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                color,
            );
            if seg_response.clicked() {
                seg_response.request_focus();
                if !selected {
                    *self.value = value.clone();
                    changed = true;
                }
            }
            seg_response.widget_info(|| {
                WidgetInfo::selected(egui::Role::RadioButton, enabled, selected, *label)
            });
            x += w;
        }
        if enabled {
            if let Some(current) = focused_index {
                if let Some(next) =
                    crate::tabs::roving_target(ui, current, self.options.len(), |_| true)
                {
                    let next_id = ui.scope_id().with((self.id_salt, next));
                    *self.value = self.options[next].0.clone();
                    changed = true;
                    ui.memory_mut(|memory| memory.request_focus(next_id));
                }
            }
        }

        if changed {
            response.mark_changed();
        }
        response
    }
}

/// Inset track and a raised thumb. Light thumbs sit above a gray track;
/// dark thumbs lift off the chrome instead of washing the accent.
fn segmented_chrome(theme: &danmo_ui_core::Theme) -> (egui::Color32, egui::Color32) {
    if theme.mode.is_dark() {
        (theme.palette.bg_elevated, theme.palette.bg_overlay)
    } else {
        (theme.palette.bg_overlay, theme.palette.bg_base)
    }
}
