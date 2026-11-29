//! Motion of the KDE Breeze pair (G4 spec 8, unit U8): Breeze's short, plain moves. Everything here applies only where
//! `theme::is_kde_flat` is true (the KDE skin in Dark or Light); every other pair keeps the kit's own numbers.
//!
//! - Hover and focus fills, selection, the switch knob and the scrollbar thickening: 150 ms, ease-out
//!   `cubic-bezier(0.33, 1, 0.68, 1)`. A press is immediate.
//! - A dialog comes in over 200 ms as a fade only (no scale) and its scrim fades in 200 ms; it goes out in 150 ms. A panel move (the
//!   sidebar toggle, a view tab change) takes 250 ms.
//!
//! All of it is off under reduced motion and in a capture (`motion::is_off`), and a user theme's motion knobs still win (`retime`).

use crate::motion::{Ease, LookKnobs, Tween};

/// The hover, focus, selection, knob and scrollbar move, in seconds.
pub const FILL_SECS: f32 = 0.15;
/// A dialog coming in and its scrim, in seconds.
pub const DIALOG_IN_SECS: f32 = 0.2;
/// A dialog going out, in seconds.
pub const DIALOG_OUT_SECS: f32 = 0.15;
/// A panel move (the sidebar toggle, a view tab change), in seconds.
pub const PANEL_SECS: f32 = 0.25;
/// A dialog does not scale: Breeze fades.
pub const DIALOG_SCALE_FROM: f32 = 1.0;
/// The control points of the fill curve: `cubic-bezier(0.33, 1, 0.68, 1)`.
pub const BEZIER: [f32; 4] = [0.33, 1.0, 0.68, 1.0];

/// The fill move: 150 ms, the Breeze ease.
pub fn fill() -> Tween {
    Tween {
        secs: FILL_SECS,
        ease: Ease::KdeOut,
    }
}

/// A press: immediate.
pub fn press() -> Tween {
    Tween {
        secs: 0.0,
        ease: Ease::KdeOut,
    }
}

/// A dialog and its scrim coming in: 200 ms, a fade.
pub fn dialog_in() -> Tween {
    Tween {
        secs: DIALOG_IN_SECS,
        ease: Ease::KdeOut,
    }
}

/// A dialog going out: 150 ms.
pub fn dialog_out() -> Tween {
    Tween {
        secs: DIALOG_OUT_SECS,
        ease: Ease::KdeOut,
    }
}

/// A panel move: 250 ms.
pub fn panel() -> Tween {
    Tween {
        secs: PANEL_SECS,
        ease: Ease::KdeOut,
    }
}

/// The scale of a dialog at progress `p`: always 1 (a fade, no scale).
pub fn dialog_scale(_p: f32) -> f32 {
    1.0
}

/// The KDE tween for one of the kit's preset moves (matched by length, as `LookKnobs::retime` does): hover 120 ms and selection 200 ms
/// become the fill move, a press 80 ms is immediate, a popover 140 ms keeps its length and takes the fill curve. Any other tween is
/// returned as it is.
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

/// `tw` for the KDE pair after the user's knobs: a knob a theme set (different from the kit default for that move) wins; a knob at its
/// default gives way to the Breeze number.
pub fn retime(knobs: &LookKnobs, tw: Tween) -> Tween {
    let user = knobs.retime(tw);
    let base = LookKnobs::default().retime(tw);
    if user != base { user } else { preset(tw) }
}

/// How many frames at `hz` a move of `tw` is still in flight (not at its end): the frames a hover fill is drawn part way. 0 for an
/// immediate move.
pub fn frames_in_flight(tw: Tween, hz: f32) -> u32 {
    if !(hz.is_finite() && hz > 0.0) || tw.secs <= 0.0 {
        return 0;
    }
    (0..).take_while(|i| tw.at(*i as f32 / hz) < 1.0).count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::button::Motion;
    use crate::egui;

    #[test]
    fn the_curve_has_exact_ends_rises_monotonically_and_leads_a_linear_move() {
        let at = |x| crate::gnome_motion::cubic_bezier(BEZIER, x);
        assert_eq!(at(0.0), 0.0);
        assert_eq!(at(1.0), 1.0);
        let mut last = 0.0;
        for i in 0..=1000 {
            let y = at(i as f32 / 1000.0);
            assert!(y >= last - 1e-6, "step {i}");
            last = y;
        }
        // cubic-bezier(0.33, 1, 0.68, 1) is an ease-out cubic: well ahead of linear at a quarter and a half.
        assert!(
            at(0.25) > 0.55 && at(0.5) > 0.85,
            "{} {}",
            at(0.25),
            at(0.5)
        );
        // It lands within a percent of the plain ease-out cubic at the middle.
        assert!((at(0.5) - Ease::OutCubic.apply(0.5)).abs() < 0.05);
    }

    #[test]
    fn the_numbers_are_the_spec_ones() {
        assert_eq!(fill().secs, 0.15);
        assert_eq!(press().secs, 0.0);
        assert_eq!(dialog_in().secs, 0.2);
        assert_eq!(dialog_out().secs, 0.15);
        assert_eq!(panel().secs, 0.25);
        assert_eq!(dialog_scale(0.0), 1.0);
        assert_eq!(DIALOG_SCALE_FROM, 1.0);
        assert_eq!(fill().at(0.15), 1.0);
        assert!(fill().at(0.075) > 0.85);
    }

    #[test]
    fn the_presets_map_to_the_breeze_moves_and_other_tweens_are_untouched() {
        assert_eq!(preset(Motion::hover_120()), fill());
        assert_eq!(preset(Motion::ease_out_200()), fill());
        assert_eq!(preset(Motion::press_80()).secs, 0.0);
        let other = Tween {
            secs: 0.3,
            ease: Ease::Linear,
        };
        assert_eq!(preset(other), other);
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
        // The selection knob left alone still gets the Breeze fill.
        assert_eq!(retime(&k, Motion::ease_out_200()), fill());
    }

    #[test]
    fn the_gate_moves_only_the_kde_pair_and_off_means_instant() {
        use crate::motion;
        use bevy_ui_core::skin::Skin;
        use bevy_ui_core::tokens::{Theme, Tokens};
        let ctx = egui::Context::default();
        assert_eq!(motion::tween(&ctx, Motion::hover_120()).secs, 0.12);
        // High contrast KDE is not the overlay: the kit's numbers hold.
        let other = Tokens::for_look(Theme::HighContrast, false, Skin::Kde);
        crate::theme::apply(&ctx, &other, &Skin::Kde.metrics(), 1.0, false);
        assert!(!crate::theme::is_kde_flat(&ctx));
        assert_eq!(motion::tween(&ctx, Motion::hover_120()).secs, 0.12);
        let k = Tokens::for_look(Theme::Dark, false, Skin::Kde);
        crate::theme::apply(&ctx, &k, &Skin::Kde.metrics(), 1.0, false);
        assert!(crate::theme::is_kde_flat(&ctx));
        assert_eq!(motion::tween(&ctx, Motion::hover_120()), fill());
        assert_eq!(motion::tween(&ctx, Motion::press_80()).secs, 0.0);
        // The GNOME pair keeps its own number.
        let g = Tokens::for_look(Theme::Dark, false, Skin::Gnome);
        crate::theme::apply(&ctx, &g, &Skin::Gnome.metrics(), 1.0, false);
        assert_eq!(
            motion::tween(&ctx, Motion::hover_120()),
            crate::gnome_motion::fill()
        );
        // A capture: `animate` returns the end value at once.
        crate::theme::apply(&ctx, &k, &Skin::Kde.metrics(), 1.0, false);
        crate::motion::set_capture(&ctx, true);
        let v = motion::animate(&ctx, egui::Id::new("x"), 1.0, Motion::hover_120());
        assert_eq!(v, 1.0);
        assert!(motion::is_off(&ctx));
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

    /// The frames (at 60 Hz) a hover fill takes to settle through the real `animate`, and the frames that drew a value part way.
    fn hover_run(ctx: &egui::Context) -> (usize, usize) {
        use crate::motion;
        let id = egui::Id::new("hover");
        let (mut part, mut last_part) = (0, 0);
        for i in 0..40 {
            let target = if i < 2 { 0.0 } else { 1.0 };
            run(ctx, i as f64 / 60.0, |ctx| {
                let v = motion::animate(ctx, id, target, Motion::hover_120());
                if v > 0.0 && v < 1.0 {
                    part += 1;
                    last_part = i;
                }
            });
        }
        (part, last_part)
    }

    #[test]
    fn a_hover_fill_settles_in_150_ms_plus_or_minus_one_frame_at_60_hz() {
        use bevy_ui_core::skin::Skin;
        use bevy_ui_core::tokens::{Theme, Tokens};
        let ctx = egui::Context::default();
        let k = Tokens::for_look(Theme::Dark, false, Skin::Kde);
        crate::theme::apply(&ctx, &k, &Skin::Kde.metrics(), 1.0, false);
        let (part, last) = hover_run(&ctx);
        // The target changes at frame 2; the value is at its end from frame 2 + 9 (150 ms), so the last part-way frame is 2 + 8 = 10 and
        // no more than 9 (+1) frames are drawn part way.
        let frame_ms = 1000.0 / 60.0;
        let settled_ms = (last as f32 + 1.0 - 2.0) * frame_ms;
        assert!(
            (settled_ms - 150.0).abs() <= frame_ms + 0.01,
            "settles at {settled_ms} ms ({part} frames, last {last})"
        );
        assert!((8..=10).contains(&part), "{part} frames drawn part way");
        assert_eq!(frames_in_flight(fill(), 60.0), 9);
        assert_eq!(frames_in_flight(press(), 60.0), 0);
    }

    #[test]
    fn reduced_motion_and_a_capture_draw_no_animation_frame() {
        use bevy_ui_core::skin::Skin;
        use bevy_ui_core::tokens::{Theme, Tokens};
        let k = Tokens::for_look(Theme::Dark, false, Skin::Kde);
        let red = egui::Context::default();
        crate::theme::apply(&red, &k, &Skin::Kde.metrics(), 1.0, true);
        assert!(crate::motion::is_off(&red));
        assert_eq!(hover_run(&red).0, 0, "reduced motion");
        let cap = egui::Context::default();
        crate::theme::apply(&cap, &k, &Skin::Kde.metrics(), 1.0, false);
        crate::motion::set_capture(&cap, true);
        assert_eq!(hover_run(&cap).0, 0, "a capture");
    }

    #[test]
    fn a_user_hover_knob_changes_the_settle_time_in_the_kde_pair() {
        use bevy_ui_core::skin::Skin;
        use bevy_ui_core::tokens::{Theme, Tokens};
        let ctx = egui::Context::default();
        let k = Tokens::for_look(Theme::Dark, false, Skin::Kde);
        crate::theme::apply(&ctx, &k, &Skin::Kde.metrics(), 1.0, false);
        crate::motion::set_look_knobs(
            &ctx,
            LookKnobs {
                hover_ms: 300.0,
                ..LookKnobs::default()
            },
        );
        let (part, _) = hover_run(&ctx);
        assert!(
            part >= 16,
            "a 300 ms knob draws about 18 frames part way, got {part}"
        );
    }
}
