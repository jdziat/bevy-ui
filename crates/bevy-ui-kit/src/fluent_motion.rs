//! Motion of the Windows Fluent pair (G3 spec section 8, unit U9). Everything here applies only where `theme::is_windows_fluent` is true
//! (the Windows skin in Dark or Light); every other pair keeps the kit's own numbers.
//!
//! - Hover fills: 83 ms, linear. A press is immediate.
//! - The pill slide, the toggle knob, the scrollbar expand and a flyout opening: 167 ms, the decelerate curve `cubic-bezier(0, 0, 0, 1)`.
//! - A flyout closing: 83 ms, the accelerate curve `cubic-bezier(0.9, 0.1, 1, 0.2)`.
//! - A dialog comes in over 250 ms (decelerate) from scale 0.96, its scrim fades in 167 ms; a page change is a 167 ms fade with a 24 px rise.
//! - The overlay scrollbar thumb widens after the pointer has rested on it for 400 ms.
//!
//! All of it is off under reduced motion and in a capture (`motion::is_off`), and a user theme's motion knobs still win (`retime`).

use crate::motion::{Ease, LookKnobs, Tween};

/// A hover fill, in seconds.
pub const HOVER_SECS: f32 = 0.083;
/// The pill slide, the toggle knob, the scrollbar expand and a flyout opening, in seconds.
pub const SLIDE_SECS: f32 = 0.167;
/// A flyout closing, in seconds.
pub const FLYOUT_OUT_SECS: f32 = 0.083;
/// A dialog coming in, in seconds; its scrim and a page's fade take `SLIDE_SECS`.
pub const DIALOG_IN_SECS: f32 = 0.25;
/// A dialog starts at this scale and grows to 1.
pub const DIALOG_SCALE_FROM: f32 = 0.96;
/// A page change rises this many px (drill in) while it fades in.
pub const PAGE_RISE: f32 = 24.0;
/// The pointer rests this long on the scrollbar before the thumb widens (spec 2.5).
pub const BAR_DELAY_SECS: f32 = 0.4;
/// The control points of the decelerate curve: `cubic-bezier(0, 0, 0, 1)`.
pub const DECELERATE: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
/// The control points of the accelerate curve: `cubic-bezier(0.9, 0.1, 1, 0.2)`.
pub const ACCELERATE: [f32; 4] = [0.9, 0.1, 1.0, 0.2];

/// The hover fill: 83 ms, linear.
pub fn hover() -> Tween {
    Tween {
        secs: HOVER_SECS,
        ease: Ease::Linear,
    }
}

/// A press: immediate.
pub fn press() -> Tween {
    Tween {
        secs: 0.0,
        ease: Ease::Linear,
    }
}

/// The pill slide, the knob, the scrollbar expand and a flyout opening: 167 ms, decelerate.
pub fn slide() -> Tween {
    Tween {
        secs: SLIDE_SECS,
        ease: Ease::FluentDecelerate,
    }
}

/// A flyout closing: 83 ms, accelerate.
pub fn flyout_out() -> Tween {
    Tween {
        secs: FLYOUT_OUT_SECS,
        ease: Ease::FluentAccelerate,
    }
}

/// A dialog coming in: 250 ms, decelerate.
pub fn dialog_in() -> Tween {
    Tween {
        secs: DIALOG_IN_SECS,
        ease: Ease::FluentDecelerate,
    }
}

/// A dialog's scrim fading in: 167 ms, decelerate.
pub fn scrim_in() -> Tween {
    slide()
}

/// A page change: a 167 ms fade, decelerate.
pub fn page_in() -> Tween {
    slide()
}

/// The scale of a dialog at progress `p`: 0.96 growing to 1.
pub fn dialog_scale(p: f32) -> f32 {
    DIALOG_SCALE_FROM + (1.0 - DIALOG_SCALE_FROM) * p.clamp(0.0, 1.0)
}

/// How far a page has risen at progress `p`: `PAGE_RISE` px below its place at 0, in place at 1.
pub fn page_offset(p: f32) -> f32 {
    PAGE_RISE * (1.0 - p.clamp(0.0, 1.0))
}

/// The Fluent tween for one of the kit's preset moves (matched by length, as `LookKnobs::retime` does): hover 120 ms becomes the 83 ms
/// linear fill, a press 80 ms is immediate, selection 200 ms and popover 140 ms become the 167 ms decelerate move. Any other tween is
/// returned as it is.
pub fn preset(tw: Tween) -> Tween {
    if tw.ease != Ease::OutCubic {
        return tw;
    }
    if tw.secs == 0.12 {
        hover()
    } else if tw.secs == 0.08 {
        press()
    } else if tw.secs == 0.2 || tw.secs == 0.14 {
        slide()
    } else {
        tw
    }
}

/// `tw` for the Fluent pair after the user's knobs: a knob a theme set (different from the kit default for that move) wins; a knob at
/// its default gives way to the Fluent number.
pub fn retime(knobs: &LookKnobs, tw: Tween) -> Tween {
    let user = knobs.retime(tw);
    let base = LookKnobs::default().retime(tw);
    if user != base { user } else { preset(tw) }
}

/// The overlay scrollbar of the Windows Fluent pair (spec 2.5): a thumb 2 px wide at rest and 6 px once the pointer has rested on the bar
/// for 400 ms, round, the strong stroke at 0.6; a 12 px hit gutter. The kit's `scroll_area` and the sidebar's own bar both draw it.
pub mod bar {
    use crate::egui;
    use crate::motion;

    /// The hit gutter at the right edge of the area.
    pub const GUTTER: f32 = 12.0;
    /// The thumb's width at rest and widened.
    pub const THUMB_W: f32 = 2.0;
    pub const THUMB_W_HOVER: f32 = 6.0;
    /// The gap between the thumb's right edge and the area's edge.
    pub const INSET: f32 = 3.0;
    /// The shortest thumb.
    pub const MIN_LEN: f32 = 24.0;
    /// The thumb's colour is the strong stroke at this alpha.
    pub const THUMB_ALPHA: f32 = 0.6;

    const _: () = assert!(GUTTER >= THUMB_W_HOVER + INSET);

    /// The thumb for a gutter `track`, `top` and `len` in it, `width` wide.
    pub fn thumb_rect(track: egui::Rect, top: f32, len: f32, width: f32) -> egui::Rect {
        let right = track.right() - INSET;
        egui::Rect::from_min_max(
            egui::pos2(right - width, track.top() + top),
            egui::pos2(right, track.top() + top + len),
        )
    }

    /// The wanted width, 0 (rest) to 1 (wide): the pointer has been on the bar `rested` seconds (`None` when it is away), or it drags.
    /// Pure, so a test needs no clock.
    pub fn want_wide(rested: Option<f32>, dragging: bool) -> bool {
        dragging || rested.is_some_and(|s| s >= super::BAR_DELAY_SECS)
    }

    /// The width of the thumb at the widening progress `k` (0 rest, 1 wide).
    pub fn width_at(k: f32) -> f32 {
        THUMB_W + (THUMB_W_HOVER - THUMB_W) * k.clamp(0.0, 1.0)
    }

    fn rest_id(id: egui::Id) -> egui::Id {
        id.with("fluent-bar-rest")
    }

    /// Paint the thumb of one area: `top` and `len` in the gutter `track`, `color` the strong stroke at `THUMB_ALPHA` over its ground.
    /// `bar` is the interaction of the gutter. Returns the thumb's rect. The thumb widens 400 ms after the pointer arrives and over 167 ms; in a capture and
    /// under reduced motion it follows the pointer at once (no wait), and `BEVY_UI_SCROLLBARS=hover` shows it wide.
    pub fn paint(
        ui: &mut egui::Ui,
        id: egui::Id,
        track: egui::Rect,
        top: f32,
        len: f32,
        bar: &egui::Response,
        color: egui::Color32,
    ) -> egui::Rect {
        let ctx = ui.ctx().clone();
        let force_hover = motion::is_capture(&ctx)
            && super::super::scroll::glass::parse_force(
                std::env::var(super::super::scroll::glass::FORCE_ENV)
                    .ok()
                    .as_deref(),
            ) == super::super::scroll::glass::Force::Hover;
        let now = ctx.input(|i| i.time);
        let off = motion::is_off(&ctx);
        let hovered = bar.hovered();
        // The time the pointer first rested on the bar this visit (kept in the context); under reduced motion there is no wait.
        let since = if hovered {
            let at = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(rest_id(id), || now));
            Some(if off {
                super::BAR_DELAY_SECS
            } else {
                (now - at) as f32
            })
        } else {
            ctx.data_mut(|d| d.remove_temp::<f64>(rest_id(id)));
            None
        };
        if let Some(s) = since
            && s < super::BAR_DELAY_SECS
        {
            ctx.request_repaint_after(std::time::Duration::from_secs_f32(
                super::BAR_DELAY_SECS - s,
            ));
        }
        let wide = want_wide(since, bar.dragged()) || force_hover;
        let k = motion::animate(
            &ctx,
            id.with("fluent-bar-wide"),
            if wide { 1.0 } else { 0.0 },
            super::slide(),
        );
        let w = width_at(k);
        let thumb = thumb_rect(track, top, len, w);
        ui.painter().rect_filled(thumb, w / 2.0, color);
        crate::button::record_control(&ctx, "scrollbar-column", track);
        crate::button::record_control(&ctx, "scrollbar-thumb", thumb);
        thumb
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::button::Motion;
    use crate::egui;

    #[test]
    fn the_numbers_are_the_spec_ones() {
        assert_eq!(hover().secs, 0.083);
        assert_eq!(hover().ease, Ease::Linear);
        assert_eq!(press().secs, 0.0);
        assert_eq!(slide().secs, 0.167);
        assert_eq!(flyout_out().secs, 0.083);
        assert_eq!(dialog_in().secs, 0.25);
        assert_eq!(scrim_in().secs, 0.167);
        assert_eq!(dialog_scale(0.0), 0.96);
        assert_eq!(dialog_scale(1.0), 1.0);
        assert_eq!(page_offset(0.0), 24.0);
        assert_eq!(page_offset(1.0), 0.0);
        assert_eq!(BAR_DELAY_SECS, 0.4);
    }

    #[test]
    fn the_curves_decelerate_and_accelerate() {
        let d = Ease::FluentDecelerate;
        let a = Ease::FluentAccelerate;
        assert_eq!(d.apply(0.0), 0.0);
        assert_eq!(d.apply(1.0), 1.0);
        assert_eq!(a.apply(0.0), 0.0);
        assert_eq!(a.apply(1.0), 1.0);
        // (0, 0, 0, 1) is most of the move in the first third; (0.9, 0.1, 1, 0.2) is little of it in the first half.
        assert!(d.apply(0.3) > 0.7, "{}", d.apply(0.3));
        assert!(d.apply(0.6) > 0.9, "{}", d.apply(0.6));
        assert!(a.apply(0.5) < 0.2, "{}", a.apply(0.5));
        let (mut ld, mut la) = (0.0, 0.0);
        for i in 0..=1000 {
            let x = i as f32 / 1000.0;
            assert!(
                d.apply(x) >= ld - 1e-6 && a.apply(x) >= la - 1e-6,
                "step {i}"
            );
            ld = d.apply(x);
            la = a.apply(x);
        }
    }

    #[test]
    fn a_hover_settles_in_83_ms_within_a_frame() {
        let h = hover();
        // Linear: half way at 41.5 ms, done at 83 ms; one 60 Hz frame later it is certainly done.
        assert!((h.at(0.0415) - 0.5).abs() < 0.01);
        assert_eq!(h.at(0.083), 1.0);
        assert_eq!(h.at(0.083 + 1.0 / 60.0), 1.0);
        // One frame before the end it is not yet there.
        assert!(h.at(0.083 - 1.0 / 60.0) < 0.85);
    }

    #[test]
    fn the_presets_map_to_the_fluent_moves_and_other_tweens_are_untouched() {
        assert_eq!(preset(Motion::hover_120()), hover());
        assert_eq!(preset(Motion::press_80()).secs, 0.0);
        assert_eq!(preset(Motion::ease_out_200()), slide());
        assert_eq!(preset(Motion::popover_140()), slide());
        let other = Tween {
            secs: 0.3,
            ease: Ease::Linear,
        };
        assert_eq!(preset(other), other);
    }

    #[test]
    fn a_user_knob_wins_and_a_default_knob_gives_way() {
        let d = LookKnobs::default();
        assert_eq!(retime(&d, Motion::hover_120()), hover());
        let k = LookKnobs {
            hover_ms: 90.0,
            ..d
        };
        let tw = retime(&k, Motion::hover_120());
        assert!((tw.secs - 0.09).abs() < 1e-6);
        assert_eq!(tw.ease, Ease::OutCubic);
        assert_eq!(retime(&k, Motion::ease_out_200()), slide());
    }

    #[test]
    fn the_gate_moves_only_the_fluent_pair_and_off_means_instant() {
        use crate::motion;
        use bevy_ui_core::skin::Skin;
        use bevy_ui_core::tokens::{Theme, Tokens};
        let ctx = egui::Context::default();
        assert_eq!(motion::tween(&ctx, Motion::hover_120()).secs, 0.12);
        // The GNOME pair is its own and does not move.
        let g = Tokens::for_look(Theme::Dark, false, Skin::Gnome);
        crate::theme::apply(&ctx, &g, &Skin::Gnome.metrics(), 1.0, false);
        assert_eq!(
            motion::tween(&ctx, Motion::hover_120()),
            crate::gnome_motion::fill()
        );
        for theme in [Theme::Dark, Theme::Light] {
            let w = Tokens::for_look(theme, false, Skin::Windows);
            crate::theme::apply(&ctx, &w, &Skin::Windows.metrics(), 1.0, false);
            assert!(crate::theme::is_windows_fluent(&ctx) && !crate::theme::is_gnome_flat(&ctx));
            assert_eq!(motion::tween(&ctx, Motion::hover_120()), hover());
            assert_eq!(motion::tween(&ctx, Motion::press_80()).secs, 0.0);
            assert_eq!(motion::tween(&ctx, Motion::ease_out_200()), slide());
        }
        // High contrast is not the pair: the kit's own numbers.
        let hc = Tokens::for_look(Theme::HighContrast, false, Skin::Windows);
        crate::theme::apply(&ctx, &hc, &Skin::Windows.metrics(), 1.0, false);
        assert!(!crate::theme::is_windows_fluent(&ctx));
        assert_eq!(motion::tween(&ctx, Motion::hover_120()).secs, 0.12);
        // A capture: `animate` returns the end value at once and no animation frame is asked for.
        let w = Tokens::for_look(Theme::Dark, false, Skin::Windows);
        crate::theme::apply(&ctx, &w, &Skin::Windows.metrics(), 1.0, false);
        crate::motion::set_capture(&ctx, true);
        assert!(motion::is_off(&ctx));
        assert_eq!(
            motion::animate(&ctx, egui::Id::new("x"), 1.0, Motion::hover_120()),
            1.0
        );
    }

    #[test]
    fn reduced_motion_plays_no_frame() {
        use crate::motion;
        use bevy_ui_core::skin::Skin;
        use bevy_ui_core::tokens::{Theme, Tokens};
        let ctx = egui::Context::default();
        let w = Tokens::for_look(Theme::Light, false, Skin::Windows);
        crate::theme::apply(&ctx, &w, &Skin::Windows.metrics(), 1.0, true);
        assert!(motion::is_off(&ctx));
        // Even a move to a new target jumps to it.
        let id = egui::Id::new("y");
        assert_eq!(motion::animate(&ctx, id, 0.0, Motion::hover_120()), 0.0);
        assert_eq!(motion::animate(&ctx, id, 1.0, Motion::hover_120()), 1.0);
    }

    #[test]
    fn the_bar_is_2_px_at_rest_6_wide_after_400_ms_and_round() {
        use bar::*;
        assert_eq!(THUMB_W, 2.0);
        assert_eq!(THUMB_W_HOVER, 6.0);
        assert_eq!(GUTTER, 12.0);
        assert_eq!(width_at(0.0), 2.0);
        assert_eq!(width_at(1.0), 6.0);
        assert_eq!(width_at(0.5), 4.0);
        assert!(!want_wide(None, false));
        assert!(!want_wide(Some(0.39), false));
        assert!(want_wide(Some(0.4), false));
        assert!(want_wide(None, true), "a drag widens at once");
        let track = egui::Rect::from_min_size(egui::pos2(100.0, 0.0), egui::vec2(GUTTER, 300.0));
        let t = thumb_rect(track, 10.0, 50.0, THUMB_W);
        assert_eq!((t.width(), t.height(), t.top()), (2.0, 50.0, 10.0));
        assert_eq!(t.right(), track.right() - INSET);
        let w = thumb_rect(track, 10.0, 50.0, THUMB_W_HOVER);
        assert_eq!(
            w.right(),
            t.right(),
            "it widens to the left, its right edge fixed"
        );
    }
}
