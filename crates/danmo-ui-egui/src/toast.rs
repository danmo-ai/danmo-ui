//! Toast host: transient notifications anchored to the bottom-right corner.

use egui::{Align2, Context, Id, Vec2};

use crate::{Notice, ThemeExt, Tone};

#[derive(Clone, Debug)]
struct Toast {
    text: String,
    tone: Tone,
    created: f64,
    duration: f64,
}

#[derive(Clone, Debug, Default)]
pub struct ToastHost {
    toasts: Vec<Toast>,
}

impl ToastHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, ctx: &Context, text: impl Into<String>, tone: Tone) {
        self.toasts.push(Toast {
            text: text.into(),
            tone,
            created: ctx.input(|input| input.time),
            duration: 2.6,
        });
    }

    pub fn success(&mut self, ctx: &Context, text: impl Into<String>) {
        self.push(ctx, text, Tone::Success);
    }

    pub fn info(&mut self, ctx: &Context, text: impl Into<String>) {
        self.push(ctx, text, Tone::Accent);
    }

    pub fn warning(&mut self, ctx: &Context, text: impl Into<String>) {
        self.push(ctx, text, Tone::Warning);
    }

    pub fn danger(&mut self, ctx: &Context, text: impl Into<String>) {
        self.push(ctx, text, Tone::Danger);
    }

    pub fn is_empty(&self) -> bool {
        self.toasts.is_empty()
    }

    pub fn show(&mut self, ctx: &Context) {
        if self.toasts.is_empty() {
            return;
        }
        let now = ctx.input(|input| input.time);
        self.toasts
            .retain(|toast| now - toast.created < toast.duration);
        if self.toasts.is_empty() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        let theme = ctx.danmo_theme();
        egui::Area::new(Id::unique("danmo-toast-host"))
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -20.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.set_max_width(360.0);
                for toast in self.toasts.iter().rev() {
                    egui::Frame::new()
                        .fill(theme.palette.bg_elevated)
                        .stroke(egui::Stroke::new(1.0, theme.palette.border))
                        .corner_radius(egui::CornerRadius::same(theme.radius.control))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 8],
                            blur: 24,
                            spread: 0,
                            color: theme.palette.shadow,
                        })
                        .inner_margin(egui::Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            notice_for(&toast.tone, &toast.text).show(ui);
                        });
                    ui.add_space(6.0);
                }
            });
    }
}

fn notice_for<'a>(tone: &'a Tone, text: &'a str) -> Notice<'a> {
    match tone {
        Tone::Success => Notice::success(text),
        Tone::Warning => Notice::warning(text),
        Tone::Danger => Notice::danger(text),
        Tone::Accent | Tone::Neutral => Notice::info(text),
    }
}
