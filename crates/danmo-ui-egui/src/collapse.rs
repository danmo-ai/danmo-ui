//! Collapsible section.

use egui::{CornerRadius, CursorIcon, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use danmo_ui_core::{Icon, TextRole};

use crate::{motion, paint, theme};

pub struct Collapse<'a> {
    id_salt: &'a str,
    title: &'a str,
    subtitle: Option<&'a str>,
    default_open: bool,
    bordered: bool,
    open_override: Option<bool>,
}

impl<'a> Collapse<'a> {
    pub fn new(id_salt: &'a str, title: &'a str) -> Self {
        Self {
            id_salt,
            title,
            subtitle: None,
            default_open: false,
            bordered: true,
            open_override: None,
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

    /// One-shot forced state (e.g. expand/collapse-all): writes through to the
    /// section's persisted memory so later individual toggles behave normally.
    pub fn open_override(mut self, open: Option<bool>) -> Self {
        self.open_override = open;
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
        if let Some(forced) = self.open_override {
            open = forced;
            ui.data_mut(|data| data.insert_temp(id, open));
        }
        let (rect, mut response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
        if response.clicked() {
            open = !open;
            ui.data_mut(|data| data.insert_temp(id, open));
        }
        let hover_t = motion::hover(
            ui.ctx(),
            id.with("hover"),
            response.hovered(),
            theme.motion.hover,
        );
        if hover_t > 0.0 {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(theme.radius.button),
                paint::fade(theme.palette.surface_inset_hover, hover_t),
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
        let turn = motion::toggle(ui.ctx(), id.with("chevron"), open, theme.motion.disclosure);
        Icon::ChevronRight.paint_rotated(
            ui.painter(),
            egui::Rect::from_center_size(
                egui::Pos2::new(rect.right() - 12.0 - 7.0, rect.center().y),
                Vec2::splat(14.0),
            ),
            theme.palette.label_tertiary,
            turn * std::f32::consts::FRAC_PI_2,
        );
        let title = ui.painter().layout_no_wrap(
            self.title.to_owned(),
            theme.font_id(TextRole::Body),
            theme.palette.label_primary,
        );
        ui.painter().galley(
            egui::Pos2::new(rect.left() + 12.0, rect.center().y - title.size().y / 2.0),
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
                    rect.right() - 12.0 - 14.0 - 8.0 - subtitle.size().x,
                    rect.center().y - subtitle.size().y / 2.0,
                ),
                subtitle,
                theme.palette.label_tertiary,
            );
        }
        response = response.on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, open, self.title));

        // Opening fades the body in instead of popping it: the header stays
        // put, the content settles under it. Closing stays instant so a
        // collapsed row is gone the moment it is clicked (the stored value
        // still runs down to 0, which is what the next opening fades from).
        let fade = motion::toggle(ui.ctx(), id.with("fade"), open, theme.motion.disclosure);
        if !open {
            return None;
        }
        ui.add_space(4.0);
        let inner = ui
            .scope(|ui| {
                ui.set_opacity(fade);
                if self.bordered {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(12, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            content(ui)
                        })
                        .inner
                } else {
                    ui.indent(("danmo-collapse-content", self.id_salt), |ui| content(ui))
                        .inner
                }
            })
            .inner;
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
