//! Modal dialogs built on egui's modal container.

use egui::{Align, Context, CornerRadius, Id, Key, Layout, Stroke, Ui};

use danmo_ui_core::{Icon, TextRole};

use crate::theme;

pub struct Dialog<'a> {
    id_salt: &'a str,
    title: &'a str,
    width: f32,
    close_on_backdrop: bool,
}

impl<'a> Dialog<'a> {
    pub fn new(id_salt: &'a str, title: &'a str) -> Self {
        Self {
            id_salt,
            title,
            width: 460.0,
            close_on_backdrop: true,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn close_on_backdrop(mut self, close: bool) -> Self {
        self.close_on_backdrop = close;
        self
    }

    pub fn show<R>(
        self,
        ctx: &Context,
        open: &mut bool,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> Option<R> {
        if !*open {
            return None;
        }
        let theme = theme(ctx);
        let frame = egui::Frame::new()
            .fill(theme.palette.bg_elevated)
            .stroke(Stroke::new(1.0, theme.palette.border))
            .corner_radius(CornerRadius::same(theme.radius.card))
            .inner_margin(egui::Margin::same(20))
            .shadow(egui::epaint::Shadow {
                offset: [0, 16],
                blur: 40,
                spread: 0,
                color: theme.palette.shadow,
            });
        let mut close_clicked = false;
        let modal = egui::Modal::new(Id::unique(self.id_salt))
            .backdrop_color(theme.palette.scrim)
            .frame(frame);
        let response = modal.show(ctx, |ui| {
            ui.set_width(self.width);
            ui.horizontal(|ui| {
                ui.label(crate::rich_text(
                    &theme,
                    TextRole::Title,
                    theme.palette.label_primary,
                    self.title,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if crate::IconButton::new(Icon::Close, "关闭")
                        .size(crate::ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        close_clicked = true;
                    }
                });
            });
            ui.add_space(14.0);
            content(ui)
        });

        let escaped = ctx.input(|i| i.key_pressed(Key::Escape));
        let backdrop = self.close_on_backdrop && response.backdrop_response.clicked();
        if close_clicked || escaped || backdrop {
            *open = false;
        }
        Some(response.inner)
    }
}

/// A themed confirmation dialog. Returns `true` on the confirm frame.
pub fn confirm(
    ctx: &Context,
    id_salt: &str,
    open: &mut bool,
    title: &str,
    message: &str,
    confirm_label: &str,
    danger: bool,
) -> bool {
    if !*open {
        return false;
    }
    let theme = theme(ctx);
    let mut confirmed = false;
    let mut is_open = true;
    let mut close_requested = false;
    let mut dialog = Dialog::new(id_salt, title).width(380.0);
    if danger {
        dialog = dialog.close_on_backdrop(false);
    }
    dialog.show(ctx, &mut is_open, |ui| {
        ui.label(crate::rich_text(
            &theme,
            TextRole::Body,
            theme.palette.label_secondary,
            message,
        ));
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button = if danger {
                    crate::Button::danger(confirm_label)
                } else {
                    crate::Button::primary(confirm_label)
                };
                if button.show(ui).clicked() {
                    confirmed = true;
                }
                ui.add_space(8.0);
                if crate::Button::new("取消").show(ui).clicked() {
                    close_requested = true;
                }
            });
        });
    });
    if close_requested || confirmed {
        *open = false;
    }
    confirmed
}
