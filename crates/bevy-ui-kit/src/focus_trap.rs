//! Focus trapping for overlays, as a pure state machine plus a thin egui driver.
//!
//! Modal focus rules (the web dialog pattern): Tab turns round
//! at the ends of the overlay, focus comes in when it is outside, Escape closes the top overlay only, and focus goes back to
//! the control that opened it (or the opener's fallback, the request's row, when the opener cannot take focus). The browser's
//! `inert` is replaced by egui's modal layer (`Memory::set_modal_layer`), which the driver sets every frame.

use crate::egui;

/// Where Tab goes when it would leave the ring: the first control after the last, the last before the first. `None` when the
/// toolkit may move on its own. Port of `tabTarget`, one for one.
pub fn tab_target<T: PartialEq + Copy>(
    controls: &[T],
    active: Option<T>,
    backwards: bool,
) -> Option<T> {
    let (first, last) = (*controls.first()?, *controls.last()?);
    let inside = active.is_some_and(|a| controls.contains(&a));
    if backwards {
        (active == Some(first) || !inside).then_some(last)
    } else {
        (active == Some(last) || !inside).then_some(first)
    }
}

/// Who gets focus when an overlay closes. Port of `restoreFocus`: the opener when it still exists and can take focus, else the
/// fallback (the request's row), else nobody.
pub fn restore_target<T: Copy>(
    opener: Option<T>,
    opener_alive: impl Fn(T) -> bool,
    fallback: Option<T>,
) -> Option<T> {
    match opener {
        Some(o) if opener_alive(o) => Some(o),
        Some(_) => fallback,
        None => None,
    }
}

/// What a key did to the trap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrapKey<T> {
    /// Move focus to this control.
    Focus(T),
    /// The key was not for the trap (Tab inside the ring: the toolkit moves on its own).
    Pass,
    /// Escape closed the top overlay; focus goes back to this control, if any.
    Closed(Option<T>),
}

#[derive(Clone, Debug)]
struct Layer<T> {
    key: u64,
    ring: Vec<T>,
    initial: Option<T>,
    /// The overlay opened before its controls were known: the first non-empty ring yields the start control.
    pending: bool,
    opener: Option<T>,
    fallback: Option<T>,
    /// The pass in which the host last drew this overlay, so an overlay its host stopped drawing can be reaped.
    seen: u64,
}

/// A stack of open overlays. Only the top one holds focus; opening a nested overlay pushes, closing pops and restores focus to
/// whatever opened that layer.
#[derive(Clone, Debug)]
pub struct FocusTrap<T> {
    layers: Vec<Layer<T>>,
}

impl<T> Default for FocusTrap<T> {
    fn default() -> Self {
        Self { layers: Vec::new() }
    }
}

impl<T: PartialEq + Copy> FocusTrap<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens an overlay `key` over whatever has focus now (`opener`). `fallback` takes focus if the opener cannot.
    /// Returns the control focus should start on: `initial` if it is in the ring, else the first. With an empty ring the start
    /// is deferred to the first `set_ring` that has controls. Opening a key that is already open is a no-op returning `None`.
    pub fn open(
        &mut self,
        key: u64,
        ring: Vec<T>,
        initial: Option<T>,
        opener: Option<T>,
        fallback: Option<T>,
    ) -> Option<T> {
        if self.layers.iter().any(|l| l.key == key) {
            return None;
        }
        let pending = ring.is_empty();
        let start = Self::start(&ring, initial);
        self.layers.push(Layer {
            key,
            ring,
            initial,
            pending,
            opener,
            fallback,
            seen: 0,
        });
        start
    }

    fn start(ring: &[T], initial: Option<T>) -> Option<T> {
        initial
            .filter(|i| ring.contains(i))
            .or_else(|| ring.first().copied())
    }

    /// The ring changed (a button appeared or went away) without the overlay closing. Returns the start control the first time
    /// an overlay opened with no controls gets some.
    pub fn set_ring(&mut self, key: u64, ring: Vec<T>) -> Option<T> {
        let l = self.layers.iter_mut().find(|l| l.key == key)?;
        l.ring = ring;
        if l.pending && !l.ring.is_empty() {
            l.pending = false;
            return Self::start(&l.ring, l.initial);
        }
        None
    }

    /// The host drew overlay `key` in `pass`.
    pub fn touch(&mut self, key: u64, pass: u64) {
        if let Some(l) = self.layers.iter_mut().find(|l| l.key == key) {
            l.seen = pass;
        }
    }

    /// Removes overlays their host stopped drawing (not seen in the pass before `pass`). Returns where focus goes when the top
    /// overlay was among them.
    pub fn reap(&mut self, pass: u64, opener_alive: impl Fn(T) -> bool) -> TrapKey<T> {
        let stale = |l: &Layer<T>| l.seen + 1 < pass;
        let top_stale = self.layers.last().is_some_and(stale);
        let target = if top_stale {
            self.layers
                .iter()
                .rev()
                .take_while(|l| stale(l))
                .last()
                .and_then(|l| restore_target(l.opener, &opener_alive, l.fallback))
        } else {
            None
        };
        self.layers.retain(|l| !stale(l));
        if top_stale {
            TrapKey::Closed(target)
        } else {
            TrapKey::Pass
        }
    }

    pub fn ring(&self, key: u64) -> &[T] {
        self.layers
            .iter()
            .find(|l| l.key == key)
            .map_or(&[], |l| l.ring.as_slice())
    }

    pub fn is_open(&self, key: u64) -> bool {
        self.layers.iter().any(|l| l.key == key)
    }
    pub fn depth(&self) -> usize {
        self.layers.len()
    }
    pub fn is_top(&self, key: u64) -> bool {
        self.layers.last().is_some_and(|l| l.key == key)
    }
    pub fn top_key(&self) -> Option<u64> {
        self.layers.last().map(|l| l.key)
    }

    /// Tab or Shift+Tab pressed with `active` focused. Only the top overlay is asked.
    pub fn tab(&self, active: Option<T>, backwards: bool) -> TrapKey<T> {
        match self
            .layers
            .last()
            .and_then(|l| tab_target(&l.ring, active, backwards))
        {
            Some(to) => TrapKey::Focus(to),
            None => TrapKey::Pass,
        }
    }

    /// Escape closes the top overlay and only that one.
    pub fn escape(&mut self, opener_alive: impl Fn(T) -> bool) -> TrapKey<T> {
        match self.layers.last().map(|l| l.key) {
            None => TrapKey::Pass,
            Some(key) => self.close(key, opener_alive),
        }
    }

    /// Closes overlay `key` by any route (a button, a click on the scrim). Closing the top overlay says where focus goes.
    /// Closing a layer under another one removes it and returns `Pass`, because the layer above still owns focus.
    pub fn close(&mut self, key: u64, opener_alive: impl Fn(T) -> bool) -> TrapKey<T> {
        let Some(at) = self.layers.iter().position(|l| l.key == key) else {
            return TrapKey::Pass;
        };
        let was_top = at + 1 == self.layers.len();
        let layer = self.layers.remove(at);
        if was_top {
            TrapKey::Closed(restore_target(layer.opener, opener_alive, layer.fallback))
        } else {
            TrapKey::Pass
        }
    }
}

// ---- egui driver ----
/// Drives the model from an egui frame: sets the modal layer, locks Tab and Escape on the focused control, moves egui focus.
pub struct EguiTrap;

/// What the trap saw this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    /// Escape was pressed while this overlay was the top one (the key is consumed).
    pub escape: bool,
    /// Tab or Shift+Tab was pressed while this overlay was the top one and its ring was empty (a menu closes on it).
    pub tab_out: bool,
    /// This overlay was opened by this call.
    pub opened: bool,
}

impl EguiTrap {
    fn state_id() -> egui::Id {
        egui::Id::new("bevy_ui_kit::focus_trap")
    }

    fn want_id() -> egui::Id {
        egui::Id::new("bevy_ui_kit::focus_trap::want")
    }

    /// Runs `f` on the shared trap state. The state is taken out of egui's data for the call and put back after, so `f` may
    /// read the context (an opener's liveness) without deadlocking on the data lock.
    pub fn with<R>(ctx: &egui::Context, f: impl FnOnce(&mut FocusTrap<egui::Id>) -> R) -> R {
        let mut trap = ctx
            .data(|d| d.get_temp::<FocusTrap<egui::Id>>(Self::state_id()))
            .unwrap_or_default();
        let out = f(&mut trap);
        ctx.data_mut(|d| d.insert_temp(Self::state_id(), trap));
        out
    }

    /// An opener is alive when it was drawn last pass and is enabled (a disabled Approve cannot take focus).
    fn alive(ctx: &egui::Context) -> impl Fn(egui::Id) -> bool + '_ {
        move |id| ctx.read_response(id).is_some_and(|r| r.enabled())
    }

    /// Gives focus back after an overlay closed, and clears it when there is nowhere to go.
    pub fn give_back(ctx: &egui::Context, to: Option<egui::Id>) {
        ctx.memory_mut(|m| match to {
            Some(id) => m.request_focus(id),
            None => {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            }
        });
    }

    /// Removes overlays their host stopped drawing and restores focus. Hosts that draw overlays call it once a frame; every
    /// overlay's `begin` calls it too.
    pub fn reap(ctx: &egui::Context) {
        let pass = ctx.cumulative_pass_nr();
        let alive = Self::alive(ctx);
        if let TrapKey::Closed(to) = Self::with(ctx, |t| t.reap(pass, &alive)) {
            Self::give_back(ctx, to);
        }
    }

    /// First thing a frame of overlay `key`  does, before its controls. `initial` is the control that gets
    /// focus on open. `opener` defaults to the control that has focus now.
    pub fn begin(
        ctx: &egui::Context,
        key: u64,
        initial: egui::Id,
        opener: Option<egui::Id>,
        fallback: Option<egui::Id>,
    ) -> Frame {
        Self::reap(ctx);
        let mut out = Frame::default();
        ctx.data_mut(|d| d.insert_temp::<Option<egui::Id>>(Self::want_id(), None));
        let pass = ctx.cumulative_pass_nr();
        if !Self::with(ctx, |t| t.is_open(key)) {
            let opener = opener.or_else(|| ctx.memory(|m| m.focused()));
            Self::with(ctx, |t| {
                t.open(key, Vec::new(), Some(initial), opener, fallback)
            });
            out.opened = true;
        }
        Self::with(ctx, |t| t.touch(key, pass));
        if !Self::with(ctx, |t| t.is_top(key)) {
            return out;
        }
        let ring = Self::with(ctx, |t| t.ring(key).to_vec());
        let focused = ctx.memory(|m| m.focused());
        // Lock Tab and Escape on the focused control so egui's own focus walk leaves the move to the trap. egui reads those keys
        // before the frame runs, so the lock covers the next key press; it is renewed here every frame.
        if let Some(f) = focused.filter(|f| ring.contains(f)) {
            ctx.memory_mut(|m| {
                m.set_focus_lock_filter(
                    f,
                    egui::EventFilter {
                        tab: true,
                        escape: true,
                        ..Default::default()
                    },
                )
            });
        }
        let (tab, shift, esc) = ctx.input_mut(|i| {
            let tab = i.consume_key(egui::Modifiers::NONE, egui::Key::Tab);
            let stab = i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab);
            (
                tab || stab,
                stab,
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        out.escape = esc;
        if tab && ring.is_empty() {
            out.tab_out = true;
        } else if tab {
            let to = if focused.is_some_and(|a| ring.contains(&a)) {
                // Inside the ring: step by one, wrapping at the ends, so egui's order (which may hold widgets outside the ring)
                // never decides.
                let at = ring.iter().position(|r| Some(*r) == focused).unwrap_or(0);
                let n = ring.len();
                Some(
                    ring[if shift {
                        (at + n - 1) % n
                    } else {
                        (at + 1) % n
                    }],
                )
            } else {
                match Self::with(ctx, |t| t.tab(focused, shift)) {
                    TrapKey::Focus(to) => Some(to),
                    _ => None,
                }
            };
            if let Some(to) = to {
                // The move is made in `end`, after the widgets have run: egui's own Tab step (planned from the raw key before the
                // frame, unless the focus lock was already on) would otherwise act on the control we had just focused.
                ctx.data_mut(|d| d.insert_temp(Self::want_id(), Some(to)));
            }
        }
        out
    }

    /// Last thing a frame of an open overlay does: the controls it drew, in tab order. The first frame's ring gives the start
    /// control focus. Marks `layer` as the modal layer for the next frame; a frame that closes the overlay does not call `end`,
    /// so the page is interactive again at once and the restored focus is not dropped.
    pub fn end(ctx: &egui::Context, key: u64, layer: egui::LayerId, ring: &[egui::Id]) {
        if Self::with(ctx, |t| t.is_top(key)) {
            ctx.memory_mut(|m| m.set_modal_layer(layer));
        }
        if let Some(want) = ctx
            .data_mut(|d| d.get_temp::<Option<egui::Id>>(Self::want_id()))
            .flatten()
            && ctx.memory(|m| m.focused()) != Some(want)
        {
            ctx.memory_mut(|m| m.request_focus(want));
        }
        if let Some(start) = Self::with(ctx, |t| t.set_ring(key, ring.to_vec())) {
            ctx.memory_mut(|m| m.request_focus(start));
        }
    }

    /// Closes overlay `key` (a button, a click outside, Escape) and puts focus back.
    pub fn close(ctx: &egui::Context, key: u64) {
        let alive = Self::alive(ctx);
        if let TrapKey::Closed(to) = Self::with(ctx, |t| t.close(key, &alive)) {
            Self::give_back(ctx, to);
        }
    }
}

/// Shared by the overlay widgets (the scrim, the modal button and the node helper over `a11y::publish`).
pub(crate) mod support {
    use crate::egui::{self, Color32, Id, Sense, Stroke, accesskit};
    use bevy_ui_core::tokens::{Rgb, Tokens};

    /// The one fixed-alpha surface in the kit: the dimming behind a modal. Tokens carry no scrim, so it is the app background
    /// at this alpha (about 55 percent); nothing else is translucent.
    pub const SCRIM_ALPHA: u8 = 140;

    pub fn rgb(c: Rgb) -> Color32 {
        Color32::from_rgb(c[0], c[1], c[2])
    }

    /// Sets role and name on the node of `id`, then lets `f` set the rest. Does nothing when AccessKit is off.
    pub fn publish(
        ctx: &egui::Context,
        id: Id,
        role: accesskit::Role,
        label: &str,
        f: impl FnOnce(&mut accesskit::Node),
    ) {
        crate::a11y::publish(ctx, id, role, label, f);
    }

    /// The dim layer behind a modal: a non-interactive area over the whole screen. It sits under the overlay's own area, so the
    /// overlay's modal layer blocks the page and this layer both.
    pub fn paint_scrim(ctx: &egui::Context, id: Id, t: &Tokens) {
        let screen = ctx.content_rect();
        egui::Area::new(id)
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(false)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
                ui.painter().rect_filled(
                    rect,
                    0.0,
                    Color32::from_rgba_unmultiplied(
                        t.app_bg[0],
                        t.app_bg[1],
                        t.app_bg[2],
                        SCRIM_ALPHA,
                    ),
                );
            });
    }

    /// A text button with a fixed id, so a trap can name it. It draws the kit button's colours (`button::look`) for its `kind`, so a
    /// dialog's Primary and Danger are the same as the board's. Solid fills; the shared focus ring; at least 28 px high.
    pub fn button_kind(
        ui: &mut egui::Ui,
        id: Id,
        label: &str,
        kind: crate::button::Kind,
        t: &Tokens,
    ) -> egui::Response {
        button_kind_w(ui, id, label, kind, t, None)
    }

    /// `button_kind` at exactly `width` px wide (an alert's full-width button) when `width` is given.
    pub fn button_kind_w(
        ui: &mut egui::Ui,
        id: Id,
        label: &str,
        kind: crate::button::Kind,
        t: &Tokens,
        width: Option<f32>,
    ) -> egui::Response {
        if t.macos_glass {
            return glass_button(ui, id, label, kind, t, width);
        }
        let ctx = ui.ctx().clone();
        button_with(ui, id, label, t, width, |s| {
            crate::button::look_in(&ctx, t, kind, s)
        })
    }

    /// An action button of the macOS glass pair: the kit's `Button` at the Large size (spec section 11: a dialog's, a sheet's and a
    /// panel's actions are Large), with the id a trap names it by, and `width` px wide when given (an alert's full-width button).
    fn glass_button(
        ui: &mut egui::Ui,
        id: Id,
        label: &str,
        kind: crate::button::Kind,
        t: &Tokens,
        width: Option<f32>,
    ) -> egui::Response {
        let mut b = crate::button::Button::new(kind, label).large().fixed_id(id);
        if let Some(w) = width {
            b = b.width(w);
        }
        let resp = b.show(ui, t, crate::button::Motion::default());
        if width.is_some() {
            crate::button::record_control_r(
                ui.ctx(),
                "alert-button",
                resp.rect,
                crate::button::LARGE_RADIUS,
            );
        }
        resp
    }

    /// The destructive confirm of a dialog: a solid Danger fill (`button::solid_danger_look`).
    pub fn button_solid_danger(
        ui: &mut egui::Ui,
        id: Id,
        label: &str,
        t: &Tokens,
    ) -> egui::Response {
        button_solid_danger_w(ui, id, label, t, None)
    }

    /// `button_solid_danger` at exactly `width` px wide when `width` is given.
    pub fn button_solid_danger_w(
        ui: &mut egui::Ui,
        id: Id,
        label: &str,
        t: &Tokens,
        width: Option<f32>,
    ) -> egui::Response {
        if t.macos_glass {
            return glass_button(ui, id, label, crate::button::Kind::Danger, t, width);
        }
        // The macOS glass pair has no filled red (spec 6.9): a destructive confirm is plain red text on the Secondary fill, which the
        // Danger button already is, and the Cancel beside it is the same fill. No test asks for the solid fill in that pair.
        button_with(ui, id, label, t, width, |s| {
            if t.macos_glass {
                crate::button::look(t, crate::button::Kind::Danger, s)
            } else {
                crate::button::solid_danger_look(t, s)
            }
        })
    }

    fn button_with(
        ui: &mut egui::Ui,
        id: Id,
        label: &str,
        t: &Tokens,
        width: Option<f32>,
        look: impl Fn(crate::button::State) -> crate::button::Look,
    ) -> egui::Response {
        use crate::button::{State, paint_ring, radius};
        let galley = ui.painter().layout_no_wrap(
            label.to_owned(),
            egui::FontId::proportional(crate::theme::sizes(ui.ctx()).body),
            Color32::PLACEHOLDER,
        );
        let size = egui::vec2(
            width.unwrap_or_else(|| (galley.size().x + 24.0).max(64.0)),
            (galley.size().y + 12.0).max(28.0),
        );
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let resp = ui.interact(rect, id, Sense::click());
        let state = if resp.is_pointer_button_down_on() {
            State::Pressed
        } else if resp.hovered() {
            State::Hover
        } else {
            State::Rest
        };
        let lk = look(state);
        let corner = radius(ui.ctx(), size.y);
        let p = ui.painter();
        if let Some(f) = lk.fill {
            p.rect_filled(rect, corner, rgb(f));
        }
        if let Some(e) = lk.edge {
            p.rect_stroke(
                rect,
                corner,
                Stroke::new(1.0, rgb(e)),
                egui::StrokeKind::Inside,
            );
        }
        p.galley(rect.center() - galley.size() / 2.0, galley, rgb(lk.text));
        if width.is_some() {
            crate::button::record_control(ui.ctx(), "alert-button", rect);
        }
        if resp.has_focus() {
            paint_ring(ui, rect, t, corner);
        }
        publish(ui.ctx(), id, accesskit::Role::Button, label, |_| {});
        resp
    }

    /// `button_kind` with Primary or Secondary.
    pub fn button(
        ui: &mut egui::Ui,
        id: Id,
        label: &str,
        primary: bool,
        t: &Tokens,
    ) -> egui::Response {
        let kind = if primary {
            crate::button::Kind::Primary
        } else {
            crate::button::Kind::Secondary
        };
        button_kind(ui, id, label, kind, t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- port of modal.test.ts "Tab inside the sheet" ----
    #[test]
    fn tab_turns_round_at_the_ends_and_lets_the_toolkit_move_inside() {
        let controls = ["approve", "cancel"];
        assert_eq!(
            tab_target(&controls, Some("cancel"), false),
            Some("approve")
        );
        assert_eq!(tab_target(&controls, Some("approve"), true), Some("cancel"));
        assert_eq!(tab_target(&controls, Some("approve"), false), None);
        assert_eq!(tab_target(&controls, Some("cancel"), true), None);
    }

    #[test]
    fn tab_brings_focus_in_when_it_is_outside_the_ring() {
        let controls = ["approve", "cancel"];
        assert_eq!(
            tab_target(&controls, Some("somewhere"), false),
            Some("approve")
        );
        assert_eq!(tab_target(&controls, None, true), Some("cancel"));
        assert_eq!(tab_target::<&str>(&[], None, false), None);
    }

    // ---- port of modal.test.ts "focus back to the opener" ----
    #[test]
    fn restore_focuses_the_opener_and_the_row_when_the_opener_cannot_take_focus() {
        assert_eq!(
            restore_target(Some("opener"), |_| true, Some("row")),
            Some("opener")
        );
        assert_eq!(
            restore_target(Some("opener"), |_| false, Some("row")),
            Some("row")
        );
    }

    #[test]
    fn restore_does_nothing_for_an_opener_that_left_or_none() {
        assert_eq!(restore_target(Some("opener"), |_| false, None), None);
        assert_eq!(restore_target::<&str>(None, |_| true, Some("row")), None);
    }

    // ---- the stack ----
    #[test]
    fn open_starts_on_the_initial_control_or_the_first() {
        let mut t = FocusTrap::new();
        assert_eq!(
            t.open(1, vec!["a", "b"], Some("b"), Some("o"), None),
            Some("b")
        );
        let mut t = FocusTrap::new();
        assert_eq!(
            t.open(1, vec!["a", "b"], Some("zzz"), Some("o"), None),
            Some("a")
        );
        assert_eq!(
            t.open(1, vec!["a"], None, None, None),
            None,
            "the same key opens once"
        );
        assert_eq!(t.depth(), 1);
    }

    #[test]
    fn escape_closes_the_top_overlay_only_and_restores_in_order() {
        let mut t = FocusTrap::new();
        t.open(1, vec!["a1", "a2"], None, Some("page"), None);
        t.open(2, vec!["b1", "b2"], None, Some("a2"), None);
        assert_eq!(t.top_key(), Some(2));
        assert_eq!(t.escape(|_| true), TrapKey::Closed(Some("a2")));
        assert_eq!((t.depth(), t.top_key()), (1, Some(1)));
        assert_eq!(t.escape(|_| true), TrapKey::Closed(Some("page")));
        assert_eq!(t.depth(), 0);
        assert_eq!(
            t.escape(|_| true),
            TrapKey::Pass,
            "nothing open, nothing to close"
        );
    }

    #[test]
    fn tab_asks_only_the_top_overlay() {
        let mut t = FocusTrap::new();
        t.open(1, vec!["a1", "a2"], None, None, None);
        t.open(2, vec!["b1", "b2"], None, None, None);
        assert_eq!(t.tab(Some("b2"), false), TrapKey::Focus("b1"));
        assert_eq!(
            t.tab(Some("a1"), false),
            TrapKey::Focus("b1"),
            "focus under the top overlay is pulled in"
        );
        assert_eq!(t.tab(Some("b1"), false), TrapKey::Pass);
    }

    #[test]
    fn closing_a_lower_overlay_does_not_steal_focus_from_the_top_one() {
        let mut t = FocusTrap::new();
        t.open(1, vec!["a"], None, Some("page"), None);
        t.open(2, vec!["b"], None, Some("a"), None);
        assert_eq!(t.close(1, |_| true), TrapKey::Pass);
        assert_eq!(t.top_key(), Some(2));
        assert_eq!(
            t.close(2, |_| true),
            TrapKey::Closed(Some("a")),
            "the opener of the top layer is still named"
        );
    }

    #[test]
    fn a_vanished_opener_falls_back_to_the_row() {
        let mut t = FocusTrap::new();
        t.open(1, vec!["a"], None, Some("approve"), Some("row"));
        assert_eq!(t.escape(|id| id != "approve"), TrapKey::Closed(Some("row")));
    }

    #[test]
    fn an_empty_ring_never_traps_tab() {
        let mut t: FocusTrap<&str> = FocusTrap::new();
        t.open(1, vec![], None, None, None);
        assert_eq!(t.tab(None, false), TrapKey::Pass);
    }

    #[test]
    fn set_ring_replaces_the_controls() {
        let mut t = FocusTrap::new();
        t.open(1, vec!["a", "b"], None, None, None);
        assert_eq!(
            t.set_ring(1, vec!["a", "b", "c"]),
            None,
            "an overlay that opened with controls already started"
        );
        assert_eq!(t.tab(Some("c"), false), TrapKey::Focus("a"));
    }

    #[test]
    fn an_overlay_opened_empty_starts_on_its_first_ring() {
        let mut t = FocusTrap::new();
        assert_eq!(t.open(1, vec![], Some("b"), None, None), None);
        assert_eq!(t.set_ring(1, vec!["a", "b"]), Some("b"));
        assert_eq!(
            t.set_ring(1, vec!["a", "b"]),
            None,
            "the start is given once"
        );
    }

    #[test]
    fn reap_removes_an_overlay_its_host_stopped_drawing_and_restores_focus() {
        let mut t = FocusTrap::new();
        t.open(1, vec!["a"], None, Some("page"), None);
        t.open(2, vec!["b"], None, Some("a"), None);
        t.touch(1, 9);
        t.touch(2, 9);
        assert_eq!(
            t.reap(10, |_| true),
            TrapKey::Pass,
            "both were drawn last pass"
        );
        t.touch(1, 10);
        assert_eq!(
            t.reap(12, |_| true),
            TrapKey::Closed(Some("page")),
            "both are stale; the lowest opener gets focus"
        );
        assert_eq!(t.depth(), 0);
        t.open(1, vec!["a"], None, Some("page"), None);
        t.open(2, vec!["b"], None, Some("a"), None);
        t.touch(1, 20);
        assert_eq!(
            t.reap(21, |_| true),
            TrapKey::Closed(Some("a")),
            "only the top one went stale"
        );
        assert_eq!(t.top_key(), Some(1));
    }
}
