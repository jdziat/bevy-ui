//! OS-authentic motion curves, critically damped springs, look knobs, and reduced-motion-aware
//! ECS transitions ported from manta-ray (`motion.rs`, `gnome_motion`, `fluent_motion`, `kde_motion`).

use bevy::prelude::*;
use bevy_ui_core::tokens::{Tokens, macos_motion as mac};

/// Reduced-motion flag passed to animation helpers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Motion {
    pub reduced_motion: bool,
}

impl Motion {
    pub const REDUCED: Self = Self {
        reduced_motion: true,
    };
    pub const FULL: Self = Self {
        reduced_motion: false,
    };
}

/// Cubic bezier control points `(x1, y1, x2, y2)` for OS-specific easing curves.
pub const GNOME_OUT_BEZIER: [f32; 4] = [0.25_f32, 0.46_f32, 0.45_f32, 0.94_f32];
pub const FLUENT_DECELERATE_BEZIER: [f32; 4] = [0.0_f32, 0.0_f32, 0.0_f32, 1.0_f32];
pub const FLUENT_ACCELERATE_BEZIER: [f32; 4] = [0.9_f32, 0.1_f32, 1.0_f32, 0.2_f32];
pub const KDE_OUT_BEZIER: [f32; 4] = [0.33_f32, 1.0_f32, 0.68_f32, 1.0_f32];

/// Evaluate a CSS `cubic-bezier(x1, y1, x2, y2)` at progress `x` in `0..=1`.
pub fn cubic_bezier(p: [f32; 4], x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0_f32 {
        return 0.0_f32;
    }
    if x >= 1.0_f32 {
        return 1.0_f32;
    }
    let [x1, y1, x2, y2] = p;
    let sample = |a1: f32, a2: f32, t: f32| -> f32 {
        let u = 1.0_f32 - t;
        3.0_f32 * u * u * t * a1 + 3.0_f32 * u * t * t * a2 + t * t * t
    };
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    let mut t = x;
    for _ in 0..12 {
        t = 0.5_f32 * (lo + hi);
        let sx = sample(x1, x2, t);
        if (sx - x).abs() < 1e-4_f32 {
            break;
        }
        if sx < x {
            lo = t;
        } else {
            hi = t;
        }
    }
    sample(y1, y2, t).clamp(0.0_f32, 1.0_f32)
}

/// Easing function for UI transitions, including per-OS curves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ease {
    Linear,
    /// Generic ease-out cubic: `1 - (1 - t)^3`.
    #[default]
    OutCubic,
    /// Core Animation ease-out.
    MacOut,
    /// A normalized, critically damped step response with an exact settling deadline.
    MacSwitch,
    /// libadwaita GNOME 48 curve `cubic-bezier(0.25, 0.46, 0.45, 0.94)`.
    GnomeOut,
    /// Windows 11 Fluent decelerate `cubic-bezier(0, 0, 0, 1)`.
    FluentDecelerate,
    /// Windows 11 Fluent accelerate `cubic-bezier(0.9, 0.1, 1, 0.2)`.
    FluentAccelerate,
    /// KDE Plasma 6 Breeze curve `cubic-bezier(0.33, 1, 0.68, 1)`.
    KdeOut,
}

impl Ease {
    pub fn sample(self, t: f32) -> f32 {
        let t = if t.is_finite() {
            t.clamp(0.0_f32, 1.0_f32)
        } else {
            1.0_f32
        };
        match self {
            Ease::Linear => t,
            Ease::OutCubic => {
                if t >= 1.0_f32 {
                    1.0_f32
                } else {
                    let u = 1.0_f32 - t;
                    1.0_f32 - u * u * u
                }
            }
            Ease::MacOut => cubic_bezier(mac::EASE_OUT, t),
            Ease::MacSwitch => {
                let response = |x: f32| 1.0 - (1.0 + x) * (-x).exp();
                response(mac::SWITCH_RESPONSE * t) / response(mac::SWITCH_RESPONSE)
            }
            Ease::GnomeOut => cubic_bezier(GNOME_OUT_BEZIER, t),
            Ease::FluentDecelerate => cubic_bezier(FLUENT_DECELERATE_BEZIER, t),
            Ease::FluentAccelerate => cubic_bezier(FLUENT_ACCELERATE_BEZIER, t),
            Ease::KdeOut => cubic_bezier(KDE_OUT_BEZIER, t),
        }
    }

    /// The idiomatic ease-out curve for the active OS skin.
    pub fn for_tokens(t: &Tokens) -> Self {
        if t.gnome_flat {
            Ease::GnomeOut
        } else if t.windows_fluent {
            Ease::FluentDecelerate
        } else if t.kde_flat {
            Ease::KdeOut
        } else if t.is_macos_family() {
            Ease::MacOut
        } else {
            Ease::OutCubic
        }
    }
}

/// Hover transition duration in ms for the active OS skin.
pub fn hover_duration_ms(t: &Tokens) -> f32 {
    if t.windows_fluent {
        83.0_f32
    } else if t.kde_flat {
        150.0_f32
    } else if t.gnome_flat {
        200.0_f32
    } else {
        mac::HOVER_MS
    }
}

/// Switch / selection transition duration in ms for the active OS skin.
pub fn select_duration_ms(t: &Tokens) -> f32 {
    if t.windows_fluent {
        167.0_f32
    } else if t.kde_flat {
        150.0_f32
    } else if t.gnome_flat {
        200.0_f32
    } else {
        mac::SWITCH_MS
    }
}

/// Critically damped spring (no overshoot; closed-form exact for any `dt`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub pos: f32,
    pub vel: f32,
}

impl Spring {
    pub const OMEGA: f32 = 22.0_f32;

    pub const fn at(pos: f32) -> Self {
        Self { pos, vel: 0.0_f32 }
    }

    pub fn step(&mut self, target: f32, dt: f32, omega: f32, reduced: bool) {
        if reduced || !dt.is_finite() || dt <= 0.0_f32 {
            if reduced {
                *self = Self::at(target);
            }
            return;
        }
        let a = self.pos - target;
        let b = self.vel + omega * a;
        let e = (-omega * dt).exp();
        self.pos = target + (a + b * dt) * e;
        self.vel = (self.vel - omega * b * dt) * e;
    }

    pub fn settled(&self, target: f32, eps: f32) -> bool {
        (self.pos - target).abs() <= eps && self.vel.abs() <= eps * 4.0_f32
    }
}

/// Shadow parameters from a user theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowKnob {
    pub blur: f32,
    pub y: f32,
    pub alpha: f32,
}

/// Motion lengths, window chrome knobs, and material settings resolved from a user theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookKnobs {
    pub glass_base: bool,
    pub hover_ms: f32,
    pub press_ms: f32,
    pub popover_ms: f32,
    pub select_ms: f32,
    pub ease: Ease,
    pub spring_omega: f32,
    pub window_radius: f32,
    pub hairline_alpha: f32,
    pub ground_strength: f32,
    pub blob_alpha: Option<[f32; 3]>,
    pub sidebar_alpha: Option<f32>,
    pub capsule_alpha: Option<f32>,
    pub card_shadow: Option<ShadowKnob>,
    pub popover_shadow: Option<ShadowKnob>,
    pub alert_shadow: Option<ShadowKnob>,
}

impl Default for LookKnobs {
    fn default() -> Self {
        Self {
            glass_base: false,
            hover_ms: mac::HOVER_MS,
            press_ms: mac::PRESS_MS,
            popover_ms: mac::POPOVER_MS,
            select_ms: mac::SEGMENT_MS,
            ease: Ease::MacOut,
            spring_omega: 24.0_f32,
            window_radius: 12.0_f32,
            hairline_alpha: 0.14_f32,
            ground_strength: 1.0_f32,
            blob_alpha: None,
            sidebar_alpha: None,
            capsule_alpha: None,
            card_shadow: None,
            popover_shadow: None,
            alert_shadow: None,
        }
    }
}

/// Smooth scalar transition component (hover fill, switch thumb slide, disclosure chevron).
/// Respects `UiTheme::reduced_motion()` by snapping immediately to `target`.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiTransition {
    pub current: f32,
    pub target: f32,
    pub duration_ms: f32,
    pub ease: Ease,
    from: f32,
    destination: f32,
    elapsed_ms: f32,
}

impl UiTransition {
    pub const fn new(initial: f32, duration_ms: f32) -> Self {
        Self {
            from: initial,
            destination: initial,
            elapsed_ms: 0.0,
            current: initial,
            target: initial,
            duration_ms,
            ease: Ease::OutCubic,
        }
    }

    pub fn with_ease(mut self, ease: Ease) -> Self {
        self.ease = ease;
        self
    }

    pub fn value(&self) -> f32 {
        self.current
    }

    pub fn is_animating(&self) -> bool {
        self.current != self.target
    }

    pub fn step(&mut self, dt_secs: f32, reduced_motion: bool) {
        if self.destination != self.target {
            self.from = self.current;
            self.destination = self.target;
            self.elapsed_ms = 0.0;
        }
        if reduced_motion || self.duration_ms <= 0.0 {
            self.current = self.target;
            return;
        }
        self.elapsed_ms += dt_secs.max(0.0) * 1000.0;
        self.current = if self.elapsed_ms >= self.duration_ms {
            self.target
        } else {
            let p = self.ease.sample(self.elapsed_ms / self.duration_ms);
            self.from + (self.target - self.from) * p
        };
    }
}

/// Resource reporting whether any [`UiTransition`] moved on the last frame (so reactive apps keep animating).
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct ActiveTransitions(pub bool);

/// System set in [`Update`] where [`MotionPlugin`] advances [`UiTransition`] components and
/// updates [`ActiveTransitions`].
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MotionTickSet;

/// Plugin advancing [`UiTransition`] components each frame.
pub struct MotionPlugin;

impl Plugin for MotionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActiveTransitions>()
            .add_systems(Update, tick_transitions.in_set(MotionTickSet));
    }
}

pub(crate) fn frame_secs(time: Option<&Time<Real>>) -> f32 {
    time.map_or(0.016, Time::delta_secs)
}

pub(crate) fn tick_transitions(
    time: Option<Res<Time<Real>>>,
    theme: Res<crate::theme::UiTheme>,
    mut active: ResMut<ActiveTransitions>,
    mut q: Query<&mut UiTransition>,
) {
    let dt = frame_secs(time.as_deref());
    let reduced = theme.reduced_motion();
    let mut any = false;
    for mut tr in &mut q {
        if tr.is_animating() {
            tr.step(dt, reduced);
            if tr.is_animating() {
                any = true;
            }
        }
    }
    active.0 = any;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_transition_eases_in_both_directions_and_reverses_in_place() {
        let mut tr = UiTransition::new(0.0, 200.0);
        tr.target = 1.0;
        tr.step(0.100, false);
        assert_eq!(tr.value(), 0.875);
        tr.target = 0.0;
        tr.step(0.0, false);
        assert_eq!(tr.value(), 0.875);
        tr.step(0.100, false);
        assert_eq!(tr.value(), 0.109375);
        tr.step(0.100, false);
        assert_eq!(tr.value(), 0.0);
        tr.target = 1.0;
        tr.step(0.0, true);
        assert_eq!(tr.value(), 1.0);
    }
}
