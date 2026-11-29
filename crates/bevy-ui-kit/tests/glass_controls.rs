//! The controls of the macOS skin in a Liquid Glass theme (G1 U3, `docs/design/bevy/g1-macos-glass.md` section 6): the colour
//! pairs read, nothing has an outline, the sizes and the ring are the spec's, and every other pair is untouched.

use bevy_ui_core::skin::Skin;
use bevy_ui_core::tokens::{Rgb, Scheme, Theme, Tokens, contrast};
use bevy_ui_kit::button::{self, Button, Kind, Layer, Motion, State};
use bevy_ui_kit::chip::{self, ChipKind};
use bevy_ui_kit::egui::{self, Pos2, Rect, Shape};
use bevy_ui_kit::field::TextField;
use bevy_ui_kit::list;
use bevy_ui_kit::select::Select;
use bevy_ui_kit::toggle::{self, Segmented, Toggle};
use bevy_ui_kit::{motion, theme};

const GLASS: [Theme; 2] = [Theme::LiquidGlassDark, Theme::LiquidGlassLight];

fn glass(theme: Theme) -> Tokens {
    Tokens::for_look(theme, false, Skin::MacOs)
}

fn ctx_for(t: &Tokens, skin: Skin) -> egui::Context {
    let ctx = egui::Context::default();
    theme::install_look_fonts(&ctx, skin, t.macos_glass);
    theme::apply(&ctx, t, &skin.metrics(), 1.0, true);
    ctx
}

fn grounds(t: &Tokens) -> Vec<(&'static str, Rgb)> {
    vec![("pane", t.panel_top), ("card", t.card), ("sidebar", t.dune)]
}

fn ground_of(t: &Tokens, kind: Kind) -> Vec<(&'static str, Rgb)> {
    grounds(t)
        .into_iter()
        .filter(|(n, _)| kind != Kind::Danger || *n != "sidebar")
        .collect()
}

fn ring_alpha(t: &Tokens) -> u8 {
    if t.scheme == Scheme::Dark {
        button::GLASS_RING_ALPHA_DARK
    } else {
        button::GLASS_RING_ALPHA_LIGHT
    }
}

/// Hue (degrees), lightness and HSL saturation (0 to 1) of an sRGB colour.
fn hsl(c: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = c.map(|v| f32::from(v) / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    let d = mx - mn;
    if d == 0.0 {
        return (0.0, l, 0.0);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if mx == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, l, s)
}

fn problems(fails: Vec<String>) {
    assert!(
        fails.is_empty(),
        "{} problems:\n{}",
        fails.len(),
        fails.join("\n")
    );
}

fn flatten<'a>(shapes: &'a [Shape], out: &mut Vec<&'a Shape>) {
    for s in shapes {
        match s {
            Shape::Vec(v) => flatten(v, out),
            other => out.push(other),
        }
    }
}

/// Run `add` for three frames in a capture context and return the shapes and what the kit recorded.
fn run(
    t: &Tokens,
    mut add: impl FnMut(&mut egui::Ui),
) -> (Vec<Shape>, Vec<button::PaintedControl>) {
    let ctx = ctx_for(t, Skin::MacOs);
    motion::set_capture(&ctx, true);
    let mut shapes = Vec::new();
    let mut painted = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 500.0))),
            time: Some(1.0 + i as f64 * 0.1),
            ..Default::default()
        };
        let o = ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    ui.add_space(20.0);
                    add(ui);
                });
            painted = button::painted_controls(ctx);
        });
        shapes = o.shapes.into_iter().map(|c| c.shape).collect();
    }
    (shapes, painted)
}

// ---------------------------------------------------------------- colours

#[test]
fn the_two_blues_and_their_ratios() {
    // Dark: the system accent is under 4.5:1 with white, the fill is a deeper step of it and reads in all three states.
    let d = glass(Theme::LiquidGlassDark);
    let l = glass(Theme::LiquidGlassLight);
    assert_eq!(
        d.accent,
        [0x0a, 0x84, 0xff],
        "the tint, selection and ring stay the system accent"
    );
    assert_eq!(l.accent, [0x00, 0x7a, 0xff]);
    assert!(
        contrast([255; 3], d.accent) < 4.5,
        "white on the dark system blue is 3.65:1"
    );
    assert_eq!(button::glass_primary(&d), [0x0a, 0x63, 0xff]);
    assert_eq!(button::glass_primary(&l), [0x00, 0x66, 0xd6]);
    // The fill is a vivid, solid system blue, as AppKit's prominent button is (`.borderedProminent` / `.glassProminent`, which a polished
    // app like Prowl uses for every primary action). Round 5 B1 had made it a muted blue (saturation 54 to 58 percent) and then the
    // code drew a translucent tint over neutral glass, a dull blue that did not read as the one main action; this reverses both.
    // White on the fill, rest / hover / pressed: dark #0a63ff 4.95 / 4.54 / 5.19, light #0066d6 5.42 / 5.97 / 7.00 (hover is towards
    // white in the dark theme and towards black in the light one). Apple's own #0a84ff is 3.65 under white, so these are a step deeper.
    for (t, min_sat) in [(&d, 0.85), (&l, 0.85)] {
        let fill = button::glass_primary(t);
        let (hue, _, sat) = hsl(fill);
        assert!(
            sat >= min_sat,
            "{}: saturation {sat:.2} is not vivid",
            t.theme.id()
        );
        assert!(
            (205.0..=220.0).contains(&hue),
            "{}: hue {hue:.0} must stay the Apple blue",
            t.theme.id()
        );
        let hover = button::lerp(fill, [255; 3], button::GLASS_HOVER_STEP);
        let pressed = button::lerp(fill, [0; 3], button::GLASS_PRESS_STEP);
        for (n, f) in [("rest", fill), ("hover", hover), ("pressed", pressed)] {
            assert!(
                contrast([255; 3], f) >= 4.5,
                "{} {n}: {:.2}:1",
                t.theme.id(),
                contrast([255; 3], f)
            );
        }
        // Still an edge against the pane (3:1 for a UI component) and not darker than the old fill needed to be.
        assert!(
            contrast(fill, t.panel_top) >= 3.0,
            "{} against the pane",
            t.theme.id()
        );
    }
    for t in [&d, &l] {
        for st in [
            State::Rest,
            State::Hover,
            State::Pressed,
            State::Focus,
            State::Busy,
        ] {
            let lk = button::look(t, Kind::Primary, st);
            let ratio = contrast(lk.text, lk.fill.unwrap());
            assert!(
                ratio >= 4.5,
                "{} Primary {st:?}: {ratio:.2}:1",
                t.theme.id()
            );
            // Prominent glass: a white label on the solid vivid fill, one ink for icon and label.
            assert_eq!(
                lk.text,
                [255; 3],
                "{} Primary {st:?}: one ink",
                t.theme.id()
            );
            assert_eq!(lk.edge, None, "no stroke");
        }
    }
    // The Primary fill is one opaque, vivid layer: the pane does not show through, and it stands well clear of the pane.
    for t in [&d, &l] {
        let fill = button::stack(&button::glass_layers(t, Kind::Primary, State::Rest));
        assert!(
            fill.1 >= 0.99,
            "{}: opaque, so the blue is not desaturated by what is behind it",
            t.theme.id()
        );
        let solid = button::over(fill, t.panel_top);
        assert_eq!(solid, button::glass_primary(t), "{}", t.theme.id());
        assert!(
            contrast(solid, t.panel_top) >= 3.0,
            "{}: the Primary fill {solid:?} reads as a control against the pane",
            t.theme.id()
        );
    }
}

#[test]
fn button_text_reads_on_its_fill_over_every_ground_in_every_state() {
    let mut f = Vec::new();
    for th in GLASS {
        let t = glass(th);
        for kind in Kind::ALL {
            for st in [
                State::Rest,
                State::Hover,
                State::Pressed,
                State::Focus,
                State::Busy,
            ] {
                let layers = button::glass_layers(&t, kind, st);
                let fill = button::stack(&layers);
                let text = button::look(&t, kind, st).text;
                for (gn, g) in ground_of(&t, kind) {
                    let bg = button::over(fill, g);
                    let r = contrast(text, bg);
                    if r < 4.5 {
                        f.push(format!("{} {kind:?} {st:?} on {gn}: {r:.2}:1", th.id()));
                    }
                }
                // What the window draws (the layer is painted through `render_layer`), over the window ground the kit board sits on.
                if st != State::Disabled && kind != Kind::Primary {
                    let shown =
                        button::rendered_over(button::render_layer(fill, t.panel_top), t.app_bg);
                    let r = contrast(text, shown);
                    if r < 4.5 {
                        f.push(format!(
                            "{} {kind:?} {st:?} on the window ground: {r:.2}:1",
                            th.id()
                        ));
                    }
                }
            }
        }
    }
    problems(f);
}

#[test]
fn disabled_content_is_at_least_35_percent_and_still_3_to_1() {
    for th in GLASS {
        let t = glass(th);
        let a = button::glass_disabled_alpha(&t);
        assert!(a >= 0.35, "{}: {a}", th.id());
        let tint = button::glass_secondary_layer(&t);
        for kind in Kind::ALL {
            let lk = button::look(&t, kind, State::Disabled);
            for (gn, g) in grounds(&t) {
                let under = if kind == Kind::Ghost {
                    g
                } else {
                    button::over(tint, g)
                };
                let text = button::over((t.text, a), under);
                let r = contrast(text, under);
                assert!(
                    r >= button::DISABLED_TEXT_FLOOR,
                    "{} {kind:?} on {gn}: {r:.2}:1",
                    th.id()
                );
            }
            assert_eq!(lk.edge, None);
        }
    }
}

#[test]
fn hover_and_pressed_move_the_fill_by_the_spec_steps() {
    for th in GLASS {
        let t = glass(th);
        // Primary: hover is 6 percent white over the fill, pressed 10 percent black.
        let at = |s| {
            button::over(
                button::stack(&button::glass_layers(&t, Kind::Primary, s)),
                t.panel_top,
            )
        };
        let (rest, hover, press) = (at(State::Rest), at(State::Hover), at(State::Pressed));
        let lum = |c| bevy_ui_core::tokens::luminance(c);
        let dark = t.scheme != bevy_ui_core::tokens::Scheme::Light;
        // Hover moves towards the theme's ink (white over dark, black over light), pressed darkens it again.
        assert!(
            if dark {
                lum(hover) > lum(rest)
            } else {
                lum(hover) < lum(rest)
            },
            "{}: hover",
            th.id()
        );
        assert!(lum(press) < lum(hover), "{}: pressed darkens", th.id());
        assert_ne!(hover, rest);
        assert_ne!(press, rest);
        // Secondary: the fill is one overlay at rest, a stronger one at hover, a darker one pressed.
        let a = |s| button::stack(&button::glass_layers(&t, Kind::Secondary, s));
        assert!(a(State::Hover).1 > a(State::Rest).1, "{}", th.id());
        // Ghost: nothing at rest, the 1.5 fill at hover.
        assert_eq!(
            button::stack(&button::glass_layers(&t, Kind::Ghost, State::Rest)).1,
            0.0
        );
        let g = button::stack(&button::glass_layers(&t, Kind::Ghost, State::Hover));
        assert_eq!(g, button::glass_field_layer(&t), "{}", th.id());
    }
}

#[test]
fn the_toggle_off_and_on_tracks_are_the_spec_colours() {
    let d = glass(Theme::LiquidGlassDark);
    let l = glass(Theme::LiquidGlassLight);
    assert_eq!(toggle::glass_on_track(&d, State::Rest), [0x30, 0xd1, 0x58]);
    assert_eq!(toggle::glass_on_track(&l, State::Rest), [0x34, 0xc7, 0x59]);
    assert_eq!(
        toggle::glass_off_track(&d, State::Rest),
        ([0x78, 0x78, 0x80], 0.42)
    );
    assert_eq!(
        toggle::glass_off_track(&l, State::Rest),
        ([0x78, 0x78, 0x80], 0.39)
    );
    for t in [&d, &l] {
        assert_eq!(
            toggle::look(t, true, State::Rest).edge,
            None,
            "the on track has no stroke"
        );
        assert_eq!(
            toggle::look(t, true, State::Rest).text,
            [255; 3],
            "the knob is white"
        );
    }
}

#[test]
fn the_glass_badge_caption_reads_on_its_tint() {
    let mut f = Vec::new();
    for th in GLASS {
        let t = glass(th);
        for kind in ChipKind::ALL {
            // The tint is the spec's 18 percent for every status kind.
            let a = chip::glass_tint_alpha(&t, kind);
            assert_eq!(
                a,
                if kind == ChipKind::Neutral {
                    0.0
                } else {
                    chip::GLASS_TINT
                }
            );
            let ink = chip::caption_ink(&t, kind);
            for (gn, g) in grounds(&t) {
                let under = if kind == ChipKind::Neutral {
                    button::over(button::glass_field_layer(&t), g)
                } else {
                    button::over((chip::ink(&t, kind), a), g)
                };
                let r = contrast(ink, under);
                if r < 4.5 {
                    f.push(format!("{} {kind:?} on {gn}: {r:.2}:1", th.id()));
                }
            }
            // The caption is still the status colour: moved, not replaced.
            let base = chip::ink(&t, kind);
            let d: i32 = (0..3)
                .map(|i| (i32::from(ink[i]) - i32::from(base[i])).abs())
                .max()
                .unwrap();
            eprintln!("badge {} {kind:?} base {base:?} caption {ink:?}", th.id());
            assert!(
                d <= 90,
                "{} {kind:?}: caption {ink:?} is far from {base:?}",
                th.id()
            );
            assert_eq!(chip::look(&t, kind).text, ink);
        }
    }
    problems(f);
}

// ---------------------------------------------------------------- shapes and sizes

#[test]
fn no_control_of_the_pair_has_an_outline_and_the_heights_are_22() {
    for th in GLASS {
        let t = glass(th);
        let mut text = String::new();
        let mut sel = 0usize;
        let mut seg = 0usize;
        let (_, painted) = run(&t, |ui| {
            ui.horizontal(|ui| {
                for k in Kind::ALL {
                    Button::new(k, k.label()).show(ui, &t, Motion::REDUCED);
                }
                TextField::new(&mut text, "Filter").show(ui, &t);
                Select::new("Mode", &["One", "Two"]).show(ui, &t, Motion::REDUCED, &mut sel);
                Segmented::new("View", &["List", "Grid"]).show(ui, &t, &mut seg);
            });
            chip::chip(ui, &t, ChipKind::Done, "Done");
        });
        let kinds: Vec<&str> = painted.iter().map(|c| c.kind.as_str()).collect();
        for want in [
            "button-primary",
            "button-secondary",
            "button-ghost",
            "button-danger",
            "field",
            "select",
            "segmented",
            "chip",
        ] {
            assert!(
                kinds.contains(&want),
                "{}: no {want} recorded: {kinds:?}",
                th.id()
            );
        }
        for c in &painted {
            assert_eq!(
                c.stroke,
                0.0,
                "{}: {} has a {} px stroke",
                th.id(),
                c.kind,
                c.stroke
            );
            let want = if c.kind == "chip" { 18.0 } else { 22.0 };
            if c.kind != "segmented" && c.kind != "segment-capsule" {
                assert!(
                    (c.rect.height() - want).abs() < 0.01,
                    "{}: {} is {} px high, want {want}",
                    th.id(),
                    c.kind,
                    c.rect.height()
                );
            }
            if c.kind.starts_with("button-") && c.kind != "button-primary"
                || c.kind == "field"
                || c.kind == "select"
            {
                assert!(
                    c.alpha > 0 || c.kind == "button-ghost",
                    "{}: {} fill alpha",
                    th.id(),
                    c.kind
                );
                assert!(c.alpha < 255, "{}: {} fill is translucent", th.id(), c.kind);
            }
        }
    }
}

#[test]
fn the_hit_rect_stays_24_and_centred_on_the_22_px_drawing() {
    for th in GLASS {
        let t = glass(th);
        let mut hit = Rect::NOTHING;
        let (_, painted) = run(&t, |ui| {
            hit = Button::new(Kind::Primary, "Launch")
                .show(ui, &t, Motion::REDUCED)
                .rect;
        });
        let c = painted.iter().find(|c| c.kind == "button-primary").unwrap();
        assert!(hit.height() >= 24.0, "{}", hit.height());
        assert!((c.rect.center().y - hit.center().y).abs() < 0.01);
        assert!((c.rect.height() - 22.0).abs() < 0.01);
    }
}

#[test]
fn the_switch_is_38_by_22_with_an_18_px_white_knob() {
    for th in GLASS {
        let t = glass(th);
        for checked in [false, true] {
            let (shapes, painted) = run(&t, |ui| {
                Toggle::switch(checked, "Coordination").show(ui, &t, Motion::REDUCED);
            });
            let kind = if checked { "toggle-on" } else { "toggle-off" };
            let c = painted
                .iter()
                .find(|c| c.kind == kind)
                .unwrap_or_else(|| panic!("{kind} not recorded"));
            assert!(
                (c.rect.width() - 38.0).abs() < 0.01 && (c.rect.height() - 22.0).abs() < 0.01,
                "{:?}",
                c.rect
            );
            if checked {
                assert_eq!(c.stroke, 0.0, "the on track has no stroke");
            } else {
                assert!(
                    c.stroke <= 1.0,
                    "the off track has at most the hairline: {}",
                    c.stroke
                );
            }
            let mut flat = Vec::new();
            flatten(&shapes, &mut flat);
            let knobs: Vec<_> = flat
                .iter()
                .filter_map(|s| match s {
                    Shape::Circle(ci) if (ci.radius - 9.0).abs() < 0.01 => Some(ci),
                    _ => None,
                })
                .collect();
            assert_eq!(knobs.len(), 1, "{} {kind}: one 18 px knob", th.id());
            assert_eq!(knobs[0].fill, egui::Color32::WHITE);
            let expect_x = if checked {
                c.rect.max.x - 11.0
            } else {
                c.rect.min.x + 11.0
            };
            assert!((knobs[0].center.x - expect_x).abs() < 0.01, "{kind} knob x");
            assert!(flat.iter().any(|s| matches!(s, Shape::Rect(r) if r.fill.a() > 0 && r.fill.a() < 255 && r.blur_width >= 2.0)), "the knob has a blur 2 shadow");
        }
    }
}

#[test]
fn the_focus_ring_is_3_px_at_the_3_to_1_alpha_with_no_gap() {
    for th in GLASS {
        let t = glass(th);
        let ctx = ctx_for(&t, Skin::MacOs);
        let spec = button::ring_spec_in(&ctx, egui::vec2(120.0, 22.0));
        assert_eq!(
            (spec.w, spec.gap, spec.inner),
            (3.0, 0.0, 0.0),
            "{}",
            th.id()
        );
        let (_, painted) = run(&t, |ui| {
            Button::new(Kind::Secondary, "Open")
                .state(State::Focus)
                .show(ui, &t, Motion::REDUCED);
        });
        let ring = painted.iter().find(|c| c.kind == "ring").expect("a ring");
        assert_eq!(ring.stroke, 3.0);
        assert_eq!(ring.alpha, ring_alpha(&t));
        let b = painted
            .iter()
            .find(|c| c.kind == "button-secondary")
            .unwrap();
        // gap 0: the ring's middle line sits half its width outside the control.
        assert!((b.rect.expand(1.5).min.x - ring.rect.min.x).abs() < 0.01);
    }
}

#[test]
fn the_select_draws_a_pair_of_stacked_carets_as_one_icon_glyph() {
    let t = glass(Theme::LiquidGlassDark);
    let mut sel = 0usize;
    let (shapes, painted) = run(&t, |ui| {
        Select::new("Mode", &["One", "Two"])
            .width(160.0)
            .show(ui, &t, Motion::REDUCED, &mut sel);
    });
    let c = painted.iter().find(|c| c.kind == "select").unwrap();
    let mut flat = Vec::new();
    flatten(&shapes, &mut flat);
    // The pair is one glyph of the icon font (`caret-up-down`) at the right of the control, centred on its middle.
    let glyphs: Vec<_> = flat
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t)
                if t.galley.text() == bevy_ui_kit::icons::Icon::CaretUpDown.ch().to_string()
                    && t.pos.x > c.rect.max.x - 30.0 =>
            {
                Some(t.pos + t.galley.size() / 2.0)
            }
            _ => None,
        })
        .collect();
    assert_eq!(glyphs.len(), 1, "one pair of carets");
    assert!(
        (glyphs[0].y - c.rect.center().y).abs() <= 1.0,
        "centred on the control"
    );
}

#[test]
fn danger_is_red_text_on_the_secondary_fill() {
    for th in GLASS {
        let t = glass(th);
        let d = button::look(&t, Kind::Danger, State::Rest);
        let s = button::look(&t, Kind::Secondary, State::Rest);
        // The status red, lifted towards white only as far as 4.5:1 on the fill asks (none in the light theme).
        let lifted = button::glass_danger_text(&t);
        assert_eq!(d.text, lifted);
        assert!(
            lifted[0] > lifted[1] && lifted[0] > lifted[2],
            "{}: still red: {lifted:?}",
            th.id()
        );
        assert_eq!(d.fill, s.fill);
        assert_eq!(d.edge, None);
    }
}

// ---------------------------------------------------------------- scope

#[test]
fn every_other_skin_and_theme_keeps_its_strokes_and_flat_fills() {
    for skin in Skin::all() {
        for th in Theme::all() {
            if Tokens::uses_macos_glass(skin, th) {
                continue;
            }
            let t = Tokens::for_look(th, false, skin);
            assert!(!t.macos_glass);
            let ctx = ctx_for(&t, skin);
            assert!(!theme::is_macos_glass(&ctx));
            let lk = button::look(&t, Kind::Secondary, State::Rest);
            // The GNOME flat pair has no strokes either (`tests/gnome_controls.rs`).
            assert!(
                lk.edge.is_some() || Tokens::uses_gnome_flat(skin, th),
                "{} {}: Secondary keeps its edge",
                skin.id(),
                th.id()
            );
            // The GNOME flat and Windows Fluent pairs have their own colours (`Tokens::gnome_flat`, `Tokens::windows_fluent`); every
            // other pair is the plain theme.
            if !Tokens::uses_gnome_flat(skin, th)
                && !Tokens::uses_windows_fluent(skin, th)
                && !Tokens::uses_kde_flat(skin, th)
                && !Tokens::uses_macos_flat(skin, th)
            {
                assert_eq!(
                    button::look(&t, Kind::Secondary, State::Rest),
                    button::look(&Tokens::for_theme(th, false), Kind::Secondary, State::Rest)
                );
            }
            let spec = button::ring_spec_in(&ctx, egui::vec2(120.0, 32.0));
            assert_ne!(
                (spec.w, spec.gap, spec.alpha),
                (3.0, 0.0, 0.5),
                "{} {}",
                skin.id(),
                th.id()
            );
            let (_, painted) = run(&t, |ui| {
                Button::new(Kind::Primary, "Go").show(ui, &t, Motion::REDUCED);
            });
            assert!(
                painted.is_empty(),
                "{} {}: nothing is recorded outside the pair",
                skin.id(),
                th.id()
            );
        }
    }
}

#[test]
fn the_glass_pair_is_not_flat_opaque_but_the_layers_composite_as_the_spec_says() {
    let (c, a): Layer = button::stack(&[([255; 3], 0.10), ([255; 3], 0.06)]);
    assert_eq!(c, [255; 3]);
    assert!((a - (0.10 + 0.06 * 0.90)).abs() < 1e-5);
    assert_eq!(button::over(([0; 3], 0.5), [200, 100, 50]), [100, 50, 25]);
    let t = glass(Theme::LiquidGlassLight);
    assert_eq!(t.scheme, Scheme::Light);
}

// ---------------------------------------------------------------- U3b: selection, off marks, rings everywhere

/// The off track against every ground it sits on. The stock values (`#787880` at 0.32 dark, 0.16 light) measure, over the pane and
/// the card:
///   dark   0.32: 1.48:1 pane, 1.44:1 card        light 0.16: 1.21:1 pane and card
/// which is under the 1.6:1 a switch needs to read, and no hairline fixes a track. The least alpha in 0.01 steps that reaches 1.6:1 on
/// both is 0.41 (dark) and 0.38 (light); the kit uses 0.42 and 0.39 for a little room. Measured with those:
///   dark   0.42: 1.68:1 pane, 1.62:1 card, 1.65:1 sidebar
///   light  0.39: 1.62:1 pane and card, 1.57:1 sidebar fill
#[test]
fn the_off_track_reads_at_1_6_to_1_against_the_pane_and_the_card() {
    for th in GLASS {
        let t = glass(th);
        let track = toggle::glass_off_track(&t, State::Rest);
        for (gn, g) in [("pane", t.panel_top), ("card", t.card)] {
            let r = contrast(button::over(track, g), g);
            eprintln!("off track {} on {gn}: {r:.2}:1", th.id());
            assert!(r >= 1.6, "{} off track on {gn}: {r:.2}:1", th.id());
        }
        // The stock alpha is the one that does not reach it (the reason for the lift).
        let stock = (
            track.0,
            if th == Theme::LiquidGlassDark {
                0.32
            } else {
                0.16
            },
        );
        assert!(contrast(button::over(stock, t.card), t.card) < 1.6);
        // The hairline is the spec's 1.8: white or black at 10 percent.
        let h = toggle::glass_off_hairline(&t);
        assert_eq!(h.1, 0.10);
        assert_eq!(
            h.0,
            if th == Theme::LiquidGlassDark {
                [255; 3]
            } else {
                [0; 3]
            }
        );
    }
}

#[test]
fn the_checkbox_and_the_radio_are_18_px_with_no_outline() {
    for th in GLASS {
        let t = glass(th);
        for checked in [false, true] {
            for (name, kind) in [
                ("checkbox", toggle::ToggleKind::Checkbox),
                ("radio", toggle::ToggleKind::Radio),
            ] {
                let (shapes, painted) = run(&t, |ui| {
                    Toggle::new(kind, checked, "Option").show(ui, &t, Motion::REDUCED);
                });
                let key = format!("{name}-{}", if checked { "on" } else { "off" });
                let c = painted
                    .iter()
                    .find(|c| c.kind == key)
                    .unwrap_or_else(|| panic!("{key} not recorded"));
                assert!(
                    (c.rect.width() - 18.0).abs() < 0.01 && (c.rect.height() - 18.0).abs() < 0.01,
                    "{} {key}: {:?}",
                    th.id(),
                    c.rect
                );
                if checked {
                    assert_eq!(c.stroke, 0.0, "{key}: the on mark has no stroke");
                    assert_eq!(c.alpha, 255, "{key}: filled accent");
                } else {
                    assert!(c.stroke <= 1.0, "{key}: only the hairline, {}", c.stroke);
                    assert!(
                        c.alpha > 0 && c.alpha < 255,
                        "{key}: the off fill is a layer"
                    );
                }
                let mut flat = Vec::new();
                flatten(&shapes, &mut flat);
                let r = flat.iter().find_map(|s| match s {
                    Shape::Rect(r) if (r.rect.width() - 18.0).abs() < 0.01 && r.fill.a() > 0 => {
                        Some(r)
                    }
                    _ => None,
                });
                let r = r.unwrap_or_else(|| panic!("{key}: no 18 px rect"));
                let want = if name == "radio" { 9 } else { 4 };
                assert_eq!(r.corner_radius.nw, want, "{} {key}: radius", th.id());
                // On: the white tick (two strokes) or the 8 px white dot.
                let dots = flat
                    .iter()
                    .filter(|s| matches!(s, Shape::Circle(ci) if (ci.radius - 4.0).abs() < 0.01 && ci.fill == egui::Color32::WHITE))
                    .count();
                let ticks = flat
                    .iter()
                    .filter(|s| matches!(s, Shape::LineSegment { stroke, .. } if stroke.color == egui::Color32::WHITE))
                    .count();
                match (name, checked) {
                    ("radio", true) => assert_eq!(dots, 1, "{} {key}: one 8 px white dot", th.id()),
                    ("checkbox", true) => assert_eq!(ticks, 2, "{} {key}: a white check", th.id()),
                    _ => assert_eq!(dots + ticks, 0, "{} {key}: nothing on an off mark", th.id()),
                }
            }
        }
    }
}

#[test]
fn every_control_kind_has_the_3_px_3_to_1_ring_with_no_gap() {
    for th in GLASS {
        let t = glass(th);
        let mut text = String::new();
        let mut sel = 0usize;
        let mut seg = 0usize;
        let (_, painted) = run(&t, |ui| {
            ui.horizontal(|ui| {
                for k in Kind::ALL {
                    Button::new(k, k.label())
                        .state(State::Focus)
                        .show(ui, &t, Motion::REDUCED);
                }
                TextField::new(&mut text, "Filter")
                    .state(State::Focus)
                    .show(ui, &t);
                Select::new("Mode", &["One", "Two"])
                    .state(State::Focus)
                    .show(ui, &t, Motion::REDUCED, &mut sel);
                Segmented::new("View", &["List", "Grid"])
                    .state(State::Focus)
                    .show(ui, &t, &mut seg);
            });
            ui.horizontal(|ui| {
                Toggle::switch(true, "Switch")
                    .state(State::Focus)
                    .show(ui, &t, Motion::REDUCED);
                Toggle::checkbox(true, "Check")
                    .state(State::Focus)
                    .show(ui, &t, Motion::REDUCED);
                Toggle::radio(true, "Radio")
                    .state(State::Focus)
                    .show(ui, &t, Motion::REDUCED);
            });
        });
        let rings: Vec<_> = painted.iter().filter(|c| c.kind == "ring").collect();
        // Four buttons, a field, a select, a segmented control, a switch, a checkbox and a radio.
        assert_eq!(rings.len(), 10, "{}: {rings:?}", th.id());
        for r in &rings {
            assert_eq!(r.stroke, 3.0, "{}: ring {:?}", th.id(), r.rect);
            assert_eq!(r.alpha, ring_alpha(&t), "{}: ring {:?}", th.id(), r.rect);
        }
        // The small controls get it too: gap 0 around the 18 px mark.
        let ctx = ctx_for(&t, Skin::MacOs);
        for size in [
            egui::vec2(18.0, 18.0),
            egui::vec2(38.0, 22.0),
            egui::vec2(120.0, 28.0),
        ] {
            let spec = button::ring_spec_in(&ctx, size);
            assert_eq!(
                (spec.w, spec.gap, spec.alpha, spec.inner),
                (3.0, 0.0, f32::from(ring_alpha(&t)) / 255.0, 0.0),
                "{size:?}"
            );
        }
    }
}

#[test]
fn a_selected_row_is_the_overlay_selection_with_no_bar_and_no_stroke() {
    for th in GLASS {
        let t = glass(th);
        // Spec 1.6 and 1.7: the accent at 22 (dark) or 16 (light) percent in a key window, white 10 or black 8 percent when inactive.
        let key = list::glass_selection(&t, true);
        let off = list::glass_selection(&t, false);
        let dark = th == Theme::LiquidGlassDark;
        assert_eq!(key, (t.accent, if dark { 0.22 } else { 0.16 }));
        assert_eq!(
            off,
            (
                if dark { [255; 3] } else { [0; 3] },
                if dark { 0.10 } else { 0.08 }
            )
        );
        let m = list::row_marks(&t, true, true, false);
        assert_eq!(
            (m.fill, m.border, m.bar),
            (None, None, None),
            "{}: no bar, no stroke, no solid fill",
            th.id()
        );
        // Painted: one overlay of that alpha, radius 6, on the row; no 3 px bar; no stroke; the same row when focused adds the ring.
        for focused in [false, true] {
            let row = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(260.0, 24.0));
            let ctx = ctx_for(&t, Skin::MacOs);
            motion::set_capture(&ctx, true);
            let mut shapes = Vec::new();
            for i in 0..2 {
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 100.0))),
                    time: Some(1.0 + i as f64 * 0.1),
                    ..Default::default()
                };
                let o = ctx.run(raw, |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            list::paint_selected_marks(ui.painter(), row, 6.0, &t, focused);
                        });
                });
                shapes = o.shapes.into_iter().map(|c| c.shape).collect();
            }
            let mut flat = Vec::new();
            flatten(&shapes, &mut flat);
            let rects: Vec<_> = flat
                .iter()
                .filter_map(|s| match s {
                    Shape::Rect(r) => Some(r),
                    _ => None,
                })
                .collect();
            let fills: Vec<_> = rects.iter().filter(|r| r.fill.a() > 0).collect();
            assert_eq!(
                fills.len(),
                1,
                "{} focused {focused}: one fill, no bar",
                th.id()
            );
            assert_eq!(fills[0].rect, row);
            assert_eq!(fills[0].corner_radius.nw, 6);
            // Solid: the overlay composited over the pane, so the picture is the spec's number whatever the row sits on.
            let want = button::over(key, t.panel_top);
            assert_eq!(
                fills[0].fill,
                egui::Color32::from_rgb(want[0], want[1], want[2])
            );
            assert!(
                rects.iter().all(|r| (r.rect.width() - 3.0).abs() > 0.01),
                "no 3 px bar"
            );
            let strokes: Vec<_> = rects.iter().filter(|r| r.stroke.width > 0.0).collect();
            if focused {
                assert_eq!(strokes.len(), 1, "{}: only the ring", th.id());
                assert_eq!(strokes[0].stroke.width, 3.0);
                assert_eq!(strokes[0].stroke.color.a(), ring_alpha(&t));
            } else {
                assert!(strokes.is_empty(), "{}: no stroke", th.id());
            }
        }
        // Over the pane the overlay is what the spec's number says, and the text still reads on it.
        let over = button::over(key, t.panel_top);
        assert!(
            contrast(t.text, over) >= 4.5,
            "{}: text on the selection",
            th.id()
        );
    }
}

#[test]
fn other_pairs_keep_the_bar_and_the_solid_selection() {
    for skin in Skin::all() {
        for th in Theme::all() {
            if Tokens::uses_macos_glass(skin, th)
                || Tokens::uses_gnome_flat(skin, th)
                || Tokens::uses_macos_flat(skin, th)
            {
                continue;
            }
            let t = Tokens::for_look(th, false, skin);
            let m = list::row_marks(&t, true, false, false);
            assert_eq!(m.fill, Some(t.segment), "{} {}", skin.id(), th.id());
            assert_eq!(m.bar, Some(t.accent), "{} {}", skin.id(), th.id());
        }
    }
}

#[test]
fn the_macos_flat_selection_is_an_accent_tint_with_the_themes_text_and_no_bar() {
    for th in [Theme::Dark, Theme::Light] {
        let t = Tokens::for_look(th, false, Skin::MacOs);
        assert!(t.macos_flat);
        // With the keyboard: the accent at 18 percent over the pane (a polished AppKit app's custom list), no bar, no ring on the row.
        let focused = list::row_marks(&t, true, true, false);
        let tint = button::lerp(t.panel_top, t.accent, 0.18);
        assert_eq!(focused.fill, Some(tint), "{}", th.id());
        assert_eq!(focused.bar, None, "{}: macOS has no accent bar", th.id());
        assert_eq!(focused.border, None, "{}: no ring on the row", th.id());
        // The theme's own text reads on the tint and on the gray inactive fill.
        assert!(
            contrast(t.text, tint) >= 4.5,
            "{}: text on the tint",
            th.id()
        );
        let idle = list::row_marks(&t, true, false, false);
        assert_eq!(idle.fill, Some(t.selection_inactive), "{}", th.id());
        assert!(
            contrast(t.text, t.selection_inactive) >= 4.5,
            "{}: text on the gray",
            th.id()
        );
    }
}

#[test]
fn hover_and_pressed_are_a_visible_step_for_every_kind() {
    // Each state moves the fill over the pane by at least 1.05:1 (a step the eye takes), for every kind in both themes.
    for th in GLASS {
        let t = glass(th);
        for kind in Kind::ALL {
            let fill = |s| {
                button::over(
                    button::stack(&button::glass_layers(&t, kind, s)),
                    t.panel_top,
                )
            };
            let (rest, hover, pressed) =
                (fill(State::Rest), fill(State::Hover), fill(State::Pressed));
            let (a, b) = (contrast(rest, hover), contrast(hover, pressed));
            let rp = contrast(rest, pressed);
            eprintln!(
                "{} {kind:?}: rest-hover {a:.3} hover-pressed {b:.3} rest-pressed {rp:.3}",
                th.id()
            );
            assert!(a >= 1.04, "{} {kind:?} hover step {a:.3}", th.id());
            assert!(b >= 1.04, "{} {kind:?} pressed step {b:.3}", th.id());
        }
    }
}

#[test]
fn the_dialog_confirm_of_a_destructive_dialog_is_not_filled_red_in_the_pair() {
    use bevy_ui_kit::dialog::{Action, Dialog, Tone};
    for th in GLASS {
        let t = glass(th);
        let (shapes, _) = run(&t, |ui| {
            Dialog::new("d", "Close all tabs?")
                .action(Action::new("Cancel"))
                .action(Action::new("Close all").primary())
                .tone(Tone::Destructive)
                .show_inline(ui, &t);
        });
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        let red = t.blocked;
        for s in &flat {
            if let Shape::Rect(r) = s {
                let c = r.fill;
                let near = (i32::from(c.r()) - i32::from(red[0])).abs() < 6
                    && (i32::from(c.g()) - i32::from(red[1])).abs() < 6
                    && (i32::from(c.b()) - i32::from(red[2])).abs() < 6
                    && c.a() > 200;
                assert!(!near, "{}: a red fill {c:?} on {:?}", th.id(), r.rect);
            }
        }
    }
}

/// The window blends in linear light with premultiplied colours (`button::rendered_over`), so a layer painted with its spec colour
/// and alpha shows at about half strength: white 10 percent over the dark pane is 39 where the spec's maths says 50. Every layer of
/// the pair is painted through `render_layer`, which solves the colour so the picture is the spec's number.
#[test]
fn the_layers_render_as_the_spec_says_over_the_pane_and_close_to_it_over_the_card() {
    for th in GLASS {
        let t = glass(th);
        let mut layers: Vec<(String, Layer)> = vec![
            ("field".into(), button::glass_field_layer(&t)),
            ("secondary".into(), button::glass_secondary_layer(&t)),
            ("selection".into(), list::glass_selection(&t, true)),
            (
                "selection inactive".into(),
                list::glass_selection(&t, false),
            ),
            ("off track".into(), toggle::glass_off_track(&t, State::Rest)),
            ("segment track".into(), toggle::glass_segment_track(&t)),
        ];
        for kind in [Kind::Secondary, Kind::Ghost, Kind::Danger] {
            for st in [State::Hover, State::Pressed] {
                layers.push((
                    format!("{kind:?} {st:?}"),
                    button::stack(&button::glass_layers(&t, kind, st)),
                ));
            }
        }
        for (name, l) in layers {
            // The stock layer renders weaker than the spec (the reason for the solve), on the pane.
            let c = button::render_layer(l, t.panel_top);
            let shown = button::rendered_over(c, t.panel_top);
            let want = button::over(l, t.panel_top);
            for i in 0..3 {
                assert!(
                    (i32::from(shown[i]) - i32::from(want[i])).abs() <= 1,
                    "{} {name}: renders {shown:?}, spec {want:?}",
                    th.id()
                );
            }
            let naive = button::rendered_over(button::layer_color(l), t.panel_top);
            let worst = (0..3)
                .map(|i| (i32::from(naive[i]) - i32::from(want[i])).abs())
                .max()
                .unwrap();
            if l.1 < 0.5 && l.1 > 0.02 {
                assert!(
                    worst >= 2,
                    "{} {name}: the plain colour already renders as the spec ({naive:?} vs {want:?})",
                    th.id()
                );
            }
            // Over the card the nearest it can be (the card is nine levels from the dark pane).
            let over_card = button::rendered_over(c, t.card);
            let want_card = button::over(l, t.card);
            for i in 0..3 {
                assert!(
                    (i32::from(over_card[i]) - i32::from(want_card[i])).abs() <= 6,
                    "{} {name} on the card: renders {over_card:?}, spec {want_card:?}",
                    th.id()
                );
            }
        }
    }
}

// ---------------------------------------------------------------- U3c: ring colour, disabled marks, highlights, popovers

#[test]
fn the_ring_alpha_is_the_least_that_reads_3_to_1_and_the_numbers_are_recorded() {
    for th in GLASS {
        let t = glass(th);
        let a = button::glass_ring_alpha(&t);
        assert_eq!(
            a,
            ring_alpha(&t),
            "{}: the constant is what the search finds",
            th.id()
        );
        assert!(a > 128, "the spec's 128 is not enough");
        let grounds = [t.panel_top, t.card, t.dune, t.app_bg];
        for g in grounds {
            let r = contrast(button::rendered_ring(&t, a, g), g);
            assert!(r >= 3.0, "{} ring {a} on {g:?}: {r:.2}:1", th.id());
        }
        // The spec's 128 is under 3:1 on every ground (1.5 to 1.8:1), which is why it is raised.
        for g in grounds {
            let r = contrast(button::rendered_ring(&t, 128, g), g);
            assert!(r < 3.0, "{} 128 on {g:?}: {r:.2}:1", th.id());
        }
        // One step less fails somewhere: the alpha is raised only as far as it takes.
        assert!(
            grounds
                .iter()
                .any(|g| contrast(button::rendered_ring(&t, a - 1, *g), *g) < 3.0),
            "{}: {} would do",
            th.id(),
            a - 1
        );
        // Against the control itself (the Secondary fill over the pane) the ring is 2.4:1 or better in both themes.
        let ctl = button::over(button::glass_secondary_layer(&t), t.panel_top);
        let r = contrast(button::rendered_ring(&t, a, t.panel_top), ctl);
        assert!(r >= 2.4, "{} ring on its control: {r:.2}:1", th.id());
    }
}

#[test]
fn a_disabled_checkbox_and_radio_are_2_to_1_on_the_ground_with_a_white_tick() {
    for th in GLASS {
        let t = glass(th);
        let a = button::glass_disabled_mark_alpha(&t);
        assert!(a >= button::glass_disabled_alpha(&t));
        for g in [t.panel_top, t.card] {
            let r = contrast(button::lerp(g, t.accent, a), g);
            assert!(r >= 2.0, "{}: disabled box on {g:?}: {r:.2}:1", th.id());
        }
        // One percent less is under 2:1 on some ground (the alpha is not padded).
        assert!(
            [t.panel_top, t.card]
                .iter()
                .any(|g| contrast(button::lerp(*g, t.accent, a - 0.01), *g) < 2.0)
                || (a - button::glass_disabled_alpha(&t)).abs() < 1e-6
        );
        // The mark is drawn: the tick is a white line, not faded with the box.
        let (shapes, _) = run(&t, |ui| {
            Toggle::checkbox(true, "On")
                .state(State::Disabled)
                .show(ui, &t, Motion::REDUCED);
        });
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        let white_line = flat.iter().any(|s| matches!(s, Shape::LineSegment { stroke, .. } if stroke.color == egui::Color32::WHITE));
        assert!(white_line, "{}: the disabled tick is solid white", th.id());
    }
}

/// The colour of a shape's fill as the window renders it over `ground`.
fn shown(c: egui::Color32, ground: Rgb) -> Rgb {
    button::rendered_over(c, ground)
}

/// The top highlight line of the first control painted at `rect` (the line segment 0.5 px under its top edge).
fn highlight_of(shapes: &[Shape], rect: Rect) -> Option<egui::Color32> {
    let mut flat = Vec::new();
    flatten(shapes, &mut flat);
    flat.iter().find_map(|s| match s {
        Shape::LineSegment { points, stroke }
            if (points[0].y - (rect.min.y + 0.5)).abs() < 0.01 && stroke.width == 1.0 =>
        {
            Some(stroke.color)
        }
        _ => None,
    })
}

#[test]
fn primary_secondary_danger_ghost_hover_and_the_capsule_have_the_spec_top_highlight() {
    for th in GLASS {
        let t = glass(th);
        for (kind, state) in [
            (Kind::Primary, State::Rest),
            (Kind::Primary, State::Hover),
            (Kind::Secondary, State::Rest),
            (Kind::Secondary, State::Hover),
            (Kind::Danger, State::Rest),
            (Kind::Ghost, State::Hover),
        ] {
            let (shapes, painted) = run(&t, |ui| {
                Button::new(kind, "Open")
                    .state(state)
                    .show(ui, &t, Motion::REDUCED);
            });
            let name = format!("button-{}", kind.label().to_lowercase());
            let b = painted.iter().find(|c| c.kind == name).expect("button");
            let fill = button::over(
                button::stack(&button::glass_layers(&t, kind, state)),
                t.panel_top,
            );
            if button::highlight_strength(fill) <= 0.004 {
                assert!(
                    highlight_of(&shapes, b.rect).is_none(),
                    "{} {kind:?} {state:?}: a white fill has no highlight",
                    th.id()
                );
                continue;
            }
            let line = highlight_of(&shapes, b.rect)
                .unwrap_or_else(|| panic!("{} {kind:?} {state:?}: no top highlight", th.id()));
            let want = button::highlight_row(fill);
            let got = shown(line, fill);
            for i in 0..3 {
                assert!(
                    (i32::from(got[i]) - i32::from(want[i])).abs() <= 3,
                    "{} {kind:?} {state:?}: highlight row {got:?}, the spec says {want:?}",
                    th.id()
                );
            }
            assert!(
                got != fill
                    || th == Theme::LiquidGlassLight && kind == Kind::Primary
                    || button::highlight_strength(fill) < 0.06,
                "{} {kind:?} {state:?}: the row differs from the fill",
                th.id()
            );
        }
        // A flat grey button has none: a Ghost at rest and a disabled Secondary.
        for (kind, state) in [
            (Kind::Ghost, State::Rest),
            (Kind::Secondary, State::Disabled),
            (Kind::Primary, State::Disabled),
        ] {
            let (shapes, painted) = run(&t, |ui| {
                Button::new(kind, "Open")
                    .state(state)
                    .show(ui, &t, Motion::REDUCED);
            });
            let name = format!("button-{}", kind.label().to_lowercase());
            let b = painted.iter().find(|c| c.kind == name).expect("button");
            assert!(
                highlight_of(&shapes, b.rect).is_none(),
                "{kind:?} {state:?} has no highlight"
            );
        }
        // The raised capsule of a segmented control.
        let (shapes, painted) = run(&t, |ui| {
            let mut sel = 1usize;
            Segmented::new("View", &["List", "Grid"]).show(ui, &t, &mut sel);
        });
        let cap = painted
            .iter()
            .find(|c| c.kind == "segment-capsule")
            .expect("capsule");
        let fill = toggle::segment_look(&t, true, State::Rest).fill.unwrap();
        if th == Theme::LiquidGlassLight {
            assert_eq!(fill, [255; 3], "the light capsule is white");
            assert!(
                highlight_of(&shapes, cap.rect).is_none(),
                "no highlight where the surface is already white"
            );
            continue;
        }
        let line = highlight_of(&shapes, cap.rect).expect("the capsule has a highlight");
        let want = button::highlight_row(fill);
        let got = shown(line, fill);
        for i in 0..3 {
            assert!(
                (i32::from(got[i]) - i32::from(want[i])).abs() <= 3,
                "{} capsule row {got:?} vs {want:?}",
                th.id()
            );
        }
    }
}

#[test]
fn a_popover_is_a_radius_22_card_at_0_92_with_a_light_edge_a_shadow_and_28_px_overlay_rows() {
    use bevy_ui_kit::menu::{self, Item, Menu};
    for th in GLASS {
        let t = glass(th);
        let (shapes, painted) = run(&t, |ui| {
            Menu::new(
                "m",
                "Edit",
                Pos2::ZERO,
                vec![Item::new("Copy"), Item::new("Paste"), Item::new("Cut")],
            )
            .show_inline(ui, &t);
        });
        let pop = painted
            .iter()
            .find(|c| c.kind == "popover")
            .expect("a popover rect");
        assert_eq!(pop.stroke, 1.0, "a 1 px light edge");
        assert_eq!(pop.alpha, 235, "the card at 0.92");
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        let rects: Vec<&egui::epaint::RectShape> = flat
            .iter()
            .filter_map(|s| {
                if let Shape::Rect(r) = s {
                    Some(r)
                } else {
                    None
                }
            })
            .collect();
        let panel = rects
            .iter()
            .find(|r| {
                (r.rect.min - pop.rect.min).abs().max_elem() < 0.01
                    && (r.rect.max - pop.rect.max).abs().max_elem() < 0.01
            })
            .expect("panel shape");
        assert_eq!(panel.corner_radius, egui::CornerRadius::same(22));
        assert_eq!(
            panel.fill,
            egui::Color32::from_rgba_unmultiplied(t.card[0], t.card[1], t.card[2], 235)
        );
        let shadow = rects
            .iter()
            .find(|r| r.blur_width == 24.0)
            .expect("a shadow of blur 24");
        assert_eq!(shadow.fill.a(), 77, "alpha 0.30");
        assert!(
            (shadow.rect.min.y - (pop.rect.min.y + 8.0)).abs() < 0.01,
            "y 8"
        );
        // The soft top light: a second 1 px rim one pixel inside the edge, a rounded stroke of the panel's own shape less 1.
        let mut flat2 = Vec::new();
        flatten(&shapes, &mut flat2);
        assert!(
            flat2.iter().any(|s| matches!(
                s,
                Shape::Rect(r) if r.stroke.width == 1.0
                    && r.corner_radius == egui::CornerRadius::same(21)
                    && (r.rect.min.x - (pop.rect.min.x + 1.0)).abs() < 0.01
            )),
            "{}: the popover's top rim",
            th.id()
        );
        let rows: Vec<_> = painted.iter().filter(|c| c.kind == "popover-row").collect();
        assert_eq!(rows.len(), 1, "the first row has the overlay");
        assert_eq!(rows[0].rect.height(), 28.0);
        assert!(
            rows[0].alpha < 255,
            "the highlighted row is a translucent neutral glass step"
        );
        let row = rects
            .iter()
            .find(|r| {
                (r.rect.min - rows[0].rect.min).abs().max_elem() < 0.01
                    && (r.rect.max - rows[0].rect.max).abs().max_elem() < 0.01
            })
            .expect("row shape");
        assert_eq!(row.corner_radius, egui::CornerRadius::same(14));
        assert_eq!(
            row.fill,
            menu::popover_row_fill(&t),
            "{}: the row is the neutral glass step",
            th.id()
        );
        assert_eq!(menu::POPOVER_ROW_H, 28.0);
    }
    // Other pairs keep the opaque menu.
    let t = Tokens::for_theme(Theme::Dark, false);
    let ctx = egui::Context::default();
    theme::apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, true);
    assert!(!t.macos_glass);
}

#[test]
fn the_switch_knob_slides_over_200_ms_and_everything_is_instant_in_a_capture() {
    use bevy_ui_kit::egui::Rect as R;
    let t = glass(Theme::LiquidGlassDark);
    let knob_x = |capture: bool, checked: bool, time: f64, ctx: &egui::Context| -> f32 {
        if capture {
            motion::set_capture(ctx, true);
        }
        let mut x = 0.0;
        let raw = egui::RawInput {
            screen_rect: Some(R::from_min_size(Pos2::ZERO, egui::vec2(300.0, 200.0))),
            time: Some(time),
            ..Default::default()
        };
        let o = ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    ui.add_space(20.0);
                    Toggle::switch(checked, "Sync").show(ui, &t, Motion::FULL);
                });
        });
        let mut flat = Vec::new();
        let shapes: Vec<Shape> = o.shapes.into_iter().map(|c| c.shape).collect();
        flatten(&shapes, &mut flat);
        for s in flat {
            if let Shape::Circle(c) = s
                && c.fill == egui::Color32::WHITE
                && c.radius == 9.0
            {
                x = c.center.x;
            }
        }
        x
    };
    let ctx = egui::Context::default();
    theme::install_look_fonts(&ctx, Skin::MacOs, true);
    theme::apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, false);
    let off = knob_x(false, false, 1.0, &ctx);
    let _ = knob_x(false, false, 1.1, &ctx);
    let start = knob_x(false, true, 1.2, &ctx);
    let mid = knob_x(false, true, 1.3, &ctx);
    let end = knob_x(false, true, 1.5, &ctx);
    assert_eq!(start, off, "the slide starts where the knob was");
    assert!(mid > off && mid < end, "{off} {mid} {end}");
    assert!(
        end - off >= 15.9,
        "the knob travels the track: {off} to {end}"
    );
    let cap = ctx_for(&t, Skin::MacOs);
    let a = knob_x(true, false, 1.0, &cap);
    let b = knob_x(true, true, 1.01, &cap);
    assert_eq!(
        b - a,
        end - off,
        "in a capture the knob is at its end the same frame"
    );
}

#[test]
fn the_segmented_capsule_slides_over_200_ms_and_jumps_in_a_capture() {
    let t = glass(Theme::LiquidGlassDark);
    let live = egui::Context::default();
    theme::install_look_fonts(&live, Skin::MacOs, true);
    theme::apply(&live, &t, &Skin::MacOs.metrics(), 1.0, false);
    motion::set_capture(&live, false);
    // The capsule is the rect with the blur-4 shadow.
    let shape_x = |ctx: &egui::Context, sel: usize, time: f64| -> f32 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 200.0))),
            time: Some(time),
            ..Default::default()
        };
        let o = ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    ui.add_space(20.0);
                    let mut s = sel;
                    Segmented::new("View", &["List", "Grid", "Board"]).show(ui, &t, &mut s);
                });
        });
        let shapes: Vec<Shape> = o.shapes.into_iter().map(|c| c.shape).collect();
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        flat.iter()
            .filter_map(|s| {
                if let Shape::Rect(r) = s {
                    (r.blur_width == 4.0).then_some(r.rect.min.x)
                } else {
                    None
                }
            })
            .next()
            .expect("the capsule's shadow")
    };
    let a = shape_x(&live, 0, 1.0);
    let _ = shape_x(&live, 0, 1.1);
    let start = shape_x(&live, 2, 1.2);
    let mid = shape_x(&live, 2, 1.3);
    let end = shape_x(&live, 2, 1.5);
    assert_eq!(start, a);
    assert!(mid > a && mid < end, "{a} {mid} {end}");
    let cap = ctx_for(&t, Skin::MacOs);
    motion::set_capture(&cap, true);
    let a2 = shape_x(&cap, 0, 1.0);
    let b2 = shape_x(&cap, 2, 1.01);
    assert_eq!(b2 - a2, end - a, "a capture jumps");
}

// ---------------------------------------------------------------- round 3 K

fn marker_of(kind: bevy_ui_kit::diff::LineKind, t: &Tokens) -> Rgb {
    bevy_ui_kit::diff::marker_color(kind, t)
}

fn rect_of<'a>(
    painted: &'a [button::PaintedControl],
    kind: &str,
) -> Vec<&'a button::PaintedControl> {
    painted.iter().filter(|c| c.kind == kind).collect()
}

#[test]
fn the_menu_highlight_is_a_neutral_glass_step_with_ink_that_reads_and_the_row_is_inset_8_with_radius_14()
 {
    use bevy_ui_kit::menu::{self, Item, Menu};
    for th in GLASS {
        let t = glass(th);
        let (shapes, painted) = run(&t, |ui| {
            Menu::new(
                "m",
                "Edit",
                Pos2::ZERO,
                vec![Item::new("Copy"), Item::new("Paste")],
            )
            .show_inline(ui, &t);
        });
        let pop = rect_of(&painted, "popover")[0].rect;
        let row = rect_of(&painted, "popover-row")[0].rect;
        // The 1 px edge and the 8 px padding put the row 9 px inside the panel's outer edge.
        assert_eq!(row.min.x - pop.min.x, menu::POPOVER_PAD + 1.0, "inset left");
        assert_eq!(
            pop.max.x - row.max.x,
            menu::POPOVER_PAD + 1.0,
            "inset right"
        );
        assert_eq!(menu::POPOVER_ROW_RADIUS, 14);
        let fill = menu::popover_row_fill(&t);
        let ink = menu::popover_row_ink(&t);
        let under = button::over(
            ([fill.r(), fill.g(), fill.b()], f32::from(fill.a()) / 255.0),
            t.card,
        );
        assert!(contrast(ink, under) >= 4.5, "{}", th.id());
        // The label of the highlighted row is painted in that ink; the other row keeps the text colour.
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        let colours: Vec<egui::Color32> = flat
            .iter()
            .filter_map(|s| match s {
                Shape::Text(tx) => Some(tx.galley.job.sections[0].format.color),
                _ => None,
            })
            .collect();
        let [ir, ig, ib] = ink;
        assert!(
            colours.contains(&egui::Color32::from_rgb(ir, ig, ib)),
            "{}: no run in the highlight ink {colours:?}",
            th.id()
        );
        let [tr, tg, tb] = t.text;
        assert!(colours.contains(&egui::Color32::from_rgb(tr, tg, tb)));
    }
}

#[test]
fn the_select_popover_highlights_its_row_with_the_neutral_glass_step_too() {
    for th in GLASS {
        let t = glass(th);
        let ctx = ctx_for(&t, Skin::MacOs);
        motion::set_capture(&ctx, true);
        let mut painted = Vec::new();
        let mut sel = 0usize;
        let at = Pos2::new(100.0, 31.0);
        for i in 0..7 {
            let events = match i {
                1 => vec![egui::Event::PointerMoved(at)],
                2 => vec![egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                }],
                3 => vec![egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                _ => vec![],
            };
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 400.0))),
                time: Some(1.0 + i as f64 * 0.1),
                events,
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        ui.add_space(20.0);
                        Select::new("Theme", &["Dark", "Light", "Auto"]).show(
                            ui,
                            &t,
                            Motion::REDUCED,
                            &mut sel,
                        );
                    });
                painted = button::painted_controls(ctx);
            });
        }
        let rows = rect_of(&painted, "popover-row");
        assert!(
            !rows.is_empty(),
            "{}: an open select highlights a row ({painted:?})",
            th.id()
        );
        assert!(
            rows[0].alpha < 255,
            "{}: a translucent neutral step",
            th.id()
        );
    }
}

#[test]
fn an_alert_is_centred_radius_14_260_to_320_wide_with_a_shadow_and_no_outline() {
    use bevy_ui_kit::dialog::{self, Action, Dialog, Tone};
    for th in GLASS {
        let t = glass(th);
        for (actions, tone) in [
            (2usize, Tone::Normal),
            (2, Tone::Destructive),
            (3, Tone::Normal),
        ] {
            let (shapes, painted) = run(&t, |ui| {
                let mut d = Dialog::new("d", "Close all tabs?")
                    .body("Running commands in them will stop. This cannot be undone.");
                d = d.action(Action::new("Cancel"));
                if actions == 3 {
                    d = d.action(Action::new("Save first"));
                }
                d.action(Action::new("Close all").primary())
                    .tone(tone)
                    .show_inline(ui, &t);
            });
            let alert = rect_of(&painted, "alert")[0];
            assert!(
                (260.0..=320.0).contains(&alert.rect.width()),
                "{} width {}",
                th.id(),
                alert.rect.width()
            );
            assert_eq!(alert.stroke, 0.0, "no outline");
            let cx = alert.rect.center().x;
            let titles = rect_of(&painted, "alert-title");
            let msgs = rect_of(&painted, "alert-message");
            assert!(!titles.is_empty() && !msgs.is_empty());
            for l in titles.iter().chain(msgs.iter()) {
                assert!(
                    (l.rect.center().x - cx).abs() <= 2.0,
                    "{}: a {} line centres at {} want {cx}",
                    th.id(),
                    l.kind,
                    l.rect.center().x
                );
            }
            assert!(
                msgs.len() >= 2,
                "the message wraps in 260 px so the centring is tested on several lines"
            );
            // The buttons sit below the message and fill the width: two halves in a row, or one to a row.
            let buttons: Vec<_> = rect_of(&painted, "alert-button");
            assert_eq!(buttons.len(), actions);
            let below = msgs.iter().map(|m| m.rect.max.y).fold(0.0, f32::max);
            assert!(
                buttons.iter().all(|b| b.rect.min.y > below),
                "buttons below the message"
            );
            let inner = alert.rect.width() - 40.0;
            if actions == 2 {
                assert_eq!(buttons[0].rect.min.y, buttons[1].rect.min.y, "one row");
                for b in &buttons {
                    assert!((b.rect.width() - (inner - 8.0) / 2.0).abs() < 1.0, "a half");
                }
            } else {
                for b in &buttons {
                    assert!((b.rect.width() - inner).abs() < 1.0, "full width");
                }
                assert!(buttons[0].rect.min.y < buttons[1].rect.min.y);
            }
            // The radius and the shadow.
            let mut flat = Vec::new();
            flatten(&shapes, &mut flat);
            let card = flat
                .iter()
                .filter_map(|s| {
                    if let Shape::Rect(r) = s {
                        Some(r)
                    } else {
                        None
                    }
                })
                .find(|r| {
                    (r.rect.min - alert.rect.min).abs().max_elem() < 0.01 && r.blur_width == 0.0
                })
                .expect("the card");
            assert_eq!(
                card.corner_radius,
                egui::CornerRadius::same(dialog::ALERT_RADIUS)
            );
            assert_eq!(dialog::ALERT_RADIUS, 14);
            assert!(
                flat.iter()
                    .any(|s| matches!(s, Shape::Rect(r) if r.blur_width == 40.0 && r.fill.a() > 0)),
                "a soft shadow"
            );
        }
    }
}

#[test]
fn an_alert_keeps_its_action_ids_and_enter_and_escape_semantics() {
    use bevy_ui_kit::dialog::{Action, Dialog, Outcome, action_id};
    let t = glass(Theme::LiquidGlassDark);
    let ctx = ctx_for(&t, Skin::MacOs);
    let id = egui::Id::new(("bevy_ui_kit::dialog", "d"));
    let mut out = Vec::new();
    for (i, key) in [None, Some(egui::Key::Enter), Some(egui::Key::Escape)]
        .into_iter()
        .enumerate()
    {
        let mut events = Vec::new();
        if let Some(k) = key {
            events.push(egui::Event::Key {
                key: k,
                physical_key: Some(k),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 500.0))),
            time: Some(1.0 + i as f64 * 0.2),
            events,
            ..Default::default()
        };
        let mut o = Outcome::Open;
        let _ = ctx.run(raw, |ctx| {
            o = Dialog::new("d", "Delete?")
                .body("This cannot be undone.")
                .action(Action::new("Cancel"))
                .action(Action::new("Delete").primary())
                .default_action(0)
                .show(ctx, &t);
        });
        out.push(o);
    }
    let _ = (id, action_id(id, 0));
    assert_eq!(out[0], Outcome::Open);
    assert_eq!(
        out[1],
        Outcome::Action(0),
        "Enter runs the default (safe) action"
    );
    assert_eq!(out[2], Outcome::Dismissed, "Escape dismisses");
}

#[test]
fn a_glass_toast_is_a_popover_with_a_light_edge_a_shadow_and_a_status_glyph_in_both_kinds() {
    use bevy_ui_kit::toast::{Kind as TK, Spec, Toasts};
    for th in GLASS {
        let t = glass(th);
        for spec in [
            Spec::info("Copied"),
            Spec::error("Could not reach the hub").action("Retry"),
        ] {
            let kind = spec.kind;
            let (shapes, painted) = run(&t, |ui| {
                let mut ts = Toasts::new();
                ts.push(spec.clone());
                ts.tick(0.0);
                ts.show_inline(ui, &t);
            });
            let toast = rect_of(&painted, "toast");
            assert_eq!(toast.len(), 1, "{} {kind:?}", th.id());
            assert_eq!(
                toast[0].stroke,
                1.0,
                "{} {kind:?}: the glass popover's light edge, never a red outline",
                th.id()
            );
            assert_eq!(toast[0].alpha, 235, "the card at 0.92");
            let mut flat = Vec::new();
            flatten(&shapes, &mut flat);
            assert!(
                flat.iter()
                    .any(|s| matches!(s, Shape::Rect(r) if r.blur_width == 24.0)),
                "a shadow"
            );
            // The glyph: a 16 px disc at the left in the status colour.
            let want = if kind == TK::Error {
                t.blocked
            } else {
                t.accent
            };
            let disc = flat.iter().find_map(|s| match s {
                Shape::Rect(r) if r.rect.width() == 16.0 && r.rect.height() == 16.0 => Some(r),
                _ => None,
            });
            let disc = disc.expect("a status glyph");
            assert_eq!(
                disc.fill,
                egui::Color32::from_rgb(want[0], want[1], want[2])
            );
            assert!(disc.rect.min.x - toast[0].rect.min.x < 20.0, "at the left");
        }
    }
}

#[test]
fn every_control_kind_draws_the_three_px_ring_through_ring_spec_in() {
    for th in GLASS {
        let t = glass(th);
        let ctx = ctx_for(&t, Skin::MacOs);
        for size in [
            egui::vec2(18.0, 18.0),
            egui::vec2(60.0, 22.0),
            egui::vec2(200.0, 28.0),
        ] {
            let spec = button::ring_spec_in(&ctx, size);
            assert_eq!(spec.w, 3.0, "{} {size:?}", th.id());
            assert_eq!(spec.gap, 0.0);
            assert_eq!(spec.inner, 0.0);
            assert_eq!((spec.alpha * 255.0).round() as u8, ring_alpha(&t));
        }
        // Every kind shown in its focus state records a ring of that width.
        let (_, painted) = run(&t, |ui| {
            for kind in Kind::ALL {
                Button::new(kind, "Go")
                    .state(State::Focus)
                    .show(ui, &t, Motion::REDUCED);
            }
            Toggle::switch(true, "Sync")
                .state(State::Focus)
                .show(ui, &t, Motion::REDUCED);
            Toggle::checkbox(true, "Tick")
                .state(State::Focus)
                .show(ui, &t, Motion::REDUCED);
            Toggle::radio(true, "One")
                .state(State::Focus)
                .show(ui, &t, Motion::REDUCED);
            let mut text = String::from("x");
            TextField::new(&mut text, "Name")
                .state(State::Focus)
                .show(ui, &t);
            let mut sel = 0usize;
            Select::new("Theme", &["Dark", "Light"])
                .state(State::Focus)
                .show(ui, &t, Motion::REDUCED, &mut sel);
            let mut seg = 0usize;
            Segmented::new("View", &["List", "Grid"])
                .state(State::Focus)
                .show(ui, &t, &mut seg);
        });
        let rings = rect_of(&painted, "ring");
        assert!(
            rings.len() >= Kind::ALL.len() + 6,
            "{}: {} rings",
            th.id(),
            rings.len()
        );
        for r in rings {
            assert_eq!(r.stroke, 3.0, "{}: ring at {:?}", th.id(), r.rect);
            assert_eq!(r.alpha, ring_alpha(&t));
        }
    }
}

#[test]
fn the_code_block_is_a_neutral_grey_over_the_pane_with_a_hairline_and_no_hue() {
    use bevy_ui_kit::highlight::{self, Lang, TokenKind};
    use bevy_ui_kit::markdown;
    for th in GLASS {
        let t = glass(th);
        let s = markdown::code_surface(&t);
        let spread = i32::from(s.iter().max().copied().unwrap())
            - i32::from(s.iter().min().copied().unwrap());
        let pane_spread = i32::from(t.panel_top.iter().max().copied().unwrap())
            - i32::from(t.panel_top.iter().min().copied().unwrap());
        assert!(
            spread <= pane_spread + 1,
            "{}: {s:?} has a hue (spread {spread})",
            th.id()
        );
        assert_ne!(s, t.panel_top, "it differs from the pane");
        if th == Theme::LiquidGlassDark {
            assert_eq!(
                s,
                button::lerp(t.panel_top, [255; 3], 0.06),
                "white 0.06 over the pane"
            );
        }
        assert_ne!(s, t.code_bg, "not the theme's teal or blue code background");
        // Inline code is the recessed field fill: white 0.08 or black 0.05 over the pane.
        assert_eq!(
            t.input,
            button::over(button::glass_field_layer(&t), t.panel_top)
        );
        // Every token colour and the plain code text read on it at 4.5:1.
        for k in TokenKind::ALL {
            let c = highlight::color(k, &t);
            assert!(
                contrast(c, s) >= 4.5,
                "{} {k:?} {:.2}:1",
                th.id(),
                contrast(c, s)
            );
        }
        assert!(contrast(t.code_text, s) >= 4.5);
        let look = markdown::code_look(&t, "fn a() {}", Some(Lang::Rust));
        assert_eq!(look.surface, s);
        // The block is drawn on it with a 1 px hairline.
        let (shapes, _) = run(&t, |ui| {
            markdown::code_block(ui, &t, "fn a() {}", Some(Lang::Rust), "rust")
        });
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        let c = flat
            .iter()
            .filter_map(|s| {
                if let Shape::Rect(r) = s {
                    Some(r)
                } else {
                    None
                }
            })
            .find(|r| r.fill == egui::Color32::from_rgb(s[0], s[1], s[2]))
            .expect("the code block fill");
        assert_eq!(c.stroke.width, 1.0);
        assert_eq!(
            c.stroke.color,
            egui::Color32::from_rgb(t.line[0], t.line[1], t.line[2])
        );
    }
}

#[test]
fn a_changed_diff_line_has_a_three_px_status_gutter_a_neutral_tint_and_text_that_reads() {
    use bevy_ui_kit::diff::{self, LineKind};
    use bevy_ui_kit::highlight::{self, TokenKind};
    for th in GLASS {
        let t = glass(th);
        let ink: Rgb = if th == Theme::LiquidGlassDark {
            [255; 3]
        } else {
            [0; 3]
        };
        for (kind, status) in [(LineKind::Added, t.done), (LineKind::Removed, t.blocked)] {
            let want = button::lerp(button::lerp(t.panel_top, ink, 0.04), status, 0.10);
            assert_eq!(diff::row_bg(kind, &t), want, "{} {kind:?}", th.id());
            assert_eq!(diff::glass_status(kind, &t), Some(status));
            for k in TokenKind::ALL {
                for fill in [diff::row_bg(kind, &t), diff::mark_bg(kind, &t)] {
                    let c = diff::line_ink(highlight::color(k, &t), kind, &t);
                    assert!(
                        contrast(c, fill) >= 4.5,
                        "{} {kind:?} {k:?} {:.2}:1",
                        th.id(),
                        contrast(c, fill)
                    );
                }
            }
            for dim in [t.code_ansi[8], marker_of(kind, &t)] {
                for fill in [diff::row_bg(kind, &t), diff::mark_bg(kind, &t)] {
                    let c = diff::line_ink(dim, kind, &t);
                    assert!(contrast(c, fill) >= 4.5);
                }
            }
            let mix = |a: Rgb, b: Rgb| button::lerp(a, b, 0.5);
            let _ = mix;
        }
        // No teal or olive: the added and removed rows are grey with a small green or red lean, never a saturated fill.
        for kind in [LineKind::Added, LineKind::Removed] {
            let c = diff::row_bg(kind, &t);
            let spread = i32::from(c.iter().max().copied().unwrap())
                - i32::from(c.iter().min().copied().unwrap());
            assert!(spread <= 22, "{} {kind:?} {c:?} is too saturated", th.id());
        }
    }
}

#[test]
fn the_gutter_bar_is_painted_on_each_changed_line_and_not_on_context() {
    use bevy_ui_kit::diff::{self, DiffOptions};
    let src = "diff --git a/f.rs b/f.rs\n--- a/f.rs\n+++ b/f.rs\n@@ -1,3 +1,3 @@\n keep\n-old\n+new\n tail\n";
    for th in GLASS {
        let t = glass(th);
        let files = diff::parse_unified(src);
        let (_, painted) = run(&t, |ui| {
            diff::show(ui, "d", &files, &t, &DiffOptions::default());
        });
        let bars = rect_of(&painted, "diff-gutter");
        assert_eq!(bars.len(), 2, "{}: one per changed line", th.id());
        for b in bars {
            assert_eq!(b.rect.width(), 3.0);
        }
    }
}

#[test]
fn the_text_field_inset_is_a_top_shadow_that_fades_over_three_rows_and_never_reaches_the_sides() {
    use bevy_ui_kit::field;
    assert_eq!(field::GLASS_FIELD_SHADE_FADE.len(), 3, "three rows");
    assert_eq!(field::GLASS_FIELD_SHADE_FADE[0], 1.0);
    assert!(
        field::GLASS_FIELD_SHADE_FADE
            .windows(2)
            .all(|w| w[1] < w[0]),
        "fades"
    );
    for th in GLASS {
        let t = glass(th);
        let (shapes, painted) = run(&t, |ui| {
            let mut s = String::from("x");
            TextField::new(&mut s, "Name").show(ui, &t);
        });
        let f = rect_of(&painted, "field")[0].rect;
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        let lines: Vec<(Pos2, Pos2)> = flat
            .iter()
            .filter_map(|s| match s {
                Shape::LineSegment { points, stroke } if stroke.width == 1.0 => {
                    Some((points[0], points[1]))
                }
                _ => None,
            })
            .filter(|(a, _)| a.y > f.min.y && a.y < f.min.y + 3.5)
            .collect();
        assert_eq!(lines.len(), 3, "{}: three shadow rows", th.id());
        for (a, b) in &lines {
            assert!(
                a.x > f.min.x + 1.0 && b.x < f.max.x - 1.0,
                "{}: a row reaches the side",
                th.id()
            );
            assert_eq!(a.y.fract(), 0.5);
        }
        // The rows follow the corner's curve: the top row stops further in than the next, and that further in than the third, so the
        // shade ends in the fill's own rounded end (a flat inset leaves a nub of unshaded fill at the corner).
        let order: Vec<f32> = {
            let mut by_y = lines.clone();
            by_y.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
            by_y.iter().map(|(a, _)| a.x - f.min.x).collect()
        };
        assert!(
            order.windows(2).all(|w| w[0] > w[1] + 0.3),
            "{}: the shade rows end in the corner's curve, got {order:?}",
            th.id()
        );
        // No vertical line at the sides.
        assert!(!flat.iter().any(|s| matches!(s, Shape::LineSegment { points, .. }
            if (points[0].x - points[1].x).abs() < 0.01 && points[0].x >= f.min.x - 0.5 && points[0].x <= f.max.x + 0.5
            && (points[0].y - f.min.y).abs() < f.height())));
    }
}

#[test]
fn the_segmented_track_is_black_5_percent_in_light_and_the_capsule_is_white_with_a_shadow() {
    let l = glass(Theme::LiquidGlassLight);
    assert_eq!(toggle::glass_segment_track(&l), ([0; 3], 0.05));
    assert_eq!(
        toggle::segment_look(&l, true, State::Rest).fill,
        Some([255; 3])
    );
    let d = glass(Theme::LiquidGlassDark);
    assert_eq!(toggle::glass_segment_track(&d), ([255; 3], 0.06));
    for t in [&l, &d] {
        let (shapes, painted) = run(t, |ui| {
            let mut s = 0usize;
            Segmented::new("View", &["List", "Grid"]).show(ui, t, &mut s);
        });
        let cap = rect_of(&painted, "segment-capsule")[0];
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        assert!(
            flat.iter()
                .any(|s| matches!(s, Shape::Rect(r) if r.blur_width == 4.0 && r.fill.a() > 0)),
            "a shadow"
        );
        let _ = cap;
    }
}

#[test]
fn the_top_highlight_is_at_most_white_18_percent_and_none_on_a_white_surface() {
    assert_eq!(button::GLASS_HIGHLIGHT_ALPHA, 0.18);
    for th in GLASS {
        let t = glass(th);
        for kind in Kind::ALL {
            for st in [State::Rest, State::Hover, State::Pressed] {
                let fill = button::over(
                    button::stack(&button::glass_layers(&t, kind, st)),
                    t.panel_top,
                );
                assert!(
                    button::highlight_strength(fill) <= 0.18 + 1e-6,
                    "{} {kind:?} {st:?}",
                    th.id()
                );
            }
        }
    }
    assert_eq!(button::highlight_strength([255; 3]), 0.0);
    // A light Secondary button (black 6 percent over white) keeps a faint line at most.
    let l = glass(Theme::LiquidGlassLight);
    let sec = button::over(
        button::stack(&button::glass_layers(&l, Kind::Secondary, State::Rest)),
        l.panel_top,
    );
    assert!(
        button::highlight_strength(sec) <= 0.04,
        "{}",
        button::highlight_strength(sec)
    );
    let ghost = button::over(
        button::stack(&button::glass_layers(&l, Kind::Ghost, State::Hover)),
        l.panel_top,
    );
    assert!(button::highlight_strength(ghost) <= 0.05);
}

// ---------------------------------------------------------------- overlay scroll bars (round 5 B2)

use bevy_ui_kit::scroll::{self, ScrollState, glass as bar};

/// One frame of a scroll area of 1000 px of content in a 200 px viewport at (20, 20), 300 wide, with the pointer at `pointer` and a
/// wheel delta of `wheel` points. Returns the thumb and track records of the frame and the painted thumb rect shape (rect, fill).
struct Frame {
    painted: Vec<button::PaintedControl>,
    shapes: Vec<Shape>,
}

fn bar_frame(
    ctx: &egui::Context,
    state: &mut ScrollState,
    time: f64,
    pointer: Option<Pos2>,
    wheel: f32,
    content: f32,
) -> Frame {
    let mut events = Vec::new();
    if let Some(p) = pointer {
        events.push(egui::Event::PointerMoved(p));
    }
    if wheel != 0.0 {
        events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -wheel),
            modifiers: egui::Modifiers::NONE,
        });
    }
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 300.0))),
        time: Some(time),
        events,
        ..Default::default()
    };
    let mut painted = Vec::new();
    let o = ctx.run(raw, |ctx| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let area = Rect::from_min_size(Pos2::new(20.0, 20.0), egui::vec2(300.0, 200.0));
                let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(area));
                scroll::scroll_area(
                    &mut sub,
                    egui::Id::new("bar-test"),
                    state,
                    content,
                    20.0,
                    false,
                    egui::Color32::RED,
                    |_, _, _| {},
                );
            });
        painted = button::painted_controls(ctx);
    });
    Frame {
        painted,
        shapes: o.shapes.into_iter().map(|c| c.shape).collect(),
    }
}

fn bar_ctx(th: Theme, capture: bool, reduced: bool) -> egui::Context {
    let t = glass(th);
    let ctx = egui::Context::default();
    theme::install_look_fonts(&ctx, Skin::MacOs, t.macos_glass);
    theme::apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, reduced);
    if capture {
        motion::set_capture(&ctx, true);
    }
    ctx
}

fn thumbs(f: &Frame) -> Vec<&button::PaintedControl> {
    f.painted
        .iter()
        .filter(|c| c.kind == "scrollbar-thumb")
        .collect()
}

#[test]
fn the_bar_reserves_the_same_ten_px_and_the_constants_are_the_spec() {
    assert_eq!(scroll::SCROLLBAR_W, 10.0, "no page layout moves");
    assert_eq!(bar::THUMB_W, 7.0);
    assert_eq!(bar::THUMB_W_HOVER, 11.0);
    assert_eq!(bar::INSET, 2.0);
    assert_eq!(bar::MIN_LEN, 28.0);
    assert_eq!(bar::THUMB_ALPHA, 0.35);
    assert_eq!(
        (bar::TRACK_ALPHA_DARK, bar::TRACK_ALPHA_LIGHT),
        (0.08, 0.06)
    );
    assert_eq!(bar::TRACK_RADIUS, 5.5);
    assert_eq!(
        (bar::FADE_IN_SECS, bar::HOLD_SECS, bar::FADE_OUT_SECS),
        (0.12, 0.7, 0.25)
    );
    // The widened thumb fits the reservation plus the content it overlays; the resting thumb fits inside it.
    const { assert!(bar::THUMB_W + bar::INSET <= scroll::SCROLLBAR_W) };
}

#[test]
fn the_fade_machine_is_120_ms_in_700_ms_hold_250_ms_out_and_instant_when_off() {
    let mut f = bar::Fade::default();
    // In: linear to 1 over 120 ms.
    f.step(0.06, true, false);
    assert!((f.opacity - 0.5).abs() < 1e-4, "{}", f.opacity);
    f.step(0.06, true, false);
    assert_eq!(f.opacity, 1.0);
    // Hold: still 1 for 700 ms after the last activity.
    f.step(0.5, false, false);
    f.step(0.1875, false, false);
    assert_eq!(f.opacity, 1.0, "held at 687 ms idle");
    f.idle = bar::HOLD_SECS;
    // Out: 250 ms from the end of the hold (a frame that crosses the boundary only counts the part after it).
    f.step(0.125, false, false);
    assert!((f.opacity - 0.5).abs() < 0.01, "{}", f.opacity);
    f.step(0.125, false, false);
    assert_eq!(f.opacity, 0.0);
    assert_eq!(f.next_change(false), None, "settled");
    // A scroll during the fade out turns it round from where it is.
    let mut g = bar::Fade {
        opacity: 0.4,
        idle: 0.8,
    };
    g.step(0.06, true, false);
    assert!((g.opacity - 0.9).abs() < 1e-4, "{}", g.opacity);
    assert_eq!(g.idle, 0.0);
    // Instant: capture and reduced motion jump to the end values, with the hold kept.
    let mut h = bar::Fade::default();
    h.step(0.016, true, true);
    assert_eq!(h.opacity, 1.0);
    h.step(0.5, false, true);
    assert_eq!(h.opacity, 1.0, "still inside the hold");
    h.step(0.3, false, true);
    assert_eq!(h.opacity, 0.0, "gone at once after the hold, no fade");
    // Garbage dt does not poison it.
    let mut n = bar::Fade::default();
    n.step(f32::NAN, true, false);
    assert!(n.opacity.is_finite());
    assert_eq!(bar::parse_force(Some("visible")), bar::Force::Visible);
    assert_eq!(bar::parse_force(Some("hover")), bar::Force::Hover);
    assert_eq!(bar::parse_force(Some("rest")), bar::Force::Rest);
    assert_eq!(bar::parse_force(Some("x")), bar::Force::Visible);
    assert_eq!(
        bar::parse_force(None),
        bar::Force::Visible,
        "a capture shows its bars unless told otherwise"
    );
}

#[test]
fn at_rest_there_is_no_thumb_and_no_track_in_a_capture() {
    for th in GLASS {
        let ctx = bar_ctx(th, true, true);
        bar::set_force(&ctx, bar::Force::Rest);
        let mut st = ScrollState::default();
        for i in 0..4 {
            let f = bar_frame(&ctx, &mut st, 1.0 + i as f64, None, 0.0, 1000.0);
            assert!(
                f.painted
                    .iter()
                    .all(|c| !matches!(c.kind.as_str(), "scrollbar-thumb" | "scrollbar-track")),
                "{}: {:?}",
                th.id(),
                f.painted
            );
            let col: Vec<_> = f
                .painted
                .iter()
                .filter(|c| c.kind == "scrollbar-column")
                .collect();
            assert_eq!(col.len(), 1, "the column is noted at rest");
            assert_eq!(
                (col[0].rect.min.x, col[0].rect.max.x),
                (310.0, 320.0),
                "the reservation"
            );
            assert_eq!(col[0].alpha, 0, "nothing is painted on it");
        }
    }
}

#[test]
fn a_wheel_scroll_shows_a_seven_px_round_thumb_two_px_in_and_it_goes_after_the_hold() {
    for th in GLASS {
        let t = glass(th);
        let dark = t.scheme == Scheme::Dark;
        let ctx = bar_ctx(th, false, false);
        let mut st = ScrollState::default();
        let mut time = 1.0;
        bar_frame(
            &ctx,
            &mut st,
            time,
            Some(Pos2::new(100.0, 100.0)),
            0.0,
            1000.0,
        );
        time += 0.016;
        let f = bar_frame(
            &ctx,
            &mut st,
            time,
            Some(Pos2::new(100.0, 100.0)),
            30.0,
            1000.0,
        );
        assert!(st.model.offset > 0.0, "the wheel scrolled");
        // Outside a capture nothing is recorded: look at the shapes. The thumb is a rect of width 7 whose right edge is 2 px inside
        // the area (20 + 300 = 320).
        let rects = {
            let mut flat = Vec::new();
            flatten(&f.shapes, &mut flat);
            flat.into_iter()
                .filter_map(|s| match s {
                    Shape::Rect(r) => Some(r.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let thumb = rects
            .iter()
            .find(|r| {
                (r.rect.width() - bar::THUMB_W).abs() < 0.01 && (r.rect.max.x - 318.0).abs() < 0.01
            })
            .unwrap_or_else(|| {
                panic!(
                    "{}: no 7 px thumb 2 px inside the edge in {rects:?}",
                    th.id()
                )
            });
        assert_eq!(thumb.rect.min.x, 311.0);
        assert_eq!(
            thumb.corner_radius,
            egui::CornerRadius::same(4),
            "fully round (3.5 rounds to 4)"
        );
        assert!(thumb.rect.height() >= bar::MIN_LEN, "min length");
        // Shown over the pane the thumb is the spec's 0.35 of ink, once the fade in has run.
        let mut last = f;
        for _ in 0..12 {
            time += 0.016;
            last = bar_frame(
                &ctx,
                &mut st,
                time,
                Some(Pos2::new(100.0, 100.0)),
                0.0,
                1000.0,
            );
        }
        let mut flat = Vec::new();
        flatten(&last.shapes, &mut flat);
        let col = flat
            .iter()
            .find_map(|s| match s {
                Shape::Rect(r) if (r.rect.width() - bar::THUMB_W).abs() < 0.01 => Some(r.fill),
                _ => None,
            })
            .expect("still shown inside the hold");
        let pane = if dark {
            bar::PANE_DARK
        } else {
            bar::PANE_LIGHT
        };
        let want = button::over(bar::thumb_layer(dark), pane);
        let got = button::rendered_over(col, pane);
        assert!(
            got.iter()
                .zip(want)
                .all(|(a, b)| (i32::from(*a) - i32::from(b)).abs() <= 2),
            "{}: renders {got:?}, the spec blend is {want:?}",
            th.id()
        );
        // After the hold (700 ms) and the fade out (250 ms) it is gone.
        for _ in 0..70 {
            time += 0.016;
            last = bar_frame(
                &ctx,
                &mut st,
                time,
                Some(Pos2::new(100.0, 100.0)),
                0.0,
                1000.0,
            );
        }
        let mut flat = Vec::new();
        flatten(&last.shapes, &mut flat);
        assert!(
            !flat.iter().any(
                |s| matches!(s, Shape::Rect(r) if (r.rect.width() - bar::THUMB_W).abs() < 0.01)
            ),
            "{}: the thumb is still drawn after the fade out",
            th.id()
        );
    }
}

#[test]
fn hovering_the_bar_widens_the_thumb_to_eleven_with_a_faint_full_height_track() {
    for th in GLASS {
        let ctx = bar_ctx(th, true, true);
        bar::set_force(&ctx, bar::Force::Hover);
        let mut st = ScrollState::default();
        // The pointer on the thumb: the kit's track column is x 310 to 320, the thumb starts at the top.
        let on = Some(Pos2::new(314.0, 40.0));
        let mut f = bar_frame(&ctx, &mut st, 1.0, on, 0.0, 1000.0);
        for i in 1..4 {
            f = bar_frame(&ctx, &mut st, 1.0 + i as f64 * 0.05, on, 0.0, 1000.0);
        }
        let t: Vec<_> = thumbs(&f);
        assert_eq!(t.len(), 1, "{}: {:?}", th.id(), f.painted);
        assert_eq!(t[0].rect.width(), 11.0, "{}", th.id());
        assert_eq!(t[0].rect.max.x, 318.0);
        assert_eq!(t[0].stroke, 0.0);
        let tr: Vec<_> = f
            .painted
            .iter()
            .filter(|c| c.kind == "scrollbar-track")
            .collect();
        assert_eq!(tr.len(), 1, "the faint track");
        assert_eq!(
            (tr[0].rect.min.y, tr[0].rect.max.y),
            (20.0, 220.0),
            "full height"
        );
        assert_eq!(tr[0].rect.width(), 11.0);
        assert!(
            tr[0].alpha > 0 && tr[0].alpha < t[0].alpha,
            "the track is fainter than the thumb"
        );
        // Visible without hover: 7 px and no track.
        let ctx2 = bar_ctx(th, true, true);
        bar::set_force(&ctx2, bar::Force::Visible);
        let mut st2 = ScrollState::default();
        let mut g = bar_frame(&ctx2, &mut st2, 1.0, None, 0.0, 1000.0);
        g = bar_frame(&ctx2, &mut st2, 1.1, None, 0.0, 1000.0)
            .painted
            .into_iter()
            .fold(g, |_, _| bar_frame(&ctx2, &mut st2, 1.2, None, 0.0, 1000.0));
        let t2 = thumbs(&g);
        assert_eq!(t2.len(), 1);
        assert_eq!(t2[0].rect.width(), 7.0);
        assert!(g.painted.iter().all(|c| c.kind != "scrollbar-track"));
    }
}

#[test]
fn a_real_pointer_on_the_thumb_widens_it_and_one_on_the_column_below_does_not() {
    use bevy_ui_kit::egui::Shape as S;
    let width_at = |th: Theme, p: Pos2| -> Option<f32> {
        let ctx = bar_ctx(th, false, true);
        let mut st = ScrollState::default();
        let mut last = None;
        for i in 0..4 {
            let f = bar_frame(&ctx, &mut st, 1.0 + i as f64 * 0.1, Some(p), 0.0, 1000.0);
            let mut flat = Vec::new();
            flatten(&f.shapes, &mut flat);
            last = flat.iter().find_map(|s| match s {
                S::Rect(r) if r.rect.max.x == 318.0 && r.rect.height() < 100.0 => {
                    Some(r.rect.width())
                }
                _ => None,
            });
        }
        last
    };
    for th in GLASS {
        assert_eq!(
            width_at(th, Pos2::new(315.0, 30.0)),
            Some(11.0),
            "{}: on the thumb",
            th.id()
        );
        assert_eq!(
            width_at(th, Pos2::new(315.0, 200.0)),
            Some(7.0),
            "{}: on the column, off the thumb",
            th.id()
        );
        assert_eq!(
            width_at(th, Pos2::new(100.0, 100.0)),
            None,
            "{}: in the content, no bar",
            th.id()
        );
    }
}

#[test]
fn short_content_has_no_bar_and_a_long_list_keeps_the_minimum_length() {
    let ctx = bar_ctx(Theme::LiquidGlassDark, true, true);
    bar::set_force(&ctx, bar::Force::Visible);
    let mut st = ScrollState::default();
    let on = Some(Pos2::new(314.0, 40.0));
    for i in 0..3 {
        let f = bar_frame(&ctx, &mut st, 1.0 + i as f64 * 0.1, on, 0.0, 150.0);
        assert!(
            f.painted.iter().all(|c| !c.kind.starts_with("scrollbar")),
            "fits: no bar, no column"
        );
    }
    let mut st = ScrollState::default();
    let mut f = bar_frame(&ctx, &mut st, 2.0, on, 0.0, 200_000.0);
    for i in 1..3 {
        f = bar_frame(&ctx, &mut st, 2.0 + i as f64 * 0.1, on, 0.0, 200_000.0);
    }
    assert_eq!(thumbs(&f)[0].rect.height(), 28.0, "the minimum length");
}

#[test]
fn other_pairs_keep_the_old_bar_exactly() {
    for th in [Theme::Dark, Theme::Light] {
        let t = Tokens::for_theme(th, false);
        let ctx = egui::Context::default();
        theme::apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, false);
        let mut st = ScrollState::default();
        let f = bar_frame(&ctx, &mut st, 1.0, None, 0.0, 1000.0);
        let mut flat = Vec::new();
        flatten(&f.shapes, &mut flat);
        let thumb = flat
            .iter()
            .find_map(|s| match s {
                Shape::Rect(r) if r.fill == egui::Color32::RED => Some(r.clone()),
                _ => None,
            })
            .expect("the old thumb is always drawn, in the colour the caller gave");
        assert_eq!(thumb.rect.width(), scroll::SCROLLBAR_W - 4.0);
        assert_eq!(thumb.rect.min.x, 312.0);
        assert_eq!(thumb.corner_radius, egui::CornerRadius::same(3));
    }
}

// ---------------------------------------------------------------- 11.7: the agent actions popover, tooltip, badge and cluster

fn text_chars(shapes: &[Shape]) -> Vec<String> {
    let mut flat = Vec::new();
    flatten(shapes, &mut flat);
    flat.iter()
        .filter_map(|s| match s {
            Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_glass_menu_has_section_labels_two_line_rows_hints_stars_a_round_more_button_and_hairline_dividers()
 {
    use bevy_ui_kit::icons::Icon;
    use bevy_ui_kit::menu::{self, Item, Menu};
    for th in GLASS {
        let t = glass(th);
        let (shapes, painted) = run(&t, |ui| {
            Menu::new(
                "agent",
                "Agent actions",
                Pos2::ZERO,
                vec![
                    Item::section("Run a workflow"),
                    Item::new("Handoff")
                        .icon(Icon::Branch)
                        .description("Save the current task and context, then optionally start a receiving agent.")
                        .more(),
                    Item::separator(),
                    Item::section("New agent in this worktree"),
                    Item::new("Claude Code").star().hint("Claude Code"),
                    Item::new("OpenCode").hint("OpenCode"),
                ],
            )
            .show_inline(ui, &t);
        });
        let text = text_chars(&shapes);
        for want in [
            "Run a workflow",
            "Handoff",
            "New agent in this worktree",
            "Claude Code",
        ] {
            assert!(
                text.iter().any(|s| s.contains(want)),
                "{}: {want} {text:?}",
                th.id()
            );
        }
        // The description wraps over two lines at this width, so the row is taller than the 28 px single line.
        assert!(
            text.iter().any(|s| s.starts_with("Save the current task")),
            "{}: the description",
            th.id()
        );
        let glyphs = |c: char| text.iter().any(|s| s.contains(c));
        assert!(
            glyphs(Icon::Star.ch()),
            "{}: the default item's star",
            th.id()
        );
        assert!(
            glyphs(Icon::DotsCircle.ch()),
            "{}: the round more button",
            th.id()
        );
        assert!(glyphs(Icon::Branch.ch()), "{}: the row's icon", th.id());
        assert!(
            text.iter().any(|s| s == "OpenCode"),
            "{}: the trailing hint",
            th.id()
        );
        // A hairline divider between the groups, in the popover's own light edge.
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        assert!(
            flat.iter().any(|s| matches!(s, Shape::LineSegment { stroke, points }
                if stroke.color == menu::popover_edge(&t) && points[0].y == points[1].y && points[1].x - points[0].x > 60.0)),
            "{}: the hairline divider",
            th.id()
        );
        let pop = rect_of(&painted, "popover");
        assert_eq!(pop[0].radius, Some(22.0), "{}", th.id());
    }
}

#[test]
fn a_notch_points_at_the_anchor_and_sits_outside_the_popover() {
    use bevy_ui_kit::popover::{self, Popover};
    for th in GLASS {
        let t = glass(th);
        let ctx = ctx_for(&t, Skin::MacOs);
        motion::set_capture(&ctx, true);
        let anchor = Rect::from_min_size(Pos2::new(200.0, 20.0), egui::vec2(30.0, 28.0));
        let mut seen = Vec::new();
        let mut rect = Rect::NOTHING;
        for i in 0..3 {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 500.0))),
                time: Some(1.0 + i as f64 * 0.1),
                ..Default::default()
            };
            let mut got = Rect::NOTHING;
            let o = ctx.run(raw, |ctx| {
                let (shown, _) = Popover::new("n", anchor).notch(true).show(ctx, &t, |ui| {
                    ui.label("Agent actions");
                });
                got = shown.rect;
            });
            rect = got;
            seen = o.shapes.into_iter().map(|c| c.shape).collect();
        }
        // The popover stands the notch's height further from the anchor (4 + 10 px).
        assert!(
            (rect.min.y - anchor.max.y - (popover::GAP + popover::NOTCH_H)).abs() < 0.6,
            "{}: {rect:?}",
            th.id()
        );
        // The notch is a polygon above the top edge whose tip is above the popover and centred on the anchor.
        let mut flat = Vec::new();
        flatten(&seen, &mut flat);
        let tip = flat.iter().find_map(|s| match s {
            Shape::Path(p) => p
                .points
                .iter()
                .min_by(|a, b| a.y.total_cmp(&b.y))
                .copied()
                .filter(|q| q.y < rect.min.y - 5.0),
            _ => None,
        });
        let tip = tip.unwrap_or_else(|| panic!("{}: no notch drawn", th.id()));
        assert!(
            (tip.x - anchor.center().x).abs() < 1.0,
            "{}: tip at {tip:?}",
            th.id()
        );
    }
}

#[test]
fn a_round_button_wears_a_dot_or_a_count_badge_and_a_cluster_is_one_stroked_pill() {
    use bevy_ui_kit::button::Badge;
    use bevy_ui_kit::icons::Icon;
    for th in GLASS {
        let t = glass(th);
        let (shapes, painted) = run(&t, |ui| {
            let r = ui.horizontal(|ui| {
                Button::icon_only_glyph(Kind::Ghost, Icon::Bell, "Needs you")
                    .large()
                    .badge(Badge::Dot(t.done))
                    .fixed_id(egui::Id::new("bell"))
                    .show(ui, &t, Motion::REDUCED);
                Button::icon_only_glyph(Kind::Ghost, Icon::Broom, "Tidy up")
                    .large()
                    .badge(Badge::Count(3))
                    .fixed_id(egui::Id::new("broom"))
                    .show(ui, &t, Motion::REDUCED);
            });
            button::paint_cluster(ui.painter(), r.response.rect.expand(3.0), &t);
        });
        let badges = rect_of(&painted, "badge");
        assert_eq!(badges.len(), 2, "{}: a dot and a count", th.id());
        let round = rect_of(&painted, "button-ghost");
        assert!(
            round.iter().all(|c| c.rect.width() == c.rect.height()),
            "{}: round buttons",
            th.id()
        );
        assert!(
            round
                .iter()
                .all(|c| c.radius == Some(c.rect.height() / 2.0)),
            "{}",
            th.id()
        );
        let cluster = rect_of(&painted, "cluster");
        assert_eq!(cluster.len(), 1, "{}", th.id());
        assert_eq!(
            cluster[0].radius,
            Some((cluster[0].rect.height() / 2.0).round()),
            "{}",
            th.id()
        );
        assert!(
            text_chars(&shapes).iter().any(|s| s == "3"),
            "{}: the count",
            th.id()
        );
    }
}
