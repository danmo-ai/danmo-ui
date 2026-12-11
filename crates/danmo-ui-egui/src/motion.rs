//! Spring animation helpers with Reduce Motion support.

use egui::{Color32, Context, Id, Pos2, Ui};

use danmo_ui_core::motion::SpringSpec;
use danmo_ui_core::SpringState;

fn reduce_flag_id() -> Id {
    Id::unique("danmo-reduce-motion")
}

/// Enable or disable reduced motion for this context.
pub fn set_reduce_motion(ctx: &Context, reduce: bool) {
    ctx.data_mut(|data| data.insert_temp(reduce_flag_id(), reduce));
}

/// Whether animations should be skipped.
///
/// An explicit [`set_reduce_motion`] wins; otherwise the
/// `DANMO_REDUCE_MOTION=1` environment variable is honoured.
pub fn reduce_motion(ctx: &Context) -> bool {
    if let Some(reduce) = ctx.data(|data| data.get_temp::<bool>(reduce_flag_id())) {
        return reduce;
    }
    matches!(
        std::env::var("DANMO_REDUCE_MOTION").ok().as_deref(),
        Some("1") | Some("true") | Some("yes")
    )
}

/// Animate a scalar towards `target` with a spring, keyed by `id`.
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
    painter.circle_filled(
        center,
        radius + 1.5 + 3.5 * phase,
        danmo_ui_core::with_alpha(color, (60.0 * (1.0 - phase)) as u8),
    );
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
    }
}
