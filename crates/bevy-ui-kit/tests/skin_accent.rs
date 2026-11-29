//! The skin's accent reaches the kit's accent controls (task C5): the Primary button, a toggle that is on, a selected chip and the
//! focus ring take the Fluent blue (Windows) or #1C71D8 (GNOME); macOS keeps the theme's accent; High contrast and the glass
//! themes keep their own colours.

use bevy_ui_kit::button::{self, Button, Kind, Motion, State, ink_on};
use bevy_ui_kit::egui::{self, Color32, Pos2, Rect, Shape};
use bevy_ui_kit::{chip, theme, toggle};
use bevy_ui_core::skin::{Skin, skin_accent};
use bevy_ui_core::tokens::{Rgb, Theme, Tokens, contrast};

fn flat_themes() -> Vec<Tokens> {
    Theme::all()
        .into_iter()
        .filter(|t| !t.is_glass() && *t != Theme::HighContrast)
        .map(|t| Tokens::for_theme(t, false))
        .collect()
}

fn flat_themes_for(skin: Skin) -> Vec<Tokens> {
    flat_themes().iter().map(|t| drawn(skin, t)).collect()
}

/// The tokens a window draws `skin` with in `plain`'s theme: the KDE skin in Dark and Light is the Breeze overlay (G4 U1), every
/// other skin keeps the plain theme these tests were written for.
fn drawn(skin: Skin, plain: &Tokens) -> Tokens {
    if Tokens::uses_kde_flat(skin, plain.theme) {
        Tokens::for_look(plain.theme, false, skin)
    } else {
        plain.clone()
    }
}

fn ctx_for(skin: Skin, t: &Tokens) -> egui::Context {
    let ctx = egui::Context::default();
    theme::install_skin_fonts(&ctx, skin);
    theme::apply(&ctx, t, &skin.metrics(), 1.0, true);
    ctx
}

fn fills(skin: Skin, t: &Tokens) -> [Rgb; 3] {
    let ctx = ctx_for(skin, t);
    [State::Rest, State::Hover, State::Pressed].map(|s| {
        button::look_in(&ctx, t, Kind::Primary, s)
            .fill
            .expect("fill")
    })
}

#[test]
fn apply_registers_the_skin_accent_by_scheme_and_not_for_hc_or_glass() {
    for skin in Skin::all() {
        for th in Theme::all() {
            let t = Tokens::for_theme(th, false);
            let ctx = ctx_for(skin, &t);
            let want = if th.is_glass() || th == Theme::HighContrast {
                None
            } else {
                skin_accent(skin, t.scheme)
            };
            assert_eq!(theme::skin_accent_in(&ctx), want, "{skin:?} {th:?}");
            if want.is_none() {
                assert_eq!(theme::skinned(&ctx, &t).accent, t.accent);
            }
        }
    }
    assert_eq!(theme::skin_accent_in(&egui::Context::default()), None);
}

#[test]
fn primary_label_reads_at_4_5_on_the_fill_in_rest_hover_and_pressed() {
    for skin in Skin::all() {
        for t in flat_themes_for(skin) {
            let ctx = ctx_for(skin, &t);
            for s in [
                State::Rest,
                State::Hover,
                State::Pressed,
                State::Focus,
                State::Busy,
            ] {
                let lk = button::look_in(&ctx, &t, Kind::Primary, s);
                let r = contrast(lk.text, lk.fill.unwrap());
                assert!(r >= 4.5, "{skin:?} {:?} {s:?}: {r:.2}:1", t.theme);
            }
        }
    }
}

#[test]
fn the_three_skins_give_three_different_primary_fills() {
    for t in flat_themes() {
        let mac = fills(Skin::MacOs, &t);
        let win = fills(Skin::Windows, &t);
        let gnome = fills(Skin::Gnome, &t);
        assert_eq!(mac[0], t.accent, "macOS keeps the theme accent");
        assert_ne!(win[0], gnome[0], "{:?}", t.theme);
        assert_ne!(win[0], mac[0], "{:?}", t.theme);
        assert_ne!(gnome[0], mac[0], "{:?}", t.theme);
        assert_eq!(win[0], skin_accent(Skin::Windows, t.scheme).unwrap());
        assert_eq!(gnome[0], [0x1C, 0x71, 0xD8]);
    }
}

#[test]
fn hover_and_pressed_are_solid_steps_from_the_rest_fill() {
    for skin in [Skin::Windows, Skin::Gnome] {
        for t in flat_themes_for(skin) {
            let [rest, hover, pressed] = fills(skin, &t);
            assert_ne!(rest, hover, "{skin:?} {:?}", t.theme);
            assert_ne!(hover, pressed, "{skin:?} {:?}", t.theme);
            assert!(contrast(rest, pressed) > contrast(rest, hover) || rest != pressed);
        }
    }
}

#[test]
fn the_ink_is_white_or_black_and_the_better_of_the_two() {
    for a in [[0x00, 0x67, 0xC0], [0x60, 0xCD, 0xFF], [0x1C, 0x71, 0xD8]] {
        let ink = ink_on(a);
        assert!(ink == [255, 255, 255] || ink == [0, 0, 0]);
        assert!(contrast(ink, a) >= 4.5, "{a:?}");
        assert!(contrast(ink, a) >= contrast([255, 255, 255], a).min(contrast([0, 0, 0], a)));
    }
    assert_eq!(ink_on([0x60, 0xCD, 0xFF]), [0, 0, 0]);
    assert_eq!(ink_on([0x1C, 0x71, 0xD8]), [255, 255, 255]);
}

#[test]
fn a_toggle_that_is_on_reads_against_its_off_track_and_every_ground() {
    for skin in Skin::all() {
        for t in flat_themes_for(skin) {
            let ctx = ctx_for(skin, &t);
            let off = toggle::look_in(&ctx, &t, false, State::Rest).fill.unwrap();
            for s in [State::Rest, State::Hover, State::Pressed] {
                let on = toggle::look_in(&ctx, &t, true, s);
                let fill = on.fill.unwrap();
                let n = format!("{skin:?} {:?} {s:?}", t.theme);
                let edge = on.edge.unwrap();
                // Breeze's own on track (`#3daee9`) against its off track (1.15) is about 1.3:1 (spec `g4-kde.md` 6.2): the switch
                // reads by its edge and its knob there, and U3 draws it.
                if s == State::Rest && !t.kde_flat {
                    assert!(
                        contrast(fill, off) >= 3.0,
                        "{n} fill vs off track {:.2}",
                        contrast(fill, off)
                    );
                }
                if !t.kde_flat {
                    assert!(
                        contrast(edge, off) >= 3.0,
                        "{n} edge vs off track {:.2}",
                        contrast(edge, off)
                    );
                }
                assert!(contrast(on.text, fill) >= 3.0, "{n} knob on track");
                for (g, c) in t.surfaces() {
                    assert!(
                        contrast(edge, c) >= 3.0,
                        "{n} edge on {g}: {:.2}",
                        contrast(edge, c)
                    );
                }
            }
            if skin != Skin::MacOs {
                assert_eq!(
                    toggle::look_in(&ctx, &t, true, State::Rest).fill,
                    skin_accent(skin, t.scheme)
                );
            }
        }
    }
}

#[test]
fn the_focus_ring_reads_against_the_page_and_the_control_in_every_skin() {
    for skin in Skin::all() {
        for t in flat_themes_for(skin) {
            let ctx = ctx_for(skin, &t);
            let ring = button::accent_mark(&t, theme::skinned(&ctx, &t).accent);
            let page = [t.app_bg, t.panel_top, t.card];
            for c in page
                .into_iter()
                .chain([button::control_fill(&t), button::input_fill(&t)])
            {
                let r = contrast(ring, c);
                assert!(
                    r >= 3.0,
                    "{skin:?} {:?} ring {ring:?} on {c:?}: {r:.2}",
                    t.theme
                );
            }
        }
    }
}

#[test]
fn a_selected_chip_takes_the_skin_accent_with_readable_ink() {
    for skin in Skin::all() {
        for t in flat_themes_for(skin) {
            let ctx = ctx_for(skin, &t);
            let lk = chip::selected_look(&ctx, &t);
            let fill = lk.fill.unwrap();
            assert_eq!(fill, skin_accent(skin, t.scheme).unwrap_or(t.accent));
            assert!(contrast(lk.text, fill) >= 4.5, "{skin:?} {:?}", t.theme);
        }
    }
}

#[test]
fn high_contrast_and_glass_ignore_the_skin_accent() {
    for th in [
        Theme::HighContrast,
        Theme::LiquidGlassDark,
        Theme::LiquidGlassLight,
    ] {
        let t = Tokens::for_theme(th, false);
        for skin in Skin::all() {
            let ctx = ctx_for(skin, &t);
            for s in State::ALL {
                assert_eq!(
                    button::look_in(&ctx, &t, Kind::Primary, s),
                    button::look(&t, Kind::Primary, s),
                    "{skin:?} {th:?} {s:?}"
                );
            }
            assert_eq!(chip::selected_look(&ctx, &t).fill, Some(t.accent));
        }
    }
}

#[test]
fn skin_accent_buttons_are_flat_and_opaque() {
    for skin in Skin::all() {
        for t in flat_themes_for(skin) {
            for state in State::ALL {
                let ctx = ctx_for(skin, &t);
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 200.0))),
                    ..Default::default()
                };
                let o = ctx.run(raw, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        Button::new(Kind::Primary, "Go")
                            .state(state)
                            .show(ui, &t, Motion::REDUCED);
                        toggle::Toggle::switch(true, "On").state(state).show(
                            ui,
                            &t,
                            Motion::REDUCED,
                        );
                    });
                });
                let mut saw_accent = false;
                for c in o.shapes {
                    let mut stack = vec![c.shape];
                    while let Some(s) = stack.pop() {
                        match s {
                            Shape::Vec(v) => stack.extend(v),
                            Shape::Mesh(_) => panic!("{skin:?} {:?}: a mesh", t.theme),
                            Shape::Rect(r) => {
                                assert!(
                                    r.fill == Color32::TRANSPARENT || r.fill.a() == 255,
                                    "{skin:?} {:?} {state:?} alpha",
                                    t.theme
                                );
                                if let Some(a) = skin_accent(skin, t.scheme) {
                                    saw_accent |= r.fill == Color32::from_rgb(a[0], a[1], a[2]);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if skin != Skin::MacOs && state == State::Rest {
                    assert!(saw_accent, "{skin:?} {:?}: no accent fill drawn", t.theme);
                }
            }
        }
    }
}
