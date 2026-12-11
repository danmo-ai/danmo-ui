//! Modal dialogs built on egui's modal container.

use egui::{Align, Context, CornerRadius, Id, Key, Layout, Stroke, Ui};

use danmo_ui_core::{Icon, TextRole};

use crate::theme;

/// Rune's dialog width presets (\`dialog.rs\` in opencode-rune).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogSize {
    #[default]
    Normal,
    Large,
    XLarge,
}

impl DialogSize {
    pub fn width(self) -> f32 {
        match self {
            Self::Normal => 480.0,
            Self::Large => 680.0,
            Self::XLarge => 880.0,
        }
    }
}

pub struct Dialog<'a> {
    id_salt: &'a str,
    title: &'a str,
    width: Option<f32>,
    size: DialogSize,
    close_on_backdrop: bool,
}

impl<'a> Dialog<'a> {
    pub fn new(id_salt: &'a str, title: &'a str) -> Self {
        Self {
            id_salt,
            title,
            width: None,
            size: DialogSize::Normal,
            close_on_backdrop: true,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn size(mut self, size: DialogSize) -> Self {
        self.size = size;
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
        let fade_id = Id::unique((self.id_salt, "fade"));
        if !*open {
            // Forget the last fade so the next opening starts from zero.
            ctx.data_mut(|data| data.remove::<f32>(fade_id));
            return None;
        }
        let theme = theme(ctx);
        // The dialog and its scrim ease in together. The first frame seeds the
        // animation at zero, otherwise it would start already settled.
        let fade = if crate::motion::reduce_motion(ctx) {
            1.0
        } else {
            if ctx.data(|data| data.get_temp::<f32>(fade_id)).is_none() {
                ctx.data_mut(|data| data.insert_temp(fade_id, 0.0));
            }
            ctx.animate_value_with_time(fade_id, 1.0, 0.16)
        };
        // Rune's dialog: layer-01, 12 pt corners, overlay elevation, 16 in.
        let frame = egui::Frame::new()
            .fill(theme.palette.bg_base)
            .stroke(Stroke::new(1.0, theme.palette.elevation_ring))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(16))
            .shadow(egui::epaint::Shadow {
                offset: [0, 16],
                blur: 32,
                spread: 0,
                color: theme.palette.shadow_far,
            });
        let mut close_clicked = false;
        let modal = egui::Modal::new(Id::unique(self.id_salt))
            .backdrop_color(theme.palette.scrim.gamma_multiply(fade))
            .frame(frame);
        let response = modal.show(ctx, |ui| {
            ui.set_opacity(fade);
            ui.set_width(self.width.unwrap_or_else(|| self.size.width()));
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(self.title)
                        .font(theme.medium_font(15.0))
                        .color(theme.palette.label_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(egui::Vec2::splat(20.0), egui::Sense::click());
                    let painter = ui.painter();
                    if response.hovered() {
                        painter.rect_filled(
                            rect,
                            CornerRadius::same(4),
                            theme.palette.surface_inset,
                        );
                    }
                    Icon::Close.paint(painter, rect.shrink(4.0), theme.palette.label_secondary);
                    if response.has_focus() {
                        painter.rect_stroke(
                            rect.expand(1.0),
                            CornerRadius::same(4),
                            Stroke::new(2.0, theme.palette.focus_ring),
                            egui::StrokeKind::Outside,
                        );
                    }
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, "关闭")
                    });
                    if response.clicked() {
                        close_clicked = true;
                    }
                });
            });
            ui.add_space(16.0);
            let inner = content(ui);
            ui.set_opacity(1.0);
            inner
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
