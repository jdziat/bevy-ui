//! Buttons: rest, hover, focus, pressed, disabled, busy (task K1).
//!
//! This file also holds what the five control files share: the `State` of a control, its `Look` (the colours of one state, read from `Tokens`), the focus ring, the busy
//! indicator and `Motion`. Surfaces are flat and solid. Every colour pair a state draws is checked by the tests in
//! `tests/controls.rs` in every theme.

use crate::egui::{
    self, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    accesskit,
};
use bevy_ui_core::tokens::{Rgb, Tokens, contrast};

/// Whether the interface may animate. A busy indicator moves only when `reduced_motion` is false.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Motion {
    pub reduced_motion: bool,
}

impl Motion {
    /// Nothing moves: the busy indicator is three still dots.
    pub const REDUCED: Motion = Motion {
        reduced_motion: true,
    };
    /// The busy indicator turns.
    pub const FULL: Motion = Motion {
        reduced_motion: false,
    };
}

impl Default for Motion {
    /// Quiet unless the caller says otherwise.
    fn default() -> Motion {
        Motion::REDUCED
    }
}

/// The states a control draws. `Focus` is the rest look with the focus ring around it. A control that is focused and
/// hovered or pressed draws the ring over that look (see `Resolved`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    Rest,
    Hover,
    Focus,
    Pressed,
    Disabled,
    Busy,
}

impl State {
    pub const ALL: [State; 6] = [
        State::Rest,
        State::Hover,
        State::Focus,
        State::Pressed,
        State::Disabled,
        State::Busy,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            State::Rest => "rest",
            State::Hover => "hover",
            State::Focus => "focus",
            State::Pressed => "pressed",
            State::Disabled => "disabled",
            State::Busy => "busy",
        }
    }
}

/// The colours of a control in one state. `fill` is `None` for a control with no surface of its own (a ghost button at
/// rest): it sits straight on the panel, so its `text` must read on every surface. `edge` is the control edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub fill: Option<Rgb>,
    pub text: Rgb,
    pub edge: Option<Rgb>,
}

/// The four kinds of button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Primary, Kind::Secondary, Kind::Ghost, Kind::Danger];

    pub const fn label(self) -> &'static str {
        match self {
            Kind::Primary => "Primary",
            Kind::Secondary => "Secondary",
            Kind::Ghost => "Ghost",
            Kind::Danger => "Danger",
        }
    }
}

/// Smallest hit target in logical pixels: 24 (WCAG 2.5.8), or 44 when a control asks for the touch size.
pub const MIN_TARGET: f32 = 24.0;
pub const TOUCH_TARGET: f32 = 44.0;
/// The height of a text button, a field and a select. 32 so the per-theme control radius (11, 13, 15) reads and no button is a
/// capsule (a corner radius of half the height or more).
pub const CONTROL_H: f32 = 32.0;

/// The drawn height of a control at scale 1 on `ctx`: the skin's `control_draw_height` (macOS 22, Windows and GNOME 32, the
/// pre-N1 `CONTROL_H`) once `theme::apply` has run, else `CONTROL_H`.
pub fn control_base(ctx: &egui::Context) -> f32 {
    crate::theme::skin_metrics(ctx).map_or(CONTROL_H, |m| m.control_draw_height)
}

/// A control's slot and hit height at the text scale on `ctx`: the skin's control height grown with the text, never under the 24 px
/// target. The control is drawn `drawn_h` tall, centred in this slot.
pub fn control_h(ctx: &egui::Context) -> f32 {
    crate::theme::text_height(ctx, control_base(ctx))
}

/// The height a control is drawn at: the skin's control height at the text scale (22 on macOS at scale 1), never taller than its
/// `control_h` slot. The hit rect is the slot, so a 22 px control keeps a 24 px target.
pub fn drawn_h(ctx: &egui::Context) -> f32 {
    (control_base(ctx) * crate::theme::text_scale(ctx)).min(control_h(ctx))
}

/// The drawn shape of a control whose hit rect is `hit`: as tall as `drawn_h`, centred on `hit` (the same rect when the slot is
/// not taller).
pub fn drawn_rect(ctx: &egui::Context, hit: Rect) -> Rect {
    drawn_rect_for(ctx, hit, ControlSize::Regular)
}

/// The two control sizes of the macOS glass pair (spec `docs/design/bevy/g1-macos-glass.md` section 11): Regular (22 high, radius 6,
/// 12 px of padding each side of the label) for everything inside rows and toolbars, Large (28 high, radius 8, 16 px of padding) for
/// the primary action of a footer, a panel, a sheet or a dialog. There is no third size. Every other skin and theme has one control
/// height, so `Large` draws as `Regular` there and nothing outside the pair moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ControlSize {
    #[default]
    Regular,
    Large,
}

/// The corner radius of a capsule `height` high: half the height, in whole pixels.
pub fn capsule_radius(height: f32) -> u8 {
    (height / 2.0).round().clamp(0.0, 255.0) as u8
}

/// The height of a Regular control of the glass pair.
pub const REGULAR_H: f32 = 22.0;
/// The height of a Large control of the glass pair.
pub const LARGE_H: f32 = 28.0;
/// The corner radius of a Regular and of a Large control of the glass pair.
pub const REGULAR_RADIUS: f32 = 6.0;
pub const LARGE_RADIUS: f32 = 8.0;
/// The room a Large text button leaves each side of its label (Regular: `BUTTON_PAD_X`).
pub const LARGE_PAD_X: f32 = 16.0;

impl ControlSize {
    pub const ALL: [ControlSize; 2] = [ControlSize::Regular, ControlSize::Large];

    /// The drawn height at text scale 1 in the glass pair.
    pub const fn height(self) -> f32 {
        match self {
            ControlSize::Regular => REGULAR_H,
            ControlSize::Large => LARGE_H,
        }
    }

    /// The corner radius in the glass pair.
    pub const fn radius(self) -> f32 {
        match self {
            ControlSize::Regular => REGULAR_RADIUS,
            ControlSize::Large => LARGE_RADIUS,
        }
    }

    /// The padding each side of a label in the glass pair.
    pub const fn pad_x(self) -> f32 {
        match self {
            ControlSize::Regular => BUTTON_PAD_X,
            ControlSize::Large => LARGE_PAD_X,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            ControlSize::Regular => "Regular",
            ControlSize::Large => "Large",
        }
    }
}

/// Whether `size` is the Large size of the glass pair on `ctx` (the only place the two sizes differ).
fn is_large_glass(ctx: &egui::Context, size: ControlSize) -> bool {
    size == ControlSize::Large && crate::theme::is_macos_skin(ctx)
}

/// Whether `size` is the Large size of the GNOME flat pair on `ctx` (`SkinMetrics::control_height_large`, 42; spec `g2-gnome.md` 6).
fn is_large_gnome(ctx: &egui::Context, size: ControlSize) -> bool {
    size == ControlSize::Large && crate::theme::is_gnome_flat(ctx)
}

/// Whether `size` is the Large size of the Windows Fluent pair on `ctx` (`SkinMetrics::control_height_large`, 40; spec `g3-windows.md` 6.1).
fn is_large_windows(ctx: &egui::Context, size: ControlSize) -> bool {
    size == ControlSize::Large && crate::theme::is_windows_fluent(ctx)
}

/// Whether `size` is the Large size of the KDE Breeze pair on `ctx` (`SkinMetrics::control_height_large`, 38; spec `g4-kde.md` 6).
fn is_large_kde(ctx: &egui::Context, size: ControlSize) -> bool {
    size == ControlSize::Large && crate::theme::is_kde_flat(ctx)
}

/// The padding each side of a Regular and of a Large KDE Breeze label (spec 6: 10 and 16).
pub const KDE_PAD_X: f32 = 10.0;
pub const KDE_LARGE_PAD_X: f32 = 16.0;
/// The icon of a text button in the KDE Breeze pair and the gap after it (spec 6: icon 16, gap 6).
pub const KDE_ICON_SIZE: f32 = 16.0;
pub const KDE_ICON_GAP: f32 = 6.0;
/// How much of its own colour a disabled KDE control keeps (spec 6.1: the content and the frame at 0.5).
pub const KDE_DISABLED_ALPHA: f32 = 0.5;
/// The accent tint over the surface of a hovered and of a pressed KDE control (spec 1.7: 0.10 and 0.20).
pub const KDE_HOVER_TINT: f32 = 0.10;
pub const KDE_PRESSED_TINT: f32 = 0.20;
/// The tween of a KDE hover or focus fill (spec 8.1): 150 ms, eased out.
///
/// It is the kit's hover preset: `motion::tween` turns it into the KDE fill move (`kde_motion::fill`, 150 ms on the Breeze curve) in this
/// pair, and a theme's own hover knob still wins.
pub fn kde_hover_150() -> crate::motion::Tween {
    Motion::hover_120()
}

/// The colour of the KDE focus ring (spec 6.4): the Breeze blue in the dark theme, the accent ink `#0b72b0` (4.5:1 on the view) in
/// the light one, where `#3daee9` is 2.4:1.
pub fn kde_ring_ink(t: &Tokens) -> Rgb {
    if t.scheme == bevy_ui_core::tokens::Scheme::Light {
        [0x0b, 0x72, 0xb0]
    } else {
        bevy_ui_core::skin::KDE_ACCENT
    }
}

/// The content of a disabled KDE control on `ground`: `KDE_DISABLED_ALPHA` of `ink` over it, solid, moved on only as far as the 3:1
/// floor of a disabled control asks.
pub fn kde_disabled_text(ground: Rgb, ink: Rgb) -> Rgb {
    (0..=50)
        .map(|i| lerp(ground, ink, KDE_DISABLED_ALPHA + i as f32 * 0.01))
        .find(|c| contrast(*c, ground) >= DISABLED_TEXT_FLOOR + 0.05)
        .unwrap_or(ink)
}

/// `kde_disabled_text` on a half-faded accent fill: the dark ink of the accent (1.10) over the dark pane has no step that reads at 3:1
/// (2.6:1 at the most), so the lighter of the two inks `a` and `b` is taken when it reads better.
pub fn kde_disabled_on(fill: Rgb, a: Rgb, b: Rgb) -> Rgb {
    let ink = if contrast(a, fill) >= contrast(b, fill) {
        a
    } else {
        b
    };
    kde_disabled_text(fill, ink)
}

/// The padding each side of a Large Windows Fluent label (spec 6.1: 16, Regular 12).
pub const WINDOWS_LARGE_PAD_X: f32 = 16.0;
/// The icon of a text button in the Windows Fluent pair and the gap after it (spec 6.1: icon 16, gap 8).
pub const WINDOWS_ICON_SIZE: f32 = 16.0;
pub const WINDOWS_ICON_GAP: f32 = 8.0;
/// How much of its own colour a disabled Windows Fluent control keeps (spec 6.4, 1.11: the text colour at 0.36, a fill at 0.8).
pub const WINDOWS_DISABLED_TEXT: f32 = 0.36;
pub const WINDOWS_DISABLED_FILL: f32 = 0.8;

/// The fill of a disabled accent button in the Windows Fluent pair (spec `g3-windows.md` 6.4): `#3a3a3a` dark, `#c8c8c8` light.
pub fn windows_disabled_accent_fill(t: &Tokens) -> Rgb {
    if t.scheme == bevy_ui_core::tokens::Scheme::Light {
        [0xc8, 0xc8, 0xc8]
    } else {
        [0x3a, 0x3a, 0x3a]
    }
}

/// The padding each side of a Large GNOME label (spec 6: 20, Regular 12).
pub const GNOME_LARGE_PAD_X: f32 = 20.0;
/// The icon of a text button in the GNOME flat pair and the gap after it (spec 6: icon 16, gap 8).
pub const GNOME_ICON_SIZE: f32 = 16.0;
pub const GNOME_ICON_GAP: f32 = 8.0;
/// How opaque the content of a disabled GNOME control is (spec 6.1).
pub const GNOME_DISABLED_ALPHA: f32 = 0.5;
/// The fill of a destructive GNOME button (spec 6.1): white on it is 5.9:1.
pub const GNOME_DESTRUCTIVE: Rgb = [0xc0, 0x1c, 0x28];

/// The drawn height of a `size` control at scale 1 on `ctx`: Large is `LARGE_H` in the glass pair, every other case is the skin's
/// `control_base`.
pub fn size_base(ctx: &egui::Context, size: ControlSize) -> f32 {
    if is_large_glass(ctx, size) {
        LARGE_H
    } else if is_large_gnome(ctx, size) || is_large_windows(ctx, size) || is_large_kde(ctx, size) {
        crate::theme::skin_metrics(ctx).map_or(control_base(ctx), |m| m.control_height_large)
    } else {
        control_base(ctx)
    }
}

/// `control_h` for a `size` control: the slot and hit height at the text scale, never under the 24 px target.
pub fn control_h_for(ctx: &egui::Context, size: ControlSize) -> f32 {
    crate::theme::text_height(ctx, size_base(ctx, size))
}

/// `drawn_h` for a `size` control.
pub fn drawn_h_for(ctx: &egui::Context, size: ControlSize) -> f32 {
    (size_base(ctx, size) * crate::theme::text_scale(ctx)).min(control_h_for(ctx, size))
}

/// `drawn_rect` for a `size` control.
pub fn drawn_rect_for(ctx: &egui::Context, hit: Rect, size: ControlSize) -> Rect {
    let d = ((hit.height() - drawn_h_for(ctx, size)) / 2.0).max(0.0);
    Rect::from_min_max(
        Pos2::new(hit.min.x, hit.min.y + d),
        Pos2::new(hit.max.x, hit.max.y - d),
    )
}

/// The corner radius of a `size` control `height` high: 8 for Large on the macOS skin, else `radius`. Fields, selects and toggles take this;
/// a button is a capsule (`button_radius_for`).
pub(crate) fn radius_for(ctx: &egui::Context, height: f32, size: ControlSize) -> CornerRadius {
    if is_large_glass(ctx, size) {
        CornerRadius::same(LARGE_RADIUS.min(height / 2.0 - 1.0).max(0.0).round() as u8)
    } else {
        radius(ctx, height)
    }
}

/// The corner radius of a button of `size` `height` high: a capsule (half the height) for Large on the macOS skin, else `radius_for`.
pub(crate) fn button_radius_for(
    ctx: &egui::Context,
    height: f32,
    size: ControlSize,
) -> CornerRadius {
    if is_large_glass(ctx, size) {
        CornerRadius::same(capsule_radius(height))
    } else {
        radius_for(ctx, height, size)
    }
}

/// The height of a one-line list row on `ctx`: the skin's `row_height_sidebar` (macOS 28, Windows and GNOME 32) at the text
/// scale, else `fallback`. A row is its own hit rect, so it is never under 24 px.
pub fn row_h(ctx: &egui::Context, fallback: f32) -> f32 {
    crate::theme::text_height(
        ctx,
        crate::theme::skin_metrics(ctx).map_or(fallback, |m| m.row_height_sidebar),
    )
}
/// The side of an icon-only button with no skin applied: 32 px, the height of the other controls (with a skin it is `control_h`).
pub const ICON_BUTTON: f32 = CONTROL_H;
/// The focus ring: 2 px wide, drawn 1 px outside the control so a sliver of ground shows between them (controls 28 px and taller).
pub const RING_W: f32 = 2.0;
pub const RING_GAP: f32 = 1.0;
/// Controls whose shorter side is under this (a checkbox, a radio, a switch's mark) get the small ring.
pub const SMALL_CONTROL: f32 = 20.0;
/// The small ring: thinner and flush against the control (no gap), so it does not swallow a 16 px mark.
pub const SMALL_RING_W: f32 = 1.5;
pub const SMALL_RING_GAP: f32 = 0.0;

/// The width of the focus ring and the gap between it and the control, for a control of `size`: the small ring under
/// `SMALL_CONTROL`, else the standard one.
pub fn ring_metrics(size: Vec2) -> (f32, f32) {
    if size.x.min(size.y) < SMALL_CONTROL {
        (SMALL_RING_W, SMALL_RING_GAP)
    } else {
        (RING_W, RING_GAP)
    }
}

/// The focus ring of the macOS glass pair: 3 px wide at half the accent's opacity (alpha 128 of 255), no gap.
pub const GLASS_RING_W: f32 = 3.0;
/// The spec's ring opacity (6.7). Rendered, it is under 3:1 against the dark ground (1.5 to 1.7:1), so the pair draws the ring at
/// `glass_ring_alpha` instead: the least opacity that reaches `GLASS_RING_FLOOR`.
pub const GLASS_RING_ALPHA: f32 = 0.5;
/// The least contrast the focus ring keeps against the pane, a card and the sidebar (WCAG 1.4.11).
pub const GLASS_RING_FLOOR: f64 = 3.0;
/// The ring alpha (of 255) the pair draws, found by `glass_ring_alpha` for the dark and the light theme and held by a test.
pub const GLASS_RING_ALPHA_DARK: u8 = 222;
pub const GLASS_RING_ALPHA_LIGHT: u8 = 239;

/// The widest standard ring a skin asks for (macOS: 3 px).
const RING_W_MAX: f32 = 3.0;

/// The room a ring (of either size) needs outside the control, for a painter clip.
const RING_ROOM: f32 = 6.0;

/// `ring_metrics` for a control on `ctx`: the standard ring takes the skin's `focus_ring_width` once `theme::apply` has run (the
/// small ring stays 1.5 px, it has no room for more).
pub fn ring_metrics_in(ctx: &egui::Context, size: Vec2) -> (f32, f32) {
    let (w, gap) = ring_metrics(size);
    match crate::theme::skin_metrics(ctx) {
        Some(m) if w == RING_W => (m.focus_ring_width.clamp(1.0, RING_W_MAX), gap),
        _ => (w, gap),
    }
}

/// The hit size of a control: at least 24x24, or 44x44 on request.
pub fn hit_size(touch: bool) -> Vec2 {
    let m = if touch { TOUCH_TARGET } else { MIN_TARGET };
    Vec2::splat(m)
}

pub(crate) fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// A colour moved `t` of the way towards `to`.
pub fn lerp(a: Rgb, to: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [m(a[0], to[0]), m(a[1], to[1]), m(a[2], to[2])]
}

/// White or black, whichever reads better on `fill` (at least 4.5:1 on any fill the skins use). The one helper for the label or glyph
/// on an accent fill; the window's toolbar has the same rule.
pub fn ink_on(fill: Rgb) -> Rgb {
    if contrast([255, 255, 255], fill) >= contrast([0, 0, 0], fill) {
        [255, 255, 255]
    } else {
        [0, 0, 0]
    }
}

/// How far a skin accent's hover and pressed fills sit from the rest fill: 8 and 16 percent, solid (no alpha).
pub const SKIN_HOVER_MIX: f32 = 0.08;
pub const SKIN_PRESSED_MIX: f32 = 0.16;

/// A skin accent fill moved `k` of the way towards its label ink (lighter under white ink, darker under black), or, where that would
/// take the label under 4.5:1, the same distance away from the ink.
pub fn skin_step(accent: Rgb, k: f32) -> Rgb {
    let ink = ink_on(accent);
    let away: Rgb = if ink == [255, 255, 255] {
        [0, 0, 0]
    } else {
        [255, 255, 255]
    };
    let towards = lerp(accent, ink, k);
    if contrast(ink, towards) >= 4.5 {
        towards
    } else {
        lerp(accent, away, k)
    }
}

/// The look of an accent-filled control (a Primary button, a toggle that is on) in a skin whose accent is `accent`: the accent at
/// rest, `SKIN_HOVER_MIX` and `SKIN_PRESSED_MIX` of the way along on hover and pressed, the label `ink_on` it, the edge the fill.
pub fn skin_accent_look(accent: Rgb, state: State) -> Look {
    let fill = match state {
        State::Hover => skin_step(accent, SKIN_HOVER_MIX),
        State::Pressed => skin_step(accent, SKIN_PRESSED_MIX),
        _ => accent,
    };
    Look {
        fill: Some(fill),
        text: ink_on(accent),
        edge: Some(fill),
    }
}

/// `look` for a button on `ctx`: a Primary button in a skin with its own accent (`theme::skin_accent_in`) takes `skin_accent_look`;
/// everything else is `look`.
pub fn look_in(ctx: &egui::Context, t: &Tokens, kind: Kind, state: State) -> Look {
    if t.windows_fluent || t.kde_flat {
        // The Windows Fluent pair has its own accent steps (spec `g3-windows.md` 1.7), the skin's accent is the theme's; the KDE
        // pair has its own too (`kde_look`).
        return look(t, kind, state);
    }
    match crate::theme::skin_accent_in(ctx) {
        Some(_) if kind == Kind::Primary && state != State::Disabled => {
            let s = crate::theme::skinned(ctx, t);
            if s.accent == t.accent {
                look(t, kind, state)
            } else {
                skin_accent_look(s.accent, state)
            }
        }
        _ => look(t, kind, state),
    }
}

/// The hit rect and the drawn shape of every text or icon button of the last pass, kept only in a capture (`motion::set_capture`):
/// the window's layout dump reads the drawn height from here, because the accessibility bounds are the hit rect.
fn drawn_log_id() -> egui::Id {
    egui::Id::new("bevy_ui_kit::button::drawn_log")
}

fn log_drawn(ctx: &egui::Context, hit: Rect, drawn: Rect) {
    if !crate::motion::is_capture(ctx) {
        return;
    }
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let log = d.get_temp_mut_or_default::<(u64, Vec<(Rect, Rect)>)>(drawn_log_id());
        if log.0 != pass {
            *log = (pass, Vec::new());
        }
        log.1.push((hit, drawn));
    });
}

/// The drawn shape of the button whose hit rect is `hit` in the last pass of a capture (`None` outside a capture).
pub fn drawn_of(ctx: &egui::Context, hit: Rect) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<(u64, Vec<(Rect, Rect)>)>(drawn_log_id()))
        .and_then(|(_, v)| v.into_iter().find(|(h, _)| *h == hit).map(|(_, r)| r))
}

/// The fill of a control whose state is `state`, eased from where it was: hover fades in over 120 ms and a press over 80 ms
/// (`motion`), both back out over 120 ms. Only a fill that exists at rest, hover and press moves; every other look (a ghost's bare
/// rest, disabled, busy, the ring) changes at once, and so does everything while movement is off (reduced motion, a capture).
/// `faded_fill` over fills the caller already has (rest, hover, pressed): the tween of `id` between them.
fn faded_between(
    ctx: &egui::Context,
    id: egui::Id,
    state: State,
    fills: [Option<Rgb>; 3],
    now: Option<Rgb>,
) -> Option<Rgb> {
    let level = match state {
        State::Hover => 1.0,
        State::Pressed => 2.0,
        State::Rest | State::Focus => 0.0,
        State::Disabled | State::Busy => return now,
    };
    let tween = if level == 2.0 {
        Motion::press_80()
    } else {
        Motion::hover_120()
    };
    let v = crate::motion::animate(ctx, id.with("fade"), level, tween);
    if v == level {
        return now;
    }
    let [Some(rest), Some(hover), Some(press)] = fills else {
        return now;
    };
    Some(if v <= 1.0 {
        lerp(rest, hover, v.clamp(0.0, 1.0))
    } else {
        lerp(hover, press, (v - 1.0).clamp(0.0, 1.0))
    })
}

pub(crate) fn faded_fill(
    ctx: &egui::Context,
    t: &Tokens,
    kind: Kind,
    state: State,
    id: egui::Id,
    fill: Option<Rgb>,
) -> Option<Rgb> {
    let level = match state {
        State::Hover => 1.0,
        State::Pressed => 2.0,
        State::Rest | State::Focus => 0.0,
        State::Disabled | State::Busy => return fill,
    };
    let tween = if level == 2.0 {
        Motion::press_80()
    } else if t.kde_flat {
        kde_hover_150()
    } else {
        Motion::hover_120()
    };
    let v = crate::motion::animate(ctx, id.with("fade"), level, tween);
    if v == level {
        return fill;
    }
    let (rest, hover, press) = (
        look_in(ctx, t, kind, State::Rest).fill,
        look_in(ctx, t, kind, State::Hover).fill,
        look_in(ctx, t, kind, State::Pressed).fill,
    );
    let (Some(rest), Some(hover), Some(press)) = (rest, hover, press) else {
        return fill;
    };
    Some(if v <= 1.0 {
        lerp(rest, hover, v.clamp(0.0, 1.0))
    } else {
        lerp(hover, press, (v - 1.0).clamp(0.0, 1.0))
    })
}

/// The colour the focus ring is drawn in: the accent, which is at least 4.5:1 on every surface of every theme.
pub fn ring_color(t: &Tokens) -> Rgb {
    t.accent
}

/// The accent as a graphic on the page: `accent` itself where it reads at 3:1 on every surface of `t` (WCAG 1.4.11), else moved
/// towards white (dark scheme) or black (light scheme), solid, only as far as it takes. The GNOME blue #1C71D8 is 2.76:1 on a dark
/// card, so its ring and toggle edge are a lighter step of it there; the fills stay the exact accent.
pub fn accent_mark(t: &Tokens, accent: Rgb) -> Rgb {
    let to: Rgb = if t.scheme == bevy_ui_core::tokens::Scheme::Light {
        [0, 0, 0]
    } else {
        [255, 255, 255]
    };
    let reads = |c: Rgb| t.surfaces().iter().all(|(_, s)| contrast(c, *s) >= 3.0);
    (0..=50)
        .map(|i| lerp(accent, to, i as f32 * 0.01))
        .find(|c| reads(*c))
        .unwrap_or(accent)
}

/// The fill of a text field, a search field and an egui text edit: the recessed surface. Darker than the page in the dark themes
/// (`input`), the lightest surface (white, or the lightest of card, panel and segment) in the light ones, so a light field is a
/// white well with a 1 px border and never the grey a button has.
pub fn input_fill(t: &Tokens) -> Rgb {
    if t.macos_glass || t.gnome_flat || t.windows_fluent || t.kde_flat {
        // The recessed field of the glass pair is the translucent 1.5 fill over the pane (white 8 percent, black 5 percent), in both themes.
        return t.input;
    }
    if t.scheme == bevy_ui_core::tokens::Scheme::Light {
        [t.card, t.panel_top, t.segment]
            .into_iter()
            .max_by(|a, b| {
                bevy_ui_core::tokens::luminance(*a)
                    .total_cmp(&bevy_ui_core::tokens::luminance(*b))
            })
            .unwrap_or(t.card)
    } else {
        t.input
    }
}

/// The one raised fill of a Secondary or Danger button, a combo and egui's own buttons: lighter than the page in the dark themes
/// (`card`), the grey step (`input`) in the light ones, where the field is white. A disabled button keeps it.
pub fn control_fill(t: &Tokens) -> Rgb {
    if t.macos_glass {
        return over(glass_secondary_layer(t), t.panel_top);
    }
    if t.gnome_flat {
        return t.input;
    }
    if t.windows_fluent {
        return windows_standard_fill(t, State::Rest);
    }
    if t.kde_flat {
        // The Breeze button fill (spec 1.6): the window colour, which is the card.
        return t.card;
    }
    if t.scheme == bevy_ui_core::tokens::Scheme::Light {
        t.input
    } else {
        t.card
    }
}

/// How far a disabled button's text sits from its fill towards the text colour: 40 percent, raised only as far as the 3:1 floor
/// asks (in the light themes 40 percent of the text colour is under 3:1 on the grey fill).
pub const DISABLED_TEXT_MIX: f32 = 0.40;
/// The least contrast disabled button text keeps against its fill (the 4.5:1 text floor does not apply to a disabled control).
pub const DISABLED_TEXT_FLOOR: f64 = 3.0;

/// The disabled text colour on `fill`: `DISABLED_TEXT_MIX` of the way from the fill to the text colour, solid (no alpha), moved
/// further only until it reads at `DISABLED_TEXT_FLOOR` (with a little room for rounding).
pub fn disabled_text(t: &Tokens, fill: Rgb) -> Rgb {
    (0..=60)
        .map(|i| lerp(fill, t.text, DISABLED_TEXT_MIX + i as f32 * 0.01))
        .find(|c| contrast(*c, fill) >= DISABLED_TEXT_FLOOR + 0.05)
        .unwrap_or(t.text)
}

// ---------------------------------------------------------------- the macOS skin in a Liquid Glass theme (G1 U3)
//
// Spec `docs/design/bevy/g1-macos-glass.md` section 6. Controls have no outline stroke; their fills are translucent layers (white
// over the dark grounds, black over the light ones) so one fill reads on the pane, a card and the sidebar. `Look.fill` stays a
// solid colour for the contrast tests: the layers composited over the content pane (`Tokens::panel_top`). Only `Tokens.macos_glass`
// switches any of this on; every other skin and theme keeps the code above unchanged.

/// The Primary fill in the dark glass theme: a muted system blue. The system accent `#0a84ff` stays the colour of tints, the
/// selection and the focus ring, but white text on it is 3.65:1, under this project's 4.5:1 text bar, and the first fix for that
/// (`#0a6cdc`, HSL saturation 91 percent) read as a hard saturated blue on a real desktop. The fill is the same hue (215 degrees,
/// the Apple blue) with its saturation brought down to 58 percent and its lightness raised only as far as hover allows: hover is
/// 6 percent white over it, so the rest fill is the lightest that keeps white at 4.5:1 at hover.
///
/// | candidate (dark) | HSL saturation | white at rest | at hover | pressed |
/// |---|---|---|---|---|
/// | `#0a6cdc` (round 4) | 91 % | 5.01 | 4.53 | 5.94 |
/// | `#3b78cc` | 59 % | 4.43 | 3.99 (fails) | 5.27 |
/// | `#2f6fc7` | 62 % | 4.98 | 4.44 (fails) | 5.88 |
/// | `#3470c4` | 58 % | 4.93 | 4.39 (fails) | 5.82 |
/// | `#336dbf` (chosen) | 58 % | 5.15 | 4.57 | 6.07 |
///
/// The tinted look (accent at 0.16 over the surface, accent coloured label) was worked out and not taken: `#0a84ff` on that tint is
/// 3.53:1 over the pane and 3.13:1 over a card (light: 3.27 and 2.96), under the 4.5:1 text bar, and a tint is no louder than a
/// Secondary fill, so it would not read as the one primary action. Tertiary 3:1 floor: this fill is 3.01:1 against the dark pane.
pub const GLASS_PRIMARY_DARK: Rgb = [0x33, 0x6d, 0xbf];
/// The Primary fill in the light glass theme: `#386ebb`, hue 215 degrees, HSL saturation 54 percent (round 4: `#0062cc`, 100
/// percent). White on it is 5.10:1 at rest, 4.53:1 at hover (hover moves towards white in both themes) and 6.02:1 pressed. It is
/// the softest blue of the family that keeps 4.5:1 at hover: `#3c6eb5` (50 percent) is 4.55 and greyer, `#3470c4` is 4.39 (fails).
pub const GLASS_PRIMARY_LIGHT: Rgb = [0x38, 0x6e, 0xbb];
/// Hover moves a fill by 6 percent (white over a dark theme, black over a light one; `fit_layer` lowers it for the one text colour,
/// the light Danger red, that only keeps 4.5:1 on so dark a fill); pressed lays 10 percent black over the hover fill.
pub const GLASS_HOVER_STEP: f32 = 0.06;
pub const GLASS_PRESS_STEP: f32 = 0.10;
/// Disabled content is at 35 percent alpha (spec 6.8), raised only as far as the 3:1 disabled floor asks.
pub const GLASS_DISABLED_ALPHA: f32 = 0.35;
/// The top highlight of a Primary button: white at 18 percent.
pub const GLASS_HIGHLIGHT_ALPHA: f32 = 0.18;

/// A translucent colour layer: the colour and its opacity (0 to 1).
pub type Layer = (Rgb, f32);

/// The layers composited, the first at the bottom.
pub fn stack(layers: &[Layer]) -> Layer {
    let mut col = [0.0f32; 3];
    let mut a = 0.0f32;
    for (c, la) in layers {
        let na = la + a * (1.0 - la);
        if na <= 0.0 {
            continue;
        }
        for i in 0..3 {
            col[i] = (c[i] as f32 * la + col[i] * a * (1.0 - la)) / na;
        }
        a = na;
    }
    (
        [
            col[0].round() as u8,
            col[1].round() as u8,
            col[2].round() as u8,
        ],
        a,
    )
}

/// `layer` laid over the solid `ground`.
pub fn over(layer: Layer, ground: Rgb) -> Rgb {
    lerp(ground, layer.0, layer.1)
}

/// The colour an egui painter draws `layer` with (straight alpha).
pub fn layer_color(layer: Layer) -> Color32 {
    Color32::from_rgba_unmultiplied(
        layer.0[0],
        layer.0[1],
        layer.0[2],
        (layer.1.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn srgb_to_linear(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(l: f64) -> f64 {
    let l = l.clamp(0.0, 1.0);
    if l <= 0.0031308 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

/// What the window's renderer shows for `c` (egui's premultiplied colour) drawn over the opaque `ground`: the target is sRGB, so the
/// GPU adds the premultiplied colour and the ground in linear light, `enc(lin(premul) + lin(ground) * (1 - a))`, not the
/// `ground + a * (c - ground)` of a gamma blend. A white 10 percent layer over the dark pane renders as 39 where the gamma maths
/// says 50, and a black 5 percent layer over white as 249 where it says 242: the layers of this skin render at about half strength.
/// Measured on the kit board (selected row 40 over 28, secondary fill 39 over 27).
pub fn rendered_over(c: Color32, ground: Rgb) -> Rgb {
    let a = f64::from(c.a()) / 255.0;
    let ch = |p: u8, g: u8| {
        let l =
            srgb_to_linear(f64::from(p) / 255.0) + srgb_to_linear(f64::from(g) / 255.0) * (1.0 - a);
        (linear_to_srgb(l) * 255.0).round() as u8
    };
    [
        ch(c.r(), ground[0]),
        ch(c.g(), ground[1]),
        ch(c.b(), ground[2]),
    ]
}

/// The colour to paint `layer` with so that the window's renderer (`rendered_over`) shows what the spec's gamma blend says over
/// `ground` (the content pane): the premultiplied colour is solved per channel for the least opacity at which it can be made, so a
/// white layer needs a little more opacity than the spec's number and a black one over white a little more too. Over a ground other
/// than `ground` it is the nearest the layer can be (a few levels over the card, the sidebar and the window ground).
pub fn render_layer(layer: Layer, ground: Rgb) -> Color32 {
    let (c, a) = (layer.0, f64::from(layer.1.clamp(0.0, 1.0)));
    if a <= 0.0 {
        return Color32::TRANSPARENT;
    }
    if a >= 0.999 {
        return Color32::from_rgb(c[0], c[1], c[2]);
    }
    let want: Vec<f64> = (0..3)
        .map(|i| {
            let g = f64::from(ground[i]);
            srgb_to_linear((g + (f64::from(c[i]) - g) * a) / 255.0)
        })
        .collect();
    let lg: Vec<f64> = (0..3)
        .map(|i| srgb_to_linear(f64::from(ground[i]) / 255.0))
        .collect();
    let mut k = (a * 255.0).round() as i32;
    while k <= 255 {
        let ak = f64::from(k) / 255.0;
        let mut p = [0u8; 3];
        let mut ok = true;
        for i in 0..3 {
            let need = want[i] - lg[i] * (1.0 - ak);
            if need < -0.002 {
                ok = false;
                break;
            }
            let v = (linear_to_srgb(need.max(0.0)) * 255.0).round();
            if v > f64::from(k) + 0.5 {
                ok = false;
                break;
            }
            p[i] = v as u8;
        }
        if ok {
            return Color32::from_rgba_premultiplied(p[0], p[1], p[2], k as u8);
        }
        k += 1;
    }
    layer_color(layer)
}

fn is_dark(t: &Tokens) -> bool {
    t.scheme == bevy_ui_core::tokens::Scheme::Dark
}

/// The ink of an overlay: white over a dark theme, black over a light one.
fn glass_ink(t: &Tokens) -> Rgb {
    if is_dark(t) { [255; 3] } else { [0; 3] }
}

/// The deeper blue of a Primary fill (see `GLASS_PRIMARY_DARK`).
pub fn glass_primary(t: &Tokens) -> Rgb {
    if is_dark(t) {
        GLASS_PRIMARY_DARK
    } else {
        GLASS_PRIMARY_LIGHT
    }
}

/// The recessed fill of a field and the off track of a switch (spec 1.5): white at 8 percent, black at 5 percent.
pub fn glass_field_layer(t: &Tokens) -> Layer {
    (glass_ink(t), if is_dark(t) { 0.08 } else { 0.05 })
}

/// The fill of a Secondary button, a select and a Danger button (spec 6.2): white at 10 percent, black at 6 percent.
pub fn glass_secondary_layer(t: &Tokens) -> Layer {
    (glass_ink(t), if is_dark(t) { 0.10 } else { 0.06 })
}

/// The surfaces a control of `kind` sits on: the pane and the card, and the sidebar for everything but Danger (Danger text is on
/// the pane and in cards only; the sidebar fill is a step too dim for red text at 4.5:1 in the light theme).
fn glass_grounds(t: &Tokens, kind: Kind) -> Vec<Rgb> {
    let mut g = vec![t.panel_top, t.card];
    if kind != Kind::Danger {
        g.push(t.dune);
    }
    g
}

/// The red of a Danger button's text (spec 6.9, plain red text on the Secondary fill): the status colour `blocked`, moved towards
/// white (dark) or black (light) only as far as it takes to read at 5.2:1 (4.5:1 plus what 13 px strokes lose when drawn) on the Secondary fill over the pane and over a card. The dark `#ff6961` is 4.03:1
/// on that fill over the pane and 3.55:1 over a card (white at 10 percent is a light ground for it), so it is lifted a little there;
/// the light `#c9261a` needs no lift.
pub fn glass_danger_text(t: &Tokens) -> Rgb {
    glass_danger_text_on(t, glass_secondary_layer(t))
}

/// `glass_danger_text` for any fill `fill` the Danger button wears (hover and pressed lay more over the Secondary one): the same
/// search, so the red moves away from the fill as far as its contrast asks and the hover and pressed steps are not capped by the text.
pub fn glass_danger_text_on(t: &Tokens, fill: Layer) -> Rgb {
    let away = glass_ink(t);
    (0..=100)
        .map(|i| lerp(t.blocked, away, i as f32 * 0.01))
        .find(|c| {
            [t.panel_top, t.card]
                .iter()
                .all(|g| contrast(*c, over(fill, *g)) >= 5.2)
                && [t.panel_top, t.card, t.app_bg].iter().all(|g| {
                    contrast(*c, rendered_over(render_layer(fill, t.panel_top), *g)) >= 5.2
                })
        })
        .unwrap_or(away)
}

/// How much of the accent a prominent glass button (Primary) carries over its neutral glass: a clear tint, not a fill. Its label is
/// the theme's own text colour (one ink for icon and label), which holds 4.5:1 on the tint in every state (the tests check it).
pub fn glass_tint_alpha(t: &Tokens) -> f32 {
    if is_dark(t) { 0.24 } else { 0.18 }
}

/// The text colour of a button of `kind` at rest.
fn glass_text(t: &Tokens, kind: Kind) -> Rgb {
    match kind {
        Kind::Danger => glass_danger_text(t),
        _ => t.text,
    }
}

/// `alpha` of a `ink` layer on top of `base`, lowered in half percent steps until the text of `kind` reads on the result at 4.5:1 on
/// every ground it sits on. A Danger button is not held to this: its red text moves instead.
fn fit_layer(t: &Tokens, kind: Kind, base: &[Layer], ink: Rgb, want: f32) -> f32 {
    if kind == Kind::Danger {
        // The Danger red moves instead (`glass_danger_text_on`), so its steps are the spec's.
        return want;
    }
    let text = glass_text(t, kind);
    let grounds = glass_grounds(t, kind);
    let mut a = want;
    while a > 0.0 {
        let mut layers = base.to_vec();
        layers.push((ink, a));
        let st = stack(&layers);
        if grounds.iter().all(|g| contrast(text, over(st, *g)) >= 4.5) {
            return a;
        }
        a -= 0.005;
    }
    0.0
}

/// The layers a button of `kind` paints in `state`, bottom first. Primary is one opaque layer. Secondary and Danger rest on
/// `glass_secondary_layer`, Ghost on nothing. Hover adds a step, pressed black over the hover.
pub fn glass_layers(t: &Tokens, kind: Kind, state: State) -> Vec<Layer> {
    let level = match state {
        State::Hover => 1,
        State::Pressed => 2,
        _ => 0,
    };
    if kind == Kind::Primary {
        // Prominent glass (spec `g1-macos-glass.md` 11.6): the neutral glass of a Secondary button with the accent laid over it at
        // `glass_tint_alpha`, so the capsule is a tinted translucent one and never a saturated flat fill. Hover and pressed add the
        // same white and black steps every glass control takes.
        let mut layers = vec![glass_secondary_layer(t), (t.accent, glass_tint_alpha(t))];
        if level >= 1 {
            layers.push((glass_ink(t), GLASS_HOVER_STEP));
        }
        if level == 2 {
            layers.push(([0; 3], GLASS_PRESS_STEP));
        }
        return layers;
    }
    let mut layers: Vec<Layer> = Vec::new();
    match kind {
        Kind::Ghost => {
            if level >= 1 {
                layers.push(glass_field_layer(t));
            }
        }
        _ => {
            layers.push(glass_secondary_layer(t));
            if level >= 1 {
                let a = fit_layer(t, kind, &layers, glass_ink(t), GLASS_HOVER_STEP);
                layers.push((glass_ink(t), a));
            }
        }
    }
    if level == 2 {
        let a = fit_layer(t, kind, &layers, [0; 3], GLASS_PRESS_STEP);
        layers.push(([0; 3], a));
    }
    layers
}

/// The fill a button paints at a fade `level` (0 rest, 1 hover, 2 pressed, fractions between): the layers of the two states either
/// side, mixed in premultiplied colour so the fade is smooth over any ground.
pub fn glass_fill_at(t: &Tokens, kind: Kind, level: f32) -> Layer {
    let of = |s| stack(&glass_layers(t, kind, s));
    let (a, b, k) = if level <= 1.0 {
        (of(State::Rest), of(State::Hover), level.clamp(0.0, 1.0))
    } else {
        (
            of(State::Hover),
            of(State::Pressed),
            (level - 1.0).clamp(0.0, 1.0),
        )
    };
    let pa = a.1;
    let pb = b.1;
    let alpha = pa + (pb - pa) * k;
    if alpha <= 0.0 {
        return (a.0, 0.0);
    }
    let mix = |i: usize| (a.0[i] as f32 * pa * (1.0 - k) + b.0[i] as f32 * pb * k) / alpha;
    (
        [
            mix(0).round() as u8,
            mix(1).round() as u8,
            mix(2).round() as u8,
        ],
        alpha,
    )
}

/// How opaque disabled content is: `GLASS_DISABLED_ALPHA`, raised in one percent steps until it still reads at the 3:1 disabled
/// floor (`DISABLED_TEXT_FLOOR`) on the pane, a card and the sidebar, bare and under a Secondary fill. The spec's 35 percent is
/// under 3:1 on some of these, and the audit is kept.
pub fn glass_disabled_alpha(t: &Tokens) -> f32 {
    let tint = glass_secondary_layer(t);
    let mut grounds: Vec<Rgb> = vec![t.panel_top, t.card, t.dune];
    grounds.extend([t.panel_top, t.card, t.dune].map(|g| over(tint, g)));
    (0..=65)
        .map(|i| GLASS_DISABLED_ALPHA + i as f32 * 0.01)
        .find(|a| {
            grounds
                .iter()
                .all(|g| contrast(lerp(*g, t.text, *a), *g) >= DISABLED_TEXT_FLOOR + 0.05)
        })
        .unwrap_or(1.0)
}

/// The ring colour as the window renders it over `ground` at `alpha` (of 255): egui premultiplies in gamma space and the GPU adds in
/// linear light (`rendered_over`).
pub fn rendered_ring(t: &Tokens, alpha: u8, ground: Rgb) -> Rgb {
    let a = ring_accent(t);
    rendered_over(
        Color32::from_rgba_unmultiplied(a[0], a[1], a[2], alpha),
        ground,
    )
}

/// The accent the ring is drawn in (`accent_mark` of the skinned accent).
fn ring_accent(t: &Tokens) -> Rgb {
    accent_mark(t, t.accent)
}

/// The least ring alpha (of 255) at which the ring, as rendered, reads at `GLASS_RING_FLOOR` against the pane, a card, the sidebar and the window ground.
/// The spec's 128 is 1.5 to 1.8:1 there. Against the control itself (the Secondary fill) 3:1 is out of reach in the dark theme even
/// with an opaque ring (3.1:1 over the pane, 2.8:1 over a card), so the ground is the bar and the control ratio is reported by a test.
pub fn glass_ring_alpha(t: &Tokens) -> u8 {
    (128u8..=255)
        .find(|a| {
            [t.panel_top, t.card, t.dune, t.app_bg]
                .iter()
                .all(|g| contrast(rendered_ring(t, *a, *g), *g) >= GLASS_RING_FLOOR)
        })
        .unwrap_or(255)
}

/// How opaque a disabled checkbox or radio is: the `glass_disabled_alpha`, raised until the box itself is 2:1 against the pane and a
/// card (the spec's 35 percent left a dark disabled mark at 1.6:1 with its tick the same colour as the box). The tick and the dot of
/// a disabled mark stay white.
pub fn glass_disabled_mark_alpha(t: &Tokens) -> f32 {
    let from = glass_disabled_alpha(t);
    (0..=65)
        .map(|i| from + i as f32 * 0.01)
        .find(|a| {
            [t.panel_top, t.card]
                .iter()
                .all(|g| contrast(lerp(*g, t.accent, *a), *g) >= 2.0)
        })
        .unwrap_or(1.0)
        .min(1.0)
}

/// The strength of the 1 px top highlight over a control whose fill is `fill`: white at `GLASS_HIGHLIGHT_ALPHA`, fading to nothing as
/// the fill gets lighter (the highlight is a catch of light on a darker surface, so on a fill that is already near white it would
/// be a gloss): linear in the fill's luminance from the full strength at 0.4 and under to 0 at 0.93 and over (a light Secondary
/// button, 240 over the white pane, keeps about 0.04; a white capsule, none).
pub fn highlight_strength(fill: Rgb) -> f32 {
    let l = bevy_ui_core::tokens::luminance(fill) as f32;
    (GLASS_HIGHLIGHT_ALPHA * ((0.93 - l) / (0.93 - 0.40)).clamp(0.0, 1.0))
        .min(GLASS_HIGHLIGHT_ALPHA)
}

/// The 1 px top highlight of a glass control (spec 6.1): white at up to 18 percent (`highlight_strength`) along the top edge,
/// between the corner arcs, laid over the control's own fill `fill` (the layers as composited over the pane). The colour is solved
/// for the window's renderer so that over the pane the row is `highlight_row(fill)`. A fill that is already white gets none.
pub fn paint_top_highlight(painter: &egui::Painter, rect: Rect, corner: CornerRadius, fill: Rgb) {
    let a = highlight_strength(fill);
    if a <= 0.004 {
        return;
    }
    let y = rect.min.y + 0.5;
    let inset = f32::from(corner.nw);
    painter.line_segment(
        [
            Pos2::new(rect.min.x + inset, y),
            Pos2::new(rect.max.x - inset, y),
        ],
        Stroke::new(
            1.0,
            if a < FAINT_HIGHLIGHT {
                // A faint line is plain white at its alpha: solved for the pane it would turn into a bright line over the darker
                // ground a control sits on in a card or on the board.
                layer_color(([255; 3], a))
            } else {
                render_layer(([255; 3], a), fill)
            },
        ),
    );
}

/// Under this strength the top highlight is drawn as plain white at its alpha, not solved for the renderer.
pub const FAINT_HIGHLIGHT: f32 = 0.06;

/// The colour of the highlight row over a control whose fill is `fill`: white at `highlight_strength` over it.
pub fn highlight_row(fill: Rgb) -> Rgb {
    lerp(fill, [255; 3], highlight_strength(fill))
}

/// The look of a button in the glass pair. `fill` is the layers composited over the pane (a solid colour to measure against).
fn glass_look(t: &Tokens, kind: Kind, state: State) -> Look {
    if state == State::Disabled {
        let fill = (kind != Kind::Ghost).then(|| over(glass_secondary_layer(t), t.panel_top));
        let ground = fill.unwrap_or(t.panel_top);
        return Look {
            fill,
            text: lerp(ground, t.text, glass_disabled_alpha(t)),
            edge: None,
        };
    }
    let st = stack(&glass_layers(t, kind, state));
    Look {
        fill: (st.1 > 0.0).then(|| over(st, t.panel_top)),
        text: if kind == Kind::Danger {
            glass_danger_text_on(t, st)
        } else {
            glass_text(t, kind)
        },
        edge: None,
    }
}

fn glass_log_id() -> egui::Id {
    egui::Id::new("bevy_ui_kit::button::glass_log")
}

/// One drawn control of the last pass: what the layout dump says about it (`painted_controls`).
#[derive(Debug, Clone, PartialEq)]
pub struct PaintedControl {
    /// `button-primary`, `button-secondary`, `button-ghost`, `button-danger`, `field`, `select`, `toggle-off`, `toggle-on`, `chip`,
    /// `segmented`, `ring`.
    pub kind: String,
    pub rect: Rect,
    /// The corner radius the control was painted with, when the control said (`record_control_r`).
    pub radius: Option<f32>,
    /// The widest outline stroke painted on exactly this rect (0 when the control has none). For `ring`, the ring's stroke width.
    pub stroke: f32,
    /// The alpha of the fill painted on this rect (0 to 255). For `ring`, the alpha of its stroke colour.
    pub alpha: u8,
}

/// Note a control of the glass pair that was just painted into `rect`, in a capture only. The layout dump reads them back with
/// `painted_controls`, which looks at the shapes egui was given, so a stroke added to a control later shows up there.
pub fn record_control(ctx: &egui::Context, kind: &str, rect: Rect) {
    record_control_with(ctx, kind, rect, None);
}

/// `record_control` for a control that knows its corner radius: the dump carries it (`radius:<kind>:<n>`) for the size rule of
/// `scripts/gui/g1_u13.py`.
pub fn record_control_r(ctx: &egui::Context, kind: &str, rect: Rect, radius: f32) {
    record_control_with(ctx, kind, rect, Some(radius));
}

type GlassLog = (u64, Vec<(String, Rect, Option<f32>)>);

fn record_control_with(ctx: &egui::Context, kind: &str, rect: Rect, radius: Option<f32>) {
    if !crate::motion::is_capture(ctx)
        || !(crate::theme::is_macos_family(ctx)
            || crate::theme::is_gnome_flat(ctx)
            || crate::theme::is_windows_fluent(ctx)
            || crate::theme::is_kde_flat(ctx))
    {
        return;
    }
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let log = d.get_temp_mut_or_default::<GlassLog>(glass_log_id());
        if log.0 != pass {
            *log = (pass, Vec::new());
        }
        log.1.push((kind.to_string(), rect, radius));
    });
}

/// The controls `record_control` noted this pass, each with the stroke and fill alpha of the shape egui holds for its rect. Empty
/// outside a capture and outside the glass pair.
pub fn painted_controls(ctx: &egui::Context) -> Vec<PaintedControl> {
    let Some((pass, log)) = ctx.data(|d| d.get_temp::<GlassLog>(glass_log_id())) else {
        return Vec::new();
    };
    if pass != ctx.cumulative_pass_nr() {
        return Vec::new();
    }
    fn walk(shape: &egui::Shape, out: &mut Vec<egui::epaint::RectShape>) {
        match shape {
            egui::Shape::Rect(r) => out.push(r.clone()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut layers: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().collect());
    for order in [
        egui::Order::Background,
        egui::Order::Middle,
        egui::Order::Foreground,
        egui::Order::Tooltip,
        egui::Order::Debug,
    ] {
        layers.push(egui::LayerId::new(order, egui::Id::NULL));
    }
    layers.push(egui::LayerId::background());
    let mut rects = Vec::new();
    ctx.graphics(|g| {
        for id in layers {
            if let Some(list) = g.get(id) {
                for clipped in list.all_entries() {
                    walk(&clipped.shape, &mut rects);
                }
            }
        }
    });
    let same = |a: Rect, b: Rect| {
        (a.min - b.min).abs().max_elem() < 0.01 && (a.max - b.max).abs().max_elem() < 0.01
    };
    log.into_iter()
        .map(|(kind, rect, radius)| {
            let on: Vec<_> = rects.iter().filter(|r| same(r.rect, rect)).collect();
            let stroke = on
                .iter()
                .filter(|r| r.stroke.width > 0.0 && r.stroke.color.a() > 0)
                .map(|r| r.stroke.width)
                .fold(0.0, f32::max);
            let alpha = if kind == "ring" {
                on.iter()
                    .filter(|r| r.stroke.width > 0.0)
                    .map(|r| r.stroke.color.a())
                    .max()
                    .unwrap_or(0)
            } else {
                on.iter().map(|r| r.fill.a()).max().unwrap_or(0)
            };
            PaintedControl {
                kind,
                rect,
                radius,
                stroke,
                alpha,
            }
        })
        .collect()
}

/// The look of a button in the GNOME flat pair (spec `g2-gnome.md` 6.1): nothing has a stroke. Suggested (Primary) is the accent with
/// white text, Default (Secondary) the field fill (1.6), Flat (Ghost) bare with the hover fill (1.7), Destructive (Danger) the red
/// `GNOME_DESTRUCTIVE` with white text. Hover and pressed move a fill 8 and 16 percent towards the text colour of the pair (fg over
/// the fill); a Destructive and a Suggested fill move so the white text keeps 4.5:1. A disabled control is the same at 0.5: the fill
/// and the content each at half over the ground, solid (no pointer hover); the content is raised only as far as the 3:1 floor asks.
pub fn gnome_look(t: &Tokens, kind: Kind, state: State) -> Look {
    let white: Rgb = [255; 3];
    let step = |c: Rgb, k: f32| lerp(c, t.text, k);
    let (rest_fill, rest_text): (Option<Rgb>, Rgb) = match kind {
        Kind::Primary => (Some(t.accent), t.on_accent),
        Kind::Secondary => (Some(t.input), t.text),
        Kind::Ghost => (None, t.text),
        Kind::Danger => (Some(GNOME_DESTRUCTIVE), white),
    };
    let level = match state {
        State::Hover => 1,
        State::Pressed => 2,
        _ => 0,
    };
    if state == State::Disabled {
        let fill = rest_fill.map(|f| lerp(t.panel_top, f, GNOME_DISABLED_ALPHA));
        let ground = fill.unwrap_or(t.panel_top);
        // 0.5 of the content over the fill, raised only as far as the 3:1 disabled floor asks (white at 0.5 over a half-faded accent
        // fill in the light theme is 1.5:1).
        let text = (0..=50)
            .map(|i| lerp(ground, rest_text, GNOME_DISABLED_ALPHA + i as f32 * 0.01))
            .find(|c| contrast(*c, ground) >= DISABLED_TEXT_FLOOR + 0.05)
            .unwrap_or(rest_text);
        return Look {
            fill,
            text,
            edge: None,
        };
    }
    let fill = match (kind, level) {
        (_, 0) => rest_fill,
        (Kind::Primary, 1) => Some(primary_fill(t, 0.12)),
        (Kind::Primary, _) => Some(primary_fill(t, 0.26)),
        (Kind::Danger, 1) => Some(lerp(GNOME_DESTRUCTIVE, [0; 3], 0.10)),
        (Kind::Danger, _) => Some(lerp(GNOME_DESTRUCTIVE, [0; 3], 0.24)),
        (Kind::Secondary, 1) => Some(step(t.input, 0.06)),
        (Kind::Secondary, _) => Some(step(t.input, 0.12)),
        (Kind::Ghost, 1) => Some(t.hover),
        (Kind::Ghost, _) => Some(step(t.panel_top, 0.12)),
    };
    Look {
        fill,
        text: rest_text,
        edge: None,
    }
}

/// The fill of a standard Windows Fluent button (and of a combo box) in `state` (spec `g3-windows.md` 6.2): white 6.05 percent over the card
/// in the dark theme (`#383838`), `#fdfdfd` in the light one; hover `#3d3d3d` and `#f6f6f6`, pressed `#323232` and `#f9f9f9` (approx).
pub fn windows_standard_fill(t: &Tokens, state: State) -> Rgb {
    let dark = t.scheme != bevy_ui_core::tokens::Scheme::Light;
    let pick = |d: Rgb, l: Rgb| if dark { d } else { l };
    match state {
        State::Hover => pick([0x3d, 0x3d, 0x3d], [0xf6, 0xf6, 0xf6]),
        State::Pressed => pick([0x32, 0x32, 0x32], [0xf9, 0xf9, 0xf9]),
        _ => pick([0x38, 0x38, 0x38], [0xfd, 0xfd, 0xfd]),
    }
}

/// The hairline round a standard Windows Fluent button (spec 6.2): `#404040` dark, `#e5e5e5` light.
pub fn windows_standard_edge(t: &Tokens) -> Rgb {
    if t.scheme != bevy_ui_core::tokens::Scheme::Light {
        [0x40, 0x40, 0x40]
    } else {
        [0xe5, 0xe5, 0xe5]
    }
}

/// The darker bottom edge of a standard button in the light Windows Fluent theme (spec 6.2, approx `#cfcfcf`); none in the dark one.
pub fn windows_bottom_edge(t: &Tokens) -> Option<Rgb> {
    (t.scheme == bevy_ui_core::tokens::Scheme::Light).then_some([0xcf, 0xcf, 0xcf])
}

/// The look of a button in the Windows Fluent pair (spec `g3-windows.md` 6.2 and 6.4). Standard (Secondary) keeps the Fluent fill and
/// the hairline; Accent (Primary) is the accent with no edge, 0.9 and 0.8 of it over the layer on hover and pressed (1.7); Subtle
/// (Ghost) is bare with the row hover fill on hover; Danger is a standard button with red text and no red edge. Disabled: the content at
/// 0.36 and the fill at 0.8 of its rest over the layer, and no change to the hairline.
pub fn windows_look(t: &Tokens, kind: Kind, state: State) -> Look {
    let ground = t.panel_top;
    let (rest_fill, rest_text, edge): (Option<Rgb>, Rgb, Option<Rgb>) = match kind {
        Kind::Primary => (Some(t.accent), t.on_accent, None),
        Kind::Secondary => (
            Some(windows_standard_fill(t, State::Rest)),
            t.text,
            Some(windows_standard_edge(t)),
        ),
        Kind::Ghost => (None, t.text, None),
        Kind::Danger => (
            Some(windows_standard_fill(t, State::Rest)),
            t.blocked,
            Some(windows_standard_edge(t)),
        ),
    };
    if state == State::Disabled {
        // A disabled accent button is a neutral fill (WinUI `AccentButtonBackgroundDisabled`), not the accent dimmed (spec 6.4).
        let fill = if kind == Kind::Primary {
            Some(windows_disabled_accent_fill(t))
        } else {
            rest_fill.map(|f| lerp(ground, f, WINDOWS_DISABLED_FILL))
        };
        return Look {
            fill,
            text: lerp(fill.unwrap_or(ground), t.text, WINDOWS_DISABLED_TEXT),
            edge,
        };
    }
    let dark = t.scheme != bevy_ui_core::tokens::Scheme::Light;
    let fill = match (kind, state) {
        (Kind::Primary, State::Hover) => Some(lerp(ground, t.accent, 0.9)),
        (Kind::Primary, State::Pressed) => Some(lerp(ground, t.accent, 0.8)),
        (Kind::Ghost, State::Hover) => Some(t.selection),
        (Kind::Ghost, State::Pressed) => Some(lerp(t.app_bg, t.selection, 0.7)),
        (_, State::Hover) => Some(windows_standard_fill(t, State::Hover)),
        (_, State::Pressed) => Some(windows_standard_fill(t, State::Pressed)),
        _ => rest_fill,
    };
    // The pressed accent button of the light theme dims its label to 0.7 (spec 1.7; transient, exempt from the contrast floor).
    let text = match (kind, state) {
        (Kind::Primary, State::Pressed) if !dark => {
            lerp(fill.unwrap_or(t.accent), t.on_accent, 0.7)
        }
        (Kind::Secondary | Kind::Danger, State::Pressed) if !dark => {
            lerp(fill.unwrap_or(ground), rest_text, 0.78)
        }
        _ => rest_text,
    };
    Look { fill, text, edge }
}

/// Paint the hairline of a Windows Fluent button or combo box and, in the light theme, its darker bottom edge (spec 6.2).
pub fn paint_windows_edge(
    painter: &egui::Painter,
    rect: Rect,
    corner: CornerRadius,
    t: &Tokens,
    edge: Rgb,
    bottom: bool,
) {
    painter.rect_stroke(
        rect,
        corner,
        Stroke::new(1.0, rgb(edge)),
        StrokeKind::Inside,
    );
    if let (true, Some(b)) = (bottom, windows_bottom_edge(t)) {
        let r = f32::from(corner.sw);
        let y = rect.max.y - 0.5;
        painter.line_segment(
            [Pos2::new(rect.min.x + r, y), Pos2::new(rect.max.x - r, y)],
            Stroke::new(1.0, rgb(b)),
        );
    }
}

/// The look of a button in the KDE Breeze pair (spec `g4-kde.md` 6.1). Default (Secondary): the button fill (1.6, the window colour)
/// with a 1 px frame 1.5, the accent frame and a 0.10 (hover) or 0.20 (pressed) accent tint on hover. Primary: the accent fill, the
/// dark ink (1.10) and a 1 px accent frame, a step lighter on hover and darker pressed. Flat (Ghost): bare, with the tint and the
/// accent frame only on hover. Destructive (Danger): Default with red text and the red frame on hover (no tint: red text keeps 4.5:1 on the bare card only). Disabled: the
/// content and the frame at 0.5 over the pane, no hover.
pub fn kde_look(t: &Tokens, kind: Kind, state: State) -> Look {
    let ground = t.panel_top;
    let (rest_fill, rest_text, rest_edge): (Option<Rgb>, Rgb, Option<Rgb>) = match kind {
        Kind::Primary => (Some(t.accent), t.on_accent, Some(t.accent)),
        Kind::Secondary => (Some(t.card), t.text, Some(t.line)),
        Kind::Ghost => (None, t.text, None),
        Kind::Danger => (Some(t.card), t.blocked, Some(t.line)),
    };
    if state == State::Disabled {
        return match kind {
            Kind::Primary => {
                let fill = lerp(ground, t.accent, KDE_DISABLED_ALPHA);
                Look {
                    fill: Some(fill),
                    text: kde_disabled_on(fill, t.on_accent, t.text),
                    edge: Some(fill),
                }
            }
            Kind::Ghost => Look {
                fill: None,
                text: kde_disabled_text(ground, t.text),
                edge: None,
            },
            _ => Look {
                fill: rest_fill,
                text: kde_disabled_text(t.card, rest_text),
                edge: Some(lerp(ground, t.line, KDE_DISABLED_ALPHA)),
            },
        };
    }
    let level = match state {
        State::Hover => 1,
        State::Pressed => 2,
        _ => 0,
    };
    let tint = if level == 1 {
        KDE_HOVER_TINT
    } else {
        KDE_PRESSED_TINT
    };
    let red = t.blocked;
    let (fill, edge) = match (kind, level) {
        (_, 0) => (rest_fill, rest_edge),
        (Kind::Primary, 1) => (Some(lerp(t.accent, [255; 3], 0.12)), Some(t.accent)),
        (Kind::Primary, _) => (Some(lerp(t.accent, [0; 3], 0.12)), Some(t.accent)),
        // Red text reads at 4.5:1 on the bare card only; a tint under it costs more than the ratio has, so hover is the red frame.
        (Kind::Danger, 1) => (rest_fill, Some(red)),
        (Kind::Danger, _) => (Some(lerp(t.card, red, 0.08)), Some(red)),
        (_, _) => (Some(lerp(t.card, t.accent, tint)), Some(t.accent)),
    };
    Look {
        fill,
        text: rest_text,
        edge,
    }
}

/// The look of a button of `kind` in `state`. Pure: the drawing code and the tests read the same function.
pub fn look(t: &Tokens, kind: Kind, state: State) -> Look {
    if t.macos_glass {
        return glass_look(t, kind, state);
    }
    if t.kde_flat {
        return kde_look(t, kind, state);
    }
    if t.gnome_flat {
        return gnome_look(t, kind, state);
    }
    if t.windows_fluent {
        return windows_look(t, kind, state);
    }
    if state == State::Disabled && kind == Kind::Ghost {
        // A ghost button has no surface or outline at rest, so it has none disabled either: dim text on the ground (the dim text
        // reads at 4.5:1 on every surface).
        return Look {
            fill: None,
            text: t.text_dim,
            edge: None,
        };
    }
    if state == State::Disabled {
        // The same raised fill every other button has (a disabled Primary is no longer the darkest fill on the page), the full
        // control edge, and 40 percent text. The label alone says it is off.
        let fill = control_fill(t);
        return Look {
            fill: Some(fill),
            text: disabled_text(t, fill),
            edge: Some(t.border),
        };
    }
    let (rest_fill, text, edge): (Option<Rgb>, Rgb, Option<Rgb>) = match kind {
        Kind::Primary => (Some(t.accent), t.on_accent, None),
        Kind::Secondary => (Some(control_fill(t)), t.text, Some(t.border)),
        Kind::Ghost => (None, t.text, None),
        Kind::Danger => (Some(control_fill(t)), t.blocked, Some(t.blocked)),
    };
    let fill = match (kind, state) {
        (Kind::Primary, State::Hover) => Some(primary_fill(t, 0.12)),
        (Kind::Primary, State::Pressed) => Some(primary_fill(t, 0.26)),
        (_, State::Hover) => Some(t.hover),
        (_, State::Pressed) => Some(pressed_fill(t)),
        _ => rest_fill,
    };
    let edge = if kind == Kind::Primary { fill } else { edge };
    Look { fill, text, edge }
}

/// The look of a dialog's destructive confirm: a solid `blocked` fill with `on_danger` text (4.5:1), so it outweighs the Secondary
/// Cancel beside it. Hover and pressed move the fill away from the text colour (towards white under dark text, towards black under
/// light text), so the text keeps its contrast. The edge is the fill.
pub fn solid_danger_look(t: &Tokens, state: State) -> Look {
    let away: Rgb = if bevy_ui_core::tokens::luminance(t.on_danger) < 0.5 {
        [255, 255, 255]
    } else {
        [0, 0, 0]
    };
    let fill = match state {
        State::Hover => lerp(t.blocked, away, 0.12),
        State::Pressed => lerp(t.blocked, away, 0.26),
        _ => t.blocked,
    };
    Look {
        fill: Some(fill),
        text: t.on_danger,
        edge: Some(fill),
    }
}

/// The least contrast a Primary hover and pressed fill must have against the rest fill: the steps people can see.
pub const PRIMARY_HOVER_STEP: f32 = 1.14;
pub const PRIMARY_PRESSED_STEP: f32 = 1.30;

/// A Primary fill moved from the accent towards black or towards white until it is `step` (a contrast ratio) away from it, starting
/// at `k0` of the way. A direction counts only while the fill still reads: its text at 4.5:1 and its edge at 3:1 on every surface
/// (WCAG 1.4.11). Of the two directions the one that gets there in the fewer percent wins. A 12 percent step towards black on
/// #1c1c1f is invisible, and towards white on the Liquid Glass dark accent loses its edge, so the direction is per theme. A test
/// holds the minimum step between rest, hover and pressed in all five.
pub fn primary_fill(t: &Tokens, k0: f32) -> Rgb {
    let step = if k0 < 0.2 {
        PRIMARY_HOVER_STEP
    } else {
        PRIMARY_PRESSED_STEP
    };
    let reads = |c: Rgb| {
        contrast(t.on_accent, c) >= 4.5 && t.surfaces().iter().all(|(_, s)| contrast(c, *s) >= 3.0)
    };
    let search = |to: Rgb| -> Option<(f32, Rgb)> {
        (0..=40)
            .map(|i| k0 + i as f32 * 0.02)
            .take_while(|k| *k <= 0.9)
            .map(|k| (k, lerp(t.accent, to, k)))
            .take_while(|(_, c)| reads(*c))
            .find(|(_, c)| contrast(t.accent, *c) >= step as f64)
    };
    match (search([0, 0, 0]), search([255, 255, 255])) {
        (Some((kb, b)), Some((kw, w))) => {
            if kw < kb {
                w
            } else {
                b
            }
        }
        (Some((_, c)), None) | (None, Some((_, c))) => c,
        (None, None) => lerp(t.accent, [0, 0, 0], k0),
    }
}

/// The pressed fill of Secondary, Danger and Ghost: the hover fill pressed in, never lighter than it, and at least a visible step
/// (1.1:1) darker where the text on it still reads (in the light themes the danger text caps how far).
pub fn pressed_fill(t: &Tokens) -> Rgb {
    let reads = |c: Rgb| contrast(t.blocked, c) >= 4.5 && contrast(t.text_dim, c) >= 4.5;
    let mut best = lerp(t.hover, [0, 0, 0], 0.06);
    for i in 0..=40 {
        let c = lerp(t.hover, [0, 0, 0], 0.06 + i as f32 * 0.02);
        if !reads(c) {
            break;
        }
        best = c;
        if contrast(t.hover, c) >= 1.1 {
            break;
        }
    }
    best
}

/// What an interaction came to: the fill state and whether the ring shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Resolved {
    pub state: State,
    pub ring: bool,
}

/// `forced` pins a state for the kit board and screenshots; a real frame passes `None` and reads the response.
pub(crate) fn resolve(
    resp: &Response,
    enabled: bool,
    busy: bool,
    forced: Option<State>,
) -> Resolved {
    if let Some(s) = forced {
        return Resolved {
            state: if s == State::Focus { State::Rest } else { s },
            ring: s == State::Focus,
        };
    }
    let state = if !enabled {
        State::Disabled
    } else if busy {
        State::Busy
    } else if resp.is_pointer_button_down_on() {
        State::Pressed
    } else if resp.hovered() {
        State::Hover
    } else {
        State::Rest
    };
    Resolved {
        state,
        ring: enabled && resp.has_focus(),
    }
}

/// The control radius at `height`: the skin's `control_radius` (4 Windows, 6 macOS, 8 GNOME, read from the context once
/// `theme::apply` has run), held a pixel under half the height so a control is never a capsule. Pills are for status badges only.
pub(crate) fn radius(ctx: &egui::Context, height: f32) -> CornerRadius {
    CornerRadius::same(
        crate::theme::control_radius(ctx)
            .min(height / 2.0 - 1.0)
            .max(0.0)
            .round() as u8,
    )
}

/// A focus ring as the skin draws it: `w` wide, `gap` clear of the control (negative: inside its edge), at `alpha` opacity, with
/// an `inner` line (white in a dark theme, black in a light one) between the control and the ring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingSpec {
    pub w: f32,
    pub gap: f32,
    pub alpha: f32,
    pub inner: f32,
}

impl RingSpec {
    /// How far the ring reaches outside the control (0 for an inset ring).
    pub fn reach(&self) -> f32 {
        if self.gap < 0.0 {
            0.0
        } else {
            self.inner + self.gap + self.w
        }
    }
}

/// The ring of a control of `size` on `ctx`: the small ring under `SMALL_CONTROL`; else the skin's (macOS 3 px at 50 percent with
/// a 1 px gap, Windows 2 px with a 2 px inner line, GNOME 2 px inset); before any `apply` the 2 px ring with a 1 px gap.
pub fn ring_spec_in(ctx: &egui::Context, size: Vec2) -> RingSpec {
    let (w, gap) = ring_metrics(size);
    let plain = RingSpec {
        w,
        gap,
        alpha: 1.0,
        inner: 0.0,
    };
    if crate::theme::is_macos_family(ctx) {
        // Spec 6.7: 3 px at the accent's alpha 0.5, flush against the control (gap 0), on every control kind and size (a checkbox and
        // a radio too: they are 18 px here, not the 16 px mark the small ring was made for).
        return RingSpec {
            w: GLASS_RING_W,
            gap: 0.0,
            alpha: f32::from(if ctx.style().visuals.dark_mode {
                GLASS_RING_ALPHA_DARK
            } else {
                GLASS_RING_ALPHA_LIGHT
            }) / 255.0,
            inner: 0.0,
        };
    }
    match crate::theme::skin_metrics(ctx) {
        Some(m) if w == RING_W => RingSpec {
            w: m.focus_ring_width.clamp(1.0, RING_W_MAX),
            gap: m.focus_ring_gap,
            alpha: m.focus_ring_alpha,
            inner: m.focus_ring_inner,
        },
        _ => plain,
    }
}

/// The shapes of `spec` around `rect`: the inner line (if any), then the ring. Pure, so the tests read what the painter draws.
pub fn ring_shapes(
    rect: Rect,
    corner: CornerRadius,
    spec: RingSpec,
    t: &Tokens,
) -> Vec<egui::Shape> {
    // The Windows Fluent pair (spec `g3-windows.md` 2.6): the ring is white in a dark theme and black in a light one, with the opposite
    // colour as the inner line, whatever the accent is. Every other pair rings in the accent over a white or black inner line.
    let fluent = t.windows_fluent;
    let dark = t.scheme != bevy_ui_core::tokens::Scheme::Light;
    let a = if fluent {
        if dark { Color32::WHITE } else { Color32::BLACK }
    } else if t.kde_flat {
        // The KDE pair (spec `g4-kde.md` 6.4): the Breeze blue, its ink in the light theme.
        rgb(kde_ring_ink(t))
    } else {
        rgb(ring_color(t))
    };
    let col = if spec.alpha >= 1.0 {
        a
    } else {
        Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), (spec.alpha * 255.0).round() as u8)
    };
    let mut out = Vec::new();
    let c = corner.nw;
    if spec.gap < 0.0 {
        let inset = (-spec.gap - spec.w).max(0.0);
        out.push(egui::Shape::rect_stroke(
            rect.shrink(inset),
            CornerRadius::same(c.saturating_sub(inset.round() as u8)),
            Stroke::new(spec.w, col),
            StrokeKind::Inside,
        ));
        return out;
    }
    let grow = |d: f32| CornerRadius::same(c.saturating_add(d.round() as u8));
    if spec.inner > 0.0 {
        let line = if dark == fluent {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        let g = spec.inner / 2.0;
        out.push(egui::Shape::rect_stroke(
            rect.expand(g),
            grow(g),
            Stroke::new(spec.inner, line),
            StrokeKind::Middle,
        ));
    }
    let g = spec.inner + spec.gap + spec.w / 2.0;
    out.push(egui::Shape::rect_stroke(
        rect.expand(g),
        grow(g),
        Stroke::new(spec.w, col),
        StrokeKind::Middle,
    ));
    out
}

/// The focus ring around `rect`, in the accent: `ring_spec_in` says how wide, how far out and whether it has an inner line.
/// Drawn on a painter whose clip is opened so a control at the edge of its panel is not cut.
pub(crate) fn paint_ring(ui: &Ui, rect: Rect, t: &Tokens, corner: CornerRadius) {
    paint_ring_on(ui.painter(), rect, t, corner);
}

/// `paint_ring` on a painter: a list row has a painter and no `Ui` of its own.
pub fn paint_ring_on(painter: &egui::Painter, rect: Rect, t: &Tokens, corner: CornerRadius) {
    let ctx = painter.ctx();
    let spec = ring_spec_in(ctx, rect.size());
    let skinned = crate::theme::skinned(ctx, t);
    let mut ring_tokens = skinned.clone().into_owned();
    ring_tokens.accent = accent_mark(&skinned, skinned.accent);
    let t = &ring_tokens;
    let p = painter.with_clip_rect(painter.clip_rect().expand(RING_ROOM));
    if spec.gap >= 0.0 {
        record_control(
            ctx,
            "ring",
            rect.expand(spec.inner + spec.gap + spec.w / 2.0),
        );
    }
    for s in ring_shapes(rect, corner, spec, t) {
        p.add(s);
    }
}

/// The focus ring of `rect` in `ink`, as `paint_ring` draws it otherwise: a KDE Primary button wears the dark ink of its label, since
/// the Breeze blue ring is the colour of its fill.
pub(crate) fn paint_ring_ink(ui: &Ui, rect: Rect, t: &Tokens, corner: CornerRadius, ink: Rgb) {
    let spec = ring_spec_in(ui.ctx(), rect.size());
    let mut ring_tokens = t.clone();
    ring_tokens.accent = ink;
    ring_tokens.kde_flat = false;
    let p = ui
        .painter()
        .with_clip_rect(ui.painter().clip_rect().expand(RING_ROOM));
    for s in ring_shapes(rect, corner, spec, &ring_tokens) {
        p.add(s);
    }
}

/// The room a text button leaves each side of its content.
pub const BUTTON_PAD_X: f32 = 12.0;
/// The least padding each side of a label when a button is squeezed into less room than its natural width.
const BUTTON_PAD_MIN: f32 = 4.0;
/// The icon of a text button: a 14 px glyph in a 14 px slot, then `ICON_GAP`. The busy indicator takes the same slot.
pub const ICON_SIZE: f32 = 14.0;
pub const ICON_GAP: f32 = 6.0;
/// The icon of a text button in the macOS glass pair (spec section 11: icon 16, gap 6).
pub const GLASS_ICON_SIZE: f32 = 16.0;

/// The icon slot of a text button on `ctx`: `GLASS_ICON_SIZE` in the glass pair, else `ICON_SIZE`.
pub fn icon_size_in(ctx: &egui::Context) -> f32 {
    if crate::theme::is_macos_family(ctx) {
        GLASS_ICON_SIZE
    } else if crate::theme::is_gnome_flat(ctx) {
        GNOME_ICON_SIZE
    } else if crate::theme::is_windows_fluent(ctx) {
        WINDOWS_ICON_SIZE
    } else if crate::theme::is_kde_flat(ctx) {
        KDE_ICON_SIZE
    } else {
        ICON_SIZE
    }
}

/// The gap between the icon and the label of a text button on `ctx`: `GNOME_ICON_GAP` in the GNOME flat pair, else `ICON_GAP`.
pub fn icon_gap_in(ctx: &egui::Context) -> f32 {
    if crate::theme::is_gnome_flat(ctx) {
        GNOME_ICON_GAP
    } else if crate::theme::is_windows_fluent(ctx) {
        WINDOWS_ICON_GAP
    } else if crate::theme::is_kde_flat(ctx) {
        KDE_ICON_GAP
    } else {
        ICON_GAP
    }
}

/// The slot of the icon (and of the busy indicator) in a text button that has an icon.
pub const BUSY_SLOT: f32 = ICON_SIZE;
/// The radius of the turning arc in a text button, and in an icon-only one (scaled down to sit well inside its 32 px square).
pub const BUSY_RADIUS: f32 = 6.0;
pub const BUSY_RADIUS_ICON: f32 = 4.5;

/// The busy indicator centred on `c`: three still dots, or a turning arc when `motion` allows it. `radius` is the arc's radius;
/// the still dots scale with it.
pub fn paint_busy(ui: &Ui, c: Pos2, color: Rgb, motion: Motion, radius: f32) {
    let col = rgb(color);
    let p = ui.painter();
    let k = radius / BUSY_RADIUS;
    if motion.reduced_motion {
        for dx in [-5.0, 0.0, 5.0] {
            p.circle_filled(Pos2::new(c.x + dx * k, c.y), 1.6 * k.max(0.75), col);
        }
    } else {
        let t = ui.input(|i| i.time) as f32;
        let a0 = t * std::f32::consts::TAU * 1.1;
        let pts: Vec<Pos2> = (0..=12)
            .map(|i| {
                let a = a0 + i as f32 / 12.0 * std::f32::consts::PI * 1.5;
                Pos2::new(c.x + radius * a.cos(), c.y + radius * a.sin())
            })
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.8, col)));
        ui.ctx().request_repaint();
    }
}

/// Write the AccessKit node of a control: role, name, bounds, the actions it takes, and its flags (`a11y::control`).
pub(crate) fn publish(
    ui: &Ui,
    resp: &Response,
    role: accesskit::Role,
    name: &str,
    enabled: bool,
    busy: bool,
    extra: impl FnOnce(&mut accesskit::Node),
) {
    crate::a11y::control(
        ui.ctx(),
        resp.id,
        resp.rect,
        role,
        name,
        enabled,
        busy,
        extra,
    );
}

/// The width of a text button whose label is `label_w` wide: `BUTTON_PAD_X` each side, and the icon slot and its gap only when
/// there is an icon. Call sites that reserve room for a button read this instead of adding the pieces up themselves.
pub fn text_button_width(label_w: f32, with_icon: bool) -> f32 {
    let icon = if with_icon { ICON_SIZE + ICON_GAP } else { 0.0 };
    (icon + label_w + 2.0 * BUTTON_PAD_X).max(MIN_TARGET)
}

/// `text_button_width` for a `size` button on `ctx`: a Large button of the glass pair has `LARGE_PAD_X` each side.
pub fn text_button_width_for(
    ctx: &egui::Context,
    label_w: f32,
    with_icon: bool,
    size: ControlSize,
) -> f32 {
    let pad = if is_large_glass(ctx, size) {
        LARGE_PAD_X
    } else if is_large_gnome(ctx, size) {
        GNOME_LARGE_PAD_X
    } else if is_large_windows(ctx, size) {
        WINDOWS_LARGE_PAD_X
    } else if is_large_kde(ctx, size) {
        KDE_LARGE_PAD_X
    } else if crate::theme::is_kde_flat(ctx) {
        KDE_PAD_X
    } else {
        BUTTON_PAD_X
    };
    let icon = if with_icon {
        icon_size_in(ctx) + icon_gap_in(ctx)
    } else {
        0.0
    };
    (icon + label_w + 2.0 * pad).max(MIN_TARGET)
}

/// The label font of a button of `size` on `ctx`: the body size in the regular weight, everywhere (the control table: no control label
/// is bold; a Large capsule's weight no longer differs from the cluster's).
pub fn capsule_font(ctx: &egui::Context, _size: ControlSize) -> FontId {
    FontId::proportional(crate::controls::metrics(ctx, crate::controls::Size::Regular).label_px)
}

/// A badge on a button: a dot in a colour, or a count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Badge {
    /// A 9 px dot in this colour with a 1.5 px ring of the surface round it.
    Dot(Rgb),
    /// A count in a capsule, at the micro size, in the accent.
    Count(usize),
}

/// The badge of a round glass button at its upper right: the colour rides a ring the colour of the control's ground, so it reads on glass.
pub fn paint_badge(ui: &Ui, rect: Rect, badge: Badge, t: &Tokens) {
    let p = ui.painter();
    match badge {
        Badge::Dot(c) => {
            let at = Pos2::new(rect.right() - 6.0, rect.top() + 6.0);
            p.circle_filled(at, 6.0, rgb(t.panel_top));
            p.circle_filled(at, 4.5, rgb(c));
            record_control_r(
                ui.ctx(),
                "badge",
                Rect::from_center_size(at, Vec2::splat(9.0)),
                4.5,
            );
        }
        Badge::Count(n) => {
            let font =
                crate::theme::semibold_px(ui.ctx(), bevy_ui_core::tokens::type_scale::MICRO);
            let g = p.layout_no_wrap(n.to_string(), font, Color32::PLACEHOLDER);
            let h = (g.size().y + 2.0).max(14.0);
            let w = (g.size().x + 8.0).max(h).ceil();
            let r = Rect::from_min_size(
                Pos2::new((rect.right() - w + 4.0).round(), (rect.top() - 3.0).round()),
                Vec2::new(w, h),
            );
            p.rect_filled(r.expand(1.5), h / 2.0 + 1.5, rgb(t.panel_top));
            p.rect_filled(r, h / 2.0, rgb(t.accent));
            p.galley(
                Pos2::new(
                    (r.center().x - g.size().x / 2.0).round(),
                    (r.center().y - g.size().y / 2.0).round(),
                ),
                g,
                rgb(t.on_accent),
            );
            record_control_r(ui.ctx(), "badge", r, h / 2.0);
        }
    }
}

/// A cluster pill: one glass capsule behind a group of round buttons (the title bar's capsule of search, more, share and new). `rect` is
/// the pill, full round; the fill is the glass Secondary layer over the pane, the 1 px light edge and soft top rim are the capsule's own.
/// In the plain looks it is the raised solid fill with the control edge. Paint it before the buttons.
pub fn paint_cluster(painter: &egui::Painter, rect: Rect, t: &Tokens) {
    let corner = CornerRadius::same(capsule_radius(rect.height()));
    if t.macos_glass || t.glass_material {
        painter.rect_filled(
            rect,
            corner,
            render_layer(glass_secondary_layer(t), t.panel_top),
        );
        paint_capsule_edge(painter, rect, corner, t, State::Rest);
    } else {
        painter.rect_filled(rect, corner, rgb(control_fill(t)));
        painter.rect_stroke(
            rect,
            corner,
            Stroke::new(1.0, rgb(t.line)),
            StrokeKind::Inside,
        );
    }
    record_control_r(
        painter.ctx(),
        "cluster",
        rect,
        f32::from(capsule_radius(rect.height())),
    );
}

/// The ink of an icon alone in a round button, as a fraction of the circle's diameter: 53 percent (the spec says about 50 to 55).
pub const ROUND_INK_RATIO: f32 = 0.53;

/// The ink gap between an icon of the icon font and the label beside it, in points: the spec's 6 to 8, measured between the two inks.
pub const INK_GAP: f32 = 7.0;
/// The layout gap an icon and its label would have with no bearings; callers that add up advances read it (the real gap is `INK_GAP`
/// between the inks).
pub const GLYPH_GAP: f32 = 4.0;

/// The measured ink of an icon and its label in one button, in points.
#[derive(Clone, Copy, Debug)]
pub struct GlyphInk {
    /// The icon's ink width.
    pub icon_w: f32,
    /// The room before the icon's ink in its advance box.
    pub icon_lb: f32,
    /// The room before the label's first ink.
    pub label_lb: f32,
    /// The ink of the whole block: icon ink, `INK_GAP`, label ink.
    pub extent: f32,
}

impl GlyphInk {
    /// From the laid out galleys of the icon and of the label.
    pub fn of(icon: &egui::Galley, label: &egui::Galley) -> GlyphInk {
        let (ilb, iw, _) = crate::icons::ink_x(icon);
        let (llb, lw, _) = crate::icons::ink_x(label);
        GlyphInk {
            icon_w: iw,
            icon_lb: ilb,
            label_lb: llb,
            extent: iw + INK_GAP + lw,
        }
    }
}

/// The ink extent of an icon of the icon font and a `label` set in the capsule's face on `ctx` (what `Button::glyph` lays out).
pub fn glyph_ink_extent(
    ctx: &egui::Context,
    icon: crate::icons::Icon,
    label: &str,
    size: ControlSize,
) -> f32 {
    let p = ctx.layer_painter(egui::LayerId::background());
    let ig = p.layout_no_wrap(
        icon.ch().to_string(),
        crate::icons::font(ctx, crate::icons::EM_CAPSULE),
        Color32::PLACEHOLDER,
    );
    let lg = p.layout_no_wrap(
        label.to_string(),
        capsule_font(ctx, size),
        Color32::PLACEHOLDER,
    );
    GlyphInk::of(&ig, &lg).extent
}

/// The width of a Large button whose icon and label have `extent` of ink between them: the spec's padding to the ink each side.
pub fn glyph_button_width(ctx: &egui::Context, extent: f32, size: ControlSize) -> f32 {
    let pad = text_button_width_for(ctx, 0.0, false, size) / 2.0;
    (extent + 2.0 * pad).max(MIN_TARGET)
}

/// The 1 px light edge of a Large capsule in the glass pair (the reference's rim): white at 22 percent in the dark theme, black at
/// 16 percent in the light one, around the whole capsule, with the top arc one step brighter so the light reads from above. Pressed
/// and hover keep it; disabled halves it. Solid colours at fixed alphas, no gradient.
pub fn paint_capsule_edge(
    painter: &egui::Painter,
    rect: Rect,
    corner: CornerRadius,
    t: &Tokens,
    state: State,
) {
    let (ink, a) = capsule_edge_layer(t);
    let k = if state == State::Disabled { 0.5 } else { 1.0 };
    painter.rect_stroke(
        rect,
        corner,
        Stroke::new(1.0, layer_color((ink, a * k))),
        StrokeKind::Inside,
    );
    // The soft top light: a second 1 px rim one pixel in, on the upper half only, following the arcs.
    let top = Rect::from_min_max(
        rect.min,
        Pos2::new(rect.max.x, rect.min.y + rect.height() * 0.45),
    );
    let inner = CornerRadius::same(corner.nw.saturating_sub(1));
    painter.with_clip_rect(top).rect_stroke(
        rect.shrink(1.0),
        inner,
        Stroke::new(1.0, layer_color((ink, CAPSULE_RIM * k))),
        StrokeKind::Inside,
    );
}

/// The colour and alpha of the capsule's edge: the theme's ink at `CAPSULE_EDGE_DARK` or `CAPSULE_EDGE_LIGHT`.
pub fn capsule_edge_layer(t: &Tokens) -> Layer {
    (
        glass_ink(t),
        if is_dark(t) {
            CAPSULE_EDGE_DARK
        } else {
            CAPSULE_EDGE_LIGHT
        },
    )
}
pub const CAPSULE_EDGE_DARK: f32 = 0.22;
pub const CAPSULE_EDGE_LIGHT: f32 = 0.16;
/// The alpha of the inner top rim of a capsule (the soft highlight), in the same ink.
pub const CAPSULE_RIM: f32 = 0.10;

/// The tint of a prominent capsule on the plain macOS Dark and Light themes: the accent at this fraction over the surface, solid.
pub const CAPSULE_SOLID_TINT: f32 = 0.16;

/// The look of a Large capsule on the macOS skin outside the glass pair (the plain Dark and Light themes): the same shapes with solid
/// surfaces. Secondary and Ghost sit on the raised fill with the control edge; Primary is that fill with the accent tinted into it
/// (`CAPSULE_SOLID_TINT`), its edge the accent at the same tint over the border, its label the text colour: never a flat accent slab.
pub fn capsule_solid_look(t: &Tokens, kind: Kind, state: State) -> Look {
    let base = control_fill(t);
    let ink = if is_dark(t) { [255; 3] } else { [0; 3] };
    let rest = match kind {
        Kind::Primary => lerp(base, t.accent, CAPSULE_SOLID_TINT),
        Kind::Ghost => t.panel_top,
        _ => base,
    };
    let fill = match state {
        State::Hover => Some(lerp(rest, ink, 0.06)),
        State::Pressed => Some(lerp(rest, [0; 3], 0.12)),
        State::Disabled => (kind != Kind::Ghost).then_some(base),
        _ => (kind != Kind::Ghost).then_some(rest),
    };
    let text = if state == State::Disabled {
        disabled_text(t, base)
    } else if kind == Kind::Danger {
        t.blocked
    } else {
        t.text
    };
    // A hairline, not the control border: the capsule is a soft solid, as the glass one is a soft glass.
    let edge = match kind {
        Kind::Primary => lerp(t.line, t.accent, 0.25),
        Kind::Ghost => t.panel_top,
        _ => t.line,
    };
    Look {
        fill,
        text,
        edge: (state != State::Disabled && fill.is_some()).then_some(edge),
    }
}

/// A button. Build with `new` (a text button, optionally with an icon glyph) or `icon_only` (a glyph and a required
/// accessible name), adjust, then `show`.
pub struct Button<'a> {
    kind: Kind,
    label: &'a str,
    icon: Option<&'a str>,
    glyph: Option<crate::icons::Icon>,
    badge: Option<Badge>,
    name: Option<&'a str>,
    enabled: bool,
    busy: bool,
    touch: bool,
    forced: Option<State>,
    salt: Option<egui::Id>,
    fixed_id: Option<egui::Id>,
    size: ControlSize,
    width: Option<f32>,
    link: bool,
}

impl<'a> Button<'a> {
    /// A text button. An empty label is a bug (a button a reader cannot name): it asserts in debug builds.
    pub fn new(kind: Kind, label: &'a str) -> Self {
        debug_assert!(
            !label.trim().is_empty(),
            "a button needs a label; for a glyph alone use Button::icon_only with an accessible name"
        );
        Button {
            kind,
            label,
            icon: None,
            glyph: None,
            badge: None,
            name: None,
            enabled: true,
            busy: false,
            touch: false,
            forced: None,
            salt: None,
            fixed_id: None,
            size: ControlSize::Regular,
            width: None,
            link: false,
        }
    }

    /// A button that is a glyph alone. `name` is what a screen reader says and is required: a blank one asserts in debug
    /// builds, and there is no constructor without it.
    pub fn icon_only(kind: Kind, glyph: &'a str, name: &'a str) -> Self {
        debug_assert!(
            !name.trim().is_empty(),
            "an icon-only button needs an accessible name"
        );
        Button {
            kind,
            label: "",
            icon: Some(glyph),
            glyph: None,
            badge: None,
            name: Some(name),
            enabled: true,
            busy: false,
            touch: false,
            forced: None,
            salt: None,
            fixed_id: None,
            size: ControlSize::Regular,
            width: None,
            link: false,
        }
    }

    /// A badge on a round icon button: a coloured dot or a count at its upper right (the reference's bell with its green dot).
    pub fn badge(mut self, badge: Badge) -> Self {
        self.badge = Some(badge);
        self
    }

    /// An icon of the icon font (`icons::Icon`) before the label, or alone in a button made with `icon_only("", name)`.
    pub fn glyph(mut self, glyph: crate::icons::Icon) -> Self {
        self.glyph = Some(glyph);
        self.icon.get_or_insert("");
        self
    }

    /// A button that is one icon of the icon font and a required accessible name: round at the Large size on the macOS skin.
    pub fn icon_only_glyph(kind: Kind, glyph: crate::icons::Icon, name: &'a str) -> Self {
        Button::icon_only(kind, "", name).glyph(glyph)
    }

    /// A glyph before the label.
    pub fn icon(mut self, glyph: &'a str) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Say a name other than the label.
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// The 44x44 touch size instead of the 24x24 minimum.
    pub fn touch(mut self, touch: bool) -> Self {
        self.touch = touch;
        self
    }

    /// Draw a fixed state whatever the pointer does (the kit board, screenshots).
    pub fn state(mut self, state: State) -> Self {
        self.forced = Some(state);
        self
    }

    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.salt = Some(egui::Id::new(salt));
        self
    }

    /// Use exactly `id` as the widget id (a focus trap names the controls it turns Tab round by id).
    pub fn fixed_id(mut self, id: egui::Id) -> Self {
        self.fixed_id = Some(id);
        self
    }

    /// The control size (`ControlSize`): Regular unless said. Only the macOS glass pair has a Large size; elsewhere it is Regular.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// The Large size: for the primary action of a footer, a panel, a sheet or a dialog.
    pub fn large(self) -> Self {
        self.size(ControlSize::Large)
    }

    /// A hyperlink: in the Windows Fluent pair a Subtle (Ghost) button reads as a link, its label in the accent (WinUI's HyperlinkButton,
    /// spec `g3-windows.md` 5.3 and 7.3). Every other pair, and every other kind, draws as without it.
    pub fn link(mut self) -> Self {
        self.link = true;
        self
    }

    /// Exactly this width (a full-width button of an alert), instead of the label's own.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The accessible name: the given name, else the label.
    pub fn accessible_name(&self) -> &str {
        self.name.unwrap_or(self.label)
    }

    /// The glass pair's fill: translucent layers (faded between states while movement is on), no stroke, and on a Primary button a
    /// 1 px white highlight along the top edge.
    #[allow(clippy::too_many_arguments)]
    fn paint_glass_fill(
        &self,
        ui: &Ui,
        t: &Tokens,
        rect: Rect,
        corner: CornerRadius,
        state: State,
        id: egui::Id,
        motion: Motion,
    ) {
        let ctx = ui.ctx();
        let level = match state {
            State::Hover => 1.0,
            State::Pressed => 2.0,
            _ => 0.0,
        };
        let fill: Layer = if state == State::Disabled {
            if self.kind == Kind::Ghost {
                ([0; 3], 0.0)
            } else {
                glass_secondary_layer(t)
            }
        } else {
            let v = if motion.plays() && self.forced.is_none() && state != State::Busy {
                let tween = if level == 2.0 {
                    Motion::press_80()
                } else {
                    Motion::hover_120()
                };
                crate::motion::animate(ctx, id.with("fade"), level, tween)
            } else {
                level
            };
            glass_fill_at(t, self.kind, v)
        };
        if fill.1 > 0.0 {
            ui.painter()
                .rect_filled(rect, corner, render_layer(fill, t.panel_top));
        }
        let kind = match self.kind {
            Kind::Primary => "button-primary",
            Kind::Secondary => "button-secondary",
            Kind::Ghost => "button-ghost",
            Kind::Danger => "button-danger",
        };
        record_control_r(ctx, kind, rect, f32::from(corner.nw));
        // The 1 px top highlight (spec 6.1) is on every button that has a fill and is not disabled: Primary, Secondary, Danger, and a
        // Ghost button while it has its hover fill.
        let capsule = is_large_glass(ctx, self.size);
        if state != State::Disabled && fill.1 > 0.0 && !capsule {
            paint_top_highlight(ui.painter(), rect, corner, over(fill, t.panel_top));
        }
        // The light edge belongs to the glass the button has: a Ghost capsule at rest has none (it sits in a cluster pill or on the bar).
        if capsule && fill.1 > 0.0 {
            paint_capsule_edge(ui.painter(), rect, corner, t, state);
        }
    }

    pub fn show(self, ui: &mut Ui, t: &Tokens, motion: Motion) -> Response {
        let font = capsule_font(ui.ctx(), self.size);
        let (enabled, busy) = match self.forced {
            Some(State::Disabled) => (false, false),
            Some(State::Busy) => (true, true),
            Some(_) => (true, false),
            None => (self.enabled, self.busy),
        };
        // Text colour is a function of the state, but the width must not change with it. The galleys are laid out with the
        // placeholder colour so the colour passed to `.galley()` at paint time is the one drawn (a real colour here wins over
        // it, and a disabled primary button then drew `on_accent` on the dark well, 1.03:1; found by tests/board.rs).
        let measure = Color32::PLACEHOLDER;
        let label = (!self.label.is_empty()).then(|| {
            ui.painter()
                .layout_no_wrap(self.label.to_string(), font.clone(), measure)
        });
        let icon_px = icon_size_in(ui.ctx());
        let icon_font = if self.label.is_empty() {
            font.clone()
        } else {
            FontId::proportional(icon_px)
        };
        let icon = match self.glyph {
            // An icon of the icon font: one em wide (`icons::EM`, at the text scale), centred on its slot.
            Some(g) => Some(ui.painter().layout_no_wrap(
                g.ch().to_string(),
                if self.label.is_empty() {
                    // Alone in a round button the icon's INK is 53 percent of the circle, whatever its box: a bell and a broom weigh alike.
                    FontId::new(
                        crate::icons::em_for_ink(
                            g,
                            drawn_h_for(ui.ctx(), self.size) * ROUND_INK_RATIO,
                        ),
                        crate::icons::family_in(ui.ctx()),
                    )
                } else {
                    crate::icons::font(ui.ctx(), crate::icons::EM_CAPSULE)
                },
                measure,
            )),
            None => self.icon.map(|g| {
                ui.painter()
                    .layout_no_wrap(g.to_string(), icon_font.clone(), measure)
            }),
        };
        let label_w = label.as_ref().map_or(0.0, |g| g.size().x);
        let icon_only = label.is_none();
        // An icon of the icon font beside a label is laid out by its ink: the padding each side and the gap between icon and label are
        // measured to the ink, so a plus (2.5 px of air each side in its advance box) and a "t" (under one) are padded alike.
        let glyph_ink = match (&icon, &label, self.glyph) {
            (Some(i), Some(l), Some(_)) => Some(GlyphInk::of(i, l)),
            _ => None,
        };
        // A text button with an icon holds a 14 px slot for it (the busy indicator takes the same slot), then a 6 px gap. A text
        // button with no icon has no slot at all: its label is centred with `BUTTON_PAD_X` each side. An icon-only button is a
        // fixed square.
        let glyph_w = if icon_only {
            icon.as_ref().map_or(0.0, |g| g.size().x)
        } else if self.glyph.is_some() {
            icon.as_ref().map_or(0.0, |g| g.size().x)
        } else if icon.is_some() {
            icon_px
        } else {
            0.0
        };
        let inner = glyph_w
            + if glyph_w > 0.0 && label_w > 0.0 {
                icon_gap_in(ui.ctx())
            } else {
                0.0
            }
            + label_w;
        let min = hit_size(self.touch);
        let h = control_h_for(ui.ctx(), self.size).max(min.y);
        let w = if let Some(w) = self.width {
            w
        } else if icon_only && self.glyph.is_some() {
            // A round icon button: as wide as it is tall.
            h
        } else if icon_only {
            h.max(inner + BUTTON_PAD_X)
        } else {
            let natural = if let Some(gi) = glyph_ink {
                glyph_button_width(ui.ctx(), gi.extent, self.size).max(min.x)
            } else {
                text_button_width_for(ui.ctx(), label_w, icon.is_some(), self.size).max(min.x)
            };
            // A skin with a larger body font can make a long label's button wider than the room it is in: it gives up padding (4 px
            // each side at the least) rather than push its container wider.
            let room = ui.available_width();
            if room.is_finite() && natural > room && room >= inner + 2.0 * BUTTON_PAD_MIN {
                room
            } else {
                natural
            }
        };
        // A Large capsule is sized and placed on whole device pixels, so its rim and its ink never straddle a pixel (the hit rect and the
        // drawn shape are then the same rect, and the dump's numbers are the picture's).
        let capsule_px = is_large_glass(ui.ctx(), self.size);
        let (w, h) = if capsule_px {
            (
                crate::icons::snap(ui.ctx(), w),
                crate::icons::snap(ui.ctx(), h),
            )
        } else {
            (w, h)
        };
        let (id, rect) = ui.allocate_space(Vec2::new(w, h));
        let rect = if capsule_px {
            Rect::from_min_size(
                Pos2::new(
                    crate::icons::snap(ui.ctx(), rect.min.x),
                    crate::icons::snap(ui.ctx(), rect.min.y),
                ),
                rect.size(),
            )
        } else {
            rect
        };
        let id = self.salt.map_or(id, |s| ui.make_persistent_id(s));
        let id = self.fixed_id.unwrap_or(id);
        let sense = if !enabled {
            Sense::hover()
        } else if busy {
            Sense::focusable_noninteractive()
        } else {
            Sense::click()
        };
        let resp = ui.interact(rect, id, sense);
        // The hit rect stays the slot (24 px at the least); the shape is drawn at the skin's control height, centred in it.
        let rect = {
            let shape = drawn_rect_for(ui.ctx(), rect, self.size);
            if icon_only {
                let d = (rect.height() - shape.height()) / 2.0;
                shape.shrink2(Vec2::new(d, 0.0))
            } else {
                shape
            }
        };
        log_drawn(ui.ctx(), resp.rect, rect);
        let r = resolve(&resp, enabled, busy, self.forced);
        let capsule_plain = is_large_glass(ui.ctx(), self.size) && !t.macos_glass;
        let mut lk = if capsule_plain {
            capsule_solid_look(t, self.kind, r.state)
        } else {
            look_in(ui.ctx(), t, self.kind, r.state)
        };
        if motion.plays() && self.forced.is_none() {
            lk.fill = if capsule_plain {
                // The plain capsule fades between its own solid fills, not the flat look's.
                faded_between(
                    ui.ctx(),
                    id,
                    r.state,
                    [State::Rest, State::Hover, State::Pressed]
                        .map(|st| capsule_solid_look(t, self.kind, st).fill),
                    lk.fill,
                )
            } else {
                faded_fill(ui.ctx(), t, self.kind, r.state, id, lk.fill)
            };
        }
        let corner = button_radius_for(ui.ctx(), rect.height(), self.size);
        let glass = t.macos_glass;
        if ui.is_rect_visible(rect) {
            if glass {
                self.paint_glass_fill(ui, t, rect, corner, r.state, id, motion);
            } else {
                if let Some(f) = lk.fill {
                    ui.painter().rect_filled(rect, corner, rgb(f));
                }
                if t.gnome_flat {
                    // The GNOME flat pair: a flat fill and never a stroke (spec 6.1).
                    let kind = match self.kind {
                        Kind::Primary => "button-primary",
                        Kind::Secondary => "button-secondary",
                        Kind::Ghost => "button-ghost",
                        Kind::Danger => "button-danger",
                    };
                    record_control_r(ui.ctx(), kind, rect, f32::from(corner.nw));
                } else if t.windows_fluent {
                    // The Windows Fluent pair: a standard button keeps its hairline (and, light, the darker bottom edge); Accent and
                    // Subtle have none (spec 6.2).
                    let name = match self.kind {
                        Kind::Primary => "button-primary",
                        Kind::Secondary => "button-secondary",
                        Kind::Ghost => "button-ghost",
                        Kind::Danger => "button-danger",
                    };
                    if let Some(e) = lk.edge {
                        paint_windows_edge(ui.painter(), rect, corner, t, e, true);
                    }
                    record_control_r(ui.ctx(), name, rect, f32::from(corner.nw));
                } else {
                    if let Some(e) = lk.edge {
                        ui.painter().rect_stroke(
                            rect,
                            corner,
                            Stroke::new(1.0, rgb(e)),
                            StrokeKind::Inside,
                        );
                    }
                    if t.kde_flat {
                        // The KDE pair: a 1 px frame at rest on a Default, Primary and Destructive button, on a Flat one only while
                        // hovered or pressed (spec 6.1).
                        let name = match self.kind {
                            Kind::Primary => "button-primary",
                            Kind::Secondary => "button-secondary",
                            Kind::Ghost => "button-ghost",
                            Kind::Danger => "button-danger",
                        };
                        record_control_r(ui.ctx(), name, rect, f32::from(corner.nw));
                    }
                }
            }
            // Disabled content of the glass pair is the text colour at reduced alpha, not a mixed solid colour.
            let col = if glass && r.state == State::Disabled {
                let c = t.text;
                Color32::from_rgba_unmultiplied(
                    c[0],
                    c[1],
                    c[2],
                    (glass_disabled_alpha(t) * 255.0).round() as u8,
                )
            } else if self.link
                && t.windows_fluent
                && self.kind == Kind::Ghost
                && r.state != State::Disabled
            {
                // A link states itself in the accent (1.6); the accent holds 4.5:1 on the layer, the base and the hover fill.
                rgb(t.accent)
            } else {
                rgb(lk.text)
            };
            let mut x = rect.center().x - inner / 2.0;
            let cy = rect.center().y;
            let snap = |v: f32| crate::icons::snap(ui.ctx(), v);
            let radius_busy = if icon_only {
                BUSY_RADIUS_ICON
            } else {
                BUSY_RADIUS
            };
            if busy && glyph_w == 0.0 && !icon_only {
                // No icon slot to give up: the indicator stands where the label is, so the width and the label's place hold.
                paint_busy(ui, rect.center(), lk.text, motion, radius_busy);
            } else {
                if busy {
                    paint_busy(
                        ui,
                        Pos2::new(x + glyph_w / 2.0, cy),
                        lk.text,
                        motion,
                        radius_busy,
                    );
                } else if let (Some(g), Some(gi)) = (icon.clone(), glyph_ink) {
                    // The ink of icon and label, centred as one block, each galley's ink at its place.
                    let left = rect.center().x - gi.extent / 2.0;
                    // Vertically the icon's INK is centred on the capsule (not its advance row).
                    let ink = crate::icons::ink_rect(&g);
                    let dy = if ink.is_positive() {
                        ink.center().y
                    } else {
                        g.size().y / 2.0
                    };
                    ui.painter()
                        .galley(Pos2::new(snap(left - gi.icon_lb), snap(cy - dy)), g, col);
                } else if let Some(g) = icon {
                    let ink = crate::icons::ink_rect(&g);
                    let (dx, dy) = if self.glyph.is_some() && ink.is_positive() {
                        (ink.center().x, ink.center().y)
                    } else {
                        (g.size().x / 2.0, g.size().y / 2.0)
                    };
                    let cx = if self.glyph.is_some() {
                        rect.center().x
                    } else {
                        x + glyph_w / 2.0
                    };
                    ui.painter()
                        .galley(Pos2::new(snap(cx - dx), snap(cy - dy)), g, col);
                }
                x += glyph_w
                    + if glyph_w > 0.0 && label_w > 0.0 {
                        icon_gap_in(ui.ctx())
                    } else {
                        0.0
                    };
                if let Some(l) = label {
                    let lx = match glyph_ink {
                        Some(gi) => {
                            rect.center().x - gi.extent / 2.0 + gi.icon_w + INK_GAP - gi.label_lb
                        }
                        None => x,
                    };
                    ui.painter()
                        .galley(Pos2::new(snap(lx), snap(cy - l.size().y / 2.0)), l, col);
                }
            }
            if let Some(b) = self.badge {
                paint_badge(ui, rect, b, t);
            }
            if r.ring {
                if t.kde_flat && self.kind == Kind::Primary {
                    paint_ring_ink(ui, rect, t, corner, t.on_accent);
                } else {
                    paint_ring(ui, rect, t, corner);
                }
            }
        }
        publish(
            ui,
            &resp,
            accesskit::Role::Button,
            self.accessible_name(),
            enabled,
            busy,
            |_| {},
        );
        resp
    }
}
