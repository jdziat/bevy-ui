//! Toggles, checkboxes, radios and segmented controls (task K1).
//!
//! `Toggle` is stateless: it draws `checked` and the caller flips it when `clicked()`. The whole row (mark and label)
//! is the hit target, at least 24 px tall (44 on request). `Segmented` is a recessed track with a raised `segment`
//! pill under the chosen option.

use crate::button::{
    ControlSize, Look, MIN_TARGET, Motion, State, TOUCH_TARGET, control_h_for, drawn_rect_for,
    paint_ring, publish, radius, record_control, resolve, rgb,
};
use crate::egui::{
    self, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    accesskit,
};
use bevy_ui_core::tokens::{SPACING, Tokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToggleKind {
    Switch,
    Checkbox,
    Radio,
}

impl ToggleKind {
    pub const ALL: [ToggleKind; 3] = [ToggleKind::Switch, ToggleKind::Checkbox, ToggleKind::Radio];

    pub const fn label(self) -> &'static str {
        match self {
            ToggleKind::Switch => "Switch",
            ToggleKind::Checkbox => "Checkbox",
            ToggleKind::Radio => "Radio",
        }
    }

    const fn role(self) -> accesskit::Role {
        match self {
            ToggleKind::Switch => accesskit::Role::Switch,
            ToggleKind::Checkbox => accesskit::Role::CheckBox,
            ToggleKind::Radio => accesskit::Role::RadioButton,
        }
    }

    /// Size of the mark (track, box or ring) in logical pixels.
    const fn mark(self) -> Vec2 {
        match self {
            ToggleKind::Switch => Vec2::new(30.0, 18.0),
            _ => Vec2::new(16.0, 16.0),
        }
    }

    /// `mark` in the GNOME flat pair (`GNOME_SWITCH_W` x `GNOME_SWITCH_H`, a checkbox or radio `GNOME_BOX`).
    const fn mark_gnome(self) -> Vec2 {
        match self {
            ToggleKind::Switch => Vec2::new(GNOME_SWITCH_W, GNOME_SWITCH_H),
            _ => Vec2::new(GNOME_BOX, GNOME_BOX),
        }
    }

    /// `mark` in the Windows Fluent pair (`WINDOWS_SWITCH_W` x `WINDOWS_SWITCH_H`, a checkbox or radio `WINDOWS_BOX`).
    const fn mark_windows(self) -> Vec2 {
        match self {
            ToggleKind::Switch => Vec2::new(WINDOWS_SWITCH_W, WINDOWS_SWITCH_H),
            _ => Vec2::new(WINDOWS_BOX, WINDOWS_BOX),
        }
    }

    /// `mark` in the KDE Breeze pair (`KDE_SWITCH_W` x `KDE_SWITCH_H`, a checkbox or radio `KDE_BOX`).
    const fn mark_kde(self) -> Vec2 {
        match self {
            ToggleKind::Switch => Vec2::new(KDE_SWITCH_W, KDE_SWITCH_H),
            _ => Vec2::new(KDE_BOX, KDE_BOX),
        }
    }

    /// `mark` in the macOS glass pair, where the switch is 38 x 22 (spec 6.4) and a checkbox or radio is 18 x 18.
    const fn mark_glass(self) -> Vec2 {
        match self {
            ToggleKind::Switch => Vec2::new(GLASS_SWITCH_W, GLASS_SWITCH_H),
            _ => Vec2::new(GLASS_BOX, GLASS_BOX),
        }
    }
}

/// The switch of the Windows Fluent pair (spec `g3-windows.md` 2.2): a 40 x 20 track with a 12 px knob, 14 px under the pointer and 17 px
/// wide (14 high) while pressed, 4 px in from the track's edge.
pub const WINDOWS_SWITCH_W: f32 = 40.0;
pub const WINDOWS_SWITCH_H: f32 = 20.0;
pub const WINDOWS_KNOB: f32 = 12.0;
pub const WINDOWS_KNOB_HOVER: f32 = 14.0;
pub const WINDOWS_KNOB_PRESSED_W: f32 = 17.0;
pub const WINDOWS_KNOB_INSET: f32 = 4.0;
/// The checkbox and the radio of the Windows Fluent pair (spec 6.5): 20 px, the checkbox with radius 4, the radio a circle with an 8 px dot.
pub const WINDOWS_BOX: f32 = 20.0;
pub const WINDOWS_BOX_RADIUS: u8 = 4;
pub const WINDOWS_DOT: f32 = 8.0;

/// The switch of the KDE Breeze pair (spec `g4-kde.md` 6.2): a 38 x 20 track with a 14 px knob, 3 px in from the track's edge.
pub const KDE_SWITCH_W: f32 = 38.0;
pub const KDE_SWITCH_H: f32 = 20.0;
pub const KDE_KNOB: f32 = 14.0;
/// The checkbox and the radio of the KDE Breeze pair: 20 px (Breeze `CheckBox_Size`), the checkbox with radius 3, the radio a circle
/// with an 8 px dot, both with a 1 px frame.
pub const KDE_BOX: f32 = 20.0;
pub const KDE_BOX_RADIUS: u8 = 3;
pub const KDE_DOT: f32 = 8.0;
/// The knob of an off KDE switch (spec 6.2: `#fcfcfc`), 3.4:1 on the off track in both themes.
pub const KDE_KNOB_OFF: bevy_ui_core::tokens::Rgb = [0xfc, 0xfc, 0xfc];

/// The switch of the GNOME flat pair (spec `g2-gnome.md` 6.2): a 46 x 26 track with a 20 px white knob, 3 px in from the track's edge.
pub const GNOME_SWITCH_W: f32 = 46.0;
pub const GNOME_SWITCH_H: f32 = 26.0;
pub const GNOME_KNOB: f32 = 20.0;
/// The checkbox and the radio of the GNOME flat pair: 20 px, the checkbox with radius 4, the radio a circle with an 8 px white dot.
pub const GNOME_BOX: f32 = 20.0;
pub const GNOME_BOX_RADIUS: u8 = 4;
pub const GNOME_DOT: f32 = 8.0;

/// The switch of the macOS glass pair: a 38 x 22 track with an 18 px knob (spec 6.4), 2 px in from the track's edge.
pub const GLASS_SWITCH_W: f32 = 38.0;
pub const GLASS_SWITCH_H: f32 = 22.0;
pub const GLASS_KNOB: f32 = 18.0;
/// The checkbox and the radio of the glass pair: 18 px, the checkbox with radius 4, the radio a circle with an 8 px white dot.
pub const GLASS_BOX: f32 = 18.0;
pub const GLASS_BOX_RADIUS: u8 = 4;
pub const GLASS_DOT: f32 = 8.0;
/// The colour of every off mark of the glass pair (the system fill grey, `#787880`) and how much of it shows: 0.32 dark and 0.16
/// light would be the stock values, but over the pane they are only 1.48:1 (dark) and 1.21:1 (light) against the ground, under the
/// 1.6:1 a switch needs to read. 0.42 and 0.39 are the least that reach 1.6:1 against the pane and the card (1.65 and 1.61 dark,
/// 1.60 and 1.60 light, against the dark sidebar 1.64, the light sidebar fill 1.56).
pub const GLASS_OFF_RGB: bevy_ui_core::tokens::Rgb = [0x78, 0x78, 0x80];
pub const GLASS_OFF_ALPHA_DARK: f32 = 0.42;
pub const GLASS_OFF_ALPHA_LIGHT: f32 = 0.39;
/// The hairline round an off mark: white 10 percent (dark) or black 10 percent (light).
pub const GLASS_OFF_HAIRLINE: f32 = 0.10;
/// The on track of the glass switch: the system green, dark and light.
pub const GLASS_ON_DARK: bevy_ui_core::tokens::Rgb = [0x30, 0xd1, 0x58];
pub const GLASS_ON_LIGHT: bevy_ui_core::tokens::Rgb = [0x34, 0xc7, 0x59];

/// The on track colour of the glass switch in `state`: the system green, 6 percent lighter at hover and 10 percent darker pressed.
pub fn glass_on_track(t: &Tokens, state: State) -> bevy_ui_core::tokens::Rgb {
    let base = if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
        GLASS_ON_DARK
    } else {
        GLASS_ON_LIGHT
    };
    match state {
        State::Hover => crate::button::lerp(base, [255; 3], crate::button::GLASS_HOVER_STEP),
        State::Pressed => crate::button::lerp(base, [0; 3], crate::button::GLASS_PRESS_STEP),
        _ => base,
    }
}

/// The off track of the glass switch, and the off box of a checkbox and a radio, as a layer over their ground: `#787880` at
/// `GLASS_OFF_ALPHA_DARK` or `GLASS_OFF_ALPHA_LIGHT`, one hover step stronger under the pointer.
pub fn glass_off_track(t: &Tokens, state: State) -> crate::button::Layer {
    let base = (
        GLASS_OFF_RGB,
        if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
            GLASS_OFF_ALPHA_DARK
        } else {
            GLASS_OFF_ALPHA_LIGHT
        },
    );
    let ink = if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
        [255; 3]
    } else {
        [0; 3]
    };
    match state {
        State::Hover | State::Pressed => {
            crate::button::stack(&[base, (ink, crate::button::GLASS_HOVER_STEP)])
        }
        _ => base,
    }
}

/// The hairline of an off mark of the glass pair (spec 1.8): white or black at `GLASS_OFF_HAIRLINE`.
pub fn glass_off_hairline(t: &Tokens) -> crate::button::Layer {
    (
        if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
            [255; 3]
        } else {
            [0; 3]
        },
        GLASS_OFF_HAIRLINE,
    )
}

/// The on fill of a glass checkbox and radio: the accent, 6 percent lighter at hover and 10 percent darker pressed (the white tick
/// on it is a graphic, 3:1 or better).
pub fn glass_box_on(t: &Tokens, state: State) -> bevy_ui_core::tokens::Rgb {
    match state {
        State::Hover => crate::button::lerp(t.accent, [255; 3], crate::button::GLASS_HOVER_STEP),
        State::Pressed => crate::button::lerp(t.accent, [0; 3], crate::button::GLASS_PRESS_STEP),
        _ => t.accent,
    }
}

/// The track of a glass segmented control (spec 4.4, white 6 percent or black 5 percent): the unselected segments sit on it,
/// transparent, and the chosen one is raised.
pub fn glass_segment_track(t: &Tokens) -> crate::button::Layer {
    if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
        ([255; 3], 0.06)
    } else {
        ([0; 3], 0.05)
    }
}

/// The colours of the mark (switch track, box, ring): `fill` is the track or box, `text` the knob, tick or dot on it,
/// `edge` the control edge (3:1 on every surface). `Focus` and `Busy` draw as rest; the ring is separate.
pub fn look(t: &Tokens, checked: bool, state: State) -> Look {
    if t.macos_glass {
        return glass_look(t, checked, state);
    }
    if t.gnome_flat {
        return gnome_look(t, checked, state);
    }
    if t.windows_fluent {
        return windows_look(t, checked, state);
    }
    if t.kde_flat {
        return kde_look(t, checked, state);
    }
    match (checked, state) {
        (false, State::Disabled) => Look {
            fill: Some(t.input),
            text: t.text_dim,
            edge: Some(t.border),
        },
        (true, State::Disabled) => Look {
            fill: Some(t.text_dim),
            text: t.card,
            edge: Some(t.border),
        },
        (false, s) => Look {
            fill: Some(match s {
                State::Hover => t.hover,
                State::Pressed => t.segment,
                _ => t.input,
            }),
            text: t.text_dim,
            edge: Some(t.border),
        },
        (true, s) => {
            let k = match s {
                State::Hover => 0.12,
                State::Pressed => 0.26,
                _ => 0.0,
            };
            let fill = if k == 0.0 {
                t.accent
            } else {
                crate::button::primary_fill(t, k)
            };
            Look {
                fill: Some(fill),
                text: t.on_accent,
                edge: Some(fill),
            }
        }
    }
}

/// The KDE switch (spec `g4-kde.md` 6.2): the on track is the accent (1.8), the off track 1.15, the off knob `#fcfcfc`. Breeze's two
/// tracks are close in colour, so the pair draws the 3:1 rule with what it has: the off track is 3:1 on every surface (1.15), the on
/// track has a 1 px edge in the accent as a graphic (`accent_mark`, 3:1 on every surface), and the on knob is the dark ink (1.10,
/// 6.4:1 on the accent) where `#fcfcfc` is 2.3:1. `fill` is the track, `text` the knob, `edge` the 1 px edge (the on track only).
/// Hover darkens the off track 4 percent and lightens the accent 10; pressed 8 and darkens it 12; a disabled switch is the same at 0.5.
pub fn kde_look(t: &Tokens, checked: bool, state: State) -> Look {
    let rest = if checked { t.accent } else { t.border };
    let (fill, knob) = if checked {
        (
            match state {
                State::Hover => crate::button::lerp(rest, [255; 3], 0.10),
                State::Pressed => crate::button::lerp(rest, [0; 3], 0.12),
                _ => rest,
            },
            t.on_accent,
        )
    } else {
        (
            match state {
                State::Hover => crate::button::lerp(rest, [0; 3], 0.04),
                State::Pressed => crate::button::lerp(rest, [0; 3], 0.08),
                _ => rest,
            },
            KDE_KNOB_OFF,
        )
    };
    let edge = checked.then(|| crate::button::accent_mark(t, t.accent));
    if state == State::Disabled {
        let fill = crate::button::lerp(t.panel_top, rest, crate::button::KDE_DISABLED_ALPHA);
        return Look {
            fill: Some(fill),
            text: crate::button::kde_disabled_on(fill, knob, t.text),
            edge: edge
                .map(|e| crate::button::lerp(t.panel_top, e, crate::button::KDE_DISABLED_ALPHA)),
        };
    }
    Look {
        fill: Some(fill),
        text: knob,
        edge,
    }
}

/// The KDE checkbox and radio (spec 6 and the switch above): off is the field fill with a 1 px frame in the control edge (1.15, 3:1);
/// on is the accent with a 1 px accent-as-graphic edge and the dark ink (1.10) as the tick or dot. A disabled box is the same at 0.5.
pub fn kde_box_look(t: &Tokens, checked: bool, state: State) -> Look {
    let (fill, text, edge) = if checked {
        let fill = match state {
            State::Hover => crate::button::lerp(t.accent, [255; 3], 0.10),
            State::Pressed => crate::button::lerp(t.accent, [0; 3], 0.12),
            _ => t.accent,
        };
        (fill, t.on_accent, crate::button::accent_mark(t, t.accent))
    } else {
        let fill = match state {
            State::Hover => crate::button::lerp(t.input, t.accent, crate::button::KDE_HOVER_TINT),
            State::Pressed => {
                crate::button::lerp(t.input, t.accent, crate::button::KDE_PRESSED_TINT)
            }
            _ => t.input,
        };
        (fill, t.on_accent, t.border)
    };
    if state == State::Disabled {
        let a = crate::button::KDE_DISABLED_ALPHA;
        let fill = crate::button::lerp(t.panel_top, if checked { t.accent } else { t.input }, a);
        return Look {
            fill: Some(fill),
            text: crate::button::kde_disabled_on(fill, t.on_accent, t.text),
            edge: Some(crate::button::lerp(t.panel_top, edge, a)),
        };
    }
    Look {
        fill: Some(fill),
        text,
        edge: Some(edge),
    }
}

/// The mark of the GNOME flat pair (spec 6.2): the on track is the accent (1.8), the off track and box the edge colour (1.15, 3:1 on
/// every surface), the knob, tick and dot white, and nothing has a stroke. Hover and pressed move a fill 8 and 16 percent towards the
/// text colour of the off track and towards black on the accent; a disabled mark is the same at 0.5 over the pane.
pub fn gnome_look(t: &Tokens, checked: bool, state: State) -> Look {
    let white: bevy_ui_core::tokens::Rgb = [255; 3];
    let rest = if checked { t.accent } else { t.border };
    let fill = match state {
        State::Hover => crate::button::lerp(rest, if checked { white } else { t.text }, 0.08),
        State::Pressed => crate::button::lerp(rest, [0; 3], 0.16),
        _ => rest,
    };
    if state == State::Disabled {
        return Look {
            fill: Some(crate::button::lerp(
                t.panel_top,
                rest,
                crate::button::GNOME_DISABLED_ALPHA,
            )),
            text: white,
            edge: None,
        };
    }
    Look {
        fill: Some(fill),
        text: white,
        edge: None,
    }
}

/// The mark of the Windows Fluent pair (spec `g3-windows.md` 5.5, 6.5): on is the accent (0.9 and 0.8 of it over the layer on hover and
/// pressed, 1.7) with its ink (1.6) as the knob, tick or dot and no edge; off is no fill, the strong stroke (1.13) as the edge and the
/// primary text (1.8) as the knob. A disabled mark is the same at 0.36 over the layer (1.11).
pub fn windows_look(t: &Tokens, checked: bool, state: State) -> Look {
    let ground = t.panel_top;
    if state == State::Disabled {
        let k = crate::button::WINDOWS_DISABLED_TEXT;
        return if checked {
            let fill = crate::button::lerp(ground, t.accent, k);
            Look {
                fill: Some(fill),
                text: crate::button::lerp(fill, t.on_accent, k.max(0.5)),
                edge: None,
            }
        } else {
            Look {
                fill: None,
                text: crate::button::lerp(ground, t.text, k),
                edge: Some(crate::button::lerp(ground, t.border, k)),
            }
        };
    }
    if checked {
        let fill = match state {
            State::Hover => crate::button::lerp(ground, t.accent, 0.9),
            State::Pressed => crate::button::lerp(ground, t.accent, 0.8),
            _ => t.accent,
        };
        Look {
            fill: Some(fill),
            text: t.on_accent,
            edge: None,
        }
    } else {
        Look {
            fill: None,
            text: t.text,
            edge: Some(t.border),
        }
    }
}

/// The switch of the glass pair: the track is `fill` (the on green, or the off layer over the pane), `text` the knob (white), `edge`
/// the hairline of an off track (spec 6.4; the on track has none). A disabled switch is the same at 35 percent or more.
fn glass_look(t: &Tokens, checked: bool, state: State) -> Look {
    let knob = [255; 3];
    if checked {
        let fill = glass_on_track(t, state);
        let fill = if state == State::Disabled {
            crate::button::lerp(t.panel_top, fill, crate::button::glass_disabled_alpha(t))
        } else {
            fill
        };
        Look {
            fill: Some(fill),
            text: knob,
            edge: None,
        }
    } else {
        let fill = crate::button::over(glass_off_track(t, state), t.panel_top);
        Look {
            fill: Some(fill),
            text: knob,
            edge: Some(crate::button::over(glass_off_hairline(t), fill)),
        }
    }
}

/// `look` for a toggle on `ctx`: the on state takes the skin's accent (`theme::skin_accent_in`) with hover and pressed steps from
/// `button::skin_accent_look`; the off state and the disabled ones are `look`.
pub fn look_in(ctx: &egui::Context, t: &Tokens, checked: bool, state: State) -> Look {
    let s = crate::theme::skinned(ctx, t);
    // The KDE pair takes the skin look too: its accent is the token's own, and #3daee9 is 2.4:1 as an edge on a light surface.
    if checked && state != State::Disabled && s.accent != t.accent && !t.kde_flat {
        // The fill is the exact accent; the edge is the accent as a graphic (3:1 on every surface, a lighter step of the GNOME blue
        // on a dark card).
        let mut lk = crate::button::skin_accent_look(s.accent, state);
        lk.edge = lk.fill.map(|f| crate::button::accent_mark(&s, f));
        lk
    } else {
        look(t, checked, state)
    }
}

/// The radio's mark: the recessed well of an unchosen toggle, with the chosen one marked by an accent dot (and an accent edge), not a
/// filled disc with a dot cut into it. Text (the dot) is the accent, 4.5:1 on every surface.
pub fn radio_look(t: &Tokens, checked: bool, state: State) -> Look {
    let base = look(t, false, state);
    if !checked {
        return base;
    }
    let disabled = state == State::Disabled;
    Look {
        fill: base.fill,
        text: if disabled { t.text_dim } else { t.accent },
        edge: Some(if disabled { t.border } else { t.accent }),
    }
}

/// The label colour beside a mark: the text, dimmed when disabled (still 4.5:1 on every surface).
pub fn label_color(t: &Tokens, state: State) -> bevy_ui_core::tokens::Rgb {
    if state == State::Disabled {
        t.text_dim
    } else {
        t.text
    }
}

/// One switch, checkbox or radio with its label.
pub struct Toggle<'a> {
    kind: ToggleKind,
    checked: bool,
    label: &'a str,
    enabled: bool,
    touch: bool,
    forced: Option<State>,
    salt: Option<egui::Id>,
    size: ControlSize,
    /// The words drawn beside the mark when they are not the label (a Fluent ToggleSwitch says "On" or "Off"); the label stays its name.
    shown: Option<&'a str>,
    /// Draw the mark alone (no words, no gap after it); the label stays the accessible name.
    bare: bool,
}

impl<'a> Toggle<'a> {
    pub fn new(kind: ToggleKind, checked: bool, label: &'a str) -> Self {
        debug_assert!(
            !label.trim().is_empty(),
            "a toggle needs a label for a reader"
        );
        Toggle {
            kind,
            checked,
            label,
            enabled: true,
            touch: false,
            forced: None,
            salt: None,
            size: ControlSize::Regular,
            shown: None,
            bare: false,
        }
    }

    /// Draw `words` beside the mark in place of the label (which stays the accessible name): the row that holds the toggle already
    /// says what it is, as a Windows SettingsCard does, so the toggle says its state.
    pub fn shown_as(mut self, words: &'a str) -> Self {
        self.shown = Some(words);
        self
    }

    /// Draw the mark alone, with no words beside it: the row that holds the toggle already says what it is, as an `AdwSwitchRow` does
    /// (a bare 46 x 26 switch at the right of its title). The label stays the accessible name.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    pub fn switch(checked: bool, label: &'a str) -> Self {
        Toggle::new(ToggleKind::Switch, checked, label)
    }

    pub fn checkbox(checked: bool, label: &'a str) -> Self {
        Toggle::new(ToggleKind::Checkbox, checked, label)
    }

    /// A radio: `selected` is whether this one is the chosen of its group.
    pub fn radio(selected: bool, label: &'a str) -> Self {
        Toggle::new(ToggleKind::Radio, selected, label)
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn touch(mut self, touch: bool) -> Self {
        self.touch = touch;
        self
    }

    /// The control size (`ControlSize`): Regular unless said. Large gives the row the Large slot (28 in the macOS glass pair); the
    /// mark itself keeps its own size (the switch is 38 x 22, a checkbox and a radio 18).
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn state(mut self, state: State) -> Self {
        self.forced = Some(state);
        self
    }

    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.salt = Some(egui::Id::new(salt));
        self
    }

    /// Draw and sense. `clicked()` on the response means the caller should flip the value (or choose this radio).
    pub fn show(self, ui: &mut Ui, t: &Tokens, motion: Motion) -> Response {
        let enabled = self.enabled && self.forced != Some(State::Disabled);
        let gap = SPACING[1];
        let glass = t.macos_glass;
        let gnome = t.gnome_flat;
        let windows = t.windows_fluent;
        let kde = t.kde_flat;
        let mark = if t.macos_glass {
            self.kind.mark_glass()
        } else if kde {
            self.kind.mark_kde()
        } else if gnome {
            self.kind.mark_gnome()
        } else if windows {
            self.kind.mark_windows()
        } else {
            self.kind.mark()
        };
        let font = FontId::proportional(crate::theme::sizes(ui.ctx()).body);
        let mut wrapped = false;
        let words = if self.bare {
            ""
        } else {
            self.shown.unwrap_or(self.label)
        };
        let mut galley = ui
            .painter()
            .layout_no_wrap(words.to_string(), font.clone(), rgb(t.text));
        // A label longer than the room it has wraps to a second line instead of pushing the control past its column (a skin with a
        // 15 px body made "Keep job job-alpha-1 on build-box-01" wider than a 390 px page). A row with almost no room left keeps
        // the one line: wrapping there would make a tall sliver.
        let room = ui.available_width() - mark.x - gap - SPACING[0];
        if room.is_finite() && room >= WRAP_MIN_ROOM && galley.size().x > room {
            galley = ui
                .painter()
                .layout(words.to_string(), font, rgb(t.text), room);
            wrapped = true;
        }
        let mut h = if self.touch { TOUCH_TARGET } else { MIN_TARGET }.max(mark.y + 6.0);
        if self.size == ControlSize::Large && glass {
            h = h.max(control_h_for(ui.ctx(), ControlSize::Large));
        }
        if wrapped {
            h = h.max(galley.size().y + 8.0);
        }
        let size = if self.bare {
            Vec2::new(mark.x, h)
        } else {
            Vec2::new(mark.x + gap + galley.size().x + SPACING[0], h)
        };
        let (id, rect) = ui.allocate_space(size);
        let id = self.salt.map_or(id, |s| ui.make_persistent_id(s));
        let resp = ui.interact(
            rect,
            id,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let r = resolve(&resp, enabled, false, self.forced);
        let lk = if self.kind == ToggleKind::Radio {
            radio_look(&crate::theme::skinned(ui.ctx(), t), self.checked, r.state)
        } else {
            look_in(ui.ctx(), t, self.checked, r.state)
        };
        let mark_rect =
            Rect::from_min_size(Pos2::new(rect.min.x, rect.center().y - mark.y / 2.0), mark);
        let corner = match self.kind {
            ToggleKind::Checkbox => CornerRadius::same(4),
            _ => CornerRadius::same((mark.y / 2.0) as u8),
        };
        if ui.is_rect_visible(rect) && glass {
            match self.kind {
                ToggleKind::Switch => {
                    // The knob slides and the track changes colour over 200 ms, eased out; at once under reduced motion and in a capture.
                    let p = if motion.plays() && self.forced.is_none() {
                        crate::motion::animate(
                            ui.ctx(),
                            id.with("knob"),
                            if self.checked { 1.0 } else { 0.0 },
                            Motion::ease_out_200(),
                        )
                    } else {
                        f32::from(self.checked)
                    };
                    paint_glass_switch(ui, t, mark_rect, self.checked, p, r.state)
                }
                kind => paint_glass_box(ui, t, mark_rect, kind, self.checked, r.state),
            }
            ui.painter().galley(
                Pos2::new(
                    mark_rect.max.x + gap,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley.clone(),
                rgb(label_color(t, r.state)),
            );
            if r.ring {
                paint_ring(ui, mark_rect, t, corner);
            }
        } else if ui.is_rect_visible(rect) && gnome {
            match self.kind {
                ToggleKind::Switch => {
                    let p = if motion.plays() && self.forced.is_none() {
                        crate::motion::animate(
                            ui.ctx(),
                            id.with("knob"),
                            if self.checked { 1.0 } else { 0.0 },
                            Motion::ease_out_200(),
                        )
                    } else {
                        f32::from(self.checked)
                    };
                    paint_gnome_switch(ui, t, mark_rect, self.checked, p, r.state);
                }
                kind => paint_gnome_box(ui, t, mark_rect, kind, self.checked, r.state),
            }
            ui.painter().galley(
                Pos2::new(
                    mark_rect.max.x + gap,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley.clone(),
                rgb(label_color(t, r.state)),
            );
            if r.ring {
                let ring_corner = match self.kind {
                    ToggleKind::Checkbox => CornerRadius::same(GNOME_BOX_RADIUS),
                    _ => CornerRadius::same((mark.y / 2.0) as u8),
                };
                paint_ring(ui, mark_rect, t, ring_corner);
            }
        } else if ui.is_rect_visible(rect) && kde {
            match self.kind {
                ToggleKind::Switch => {
                    // The knob slides and the track changes colour over 150 ms (spec 6.2, 8.1); at once under reduced motion and in a capture.
                    let p = if motion.plays() && self.forced.is_none() {
                        crate::motion::animate(
                            ui.ctx(),
                            id.with("knob"),
                            if self.checked { 1.0 } else { 0.0 },
                            crate::button::kde_hover_150(),
                        )
                    } else {
                        f32::from(self.checked)
                    };
                    paint_kde_switch(ui, t, mark_rect, self.checked, p, r.state);
                }
                kind => paint_kde_box(ui, t, mark_rect, kind, self.checked, r.state),
            }
            ui.painter().galley(
                Pos2::new(
                    mark_rect.max.x + gap,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley.clone(),
                rgb(label_color(t, r.state)),
            );
            if r.ring {
                let ring_corner = match self.kind {
                    ToggleKind::Checkbox => CornerRadius::same(KDE_BOX_RADIUS),
                    _ => CornerRadius::same((mark.y / 2.0) as u8),
                };
                paint_ring(ui, mark_rect, t, ring_corner);
            }
        } else if ui.is_rect_visible(rect) && windows {
            match self.kind {
                ToggleKind::Switch => {
                    let p = if motion.plays() && self.forced.is_none() {
                        crate::motion::animate(
                            ui.ctx(),
                            id.with("knob"),
                            if self.checked { 1.0 } else { 0.0 },
                            Motion::ease_out_200(),
                        )
                    } else {
                        f32::from(self.checked)
                    };
                    paint_windows_switch(ui, t, mark_rect, self.checked, p, r.state);
                }
                kind => paint_windows_box(ui, t, mark_rect, kind, self.checked, r.state),
            }
            ui.painter().galley(
                Pos2::new(
                    mark_rect.max.x + gap,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley.clone(),
                rgb(label_color(t, r.state)),
            );
            if r.ring {
                let ring_corner = match self.kind {
                    ToggleKind::Checkbox => CornerRadius::same(WINDOWS_BOX_RADIUS),
                    _ => CornerRadius::same((mark.y / 2.0) as u8),
                };
                paint_ring(ui, mark_rect, t, ring_corner);
            }
        } else if ui.is_rect_visible(rect) {
            let p = ui.painter();
            p.rect_filled(mark_rect, corner, rgb(lk.fill.unwrap_or(t.input)));
            // A focused radio draws the ring and the dot, not the edge as well: ring, edge and dot were three concentric rings.
            let edge = if r.ring && self.kind == ToggleKind::Radio {
                None
            } else {
                lk.edge
            };
            if let Some(e) = edge {
                p.rect_stroke(
                    mark_rect,
                    corner,
                    Stroke::new(1.0, rgb(e)),
                    StrokeKind::Inside,
                );
            }
            let ink = rgb(lk.text);
            let c = mark_rect.center();
            match self.kind {
                ToggleKind::Switch => {
                    let x = if self.checked {
                        mark_rect.max.x - 9.0
                    } else {
                        mark_rect.min.x + 9.0
                    };
                    p.circle_filled(Pos2::new(x, c.y), 5.5, ink);
                }
                ToggleKind::Checkbox if self.checked => {
                    // The check mark is the icon font's (one weight with every other icon), 10 px of ink in the 18 px box.
                    crate::icons::paint_fixed(
                        p,
                        crate::icons::Icon::Check,
                        c,
                        crate::icons::em_for_ink(crate::icons::Icon::Check, 10.0),
                        ink,
                    );
                }
                ToggleKind::Radio if self.checked => {
                    p.circle_filled(c, 4.0, ink);
                }
                _ => {}
            }
            p.galley(
                Pos2::new(
                    mark_rect.max.x + gap,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                rgb(label_color(t, r.state)),
            );
            if r.ring {
                paint_ring(ui, mark_rect, t, corner);
            }
        }
        let checked = self.checked;
        publish(
            ui,
            &resp,
            self.kind.role(),
            self.label,
            enabled,
            false,
            |n| {
                n.set_toggled(if checked {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                });
            },
        );
        let mut resp = resp;
        if resp.clicked() {
            resp.mark_changed();
        }
        resp
    }
}

/// Paint the KDE switch into `track` (38 x 20): the track (the accent when on, the off colour otherwise, mixed while the knob slides),
/// its 1 px edge (the accent as a graphic, fading in with the on track) and the 14 px knob 3 px in from the edge.
fn paint_kde_switch(ui: &Ui, t: &Tokens, track: Rect, checked: bool, p_on: f32, state: State) {
    let p = ui.painter();
    let k = p_on.clamp(0.0, 1.0);
    let corner = CornerRadius::same((track.height() / 2.0) as u8);
    let off = kde_look(t, false, state);
    let on = kde_look(t, true, state);
    let fill = crate::button::lerp(off.fill.unwrap_or(t.border), on.fill.unwrap_or(t.accent), k);
    p.rect_filled(track, corner, rgb(fill));
    let edge = crate::button::lerp(fill, on.edge.unwrap_or(fill), k);
    p.rect_stroke(
        track,
        corner,
        Stroke::new(1.0, rgb(edge)),
        StrokeKind::Inside,
    );
    record_control(
        ui.ctx(),
        if checked { "toggle-on" } else { "toggle-off" },
        track,
    );
    let inset = (track.height() - KDE_KNOB) / 2.0;
    let x0 = track.min.x + inset + KDE_KNOB / 2.0;
    let x1 = track.max.x - inset - KDE_KNOB / 2.0;
    let knob = crate::button::lerp(off.text, on.text, k);
    let c = Pos2::new(x0 + (x1 - x0) * k, track.center().y);
    p.circle_filled(c, KDE_KNOB / 2.0, rgb(knob));
    record_control(
        ui.ctx(),
        "toggle-knob",
        Rect::from_center_size(c, Vec2::splat(KDE_KNOB)),
    );
}

/// Paint the KDE checkbox or radio into `mark` (20 x 20): the box fill and its 1 px edge, then the tick or the 8 px dot in the dark ink.
fn paint_kde_box(ui: &Ui, t: &Tokens, mark: Rect, kind: ToggleKind, checked: bool, state: State) {
    let p = ui.painter();
    let radius = if kind == ToggleKind::Radio {
        (mark.height() / 2.0) as u8
    } else {
        KDE_BOX_RADIUS
    };
    let corner = CornerRadius::same(radius);
    let lk = kde_box_look(t, checked, state);
    p.rect_filled(mark, corner, rgb(lk.fill.unwrap_or(t.input)));
    if let Some(e) = lk.edge {
        p.rect_stroke(mark, corner, Stroke::new(1.0, rgb(e)), StrokeKind::Inside);
    }
    let name = match (kind, checked) {
        (ToggleKind::Radio, true) => "radio-on",
        (ToggleKind::Radio, false) => "radio-off",
        (_, true) => "checkbox-on",
        (_, false) => "checkbox-off",
    };
    record_control(ui.ctx(), name, mark);
    if checked {
        let ink = rgb(lk.text);
        let c = mark.center();
        if kind == ToggleKind::Radio {
            p.circle_filled(c, KDE_DOT / 2.0, ink);
        } else {
            let s = Stroke::new(2.0, ink);
            p.line_segment([c + Vec2::new(-4.5, 0.5), c + Vec2::new(-1.5, 3.5)], s);
            p.line_segment([c + Vec2::new(-1.5, 3.5), c + Vec2::new(4.5, -3.5)], s);
        }
    }
}

/// Paint the Windows Fluent switch into `track` (40 x 20): the track (the accent when on, a 1 px strong stroke and no fill when off,
/// mixed while the knob slides) and the knob (12 px, 14 under the pointer, 17 wide pressed) 4 px in from the edge.
fn paint_windows_switch(ui: &Ui, t: &Tokens, track: Rect, checked: bool, p_on: f32, state: State) {
    let p = ui.painter();
    let k = p_on.clamp(0.0, 1.0);
    let corner = CornerRadius::same((track.height() / 2.0) as u8);
    let off = windows_look(t, false, state);
    let on = windows_look(t, true, state);
    let on_fill = on.fill.unwrap_or(t.accent);
    if k > 0.0 {
        p.rect_filled(
            track,
            corner,
            rgb(crate::button::lerp(t.panel_top, on_fill, k)),
        );
    }
    if k < 1.0 {
        let edge = off.edge.unwrap_or(t.border);
        p.rect_stroke(
            track,
            corner,
            Stroke::new(1.0, rgb(crate::button::lerp(edge, on_fill, k))),
            StrokeKind::Inside,
        );
    }
    record_control(
        ui.ctx(),
        if checked { "toggle-on" } else { "toggle-off" },
        track,
    );
    let (w, h) = match state {
        State::Hover => (WINDOWS_KNOB_HOVER, WINDOWS_KNOB_HOVER),
        State::Pressed => (WINDOWS_KNOB_PRESSED_W, WINDOWS_KNOB_HOVER),
        _ => (WINDOWS_KNOB, WINDOWS_KNOB),
    };
    let x0 = track.min.x + WINDOWS_KNOB_INSET + w / 2.0;
    let x1 = track.max.x - WINDOWS_KNOB_INSET - w / 2.0;
    let knob = crate::button::lerp(off.text, on.text, k);
    let knob_rect = Rect::from_center_size(
        Pos2::new(x0 + (x1 - x0) * k, track.center().y),
        Vec2::new(w, h),
    );
    p.rect_filled(knob_rect, CornerRadius::same((h / 2.0) as u8), rgb(knob));
    record_control(ui.ctx(), "toggle-knob", knob_rect);
}

/// Paint the Windows Fluent checkbox or radio into `mark` (20 x 20): the accent with a tick or an 8 px dot in its ink when on, no fill
/// and the 1 px strong stroke when off.
fn paint_windows_box(
    ui: &Ui,
    t: &Tokens,
    mark: Rect,
    kind: ToggleKind,
    checked: bool,
    state: State,
) {
    let p = ui.painter();
    let radius = if kind == ToggleKind::Radio {
        (mark.height() / 2.0) as u8
    } else {
        WINDOWS_BOX_RADIUS
    };
    let corner = CornerRadius::same(radius);
    let lk = windows_look(t, checked, state);
    if let Some(f) = lk.fill {
        p.rect_filled(mark, corner, rgb(f));
    }
    if let Some(e) = lk.edge {
        p.rect_stroke(mark, corner, Stroke::new(1.0, rgb(e)), StrokeKind::Inside);
    }
    let name = match (kind, checked) {
        (ToggleKind::Radio, true) => "radio-on",
        (ToggleKind::Radio, false) => "radio-off",
        (_, true) => "checkbox-on",
        (_, false) => "checkbox-off",
    };
    record_control(ui.ctx(), name, mark);
    if checked {
        let ink = rgb(lk.text);
        let c = mark.center();
        if kind == ToggleKind::Radio {
            p.circle_filled(c, WINDOWS_DOT / 2.0, ink);
        } else {
            let s = Stroke::new(2.0, ink);
            p.line_segment([c + Vec2::new(-4.5, 0.5), c + Vec2::new(-1.5, 3.5)], s);
            p.line_segment([c + Vec2::new(-1.5, 3.5), c + Vec2::new(4.5, -3.5)], s);
        }
    }
}

/// Paint the GNOME switch into `track` (46 x 26): the track (the accent when on, the off colour otherwise, mixed while the knob
/// slides) and the white 20 px knob 3 px in from the edge. No stroke.
fn paint_gnome_switch(ui: &Ui, t: &Tokens, track: Rect, checked: bool, p_on: f32, state: State) {
    let p = ui.painter();
    let corner = CornerRadius::same((track.height() / 2.0) as u8);
    let off = gnome_look(t, false, state).fill.unwrap_or(t.border);
    let on = gnome_look(t, true, state).fill.unwrap_or(t.accent);
    let fill = crate::button::lerp(off, on, p_on.clamp(0.0, 1.0));
    p.rect_filled(track, corner, rgb(fill));
    record_control(
        ui.ctx(),
        if checked { "toggle-on" } else { "toggle-off" },
        track,
    );
    let inset = (track.height() - GNOME_KNOB) / 2.0;
    let (x0, x1) = (
        track.min.x + inset + GNOME_KNOB / 2.0,
        track.max.x - inset - GNOME_KNOB / 2.0,
    );
    let cx = x0 + (x1 - x0) * p_on.clamp(0.0, 1.0);
    p.circle_filled(
        Pos2::new(cx, track.center().y),
        GNOME_KNOB / 2.0,
        egui::Color32::WHITE,
    );
}

/// The width of the edge of an unchecked GNOME checkbox or radio (spec `g2-gnome.md` 6.2).
pub const GNOME_BOX_EDGE_W: f32 = 1.5;

/// The edge of an unchecked GNOME checkbox or radio: the 3:1 off colour (1.15 is `border`), 8 percent towards the text at hover, 16
/// towards black pressed, and at 0.5 over the pane when disabled.
pub fn gnome_box_edge(t: &Tokens, state: State) -> bevy_ui_core::tokens::Rgb {
    match state {
        State::Hover => crate::button::lerp(t.border, t.text, 0.08),
        State::Pressed => crate::button::lerp(t.border, [0; 3], 0.16),
        State::Disabled => {
            crate::button::lerp(t.panel_top, t.border, crate::button::GNOME_DISABLED_ALPHA)
        }
        _ => t.border,
    }
}

/// Paint the GNOME checkbox or radio into `mark` (20 x 20): the accent with a white tick or an 8 px dot when on, a hollow field-fill
/// box with a 1.5 px edge when off (the only stroke on a control in the pair).
fn paint_gnome_box(ui: &Ui, t: &Tokens, mark: Rect, kind: ToggleKind, checked: bool, state: State) {
    let p = ui.painter();
    let radius = if kind == ToggleKind::Radio {
        (mark.height() / 2.0) as u8
    } else {
        GNOME_BOX_RADIUS
    };
    let corner = CornerRadius::same(radius);
    if checked {
        p.rect_filled(
            mark,
            corner,
            rgb(gnome_look(t, true, state).fill.unwrap_or(t.accent)),
        );
    } else {
        // Unchecked is HOLLOW (spec `g2-gnome.md` 6.2): the field fill with a 1.5 px edge in the 3:1 off colour (1.15), so it never
        // reads as a checked or disabled square. The one place the pair has a stroke on a control.
        let edge = gnome_box_edge(t, state);
        p.rect_filled(mark, corner, rgb(t.input));
        p.rect_stroke(
            mark,
            corner,
            Stroke::new(GNOME_BOX_EDGE_W, rgb(edge)),
            egui::StrokeKind::Inside,
        );
    }
    let name = match (kind, checked) {
        (ToggleKind::Radio, true) => "radio-on",
        (ToggleKind::Radio, false) => "radio-off",
        (_, true) => "checkbox-on",
        (_, false) => "checkbox-off",
    };
    record_control(ui.ctx(), name, mark);
    if checked {
        let white = egui::Color32::WHITE;
        let c = mark.center();
        if kind == ToggleKind::Radio {
            p.circle_filled(c, GNOME_DOT / 2.0, white);
        } else {
            let s = Stroke::new(2.0, white);
            p.line_segment([c + Vec2::new(-4.5, 0.5), c + Vec2::new(-1.5, 3.5)], s);
            p.line_segment([c + Vec2::new(-1.5, 3.5), c + Vec2::new(4.5, -3.5)], s);
        }
    }
}

/// Paint the glass switch into `track`: the track (the on green, or the off fill with a hairline), then the white knob 2 px in from
/// the edge with a soft shadow (blur 2). Disabled is the whole switch at reduced alpha.
fn paint_glass_switch(ui: &Ui, t: &Tokens, track: Rect, checked: bool, p_on: f32, state: State) {
    let p = ui.painter();
    let corner = CornerRadius::same((track.height() / 2.0) as u8);
    let dim = if state == State::Disabled {
        crate::button::glass_disabled_mark_alpha(t)
    } else {
        1.0
    };
    let fade = |c: egui::Color32| c.gamma_multiply(dim);
    let moving = p_on > 0.0 && p_on < 1.0;
    if moving {
        // Part way: the off track under, the on track over it at `p_on`.
        let off = crate::button::render_layer(glass_off_track(t, state), t.panel_top);
        p.rect_filled(track, corner, fade(off));
        p.rect_filled(
            track,
            corner,
            fade(rgb(glass_on_track(t, state)).gamma_multiply(p_on)),
        );
        record_control(
            ui.ctx(),
            if checked { "toggle-on" } else { "toggle-off" },
            track,
        );
    } else if checked {
        p.rect_filled(track, corner, fade(rgb(glass_on_track(t, state))));
        record_control(ui.ctx(), "toggle-on", track);
    } else {
        let layer = glass_off_track(t, state);
        p.rect_filled(
            track,
            corner,
            fade(crate::button::render_layer(layer, t.panel_top)),
        );
        p.rect_stroke(
            track,
            corner,
            Stroke::new(
                1.0,
                fade(crate::button::render_layer(
                    glass_off_hairline(t),
                    crate::button::over(glass_off_track(t, state), t.panel_top),
                )),
            ),
            StrokeKind::Inside,
        );
        record_control(ui.ctx(), "toggle-off", track);
    }
    let inset = (track.height() - GLASS_KNOB) / 2.0;
    let (x0, x1) = (
        track.min.x + inset + GLASS_KNOB / 2.0,
        track.max.x - inset - GLASS_KNOB / 2.0,
    );
    let cx = x0 + (x1 - x0) * p_on.clamp(0.0, 1.0);
    let knob = Rect::from_center_size(Pos2::new(cx, track.center().y), Vec2::splat(GLASS_KNOB));
    let knob_corner = CornerRadius::same((GLASS_KNOB / 2.0) as u8);
    p.add(
        egui::epaint::Shadow {
            offset: [0, 1],
            blur: 2,
            spread: 0,
            color: egui::Color32::from_black_alpha(70),
        }
        .as_shape(knob, knob_corner),
    );
    // The knob is white (spec 6.4): a white top highlight on it cannot show, so the row is the knob's own colour (the highlight at
    // 18 percent over white is white).
    p.circle_filled(knob.center(), GLASS_KNOB / 2.0, fade(egui::Color32::WHITE));
}

/// Paint the glass checkbox or radio into `mark` (18 x 18): on is the accent with a white tick (checkbox, radius 4) or an 8 px white
/// dot (radio, a circle); off is the off fill with a hairline. No outline stroke in either, and a disabled one is faded.
fn paint_glass_box(ui: &Ui, t: &Tokens, mark: Rect, kind: ToggleKind, checked: bool, state: State) {
    let p = ui.painter();
    let radius = if kind == ToggleKind::Radio {
        (mark.height() / 2.0) as u8
    } else {
        GLASS_BOX_RADIUS
    };
    let corner = CornerRadius::same(radius);
    let dim = if state == State::Disabled {
        crate::button::glass_disabled_mark_alpha(t)
    } else {
        1.0
    };
    let fade = |c: egui::Color32| c.gamma_multiply(dim);
    let name = match (kind, checked) {
        (ToggleKind::Radio, true) => "radio-on",
        (ToggleKind::Radio, false) => "radio-off",
        (_, true) => "checkbox-on",
        (_, false) => "checkbox-off",
    };
    if checked {
        p.rect_filled(mark, corner, fade(rgb(glass_box_on(t, state))));
    } else {
        p.rect_filled(
            mark,
            corner,
            fade(crate::button::render_layer(
                glass_off_track(t, state),
                t.panel_top,
            )),
        );
        p.rect_stroke(
            mark,
            corner,
            Stroke::new(
                1.0,
                fade(crate::button::render_layer(
                    glass_off_hairline(t),
                    crate::button::over(glass_off_track(t, state), t.panel_top),
                )),
            ),
            StrokeKind::Inside,
        );
    }
    record_control(ui.ctx(), name, mark);
    if checked {
        // The tick and the dot stay white when the box is disabled: they are what says "on".
        let white = egui::Color32::WHITE;
        let c = mark.center();
        if kind == ToggleKind::Radio {
            p.circle_filled(c, GLASS_DOT / 2.0, white);
        } else {
            let s = Stroke::new(2.0, white);
            p.line_segment([c + Vec2::new(-4.0, 0.5), c + Vec2::new(-1.0, 3.5)], s);
            p.line_segment([c + Vec2::new(-1.0, 3.5), c + Vec2::new(4.5, -3.5)], s);
        }
    }
}

fn is_dark_scheme(t: &Tokens) -> bool {
    t.scheme == bevy_ui_core::tokens::Scheme::Dark
}

/// The colours of one segment. `selected` is the raised pill; the others sit on the track (`input`).
pub fn segment_look(t: &Tokens, selected: bool, state: State) -> Look {
    let disabled = state == State::Disabled;
    if t.gnome_flat {
        // The linked group of the GNOME flat pair: field fill, the chosen segment one step up (the active hover), no outline.
        let step = |c: bevy_ui_core::tokens::Rgb, k: f32| crate::button::lerp(c, t.text, k);
        return Look {
            fill: Some(if selected {
                step(t.input, 0.14)
            } else {
                match state {
                    State::Hover => step(t.input, 0.06),
                    State::Pressed => step(t.input, 0.12),
                    _ => t.input,
                }
            }),
            text: if disabled { t.text_dim } else { t.text },
            edge: None,
        };
    }
    if t.kde_flat {
        // The linked group of the KDE pair (spec 5.1): field fill and a 1 px frame, the chosen segment the active tint with the accent
        // frame, a hovered one the hover tint.
        let tint = |k: f32| crate::button::lerp(t.input, t.accent, k);
        return Look {
            fill: Some(if selected {
                tint(crate::button::KDE_PRESSED_TINT)
            } else {
                match state {
                    State::Hover => tint(crate::button::KDE_HOVER_TINT),
                    State::Pressed => tint(crate::button::KDE_PRESSED_TINT),
                    _ => t.input,
                }
            }),
            text: if disabled {
                crate::button::kde_disabled_text(t.input, t.text)
            } else {
                t.text
            },
            edge: selected.then_some(t.accent),
        };
    }
    if t.windows_fluent {
        // The segmented control of the Windows Fluent pair (spec `g3-windows.md` 6.5): the track is the field fill on the card hairline
        // (1.3), the chosen segment the card colour with the same hairline, radius 4; the others sit on the track. The sidebar's view
        // switch is a soft fill: this is the same family, never the strong stroke (1.13) of an input.
        return Look {
            fill: Some(if selected {
                t.segment
            } else {
                match state {
                    State::Hover => t.selection,
                    State::Pressed => t.selection,
                    _ => t.input,
                }
            }),
            text: if disabled { t.text_dim } else { t.text },
            edge: selected.then_some(t.line),
        };
    }
    if t.macos_glass {
        // No outline: the chosen segment is the raised card fill (spec 4.4), the others sit on the track.
        return Look {
            fill: Some(if selected {
                // Raised: white in the light theme (the track is black 5 percent and the capsule is the white page with a shadow). A
                // dark card is only 5 levels from the track it sits on and a shadow does not show on dark, so the raised capsule is
                // lifted 14 percent towards white there.
                if is_dark_scheme(t) {
                    crate::button::lerp(t.segment, [255; 3], 0.14)
                } else {
                    [255; 3]
                }
            } else {
                match state {
                    State::Hover => t.hover,
                    State::Pressed => t.card,
                    _ => t.input,
                }
            }),
            text: if disabled { t.text_dim } else { t.text },
            edge: None,
        };
    }
    if selected {
        Look {
            fill: Some(t.segment),
            text: if disabled { t.text_dim } else { t.text },
            edge: Some(t.border),
        }
    } else {
        Look {
            fill: Some(match state {
                State::Hover => t.hover,
                State::Pressed => t.card,
                _ => t.input,
            }),
            text: if disabled { t.text_dim } else { t.text },
            edge: None,
        }
    }
}

/// The least room a toggle's label must have left in its row before it wraps (less than this and it stays on one line).
const WRAP_MIN_ROOM: f32 = 120.0;

/// The least padding each side of a segment's words when the options are squeezed into a narrow column.
const SEGMENT_PAD_MIN: f32 = 4.0;

/// A row of options of which one is chosen.
pub struct Segmented<'a> {
    name: &'a str,
    options: &'a [&'a str],
    enabled: bool,
    touch: bool,
    forced: Option<State>,
    size: ControlSize,
}

impl<'a> Segmented<'a> {
    /// `name` names the group for a reader; each option is named by its text.
    pub fn new(name: &'a str, options: &'a [&'a str]) -> Self {
        debug_assert!(!name.trim().is_empty(), "a segmented control needs a name");
        debug_assert!(
            options.iter().all(|o| !o.trim().is_empty()),
            "each segment needs text"
        );
        Segmented {
            name,
            options,
            enabled: true,
            touch: false,
            forced: None,
            size: ControlSize::Regular,
        }
    }

    /// The control size (`ControlSize`): Regular unless said; Large only differs in the macOS glass pair.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn touch(mut self, touch: bool) -> Self {
        self.touch = touch;
        self
    }

    /// Pin the state of every segment that is not chosen (the chosen one only takes `Disabled`).
    pub fn state(mut self, state: State) -> Self {
        self.forced = Some(state);
        self
    }

    /// Draw the control. `selected` changes when a segment is clicked, and the response says `changed()`.
    pub fn show(self, ui: &mut Ui, t: &Tokens, selected: &mut usize) -> Response {
        let enabled = self.enabled && self.forced != Some(State::Disabled);
        let h = if self.touch {
            TOUCH_TARGET
        } else {
            control_h_for(ui.ctx(), self.size)
        };
        let font = FontId::proportional(crate::theme::sizes(ui.ctx()).body);
        let pad = SPACING[2];
        let galleys: Vec<_> = self
            .options
            .iter()
            .map(|o| {
                ui.painter()
                    .layout_no_wrap((*o).to_string(), font.clone(), rgb(t.text))
            })
            .collect();
        let inset = 2.0;
        // A skin with a larger body font (GNOME, 15 px) makes the segments wider than a narrow column holds. When the options at their
        // full padding do not fit the room the control has, the padding shrinks (to 4 px at the least) so the track stays in its column.
        let text_w: f32 = galleys.iter().map(|g| g.size().x).sum();
        let room = ui.available_width();
        let pad = if room.is_finite() && room > 0.0 && !galleys.is_empty() {
            let fit = (room - 2.0 * inset - text_w) / (2.0 * galleys.len() as f32);
            fit.clamp(SEGMENT_PAD_MIN.min(pad), pad)
        } else {
            pad
        };
        let widths: Vec<f32> = galleys
            .iter()
            .map(|g| (g.size().x + 2.0 * pad).max(MIN_TARGET))
            .collect();
        let total = widths.iter().sum::<f32>() + 2.0 * inset;
        let mut group = ui.scope_builder(
            egui::UiBuilder::new().id_salt(("kit-segmented", self.name)),
            |ui| {
                let (_, slot) = ui.allocate_space(Vec2::new(total, h));
                // The hit rect of a segment is the whole slot (24 px at the least); the track is drawn at the skin's control height.
                let track = if self.touch {
                    slot
                } else {
                    drawn_rect_for(ui.ctx(), slot, self.size)
                };
                let corner = crate::button::radius_for(ui.ctx(), track.height(), self.size);
                let mut changed = false;
                let mut ring_any = false;
                if t.macos_glass {
                    ui.painter().rect_filled(
                        track,
                        corner,
                        crate::button::render_layer(glass_segment_track(t), t.panel_top),
                    );
                    record_control(ui.ctx(), "segmented", track);
                } else {
                    ui.painter().rect_filled(track, corner, rgb(t.input));
                    if t.gnome_flat {
                        record_control(ui.ctx(), "segmented", track);
                    } else {
                        ui.painter().rect_stroke(
                            track,
                            corner,
                            Stroke::new(
                                1.0,
                                rgb(if t.kde_flat || t.windows_fluent {
                                    t.line
                                } else {
                                    t.border
                                }),
                            ),
                            StrokeKind::Inside,
                        );
                        if t.windows_fluent || t.kde_flat {
                            record_control(ui.ctx(), "segmented", track);
                        }
                    }
                }
                let group_id = ui.id();
                if t.macos_glass && *selected < widths.len() {
                    // The raised capsule (spec 4.4) is drawn once, under every label, and slides to the chosen segment over 200 ms,
                    // eased out (at once under reduced motion, in a capture, and in a forced state).
                    let left: f32 = widths[..*selected].iter().sum();
                    let target = Rect::from_min_size(
                        Pos2::new(track.min.x + inset + left, track.min.y + inset),
                        Vec2::new(widths[*selected], track.height() - 2.0 * inset),
                    );
                    let (x0, x1) = if self.forced.is_none() {
                        (
                            crate::motion::animate(
                                ui.ctx(),
                                group_id.with("capsule-l"),
                                target.min.x,
                                Motion::ease_out_200(),
                            ),
                            crate::motion::animate(
                                ui.ctx(),
                                group_id.with("capsule-r"),
                                target.max.x,
                                Motion::ease_out_200(),
                            ),
                        )
                    } else {
                        (target.min.x, target.max.x)
                    };
                    let rect = Rect::from_min_max(
                        Pos2::new(x0, target.min.y),
                        Pos2::new(x1, target.max.y),
                    );
                    let seg_corner = radius(ui.ctx(), rect.height());
                    let lk = segment_look(t, true, State::Rest);
                    let fill = lk.fill.unwrap_or(t.input);
                    let p = ui.painter();
                    p.add(
                        egui::epaint::Shadow {
                            offset: [0, 1],
                            blur: 4,
                            spread: 0,
                            color: egui::Color32::from_black_alpha(if is_dark_scheme(t) {
                                51
                            } else {
                                64
                            }),
                        }
                        .as_shape(rect, seg_corner),
                    );
                    p.rect_filled(rect, seg_corner, rgb(fill));
                    crate::button::paint_top_highlight(p, rect, seg_corner, fill);
                    record_control(ui.ctx(), "segment-capsule", rect);
                }
                let mut x = track.min.x + inset;
                for (i, (g, w)) in galleys.into_iter().zip(widths.iter()).enumerate() {
                    let rect = Rect::from_min_size(
                        Pos2::new(x, track.min.y + inset),
                        Vec2::new(*w, track.height() - 2.0 * inset),
                    );
                    let hit =
                        Rect::from_min_size(Pos2::new(x, slot.min.y), Vec2::new(*w, slot.height()));
                    x += w;
                    let id = group_id.with(("segment", i));
                    let resp = ui.interact(
                        hit,
                        id,
                        if enabled {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    let chosen = *selected == i;
                    let r = resolve(&resp, enabled, false, self.forced);
                    let st = if chosen && r.state != State::Disabled {
                        State::Rest
                    } else {
                        r.state
                    };
                    let lk = segment_look(t, chosen, st);
                    let seg_corner = radius(ui.ctx(), rect.height());
                    if t.macos_glass {
                        if !chosen && st != State::Rest {
                            ui.painter().rect_filled(
                                rect,
                                seg_corner,
                                rgb(lk.fill.unwrap_or(t.input)),
                            );
                        }
                    } else if chosen || st != State::Rest {
                        ui.painter()
                            .rect_filled(rect, seg_corner, rgb(lk.fill.unwrap_or(t.input)));
                    }
                    if let Some(e) = lk.edge {
                        ui.painter().rect_stroke(
                            rect,
                            seg_corner,
                            Stroke::new(1.0, rgb(e)),
                            StrokeKind::Inside,
                        );
                    }
                    ui.painter().galley(
                        Pos2::new(
                            rect.center().x - g.size().x / 2.0,
                            rect.center().y - g.size().y / 2.0,
                        ),
                        g,
                        rgb(lk.text),
                    );
                    ring_any |= r.ring;
                    if resp.clicked() && !chosen {
                        *selected = i;
                        changed = true;
                    }
                    let name = self.options[i];
                    publish(
                        ui,
                        &resp,
                        accesskit::Role::RadioButton,
                        name,
                        enabled,
                        false,
                        |n| {
                            n.set_toggled(if chosen {
                                accesskit::Toggled::True
                            } else {
                                accesskit::Toggled::False
                            });
                        },
                    );
                }
                // One ring, on the track: a ring per segment overlapped the next segment's.
                if ring_any {
                    paint_ring(ui, track, t, corner);
                }
                let (gname, gid) = (self.name, group_id);
                crate::a11y::publish(ui.ctx(), gid, accesskit::Role::RadioGroup, gname, |n| {
                    if !enabled {
                        n.set_disabled();
                    }
                });
                changed
            },
        );
        if group.inner {
            group.response.mark_changed();
        }
        group.response
    }
}
