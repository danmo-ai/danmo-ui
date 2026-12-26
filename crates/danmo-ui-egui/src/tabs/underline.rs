use egui::{CornerRadius, Response, Sense, Stroke, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{spec, TextRole};

use super::{roving::roving_target, TabItem};
use crate::{motion, paint, theme};

pub struct Tabs<'a> {
    id_salt: &'a str,
    selected: &'a mut usize,
    items: &'a [TabItem<'a>],
}

impl<'a> Tabs<'a> {
    pub fn new(id_salt: &'a str, selected: &'a mut usize, items: &'a [TabItem<'a>]) -> Self {
        Self {
            id_salt,
            selected,
            items,
        }
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        crate::focus::sync(ui.ctx());
        let theme = theme(ui.ctx());
        let height = 32.0;
        let font = theme.font_id(TextRole::Body);
        let label_galleys: Vec<_> = self
            .items
            .iter()
            .map(|item| {
                ui.painter().layout_no_wrap(
                    item.label.to_owned(),
                    font.clone(),
                    theme.palette.label_secondary,
                )
            })
            .collect();
        let widths: Vec<f32> = self
            .items
            .iter()
            .zip(&label_galleys)
            .map(|(item, galley)| {
                let icon_w = if item.icon.is_some() { 20.0 } else { 0.0 };
                let badge_w = item
                    .badge
                    .as_ref()
                    .map(|b| {
                        ui.painter()
                            .layout_no_wrap(
                                b.clone(),
                                theme.font_id(TextRole::Caption),
                                theme.palette.label_tertiary,
                            )
                            .size()
                            .x
                            + 14.0
                    })
                    .unwrap_or(0.0);
                galley.size().x + icon_w + badge_w + 16.0
            })
            .collect();
        let total: f32 = widths.iter().sum();
        let (rect, mut response) = ui.allocate_exact_size(Vec2::new(total, height), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::Pos2::new(rect.left(), rect.bottom() - 1.0),
                Vec2::new(rect.width(), 1.0),
            ),
            CornerRadius::ZERO,
            theme.palette.border_hairline,
        );
        let indicator = if widths.is_empty() {
            None
        } else {
            let selected = (*self.selected).min(widths.len() - 1);
            let offset: f32 = widths[..selected].iter().sum();
            let target_x = rect.left() + offset + 10.0;
            let target_w = (widths[selected] - 20.0).max(0.0);
            let id = ui.make_persistent_id((self.id_salt, "tab-indicator"));
            Some((
                motion::spring(
                    ui.ctx(),
                    id.with("x"),
                    target_x,
                    danmo_ui_core::motion::SNAPPY,
                ),
                motion::spring(
                    ui.ctx(),
                    id.with("w"),
                    target_w,
                    danmo_ui_core::motion::SNAPPY,
                ),
            ))
        };

        let mut x = rect.left();
        let mut changed = false;
        let mut focused_index = None;
        for (index, item) in self.items.iter().enumerate() {
            let w = widths[index];
            let tab_rect =
                egui::Rect::from_min_size(egui::Pos2::new(x, rect.top()), Vec2::new(w, height));
            let id = ui.scope_id().with((self.id_salt, index));
            let sense = if index == *self.selected {
                Sense::click()
            } else {
                Sense::CLICK
            };
            let tab_response = ui.interact(tab_rect, id, sense);
            let selected = index == *self.selected;
            let enabled = item.enabled;
            let hover_t = motion::hover(
                ui.ctx(),
                tab_response.id.with("hover"),
                tab_response.hovered() && enabled && !selected,
                theme.motion.hover,
            );
            if hover_t > 0.0 {
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::Pos2::new(tab_rect.left() + 4.0, tab_rect.top() + 4.0),
                        Vec2::new(tab_rect.width() - 8.0, tab_rect.height() - 8.0),
                    ),
                    CornerRadius::same(theme.radius.button),
                    paint::fade(theme.palette.surface_inset_hover, hover_t),
                );
            }
            if tab_response.has_focus() {
                focused_index = Some(index);
                if crate::focus::ring_visible(ui, true) {
                    ui.painter().rect_stroke(
                        tab_rect.shrink(3.0),
                        CornerRadius::same(theme.radius.button),
                        Stroke::new(1.5, theme.palette.focus_ring),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            let color = if !enabled {
                theme.palette.label_disabled
            } else if selected {
                theme.palette.label_primary
            } else {
                theme.palette.label_secondary
            };
            let cx = tab_rect.center().x;
            let galley = if selected {
                ui.painter().layout_no_wrap(
                    item.label.to_owned(),
                    theme.medium_font(spec::UI.size),
                    color,
                )
            } else if !enabled {
                ui.painter()
                    .layout_no_wrap(item.label.to_owned(), font.clone(), color)
            } else {
                label_galleys[index].clone()
            };
            let icon_w = if item.icon.is_some() { 20.0 } else { 0.0 };
            let badge_w = item
                .badge
                .as_ref()
                .map(|b| {
                    ui.painter()
                        .layout_no_wrap(
                            b.clone(),
                            theme.font_id(TextRole::Caption),
                            theme.palette.label_tertiary,
                        )
                        .size()
                        .x
                        + 14.0
                })
                .unwrap_or(0.0);
            let content_w = galley.size().x + icon_w + badge_w;
            let mut left = cx - content_w / 2.0;
            if let Some(icon) = item.icon {
                icon.paint(
                    ui.painter(),
                    egui::Rect::from_center_size(
                        egui::Pos2::new(left + 7.0, tab_rect.center().y),
                        Vec2::splat(16.0),
                    ),
                    color,
                );
                left += icon_w;
            }
            let label_w = galley.size().x;
            ui.painter().galley(
                egui::Pos2::new(left, tab_rect.center().y - galley.size().y / 2.0),
                galley,
                color,
            );
            left += label_w;
            if let Some(badge) = &item.badge {
                let g = ui.painter().layout_no_wrap(
                    badge.clone(),
                    theme.font_id(TextRole::Caption),
                    theme.palette.label_tertiary,
                );
                let chip = egui::Rect::from_center_size(
                    egui::Pos2::new(left + 7.0 + g.size().x / 2.0, tab_rect.center().y),
                    Vec2::new(g.size().x + 10.0, 16.0),
                );
                ui.painter()
                    .rect_filled(chip, CornerRadius::same(8), theme.palette.surface_inset);
                ui.painter().galley(
                    egui::Pos2::new(
                        chip.center().x - g.size().x / 2.0,
                        chip.center().y - g.size().y / 2.0,
                    ),
                    g,
                    theme.palette.label_tertiary,
                );
            }
            if tab_response.clicked() && enabled {
                tab_response.request_focus();
                if index != *self.selected {
                    *self.selected = index;
                    changed = true;
                }
            }
            tab_response.widget_info(|| {
                WidgetInfo::selected(egui::Role::Tab, enabled, selected, item.label)
            });
            x += w;
        }
        if let Some(current) = focused_index {
            if let Some(next) =
                roving_target(ui, current, self.items.len(), |i| self.items[i].enabled)
            {
                let next_id = ui.scope_id().with((self.id_salt, next));
                *self.selected = next;
                changed = true;
                ui.memory_mut(|memory| memory.request_focus(next_id));
            }
        }
        if let Some((ind_x, ind_w)) = indicator {
            if ind_w > 0.0 {
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::Pos2::new(ind_x, rect.bottom() - 2.0),
                        Vec2::new(ind_w, 2.0),
                    ),
                    CornerRadius::same(1),
                    theme.palette.accent,
                );
            }
        }
        if changed {
            response.mark_changed();
        }
        response
    }
}
