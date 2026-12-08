//! Spring animation helpers with Reduce Motion support.

use egui::{Context, Id};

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
