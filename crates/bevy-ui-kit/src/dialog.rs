//! The modal dialog: a title, a body and actions over a dimmed page. Port of the web `ConfirmSheet`/`ConfirmDialog`: the page
//! behind cannot take focus or a press, Tab turns round inside, Escape and a press outside dismiss, focus starts on the default
//! action (put the safe answer there), and focus goes back to the opener however the dialog closes.

use crate::egui::{self, Align2, Id, Key, Modifiers, accesskit};
use crate::focus_trap::{EguiTrap, support};
use bevy_ui_core::tokens::Tokens;

/// What the dialog's confirm action does to the person's work: `Normal` draws it as a Primary button, `Destructive` as a Danger
/// one (Close all tabs, Delete).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Normal,
    Destructive,
}

impl Tone {
    /// The button kind of the confirm action.
    pub const fn kind(self) -> crate::button::Kind {
        match self {
            Tone::Normal => crate::button::Kind::Primary,
            Tone::Destructive => crate::button::Kind::Danger,
        }
    }
}

/// One button of the dialog.
#[derive(Clone, Debug)]
pub struct Action {
    pub label: String,
    pub primary: bool,
}

impl Action {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            primary: false,
        }
    }
    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }
}

/// What the dialog did this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Open,
    /// The action at this index ran (a press, or Enter on the focused button).
    Action(usize),
    /// Escape, or a press outside the dialog.
    Dismissed,
}

pub struct Dialog {
    id: Id,
    title: String,
    body: String,
    actions: Vec<Action>,
    tone: Tone,
    default: usize,
    opener: Option<Id>,
    fallback: Option<Id>,
}

/// The widget id of action `i` of the dialog `id`, for a host that wants to find it.
pub fn action_id(id: Id, i: usize) -> Id {
    id.with(("action", i))
}

/// The dialog's card: the frame, title, body and action row. Shared by `show` (in a modal area) and `show_inline` (in flow), so the
/// board draws the real thing. `ran` gets the index of an action pressed this frame.
fn card(
    ui: &mut egui::Ui,
    t: &Tokens,
    width: f32,
    d: &Dialog,
    ids: &[Id],
    ran: &mut Option<usize>,
) {
    if t.macos_glass {
        return alert_card(ui, t, width, d, ids, ran);
    }
    // The Windows Fluent dialog (spec `g3-windows.md` 7.4): the card fill with its 1.3 hairline, radius 8, padding 24, the dialog shadow.
    let fluent = t.windows_fluent;
    // The KDE Breeze dialog (spec `g4-kde.md` 7.1, 2.3, 2.6): the card fill with its 1 px frame (1.5), radius 6, padding 16, the dialog shadow.
    let kde = t.kde_flat;
    let pad: i8 = if fluent {
        24
    } else if kde {
        16
    } else {
        20
    };
    let framed = egui::Frame::new()
        .fill(support::rgb(t.panel_top))
        .stroke(egui::Stroke::new(
            1.0,
            support::rgb(if fluent || kde {
                t.line
            } else {
                t.container_edge()
            }),
        ))
        .corner_radius(if fluent {
            crate::sheet::FLUENT_RADIUS
        } else if kde {
            crate::sheet::KDE_RADIUS
        } else {
            crate::theme::dialog_radius(ui.ctx())
        })
        .shadow(if fluent {
            crate::sheet::fluent_shadow(t)
        } else if kde {
            crate::sheet::kde_shadow(t)
        } else {
            egui::epaint::Shadow::NONE
        })
        .inner_margin(egui::Margin::same(pad))
        .show(ui, |ui| {
            ui.set_width(width - 2.0 * f32::from(pad));
            ui.label(
                egui::RichText::new(&d.title)
                    .font(crate::theme::title_font(ui.ctx()))
                    .color(support::rgb(t.text)),
            );
            if !d.body.is_empty() {
                ui.add_space(8.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&d.body)
                            .size(crate::theme::sizes(ui.ctx()).body)
                            .color(support::rgb(t.text_dim)),
                    )
                    .wrap(),
                );
            }
            ui.add_space(16.0);
            // The row is given its height: a bare `with_layout(right_to_left(Center))` takes all the height left in the parent, and
            // a dialog drawn in flow would then fill the page.
            let mut press = |ui: &mut egui::Ui, i: usize, a: &Action| {
                let kind = if a.primary {
                    d.tone.kind()
                } else {
                    crate::button::Kind::Secondary
                };
                let resp = if a.primary && d.tone == Tone::Destructive {
                    // A solid Danger fill, so the confirm outweighs the Secondary Cancel beside it.
                    support::button_solid_danger(ui, ids[i], &a.label, t)
                } else {
                    support::button_kind(ui, ids[i], &a.label, kind, t)
                };
                if resp.clicked() {
                    *ran = Some(i);
                }
            };
            if actions_fit(ui, d, ui.available_width()) {
                let row = egui::vec2(ui.available_width(), 32.0);
                ui.allocate_ui_with_layout(
                    row,
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        for (i, a) in d.actions.iter().enumerate().rev() {
                            press(ui, i, a);
                        }
                    },
                );
            } else {
                // Too many or too wide for one row: one button to a row, the confirm action on top, so nothing clips.
                ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                    for (i, a) in d.actions.iter().enumerate().rev() {
                        press(ui, i, a);
                    }
                });
            }
        });
    if fluent {
        crate::button::record_control_r(
            ui.ctx(),
            "dialog",
            framed.response.rect,
            crate::sheet::FLUENT_RADIUS,
        );
    }
}

/// The alert of the macOS glass pair: a Mac alert is centred. The title and the message are centred, the buttons sit below, either
/// two full-width halves or, for any other count, one full-width button to a row (the confirm on top). Radius 14, a soft shadow
/// and no outline. Every id, name and key is the ordinary dialog's: only the layout differs.
pub const ALERT_RADIUS: u8 = 14;
/// The width of the alert card, and its limits (260 to 320).
pub const ALERT_WIDTH: f32 = 300.0;
pub const ALERT_MIN_WIDTH: f32 = 260.0;
pub const ALERT_MAX_WIDTH: f32 = 320.0;
const ALERT_PAD: i8 = 20;
const ALERT_GAP: f32 = 8.0;

/// The shadow of an alert: blur 40, y 12, black at 0.30.
pub fn alert_shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: [0, 12],
        blur: 40,
        spread: 0,
        color: egui::Color32::from_black_alpha(77),
    }
}

/// The shadow of an alert in the look `t`: the knob's on a glass base, else `alert_shadow`.
pub fn alert_shadow_for(t: &Tokens) -> egui::epaint::Shadow {
    let k = crate::motion::current_knobs();
    match k.alert_shadow {
        Some(sh) if t.macos_glass && k.material_on() => sh.to_shadow(),
        _ => alert_shadow(),
    }
}

/// The card width of an alert in a space of `room` px: `ALERT_WIDTH`, held between the limits and never wider than the room.
pub fn alert_width(room: f32) -> f32 {
    ALERT_WIDTH
        .min(room)
        .clamp(ALERT_MIN_WIDTH.min(room), ALERT_MAX_WIDTH)
}

fn alert_card(
    ui: &mut egui::Ui,
    t: &Tokens,
    width: f32,
    d: &Dialog,
    ids: &[Id],
    ran: &mut Option<usize>,
) {
    let width = alert_width(width);
    let framed = egui::Frame::new()
        .fill(support::rgb(t.panel_top))
        .corner_radius(ALERT_RADIUS)
        .shadow(alert_shadow_for(t))
        .inner_margin(egui::Margin::same(ALERT_PAD))
        .show(ui, |ui| {
            let inner = width - 2.0 * f32::from(ALERT_PAD);
            ui.set_width(inner);
            let centre = egui::Layout::top_down(egui::Align::Center);
            ui.allocate_ui_with_layout(egui::vec2(inner, 0.0), centre, |ui| {
                let (pos, galley, _) = egui::Label::new(
                    egui::RichText::new(&d.title)
                        .font(crate::theme::title_font(ui.ctx()))
                        .color(support::rgb(t.text)),
                )
                .wrap()
                .halign(egui::Align::Center)
                .layout_in_ui(ui);
                note_lines(ui, "alert-title", pos, &galley);
                ui.painter().galley(pos, galley, support::rgb(t.text));
                if !d.body.is_empty() {
                    ui.add_space(6.0);
                    let (pos, galley, _) = egui::Label::new(
                        egui::RichText::new(&d.body)
                            .size(crate::theme::sizes(ui.ctx()).body)
                            .color(support::rgb(t.text_dim)),
                    )
                    .wrap()
                    .halign(egui::Align::Center)
                    .layout_in_ui(ui);
                    note_lines(ui, "alert-message", pos, &galley);
                    ui.painter().galley(pos, galley, support::rgb(t.text_dim));
                }
            });
            ui.add_space(16.0);
            let mut press = |ui: &mut egui::Ui, i: usize, a: &Action, w: f32| {
                let kind = if a.primary {
                    d.tone.kind()
                } else {
                    crate::button::Kind::Secondary
                };
                let resp = if a.primary && d.tone == Tone::Destructive {
                    support::button_solid_danger_w(ui, ids[i], &a.label, t, Some(w))
                } else {
                    support::button_kind_w(ui, ids[i], &a.label, kind, t, Some(w))
                };
                if resp.clicked() {
                    *ran = Some(i);
                }
            };
            if d.actions.len() == 2 {
                let half = (inner - ALERT_GAP) / 2.0;
                ui.spacing_mut().item_spacing.x = ALERT_GAP;
                ui.horizontal(|ui| {
                    for (i, a) in d.actions.iter().enumerate() {
                        press(ui, i, a, half);
                    }
                });
            } else {
                ui.spacing_mut().item_spacing.y = ALERT_GAP;
                for (i, a) in d.actions.iter().enumerate().rev() {
                    press(ui, i, a, inner);
                }
            }
        });
    crate::button::record_control(ui.ctx(), "alert", framed.response.rect);
}

/// Note the rect of every line of a centred `galley` painted at `pos` (in a capture, glass pair only), as `kind`.
fn note_lines(ui: &egui::Ui, kind: &str, pos: egui::Pos2, galley: &egui::Galley) {
    for row in &galley.rows {
        let r = row.rect().translate(pos.to_vec2());
        crate::button::record_control(ui.ctx(), kind, r);
    }
}

/// The Windows scrim of a dialog: black 0.30 over the whole window (spec `g3-windows.md` 1.14), not the ground at the kit's alpha.
fn paint_fluent_scrim(ctx: &egui::Context, id: Id) {
    let screen = ctx.content_rect();
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(false)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, 0.0, crate::sheet::fluent_scrim(1.0));
        });
}

/// The KDE scrim of a dialog: black 0.35 (dark) or 0.25 (light) over the whole window (spec `g4-kde.md` 7.1).
fn paint_kde_scrim(ctx: &egui::Context, id: Id, t: &Tokens) {
    let screen = ctx.content_rect();
    egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(false)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, 0.0, crate::sheet::kde_scrim(t, 1.0));
        });
}

/// The dialog's card width in a space of `room` px: at most 440, never wider than the room (the viewport less 32 px), and no
/// narrower than 120 so the frame has a body.
pub fn overlay_width(room: f32) -> f32 {
    room.clamp(120.0, MAX_WIDTH)
}

/// The widest a dialog card gets.
pub const MAX_WIDTH: f32 = 440.0;

/// Whether every action fits one row of `avail` px (each button is at least 64 wide, with its label and 24 px of padding).
fn actions_fit(ui: &egui::Ui, d: &Dialog, avail: f32) -> bool {
    let gap = ui.spacing().item_spacing.x;
    let total: f32 = d
        .actions
        .iter()
        .map(|a| {
            let w = ui
                .painter()
                .layout_no_wrap(
                    a.label.clone(),
                    egui::FontId::proportional(crate::theme::sizes(ui.ctx()).body),
                    egui::Color32::PLACEHOLDER,
                )
                .size()
                .x;
            (w + 24.0).max(64.0) + gap
        })
        .sum();
    total - gap <= avail
}

impl Dialog {
    /// Draw the dialog in flow in `ui`: the same card as `show`, with no scrim, no focus trap, no modal layer and no modal flag on
    /// its node, so it can sit beside other widgets (the kit board). A press on an action returns `Action(i)`; nothing here can
    /// dismiss it.
    pub fn show_inline(self, ui: &mut egui::Ui, t: &Tokens) -> Outcome {
        let ids: Vec<Id> = (0..self.actions.len())
            .map(|i| action_id(self.id, i))
            .collect();
        let width = overlay_width(ui.available_width());
        let mut ran = None;
        ui.scope_builder(egui::UiBuilder::new().id_salt(self.id), |ui| {
            card(ui, t, width, &self, &ids, &mut ran);
            let me = ui.id();
            support::publish(ui.ctx(), me, accesskit::Role::Dialog, &self.title, |n| {
                if !self.body.is_empty() {
                    n.set_description(self.body.as_str());
                }
            });
        });
        ran.map_or(Outcome::Open, Outcome::Action)
    }

    /// `id` names the dialog: draw it every frame it is open with the same id.
    pub fn new(id: impl std::hash::Hash, title: impl Into<String>) -> Self {
        Self {
            id: Id::new(("bevy_ui_kit::dialog", id)),
            title: title.into(),
            body: String::new(),
            actions: Vec::new(),
            tone: Tone::Normal,
            default: 0,
            opener: None,
            fallback: None,
        }
    }
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }
    /// The tone of the confirm action (the one marked `primary`): `Destructive` draws it as Danger.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
    pub fn action(mut self, a: Action) -> Self {
        self.actions.push(a);
        self
    }
    /// The action that has focus when the dialog opens. Enter runs the focused button, so this is the one a stray Enter runs:
    /// make it the safe one.
    pub fn default_action(mut self, i: usize) -> Self {
        self.default = i;
        self
    }
    /// The control that opened the dialog, when it does not hold keyboard focus (a mouse press may not give it focus).
    pub fn opener(mut self, id: Id) -> Self {
        self.opener = Some(id);
        self
    }
    /// Takes focus on close when the opener cannot (a disabled Approve): the request's row.
    pub fn fallback(mut self, id: Id) -> Self {
        self.fallback = Some(id);
        self
    }

    pub fn show(self, ctx: &egui::Context, t: &Tokens) -> Outcome {
        let key = self.id.value();
        let area_id = self.id.with("area");
        let layer = egui::LayerId::new(egui::Order::Foreground, area_id);
        let ids: Vec<Id> = (0..self.actions.len())
            .map(|i| action_id(self.id, i))
            .collect();
        let default = ids
            .get(self.default.min(ids.len().saturating_sub(1)))
            .copied()
            .unwrap_or(self.id);
        let frame = EguiTrap::begin(ctx, key, default, self.opener, self.fallback);
        let mut outcome = Outcome::Open;
        if frame.escape {
            outcome = Outcome::Dismissed;
        }
        // Enter runs the focused control only when it is one of the buttons; with focus anywhere else it does nothing.
        if outcome == Outcome::Open && EguiTrap::with(ctx, |tr| tr.is_top(key)) {
            let focused = ctx.memory(|m| m.focused());
            if let Some(i) = ids.iter().position(|id| Some(*id) == focused)
                && ctx.input_mut(|inp| inp.consume_key(Modifiers::NONE, Key::Enter))
            {
                outcome = Outcome::Action(i);
            }
        }

        if t.windows_fluent {
            paint_fluent_scrim(ctx, self.id.with("scrim"));
        } else if t.kde_flat {
            paint_kde_scrim(ctx, self.id.with("scrim"), t);
        } else {
            support::paint_scrim(ctx, self.id.with("scrim"), t);
        }
        let width = overlay_width(ctx.content_rect().width() - 32.0);
        let mut ran = None;
        let area = egui::Area::new(area_id)
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                card(ui, t, width, &self, &ids, &mut ran);
                let me = ui.id();
                support::publish(ui.ctx(), me, accesskit::Role::Dialog, &self.title, |n| {
                    n.set_modal();
                    if !self.body.is_empty() {
                        n.set_description(self.body.as_str());
                    }
                });
            });
        if outcome == Outcome::Open {
            if let Some(i) = ran {
                outcome = Outcome::Action(i);
            } else if !frame.opened {
                let outside = ctx.input(|i| {
                    i.pointer.any_pressed()
                        && i.pointer
                            .interact_pos()
                            .is_some_and(|p| !area.response.rect.contains(p))
                });
                if outside {
                    outcome = Outcome::Dismissed;
                }
            }
        }
        if outcome == Outcome::Open {
            EguiTrap::end(ctx, key, layer, &ids);
        } else {
            EguiTrap::close(ctx, key);
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_alert_shadow_knob_needs_a_glass_base_and_clamps() {
        use crate::motion::{LookKnobs, ShadowKnob, set_look_knobs};
        let ctx = egui::Context::default();
        let glass = Tokens::macos_glass(bevy_ui_core::tokens::Theme::LiquidGlassLight, false);
        let today = alert_shadow();
        assert_eq!(alert_shadow_for(&glass), today);
        let knobs = LookKnobs {
            glass_base: true,
            alert_shadow: Some(ShadowKnob {
                blur: -9.0,
                y: 3.0,
                alpha: 0.5,
            }),
            ..LookKnobs::default()
        };
        set_look_knobs(&ctx, knobs);
        let sh = alert_shadow_for(&glass);
        assert_eq!((sh.blur, sh.offset, sh.color.a()), (0, [0, 3], 128));
        set_look_knobs(
            &ctx,
            LookKnobs {
                glass_base: false,
                ..knobs
            },
        );
        assert_eq!(alert_shadow_for(&glass), today);
    }
}
