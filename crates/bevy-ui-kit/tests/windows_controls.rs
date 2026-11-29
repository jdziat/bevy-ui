//! The controls of the Windows skin in the Dark and Light themes (G3 U3, `docs/design/bevy/g3-windows.md` section 6): Regular 32 and
//! Large 40, radius 4, a 40 x 20 switch with a 12 px knob, the 2 px plus 1 px focus ring, a 2 px accent line under a focused text
//! box, no red outline, and every other pair untouched.

use bevy_ui_core::skin::Skin;
use bevy_ui_core::tokens::{Theme, Tokens, contrast};
use bevy_ui_kit::button::{self, Button, ControlSize, Kind, Motion, State};
use bevy_ui_kit::chip::{self, ChipKind};
use bevy_ui_kit::egui::{self, Pos2, Rect};
use bevy_ui_kit::field::{self, TextField};
use bevy_ui_kit::select::Select;
use bevy_ui_kit::toggle::{self, Toggle};
use bevy_ui_kit::{motion, theme};

const PAIR: [Theme; 2] = [Theme::Dark, Theme::Light];

fn windows(theme: Theme) -> Tokens {
    Tokens::for_look(theme, false, Skin::Windows)
}

fn ctx_for(t: &Tokens, skin: Skin) -> egui::Context {
    let ctx = egui::Context::default();
    theme::install_look_fonts(
        &ctx,
        skin,
        t.macos_glass || t.gnome_flat || t.windows_fluent,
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

fn round(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

#[test]
fn the_pair_is_the_windows_fluent_overlay() {
    for th in PAIR {
        let t = windows(th);
        assert!(t.windows_fluent && !t.macos_glass && !t.gnome_flat);
        let ctx = ctx_for(&t, Skin::Windows);
        assert!(theme::is_windows_fluent(&ctx) && !theme::is_macos_glass(&ctx));
    }
}

#[test]
fn the_sizes_radii_and_marks_are_the_fluent_scale() {
    let mut fails = Vec::new();
    for th in PAIR {
        let t = windows(th);
        let painted = run(&t, Skin::Windows, |ui| board(ui, &t));
        assert!(!painted.is_empty(), "{}: nothing recorded", th.id());
        for c in &painted {
            let w = format!("{} {} at {:?}", th.id(), c.kind, c.rect);
            let (rw, rh) = (c.rect.width(), c.rect.height());
            match c.kind.as_str() {
                "button-primary" | "button-secondary" | "button-ghost" | "button-danger" => {
                    if ![32.0, 40.0].contains(&rh.round()) {
                        fails.push(format!("{w}: {rh} high, want 32 or 40"));
                    }
                    if c.radius != Some(4.0) {
                        fails.push(format!("{w}: radius {:?}, want 4", c.radius));
                    }
                }
                "field" | "select" => {
                    if rh.round() != 32.0 {
                        fails.push(format!("{w}: {rh} high, want 32"));
                    }
                    if c.radius != Some(4.0) {
                        fails.push(format!("{w}: radius {:?}, want 4", c.radius));
                    }
                }
                "toggle-on" | "toggle-off" => {
                    if (rw, rh) != (40.0, 20.0) {
                        fails.push(format!("{w}: {rw} x {rh}, want 40 x 20"));
                    }
                }
                "toggle-knob" => {
                    if (rw, rh) != (12.0, 12.0) {
                        fails.push(format!("{w}: {rw} x {rh}, want 12 x 12"));
                    }
                }
                "checkbox-on" | "checkbox-off" | "radio-on" | "radio-off" => {
                    if (rw, rh) != (20.0, 20.0) {
                        fails.push(format!("{w}: {rw} x {rh}, want 20 x 20"));
                    }
                }
                "chip" => {
                    if round(rh) != 20.0 {
                        fails.push(format!("{w}: {rh} high, want 20"));
                    }
                }
                "field-focus-edge" => {
                    if round(rh) != 2.0 {
                        fails.push(format!("{w}: {rh} high, want a 2 px line"));
                    }
                    if c.alpha < 255 {
                        fails.push(format!("{w}: alpha {}", c.alpha));
                    }
                }
                _ => {}
            }
            // Only a hairline: no control has a stroke wider than 1 px except the 2 px focus ring.
            if c.stroke > 1.0 && c.kind != "ring" {
                fails.push(format!("{w}: {} px stroke", c.stroke));
            }
        }
        let heights: Vec<f32> = painted
            .iter()
            .filter(|c| c.kind == "button-primary")
            .map(|c| c.rect.height().round())
            .collect();
        if heights != vec![32.0, 40.0] {
            fails.push(format!("{}: primary heights {heights:?}", th.id()));
        }
        let kinds: Vec<&str> = painted.iter().map(|c| c.kind.as_str()).collect();
        for want in [
            "button-danger",
            "field",
            "field-focus-edge",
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
fn the_knob_grows_under_the_pointer_and_widens_when_pressed() {
    for th in PAIR {
        let t = windows(th);
        for (state, want) in [
            (State::Rest, (12.0, 12.0)),
            (State::Hover, (14.0, 14.0)),
            (State::Pressed, (17.0, 14.0)),
            (State::Disabled, (12.0, 12.0)),
        ] {
            let painted = run(&t, Skin::Windows, |ui| {
                Toggle::switch(true, "On")
                    .state(state)
                    .show(ui, &t, Motion::REDUCED);
            });
            let knob = painted.iter().find(|c| c.kind == "toggle-knob").unwrap();
            assert_eq!(
                (knob.rect.width(), knob.rect.height()),
                want,
                "{} {state:?}",
                th.id()
            );
            let track = painted.iter().find(|c| c.kind == "toggle-on").unwrap();
            assert!(
                track.rect.contains_rect(knob.rect),
                "the knob stays on the track"
            );
        }
    }
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| (*x as i32 - y as i32).abs() <= 1)
}

#[test]
fn the_colours_are_the_spec_and_nothing_is_a_red_outline() {
    let mut fails = Vec::new();
    for th in PAIR {
        let t = windows(th);
        let dark = th == Theme::Dark;
        let pick = |d: [u8; 3], l: [u8; 3]| if dark { d } else { l };
        // 6.2 standard, hover and the hairline; 1.7 accent hover and pressed.
        let std_rest = button::look(&t, Kind::Secondary, State::Rest);
        if std_rest.fill != Some(pick([0x38; 3], [0xfd; 3])) {
            fails.push(format!("{} standard fill {:?}", th.id(), std_rest.fill));
        }
        if std_rest.edge != Some(pick([0x40; 3], [0xe5; 3])) {
            fails.push(format!("{} standard edge {:?}", th.id(), std_rest.edge));
        }
        let hover = button::look(&t, Kind::Secondary, State::Hover).fill;
        if hover != Some(pick([0x3d; 3], [0xf6; 3])) {
            fails.push(format!("{} standard hover {hover:?}", th.id()));
        }
        let acc = button::look(&t, Kind::Primary, State::Rest);
        if acc.fill != Some(t.accent) || acc.edge.is_some() {
            fails.push(format!("{} accent rest {acc:?}", th.id()));
        }
        let (ah, ap) = (
            button::look(&t, Kind::Primary, State::Hover).fill.unwrap(),
            button::look(&t, Kind::Primary, State::Pressed)
                .fill
                .unwrap(),
        );
        if !near(ah, pick([0x5b, 0xbd, 0xea], [0x1a, 0x76, 0xc6]))
            || !near(ap, pick([0x55, 0xad, 0xd5], [0x33, 0x85, 0xcd]))
        {
            fails.push(format!("{} accent steps {ah:?} {ap:?}", th.id()));
        }
        // 6.4 danger: red text in a standard button, no red edge.
        for st in [State::Rest, State::Hover, State::Pressed, State::Disabled] {
            let d = button::look(&t, Kind::Danger, st);
            if d.edge == Some(t.blocked) || d.edge != std_rest.edge {
                fails.push(format!("{} danger {st:?} edge {:?}", th.id(), d.edge));
            }
            if st != State::Disabled && d.text != t.blocked && st != State::Pressed {
                fails.push(format!("{} danger {st:?} text {:?}", th.id(), d.text));
            }
        }
        // Subtle: bare at rest, the row hover on hover, no edge.
        let g = button::look(&t, Kind::Ghost, State::Rest);
        if g.fill.is_some() || g.edge.is_some() {
            fails.push(format!("{} subtle rest {g:?}", th.id()));
        }
        if button::look(&t, Kind::Ghost, State::Hover).fill != Some(t.selection) {
            fails.push(format!("{} subtle hover", th.id()));
        }
        // Text reads at 4.5:1 on every enabled look.
        for kind in Kind::ALL {
            for st in [State::Rest, State::Hover, State::Focus, State::Busy] {
                let lk = button::look(&t, kind, st);
                let ground = lk.fill.unwrap_or(t.panel_top);
                let r = contrast(lk.text, ground);
                if r < 4.5 {
                    fails.push(format!("{} {kind:?} {st:?}: text {r:.2}:1", th.id()));
                }
            }
            // Disabled: the stroke does not change, the fill is 0.8 of rest (an accent button: neutral #3a3a3a or #c8c8c8), the text 0.36 of the way.
            let rest = button::look(&t, kind, State::Rest);
            let off = button::look(&t, kind, State::Disabled);
            if off.edge != rest.edge {
                fails.push(format!("{} {kind:?} disabled changed the stroke", th.id()));
            }
            if let (Some(f), Some(r)) = (off.fill, rest.fill) {
                let want = if kind == Kind::Primary {
                    pick([0x3a; 3], [0xc8; 3])
                } else {
                    button::lerp(t.panel_top, r, 0.8)
                };
                if f != want {
                    fails.push(format!("{} {kind:?} disabled fill {f:?}", th.id()));
                }
            }
        }
        // Text box 6.3.
        let tb = field::look(&t, State::Rest);
        if tb.fill != Some(pick([0x38; 3], [0xff; 3])) || tb.edge != Some(t.line) {
            fails.push(format!("{} text box {tb:?}", th.id()));
        }
        if field::look(&t, State::Focus).fill != Some(pick([0x1f; 3], [0xff; 3])) {
            fails.push(format!("{} focused text box fill", th.id()));
        }
        // Switch 5.5: on is the accent with its ink as the knob; off is no fill, the strong stroke and the primary text.
        let on = toggle::look(&t, true, State::Rest);
        let off = toggle::look(&t, false, State::Rest);
        if on.fill != Some(t.accent) || on.text != t.on_accent || on.edge.is_some() {
            fails.push(format!("{} switch on {on:?}", th.id()));
        }
        if off.fill.is_some() || off.edge != Some(t.border) || off.text != t.text {
            fails.push(format!("{} switch off {off:?}", th.id()));
        }
        // Every input edge reads at 3:1 on the layer.
        if contrast(t.border, t.card) < 3.0 {
            fails.push(format!("{} strong stroke under 3:1", th.id()));
        }
        // Badges read at 4.5:1 on their tint.
        for kind in ChipKind::ALL {
            let lk = chip::look(&t, kind);
            let r = contrast(lk.text, lk.fill.unwrap());
            if r < 4.5 {
                fails.push(format!("{} chip {kind:?}: {r:.2}:1", th.id()));
            }
        }
    }
    problems(fails);
}

#[test]
fn the_ring_is_two_px_plus_one_inner_line_and_large_is_forty() {
    for th in PAIR {
        let t = windows(th);
        let ctx = ctx_for(&t, Skin::Windows);
        let spec = button::ring_spec_in(&ctx, egui::vec2(120.0, 32.0));
        assert_eq!(
            (spec.w, spec.gap, spec.alpha, spec.inner),
            (2.0, 0.0, 1.0, 1.0)
        );
        assert_eq!(spec.reach(), 3.0);
        let rect = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(120.0, 32.0));
        let shapes = button::ring_shapes(rect, egui::CornerRadius::same(4), spec, &t);
        assert_eq!(shapes.len(), 2, "the inner line, then the ring");
        assert_eq!(button::size_base(&ctx, ControlSize::Regular), 32.0);
        assert_eq!(button::size_base(&ctx, ControlSize::Large), 40.0);
        let regular = button::text_button_width_for(&ctx, 50.0, false, ControlSize::Regular);
        let large = button::text_button_width_for(&ctx, 50.0, false, ControlSize::Large);
        assert_eq!((regular, large), (74.0, 82.0), "12 and 16 px of padding");
        assert_eq!(button::icon_size_in(&ctx), 16.0);
        assert_eq!(button::icon_gap_in(&ctx), 8.0);
    }
}

#[test]
fn every_other_pair_is_untouched() {
    let mut fails = Vec::new();
    for skin in Skin::all() {
        for th in Theme::all() {
            // The KDE Breeze pair has its own controls (`kde_controls.rs`).
            if Tokens::uses_windows_fluent(skin, th)
                || Tokens::uses_kde_flat(skin, th)
                || Tokens::uses_macos_flat(skin, th)
            {
                continue;
            }
            let t = Tokens::for_look(th, false, skin);
            let ctx = ctx_for(&t, skin);
            let who = format!("{} {}", skin.id(), th.id());
            if theme::is_windows_fluent(&ctx) {
                fails.push(format!("{who}: reads as windows fluent"));
            }
            if !t.macos_glass && !t.gnome_flat && !theme::is_macos_skin(&ctx) {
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
                if button::look(&t, Kind::Danger, State::Rest).edge != Some(t.blocked) {
                    fails.push(format!("{who}: Danger lost its red edge"));
                }
                if button::look(&t, Kind::Secondary, State::Rest).edge != Some(t.border) {
                    fails.push(format!("{who}: Secondary lost its border"));
                }
                if field::look(&t, State::Rest).edge != Some(t.border) {
                    fails.push(format!("{who}: the field lost its border"));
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

/// G3 6.6: a segmented control is one family with the sidebar's view switch: the track edge and the chosen segment's edge are the card
/// hairline (1.3), never the strong input stroke (1.13); the chosen segment is the card colour, the others rest on the field fill.
#[test]
fn a_segmented_control_is_on_the_hairline_not_the_strong_stroke() {
    for theme in PAIR {
        let t = windows(theme);
        let chosen = toggle::segment_look(&t, true, State::Rest);
        assert_eq!(
            chosen.edge,
            Some(t.line),
            "{theme:?}: the chosen segment's edge is the hairline"
        );
        assert_ne!(
            chosen.edge,
            Some(t.border),
            "{theme:?}: not the strong stroke"
        );
        assert_eq!(
            chosen.fill,
            Some(t.segment),
            "{theme:?}: the chosen segment is the card colour"
        );
        let plain = toggle::segment_look(&t, false, State::Rest);
        assert_eq!(plain.edge, None, "{theme:?}: a bare segment has no edge");
        assert_eq!(
            plain.fill,
            Some(t.input),
            "{theme:?}: a bare segment rests on the field fill"
        );
        assert!(contrast(chosen.text, chosen.fill.unwrap()) >= 4.5);
        assert!(contrast(plain.text, plain.fill.unwrap()) >= 4.5);
        // The track's hairline is painted from `t.line` (the kit's `record_control` marks it as a segmented control).
        let painted = run(&t, Skin::Windows, |ui| {
            let mut i = 0;
            toggle::Segmented::new("Layout", &["Free cards", "Columns", "Grid"])
                .show(ui, &t, &mut i);
        });
        let seg: Vec<_> = painted.iter().filter(|p| p.kind == "segmented").collect();
        assert_eq!(seg.len(), 1, "{theme:?}: one segmented control is recorded");
        assert!(
            (seg[0].rect.height() - 32.0).abs() < 0.6,
            "{theme:?}: 32 high"
        );
    }
}

/// G3 7.3: a switch can say "On" or "Off" beside it while its name stays the card's title (the label), so the title is not drawn twice.
#[test]
fn a_switch_can_say_on_or_off_and_keep_its_name() {
    let t = windows(Theme::Light);
    let ctx = ctx_for(&t, Skin::Windows);
    let mut widths = Vec::new();
    for words in [None, Some("On")] {
        let mut w = 0.0;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 200.0))),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut tg = Toggle::switch(true, "Announce agents that need you");
                if let Some(x) = words {
                    tg = tg.shown_as(x);
                }
                w = tg.show(ui, &t, Motion::default()).rect.width();
            });
        });
        widths.push(w);
    }
    assert!(
        widths[1] < widths[0] - 60.0,
        "the short words take far less room than the sentence: {widths:?}"
    );
}

/// G3 5.3 and 7.3: a link is a Subtle button with an accent label in this pair only; its accent holds 4.5:1 on every surface it sits on.
#[test]
fn a_link_label_is_the_accent_and_reads() {
    for theme in PAIR {
        let t = windows(theme);
        for ground in [t.app_bg, t.card, t.panel_top, t.selection] {
            assert!(
                contrast(t.accent, ground) >= 4.5,
                "{theme:?}: the accent link on {ground:?}"
            );
        }
    }
}

/// G2 7.3 and G4 7.2: a switch row says its name once. A bare toggle is the mark alone (46 wide in the GNOME pair, 38 in the KDE pair),
/// not the mark and its label.
#[test]
fn a_bare_switch_is_the_mark_alone() {
    for (skin, mark) in [(Skin::Gnome, 46.0), (Skin::Kde, 38.0)] {
        for theme in PAIR {
            let t = Tokens::for_look(theme, false, skin);
            let ctx = ctx_for(&t, skin);
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 400.0))),
                ..Default::default()
            };
            let mut w = (0.0, 0.0);
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let name = "Announce agents that need you";
                    let bare = Toggle::switch(true, name)
                        .bare()
                        .show(ui, &t, Motion::default());
                    let full = Toggle::switch(true, name).show(ui, &t, Motion::default());
                    w = (bare.rect.width(), full.rect.width());
                });
            });
            assert!(
                (w.0 - mark).abs() < 0.5,
                "{skin:?} {theme:?}: a bare switch is {} wide, want {mark}",
                w.0
            );
            assert!(
                w.1 > mark + 60.0,
                "{skin:?} {theme:?}: the labelled switch is {} wide",
                w.1
            );
        }
    }
}
