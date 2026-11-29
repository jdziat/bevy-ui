//! Motion of the GNOME flat pair (G2 spec 8, unit U9): libadwaita's short, even moves. Everything here applies only where
//! `theme::is_gnome_flat` is true (the GNOME skin in Dark or Light); every other pair keeps the kit's own numbers.
//!
//! - Hover and focus fills, selection, the switch knob and the scrollbar thickening: 200 ms, ease-out
//!   `cubic-bezier(0.25, 0.46, 0.45, 0.94)`. A press is immediate.
//! - A dialog comes in over 250 ms, ease-out cubic, scale 0.95 to 1 with opacity, and its scrim fades in 250 ms; it goes out in
//!   200 ms. The sidebar toggle takes 250 ms, ease-out cubic.
//! - All of it is off under reduced motion and in a capture (`motion::is_off`), and a user theme's motion knobs still win
//!   (`retime`).

use crate::motion::{Ease, LookKnobs, Tween};

/// The hover, focus, selection, knob and scrollbar move, in seconds.
pub const FILL_SECS: f32 = 0.2;
/// A dialog coming in and its scrim, in seconds.
pub const DIALOG_IN_SECS: f32 = 0.25;
/// A dialog going out, in seconds.
pub const DIALOG_OUT_SECS: f32 = 0.2;
/// The sidebar toggle, in seconds.
pub const SIDEBAR_SECS: f32 = 0.25;
/// A dialog starts at this scale and grows to 1.
pub const DIALOG_SCALE_FROM: f32 = 0.95;
/// The control points of the fill curve: `cubic-bezier(0.25, 0.46, 0.45, 0.94)`.
pub const BEZIER: [f32; 4] = [0.25, 0.46, 0.45, 0.94];

/// The y of the CSS cubic-bezier `(x1, y1, x2, y2)` at the progress `x` (0..=1), solved by bisection on x. Exact at 0 and 1.
pub fn cubic_bezier(p: [f32; 4], x: f32) -> f32 {
    if !x.is_finite() || x >= 1.0 {
        return 1.0;
    }
    if x <= 0.0 {
        return 0.0;
    }
    let at = |a: f32, b: f32, t: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if at(p[0], p[2], mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(p[1], p[3], 0.5 * (lo + hi)).clamp(0.0, 1.0)
}

/// The fill move: 200 ms, the libadwaita ease.
pub fn fill() -> Tween {
    Tween {
        secs: FILL_SECS,
        ease: Ease::GnomeOut,
    }
}

/// A press: immediate.
pub fn press() -> Tween {
    Tween {
        secs: 0.0,
        ease: Ease::GnomeOut,
    }
}

/// A dialog and its scrim coming in: 250 ms, ease-out cubic.
pub fn dialog_in() -> Tween {
    Tween {
        secs: DIALOG_IN_SECS,
        ease: Ease::OutCubic,
    }
}

/// A dialog going out: 200 ms, ease-out cubic.
pub fn dialog_out() -> Tween {
    Tween {
        secs: DIALOG_OUT_SECS,
        ease: Ease::OutCubic,
    }
}

/// The sidebar toggle: 250 ms, ease-out cubic.
pub fn sidebar_toggle() -> Tween {
    Tween {
        secs: SIDEBAR_SECS,
        ease: Ease::OutCubic,
    }
}

/// The scale of a dialog at progress `p`: 0.95 growing to 1.
pub fn dialog_scale(p: f32) -> f32 {
    DIALOG_SCALE_FROM + (1.0 - DIALOG_SCALE_FROM) * p.clamp(0.0, 1.0)
}

/// The GNOME tween for one of the kit's preset moves (matched by length, as `LookKnobs::retime` does): hover 120 ms and selection
/// 200 ms become the fill move, a press 80 ms is immediate, a popover 140 ms keeps its length and takes the fill curve. Any other
/// tween is returned as it is.
pub fn preset(tw: Tween) -> Tween {
    if tw.ease != Ease::OutCubic {
        return tw;
    }
    if tw.secs == 0.12 || tw.secs == 0.2 {
        fill()
    } else if tw.secs == 0.08 {
        press()
    } else {
        tw
    }
}

/// `tw` for the GNOME pair after the user's knobs: a knob a theme set (different from the kit default for that move) wins; a knob at
/// its default gives way to the GNOME number.
pub fn retime(knobs: &LookKnobs, tw: Tween) -> Tween {
    let user = knobs.retime(tw);
    let base = LookKnobs::default().retime(tw);
    if user != base { user } else { preset(tw) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::button::Motion;
    use crate::egui;

    #[test]
    fn the_bezier_has_exact_ends_rises_monotonically_and_leads_a_linear_move() {
        assert_eq!(cubic_bezier(BEZIER, 0.0), 0.0);
        assert_eq!(cubic_bezier(BEZIER, 1.0), 1.0);
        let mut last = 0.0;
        for i in 0..=1000 {
            let y = cubic_bezier(BEZIER, i as f32 / 1000.0);
            assert!(y >= last - 1e-6, "step {i}");
            last = y;
        }
        // Known points of cubic-bezier(0.25, 0.46, 0.45, 0.94): ease-out, so it is ahead of linear.
        let half = cubic_bezier(BEZIER, 0.5);
        assert!((half - 0.8).abs() < 0.03, "{half}");
        assert!(cubic_bezier(BEZIER, 0.25) > 0.25);
    }

    #[test]
    fn the_numbers_are_the_spec_ones() {
        assert_eq!(fill().secs, 0.2);
        assert_eq!(press().secs, 0.0);
        assert_eq!(dialog_in().secs, 0.25);
        assert_eq!(dialog_out().secs, 0.2);
        assert_eq!(sidebar_toggle().secs, 0.25);
        assert_eq!(dialog_in().ease, Ease::OutCubic);
        assert_eq!(dialog_scale(0.0), 0.95);
        assert_eq!(dialog_scale(1.0), 1.0);
    }

    #[test]
    fn the_presets_map_to_the_gnome_moves_and_other_tweens_are_untouched() {
        assert_eq!(preset(Motion::hover_120()), fill());
        assert_eq!(preset(Motion::ease_out_200()), fill());
        assert_eq!(preset(Motion::press_80()).secs, 0.0);
        let other = Tween {
            secs: 0.3,
            ease: Ease::Linear,
        };
        assert_eq!(preset(other), other);
        // A fill at 100 ms in: the curve is well past a linear half.
        let v = fill().at(0.1);
        assert!(v > 0.7 && v < 0.9, "{v}");
        assert_eq!(fill().at(0.2), 1.0);
    }

    #[test]
    fn a_user_knob_wins_and_a_default_knob_gives_way() {
        let d = LookKnobs::default();
        assert_eq!(retime(&d, Motion::hover_120()), fill());
        let k = LookKnobs {
            hover_ms: 90.0,
            ..d
        };
        let tw = retime(&k, Motion::hover_120());
        assert!((tw.secs - 0.09).abs() < 1e-6);
        assert_eq!(tw.ease, Ease::OutCubic);
        // The selection knob left alone still gets the GNOME fill.
        assert_eq!(retime(&k, Motion::ease_out_200()), fill());
    }

    #[test]
    fn the_gate_moves_only_the_gnome_pair_and_off_means_instant() {
        use crate::motion;
        use bevy_ui_core::skin::Skin;
        use bevy_ui_core::tokens::{Theme, Tokens};
        let ctx = egui::Context::default();
        // Before any theme is applied the kit's own tween holds.
        assert_eq!(motion::tween(&ctx, Motion::hover_120()).secs, 0.12);
        // The Windows pair has its own motion (`fluent_motion`); a skin with neither keeps the kit's numbers.
        let other = Tokens::for_look(Theme::HighContrast, false, Skin::Windows);
        crate::theme::apply(&ctx, &other, &Skin::Windows.metrics(), 1.0, false);
        assert_eq!(motion::tween(&ctx, Motion::hover_120()).secs, 0.12);
        let g = Tokens::for_look(Theme::Dark, false, Skin::Gnome);
        crate::theme::apply(&ctx, &g, &Skin::Gnome.metrics(), 1.0, false);
        assert!(crate::theme::is_gnome_flat(&ctx));
        assert_eq!(motion::tween(&ctx, Motion::hover_120()), fill());
        assert_eq!(motion::tween(&ctx, Motion::press_80()).secs, 0.0);
        // A capture: `animate` returns the end value at once.
        crate::motion::set_capture(&ctx, true);
        let v = motion::animate(&ctx, egui::Id::new("x"), 1.0, Motion::hover_120());
        assert_eq!(v, 1.0);
        assert!(motion::is_off(&ctx));
    }
}
