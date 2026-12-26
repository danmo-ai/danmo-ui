//! Spring/eased animation helpers with Reduce Motion support.

use egui::{Color32, Context, Id, Pos2, Ui};

use danmo_ui_core::motion::SpringSpec;
use danmo_ui_core::SpringState;

fn reduce_flag_id() -> Id {
    Id::unique("danmo-reduce-motion")
}

/// Enable or disable reduced motion for this context.
pub fn set_reduce_motion(ctx: &Context, reduce: bool) {
    ctx.data_mut(|data| data.insert_temp(reduce_flag_id(), reduce));
    sync_context(ctx);
}

/// Keep egui's built-in Area, popup and scrolling animation on the same
/// accessibility setting as Danmo's custom motion helpers.
pub(crate) fn sync_context(ctx: &Context) {
    let animation_time = if reduce_motion(ctx) {
        0.0
    } else {
        crate::theme(ctx).motion.normal
    };
    ctx.all_styles_mut(|style| style.animation_time = animation_time);
}

/// Whether animations should be skipped.
///
/// An explicit set_reduce_motion wins; otherwise the DANMO_REDUCE_MOTION=1
/// environment variable is honoured.
pub fn reduce_motion(ctx: &Context) -> bool {
    if let Some(reduce) = ctx.data(|data| data.get_temp::<bool>(reduce_flag_id())) {
        return reduce;
    }
    matches!(
        std::env::var("DANMO_REDUCE_MOTION").ok().as_deref(),
        Some("1") | Some("true") | Some("yes")
    )
}

/// Cubic ease-out: fast take-off, gentle settle. Matches the reference UI's
/// 90-170 ms ease-out transitions.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}

/// Eased 0..1 progress towards open, keyed by id.
///
/// Under Reduce Motion the target is returned immediately and no repaint is
/// requested.
pub fn ease_bool(ctx: &Context, id: Id, open: bool, seconds: f32) -> f32 {
    let target = if open { 1.0 } else { 0.0 };
    if reduce_motion(ctx) {
        return target;
    }
    ctx.animate_bool_with_time_and_easing(
        id,
        open,
        seconds.max(0.001),
        egui::emath::easing::cubic_out,
    )
}

/// Animated hover progress (0..1) for a control keyed by id.
///
/// Pass `theme.motion.hover` (or `theme.motion.fast`) as the duration.
pub fn hover(ctx: &Context, id: Id, hovered: bool, seconds: f32) -> f32 {
    ease_bool(ctx, id, hovered, seconds)
}

/// Animated press progress (0..1) for a control keyed by id.
///
/// Pass `theme.motion.press` as the duration.
pub fn press(ctx: &Context, id: Id, pressed: bool, seconds: f32) -> f32 {
    ease_bool(ctx, id, pressed, seconds)
}

/// Animated 0..1 selection/checked progress keyed by id.
pub fn toggle(ctx: &Context, id: Id, on: bool, seconds: f32) -> f32 {
    ease_bool(ctx, id, on, seconds)
}

/// One-shot entrance progress for an overlay or popup keyed by id.
///
/// The first call seeds the clock at zero, subsequent calls ease out to 1 over
/// seconds. Call forget when the overlay closes so the next opening starts
/// fresh. Under Reduce Motion this returns 1 immediately.
pub fn appear(ctx: &Context, id: Id, seconds: f32) -> f32 {
    if reduce_motion(ctx) {
        return 1.0;
    }
    let now = ctx.input(|input| input.time);
    let start = ctx
        .data(|data| data.get_temp::<f64>(id))
        .unwrap_or_else(|| {
            ctx.data_mut(|data| data.insert_temp(id, now));
            now
        });
    let t = ((now - start) / seconds.max(0.001) as f64).clamp(0.0, 1.0) as f32;
    if t < 1.0 {
        ctx.request_repaint();
    }
    ease_out(t)
}

/// Forget an appear clock so the next appearance animates from zero.
pub fn forget(ctx: &Context, id: Id) {
    ctx.data_mut(|data| data.remove::<f64>(id));
}

/// Animate a scalar towards target with a spring, keyed by id.
///
/// Under Reduce Motion the target is returned immediately and no repaint is
/// scheduled.
pub fn spring(ctx: &Context, id: Id, target: f32, spec: SpringSpec) -> f32 {
    if reduce_motion(ctx) {
        return target;
    }
    let dt = ctx.input(|input| input.stable_dt);
    let mut state = ctx
        .data(|data| data.get_temp::<SpringState>(id))
        .unwrap_or_else(|| SpringState::new(target));
    let value = state.step(spec, target, dt);
    let settled = state.settled(target);
    if settled {
        state.snap(target);
    }
    ctx.data_mut(|data| data.insert_temp(id, state));
    if !settled {
        ctx.request_repaint();
    }
    value
}

/// Spring from 0 (closed) to 1 (open).
pub fn spring_bool(ctx: &Context, id: Id, open: bool, spec: SpringSpec) -> f32 {
    let target = if open { 1.0 } else { 0.0 };
    if reduce_motion(ctx) {
        return target;
    }
    let dt = ctx.input(|input| input.stable_dt);
    let mut state = ctx
        .data(|data| data.get_temp::<SpringState>(id))
        .unwrap_or_default();
    let value = state.step(spec, target, dt);
    let settled = state.settled(target);
    if settled {
        state.snap(target);
    }
    ctx.data_mut(|data| data.insert_temp(id, state));
    if !settled {
        ctx.request_repaint();
    }
    value
}

/// A status dot that breathes while something is live.
///
/// The halo swells and fades on a slow sine, so a running tool or a waiting
/// request reads as alive without a spinner. Reduced motion pins it still.
pub fn pulse_dot(ui: &mut Ui, center: Pos2, color: Color32, radius: f32) {
    let phase = if reduce_motion(ui.ctx()) {
        0.0
    } else {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
        (ui.input(|input| input.time) as f32 * 2.6).sin() * 0.5 + 0.5
    };
    let painter = ui.painter();
    let halo = color.gamma_multiply(0.26 * (1.0 - phase));
    painter.circle_filled(center, radius + 1.5 + 3.5 * phase, halo);
    painter.circle_filled(center, radius, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use danmo_ui_core::motion;

    #[test]
    fn reduce_motion_returns_target_immediately() {
        let ctx = Context::default();
        set_reduce_motion(&ctx, true);
        assert!(reduce_motion(&ctx));
        let id = Id::unique("test-spring");
        assert_eq!(spring(&ctx, id, 1.0, motion::SNAPPY), 1.0);
        assert_eq!(spring_bool(&ctx, id, true, motion::SNAPPY), 1.0);
        assert_eq!(spring_bool(&ctx, id, false, motion::SNAPPY), 0.0);
        assert_eq!(ease_bool(&ctx, id, true, 0.1), 1.0);
        assert_eq!(appear(&ctx, id, 0.1), 1.0);
    }

    #[test]
    fn ease_out_is_monotonic_and_bounded() {
        let mut last = 0.0;
        for step in 0..=10 {
            let value = ease_out(step as f32 / 10.0);
            assert!((0.0..=1.0).contains(&value));
            assert!(value >= last);
            last = value;
        }
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
    }
}
