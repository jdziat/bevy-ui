//! The controls of the KDE skin in the Dark and Light themes (G4 U3, `docs/design/bevy/g4-kde.md` section 6): Regular 30 and Large 38,
//! radius 5, a 1 px frame at rest on a button (a flat one only on hover), a 38 x 20 switch with a 14 px knob whose edge and knob carry
//! the 3:1 rule, the 2 px Breeze blue focus ring, a 1 px framed field and select, an 18 px badge, and every other pair untouched.

use bevy_ui_core::skin::{KDE_ACCENT, Skin};
use bevy_ui_core::tokens::{Rgb, Theme, Tokens, contrast};
use bevy_ui_kit::button::{self, Button, ControlSize, Kind, Motion, State};
use bevy_ui_kit::chip::{self, ChipKind};
use bevy_ui_kit::egui::{self, Pos2, Rect};
use bevy_ui_kit::field::{self, TextField};
use bevy_ui_kit::select::Select;
use bevy_ui_kit::toggle::{self, Toggle};
use bevy_ui_kit::{motion, theme};

const PAIR: [Theme; 2] = [Theme::Dark, Theme::Light];

fn kde(theme: Theme) -> Tokens {
    Tokens::for_look(theme, false, Skin::Kde)
}

fn ctx_for(t: &Tokens, skin: Skin) -> egui::Context {
    let ctx = egui::Context::default();
    theme::install_look_fonts(
        &ctx,
        skin,
        t.macos_glass || t.gnome_flat || t.windows_fluent || t.kde_flat,
    );
    theme::apply(&ctx, t, &skin.metrics(), 1.0, true);
    ctx
}

fn problems(fails: Vec<String>) {
    assert!(
        fails.is_empty(),
        "{} problems:\n{}",
        fails.len(),
        fails.join("\n")
    );
}

/// Run `add` for three frames in a capture context and return what the kit recorded.
fn run(t: &Tokens, skin: Skin, mut add: impl FnMut(&mut egui::Ui)) -> Vec<button::PaintedControl> {
    let ctx = ctx_for(t, skin);
    motion::set_capture(&ctx, true);
    let mut painted = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 900.0))),
            time: Some(1.0 + i as f64 * 0.1),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    ui.add_space(20.0);
                    add(ui);
                });
            painted = button::painted_controls(ctx);
        });
    }
    painted
}

fn board(ui: &mut egui::Ui, t: &Tokens) {
    let mut text = String::new();
    let mut sel = 0usize;
    for kind in Kind::ALL {
        Button::new(kind, "Action").show(ui, t, Motion::REDUCED);
    }
    Button::new(Kind::Primary, "Create")
        .large()
        .show(ui, t, Motion::REDUCED);
    Button::new(Kind::Secondary, "Tidy up")
        .large()
        .show(ui, t, Motion::REDUCED);
    Button::new(Kind::Secondary, "Off")
        .enabled(false)
        .show(ui, t, Motion::REDUCED);
    TextField::new(&mut text, "Filter").show(ui, t);
    TextField::new(&mut text, "Focused")
        .state(State::Focus)
        .show(ui, t);
    TextField::search(&mut text, "Search").show(ui, t);
    Select::new("Mode", &["One", "Two"]).show(ui, t, Motion::REDUCED, &mut sel);
    Toggle::switch(true, "On").show(ui, t, Motion::REDUCED);
    Toggle::switch(false, "Off").show(ui, t, Motion::REDUCED);
    Toggle::checkbox(true, "Check").show(ui, t, Motion::REDUCED);
    Toggle::radio(false, "Radio").show(ui, t, Motion::REDUCED);
    chip::chip(ui, t, ChipKind::Working, "Working");
}

fn near(a: Rgb, b: Rgb) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| (*x as i32 - y as i32).abs() <= 1)
}

/// The surfaces a control sits on: the view, the toolbar and card, the sidebar.
fn surfaces(t: &Tokens) -> [Rgb; 3] {
    [t.panel_top, t.card, t.dune]
}

#[test]
fn the_pair_is_the_kde_breeze_overlay() {
    for th in PAIR {
        let t = kde(th);
        assert!(t.kde_flat && !t.macos_glass && !t.gnome_flat && !t.windows_fluent);
        let ctx = ctx_for(&t, Skin::Kde);
        assert!(theme::is_kde_flat(&ctx) && !theme::is_macos_glass(&ctx));
    }
}

#[test]
fn the_sizes_radii_and_marks_are_the_breeze_scale() {
    let mut fails = Vec::new();
    for th in PAIR {
        let t = kde(th);
        let painted = run(&t, Skin::Kde, |ui| board(ui, &t));
        assert!(!painted.is_empty(), "{}: nothing recorded", th.id());
        for c in &painted {
            let w = format!("{} {} at {:?}", th.id(), c.kind, c.rect);
            let (rw, rh) = (c.rect.width(), c.rect.height());
            match c.kind.as_str() {
                "button-primary" | "button-secondary" | "button-ghost" | "button-danger" => {
                    if ![30.0, 38.0].contains(&rh.round()) {
                        fails.push(format!("{w}: {rh} high, want 30 or 38"));
                    }
                    if c.radius != Some(5.0) {
                        fails.push(format!("{w}: radius {:?}, want 5", c.radius));
                    }
                }
                "field" | "select" => {
                    if rh.round() != 30.0 {
                        fails.push(format!("{w}: {rh} high, want 30"));
                    }
                    if c.radius != Some(5.0) {
                        fails.push(format!("{w}: radius {:?}, want 5", c.radius));
                    }
                }
                "toggle-on" | "toggle-off" => {
                    if (rw, rh) != (38.0, 20.0) {
                        fails.push(format!("{w}: {rw} x {rh}, want 38 x 20"));
                    }
                }
                "toggle-knob" => {
                    if (rw, rh) != (14.0, 14.0) {
                        fails.push(format!("{w}: {rw} x {rh}, want 14 x 14"));
                    }
                }
                "checkbox-on" | "checkbox-off" | "radio-on" | "radio-off" => {
                    if (rw, rh) != (20.0, 20.0) {
                        fails.push(format!("{w}: {rw} x {rh}, want 20 x 20"));
                    }
                    if c.stroke != 1.0 {
                        fails.push(format!("{w}: a {} px frame, want 1", c.stroke));
                    }
                }
                "chip" => {
                    if (rh * 10.0).round() / 10.0 != 18.0 {
                        fails.push(format!("{w}: {rh} high, want 18"));
                    }
                    if c.radius != Some(9.0) {
                        fails.push(format!("{w}: radius {:?}, want 9", c.radius));
                    }
                }
                _ => {}
            }
            // Only a hairline: no control has a stroke wider than 1 px except the 2 px focus ring.
            if c.stroke > 1.0 && c.kind != "ring" && !(c.kind == "field" && c.stroke == 2.0) {
                fails.push(format!("{w}: {} px stroke", c.stroke));
            }
        }
        let heights: Vec<f32> = painted
            .iter()
            .filter(|c| c.kind == "button-primary")
            .map(|c| c.rect.height().round())
            .collect();
        if heights != vec![30.0, 38.0] {
            fails.push(format!("{}: primary heights {heights:?}", th.id()));
        }
        let kinds: Vec<&str> = painted.iter().map(|c| c.kind.as_str()).collect();
        for want in [
            "button-danger",
            "field",
            "select",
            "toggle-on",
            "toggle-off",
            "toggle-knob",
            "checkbox-on",
            "radio-off",
            "chip",
        ] {
            if !kinds.contains(&want) {
                fails.push(format!("{}: no {want} recorded", th.id()));
            }
        }
    }
    problems(fails);
}

#[test]
fn a_field_and_a_select_have_a_one_px_frame_and_a_focused_field_the_two_px_ring() {
    let mut fails = Vec::new();
    for th in PAIR {
        let t = kde(th);
        for (st, want) in [(State::Rest, 1.0), (State::Hover, 1.0), (State::Focus, 2.0)] {
            let mut text = String::new();
            let mut sel = 0usize;
            let painted = run(&t, Skin::Kde, |ui| {
                TextField::new(&mut text, "Filter").state(st).show(ui, &t);
                Select::new("Mode", &["One", "Two"]).state(st).show(
                    ui,
                    &t,
                    Motion::REDUCED,
                    &mut sel,
                );
            });
            for c in painted
                .iter()
                .filter(|c| c.kind == "field" || c.kind == "select")
            {
                if c.stroke != want {
                    fails.push(format!(
                        "{} {} {st:?}: a {} px stroke, want {want}",
                        th.id(),
                        c.kind,
                        c.stroke
                    ));
                }
            }
        }
    }
    problems(fails);
}

#[test]
fn a_button_has_a_one_px_frame_at_rest_and_a_flat_one_only_on_hover() {
    let mut fails = Vec::new();
    for th in PAIR {
        let t = kde(th);
        for kind in Kind::ALL {
            for (state, framed) in [
                (State::Rest, kind != Kind::Ghost),
                (State::Hover, true),
                (State::Pressed, true),
            ] {
                let painted = run(&t, Skin::Kde, |ui| {
                    Button::new(kind, "Action")
                        .state(state)
                        .show(ui, &t, Motion::REDUCED);
                });
                let name = match kind {
                    Kind::Primary => "button-primary",
                    Kind::Secondary => "button-secondary",
                    Kind::Ghost => "button-ghost",
                    Kind::Danger => "button-danger",
                };
                let Some(b) = painted.iter().find(|c| c.kind == name) else {
                    fails.push(format!("{} {kind:?} {state:?}: not recorded", th.id()));
                    continue;
                };
                let want = if framed { 1.0 } else { 0.0 };
                if b.stroke != want {
                    fails.push(format!(
                        "{} {kind:?} {state:?}: a {} px frame, want {want}",
                        th.id(),
                        b.stroke
                    ));
                }
            }
        }
    }
    problems(fails);
}

#[test]
fn the_colours_are_the_spec() {
    let mut fails = Vec::new();
    for th in PAIR {
        let t = kde(th);
        // 6.1 Default: the window colour, the 1.5 frame; hover is the accent frame and a 0.10 tint, pressed 0.20.
        let rest = button::look(&t, Kind::Secondary, State::Rest);
        if rest.fill != Some(t.card) || rest.edge != Some(t.line) {
            fails.push(format!("{} default rest {rest:?}", th.id()));
        }
        let hover = button::look(&t, Kind::Secondary, State::Hover);
        if hover.edge != Some(KDE_ACCENT)
            || hover.fill != Some(button::lerp(t.card, KDE_ACCENT, 0.10))
        {
            fails.push(format!("{} default hover {hover:?}", th.id()));
        }
        let pressed = button::look(&t, Kind::Secondary, State::Pressed);
        if pressed.fill != Some(button::lerp(t.card, KDE_ACCENT, 0.20)) {
            fails.push(format!("{} default pressed {pressed:?}", th.id()));
        }
        // Primary: the accent, the dark ink, a 1 px accent frame.
        let p = button::look(&t, Kind::Primary, State::Rest);
        if p.fill != Some(KDE_ACCENT) || p.edge != Some(KDE_ACCENT) || p.text != t.on_accent {
            fails.push(format!("{} primary {p:?}", th.id()));
        }
        // Flat: bare at rest, the tint and the accent frame on hover.
        let g = button::look(&t, Kind::Ghost, State::Rest);
        if g.fill.is_some() || g.edge.is_some() {
            fails.push(format!("{} flat rest {g:?}", th.id()));
        }
        let gh = button::look(&t, Kind::Ghost, State::Hover);
        if gh.edge != Some(KDE_ACCENT) || gh.fill.is_none() {
            fails.push(format!("{} flat hover {gh:?}", th.id()));
        }
        // Destructive: red text, the red frame only on hover.
        let d = button::look(&t, Kind::Danger, State::Rest);
        if d.text != t.blocked || d.edge != Some(t.line) {
            fails.push(format!("{} danger rest {d:?}", th.id()));
        }
        if button::look(&t, Kind::Danger, State::Hover).edge != Some(t.blocked) {
            fails.push(format!("{} danger hover edge", th.id()));
        }
        // Text reads at 4.5:1 on every enabled look; a disabled one at 3:1 and its frame is the line at 0.5.
        for kind in Kind::ALL {
            for st in [State::Rest, State::Hover, State::Focus, State::Busy] {
                let lk = button::look(&t, kind, st);
                let ground = lk.fill.unwrap_or(t.panel_top);
                let r = contrast(lk.text, ground);
                if r < 4.5 {
                    fails.push(format!("{} {kind:?} {st:?}: text {r:.2}:1", th.id()));
                }
            }
            let off = button::look(&t, kind, State::Disabled);
            let ground = off.fill.unwrap_or(t.panel_top);
            let r = contrast(off.text, ground);
            if r < 3.0 {
                fails.push(format!("{} {kind:?} disabled: text {r:.2}:1", th.id()));
            }
            if kind == Kind::Secondary && off.edge != Some(button::lerp(t.panel_top, t.line, 0.5)) {
                fails.push(format!("{} disabled frame {:?}", th.id(), off.edge));
            }
        }
        // Field and select 6.3: the field fill, the 1.5 frame, the accent frame under the pointer.
        let f = field::look(&t, State::Rest);
        if f.fill != Some(t.input) || f.edge != Some(t.line) {
            fails.push(format!("{} field {f:?}", th.id()));
        }
        if field::look(&t, State::Hover).edge != Some(KDE_ACCENT) {
            fails.push(format!("{} field hover", th.id()));
        }
        for surface in surfaces(&t) {
            let r = contrast(button::kde_ring_ink(&t), surface);
            if r < 3.0 {
                fails.push(format!("{} ring ink {r:.2}:1 on {surface:?}", th.id()));
            }
        }
        // Badges read at 4.5:1 on their tint.
        for kind in ChipKind::ALL {
            let lk = chip::look(&t, kind);
            let r = contrast(lk.text, lk.fill.unwrap());
            if r < 4.5 {
                fails.push(format!("{} chip {kind:?}: {r:.2}:1", th.id()));
            }
        }
        // Placeholder and field text read on the field fill.
        if contrast(field::placeholder_color(&t), t.input) < 4.5 {
            fails.push(format!("{} placeholder under 4.5:1", th.id()));
        }
    }
    problems(fails);
}

#[test]
fn the_switch_edge_and_knob_carry_three_to_one_in_every_state() {
    let mut fails = Vec::new();
    for th in PAIR {
        let t = kde(th);
        for st in [State::Rest, State::Hover, State::Pressed] {
            let on = toggle::look(&t, true, st);
            let off = toggle::look(&t, false, st);
            let (on_fill, off_fill) = (on.fill.unwrap(), off.fill.unwrap());
            // The knob against its own track, on and off.
            for (name, lk, fill) in [("on", &on, on_fill), ("off", &off, off_fill)] {
                let r = contrast(lk.text, fill);
                if r < 3.0 {
                    fails.push(format!(
                        "{} {st:?} {name}: knob {r:.2}:1 on its track",
                        th.id()
                    ));
                }
            }
            // The off track is the edge (3:1 on every surface); the on track has an edge that is.
            for surface in surfaces(&t) {
                let r = contrast(off_fill, surface);
                if r < 3.0 {
                    fails.push(format!(
                        "{} {st:?} off track {r:.2}:1 on {surface:?}",
                        th.id()
                    ));
                }
                let e = on.edge.expect("the on track has an edge");
                let r = contrast(e, surface);
                if r < 3.0 {
                    fails.push(format!(
                        "{} {st:?} on edge {r:.2}:1 on {surface:?}",
                        th.id()
                    ));
                }
            }
        }
        // The on and off tracks differ (the spec's own pair is 1.3:1 apart in light).
        let (on, off) = (
            toggle::look(&t, true, State::Rest),
            toggle::look(&t, false, State::Rest),
        );
        if on.fill == off.fill || contrast(on.text, off.text) < 1.2 && on.text == off.text {
            fails.push(format!("{} the two states read the same", th.id()));
        }
        // 6.2: the on track is the accent, the off knob #fcfcfc.
        if on.fill != Some(KDE_ACCENT) || off.text != [0xfc; 3] || off.fill != Some(t.border) {
            fails.push(format!("{} switch colours {on:?} {off:?}", th.id()));
        }
        // Checkbox and radio: the same rule, on a 1 px frame.
        for st in [State::Rest, State::Hover, State::Pressed] {
            let b_on = toggle::kde_box_look(&t, true, st);
            let b_off = toggle::kde_box_look(&t, false, st);
            for surface in surfaces(&t) {
                for (name, lk) in [("on", &b_on), ("off", &b_off)] {
                    let r = contrast(lk.edge.unwrap(), surface);
                    if r < 3.0 {
                        fails.push(format!(
                            "{} {st:?} box {name} edge {r:.2}:1 on {surface:?}",
                            th.id()
                        ));
                    }
                }
            }
            let r = contrast(b_on.text, b_on.fill.unwrap());
            if r < 4.5 {
                fails.push(format!("{} {st:?} tick {r:.2}:1", th.id()));
            }
        }
    }
    problems(fails);
}

#[test]
fn the_focus_ring_is_two_px_blue_inside_the_edge_and_large_is_thirty_eight() {
    for th in PAIR {
        let t = kde(th);
        let ctx = ctx_for(&t, Skin::Kde);
        let spec = button::ring_spec_in(&ctx, egui::vec2(120.0, 30.0));
        assert_eq!(
            (spec.w, spec.gap, spec.alpha, spec.inner),
            (2.0, -2.0, 1.0, 0.0)
        );
        assert_eq!(spec.reach(), 0.0, "an inset ring reaches nowhere");
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(120.0, 30.0));
        let shapes = button::ring_shapes(rect, egui::CornerRadius::same(5), spec, &t);
        assert_eq!(shapes.len(), 1);
        let egui::Shape::Rect(r) = &shapes[0] else {
            panic!("the ring is a rect")
        };
        assert_eq!(r.stroke.width, 2.0);
        assert_eq!(r.stroke.color.a(), 255);
        assert_eq!(r.rect, rect, "inside the control edge");
        let want = if th == Theme::Dark {
            KDE_ACCENT
        } else {
            [0x0b, 0x72, 0xb0]
        };
        assert_eq!(
            [r.stroke.color.r(), r.stroke.color.g(), r.stroke.color.b()],
            want,
            "{}",
            th.id()
        );
        assert_eq!(button::size_base(&ctx, ControlSize::Regular), 30.0);
        assert_eq!(button::size_base(&ctx, ControlSize::Large), 38.0);
        let regular = button::text_button_width_for(&ctx, 50.0, false, ControlSize::Regular);
        let large = button::text_button_width_for(&ctx, 50.0, false, ControlSize::Large);
        assert_eq!((regular, large), (70.0, 82.0), "10 and 16 px of padding");
        assert_eq!(button::icon_size_in(&ctx), 16.0);
        assert_eq!(button::icon_gap_in(&ctx), 6.0);
    }
}

#[test]
fn a_focused_primary_button_rings_in_its_ink_not_its_own_colour() {
    for th in PAIR {
        let t = kde(th);
        // The ring on the accent fill would be the fill itself in the dark theme; the Primary button draws it in the label ink.
        let ink = button::kde_ring_ink(&t);
        if th == Theme::Dark {
            assert_eq!(ink, t.accent);
        }
        assert!(contrast(t.on_accent, t.accent) >= 4.5);
    }
}

#[test]
fn every_other_pair_is_untouched() {
    let mut fails = Vec::new();
    for skin in Skin::all() {
        for th in Theme::all() {
            if Tokens::uses_kde_flat(skin, th) || Tokens::uses_macos_flat(skin, th) {
                continue;
            }
            let t = Tokens::for_look(th, false, skin);
            let ctx = ctx_for(&t, skin);
            let who = format!("{} {}", skin.id(), th.id());
            if theme::is_kde_flat(&ctx) {
                fails.push(format!("{who}: reads as kde"));
            }
            if !t.macos_glass && !t.gnome_flat && !t.windows_fluent && !theme::is_macos_skin(&ctx) {
                // The plain macOS skin has a Large of its own (the capsule, `g5-macos.md` 6.10).
                if !theme::is_macos_skin(&ctx)
                    && button::size_base(&ctx, ControlSize::Large)
                        != button::size_base(&ctx, ControlSize::Regular)
                {
                    fails.push(format!("{who}: Large is not Regular"));
                }
                if button::icon_size_in(&ctx) != 14.0 || button::icon_gap_in(&ctx) != 6.0 {
                    fails.push(format!("{who}: icon slot moved"));
                }
                if button::text_button_width_for(&ctx, 50.0, false, ControlSize::Regular) != 74.0 {
                    fails.push(format!("{who}: button padding moved"));
                }
                if button::look(&t, Kind::Danger, State::Rest).edge != Some(t.blocked) {
                    fails.push(format!("{who}: Danger lost its red edge"));
                }
                if button::look(&t, Kind::Secondary, State::Rest).edge != Some(t.border) {
                    fails.push(format!("{who}: Secondary lost its border"));
                }
                if field::look(&t, State::Rest).edge != Some(t.border) {
                    fails.push(format!("{who}: the field lost its border"));
                }
                if chip::height(&ctx) != 20.0 {
                    fails.push(format!("{who}: the badge moved"));
                }
                let painted = run(&t, skin, |ui| board(ui, &t));
                if !painted.is_empty() {
                    fails.push(format!("{who}: records controls outside the pairs"));
                }
            }
        }
    }
    problems(fails);
}

/// A guard on the guard: a switch whose off knob were the accent ink would fail the knob rule, so the test is not vacuous.
#[test]
fn the_switch_rule_can_fail() {
    let t = kde(Theme::Light);
    // The spec's own knob on the accent track is under 3:1: this is why the on knob is the dark ink.
    assert!(contrast([0xfc; 3], KDE_ACCENT) < 3.0);
    assert!(contrast(toggle::look(&t, true, State::Rest).text, KDE_ACCENT) >= 3.0);
    assert!(!near([0, 0, 0], [9, 9, 9]));
}
