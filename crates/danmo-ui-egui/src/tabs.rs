//! Underline tabs.

use egui::{CornerRadius, Response, Sense, Stroke, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{spec, Icon, TextRole};

use crate::{motion, paint, theme};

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
        let height = 32.0;
        let font = egui::FontId::proportional(spec::UI.size);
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
        for (index, item) in self.items.iter().enumerate() {
            let w = widths[index];
            let tab_rect =
                egui::Rect::from_min_size(egui::Pos2::new(x, rect.top()), Vec2::new(w, height));
            let id = ui.scope_id().with((self.id_salt, index));
            let tab_response = ui.interact(tab_rect, id, Sense::click());
            let selected = index == *self.selected;
            let enabled = item.enabled;
            let hover_t = motion::hover(
                ui.ctx(),
                tab_response.id.with("hover"),
                tab_response.hovered() && enabled && !selected,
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
            let label_font = if selected {
                theme.medium_font(spec::UI.size)
            } else {
                font.clone()
            };
            let galley =
                ui.painter()
                    .layout_no_wrap(item.label.to_owned(), label_font.clone(), color);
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
            ui.painter().galley(
                egui::Pos2::new(left, tab_rect.center().y - galley.size().y / 2.0),
                galley,
                color,
            );
            left += ui
                .painter()
                .layout_no_wrap(item.label.to_owned(), label_font.clone(), color)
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
            if tab_response.clicked() && enabled && index != *self.selected {
                *self.selected = index;
                changed = true;
            }
            tab_response.widget_info(|| {
                WidgetInfo::selected(egui::Role::Tab, enabled, selected, item.label)
            });
            x += w;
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
        let theme = theme(ui.ctx());
        let palette = theme.palette;
        let (height, pad_x, icon_size) = self.size.metrics();
        let font = egui::FontId::proportional(spec::UI.size);
        let gap = 2.0;
        let outer = 2.0;

        let widths: Vec<f32> = self
            .items
            .iter()
            .map(|item| {
                let text_w = ui
                    .painter()
                    .layout_no_wrap(item.label.to_owned(), font.clone(), palette.label_secondary)
                    .size()
                    .x;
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

        ui.painter().rect_filled(rect, radius, palette.bg_base);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, palette.elevation_ring),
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
            paint::near_shadow(ui.painter(), thumb, radius, &theme);
            ui.painter().rect_filled(thumb, radius, palette.bg_elevated);
            ui.painter().rect_stroke(
                thumb,
                radius,
                Stroke::new(1.0, palette.border_strong),
                egui::StrokeKind::Inside,
            );
        }
        let mut x = rect.left() + outer;
        let mut changed = false;
        for (index, item) in self.items.iter().enumerate() {
            let tab_rect = egui::Rect::from_min_size(
                egui::Pos2::new(x, rect.top() + outer),
                Vec2::new(widths[index], height),
            );
            let id = ui.scope_id().with((self.id_salt, "pill", index));
            let tab_response = ui.interact(tab_rect, id, Sense::click());
            let selected = index == *self.selected;
            let enabled = item.enabled;

            let hover_t = motion::hover(
                ui.ctx(),
                tab_response.id.with("hover"),
                tab_response.hovered() && enabled && !selected,
            );
            if hover_t > 0.0 {
                ui.painter().rect_filled(
                    tab_rect,
                    radius,
                    paint::fade(palette.surface_inset, hover_t),
                );
            }
            if tab_response.has_focus() {
                ui.painter().rect_stroke(
                    tab_rect.expand(1.0),
                    radius,
                    Stroke::new(1.5, palette.focus_ring),
                    egui::StrokeKind::Outside,
                );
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
            let label_font = if selected {
                theme.medium_font(spec::UI.size)
            } else {
                font.clone()
            };
            let galley = ui
                .painter()
                .layout_no_wrap(item.label.to_owned(), label_font, color);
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
                        palette.accent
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

            if tab_response.clicked() && enabled && index != *self.selected {
                *self.selected = index;
                changed = true;
            }
            tab_response.widget_info(|| {
                WidgetInfo::selected(egui::Role::Tab, enabled, selected, item.label)
            });
            x += widths[index] + gap;
        }
        if changed {
            response.mark_changed();
        }
        response
    }
}

fn pill_badge_size(ui: &Ui, text: &str, font: &egui::FontId) -> (f32, f32) {
    let width = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), ui.visuals().text_color())
        .size()
        .x;
    (width + 10.0, 16.0)
}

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
        let theme = theme(ui.ctx());
        let palette = theme.palette;
        let height = 32.0;
        let pad_x = 16.0;
        let gap = 2.0;
        let font = theme.font_id(TextRole::Body);

        let widths: Vec<f32> = self
            .items
            .iter()
            .map(|item| {
                let text_w = ui
                    .painter()
                    .layout_no_wrap(item.label.to_owned(), font.clone(), palette.label_secondary)
                    .size()
                    .x;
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
        for (index, item) in self.items.iter().enumerate() {
            let tab_rect = egui::Rect::from_min_size(
                egui::Pos2::new(x, rect.top()),
                Vec2::new(widths[index], height),
            );
            let id = ui.scope_id().with((self.id_salt, "section", index));
            let tab_response = ui.interact(tab_rect, id, Sense::click());
            let selected = index == *self.selected;
            let enabled = item.enabled;
            let radius = CornerRadius {
                nw: theme.radius.button,
                ne: theme.radius.button,
                sw: 0,
                se: 0,
            };

            let select_t =
                motion::toggle(ui.ctx(), tab_response.id.with("selected"), selected, 0.14);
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
            );
            if hover_t > 0.0 {
                ui.painter().rect_filled(
                    tab_rect,
                    radius,
                    paint::fade(palette.surface_inset_hover, hover_t),
                );
            }
            if tab_response.has_focus() {
                ui.painter().rect_stroke(
                    tab_rect.shrink(1.0),
                    radius,
                    Stroke::new(1.5, palette.focus_ring),
                    egui::StrokeKind::Inside,
                );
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
            let galley = ui
                .painter()
                .layout_no_wrap(item.label.to_owned(), font.clone(), color);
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

            if tab_response.clicked() && enabled && index != *self.selected {
                *self.selected = index;
                changed = true;
            }
            tab_response.widget_info(|| {
                WidgetInfo::selected(egui::Role::Tab, enabled, selected, item.label)
            });
            x += widths[index] + gap;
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
