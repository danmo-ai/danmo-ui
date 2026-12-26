//! Modal dialogs built on egui's modal container.

use egui::{Align, Context, CornerRadius, Id, Key, Layout, Stroke, Ui};

use danmo_ui_core::{Icon, TextRole};

use crate::{motion, paint, theme};

/// Dialog width presets (the reference `dialog.rs`).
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
        let previous_focus_key = fade_id.with("previous-focus");
        let was_open_key = fade_id.with("was-open");
        let was_open = ctx
            .data(|data| data.get_temp::<bool>(was_open_key))
            .unwrap_or(false);
        let opening = *open && !was_open;
        if opening {
            let previous = ctx.memory(|memory| memory.focused());
            ctx.data_mut(|data| {
                data.insert_temp(previous_focus_key, previous);
                data.insert_temp(was_open_key, true);
            });
        }
        let theme = theme(ctx);
        // Keep rendering while the close transition settles. Focus returns only
        // after the modal has actually left the screen.
        let fade = motion::ease_bool(ctx, fade_id, *open, theme.motion.control);
        if !*open && fade <= 0.0 {
            if was_open {
                let previous = ctx
                    .data(|data| data.get_temp::<Option<Id>>(previous_focus_key))
                    .flatten();
                if let Some(previous) = previous {
                    ctx.memory_mut(|memory| memory.request_focus(previous));
                }
                ctx.data_mut(|data| {
                    data.insert_temp(was_open_key, false);
                    data.insert_temp(previous_focus_key, None::<Id>);
                });
            }
            return None;
        }
        // The reference dialog: layer-01, 12 pt corners, overlay elevation, 16 in.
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
            if !*open {
                ui.disable();
            }
            let requested = self.width.unwrap_or_else(|| self.size.width());
            let max_width = (ctx.content_rect().width() - 32.0).max(240.0);
            ui.set_width(requested.min(max_width));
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
                    let hover_t = motion::hover(
                        ui.ctx(),
                        response.id.with("hover"),
                        response.hovered(),
                        theme.motion.hover,
                    );
                    let press_t = motion::press(
                        ui.ctx(),
                        response.id.with("press"),
                        response.is_pointer_button_down_on(),
                        theme.motion.press,
                    );
                    if hover_t > 0.0 {
                        painter.rect_filled(
                            rect,
                            CornerRadius::same(4),
                            paint::fade(theme.palette.surface_inset, hover_t * (1.0 - press_t)),
                        );
                    }
                    if press_t > 0.0 {
                        painter.rect_filled(
                            rect,
                            CornerRadius::same(4),
                            paint::fade(theme.palette.surface_inset_hover, press_t),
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
                    if opening {
                        response.request_focus();
                    }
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

        let escaped = *open && ctx.input(|i| i.key_pressed(Key::Escape));
        let backdrop = *open && self.close_on_backdrop && response.backdrop_response.clicked();
        if close_clicked || escaped || backdrop {
            *open = false;
        }
        Some(response.inner)
    }
}

/// A themed confirmation dialog. Returns `true` on the confirm frame.
#[allow(clippy::too_many_arguments)]
pub fn confirm(
    ctx: &Context,
    id_salt: &str,
    open: &mut bool,
    title: &str,
    message: &str,
    confirm_label: &str,
    cancel_label: &str,
    danger: bool,
) -> bool {
    let theme = theme(ctx);
    let mut confirmed = false;
    let mut is_open = *open;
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
                if crate::Button::new(cancel_label).show(ui).clicked() {
                    close_requested = true;
                }
            });
        });
    });
    if close_requested || confirmed {
        is_open = false;
    }
    *open = is_open;
    confirmed
}
