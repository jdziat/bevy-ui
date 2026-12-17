//! Motion curves, look knobs, and reduced-motion-aware ECS transitions.

use bevy::prelude::*;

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

/// Easing function for UI transitions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ease {
    Linear,
    #[default]
    OutCubic,
}

impl Ease {
    pub fn sample(self, t: f32) -> f32 {
        let t = t.clamp(0.0_f32, 1.0_f32);
        match self {
            Ease::Linear => t,
            Ease::OutCubic => {
                let u = 1.0_f32 - t;
                1.0_f32 - u * u * u
            }
        }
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
            hover_ms: 120.0_f32,
            press_ms: 80.0_f32,
            popover_ms: 140.0_f32,
            select_ms: 160.0_f32,
            ease: Ease::OutCubic,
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

/// Smooth scalar transition component (e.g. hover glow, switch thumb, disclosure chevron).
/// Respects `UiTheme::reduced_motion()` by snapping immediately to `target`.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiTransition {
    pub current: f32,
    pub target: f32,
    pub duration_ms: f32,
    pub ease: Ease,
}

impl UiTransition {
    pub const fn new(initial: f32, duration_ms: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            duration_ms,
            ease: Ease::OutCubic,
        }
    }

    pub fn value(&self) -> f32 {
        self.ease.sample(self.current)
    }

    pub fn step(&mut self, dt_secs: f32, reduced_motion: bool) {
        if reduced_motion || self.duration_ms <= 0.0_f32 {
            self.current = self.target;
            return;
        }
        let step = (dt_secs * 1000.0_f32) / self.duration_ms.max(1.0_f32);
        if self.current < self.target {
            self.current = (self.current + step).min(self.target);
        } else if self.current > self.target {
            self.current = (self.current - step).max(self.target);
        }
    }
}

/// Plugin advancing [`UiTransition`] components each frame.
pub struct MotionPlugin;

impl Plugin for MotionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, tick_transitions);
    }
}

fn tick_transitions(
    time: Option<Res<Time>>,
    theme: Res<crate::theme::UiTheme>,
    mut q: Query<&mut UiTransition>,
) {
    let dt = time.map_or(0.016_f32, |t| t.delta_secs());
    let reduced = theme.reduced_motion();
    for mut tr in &mut q {
        if (tr.current - tr.target).abs() > 1e-4_f32 {
            tr.step(dt, reduced);
        }
    }
}
