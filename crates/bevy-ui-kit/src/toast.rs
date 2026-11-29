//! Toasts: a stack of short messages with a polite live region. The model (`Toasts`) is pure and takes the clock as an argument,
//! so timing is tested with a fake one. The egui host (`Toasts::show`) draws the stack and publishes the live region.
//!
//! * One live region (`Role::Status`, polite, atomic) holds the text being announced. It changes at most once per
//!   `ANNOUNCE_GAP` seconds; messages that arrive faster wait their turn, in order, and each is announced once.
//! * A toast's timer pauses while the pointer is over it or focus is inside it, and picks up where it stopped.
//! * An error with an action never times out: the person must answer it or dismiss it.

use std::collections::VecDeque;

use crate::egui::{self, Id, accesskit};
use crate::focus_trap::support;
use bevy_ui_core::tokens::Tokens;

/// The least time between two announcements, in seconds.
pub const ANNOUNCE_GAP: f64 = 1.0;
/// How long a toast stays when the caller does not say, in seconds. (The web build used 1.8 s; that is too short to read twice.)
pub const DEFAULT_SECS: f64 = 4.0;
/// Errors stay longer by default.
pub const ERROR_SECS: f64 = 7.0;
/// Most toasts on screen. The oldest one that may time out goes first.
pub const MAX_VISIBLE: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Info,
    Error,
}

/// What to show.
#[derive(Clone, Debug)]
pub struct Spec {
    pub kind: Kind,
    pub message: String,
    /// The label of the one action button, such as "Undo" or "Retry".
    pub action: Option<String>,
    /// Seconds before it goes, overriding the default of its kind.
    pub secs: Option<f64>,
}

impl Spec {
    pub fn info(message: impl Into<String>) -> Self {
        Self {
            kind: Kind::Info,
            message: message.into(),
            action: None,
            secs: None,
        }
    }
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            kind: Kind::Error,
            message: message.into(),
            action: None,
            secs: None,
        }
    }
    pub fn action(mut self, label: impl Into<String>) -> Self {
        self.action = Some(label.into());
        self
    }
    pub fn secs(mut self, s: f64) -> Self {
        self.secs = Some(s);
        self
    }
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u64,
    pub spec: Spec,
    remaining: f64,
    paused: bool,
}

impl Toast {
    /// An error with an action stays until the person answers it.
    pub fn sticky(&self) -> bool {
        self.spec.kind == Kind::Error && self.spec.action.is_some()
    }
    pub fn remaining(&self) -> f64 {
        self.remaining
    }
    fn full(spec: &Spec) -> f64 {
        spec.secs.unwrap_or(if spec.kind == Kind::Error {
            ERROR_SECS
        } else {
            DEFAULT_SECS
        })
    }
}

/// The stack and the announcer.
#[derive(Clone, Debug, Default)]
pub struct Toasts {
    items: Vec<Toast>,
    next_id: u64,
    waiting: VecDeque<String>,
    announced: String,
    last_announce: Option<f64>,
    last_tick: Option<f64>,
    log: Vec<String>,
}

impl Toasts {
    pub fn new() -> Self {
        Self::default()
    }

    /// Shows a toast. The same message and kind already on screen restarts its timer instead of stacking, and is not announced
    /// again. Returns the toast's id.
    pub fn push(&mut self, spec: Spec) -> u64 {
        if let Some(t) = self.items.iter_mut().find(|t| {
            t.spec.kind == spec.kind
                && t.spec.message == spec.message
                && t.spec.action == spec.action
        }) {
            t.remaining = Toast::full(&spec);
            return t.id;
        }
        self.next_id += 1;
        let id = self.next_id;
        self.waiting.push_back(spec.message.clone());
        self.items.push(Toast {
            id,
            remaining: Toast::full(&spec),
            spec,
            paused: false,
        });
        while self.items.len() > MAX_VISIBLE {
            match self.items.iter().position(|t| !t.sticky()) {
                Some(i) => {
                    self.items.remove(i);
                }
                None => break,
            }
        }
        id
    }

    /// Removes a toast (its Dismiss button, or its action ran).
    pub fn dismiss(&mut self, id: u64) {
        self.items.retain(|t| t.id != id);
    }

    /// Pointer over the toast or focus inside it: its timer waits.
    pub fn set_paused(&mut self, id: u64, paused: bool) {
        if let Some(t) = self.items.iter_mut().find(|t| t.id == id) {
            t.paused = paused;
        }
    }

    /// Advances to `now` (seconds, monotonic): ages the toasts that are not paused, removes the ones that ran out, and releases
    /// the next announcement when `ANNOUNCE_GAP` has passed. Returns the ids that timed out.
    pub fn tick(&mut self, now: f64) -> Vec<u64> {
        let dt = self.last_tick.map_or(0.0, |l| (now - l).max(0.0));
        self.last_tick = Some(now);
        let mut gone = Vec::new();
        for t in &mut self.items {
            if t.paused || t.sticky() {
                continue;
            }
            t.remaining -= dt;
            if t.remaining <= 0.0 {
                gone.push(t.id);
            }
        }
        self.items.retain(|t| !gone.contains(&t.id));
        if !self.waiting.is_empty() && self.last_announce.is_none_or(|l| now - l >= ANNOUNCE_GAP) {
            self.announced = self.waiting.pop_front().unwrap_or_default();
            self.log.push(self.announced.clone());
            self.last_announce = Some(now);
        }
        gone
    }

    pub fn visible(&self) -> &[Toast] {
        &self.items
    }
    /// The text the live region holds now.
    pub fn announcement(&self) -> &str {
        &self.announced
    }
    /// Everything announced so far, in order. For tests and for a debug view.
    pub fn announced_log(&self) -> &[String] {
        &self.log
    }
    pub fn pending_announcements(&self) -> usize {
        self.waiting.len()
    }

    /// Draws the stack at the bottom right and publishes the live region. Returns the ids of toasts whose action was pressed
    /// (each already dismissed). Call every frame, even with no toasts, so the live region stays.
    pub fn show(&mut self, ctx: &egui::Context, t: &Tokens, now: f64) -> Vec<u64> {
        self.tick(now);
        let mut drawn = Drawn::default();
        // At most the viewport less 32 px, so a toast never clips at a narrow width.
        let max_w = (ctx.content_rect().width() - 32.0 - 24.0).max(120.0);
        egui::Area::new(Id::new("bevy_ui_kit::toast::area"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -16.0))
            .show(ctx, |ui| {
                drawn = stack(ui, t, &self.announced, &self.items, max_w);
            });
        self.finish(drawn)
    }

    /// Draws the stack in flow in `ui` (no area, no corner anchor) with the same cards and the same live region as `show`. It does
    /// not advance the clock: the toasts stay until pressed away, which is what a static page (the kit board) needs. Call `tick`
    /// yourself first to release the announcement. Returns the ids of toasts whose action was pressed (already dismissed).
    pub fn show_inline(&mut self, ui: &mut egui::Ui, t: &Tokens) -> Vec<u64> {
        let max_w = (ui.available_width() - 24.0).max(120.0);
        let drawn = stack(ui, t, &self.announced, &self.items, max_w);
        self.finish(drawn)
    }

    fn finish(&mut self, drawn: Drawn) -> Vec<u64> {
        for (id, h) in drawn.hold {
            self.set_paused(id, h);
        }
        for id in drawn.dismissed.iter().chain(drawn.acted.iter()) {
            self.dismiss(*id);
        }
        drawn.acted
    }
}

/// The widest a toast gets (and never wider than the space it is in).
pub const TOAST_MAX_W: f32 = 360.0;

/// The status glyph at the start of a toast: a filled disc in the status colour (blocked for an error, the accent for info), with
/// `!` or `i` cut out in the card colour. The words carry the meaning; the glyph is a second cue.
fn status_glyph(ui: &mut egui::Ui, t: &Tokens, kind: Kind) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
    let col = support::rgb(if kind == Kind::Error {
        t.blocked
    } else {
        t.accent
    });
    ui.painter().rect_filled(rect, 8.0, col);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        if kind == Kind::Error { "!" } else { "i" },
        egui::FontId::proportional(crate::theme::sizes(ui.ctx()).caption),
        support::rgb(t.card),
    );
}

/// What the stack's cards reported this frame.
#[derive(Default)]
struct Drawn {
    acted: Vec<u64>,
    dismissed: Vec<u64>,
    hold: Vec<(u64, bool)>,
}

/// The live region and the cards, in `ui`. Shared by `show` and `show_inline`.
fn stack(ui: &mut egui::Ui, t: &Tokens, announced: &str, items: &[Toast], max_w: f32) -> Drawn {
    let region = Id::new("bevy_ui_kit::toast::live");
    let mut d = Drawn::default();
    // The live region is its own node: toasts are plain groups, so the same text is not read twice.
    support::publish(ui.ctx(), region, accesskit::Role::Status, "", |n| {
        n.set_live(accesskit::Live::Polite);
        n.set_live_atomic();
        n.set_value(announced);
    });
    ui.spacing_mut().item_spacing.y = 8.0;
    for toast in items {
        let tid = Id::new(("bevy_ui_kit::toast", toast.id));
        let glass = t.macos_glass;
        let frame = if glass {
            // A popover (spec: the card at 0.92, a shadow, a 1 px top highlight) with no outline, the status in the glyph alone.
            crate::menu::popover_frame(t).inner_margin(egui::Margin::symmetric(12, 8))
        } else {
            egui::Frame::new()
                .fill(support::rgb(t.card))
                .stroke(egui::Stroke::new(
                    1.0,
                    support::rgb(if toast.spec.kind == Kind::Error {
                        t.blocked
                    } else {
                        t.container_edge()
                    }),
                ))
                // A fixed radius, so a one-line and a two-line toast have the same corner.
                .corner_radius(crate::theme::control_radius(ui.ctx()))
                .inner_margin(egui::Margin::symmetric(12, 8))
        };
        let r = frame.show(ui, |ui| {
            ui.set_max_width(TOAST_MAX_W.min(max_w));
            ui.horizontal(|ui| {
                status_glyph(ui, t, toast.spec.kind);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&toast.spec.message)
                            .size(crate::theme::sizes(ui.ctx()).body)
                            .color(support::rgb(t.text)),
                    )
                    .wrap(),
                );
                if let Some(a) = &toast.spec.action
                    && support::button(ui, tid.with("action"), a, true, t).clicked()
                {
                    d.acted.push(toast.id);
                }
                if support::button(ui, tid.with("dismiss"), "Dismiss", false, t).clicked() {
                    d.dismissed.push(toast.id);
                }
            });
        });
        if glass {
            crate::menu::paint_popover_highlight(ui.painter(), r.response.rect, t);
            crate::button::record_control(ui.ctx(), "toast", r.response.rect);
        }
        let focus_in = ui
            .memory(|m| m.focused())
            .is_some_and(|f| f == tid.with("action") || f == tid.with("dismiss"));
        let hovered = r.response.contains_pointer();
        d.hold.push((toast.id, hovered || focus_in));
        support::publish(
            ui.ctx(),
            r.response.id,
            accesskit::Role::Group,
            &toast.spec.message,
            |_| {},
        );
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_toast_times_out_after_its_seconds() {
        let mut s = Toasts::new();
        s.push(Spec::info("Saved").secs(2.0));
        s.tick(0.0);
        assert!(s.tick(1.9).is_empty());
        assert_eq!(s.tick(2.1).len(), 1);
        assert!(s.visible().is_empty());
    }

    #[test]
    fn the_timer_pauses_while_held_and_resumes_where_it_stopped() {
        let mut s = Toasts::new();
        let id = s.push(Spec::info("Saved").secs(2.0));
        s.tick(0.0);
        s.tick(1.5);
        s.set_paused(id, true);
        assert!(s.tick(60.0).is_empty(), "held toasts do not age");
        assert!((s.visible()[0].remaining() - 0.5).abs() < 1e-9);
        s.set_paused(id, false);
        s.tick(60.2);
        assert_eq!(s.visible().len(), 1);
        assert_eq!(s.tick(60.6).len(), 1);
    }

    #[test]
    fn an_error_with_an_action_never_times_out() {
        let mut s = Toasts::new();
        let id = s.push(Spec::error("Could not save").action("Retry").secs(1.0));
        s.tick(0.0);
        s.tick(10_000.0);
        assert_eq!(s.visible().len(), 1);
        s.dismiss(id);
        assert!(s.visible().is_empty());
    }

    #[test]
    fn an_error_without_an_action_times_out_and_lasts_longer_than_an_info() {
        let mut s = Toasts::new();
        s.push(Spec::error("Could not save"));
        s.push(Spec::info("Saved"));
        s.tick(0.0);
        s.tick(DEFAULT_SECS + 0.1);
        assert_eq!(s.visible().len(), 1);
        assert_eq!(s.visible()[0].spec.kind, Kind::Error);
        s.tick(ERROR_SECS + 0.1);
        assert!(s.visible().is_empty());
    }

    #[test]
    fn each_message_is_announced_once_at_most_one_per_second() {
        let mut s = Toasts::new();
        s.push(Spec::info("one"));
        s.push(Spec::info("two"));
        s.push(Spec::info("three"));
        s.tick(0.0);
        assert_eq!(s.announcement(), "one");
        s.tick(0.5);
        assert_eq!(s.announcement(), "one", "rate limited");
        assert_eq!(s.pending_announcements(), 2);
        s.tick(1.0);
        assert_eq!(s.announcement(), "two");
        s.tick(1.9);
        s.tick(2.0);
        assert_eq!(s.announcement(), "three");
        for t in 3..20 {
            s.tick(f64::from(t));
        }
        assert_eq!(
            s.announced_log(),
            ["one", "two", "three"],
            "nothing is announced twice"
        );
    }

    #[test]
    fn announcements_per_second_never_exceed_one_over_a_burst() {
        let mut s = Toasts::new();
        for i in 0..8 {
            s.push(Spec::info(format!("m{i}")).secs(100.0));
        }
        let mut times = Vec::new();
        let mut last = 0;
        let mut t = 0.0;
        while t < 12.0 {
            s.tick(t);
            if s.announced_log().len() != last {
                last = s.announced_log().len();
                times.push(t);
            }
            t += 0.1;
        }
        assert_eq!(
            last,
            MAX_VISIBLE.min(8) + (8 - MAX_VISIBLE),
            "every message is announced"
        );
        assert!(
            times.windows(2).all(|w| w[1] - w[0] >= ANNOUNCE_GAP - 1e-9),
            "gaps: {times:?}"
        );
    }

    #[test]
    fn the_same_message_again_restarts_the_timer_without_a_second_announcement() {
        let mut s = Toasts::new();
        s.push(Spec::info("Copied").secs(2.0));
        s.tick(0.0);
        s.tick(1.5);
        s.push(Spec::info("Copied").secs(2.0));
        assert_eq!(s.visible().len(), 1);
        s.tick(3.0);
        assert_eq!(s.visible().len(), 1, "timer restarted at 1.5");
        s.tick(5.0);
        assert_eq!(s.announced_log(), ["Copied"]);
    }

    #[test]
    fn the_stack_drops_the_oldest_toast_that_may_time_out() {
        let mut s = Toasts::new();
        s.push(Spec::error("keep").action("Retry"));
        for i in 0..MAX_VISIBLE {
            s.push(Spec::info(format!("m{i}")));
        }
        assert_eq!(s.visible().len(), MAX_VISIBLE);
        assert_eq!(
            s.visible()[0].spec.message,
            "keep",
            "a sticky error is not the one that goes"
        );
        assert_eq!(s.visible()[1].spec.message, "m1");
    }
}
