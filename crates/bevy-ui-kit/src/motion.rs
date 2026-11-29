//! Motion (U9 N1): the short, subtle movement of a native app. Hover fills fade in 120 ms, a press takes 80 ms, a selection moves in
//! 200 ms with an ease-out, and a critically damped spring carries a panel or a selection that has no fixed length. Every effect
//! jumps to its end value when reduced motion is set and in a capture, so a screenshot never holds a frame in between.
//!
//! The curves are pure (`Tween::at`, `Spring::step`) and take the elapsed time, so the tests need no clock. `animate` is the
//! frame-driven form: it keeps the start of a move in the egui context and returns the value now.

use crate::button::Motion;
use crate::egui;

/// The shape of a move from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ease {
    Linear,
    /// Fast first, slow last: `1 - (1 - t)^3`.
    OutCubic,
    /// The libadwaita fill ease `cubic-bezier(0.25, 0.46, 0.45, 0.94)` (the GNOME pair only, `gnome_motion`).
    GnomeOut,
    /// The Fluent decelerate curve `cubic-bezier(0, 0, 0, 1)` (the Windows pair only, `fluent_motion`).
    FluentDecelerate,
    /// The Fluent accelerate curve `cubic-bezier(0.9, 0.1, 1, 0.2)` (the Windows pair only, `fluent_motion`).
    FluentAccelerate,
    /// The Breeze fill curve `cubic-bezier(0.33, 1, 0.68, 1)` (the KDE pair only, `kde_motion`).
    KdeOut,
}

impl Ease {
    /// The eased progress for a linear progress `t` (held to 0..=1). 0 maps to 0 and 1 maps to 1 exactly.
    pub fn apply(self, t: f32) -> f32 {
        let t = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            1.0
        };
        match self {
            Ease::Linear => t,
            Ease::OutCubic => {
                if t >= 1.0 {
                    1.0
                } else {
                    1.0 - (1.0 - t).powi(3)
                }
            }
            Ease::GnomeOut => crate::gnome_motion::cubic_bezier(crate::gnome_motion::BEZIER, t),
            Ease::FluentDecelerate => {
                crate::gnome_motion::cubic_bezier(crate::fluent_motion::DECELERATE, t)
            }
            Ease::FluentAccelerate => {
                crate::gnome_motion::cubic_bezier(crate::fluent_motion::ACCELERATE, t)
            }
            Ease::KdeOut => crate::gnome_motion::cubic_bezier(crate::kde_motion::BEZIER, t),
        }
    }
}

/// A move of fixed length: how long it takes and how it is eased.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tween {
    pub secs: f32,
    pub ease: Ease,
}

impl Tween {
    /// Progress 0..=1 after `elapsed` seconds. 0 at the start and 1 from `secs` on, exactly.
    pub fn at(self, elapsed: f32) -> f32 {
        if elapsed.is_nan() || elapsed <= 0.0 {
            0.0
        } else if self.secs <= 0.0 || elapsed >= self.secs {
            1.0
        } else {
            self.ease.apply(elapsed / self.secs)
        }
    }

    /// `from` to `to` after `elapsed` seconds. With `reduced` the end value comes at once.
    pub fn sample(self, from: f32, to: f32, elapsed: f32, reduced: bool) -> f32 {
        if reduced {
            return to;
        }
        let p = self.at(elapsed);
        if p >= 1.0 { to } else { from + (to - from) * p }
    }
}

impl Motion {
    /// A selection or a panel moving: 200 ms, eased out.
    pub fn ease_out_200() -> Tween {
        Tween {
            secs: 0.2,
            ease: Ease::OutCubic,
        }
    }

    /// A hover fill fading in: 120 ms, eased out.
    pub fn hover_120() -> Tween {
        Tween {
            secs: 0.12,
            ease: Ease::OutCubic,
        }
    }

    /// A popover coming in: 140 ms, eased out (opacity, and scale 0.97 to 1).
    pub fn popover_140() -> Tween {
        Tween {
            secs: 0.14,
            ease: Ease::OutCubic,
        }
    }

    /// A press fill: 120 ms, eased out (the longest a press takes).
    pub fn press_120() -> Tween {
        Self::hover_120()
    }

    /// A press fill in a control that is already hovered: 80 ms, eased out.
    pub fn press_80() -> Tween {
        Tween {
            secs: 0.08,
            ease: Ease::OutCubic,
        }
    }

    /// Should this move play? `false` with reduced motion (the busy indicator's flag too).
    pub fn plays(self) -> bool {
        !self.reduced_motion
    }
}

/// A critically damped spring: no overshoot, the fastest approach that does not ring. `omega` is its stiffness in rad/s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    pub pos: f32,
    pub vel: f32,
}

impl Spring {
    /// The stiffness of a panel or selection move: a 100 px move is within 0.5 px of its end in under 400 ms.
    pub const OMEGA: f32 = 22.0;

    pub fn at(pos: f32) -> Spring {
        Spring { pos, vel: 0.0 }
    }

    /// Advance by `dt` seconds towards `target`, with the closed-form solution (exact whatever the frame time). With `reduced` the
    /// spring jumps to `target` and stops.
    pub fn step(&mut self, target: f32, dt: f32, omega: f32, reduced: bool) {
        if reduced || !dt.is_finite() || dt <= 0.0 {
            if reduced {
                *self = Spring::at(target);
            }
            return;
        }
        let a = self.pos - target;
        let b = self.vel + omega * a;
        let e = (-omega * dt).exp();
        self.pos = target + (a + b * dt) * e;
        self.vel = (self.vel - omega * b * dt) * e;
    }

    /// Is it at `target` to within `eps` and at rest?
    pub fn settled(&self, target: f32, eps: f32) -> bool {
        (self.pos - target).abs() <= eps && self.vel.abs() <= eps * Self::OMEGA
    }
}

/// One shadow's numbers as a theme sets them: blur in px, vertical offset in px and the black's alpha (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowKnob {
    pub blur: f32,
    pub y: f32,
    pub alpha: f32,
}

impl ShadowKnob {
    pub const BLUR_MAX: f32 = 64.0;
    pub const Y_MAX: f32 = 16.0;

    /// Held to the bounds (blur 0 to 64, y -16 to 16, alpha 0 to 1); a NaN reads as 0.
    pub fn clamped(self) -> ShadowKnob {
        ShadowKnob {
            blur: clamp_or(self.blur, 0.0, Self::BLUR_MAX, 0.0),
            y: clamp_or(self.y, -Self::Y_MAX, Self::Y_MAX, 0.0),
            alpha: clamp_or(self.alpha, 0.0, 1.0, 0.0),
        }
    }

    /// The egui shadow of these numbers (clamped first).
    pub fn to_shadow(self) -> egui::epaint::Shadow {
        let k = self.clamped();
        egui::epaint::Shadow {
            offset: [0, k.y.round() as i8],
            blur: k.blur.round() as u8,
            spread: 0,
            color: egui::Color32::from_black_alpha((k.alpha * 255.0).round() as u8),
        }
    }
}

fn clamp_or(v: f32, lo: f32, hi: f32, nan: f32) -> f32 {
    if v.is_nan() { nan } else { v.clamp(lo, hi) }
}

/// The look constants a theme may change (theming spec 6a, unit G). `Default` is today's look, number for number: with it nothing
/// on screen moves. Every field is held to its bounds by `clamped` (`set_look_knobs` does it), so a theme cannot make a value that
/// breaks the layout.
///
/// Reduced motion and a capture always win over the motion knobs (`is_off`). The material and shadow knobs take effect only on a
/// glass base look (`glass_base`, which the caller sets from `Tokens::macos_glass`); on any other base they are ignored, so the flat
/// rule (no gradient, no shadow outside glass) holds for a user theme too. `window_radius` and `hairline_alpha` apply where the
/// window is already rounded (`window_shape::shape_with`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookKnobs {
    /// A hover fill fading in, in ms (0 to 600). Default 120.
    pub hover_ms: f32,
    /// The longest a press takes, in ms (0 to 600). Default 120; a press in a hovered control takes two thirds of it (80).
    pub press_ms: f32,
    /// A popover coming in, in ms (0 to 600). Default 140.
    pub popover_ms: f32,
    /// A selection or panel move, in ms (0 to 600). Default 200; also egui's own animation time.
    pub select_ms: f32,
    /// The curve of every preset move above. Default `OutCubic`.
    pub ease: Ease,
    /// The stiffness of a spring (10 to 40). Default 22.
    pub spring_omega: f32,
    /// The window's corner radius in px (0 to 32). Default 16.
    pub window_radius: f32,
    /// The window hairline's alpha of 255 (0 to 64). Default 26.
    pub hairline_alpha: u8,
    /// Is the base look glass (`Tokens::macos_glass`)? The material and shadow knobs below need it.
    pub glass_base: bool,
    /// The strength of the ground tint, a multiplier on the blobs' alpha (0 to 1; 1 is today's). Default 1.
    pub ground_strength: f32,
    /// The alpha of the upper, lower and corner blob (0 to 1 each) in place of the measured ones; `None` keeps them.
    pub blob_alpha: Option<[f32; 3]>,
    /// The sidebar panel's alpha (0.5 to 1); `None` keeps today's. Read by the sidebar through `material_alpha`.
    pub sidebar_alpha: Option<f32>,
    /// The toolbar capsule's alpha (0.5 to 1); `None` keeps today's. Read by the toolbar through `material_alpha`.
    pub capsule_alpha: Option<f32>,
    /// The content card's shadow in place of blur 16, y 4, alpha 0.20 dark and 0.10 light; `None` keeps it.
    pub card_shadow: Option<ShadowKnob>,
    /// The popover's shadow in place of blur 16, y 4, alpha 0.25; `None` keeps it.
    pub popover_shadow: Option<ShadowKnob>,
    /// The alert's shadow in place of blur 40, y 12, alpha 0.30; `None` keeps it.
    pub alert_shadow: Option<ShadowKnob>,
}

impl LookKnobs {
    pub const MS_MAX: f32 = 600.0;
    pub const OMEGA_RANGE: (f32, f32) = (10.0, 40.0);
    pub const WINDOW_RADIUS_MAX: f32 = 32.0;
    pub const HAIRLINE_ALPHA_MAX: u8 = 64;
    pub const PANEL_ALPHA_MIN: f32 = 0.5;

    /// Every field held to its bounds. NaN reads as the default of that field.
    pub fn clamped(self) -> LookKnobs {
        let d = LookKnobs::default();
        let ms = |v: f32, dv: f32| clamp_or(v, 0.0, Self::MS_MAX, dv);
        let panel = |v: Option<f32>| v.map(|a| clamp_or(a, Self::PANEL_ALPHA_MIN, 1.0, 1.0));
        LookKnobs {
            hover_ms: ms(self.hover_ms, d.hover_ms),
            press_ms: ms(self.press_ms, d.press_ms),
            popover_ms: ms(self.popover_ms, d.popover_ms),
            select_ms: ms(self.select_ms, d.select_ms),
            ease: self.ease,
            spring_omega: clamp_or(
                self.spring_omega,
                Self::OMEGA_RANGE.0,
                Self::OMEGA_RANGE.1,
                d.spring_omega,
            ),
            window_radius: clamp_or(
                self.window_radius,
                0.0,
                Self::WINDOW_RADIUS_MAX,
                d.window_radius,
            ),
            hairline_alpha: self.hairline_alpha.min(Self::HAIRLINE_ALPHA_MAX),
            glass_base: self.glass_base,
            ground_strength: clamp_or(self.ground_strength, 0.0, 1.0, d.ground_strength),
            blob_alpha: self
                .blob_alpha
                .map(|b| b.map(|a| clamp_or(a, 0.0, 1.0, 0.0))),
            sidebar_alpha: panel(self.sidebar_alpha),
            capsule_alpha: panel(self.capsule_alpha),
            card_shadow: self.card_shadow.map(ShadowKnob::clamped),
            popover_shadow: self.popover_shadow.map(ShadowKnob::clamped),
            alert_shadow: self.alert_shadow.map(ShadowKnob::clamped),
        }
    }

    /// Do the material and shadow knobs apply? Only on a glass base (the flat rule).
    pub fn material_on(&self) -> bool {
        self.glass_base
    }

    /// The tween of a preset move after the knobs: `tw` is one of `Motion::hover_120`, `press_120`, `press_80`, `popover_140` or
    /// `ease_out_200` (matched by length) and gets the knob's length and curve; any other tween is returned as it is.
    pub fn retime(&self, tw: Tween) -> Tween {
        if tw.ease != Ease::OutCubic {
            return tw;
        }
        let ms = if tw.secs == 0.12 {
            self.hover_ms
        } else if tw.secs == 0.08 {
            self.press_ms * 80.0 / 120.0
        } else if tw.secs == 0.14 {
            self.popover_ms
        } else if tw.secs == 0.2 {
            self.select_ms
        } else {
            return tw;
        };
        Tween {
            secs: ms / 1000.0,
            ease: self.ease,
        }
    }
}

impl Default for LookKnobs {
    fn default() -> Self {
        LookKnobs {
            hover_ms: 120.0,
            press_ms: 120.0,
            popover_ms: 140.0,
            select_ms: 200.0,
            ease: Ease::OutCubic,
            spring_omega: Spring::OMEGA,
            window_radius: 16.0,
            hairline_alpha: 26,
            glass_base: false,
            ground_strength: 1.0,
            blob_alpha: None,
            sidebar_alpha: None,
            capsule_alpha: None,
            card_shadow: None,
            popover_shadow: None,
            alert_shadow: None,
        }
    }
}

fn knobs_id() -> egui::Id {
    egui::Id::new("bevy_ui_kit::motion::look_knobs")
}

thread_local! {
    /// The knobs of the thread that last called `set_look_knobs`, for the pure material functions that take no context
    /// (`pane::material`, `menu::popover_frame`, `dialog::alert_shadow`). The UI runs on one thread, as the glass card's flag does.
    static CURRENT: std::cell::Cell<LookKnobs> = std::cell::Cell::new(LookKnobs::default());
}

/// Register the look knobs on the context (held to their bounds). The window calls it when the theme changes; a context that never
/// got one reads the defaults, which are today's look.
pub fn set_look_knobs(ctx: &egui::Context, knobs: LookKnobs) {
    let k = knobs.clamped();
    let was = look_knobs(ctx);
    ctx.data_mut(|d| d.insert_temp(knobs_id(), k));
    CURRENT.with(|c| c.set(k));
    if was != k {
        refresh_style(ctx, flags(ctx));
    }
}

/// The knobs registered on `ctx` (the defaults when none were set).
pub fn look_knobs(ctx: &egui::Context) -> LookKnobs {
    ctx.data(|d| d.get_temp::<LookKnobs>(knobs_id()))
        .unwrap_or_default()
}

/// The knobs of this thread (`set_look_knobs`), for code with no context at hand.
pub fn current_knobs() -> LookKnobs {
    CURRENT.with(std::cell::Cell::get)
}

/// A preset tween as the registered knobs set it (see `LookKnobs::retime`). Movement that is off is not asked here: `animate` and
/// `enter` return the end value first.
pub fn tween(ctx: &egui::Context, tw: Tween) -> Tween {
    if crate::theme::is_gnome_flat(ctx) {
        return crate::gnome_motion::retime(&look_knobs(ctx), tw);
    }
    if crate::theme::is_windows_fluent(ctx) {
        return crate::fluent_motion::retime(&look_knobs(ctx), tw);
    }
    if crate::theme::is_kde_flat(ctx) {
        return crate::kde_motion::retime(&look_knobs(ctx), tw);
    }
    look_knobs(ctx).retime(tw)
}

/// The spring stiffness the knobs set (`Spring::OMEGA` by default).
pub fn spring_omega(ctx: &egui::Context) -> f32 {
    look_knobs(ctx).spring_omega
}

/// The time the animation settings are read from: `true` when moves must not play, from reduced motion or a capture.
#[derive(Debug, Clone, Copy, Default)]
struct Flags {
    reduced: bool,
    capture: bool,
}

fn flags_id() -> egui::Id {
    egui::Id::new("bevy_ui_kit::motion::flags")
}

fn flags(ctx: &egui::Context) -> Flags {
    ctx.data(|d| d.get_temp::<Flags>(flags_id()))
        .unwrap_or_default()
}

/// Record the reduced-motion setting (`theme::apply` calls this).
pub(crate) fn set_reduced(ctx: &egui::Context, reduced: bool) {
    let mut f = flags(ctx);
    f.reduced = reduced;
    ctx.data_mut(|d| d.insert_temp(flags_id(), f));
    refresh_style(ctx, f);
}

/// Mark the context as a capture (an offscreen run): every move jumps to its end so the picture and the layout dump are the same
/// on every run. The window sets it once, before the first frame.
pub fn set_capture(ctx: &egui::Context, capture: bool) {
    let mut f = flags(ctx);
    if f.capture == capture && ctx.data(|d| d.get_temp::<Flags>(flags_id())).is_some() {
        return;
    }
    f.capture = capture;
    ctx.data_mut(|d| d.insert_temp(flags_id(), f));
    refresh_style(ctx, f);
}

fn refresh_style(ctx: &egui::Context, f: Flags) {
    let t = if f.reduced || f.capture {
        0.0
    } else {
        look_knobs(ctx).select_ms / 1000.0
    };
    ctx.all_styles_mut(|s| s.animation_time = t);
}

/// egui's own animation time: the selection move's 200 ms, 0 when moves are off.
pub fn animation_secs(off: bool) -> f32 {
    if off {
        0.0
    } else {
        Motion::ease_out_200().secs
    }
}

/// Is this context a capture (`set_capture`)?
pub fn is_capture(ctx: &egui::Context) -> bool {
    flags(ctx).capture
}

/// Is movement off on this context (reduced motion or a capture)?
pub fn is_off(ctx: &egui::Context) -> bool {
    let f = flags(ctx);
    f.reduced || f.capture
}

/// How much of a fill is shown (0..=1): it rises to 1 while `on` (a hover fill in `Motion::hover_120`, a selection in
/// `Motion::ease_out_200`) and falls back to 0 when it goes. Exactly 0 or 1 at rest, and at once while movement is off.
pub fn fade(ctx: &egui::Context, id: egui::Id, on: bool, tw: Tween) -> f32 {
    animate(ctx, id, if on { 1.0 } else { 0.0 }, tw)
}

#[derive(Debug, Clone, Copy, Default)]
struct Anim {
    from: f32,
    to: f32,
    start: f64,
}

/// A value that follows `target`: when `target` changes it moves from where it is now to the new end over `tw`. The first call for
/// an `id` returns `target` at once, and so does every call while movement is off. Asks for a repaint while it moves.
pub fn animate(ctx: &egui::Context, id: egui::Id, target: f32, tw: Tween) -> f32 {
    if is_off(ctx) || !target.is_finite() {
        ctx.data_mut(|d| d.remove_temp::<Anim>(id));
        return target;
    }
    let now = ctx.input(|i| i.time);
    let cur = ctx.data(|d| d.get_temp::<Anim>(id));
    let Some(mut a) = cur else {
        ctx.data_mut(|d| {
            d.insert_temp(
                id,
                Anim {
                    from: target,
                    to: target,
                    start: now,
                },
            )
        });
        return target;
    };
    let tw = tween(ctx, tw);
    let value = |a: &Anim, now: f64| tw.sample(a.from, a.to, (now - a.start) as f32, false);
    if a.to != target {
        a = Anim {
            from: value(&a, now),
            to: target,
            start: now,
        };
        ctx.data_mut(|d| d.insert_temp(id, a));
    }
    let v = value(&a, now);
    if v != a.to {
        ctx.request_repaint();
    }
    v
}

/// How far a popover has come in (0 to 1): it starts at 0 the first frame `id` is seen and reaches 1 after `tw`. Call `leave` when the
/// popover closes so the next opening starts again. 1 at once while movement is off.
pub fn enter(ctx: &egui::Context, id: egui::Id, tw: Tween) -> f32 {
    if is_off(ctx) {
        return 1.0;
    }
    let now = ctx.input(|i| i.time);
    let start = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || EnterAt(now)));
    let v = tween(ctx, tw).at((now - start.0) as f32);
    if v < 1.0 {
        ctx.request_repaint();
    }
    v
}

/// Forget a popover's start (`enter`), so it plays again the next time it opens.
pub fn leave(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|d| d.remove_temp::<EnterAt>(id));
}

#[derive(Debug, Clone, Copy, Default)]
struct EnterAt(f64);

/// The scale a popover has at progress `p`: 0.97 growing to 1.
pub fn popover_scale(p: f32) -> f32 {
    0.97 + 0.03 * p.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Tween; 4] = [
        Tween {
            secs: 0.2,
            ease: Ease::OutCubic,
        },
        Tween {
            secs: 0.12,
            ease: Ease::OutCubic,
        },
        Tween {
            secs: 0.08,
            ease: Ease::OutCubic,
        },
        Tween {
            secs: 0.2,
            ease: Ease::Linear,
        },
    ];

    #[test]
    fn the_named_tweens_have_their_lengths() {
        assert_eq!(Motion::ease_out_200().secs, 0.2);
        assert_eq!(Motion::press_120().secs, 0.12);
        assert_eq!(Motion::hover_120().secs, 0.12);
        assert_eq!(Motion::press_80().secs, 0.08);
    }

    #[test]
    fn a_tween_is_monotonic_with_exact_endpoints() {
        for tw in ALL {
            assert_eq!(tw.at(0.0), 0.0);
            assert_eq!(tw.at(-1.0), 0.0);
            assert_eq!(tw.at(tw.secs), 1.0);
            assert_eq!(tw.at(tw.secs * 10.0), 1.0);
            let mut last = 0.0;
            for i in 0..=1000 {
                let p = tw.at(tw.secs * i as f32 / 1000.0);
                assert!(p >= last, "{tw:?} step {i}");
                assert!((0.0..=1.0).contains(&p));
                last = p;
            }
            assert_eq!(tw.sample(10.0, 50.0, 0.0, false), 10.0);
            assert_eq!(tw.sample(10.0, 50.0, tw.secs, false), 50.0);
        }
        // Ease out: more than half way at half the time.
        assert!(Motion::ease_out_200().at(0.1) > 0.5);
    }

    #[test]
    fn reduced_motion_returns_the_end_value_at_once() {
        for tw in ALL {
            assert_eq!(tw.sample(10.0, 50.0, 0.0, true), 50.0);
            assert_eq!(tw.sample(10.0, 50.0, 0.001, true), 50.0);
        }
        let mut s = Spring {
            pos: 3.0,
            vel: 90.0,
        };
        s.step(100.0, 0.016, Spring::OMEGA, true);
        assert_eq!(s, Spring::at(100.0));
        assert!(!Motion::REDUCED.plays() && Motion::FULL.plays());
    }

    #[test]
    fn a_spring_settles_within_half_a_pixel_in_under_400_ms_without_overshoot() {
        for (from, to) in [(0.0f32, 100.0f32), (100.0, 0.0), (0.0, 300.0)] {
            for dt in [1.0 / 240.0, 1.0 / 60.0, 1.0 / 30.0] {
                let mut s = Spring::at(from);
                let mut t = 0.0;
                let mut over = false;
                while t < 0.4 - 1e-6 {
                    s.step(to, dt, Spring::OMEGA, false);
                    t += dt;
                    over |= (to > from && s.pos > to + 1e-3) || (to < from && s.pos < to - 1e-3);
                }
                assert!(
                    (s.pos - to).abs() <= 0.5 * (to - from).abs() / 100.0,
                    "{from}->{to} dt {dt}: {}",
                    s.pos
                );
                assert!(!over, "critically damped: no overshoot");
            }
        }
        // Frame time does not change the path: one 0.2 s step lands where 12 steps of 1/60 do.
        let mut a = Spring::at(0.0);
        a.step(100.0, 0.2, Spring::OMEGA, false);
        let mut b = Spring::at(0.0);
        for _ in 0..12 {
            b.step(100.0, 1.0 / 60.0, Spring::OMEGA, false);
        }
        assert!((a.pos - b.pos).abs() < 1e-3);
    }

    #[test]
    fn a_popover_comes_in_over_140_ms_and_is_instant_when_movement_is_off() {
        assert_eq!(Motion::popover_140().secs, 0.14);
        assert_eq!(popover_scale(0.0), 0.97);
        assert_eq!(popover_scale(1.0), 1.0);
        let ctx = egui::Context::default();
        let id = egui::Id::new("pop");
        let mut seen = Vec::new();
        for t in [0.0, 0.05, 0.1, 0.14, 0.3] {
            run(&ctx, t, |ctx| {
                seen.push(enter(ctx, id, Motion::popover_140()))
            });
        }
        assert_eq!(seen[0], 0.0, "starts at 0: {seen:?}");
        assert!(
            seen[1] > 0.0 && seen[1] < seen[2] && seen[2] < 1.0,
            "{seen:?}"
        );
        assert_eq!((seen[3], seen[4]), (1.0, 1.0), "{seen:?}");
        run(&ctx, 1.0, |ctx| leave(ctx, id));
        run(&ctx, 1.1, |ctx| {
            assert_eq!(enter(ctx, id, Motion::popover_140()), 0.0)
        });
        let cap = egui::Context::default();
        set_capture(&cap, true);
        run(&cap, 0.0, |ctx| {
            assert_eq!(enter(ctx, id, Motion::popover_140()), 1.0)
        });
        let red = egui::Context::default();
        set_reduced(&red, true);
        run(&red, 0.0, |ctx| {
            assert_eq!(enter(ctx, id, Motion::popover_140()), 1.0)
        });
    }

    fn run(ctx: &egui::Context, time: f64, f: impl FnOnce(&egui::Context)) {
        let raw = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let mut f = Some(f);
        let _ = ctx.run(raw, |ctx| {
            if let Some(f) = f.take() {
                f(ctx);
            }
        });
    }

    #[test]
    fn animate_moves_over_the_tween_and_jumps_when_movement_is_off() {
        let ctx = egui::Context::default();
        let id = egui::Id::new("x");
        let tw = Motion::ease_out_200();
        let mut seen = Vec::new();
        for (i, target) in [0.0, 0.0, 10.0, 10.0, 10.0, 10.0].into_iter().enumerate() {
            run(&ctx, i as f64 * 0.1, |ctx| {
                seen.push(animate(ctx, id, target, tw));
            });
        }
        assert_eq!(seen[0], 0.0, "the first call returns the target");
        assert_eq!(seen[2], 0.0, "the move starts from where it was");
        assert!(seen[3] > 5.0 && seen[3] < 10.0, "{seen:?}");
        assert_eq!(seen[4], 10.0, "{seen:?}");
        // A capture jumps.
        let cap = egui::Context::default();
        set_capture(&cap, true);
        let mut v = Vec::new();
        for (i, target) in [0.0, 10.0].into_iter().enumerate() {
            run(&cap, i as f64 * 0.01, |ctx| {
                v.push(animate(ctx, id, target, tw))
            });
        }
        assert_eq!(v, vec![0.0, 10.0]);
        // Reduced motion jumps, and egui's own animation time follows.
        let red = egui::Context::default();
        set_reduced(&red, true);
        assert_eq!(red.style().animation_time, 0.0);
        let mut v = Vec::new();
        for (i, target) in [0.0, 10.0].into_iter().enumerate() {
            run(&red, i as f64 * 0.01, |ctx| {
                v.push(animate(ctx, id, target, tw))
            });
        }
        assert_eq!(v, vec![0.0, 10.0]);
        set_reduced(&red, false);
        assert_eq!(red.style().animation_time, 0.2);
    }

    #[test]
    fn default_knobs_are_todays_numbers() {
        let k = LookKnobs::default();
        assert_eq!(k.clamped(), k);
        assert_eq!(k.retime(Motion::hover_120()), Motion::hover_120());
        assert_eq!(k.retime(Motion::press_120()), Motion::press_120());
        assert_eq!(k.retime(Motion::press_80()), Motion::press_80());
        assert_eq!(k.retime(Motion::popover_140()), Motion::popover_140());
        assert_eq!(k.retime(Motion::ease_out_200()), Motion::ease_out_200());
        assert_eq!(k.spring_omega, Spring::OMEGA);
        assert_eq!(animation_secs(false), k.select_ms / 1000.0);
        let ctx = egui::Context::default();
        assert_eq!(look_knobs(&ctx), k);
    }

    #[test]
    fn a_hover_knob_sets_the_tween_length_and_reduced_motion_still_wins() {
        let ctx = egui::Context::default();
        set_look_knobs(
            &ctx,
            LookKnobs {
                hover_ms: 300.0,
                ..LookKnobs::default()
            },
        );
        assert_eq!(tween(&ctx, Motion::hover_120()).secs, 0.3);
        assert_eq!(tween(&ctx, Motion::press_120()).secs, 0.3);
        assert_eq!(
            tween(&ctx, Motion::popover_140()).secs,
            0.14,
            "only hover moved"
        );
        // `animate` follows the knob: at 150 ms a 300 ms ease-out move is part way (a 120 ms one would be done).
        let id = egui::Id::new("h");
        let mut seen = Vec::new();
        for (t, target) in [(0.0, 0.0), (0.1, 10.0), (0.25, 10.0), (0.45, 10.0)] {
            run(&ctx, t, |ctx| {
                seen.push(animate(ctx, id, target, Motion::hover_120()))
            });
        }
        assert!(seen[2] > 0.0 && seen[2] < 10.0, "{seen:?}");
        assert_eq!(seen[3], 10.0, "{seen:?}");
        // Reduced motion and a capture return the end at once, whatever the knob.
        let red = egui::Context::default();
        set_look_knobs(
            &red,
            LookKnobs {
                hover_ms: 300.0,
                ..LookKnobs::default()
            },
        );
        set_reduced(&red, true);
        assert_eq!(red.style().animation_time, 0.0);
        let mut v = Vec::new();
        for (i, target) in [0.0, 10.0].into_iter().enumerate() {
            run(&red, i as f64 * 0.01, |ctx| {
                v.push(animate(ctx, id, target, Motion::hover_120()))
            });
        }
        assert_eq!(v, vec![0.0, 10.0]);
        assert_eq!(
            tween(&red, Motion::hover_120()).sample(0.0, 5.0, 0.0, true),
            5.0
        );
        let cap = egui::Context::default();
        set_look_knobs(
            &cap,
            LookKnobs {
                popover_ms: 600.0,
                ..LookKnobs::default()
            },
        );
        set_capture(&cap, true);
        run(&cap, 0.0, |ctx| {
            assert_eq!(enter(ctx, egui::Id::new("p"), Motion::popover_140()), 1.0)
        });
    }

    #[test]
    fn the_motion_knobs_clamp_and_the_curve_follows() {
        let k = LookKnobs {
            hover_ms: 9000.0,
            press_ms: -5.0,
            popover_ms: f32::NAN,
            select_ms: 601.0,
            spring_omega: 1.0,
            ease: Ease::Linear,
            ..LookKnobs::default()
        }
        .clamped();
        assert_eq!(
            (k.hover_ms, k.press_ms, k.popover_ms, k.select_ms),
            (600.0, 0.0, 140.0, 600.0)
        );
        assert_eq!(k.spring_omega, 10.0);
        let tw = k.retime(Motion::hover_120());
        assert_eq!((tw.secs, tw.ease), (0.6, Ease::Linear));
        assert_eq!(k.retime(Motion::press_80()).secs, 0.0, "0 ms is instant");
        // A tween that is not a preset is left alone.
        let own = Tween {
            secs: 0.24,
            ease: Ease::OutCubic,
        };
        assert_eq!(k.retime(own), own);
        assert_eq!(
            LookKnobs {
                spring_omega: 99.0,
                ..LookKnobs::default()
            }
            .clamped()
            .spring_omega,
            40.0
        );
    }

    #[test]
    fn shadow_and_window_knobs_clamp() {
        let s = ShadowKnob {
            blur: 500.0,
            y: -90.0,
            alpha: 3.0,
        }
        .clamped();
        assert_eq!((s.blur, s.y, s.alpha), (64.0, -16.0, 1.0));
        let sh = ShadowKnob {
            blur: 500.0,
            y: 90.0,
            alpha: 3.0,
        }
        .to_shadow();
        assert_eq!((sh.blur, sh.offset), (64, [0, 16]));
        assert_eq!(sh.color, egui::Color32::from_black_alpha(255));
        let z = ShadowKnob {
            blur: -3.0,
            y: 0.0,
            alpha: -1.0,
        }
        .to_shadow();
        assert_eq!((z.blur, z.color), (0, egui::Color32::from_black_alpha(0)));
        let k = LookKnobs {
            window_radius: 99.0,
            hairline_alpha: 200,
            ground_strength: 4.0,
            blob_alpha: Some([2.0, -1.0, 0.5]),
            sidebar_alpha: Some(0.1),
            capsule_alpha: Some(7.0),
            card_shadow: Some(ShadowKnob {
                blur: 99.0,
                y: 0.0,
                alpha: 0.2,
            }),
            ..LookKnobs::default()
        }
        .clamped();
        assert_eq!(
            (k.window_radius, k.hairline_alpha, k.ground_strength),
            (32.0, 64, 1.0)
        );
        assert_eq!(k.blob_alpha, Some([1.0, 0.0, 0.5]));
        assert_eq!((k.sidebar_alpha, k.capsule_alpha), (Some(0.5), Some(1.0)));
        assert_eq!(k.card_shadow.map(|s| s.blur), Some(64.0));
    }
}
