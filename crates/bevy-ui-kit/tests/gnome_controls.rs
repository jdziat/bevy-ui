//! The controls of the GNOME skin in the Dark and Light themes (G2 U3, `docs/design/bevy/g2-gnome.md` section 6): no control has a
//! stroke, the sizes and the ring are the spec's, the colour pairs read, and every other pair is untouched.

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

fn gnome(theme: Theme) -> Tokens {
    Tokens::for_look(theme, false, Skin::Gnome)
}

fn ctx_for(t: &Tokens, skin: Skin) -> egui::Context {
    let ctx = egui::Context::default();
    theme::install_look_fonts(&ctx, skin, t.macos_glass || t.gnome_flat);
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
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 600.0))),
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
    Button::new(Kind::Ghost, "Tidy up")
        .large()
        .show(ui, t, Motion::REDUCED);
    Button::new(Kind::Secondary, "Off")
        .enabled(false)
        .show(ui, t, Motion::REDUCED);
    TextField::new(&mut text, "Filter").show(ui, t);
    TextField::search(&mut text, "Search").show(ui, t);
    Select::new("Mode", &["One", "Two"]).show(ui, t, Motion::REDUCED, &mut sel);
    Toggle::switch(true, "On").show(ui, t, Motion::REDUCED);
    Toggle::switch(false, "Off").show(ui, t, Motion::REDUCED);
    Toggle::checkbox(true, "Check").show(ui, t, Motion::REDUCED);
    Toggle::radio(false, "Radio").show(ui, t, Motion::REDUCED);
    Toggle::checkbox(false, "Unchecked").show(ui, t, Motion::REDUCED);
}

#[test]
fn the_pair_is_the_gnome_flat_overlay() {
    for th in PAIR {
        let t = gnome(th);
        assert!(t.gnome_flat && !t.macos_glass);
        let ctx = ctx_for(&t, Skin::Gnome);
        assert!(theme::is_gnome_flat(&ctx) && !theme::is_macos_glass(&ctx));
    }
}

#[test]
fn nothing_has_a_stroke_and_the_sizes_are_the_gnome_scale() {
    let mut fails = Vec::new();
    for th in PAIR {
        let t = gnome(th);
        let painted = run(&t, Skin::Gnome, |ui| board(ui, &t));
        assert!(!painted.is_empty(), "{}: nothing recorded", th.id());
        for c in &painted {
            let w = format!("{} {} at {:?}", th.id(), c.kind, c.rect);
            // The one exception: an unchecked checkbox or radio is hollow, the field fill with a 1.5 px edge (spec 6.2).
            if matches!(c.kind.as_str(), "checkbox-off" | "radio-off") {
                if (c.stroke - 1.5).abs() > 0.01 {
                    fails.push(format!(
                        "{w}: unchecked box has a {} px edge, want 1.5",
                        c.stroke
                    ));
                }
            } else if c.stroke > 0.0 {
                fails.push(format!("{w}: {} px stroke", c.stroke));
            }
            let (rw, rh) = (c.rect.width(), c.rect.height());
            match c.kind.as_str() {
                "button-primary" | "button-secondary" | "button-ghost" | "button-danger" => {
                    if ![34.0, 42.0].contains(&rh.round()) {
                        fails.push(format!("{w}: {rh} high, want 34 or 42"));
                    }
                    if c.radius != Some(6.0) {
                        fails.push(format!("{w}: radius {:?}, want 6", c.radius));
                    }
                }
                "field" | "select" => {
                    if rh.round() != 34.0 {
                        fails.push(format!("{w}: {rh} high, want 34"));
                    }
                    if c.radius != Some(6.0) {
                        fails.push(format!("{w}: radius {:?}, want 6", c.radius));
                    }
                }
                "toggle-on" | "toggle-off" => {
                    if (rw, rh) != (46.0, 26.0) {
                        fails.push(format!("{w}: {rw} x {rh}, want 46 x 26"));
                    }
                }
                _ => {}
            }
        }
        let heights: Vec<f32> = painted
            .iter()
            .filter(|c| c.kind == "button-primary")
            .map(|c| c.rect.height().round())
            .collect();
        if heights != vec![34.0, 42.0] {
            fails.push(format!("{}: primary heights {heights:?}", th.id()));
        }
        let kinds: Vec<&str> = painted.iter().map(|c| c.kind.as_str()).collect();
        for want in [
            "button-danger",
            "field",
            "select",
            "toggle-on",
            "toggle-off",
            "checkbox-on",
            "radio-off",
            "checkbox-off",
        ] {
            if !kinds.contains(&want) {
                fails.push(format!("{}: no {want} recorded", th.id()));
            }
        }
    }
    problems(fails);
}

#[test]
fn the_colour_pairs_read_and_no_look_has_an_edge() {
    let mut fails = Vec::new();
    for th in PAIR {
        let t = gnome(th);
        for kind in Kind::ALL {
            for st in [
                State::Rest,
                State::Hover,
                State::Pressed,
                State::Focus,
                State::Busy,
            ] {
                let lk = button::look(&t, kind, st);
                if lk.edge.is_some() {
                    fails.push(format!("{} {kind:?} {st:?}: has an edge", th.id()));
                }
                // The ground of bare text is the pane (the bar is the card and reads the same within a step).
                let ground = lk.fill.unwrap_or(t.panel_top);
                let r = contrast(lk.text, ground);
                if r < 4.5 {
                    fails.push(format!("{} {kind:?} {st:?}: text {r:.2}:1", th.id()));
                }
            }
            let off = button::look(&t, kind, State::Disabled);
            if off.edge.is_some() {
                fails.push(format!("{} {kind:?} disabled: has an edge", th.id()));
            }
            let r = contrast(off.text, off.fill.unwrap_or(t.panel_top));
            if r < 2.0 {
                fails.push(format!("{} {kind:?} disabled text {r:.2}:1", th.id()));
            }
        }
        assert_eq!(
            button::look(&t, Kind::Primary, State::Rest).fill,
            Some([0x1c, 0x71, 0xd8])
        );
        assert_eq!(
            button::look(&t, Kind::Secondary, State::Rest).fill,
            Some(t.input)
        );
        assert_eq!(
            button::look(&t, Kind::Danger, State::Rest).fill,
            Some([0xc0, 0x1c, 0x28])
        );
        assert_eq!(button::look(&t, Kind::Ghost, State::Rest).fill, None);
        for st in [State::Rest, State::Hover, State::Focus, State::Disabled] {
            assert_eq!(field::look(&t, st).edge, None);
        }
        for checked in [false, true] {
            for st in [State::Rest, State::Hover, State::Pressed, State::Disabled] {
                let lk = toggle::look(&t, checked, st);
                if lk.edge.is_some() {
                    fails.push(format!("{} switch {checked} {st:?}: has an edge", th.id()));
                }
            }
        }
        // The off track is the 3:1 edge colour against the surfaces it sits on.
        let off = toggle::look(&t, false, State::Rest).fill.unwrap();
        for (n, g) in [
            ("pane", t.panel_top),
            ("card", t.card),
            ("bar", t.segment),
            ("sidebar", t.dune),
        ] {
            if contrast(off, g) < 3.0 {
                fails.push(format!(
                    "{} off track on the {n}: {:.2}:1",
                    th.id(),
                    contrast(off, g)
                ));
            }
        }
        for kind in [
            ChipKind::Blocked,
            ChipKind::Done,
            ChipKind::Working,
            ChipKind::Idle,
            ChipKind::Neutral,
        ] {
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
fn the_ring_is_two_px_inside_at_full_alpha_and_large_is_forty_two() {
    for th in PAIR {
        let t = gnome(th);
        let ctx = ctx_for(&t, Skin::Gnome);
        let spec = button::ring_spec_in(&ctx, egui::vec2(120.0, 34.0));
        assert_eq!((spec.w, spec.gap, spec.alpha), (2.0, -2.0, 1.0));
        assert_eq!(button::size_base(&ctx, ControlSize::Regular), 34.0);
        assert_eq!(button::size_base(&ctx, ControlSize::Large), 42.0);
        let regular = button::text_button_width_for(&ctx, 50.0, false, ControlSize::Regular);
        let large = button::text_button_width_for(&ctx, 50.0, false, ControlSize::Large);
        assert_eq!((regular, large), (74.0, 90.0), "12 and 20 px of padding");
        assert_eq!(button::icon_size_in(&ctx), 16.0);
        assert_eq!(button::icon_gap_in(&ctx), 8.0);
    }
}

#[test]
fn every_other_pair_is_untouched() {
    let mut fails = Vec::new();
    for skin in Skin::all() {
        for th in Theme::all() {
            // The Windows Fluent and KDE Breeze pairs have their own controls too (`windows_controls.rs`, `kde_controls.rs`).
            if Tokens::uses_gnome_flat(skin, th)
                || Tokens::uses_windows_fluent(skin, th)
                || Tokens::uses_kde_flat(skin, th)
                || Tokens::uses_macos_flat(skin, th)
            {
                continue;
            }
            let t = Tokens::for_look(th, false, skin);
            let ctx = ctx_for(&t, skin);
            let who = format!("{} {}", skin.id(), th.id());
            if theme::is_gnome_flat(&ctx) {
                fails.push(format!("{who}: reads as gnome flat"));
            }
            if !t.macos_glass {
                // Secondary keeps its edge and Large draws as Regular.
                if button::look(&t, Kind::Secondary, State::Rest)
                    .edge
                    .is_none()
                {
                    fails.push(format!("{who}: Secondary lost its edge"));
                }
                // The plain macOS skin has a Large of its own (the capsule, `g5-macos.md` 6.10).
                if !theme::is_macos_skin(&ctx)
                    && button::size_base(&ctx, ControlSize::Large)
                        != button::size_base(&ctx, ControlSize::Regular)
                {
                    fails.push(format!("{who}: Large is not Regular"));
                }
                if field::look(&t, State::Rest).edge.is_none() {
                    fails.push(format!("{who}: the field lost its edge"));
                }
                let m = skin.metrics();
                if button::icon_size_in(&ctx) != 14.0 || button::icon_gap_in(&ctx) != 6.0 {
                    fails.push(format!("{who}: icon slot moved"));
                }
                if toggle::look(&t, false, State::Rest).edge.is_none() {
                    fails.push(format!("{who}: the switch lost its edge"));
                }
                let _ = m;
                let painted = run(&t, skin, |ui| board(ui, &t));
                if !painted.is_empty() {
                    fails.push(format!("{who}: records controls outside the pairs"));
                }
            }
        }
    }
    problems(fails);
}

#[test]
fn an_unchecked_checkbox_edge_is_the_3_to_1_off_colour_on_every_surface() {
    let mut fails = Vec::new();
    for th in PAIR {
        let t = gnome(th);
        let edge = toggle::gnome_box_edge(&t, State::Rest);
        assert_eq!(edge, t.border);
        for (n, g) in [
            ("pane", t.panel_top),
            ("card", t.card),
            ("bar", t.segment),
            ("sidebar", t.dune),
        ] {
            if contrast(edge, g) < 3.0 {
                fails.push(format!(
                    "{} box edge on the {n}: {:.2}:1",
                    th.id(),
                    contrast(edge, g)
                ));
            }
        }
        assert_ne!(
            t.input,
            edge,
            "{}: the hollow box fill is not its edge",
            th.id()
        );
    }
    problems(fails);
}
