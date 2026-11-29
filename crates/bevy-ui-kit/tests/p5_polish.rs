//! The skin detail and text scale pass (task P5): one text scale for every size the window draws, the Windows accent pill and field
//! edge, and the chip that grows with its words. Everything renders headless on an egui `Context`.

use bevy_ui_core::skin::{self, Skin};
use bevy_ui_core::tokens::{Scheme, Theme, Tokens, type_scale};
use bevy_ui_kit::egui::{self, Color32, Pos2, Rect, Shape};
use bevy_ui_kit::field::{self, TextField};
use bevy_ui_kit::{chip, list, theme};

const SCALES: [f32; 5] = [0.8, 1.0, 1.3, 1.6, 3.0];

fn ctx_in(skin: Skin, t: &Tokens, k: f32) -> egui::Context {
    let ctx = egui::Context::default();
    theme::install_skin_fonts(&ctx, skin);
    theme::apply(&ctx, t, &skin.metrics(), k, true);
    ctx
}

fn flatten<'a>(shapes: &'a [Shape], out: &mut Vec<&'a Shape>) {
    for s in shapes {
        match s {
            Shape::Vec(v) => flatten(v, out),
            other => out.push(other),
        }
    }
}

#[test]
fn every_step_of_the_fixed_scale_follows_the_skin_and_the_one_text_scale() {
    for skin in Skin::all() {
        for k in SCALES {
            let t = Tokens::for_theme(Theme::Dark, false);
            let ctx = ctx_in(skin, &t, k);
            let z = theme::sizes(&ctx);
            assert_eq!(theme::text_px(&ctx, type_scale::MICRO), z.micro);
            assert_eq!(theme::text_px(&ctx, type_scale::CAPTION), z.caption);
            assert_eq!(theme::text_px(&ctx, type_scale::BODY), z.body);
            assert_eq!(theme::text_px(&ctx, type_scale::TITLE), z.title);
            assert_eq!(theme::text_px(&ctx, type_scale::HEADING), z.heading);
            assert_eq!(theme::text_px(&ctx, type_scale::DISPLAY), z.display);
            // A size that is not a step grows with the body's ratio and the scale, and is never unreadable.
            let odd = theme::text_px(&ctx, 10.5);
            assert!(odd >= theme::MIN_TEXT_PX, "{skin:?} {k}");
            // The steps stay in order at every scale.
            assert!(z.micro <= z.caption && z.caption < z.body && z.body < z.title);
            assert_eq!(theme::font_px(&ctx, type_scale::BODY).size, z.body);
        }
    }
}

#[test]
fn the_skin_body_sizes_are_13_14_and_15_and_one_ratio_reaches_sidebar_and_settings() {
    let t = Tokens::for_theme(Theme::Dark, false);
    let want = [
        (Skin::MacOs, 13.0),
        (Skin::Windows, 14.0),
        (Skin::Gnome, 15.0),
    ];
    for (skin, body) in want {
        let ctx = ctx_in(skin, &t, 1.0);
        // The window's sidebar and Settings both ask for `type_scale::BODY`; this is what they get.
        assert_eq!(theme::text_px(&ctx, type_scale::BODY), body, "{skin:?}");
        // At 1.3 every step is 1.3 times its size at 1 (the floor aside): they grow together.
        let big = ctx_in(skin, &t, 1.3);
        for step in [type_scale::CAPTION, type_scale::BODY, type_scale::TITLE] {
            let a = theme::text_px(&ctx, step);
            let b = theme::text_px(&big, step);
            assert!((b - a * 1.3).abs() < 0.01, "{skin:?} {step}: {a} then {b}");
        }
    }
}

#[test]
fn a_height_that_holds_text_grows_with_the_scale_and_never_drops_under_24_px() {
    let t = Tokens::for_theme(Theme::Dark, false);
    for skin in Skin::all() {
        for k in SCALES {
            let ctx = ctx_in(skin, &t, k);
            for base in [20.0f32, 24.0, 28.0, 36.0, 64.0] {
                let h = theme::text_height(&ctx, base);
                assert!(h >= 24.0, "{skin:?} {k}: {base} gave {h}");
                assert!(
                    (h - (base * k).max(24.0)).abs() < 1e-4,
                    "{skin:?} {k} {base}"
                );
            }
            // Padding next to text never falls under 8 px and grows at a quarter of the scale's pace.
            for base in [8.0f32, 10.0, 12.0] {
                let p = theme::text_pad(&ctx, base);
                assert!(p >= 8.0, "{skin:?} {k}: {base} gave {p}");
                if k >= 1.0 {
                    assert!((p - (base * (1.0 + (k - 1.0) * 0.25)).max(8.0)).abs() < 1e-4);
                }
            }
        }
    }
}

#[test]
fn a_chip_holds_its_words_with_8_px_each_side_at_every_scale() {
    let t = Tokens::for_theme(Theme::Dark, false);
    for skin in Skin::all() {
        for k in SCALES {
            let ctx = ctx_in(skin, &t, k);
            let h = chip::height(&ctx);
            assert!(h >= chip::CHIP_H, "{skin:?} {k}");
            let caption_h = theme::text_px(&ctx, type_scale::CAPTION);
            assert!(
                h >= caption_h || k > 1.0,
                "{skin:?} {k}: a chip of {h} holds a {caption_h} caption"
            );
            let w = chip::chip_width_at(&ctx, 50.0);
            // The dot, its gap and the words sit between two paddings of at least 8 px.
            assert!(w >= 50.0 + 6.0 + 4.0 + 16.0 - 1e-3, "{skin:?} {k}: {w}");
            if (k - 1.0).abs() < 1e-6 {
                assert_eq!(w, chip::chip_width(50.0), "scale 1 is the plain width");
                assert_eq!(h, chip::CHIP_H);
            }
        }
    }
}

/// One selected row painted by `list::paint_selected_marks` in `skin`.
fn selected_row(skin: Option<Skin>, t: &Tokens, row_h: f32) -> (Rect, Vec<Shape>) {
    let ctx = egui::Context::default();
    if let Some(skin) = skin {
        theme::apply(&ctx, t, &skin.metrics(), 1.0, true);
    }
    let fill = Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(260.0, row_h));
    let out = ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 300.0))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                list::paint_selected_marks(ui.painter(), fill, 6.0, t, false);
            });
        },
    );
    (fill, out.shapes.into_iter().map(|c| c.shape).collect())
}

#[test]
fn the_windows_selection_mark_is_a_3_by_16_accent_pill_and_no_other_skin_draws_it() {
    for theme_id in [Theme::Dark, Theme::Light] {
        let t = Tokens::for_theme(theme_id, false);
        let want = {
            let c = skin::windows_accent(t.scheme);
            Color32::from_rgb(c[0], c[1], c[2])
        };
        for row_h in [28.0f32, 36.0, 64.0] {
            let (fill, shapes) = selected_row(Some(Skin::Windows), &t, row_h);
            let mut flat = Vec::new();
            flatten(&shapes, &mut flat);
            let pills: Vec<&egui::epaint::RectShape> = flat
                .iter()
                .filter_map(|s| match s {
                    Shape::Rect(r) if r.fill == want => Some(r),
                    _ => None,
                })
                .collect();
            assert_eq!(
                pills.len(),
                1,
                "{theme_id:?} {row_h}: one pill in the system accent"
            );
            let r = pills[0].rect;
            assert!(
                (r.width() - 3.0).abs() < 0.01 && (r.height() - 16.0).abs() < 0.01,
                "{r:?}"
            );
            assert!(
                (r.center().y - fill.center().y).abs() < 0.01,
                "centred on the row"
            );
            assert!(
                (r.min.x - fill.min.x - 4.0).abs() < 0.01,
                "4 px in from the left"
            );
            assert_eq!(pills[0].corner_radius.nw, 2, "fully rounded");
        }
        // Another skin never paints that colour as a mark.
        for other in [Skin::MacOs, Skin::Gnome] {
            let (_, shapes) = selected_row(Some(other), &t, 36.0);
            let mut flat = Vec::new();
            flatten(&shapes, &mut flat);
            assert!(
                !flat
                    .iter()
                    .any(|s| matches!(s, Shape::Rect(r) if r.fill == want
                    && (r.rect.height() - 16.0).abs() < 0.01)),
                "{other:?} has no Windows pill"
            );
        }
    }
    // Before any skin is applied the old full-height accent bar is drawn, in the theme's own accent.
    let t = Tokens::for_theme(Theme::Dark, false);
    let (_, shapes) = selected_row(None, &t, 64.0);
    let mut flat = Vec::new();
    flatten(&shapes, &mut flat);
    let accent = Color32::from_rgb(t.accent[0], t.accent[1], t.accent[2]);
    assert!(
        flat.iter()
            .any(|s| matches!(s, Shape::Rect(r) if r.fill == accent && r.rect.height() > 30.0))
    );
}

#[test]
fn the_selection_accent_is_the_system_blue_for_windows_and_the_theme_accent_elsewhere() {
    for th in Theme::all() {
        let t = Tokens::for_theme(th, false);
        for skin in Skin::all() {
            let ctx = ctx_in(skin, &t, 1.0);
            let got = theme::selection_accent(&ctx, &t);
            if skin == Skin::Windows && th != Theme::HighContrast {
                assert_eq!(got, skin::windows_accent(t.scheme), "{th:?}");
            } else {
                assert_eq!(got, t.accent, "{skin:?} {th:?}");
            }
        }
    }
    let light = Tokens::for_theme(Theme::Light, false);
    assert_eq!(light.scheme, Scheme::Light);
    assert_eq!(skin::windows_accent(light.scheme), [0x00, 0x67, 0xC0]);
}

#[test]
fn a_focused_field_in_the_windows_skin_has_a_2_px_accent_bottom_edge_and_no_ring() {
    let outer = Rect::from_min_size(Pos2::new(20.0, 20.0), egui::vec2(200.0, 32.0));
    for th in [Theme::Dark, Theme::Light] {
        let t = Tokens::for_theme(th, false);
        for skin in Skin::all() {
            let ctx = ctx_in(skin, &t, 1.0);
            let edge = field::focus_edge(&ctx, outer, &t);
            if skin == Skin::Windows {
                let e = edge.expect("Windows has the edge");
                assert_eq!(e.height(), 2.0);
                assert_eq!(
                    (e.min.x, e.max.x, e.max.y),
                    (outer.min.x, outer.max.x, outer.max.y)
                );
            } else {
                assert!(edge.is_none(), "{skin:?} keeps its ring");
            }
        }
    }
    // High contrast keeps the ring even in Windows.
    let hc = Tokens::for_theme(Theme::HighContrast, false);
    let ctx = ctx_in(Skin::Windows, &hc, 1.0);
    assert!(field::focus_edge(&ctx, outer, &hc).is_none());
}

/// A text field drawn focused in `skin`: the shapes of one frame.
fn focused_field(skin: Skin, t: &Tokens) -> Vec<Shape> {
    let ctx = ctx_in(skin, t, 1.0);
    let mut text = String::from("abc");
    let mut shapes = Vec::new();
    for i in 0..4 {
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 200.0))),
                time: Some(1.0 + i as f64 * 0.1),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let r = TextField::new(&mut text, "Name").show(ui, t);
                    r.request_focus();
                });
            },
        );
        shapes = out.shapes.into_iter().map(|c| c.shape).collect();
    }
    shapes
}

#[test]
fn the_drawn_windows_field_shows_the_accent_edge_when_focused_and_other_skins_do_not() {
    for th in [Theme::Dark, Theme::Light] {
        let t = Tokens::for_theme(th, false);
        let acc = skin::windows_accent(t.scheme);
        let acc = Color32::from_rgb(acc[0], acc[1], acc[2]);
        let edge = |skin| {
            let shapes = focused_field(skin, &t);
            let mut flat = Vec::new();
            flatten(&shapes, &mut flat);
            flat.iter()
                .filter(|s| matches!(s, Shape::Rect(r) if r.fill == acc && (r.rect.height() - 2.0).abs() < 0.01 && r.rect.width() > 100.0))
                .count()
        };
        assert_eq!(
            edge(Skin::Windows),
            1,
            "{th:?}: Windows draws the 2 px edge"
        );
        assert_eq!(edge(Skin::MacOs), 0, "{th:?}: macOS has none");
        assert_eq!(edge(Skin::Gnome), 0, "{th:?}: GNOME has none");
    }
}
