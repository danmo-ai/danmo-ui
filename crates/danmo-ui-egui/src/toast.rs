//! Toast host: transient notifications anchored to the bottom-right corner.
//!
//! Sonner-style: five seconds, at most three stacked cards, an icon and
//! copy hierarchy, and optional action buttons.

use egui::{Align2, Context, Id, Vec2};

use danmo_ui_core::Icon;

use crate::{Button, ControlSize, ThemeExt, Tone};

#[derive(Clone, Debug)]
struct Toast {
    title: String,
    description: Option<String>,
    tone: Tone,
    created: f64,
    duration: f64,
    action: Option<(String, String)>,
}

/// Maximum number of toasts kept on screen at once.
const MAX_VISIBLE: usize = 3;

/// The reference toast duration.
const DURATION: f64 = 5.0;

/// Repeated identical toasts inside this window refresh the newest one instead
/// of stacking duplicates.
const COALESCE_SECONDS: f64 = 0.4;

#[derive(Clone, Debug, Default)]
pub struct ToastHost {
    toasts: Vec<Toast>,
    clicked_action: Option<String>,
}

impl ToastHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, ctx: &Context, text: impl Into<String>, tone: Tone) {
        self.push_with(ctx, text, None, tone);
    }

    /// A toast with a title and an 11/440 description line.
    pub fn push_with(
        &mut self,
        ctx: &Context,
        title: impl Into<String>,
        description: Option<String>,
        tone: Tone,
    ) {
        let now = ctx.input(|input| input.time);
        let title = title.into();
        if let Some(latest) = self.toasts.last_mut() {
            if latest.tone == tone
                && latest.title == title
                && latest.description == description
                && now - latest.created < COALESCE_SECONDS
            {
                latest.created = now;
                return;
            }
        }
        while self.toasts.len() >= MAX_VISIBLE {
            self.toasts.remove(0);
        }
        self.toasts.push(Toast {
            title,
            description,
            tone,
            created: now,
            duration: DURATION,
            action: None,
        });
    }

    /// Add an action button to the newest toast; `take_action` reports clicks.
    pub fn action(&mut self, id: impl Into<String>, label: impl Into<String>) {
        if let Some(toast) = self.toasts.last_mut() {
            toast.action = Some((id.into(), label.into()));
        }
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

    /// The action id clicked during the last frame, if any.
    pub fn take_action(&mut self) -> Option<String> {
        self.clicked_action.take()
    }

    pub fn show(&mut self, ctx: &Context) {
        self.clicked_action = None;
        if self.toasts.is_empty() {
            return;
        }
        let now = ctx.input(|input| input.time);
        self.toasts
            .retain(|toast| now - toast.created < toast.duration);
        if self.toasts.is_empty() {
            return;
        }
        let theme = ctx.danmo_theme();
        let fade_secs = theme.motion.disclosure as f64;
        let animating = self.toasts.iter().any(|toast| {
            let age = now - toast.created;
            age < fade_secs || toast.duration - age < fade_secs
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(if animating {
            16
        } else {
            100
        }));
        let reduce = crate::motion::reduce_motion(ctx);
        let mut clicked = None;
        egui::Area::new(Id::unique("danmo-toast-host"))
            .fade_in(false)
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -20.0))
            .order(egui::Order::Foreground)
            .interactable(true)
            .show(ctx, |ui| {
                ui.set_max_width(380.0);
                for toast in self.toasts.iter_mut() {
                    let age = now - toast.created;
                    let remain = toast.duration - age;
                    let opacity = if reduce {
                        1.0
                    } else {
                        let enter =
                            crate::motion::ease_out((age / fade_secs).clamp(0.0, 1.0) as f32);
                        let exit =
                            crate::motion::ease_out((remain / fade_secs).clamp(0.0, 1.0) as f32);
                        enter.min(exit)
                    };
                    ui.set_opacity(opacity);
                    // Six points of vertical settling make entrance, expiry and
                    // stack movement feel connected without drawing attention.
                    ui.add_space(8.0 + (1.0 - opacity) * 6.0);
                    let response = egui::Frame::new()
                        .fill(theme.palette.bg_base)
                        .stroke(egui::Stroke::new(1.0, theme.palette.elevation_ring))
                        .corner_radius(egui::CornerRadius::same(6))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 8],
                            blur: 16,
                            spread: 0,
                            color: theme.palette.shadow_far,
                        })
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(332.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let (icon, color) = toast_icon(&theme, toast.tone);
                                icon.paint(
                                    ui.painter(),
                                    egui::Rect::from_min_size(ui.cursor().min, Vec2::splat(16.0)),
                                    color,
                                );
                                ui.add_space(20.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(
                                        egui::RichText::new(&toast.title)
                                            .font(theme.medium_font(danmo_ui_core::spec::UI.size))
                                            .color(theme.palette.label_primary),
                                    );
                                    if let Some(description) = &toast.description {
                                        ui.label(
                                            egui::RichText::new(description)
                                                .font(theme.small_font())
                                                .color(theme.palette.label_secondary),
                                        );
                                    }
                                });
                            });
                            if let Some((id, label)) = &toast.action {
                                ui.add_space(8.0);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if Button::new(label)
                                            .size(ControlSize::Small)
                                            .show(ui)
                                            .clicked()
                                        {
                                            clicked = Some(id.clone());
                                        }
                                    },
                                );
                            }
                        });
                    if response.response.hovered() {
                        // Hovering a toast pauses its timer.
                        toast.created += ctx.input(|i| i.stable_dt) as f64;
                    }
                    ui.set_opacity(1.0);
                }
            });
        if let Some(id) = clicked {
            self.toasts.clear();
            self.clicked_action = Some(id);
        }
    }
}

fn toast_icon(theme: &danmo_ui_core::Theme, tone: Tone) -> (Icon, egui::Color32) {
    match tone {
        Tone::Success => (Icon::Check, theme.palette.success),
        Tone::Warning => (Icon::Alert, theme.palette.warning),
        Tone::Danger => (Icon::Alert, theme.palette.danger),
        Tone::Accent => (Icon::Info, theme.palette.accent_text),
        Tone::Neutral => (Icon::Info, theme.palette.label_secondary),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_is_capped_and_keeps_newest() {
        let ctx = Context::default();
        let mut host = ToastHost::new();
        for index in 0..10 {
            host.push(&ctx, format!("toast {index}"), Tone::Neutral);
        }
        assert_eq!(host.toasts.len(), MAX_VISIBLE);
        assert_eq!(host.toasts.last().unwrap().title, "toast 9");
    }

    #[test]
    fn identical_toasts_coalesce() {
        let ctx = Context::default();
        let mut host = ToastHost::new();
        host.success(&ctx, "saved");
        host.success(&ctx, "saved");
        assert_eq!(host.toasts.len(), 1);
        host.success(&ctx, "other");
        assert_eq!(host.toasts.len(), 2);
    }
}
