//! A scroll area wrapper: wheel, keyboard scrolling, a draggable scrollbar, inertia that is off under `reduced_motion`,
//! and a hook that keeps a selected row in view (task K2). The offset math is pure so it is tested without a window.

use crate::egui;

/// Pure vertical scroll model: an offset into `content` seen through a `viewport`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollModel {
    pub offset: f32,
    pub viewport: f32,
    pub content: f32,
}

impl ScrollModel {
    pub fn new(viewport: f32, content: f32) -> Self {
        let mut m = Self {
            offset: 0.0,
            viewport,
            content,
        };
        m.clamp();
        m
    }

    pub fn max_offset(&self) -> f32 {
        (self.content - self.viewport).max(0.0)
    }

    pub fn clamp(&mut self) {
        self.offset = if self.offset.is_finite() {
            self.offset.clamp(0.0, self.max_offset())
        } else {
            0.0
        };
    }

    /// Resize the viewport or the content and keep the offset legal.
    pub fn resize(&mut self, viewport: f32, content: f32) {
        self.viewport = viewport;
        self.content = content;
        self.clamp();
    }

    pub fn scroll_by(&mut self, dy: f32) {
        self.offset += dy;
        self.clamp();
    }

    /// Scroll the least amount that brings `[top, bottom)` fully into view. Returns true when the offset moved.
    pub fn ensure_visible(&mut self, top: f32, bottom: f32) -> bool {
        let before = self.offset;
        if bottom - top >= self.viewport || top < self.offset {
            self.offset = top;
        } else if bottom > self.offset + self.viewport {
            self.offset = bottom - self.viewport;
        }
        self.clamp();
        (self.offset - before).abs() > f32::EPSILON
    }

    /// Scrollbar thumb as (top, length) in track coordinates of length `track`. None when everything fits.
    pub fn thumb(&self, track: f32, min_len: f32) -> Option<(f32, f32)> {
        if self.content <= self.viewport || self.content <= 0.0 {
            return None;
        }
        let len = (track * self.viewport / self.content).clamp(min_len.min(track), track);
        let free = track - len;
        let top = if self.max_offset() > 0.0 {
            free * self.offset / self.max_offset()
        } else {
            0.0
        };
        Some((top, len))
    }

    /// Offset for a thumb whose top edge is dragged to `thumb_top` on a track of length `track`.
    pub fn offset_for_thumb(&self, thumb_top: f32, track: f32, min_len: f32) -> f32 {
        let Some((_, len)) = self.thumb(track, min_len) else {
            return 0.0;
        };
        let free = (track - len).max(f32::EPSILON);
        (thumb_top / free).clamp(0.0, 1.0) * self.max_offset()
    }
}

/// Keyboard scroll step for a key, in points. `None` for keys that do not scroll.
pub fn key_delta(model: &ScrollModel, key: egui::Key, line: f32) -> Option<f32> {
    Some(match key {
        egui::Key::ArrowDown => line,
        egui::Key::ArrowUp => -line,
        egui::Key::PageDown => model.viewport - line,
        egui::Key::PageUp => -(model.viewport - line),
        egui::Key::Home => -model.offset,
        egui::Key::End => model.max_offset() - model.offset,
        _ => return None,
    })
}

/// Persistent state of one scroll area.
#[derive(Clone, Debug, Default)]
pub struct ScrollState {
    pub model: ScrollModel,
    /// Points per second left over from the last wheel flick. Always 0 under reduced motion.
    pub velocity: f32,
    /// Row span to bring into view on the next frame.
    pub want_visible: Option<(f32, f32)>,
    pub(crate) drag_grab: Option<f32>,
}

impl ScrollState {
    pub fn reveal(&mut self, top: f32, bottom: f32) {
        self.want_visible = Some((top, bottom));
    }

    /// Apply a wheel delta (points, positive scrolls down). Inertia only accumulates when motion is allowed.
    pub fn wheel(&mut self, dy: f32, reduced_motion: bool) {
        self.model.scroll_by(dy);
        self.velocity = if reduced_motion { 0.0 } else { dy * 2.0 };
    }

    /// Advance inertia by `dt` seconds. Returns true while it still moves.
    pub fn step_inertia(&mut self, dt: f32, reduced_motion: bool) -> bool {
        if reduced_motion {
            self.velocity = 0.0;
            return false;
        }
        if self.velocity.abs() < 1.0 {
            self.velocity = 0.0;
            return false;
        }
        let before = self.model.offset;
        self.model.scroll_by(self.velocity * dt);
        self.velocity *= (-6.0 * dt).exp();
        if (self.model.offset - before).abs() < f32::EPSILON {
            self.velocity = 0.0;
        }
        self.velocity != 0.0
    }
}

pub const SCROLLBAR_W: f32 = 10.0;
pub const MIN_THUMB: f32 = 24.0;

/// Is the pointer over `rect` of this `ui`, with nothing interactive on a layer above it? egui's `Ui::rect_contains_pointer`
/// asks for the topmost layer that is `interactable` and wants it to be this `ui`'s own layer. The dialogs here (the Settings
/// sheet, its scrim) are `Area`s that are not `interactable` (they take no drag or raise), so the layer under the pointer is the
/// page below them, the test said "no" and the wheel never reached the dialog. A layer at or below this one does not cover it.
pub fn pointer_over(ui: &egui::Ui, rect: egui::Rect) -> bool {
    let ctx = ui.ctx();
    let layer = ui.layer_id();
    let rect = ui.clip_rect().intersect(rect);
    let rect = ctx
        .layer_transform_to_global(layer)
        .map_or(rect, |t| t * rect);
    if !rect.is_positive() {
        return false;
    }
    let Some(p) = ctx.input(|i| i.pointer.interact_pos()) else {
        return false;
    };
    if !rect.contains(p) {
        return false;
    }
    match ctx.layer_id_at(p) {
        None => true,
        Some(top) if top == layer => true,
        Some(top) => ctx.memory(|m| {
            let order: Vec<egui::LayerId> = m.layer_ids().collect();
            let at = |l: egui::LayerId| order.iter().position(|o| *o == l);
            matches!((at(top), at(layer)), (Some(t), Some(m)) if t < m)
        }),
    }
}

/// Wheel, inertia and the draggable scrollbar of a viewport `rect`, shared by `scroll_area` and the virtual list. Updates
/// `state.model` and paints the thumb. Keyboard scrolling is left to the caller (it knows what holds focus).
/// Under `reduced_motion` the raw wheel delta is applied at once and no inertia is kept.
pub fn wheel_and_bar(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    state: &mut ScrollState,
    reduced_motion: bool,
    thumb_color: egui::Color32,
) {
    let (wheel, dt) = ui.input(|i| {
        let d = if reduced_motion {
            i.raw_scroll_delta.y
        } else {
            i.smooth_scroll_delta.y
        };
        (-d, i.stable_dt)
    });
    if wheel != 0.0 && pointer_over(ui, rect) {
        state.wheel(wheel, reduced_motion);
    } else if state.step_inertia(dt, reduced_motion) {
        ui.ctx().request_repaint();
    }

    // Scrollbar: drag the thumb, or click the track to jump.
    let gnome_bar = crate::theme::is_gnome_flat(ui.ctx());
    let fluent_bar = crate::theme::is_windows_fluent(ui.ctx());
    let kde_bar = crate::theme::is_kde_flat(ui.ctx());
    let track = egui::Rect::from_min_max(
        egui::pos2(
            rect.right()
                - if gnome_bar {
                    gnome::GUTTER
                } else if fluent_bar {
                    crate::fluent_motion::bar::GUTTER
                } else if kde_bar {
                    kde::GUTTER
                } else {
                    SCROLLBAR_W
                },
            rect.top(),
        ),
        rect.right_bottom(),
    );
    let glass_bar = crate::theme::is_macos_glass(ui.ctx());
    let min_len = if glass_bar { glass::MIN_LEN } else { MIN_THUMB };
    let Some((top, len)) = state.model.thumb(track.height(), min_len) else {
        return;
    };
    let offset_before = state.model.offset;
    let bar = ui.interact(
        track,
        id.with("bar"),
        egui::Sense::CLICK | egui::Sense::DRAG,
    );
    if let Some(p) = bar.interact_pointer_pos() {
        if bar.drag_started() || bar.clicked() {
            let thumb_top = track.top() + top;
            let on_thumb = p.y >= thumb_top && p.y <= thumb_top + len;
            state.drag_grab = Some(if on_thumb { p.y - thumb_top } else { len / 2.0 });
        }
        if let Some(grab) = state.drag_grab {
            state.model.offset =
                state
                    .model
                    .offset_for_thumb(p.y - track.top() - grab, track.height(), min_len);
            state.model.clamp();
        }
    }
    if !bar.dragged() && !bar.is_pointer_button_down_on() {
        state.drag_grab = None;
    }
    let (top, len) = state
        .model
        .thumb(track.height(), min_len)
        .unwrap_or((top, len));
    if glass_bar {
        let moved = wheel != 0.0
            || state.velocity != 0.0
            || (state.model.offset - offset_before).abs() > f32::EPSILON;
        glass::paint(ui, id, track, top, len, &bar, state.model.offset, moved);
        return;
    }
    if gnome_bar {
        let g = ui.visuals().panel_fill;
        gnome::paint(ui, id, track, top, len, &bar, [g.r(), g.g(), g.b()]);
        return;
    }
    if kde_bar {
        let g = ui.visuals().panel_fill;
        kde::paint(ui, id, track, top, len, &bar, [g.r(), g.g(), g.b()]);
        return;
    }
    if fluent_bar {
        // The Windows Fluent pair (spec 2.5): the same thin overlay thumb the sidebar draws, 2 px widening to 6 after 400 ms.
        let _ = crate::fluent_motion::bar::paint(
            ui,
            id,
            track,
            top,
            len,
            &bar,
            thumb_color.gamma_multiply(crate::fluent_motion::bar::THUMB_ALPHA),
        );
        return;
    }
    let thumb = egui::Rect::from_min_size(
        egui::pos2(track.left() + 2.0, track.top() + top),
        egui::vec2(SCROLLBAR_W - 4.0, len),
    );
    ui.painter().rect_filled(thumb, 3.0, thumb_color);
}

/// The overlay scroll bar of the macOS skin in a Liquid Glass theme (G1 round 5): no track at rest, a thin round thumb that shows
/// while the person scrolls or points at the bar and fades out after, and widens with a faint track under the pointer. The numbers
/// are public so every scroll surface of the pair (the kit's, the sidebar's own) draws the same bar. The kit still reserves
/// `SCROLLBAR_W` at the right edge of the area (so no page layout moves); the thumb is painted inside that reservation and, widened,
/// over the content.
pub mod glass {
    use super::{SCROLLBAR_W, egui};

    const _: () = assert!(SCROLLBAR_W >= THUMB_W + INSET);

    use crate::button::{Layer, record_control, render_layer};
    use crate::motion::{self, Ease, Tween};

    /// Thumb width at rest and under the pointer, in points.
    pub const THUMB_W: f32 = 7.0;
    pub const THUMB_W_HOVER: f32 = 11.0;
    /// The gap between the thumb's outer edge and the scroll area's edge.
    pub const INSET: f32 = 2.0;
    /// The shortest thumb.
    pub const MIN_LEN: f32 = 28.0;
    /// Thumb opacity: black on a light surface, white on a dark one, as a spec (gamma) blend; `thumb_color` solves it for the renderer.
    pub const THUMB_ALPHA: f32 = 0.35;
    /// The faint track under a hovered thumb: black 0.06 on light, white 0.08 on dark. Radius 5.5, the full height of the area.
    pub const TRACK_ALPHA_LIGHT: f32 = 0.06;
    pub const TRACK_ALPHA_DARK: f32 = 0.08;
    pub const TRACK_RADIUS: f32 = 5.5;
    /// Fade in over 120 ms; fade out over 250 ms once 700 ms have passed since the last scroll or hover.
    pub const FADE_IN_SECS: f32 = 0.12;
    pub const HOLD_SECS: f32 = 0.7;
    pub const FADE_OUT_SECS: f32 = 0.25;
    /// The widening of the thumb and the coming of the track: 120 ms.
    pub const WIDEN_SECS: f32 = 0.12;
    /// The surfaces the thumb colour is solved over: the content pane (spec 1.3).
    pub const PANE_DARK: [u8; 3] = [0x23, 0x24, 0x28];
    pub const PANE_LIGHT: [u8; 3] = [0xff, 0xff, 0xff];
    /// The environment variable a capture reads: `rest` (no bar, as the app is before the person scrolls), `visible` (every bar shown
    /// at rest width) or `hover` (shown widened with the track). Unset it is `visible`, so a capture of a page shows its bars, as
    /// every capture did before the bars faded. Read in a capture only; a live window follows the person's scrolling.
    pub const FORCE_ENV: &str = "BEVY_UI_SCROLLBARS";

    /// What a capture was asked to show.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Force {
        Rest,
        Visible,
        Hover,
    }

    /// Parse the `FORCE_ENV` value: `rest`, `hover`, and `visible` for that and anything else.
    pub fn parse_force(v: Option<&str>) -> Force {
        match v {
            Some("rest") => Force::Rest,
            Some("hover") => Force::Hover,
            _ => Force::Visible,
        }
    }

    fn force_id() -> egui::Id {
        egui::Id::new("bevy_ui_kit::scroll::glass::force")
    }

    /// Ask this context to show its bars (`Force`) whatever `FORCE_ENV` says; the unit tests and the rig's own window use it.
    pub fn set_force(ctx: &egui::Context, force: Force) {
        ctx.data_mut(|d| d.insert_temp(force_id(), force));
    }

    fn force_for(ctx: &egui::Context) -> Force {
        ctx.data(|d| d.get_temp::<Force>(force_id()))
            .unwrap_or_else(force_now)
    }

    fn force_now() -> Force {
        static FORCE: std::sync::OnceLock<Force> = std::sync::OnceLock::new();
        *FORCE.get_or_init(|| parse_force(std::env::var(FORCE_ENV).ok().as_deref()))
    }

    /// The visibility of one bar: `opacity` 0..=1 and the seconds since it was last active.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Fade {
        pub opacity: f32,
        pub idle: f32,
    }

    impl Default for Fade {
        /// Hidden and settled: a scroll area that has just come up does not flash its bar.
        fn default() -> Self {
            Self {
                opacity: 0.0,
                idle: HOLD_SECS + 10.0,
            }
        }
    }

    impl Fade {
        /// Advance by `dt` seconds. `active` is true while the person scrolls or points at the bar. With `instant` (a capture,
        /// reduced motion) the opacity is its end value at once: 1 while active or inside the hold, else 0.
        pub fn step(&mut self, dt: f32, active: bool, instant: bool) {
            let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
            if active {
                self.idle = 0.0;
            } else {
                self.idle += dt;
            }
            let shown = active || self.idle <= HOLD_SECS;
            if instant {
                self.opacity = if shown { 1.0 } else { 0.0 };
            } else if shown {
                self.opacity = (self.opacity + dt / FADE_IN_SECS).min(1.0);
            } else {
                // The fade out starts when the hold ends, not at the end of the frame that crossed it.
                let into = (self.idle - HOLD_SECS).min(dt);
                self.opacity = (self.opacity - into / FADE_OUT_SECS).max(0.0);
            }
        }

        /// Seconds until something changes with no further input (the hold ends), `None` while it is settled.
        pub fn next_change(&self, active: bool) -> Option<f32> {
            if active || self.opacity <= 0.0 {
                None
            } else if self.idle < HOLD_SECS {
                Some(HOLD_SECS - self.idle)
            } else {
                Some(0.0)
            }
        }
    }

    /// The thumb for a track column `track` (the kit's reservation) and the thumb's `top` and `len` in it, `width` wide.
    pub fn thumb_rect(track: egui::Rect, top: f32, len: f32, width: f32) -> egui::Rect {
        let right = track.right() - INSET;
        egui::Rect::from_min_max(
            egui::pos2(right - width, track.top() + top),
            egui::pos2(right, track.top() + top + len),
        )
    }

    /// The faint track of a hovered bar: `THUMB_W_HOVER` wide, the full height of the area.
    pub fn track_rect(track: egui::Rect) -> egui::Rect {
        let right = track.right() - INSET;
        egui::Rect::from_min_max(
            egui::pos2(right - THUMB_W_HOVER, track.top()),
            egui::pos2(right, track.bottom()),
        )
    }

    /// The layer of the thumb for a dark or a light surface.
    pub fn thumb_layer(dark: bool) -> Layer {
        if dark {
            ([255; 3], THUMB_ALPHA)
        } else {
            ([0; 3], THUMB_ALPHA)
        }
    }

    /// The layer of the faint track.
    pub fn track_layer(dark: bool) -> Layer {
        if dark {
            ([255; 3], TRACK_ALPHA_DARK)
        } else {
            ([0; 3], TRACK_ALPHA_LIGHT)
        }
    }

    /// The colour to paint `layer` with so the renderer shows the spec blend over the pane (`button::render_layer`).
    pub fn paint_color(layer: Layer, dark: bool) -> egui::Color32 {
        render_layer(layer, if dark { PANE_DARK } else { PANE_LIGHT })
    }

    /// Draw the bar of one scroll area: advance its fade, then paint the track and the thumb. `moved` is true when the area scrolled
    /// this frame (wheel, inertia, keys, drag). `bar` is the interaction of the kit's track column.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        ui: &mut egui::Ui,
        id: egui::Id,
        track: egui::Rect,
        top: f32,
        len: f32,
        bar: &egui::Response,
        offset: f32,
        moved: bool,
    ) {
        let ctx = ui.ctx().clone();
        let capture = motion::is_capture(&ctx);
        let force = if capture {
            force_for(&ctx)
        } else {
            Force::Rest
        };
        let dark = ui.visuals().dark_mode;
        let thumb_now = thumb_rect(track, top, len, THUMB_W);
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let over_bar = bar.hovered() || bar.dragged();
        let over_thumb = bar.dragged()
            || (over_bar
                && pointer.is_some_and(|p| p.y >= thumb_now.top() && p.y <= thumb_now.bottom()));
        let state_id = id.with("glass-bar");
        let (mut fade, last_offset, last_t) = ctx
            .data(|d| d.get_temp::<(Fade, f32, f64)>(state_id))
            .unwrap_or((Fade::default(), offset, f64::NAN));
        let now = ctx.input(|i| i.time);
        let dt = if last_t.is_nan() {
            0.0
        } else {
            (now - last_t).clamp(0.0, 0.25) as f32
        };
        let active = moved || (offset - last_offset).abs() > 0.01 || over_bar;
        if capture {
            // A capture is a still: the bar is what `FORCE_ENV` says, never a hold or a fade that has no clock.
            let rest = force == Force::Rest;
            fade.idle = if rest { HOLD_SECS + 1.0 } else { 0.0 };
            fade.opacity = if rest { 0.0 } else { 1.0 };
        } else {
            fade.step(dt, active, motion::is_off(&ctx));
        }
        ctx.data_mut(|d| d.insert_temp(state_id, (fade, offset, now)));
        let widen = Tween {
            secs: WIDEN_SECS,
            ease: Ease::OutCubic,
        };
        let want_wide = over_thumb || force == Force::Hover;
        let k = motion::animate(
            &ctx,
            id.with("glass-bar-wide"),
            if want_wide { 1.0 } else { 0.0 },
            widen,
        );
        if let Some(s) = fade.next_change(active) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f32(s.max(0.0) + 0.01));
        } else if fade.opacity > 0.0 && fade.opacity < 1.0 {
            ctx.request_repaint();
        }
        // The column the bar lives in, noted at rest too, so a capture can check that nothing is painted there.
        record_control(&ctx, "scrollbar-column", track);
        if fade.opacity <= 0.0 {
            return;
        }
        let a = fade.opacity;
        if k > 0.0 {
            let tr = track_rect(track);
            ui.painter().rect_filled(
                tr,
                TRACK_RADIUS,
                paint_color(track_layer(dark), dark).gamma_multiply(a * k),
            );
            record_control(&ctx, "scrollbar-track", tr);
        }
        let w = THUMB_W + (THUMB_W_HOVER - THUMB_W) * k;
        let thumb = thumb_rect(track, top, len, w);
        ui.painter().rect_filled(
            thumb,
            w / 2.0,
            paint_color(thumb_layer(dark), dark).gamma_multiply(a),
        );
        record_control(&ctx, "scrollbar-thumb", thumb);
    }
}

/// The overlay scroll bar of the GNOME skin in the Dark and Light themes (G2 unit U7, spec `g2-gnome.md` 6.5): a gutter 8 px wide at the
/// right edge, no track, a fully round thumb 3 px wide at rest and 6 px wide under the pointer (200 ms), the foreground at 0.5 (white
/// on a dark ground, black on a light one). The thumb keeps its right edge `INSET` from the area's edge, so it grows leftward and
/// the widest thumb fills the gutter exactly. It is always shown (a list longer than its box is never left looking cut off).
pub mod gnome {
    use super::egui;
    use crate::button::{Layer, record_control, render_layer};
    use crate::motion::{self, Ease, Tween};

    /// The reservation at the right edge of the area, in points.
    pub const GUTTER: f32 = 8.0;
    /// Thumb width at rest and under the pointer.
    pub const THUMB_W: f32 = 3.0;
    pub const THUMB_W_HOVER: f32 = 6.0;
    /// The gap between the thumb's right edge and the area's edge.
    pub const INSET: f32 = 2.0;
    /// The shortest thumb.
    pub const MIN_LEN: f32 = 28.0;
    /// Thumb opacity: the foreground colour at this alpha.
    pub const THUMB_ALPHA: f32 = 0.5;
    /// The thickening takes 200 ms (spec 8.1).
    pub const WIDEN_SECS: f32 = 0.2;

    const _: () = assert!(GUTTER >= THUMB_W_HOVER + INSET);

    /// The thumb for a gutter `track`, `top` and `len` in it, `width` wide.
    pub fn thumb_rect(track: egui::Rect, top: f32, len: f32, width: f32) -> egui::Rect {
        let right = track.right() - INSET;
        egui::Rect::from_min_max(
            egui::pos2(right - width, track.top() + top),
            egui::pos2(right, track.top() + top + len),
        )
    }

    /// The layer of the thumb: white on a dark ground, black on a light one.
    pub fn thumb_layer(dark: bool) -> Layer {
        ([if dark { 255 } else { 0 }; 3], THUMB_ALPHA)
    }

    /// The solid colour of the thumb over `ground` (the spec blend, solved for the renderer).
    pub fn thumb_color(dark: bool, ground: [u8; 3]) -> egui::Color32 {
        render_layer(thumb_layer(dark), ground)
    }

    /// Paint the bar of one area over `ground`: the thumb at `top` and `len` in `track` (the gutter), widening under the pointer.
    /// `bar` is the interaction of the gutter. A capture shows the widened thumb when `BEVY_UI_SCROLLBARS` is `hover`.
    pub fn paint(
        ui: &mut egui::Ui,
        id: egui::Id,
        track: egui::Rect,
        top: f32,
        len: f32,
        bar: &egui::Response,
        ground: [u8; 3],
    ) {
        let ctx = ui.ctx().clone();
        let force_hover = motion::is_capture(&ctx)
            && super::glass::parse_force(std::env::var(super::glass::FORCE_ENV).ok().as_deref())
                == super::glass::Force::Hover;
        let want_wide = bar.hovered() || bar.dragged() || force_hover;
        let k = motion::animate(
            &ctx,
            id.with("gnome-bar-wide"),
            if want_wide { 1.0 } else { 0.0 },
            Tween {
                secs: WIDEN_SECS,
                ease: Ease::OutCubic,
            },
        );
        let w = THUMB_W + (THUMB_W_HOVER - THUMB_W) * k;
        let thumb = thumb_rect(track, top, len, w);
        let dark = ui.visuals().dark_mode;
        ui.painter()
            .rect_filled(thumb, w / 2.0, thumb_color(dark, ground));
        record_control(&ctx, "scrollbar-column", track);
        record_control(&ctx, "scrollbar-thumb", thumb);
    }
}

/// The overlay scroll bar of the KDE skin in the Dark and Light themes (G4 unit U7, spec `g4-kde.md` 6.5): a gutter 10 px wide at the
/// right edge, no track, a rectangular thumb with radius 3, 6 px wide (the skin's `scrollbar_rest_width`), the foreground at 0.45 at
/// rest and 0.65 under the pointer (150 ms), white on a dark ground and black on a light one. The thumb keeps its right edge `INSET`
/// from the area's edge. It is always shown.
pub mod kde {
    use super::egui;
    use crate::button::{Layer, record_control, render_layer};
    use crate::motion::{self, Ease, Tween};

    /// The reservation at the right edge of the area, in points.
    pub const GUTTER: f32 = 10.0;
    /// The thumb's width (the same at rest and under the pointer; only its opacity changes).
    pub const THUMB_W: f32 = 6.0;
    /// The thumb's corner radius.
    pub const RADIUS: f32 = 3.0;
    /// The gap between the thumb's right edge and the area's edge.
    pub const INSET: f32 = 2.0;
    /// The shortest thumb.
    pub const MIN_LEN: f32 = 28.0;
    /// Thumb opacity at rest and under the pointer.
    pub const ALPHA_REST: f32 = 0.45;
    pub const ALPHA_HOVER: f32 = 0.65;
    /// The change takes 150 ms (spec 8.1).
    pub const FADE_SECS: f32 = 0.15;

    const _: () = assert!(GUTTER >= THUMB_W + INSET);

    /// The thumb for a gutter `track`, `top` and `len` in it.
    pub fn thumb_rect(track: egui::Rect, top: f32, len: f32) -> egui::Rect {
        let right = track.right() - INSET;
        egui::Rect::from_min_max(
            egui::pos2(right - THUMB_W, track.top() + top),
            egui::pos2(right, track.top() + top + len),
        )
    }

    /// The layer of the thumb at `alpha`: white on a dark ground, black on a light one.
    pub fn thumb_layer(dark: bool, alpha: f32) -> Layer {
        ([if dark { 255 } else { 0 }; 3], alpha)
    }

    /// The solid colour of the thumb at `alpha` over `ground`.
    pub fn thumb_color(dark: bool, alpha: f32, ground: [u8; 3]) -> egui::Color32 {
        render_layer(thumb_layer(dark, alpha), ground)
    }

    /// Paint the bar of one area over `ground`: the thumb at `top` and `len` in `track` (the gutter), darker under the pointer.
    /// `bar` is the interaction of the gutter. A capture shows the hover opacity when `BEVY_UI_SCROLLBARS` is `hover`.
    /// Returns the thumb's rect.
    pub fn paint(
        ui: &mut egui::Ui,
        id: egui::Id,
        track: egui::Rect,
        top: f32,
        len: f32,
        bar: &egui::Response,
        ground: [u8; 3],
    ) -> egui::Rect {
        let ctx = ui.ctx().clone();
        let force_hover = motion::is_capture(&ctx)
            && super::glass::parse_force(std::env::var(super::glass::FORCE_ENV).ok().as_deref())
                == super::glass::Force::Hover;
        let want = bar.hovered() || bar.dragged() || force_hover;
        let k = motion::animate(
            &ctx,
            id.with("kde-bar-hover"),
            if want { 1.0 } else { 0.0 },
            Tween {
                secs: FADE_SECS,
                ease: Ease::OutCubic,
            },
        );
        let alpha = ALPHA_REST + (ALPHA_HOVER - ALPHA_REST) * k;
        let thumb = thumb_rect(track, top, len);
        let dark = ui.visuals().dark_mode;
        ui.painter()
            .rect_filled(thumb, RADIUS, thumb_color(dark, alpha, ground));
        record_control(&ctx, "scrollbar-column", track);
        record_control(&ctx, "scrollbar-thumb", thumb);
        thumb
    }
}

/// Show `content` in a vertically scrolling viewport of the size the `ui` has left. `content` receives a child ui
/// clipped to the viewport, the viewport rect and the current offset; it lays out from `rect.top() - offset`.
/// `content_height` is the full height of the content. The area takes keyboard scrolling when it holds focus.
/// Returns the viewport rect.
#[allow(clippy::too_many_arguments)]
pub fn scroll_area(
    ui: &mut egui::Ui,
    id: egui::Id,
    state: &mut ScrollState,
    content_height: f32,
    line: f32,
    reduced_motion: bool,
    thumb_color: egui::Color32,
    content: impl FnOnce(&mut egui::Ui, egui::Rect, f32),
) -> egui::Rect {
    let rect = ui.available_rect_before_wrap();
    let resp = ui.interact(rect, id, egui::Sense::click());
    state.model.resize(rect.height(), content_height);
    if let Some((t, b)) = state.want_visible.take() {
        state.model.ensure_visible(t, b);
    }
    if resp.has_focus() {
        ui.ctx().memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    vertical_arrows: true,
                    ..Default::default()
                },
            )
        });
        let keys = ui.input_mut(|i| {
            [
                egui::Key::ArrowDown,
                egui::Key::ArrowUp,
                egui::Key::PageDown,
                egui::Key::PageUp,
                egui::Key::Home,
                egui::Key::End,
            ]
            .into_iter()
            .filter(|k| i.consume_key(egui::Modifiers::NONE, *k))
            .collect::<Vec<_>>()
        });
        for k in keys {
            if let Some(d) = key_delta(&state.model, k, line) {
                state.model.scroll_by(d);
            }
        }
    }
    wheel_and_bar(ui, rect, id, state, reduced_motion, thumb_color);
    let offset = state.model.offset;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    content(&mut child, rect, offset);
    ui.advance_cursor_after_rect(rect);
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_at_the_edges_and_for_tiny_content() {
        let mut m = ScrollModel::new(100.0, 50.0);
        m.scroll_by(500.0);
        assert_eq!(m.offset, 0.0);
        let mut m = ScrollModel::new(100.0, 1000.0);
        m.scroll_by(5000.0);
        assert_eq!(m.offset, 900.0);
        m.scroll_by(-5000.0);
        assert_eq!(m.offset, 0.0);
        m.scroll_by(f32::NAN);
        assert_eq!(m.offset, 0.0);
    }

    #[test]
    fn resize_keeps_the_offset_legal() {
        let mut m = ScrollModel::new(100.0, 1000.0);
        m.scroll_by(900.0);
        m.resize(500.0, 1000.0);
        assert_eq!(m.offset, 500.0);
        m.resize(100.0, 0.0);
        assert_eq!(m.offset, 0.0);
    }

    #[test]
    fn ensure_visible_moves_the_least() {
        let mut m = ScrollModel::new(100.0, 1000.0);
        assert!(!m.ensure_visible(10.0, 40.0));
        assert!(m.ensure_visible(150.0, 180.0));
        assert_eq!(m.offset, 80.0);
        assert!(m.ensure_visible(20.0, 50.0));
        assert_eq!(m.offset, 20.0);
    }

    #[test]
    fn thumb_round_trips_through_the_offset() {
        let mut m = ScrollModel::new(100.0, 1000.0);
        assert_eq!(ScrollModel::new(100.0, 100.0).thumb(100.0, 24.0), None);
        m.scroll_by(450.0);
        let (top, _) = m.thumb(100.0, 24.0).unwrap();
        let back = m.offset_for_thumb(top, 100.0, 24.0);
        assert!((back - 450.0).abs() < 0.01, "{back}");
        let (_, len) = m.thumb(100.0, 24.0).unwrap();
        assert!(len >= 24.0);
    }

    #[test]
    fn inertia_is_off_under_reduced_motion() {
        let mut s = ScrollState {
            model: ScrollModel::new(100.0, 10_000.0),
            ..ScrollState::default()
        };
        s.wheel(50.0, true);
        assert_eq!(s.velocity, 0.0);
        assert!(!s.step_inertia(0.016, true));
        s.wheel(50.0, false);
        assert!(s.velocity > 0.0);
        let before = s.model.offset;
        assert!(s.step_inertia(0.016, false));
        assert!(s.model.offset > before);
        // Switching reduced motion on mid-flick stops it at once.
        assert!(!s.step_inertia(0.016, true));
        assert_eq!(s.velocity, 0.0);
    }

    #[test]
    fn keys_scroll_by_line_page_and_ends() {
        let mut m = ScrollModel::new(100.0, 1000.0);
        assert_eq!(key_delta(&m, egui::Key::ArrowDown, 20.0), Some(20.0));
        assert_eq!(key_delta(&m, egui::Key::PageDown, 20.0), Some(80.0));
        m.scroll_by(300.0);
        assert_eq!(key_delta(&m, egui::Key::Home, 20.0), Some(-300.0));
        assert_eq!(key_delta(&m, egui::Key::End, 20.0), Some(600.0));
        assert_eq!(key_delta(&m, egui::Key::A, 20.0), None);
    }

    #[test]
    fn the_kde_bar_is_a_10_px_gutter_with_a_6_px_thumb_at_two_opacities() {
        let track = egui::Rect::from_min_max(egui::pos2(90.0, 0.0), egui::pos2(100.0, 200.0));
        let t = kde::thumb_rect(track, 20.0, 60.0);
        assert_eq!(
            (kde::GUTTER, t.width(), t.height(), t.top()),
            (10.0, 6.0, 60.0, 20.0)
        );
        assert!(t.right() <= track.right() && t.left() >= track.left());
        assert_eq!(
            (kde::ALPHA_REST, kde::ALPHA_HOVER, kde::RADIUS),
            (0.45, 0.65, 3.0)
        );
        assert_eq!(kde::thumb_layer(true, 0.45).0, [255; 3]);
        assert_eq!(kde::thumb_layer(false, 0.65).0, [0; 3]);
    }
    /// Frames of a page with an `interactable(false)` area (a dialog) over the pointer, and of a menu that is interactable above it:
    /// `(egui's own answer, ours)` for the dialog's viewport at (50, 50), and ours with the menu above.
    fn over_in_dialog(menu_on_top: bool) -> (bool, bool) {
        let ctx = egui::Context::default();
        let mut out = (false, false);
        for i in 0..3 {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(200.0, 200.0),
                )),
                events: vec![egui::Event::PointerMoved(egui::pos2(50.0, 50.0))],
                time: Some(f64::from(i) / 60.0),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.label("page");
                });
                egui::Area::new(egui::Id::new("dialog"))
                    .order(egui::Order::Middle)
                    .fixed_pos(egui::pos2(10.0, 10.0))
                    .interactable(false)
                    .show(ctx, |ui| {
                        let rect = egui::Rect::from_min_size(
                            egui::pos2(10.0, 10.0),
                            egui::vec2(150.0, 150.0),
                        );
                        ui.allocate_rect(rect, egui::Sense::hover());
                        out = (ui.rect_contains_pointer(rect), pointer_over(ui, rect));
                    });
                if menu_on_top {
                    egui::Area::new(egui::Id::new("menu"))
                        .order(egui::Order::Foreground)
                        .fixed_pos(egui::pos2(20.0, 20.0))
                        .show(ctx, |ui| {
                            ui.allocate_exact_size(egui::vec2(100.0, 100.0), egui::Sense::click());
                        });
                }
            });
        }
        out
    }

    #[test]
    fn the_wheel_reaches_a_dialog_that_is_not_interactable_unless_a_menu_is_over_it() {
        let (egui_says, ours) = over_in_dialog(false);
        assert!(
            !egui_says,
            "egui skips an area that is not interactable, so it names the page below"
        );
        assert!(ours, "the pointer is over the dialog's viewport");
        let (_, covered) = over_in_dialog(true);
        assert!(!covered, "a menu (interactable, above) takes the wheel");
    }
}
