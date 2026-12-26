use egui::{CornerRadius, Response, Sense, Stroke, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{spec, TextRole};

use super::{pill_badge_size, roving::roving_target, TabItem};
use crate::{motion, paint, theme};

/// Compact pill tabs for inline workspace chrome.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PillTabsSize {
    #[default]
    Small,
    Regular,
}

impl PillTabsSize {
    fn metrics(self) -> (f32, f32, f32) {
        match self {
            Self::Small => (24.0, 9.0, 16.0),
            Self::Regular => (28.0, 11.0, 16.0),
        }
    }
}

/// Pill-shaped tab strip with an optional icon and count badge per item.
pub struct PillTabs<'a> {
    id_salt: &'a str,
    selected: &'a mut usize,
    items: &'a [TabItem<'a>],
    size: PillTabsSize,
}

impl<'a> PillTabs<'a> {
    pub fn new(id_salt: &'a str, selected: &'a mut usize, items: &'a [TabItem<'a>]) -> Self {
        Self {
            id_salt,
            selected,
            items,
            size: PillTabsSize::Small,
        }
    }

    pub fn size(mut self, size: PillTabsSize) -> Self {
        self.size = size;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        crate::focus::sync(ui.ctx());
        let theme = theme(ui.ctx());
        let palette = theme.palette;
        let (height, pad_x, icon_size) = self.size.metrics();
        let font = theme.font_id(TextRole::Body);
        let gap = 2.0;
        let outer = 2.0;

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
                let icon_w = if item.icon.is_some() {
                    icon_size + 6.0
                } else {
                    0.0
                };
                let badge_w = item
                    .badge
                    .as_ref()
                    .map(|badge| pill_badge_size(ui, badge, &font).0 + 6.0)
                    .unwrap_or(0.0);
                pad_x * 2.0 + icon_w + text_w + badge_w
            })
            .collect();
        let total = widths.iter().sum::<f32>()
            + gap * (self.items.len().saturating_sub(1)) as f32
            + outer * 2.0;
        let (rect, mut response) =
            ui.allocate_exact_size(Vec2::new(total, height + outer * 2.0), Sense::hover());
        let radius = CornerRadius::same(spec::control::RADIUS);

        let (track, thumb_fill) = if theme.mode.is_dark() {
            (palette.bg_elevated, palette.bg_overlay)
        } else {
            (palette.bg_overlay, palette.bg_base)
        };
        ui.painter().rect_filled(rect, radius, track);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, palette.border_hairline),
            egui::StrokeKind::Inside,
        );
        if !widths.is_empty() {
            let selected = (*self.selected).min(widths.len() - 1);
            let mut target_x = rect.left() + outer;
            for w in &widths[..selected] {
                target_x += w + gap;
            }
            let thumb_id = ui.make_persistent_id((self.id_salt, "pill-thumb"));
            let thumb_x = motion::spring(
                ui.ctx(),
                thumb_id.with("x"),
                target_x,
                danmo_ui_core::motion::SNAPPY,
            );
            let thumb_w = motion::spring(
                ui.ctx(),
                thumb_id.with("w"),
                widths[selected],
                danmo_ui_core::motion::SNAPPY,
            );
            let thumb = egui::Rect::from_min_size(
                egui::Pos2::new(thumb_x, rect.top() + outer),
                Vec2::new(thumb_w.max(0.0), height),
            );
            ui.painter().rect_filled(thumb, radius, thumb_fill);
            ui.painter().rect_stroke(
                thumb,
                radius,
                Stroke::new(1.0, palette.border_hairline),
                egui::StrokeKind::Inside,
            );
        }
        let mut x = rect.left() + outer;
        let mut changed = false;
        let mut focused_index = None;
        for (index, item) in self.items.iter().enumerate() {
            let tab_rect = egui::Rect::from_min_size(
                egui::Pos2::new(x, rect.top() + outer),
                Vec2::new(widths[index], height),
            );
            let id = ui.scope_id().with((self.id_salt, "pill", index));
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
                    tab_rect,
                    radius,
                    paint::fade(palette.surface_inset, hover_t),
                );
            }
            if tab_response.has_focus() {
                focused_index = Some(index);
                if crate::focus::ring_visible(ui, true) {
                    ui.painter().rect_stroke(
                        tab_rect.expand(1.0),
                        radius,
                        Stroke::new(1.5, palette.focus_ring),
                        egui::StrokeKind::Outside,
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
                        egui::Pos2::new(cursor + icon_size / 2.0, tab_rect.center().y),
                        Vec2::splat(icon_size),
                    ),
                    color,
                );
                cursor += icon_size + 6.0;
            }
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
                ui.painter()
                    .rect_filled(chip, CornerRadius::same(2), palette.surface_inset);
                let badge_galley = ui.painter().layout_no_wrap(
                    badge.clone(),
                    font.clone(),
                    if selected {
                        palette.accent_text
                    } else {
                        palette.label_secondary
                    },
                );
                ui.painter().galley(
                    egui::Pos2::new(
                        chip.center().x - badge_galley.size().x / 2.0,
                        chip.center().y - badge_galley.size().y / 2.0,
                    ),
                    badge_galley,
                    palette.label_secondary,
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
                let next_id = ui.scope_id().with((self.id_salt, "pill", next));
                *self.selected = next;
                changed = true;
                ui.memory_mut(|memory| memory.request_focus(next_id));
            }
        }
        if changed {
            response.mark_changed();
        }
        response
    }
}
