//! Underline tabs.

use egui::{CornerRadius, Response, Sense, Stroke, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{Icon, TextRole};

use crate::theme;

#[derive(Clone, Debug)]
pub struct TabItem<'a> {
    pub label: &'a str,
    pub icon: Option<Icon>,
    pub badge: Option<String>,
    pub enabled: bool,
}

impl<'a> TabItem<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            icon: None,
            badge: None,
            enabled: true,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn badge(mut self, badge: impl ToString) -> Self {
        self.badge = Some(badge.to_string());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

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
        let theme = theme(ui.ctx());
        let height = 36.0;
        let font = theme.font_id(TextRole::Nav);
        let widths: Vec<f32> = self
            .items
            .iter()
            .map(|item| {
                let galley = ui.painter().layout_no_wrap(
                    item.label.to_owned(),
                    font.clone(),
                    theme.palette.label_secondary,
                );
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
                galley.size().x + icon_w + badge_w + 28.0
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

        let mut x = rect.left();
        let mut changed = false;
        for (index, item) in self.items.iter().enumerate() {
            let w = widths[index];
            let tab_rect =
                egui::Rect::from_min_size(egui::Pos2::new(x, rect.top()), Vec2::new(w, height));
            let id = ui.scope_id().with((self.id_salt, index));
            let tab_response = ui.interact(tab_rect, id, Sense::click());
            let selected = index == *self.selected;
            let enabled = item.enabled;
            if tab_response.hovered() && enabled && !selected {
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::Pos2::new(tab_rect.left() + 4.0, tab_rect.top() + 4.0),
                        Vec2::new(tab_rect.width() - 8.0, tab_rect.height() - 8.0),
                    ),
                    CornerRadius::same(theme.radius.button),
                    theme.palette.surface_inset_hover,
                );
            }
            if tab_response.has_focus() {
                ui.painter().rect_stroke(
                    tab_rect.shrink(3.0),
                    CornerRadius::same(theme.radius.button),
                    Stroke::new(1.5, theme.palette.focus_ring),
                    egui::StrokeKind::Inside,
                );
            }
            let color = if !enabled {
                theme.palette.label_disabled
            } else if selected {
                theme.palette.label_primary
            } else {
                theme.palette.label_secondary
            };
            let cx = tab_rect.center().x;
            let galley = ui
                .painter()
                .layout_no_wrap(item.label.to_owned(), font.clone(), color);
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
                        Vec2::splat(14.0),
                    ),
                    color,
                );
                left += icon_w;
            }
            ui.painter().galley(
                egui::Pos2::new(left, tab_rect.center().y - galley.size().y / 2.0),
                galley,
                color,
            );
            left += ui
                .painter()
                .layout_no_wrap(item.label.to_owned(), font.clone(), color)
                .size()
                .x;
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
            if selected {
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::Pos2::new(tab_rect.left() + 10.0, tab_rect.bottom() - 2.0),
                        Vec2::new(tab_rect.width() - 20.0, 2.0),
                    ),
                    CornerRadius::same(1),
                    theme.palette.accent,
                );
            }
            if tab_response.clicked() && enabled && index != *self.selected {
                *self.selected = index;
                changed = true;
            }
            tab_response.widget_info(|| {
                WidgetInfo::selected(egui::Role::Tab, enabled, selected, item.label)
            });
            x += w;
        }
        if changed {
            response.mark_changed();
        }
        response
    }
}
