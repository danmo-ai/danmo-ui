//! Collapsible section.

use egui::{CornerRadius, CursorIcon, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{Icon, TextRole};

use crate::theme;

pub struct Collapse<'a> {
    id_salt: &'a str,
    title: &'a str,
    subtitle: Option<&'a str>,
    default_open: bool,
    bordered: bool,
}

impl<'a> Collapse<'a> {
    pub fn new(id_salt: &'a str, title: &'a str) -> Self {
        Self {
            id_salt,
            title,
            subtitle: None,
            default_open: false,
            bordered: true,
        }
    }

    pub fn subtitle(mut self, subtitle: &'a str) -> Self {
        self.subtitle = Some(subtitle);
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    pub fn show<R>(self, ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let theme = theme(ui.ctx());
        let id = ui.make_persistent_id(("danmo-collapse", self.id_salt));
        let mut open = ui
            .data(|data| data.get_temp::<bool>(id))
            .unwrap_or(self.default_open);
        let (rect, mut response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
        if response.clicked() {
            open = !open;
            ui.data_mut(|data| data.insert_temp(id, open));
        }
        if response.hovered() {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(theme.radius.button),
                theme.palette.surface_inset_hover,
            );
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(theme.radius.button),
                Stroke::new(1.5, theme.palette.focus_ring),
                StrokeKind::Inside,
            );
        }
        let icon = if open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        };
        icon.paint(
            ui.painter(),
            egui::Rect::from_center_size(
                egui::Pos2::new(rect.left() + 9.0, rect.center().y),
                Vec2::splat(12.0),
            ),
            theme.palette.label_tertiary,
        );
        let title = ui.painter().layout_no_wrap(
            self.title.to_owned(),
            theme.font_id(TextRole::Nav),
            theme.palette.label_primary,
        );
        ui.painter().galley(
            egui::Pos2::new(rect.left() + 24.0, rect.center().y - title.size().y / 2.0),
            title,
            theme.palette.label_primary,
        );
        if let Some(subtitle) = self.subtitle {
            let subtitle = ui.painter().layout_no_wrap(
                subtitle.to_owned(),
                theme.font_id(TextRole::Caption),
                theme.palette.label_tertiary,
            );
            ui.painter().galley(
                egui::Pos2::new(
                    rect.right() - 10.0 - subtitle.size().x,
                    rect.center().y - subtitle.size().y / 2.0,
                ),
                subtitle,
                theme.palette.label_tertiary,
            );
        }
        response = response.on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, open, self.title));

        if !open {
            return None;
        }
        ui.add_space(4.0);
        let inner = if self.bordered {
            egui::Frame::new()
                .fill(theme.palette.surface_inset)
                .stroke(Stroke::new(1.0, theme.palette.border_subtle))
                .corner_radius(CornerRadius::same(theme.radius.control))
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    content(ui)
                })
                .inner
        } else {
            ui.indent(("danmo-collapse-content", self.id_salt), |ui| content(ui))
                .inner
        };
        ui.add_space(6.0);
        Some(inner)
    }
}

/// Convenience wrapper for a collapsible section.
pub fn collapse<R>(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    content: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    Collapse::new(id_salt, title).show(ui, content)
}
