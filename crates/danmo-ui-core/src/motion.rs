//! Spring motion presets shared by every animated component.
//!
//! Components accept a [`SpringSpec`] and animate towards a target with
//! semi-implicit Euler integration. Applications can also pass a preset from
//! this module, e.g. `Drawer::motion(motion::SMOOTH)`. The drawer default is
//! [`SNAPPY`].

/// A damped spring: stiffness, damping and mass in arbitrary units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringSpec {
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
}

impl SpringSpec {
    pub const fn new(stiffness: f32, damping: f32, mass: f32) -> Self {
        Self {
            stiffness,
            damping,
            mass,
        }
    }

    /// Advance `state` towards `target` by `dt` seconds.
    pub fn step(self, state: &mut SpringState, target: f32, dt: f32) -> f32 {
        let dt = dt.clamp(0.0, 0.1);
        if dt == 0.0 || self.stiffness <= 0.0 || self.mass <= 0.0 {
            return state.value;
        }
        let substeps = ((dt / (1.0 / 240.0)).ceil() as usize).max(1);
        let h = dt / substeps as f32;
        for _ in 0..substeps {
            let accel = (-self.stiffness * (state.value - target) - self.damping * state.velocity)
                / self.mass;
            state.velocity += accel * h;
            state.value += state.velocity * h;
        }
        state.value
    }

    /// Whether the spring has come to rest at `target`.
    pub fn settled(self, state: &SpringState, target: f32) -> bool {
        (state.value - target).abs() < 0.001 && state.velocity.abs() < 0.01
    }
}

/// Position and velocity of a spring.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpringState {
    pub value: f32,
    pub velocity: f32,
}

impl SpringState {
    pub fn new(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
        }
    }

    pub fn step(&mut self, spec: SpringSpec, target: f32, dt: f32) -> f32 {
        spec.step(self, target, dt)
    }

    pub fn settled(&self, target: f32) -> bool {
        (self.value - target).abs() < 0.001 && self.velocity.abs() < 0.01
    }

    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.velocity = 0.0;
    }
}

/// Fast, almost critically damped: 180 ms UI transitions.
pub const SNAPPY: SpringSpec = SpringSpec::new(420.0, 42.0, 1.0);
/// Standard panel and page motion.
pub const SMOOTH: SpringSpec = SpringSpec::new(240.0, 30.0, 1.0);
/// Slow, calm transitions for large surfaces.
pub const GENTLE: SpringSpec = SpringSpec::new(150.0, 24.0, 1.0);
/// Playful overshoot for small indicators.
pub const BOUNCY: SpringSpec = SpringSpec::new(360.0, 20.0, 1.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn springs_converge_on_target() {
        for spec in [SNAPPY, SMOOTH, GENTLE, BOUNCY] {
            let mut state = SpringState::default();
            for _ in 0..240 {
                state.step(spec, 1.0, 1.0 / 60.0);
            }
            assert!(
                (state.value - 1.0).abs() < 0.01,
                "{spec:?} -> {}",
                state.value
            );
            assert!(state.settled(1.0), "{spec:?} not settled");
        }
    }

    #[test]
    fn snappy_settles_faster_than_gentle() {
        let mut snappy = SpringState::default();
        let mut gentle = SpringState::default();
        let mut snappy_frame = None;
        let mut gentle_frame = None;
        for frame in 0..120 {
            snappy.step(SNAPPY, 1.0, 1.0 / 60.0);
            gentle.step(GENTLE, 1.0, 1.0 / 60.0);
            if snappy_frame.is_none() && snappy.settled(1.0) {
                snappy_frame = Some(frame);
            }
            if gentle_frame.is_none() && gentle.settled(1.0) {
                gentle_frame = Some(frame);
            }
        }
        assert!(snappy_frame < gentle_frame);
    }
}
