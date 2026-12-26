use egui::{CornerRadius, Response, Sense, Stroke, Ui, Vec2, WidgetInfo};

use danmo_ui_core::TextRole;

use super::{pill_badge_size, roving::roving_target, TabItem};
use crate::{motion, paint, theme};

/// Full-width section tabs with a shared baseline and an accent underline.
pub struct SectionTabs<'a> {
    id_salt: &'a str,
    selected: &'a mut usize,
    items: &'a [TabItem<'a>],
}

impl<'a> SectionTabs<'a> {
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
        let palette = theme.palette;
        let height = 32.0;
        let pad_x = 16.0;
        let gap = 2.0;
        let font = theme.font_id(TextRole::Body);

        let label_galleys: Vec<_> = self
            .items
            .iter()
            .map(|item| {
                ui.painter().layout_no_wrap(
                    item.label.to_owned(),
                    font.clone(),
                    palette.label_secondary,
                )
            })
            .collect();
        let widths: Vec<f32> = self
            .items
            .iter()
            .zip(&label_galleys)
            .map(|(item, galley)| {
                let text_w = galley.size().x;
                let icon_w = if item.icon.is_some() { 20.0 } else { 0.0 };
                let badge_w = item
                    .badge
                    .as_ref()
                    .map(|badge| pill_badge_size(ui, badge, &font).0 + 6.0)
                    .unwrap_or(0.0);
                pad_x * 2.0 + icon_w + text_w + badge_w
            })
            .collect();

        let (rect, mut response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, palette.separator),
        );

        let indicator = if widths.is_empty() {
            None
        } else {
            let selected = (*self.selected).min(widths.len() - 1);
            let mut target_x = rect.left() + 4.0;
            for w in &widths[..selected] {
                target_x += w + gap;
            }
            let id = ui.make_persistent_id((self.id_salt, "section-indicator"));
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
                    widths[selected],
                    danmo_ui_core::motion::SNAPPY,
                ),
            ))
        };
        let mut x = rect.left() + 4.0;
        let mut changed = false;
        let mut focused_index = None;
        for (index, item) in self.items.iter().enumerate() {
            let tab_rect = egui::Rect::from_min_size(
                egui::Pos2::new(x, rect.top()),
                Vec2::new(widths[index], height),
            );
            let id = ui.scope_id().with((self.id_salt, "section", index));
            let sense = if index == *self.selected {
                Sense::click()
            } else {
                Sense::CLICK
            };
            let tab_response = ui.interact(tab_rect, id, sense);
            let selected = index == *self.selected;
            let enabled = item.enabled;
            let radius = CornerRadius {
                nw: theme.radius.button,
                ne: theme.radius.button,
                sw: 0,
                se: 0,
            };

            let select_t = motion::toggle(
                ui.ctx(),
                tab_response.id.with("selected"),
                selected,
                theme.motion.control,
            );
            if select_t > 0.0 {
                ui.painter().rect_filled(
                    tab_rect,
                    radius,
                    paint::fade(palette.surface_inset, select_t),
                );
            }
            let hover_t = motion::hover(
                ui.ctx(),
                tab_response.id.with("hover"),
                tab_response.hovered() && enabled && !selected,
                theme.motion.hover,
            );
            if hover_t > 0.0 {
                ui.painter().rect_filled(
                    tab_rect,
                    radius,
                    paint::fade(palette.surface_inset_hover, hover_t),
                );
            }
            if tab_response.has_focus() {
                focused_index = Some(index);
                if crate::focus::ring_visible(ui, true) {
                    ui.painter().rect_stroke(
                        tab_rect.shrink(1.0),
                        radius,
                        Stroke::new(1.5, palette.focus_ring),
                        egui::StrokeKind::Inside,
                    );
                }
            }

            let color = if !enabled {
                palette.label_disabled
            } else if selected {
                palette.label_primary
            } else {
                palette.label_secondary
            };
            let mut cursor = tab_rect.left() + pad_x;
            if let Some(icon) = item.icon {
                icon.paint(
                    ui.painter(),
                    egui::Rect::from_center_size(
                        egui::Pos2::new(cursor + 7.0, tab_rect.center().y),
                        Vec2::splat(14.0),
                    ),
                    color,
                );
                cursor += 20.0;
            }
            let galley = if selected || !enabled {
                ui.painter()
                    .layout_no_wrap(item.label.to_owned(), font.clone(), color)
            } else {
                label_galleys[index].clone()
            };
            ui.painter().galley(
                egui::Pos2::new(cursor, tab_rect.center().y - galley.size().y / 2.0),
                galley.clone(),
                color,
            );
            cursor += galley.size().x;
            if let Some(badge) = &item.badge {
                cursor += 6.0;
                let (chip_w, chip_h) = pill_badge_size(ui, badge, &font);
                let chip = egui::Rect::from_min_size(
                    egui::Pos2::new(cursor, tab_rect.center().y - chip_h / 2.0),
                    Vec2::new(chip_w, chip_h),
                );
                ui.painter().rect_filled(
                    chip,
                    CornerRadius::same(theme.radius.pill),
                    palette.surface_inset,
                );
                let badge_galley = ui.painter().layout_no_wrap(
                    badge.clone(),
                    font.clone(),
                    palette.label_tertiary,
                );
                ui.painter().galley(
                    egui::Pos2::new(
                        chip.center().x - badge_galley.size().x / 2.0,
                        chip.center().y - badge_galley.size().y / 2.0,
                    ),
                    badge_galley,
                    palette.label_tertiary,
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
            x += widths[index] + gap;
        }
        if let Some(current) = focused_index {
            if let Some(next) =
                roving_target(ui, current, self.items.len(), |i| self.items[i].enabled)
            {
                let next_id = ui.scope_id().with((self.id_salt, "section", next));
                *self.selected = next;
                changed = true;
                ui.memory_mut(|memory| memory.request_focus(next_id));
            }
        }
        if let Some((ind_x, ind_w)) = indicator {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    egui::Pos2::new(ind_x, rect.bottom() - 2.0),
                    Vec2::new(ind_w.max(0.0), 2.0),
                ),
                CornerRadius::ZERO,
                palette.accent,
            );
        }
        if changed {
            response.mark_changed();
        }
        response
    }
}
