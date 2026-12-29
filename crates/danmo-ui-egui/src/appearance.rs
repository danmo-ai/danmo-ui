//! Window activity and following the system appearance.

use egui::{Context, Id, Ui};

use danmo_ui_core::{Theme, ThemeMode};

fn inactive_style_id() -> Id {
    Id::unique("danmo-inactive-window-style")
}

fn follow_id() -> Id {
    Id::unique("danmo-follow-system-theme")
}

/// Turn the inactive-window appearance on or off. It is on by default.
///
/// Hosts that embed egui in a child view, where the viewport reports no focus
/// while the surrounding window is active, should turn it off.
pub fn set_inactive_window_style(ctx: &Context, enabled: bool) {
    ctx.data_mut(|data| data.insert_temp(inactive_style_id(), enabled));
    ctx.request_repaint();
}

/// Whether chrome should look active. An unknown focus state counts as active.
pub fn window_active(ctx: &Context) -> bool {
    let enabled = ctx
        .data(|data| data.get_temp::<bool>(inactive_style_id()))
        .unwrap_or(true);
    !enabled || ctx.input(|input| input.viewport().focused.unwrap_or(true))
}

/// The appearance the operating system reports, if any.
pub fn system_theme_mode(ctx: &Context) -> Option<ThemeMode> {
    ctx.system_theme().map(|theme| match theme {
        egui::Theme::Dark => ThemeMode::Dark,
        egui::Theme::Light => ThemeMode::Light,
    })
}

struct FollowSystem;

impl egui::plugin::Plugin for FollowSystem {
    fn debug_name(&self) -> &'static str {
        "danmo-follow-system-theme"
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        if let Some(fallback) = ctx.data(|data| data.get_temp::<ThemeMode>(follow_id())) {
            sync(ctx, fallback);
        }
    }
}

fn sync(ctx: &Context, fallback: ThemeMode) -> ThemeMode {
    let mode = system_theme_mode(ctx).unwrap_or(fallback);
    let current = crate::theme(ctx);
    if current.mode != mode {
        crate::install_theme(ctx, &Theme::named(current.id, mode));
    }
    mode
}

/// Keep the theme in step with the system appearance, using `fallback` while
/// the system reports none. Calling [`crate::apply_theme`] stops following.
pub fn follow_system_theme(ctx: &Context, fallback: ThemeMode) -> ThemeMode {
    ctx.data_mut(|data| data.insert_temp(follow_id(), fallback));
    ctx.add_plugin(FollowSystem);
    sync(ctx, fallback)
}

/// Whether [`follow_system_theme`] is in effect.
pub fn follows_system_theme(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp::<ThemeMode>(follow_id()))
        .is_some()
}

pub(crate) fn stop_following(ctx: &Context) {
    ctx.data_mut(|data| data.remove::<ThemeMode>(follow_id()));
}
