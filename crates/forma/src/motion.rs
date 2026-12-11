//! Material 3 Expressive spring motion.
//!
//! Forma uses a damped harmonic oscillator as an approximation of the
//! Material 3 Expressive spring model. The public presets keep the damping
//! coefficient (not the damping ratio) used by the design system.
//!
//! # Integrator stability
//!
//! [`Spring::step`] advances the simulation with semi-implicit (symplectic)
//! Euler. Incoming `dt` is clamped to `[0, 0.1]` seconds and split into
//! substeps of at most `1/240` seconds before integration, so frame hitches do
//! not destabilize the spring. Non-finite state, targets, and time steps are
//! sanitized to finite values, and the integrator never panics.

use libm::{fabsf, sqrtf};

/// Maximum time step accepted in one call to [`Spring::step`].
pub const MAX_STEP_SECONDS: f32 = 0.1;
/// Largest integration substep used internally.
pub const MAX_SUBSTEP_SECONDS: f32 = 1.0 / 240.0;
/// Position tolerance used by [`Spring::is_settled`].
pub const SETTLE_POSITION_TOLERANCE: f32 = 0.001;
/// Velocity tolerance used by [`Spring::is_settled`].
pub const SETTLE_VELOCITY_TOLERANCE: f32 = 0.01;

const MAX_SUBSTEPS: usize = 32;

/// Spring constants; damping is the damping coefficient, not the ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
}

/// Mutable position/velocity for a spring animation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpringState {
    pub position: f32,
    pub velocity: f32,
}

impl Spring {
    pub const SPATIAL_FAST: Self = Self::new(1400.0, 0.9, 1.0);
    pub const SPATIAL_DEFAULT: Self = Self::new(700.0, 0.9, 1.0);
    pub const SPATIAL_SLOW: Self = Self::new(300.0, 0.9, 1.0);
    pub const EFFECTS_FAST: Self = Self::new(3800.0, 0.8, 1.0);
    pub const EFFECTS_DEFAULT: Self = Self::new(1600.0, 0.8, 1.0);
    pub const EFFECTS_SLOW: Self = Self::new(800.0, 0.8, 1.0);

    pub const fn new(stiffness: f32, damping: f32, mass: f32) -> Self {
        Self {
            stiffness,
            damping,
            mass,
        }
    }

    /// Returns the dimensionless damping ratio
    /// `damping / (2 * sqrt(stiffness * mass))`.
    ///
    /// A ratio below one is underdamped, one is critically damped, and above
    /// one is overdamped. Non-physical springs return `0.0` when they have no
    /// damping and `f32::INFINITY` when they have damping but no restoring
    /// force or mass.
    pub fn damping_ratio(&self) -> f32 {
        let (stiffness, damping, mass) = self.parameters();
        let denominator = 2.0 * sqrtf(stiffness * mass);
        if denominator.is_finite() && denominator > 0.0 {
            damping / denominator
        } else if damping > 0.0 {
            f32::INFINITY
        } else {
            0.0
        }
    }

    /// Advances the state by `dt` seconds and returns whether it is settled.
    ///
    /// The integrator uses semi-implicit Euler with internal substepping. A
    /// zero, negative, or non-finite `dt` performs no integration and simply
    /// reports the current settled state.
    pub fn step(&self, state: &mut SpringState, target: f32, dt: f32) -> bool {
        if !state.position.is_finite() {
            state.position = 0.0;
        }
        if !state.velocity.is_finite() {
            state.velocity = 0.0;
        }

        let target = if target.is_finite() { target } else { 0.0 };
        let dt = if dt.is_finite() { dt } else { 0.0 };
        let dt = dt.clamp(0.0, MAX_STEP_SECONDS);

        if dt == 0.0 {
            return self.is_settled(state, target);
        }

        let (stiffness, damping, mass) = self.parameters();
        let mut remaining = dt;
        let mut substeps = 0;
        while remaining > 0.0 && substeps < MAX_SUBSTEPS {
            let h = if remaining > MAX_SUBSTEP_SECONDS {
                MAX_SUBSTEP_SECONDS
            } else {
                remaining
            };

            let acceleration =
                (stiffness * (target - state.position) - damping * state.velocity) / mass;
            let mut velocity = state.velocity + acceleration * h;
            let mut position = state.position + velocity * h;

            if !velocity.is_finite() {
                velocity = 0.0;
            }
            if !position.is_finite() {
                // Extreme but finite inputs can overflow; snap safely to the
                // target rather than propagating an infinity.
                position = target;
                velocity = 0.0;
            }

            state.position = position;
            state.velocity = velocity;
            remaining -= h;
            substeps += 1;
        }

        self.is_settled(state, target)
    }

    /// Returns whether the state is within the settle tolerances of `target`.
    ///
    /// Non-finite positions, velocities, or targets are never settled.
    pub fn is_settled(&self, state: &SpringState, target: f32) -> bool {
        if !state.position.is_finite() || !state.velocity.is_finite() || !target.is_finite() {
            return false;
        }
        fabsf(state.position - target) <= SETTLE_POSITION_TOLERANCE
            && fabsf(state.velocity) <= SETTLE_VELOCITY_TOLERANCE
    }

    fn parameters(&self) -> (f32, f32, f32) {
        let mass = if self.mass.is_finite() && self.mass > 1.0e-6 {
            self.mass
        } else {
            1.0
        };
        let stiffness = if self.stiffness.is_finite() && self.stiffness >= 0.0 {
            self.stiffness
        } else {
            0.0
        };
        let damping = if self.damping.is_finite() && self.damping >= 0.0 {
            self.damping
        } else {
            0.0
        };
        (stiffness, damping, mass)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undamped_spring_oscillates_and_stays_finite() {
        let spring = Spring::new(100.0, 0.0, 1.0);
        let mut state = SpringState::default();
        let dt = 1.0 / 60.0;
        let mut minimum = f32::MAX;
        let mut maximum = f32::MIN;

        for _ in 0..1000 {
            spring.step(&mut state, 1.0, dt);
            assert!(state.position.is_finite());
            assert!(state.velocity.is_finite());
            minimum = if state.position < minimum {
                state.position
            } else {
                minimum
            };
            maximum = if state.position > maximum {
                state.position
            } else {
                maximum
            };
        }

        assert!(maximum > 1.1, "expected an overshoot, max was {maximum}");
        assert!(minimum < 0.9, "expected a return swing, min was {minimum}");
        assert!(maximum - minimum > 1.0);
    }

    #[test]
    fn critically_damped_spring_converges_without_overshoot() {
        let spring = Spring::new(100.0, 20.0, 1.0);
        assert!((spring.damping_ratio() - 1.0).abs() < 1.0e-5);

        let mut state = SpringState::default();
        let dt = 1.0 / 60.0;
        let mut maximum = f32::MIN;
        for _ in 0..120 {
            spring.step(&mut state, 1.0, dt);
            maximum = if state.position > maximum {
                state.position
            } else {
                maximum
            };
        }

        assert!(
            maximum <= 1.01,
            "critically damped spring overshot to {maximum}"
        );
        assert!(spring.is_settled(&state, 1.0));
    }

    #[test]
    fn overdamped_spring_converges_monotonically() {
        let spring = Spring::new(100.0, 40.0, 1.0);
        assert!(spring.damping_ratio() > 1.5);

        let mut state = SpringState::default();
        let dt = 1.0 / 60.0;
        let mut previous = state.position;
        let mut position_after_half_second = 0.0;
        for step in 0..480 {
            spring.step(&mut state, 1.0, dt);
            if step == 29 {
                position_after_half_second = state.position;
            }
            assert!(
                state.position >= previous - 1.0e-5,
                "overdamped spring reversed direction"
            );
            assert!(state.position <= 1.0 + 1.0e-5);
            previous = state.position;
        }

        let critical = Spring::new(100.0, 20.0, 1.0);
        let mut critical_state = SpringState::default();
        for _ in 0..30 {
            critical.step(&mut critical_state, 1.0, dt);
        }
        assert!(
            position_after_half_second < critical_state.position,
            "overdamped spring should lag the critically damped spring"
        );

        assert!(spring.is_settled(&state, 1.0));
    }

    #[test]
    fn stable_across_supported_time_steps() {
        let spring = Spring::new(100.0, 20.0, 1.0);
        for dt in [1.0 / 240.0, 1.0 / 60.0, 0.1] {
            let mut state = SpringState {
                position: 4.0,
                velocity: 0.0,
            };
            for _ in 0..2000 {
                spring.step(&mut state, 5.0, dt);
                assert!(state.position.is_finite());
                assert!(state.velocity.is_finite());
                assert!((state.position - 5.0).abs() <= 2.0);
            }
            assert!(
                spring.is_settled(&state, 5.0),
                "spring did not settle at dt {dt}, state {state:?}"
            );
        }
    }

    #[test]
    fn invalid_inputs_are_sanitized() {
        let spring = Spring::new(100.0, 20.0, 1.0);
        let mut state = SpringState {
            position: f32::NAN,
            velocity: f32::INFINITY,
        };
        let settled = spring.step(&mut state, f32::NAN, f32::NAN);
        assert!(state.position.is_finite());
        assert!(state.velocity.is_finite());
        assert!(settled);

        let mut state = SpringState {
            position: 0.25,
            velocity: 1.5,
        };
        let before = state;
        let settled = spring.step(&mut state, 3.0, 0.0);
        assert_eq!(state, before);
        assert_eq!(settled, spring.is_settled(&state, 3.0));

        let mut state = SpringState {
            position: f32::NEG_INFINITY,
            velocity: 0.0,
        };
        spring.step(&mut state, 1.0, 1.0 / 60.0);
        assert!(state.position.is_finite());
        assert!(state.velocity.is_finite());
    }

    #[test]
    fn preset_damping_ratios_are_sane() {
        for spring in [
            Spring::SPATIAL_FAST,
            Spring::SPATIAL_DEFAULT,
            Spring::SPATIAL_SLOW,
            Spring::EFFECTS_FAST,
            Spring::EFFECTS_DEFAULT,
            Spring::EFFECTS_SLOW,
        ] {
            let ratio = spring.damping_ratio();
            assert!(ratio > 0.0, "ratio should be positive, got {ratio}");
            assert!(ratio < 3.0, "ratio should be small, got {ratio}");
            assert!(ratio.is_finite());
        }
    }

    #[test]
    fn large_finite_inputs_do_not_produce_nan() {
        let spring = Spring::new(1.0e30, 1.0e30, 1.0);
        let mut state = SpringState {
            position: 1.0e38,
            velocity: -1.0e38,
        };
        spring.step(&mut state, -1.0e38, 0.1);
        assert!(state.position.is_finite());
        assert!(state.velocity.is_finite());
    }
}
