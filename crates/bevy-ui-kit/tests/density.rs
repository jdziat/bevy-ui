//! Native density (U9 N1): the drawn control height comes from the skin, the hit rect stays at least 24 px and is centred on
//! the drawn shape, at every skin and text scale.

use bevy_ui_kit::button::{self, Button, Kind, MIN_TARGET, Motion};
use bevy_ui_kit::egui::{self, epaint::Shape};
use bevy_ui_kit::field::TextField;
use bevy_ui_kit::select::Select;
use bevy_ui_kit::theme;
use bevy_ui_kit::toggle::Segmented;
use bevy_ui_core::skin::Skin;
use bevy_ui_core::tokens::{Theme, Tokens};

const SCALES: [f32; 7] = [0.8, 1.0, 1.25, 1.3, 1.6, 2.0, 3.0];

fn ctx_for(skin: Skin, k: f32) -> (egui::Context, Tokens) {
    let ctx = egui::Context::default();
    let t = Tokens::for_theme(Theme::all()[0], false);
    theme::apply(&ctx, &t, &skin.metrics(), k, false);
    (ctx, t)
}

struct Seen {
    /// The hit rect of each control and the heights of the filled rects drawn in it, in order of drawing.
    hits: Vec<egui::Rect>,
    fills: Vec<egui::Rect>,
}

fn run(ctx: &egui::Context, t: &Tokens) -> Seen {
    let mut hits = Vec::new();
    let mut sel = 0usize;
    let mut seg = 0usize;
    let mut text = String::new();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900.0, 900.0),
        )),
        ..Default::default()
    };
    let out = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            hits.push(
                Button::new(Kind::Secondary, "Save")
                    .show(ui, t, Motion::REDUCED)
                    .rect,
            );
            hits.push(
                Button::icon_only(Kind::Ghost, "x", "+")
                    .show(ui, t, Motion::REDUCED)
                    .rect,
            );
            hits.push(TextField::new(&mut text, "Name").show(ui, t).rect);
            hits.push(
                Select::new("Pick", &["One", "Two"])
                    .show(ui, t, Motion::REDUCED, &mut sel)
                    .rect,
            );
            hits.push(
                Segmented::new("Mode", &["A", "B"])
                    .show(ui, t, &mut seg)
                    .rect,
            );
        });
    });
    let fills = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if r.fill.a() > 0 && r.rect.height() < 400.0 => Some(r.rect),
            _ => None,
        })
        .collect();
    Seen { hits, fills }
}

#[test]
fn the_drawn_control_height_is_the_skin_metric_at_scale_one_and_grows_with_the_text() {
    for skin in Skin::all() {
        let base = skin.metrics().control_draw_height;
        let (ctx, _) = ctx_for(skin, 1.0);
        assert_eq!(button::drawn_h(&ctx), base, "{}", skin.id());
        let mut last = 0.0;
        for k in [1.0, 1.25, 1.6, 2.0] {
            let (ctx, _) = ctx_for(skin, k);
            let h = button::drawn_h(&ctx);
            assert!((h - base * k).abs() < 0.01, "{} x{k}: {h}", skin.id());
            assert!(h > last, "{} x{k}", skin.id());
            last = h;
        }
    }
}

#[test]
fn a_button_is_drawn_at_the_skin_height_inside_a_hit_rect_of_24_px_or_more() {
    for skin in Skin::all() {
        for k in SCALES {
            let (ctx, t) = ctx_for(skin, k);
            let seen = run(&ctx, &t);
            let id = format!("{} x{k}", skin.id());
            for h in &seen.hits {
                assert!(h.height() >= MIN_TARGET - 0.01, "{id}: hit {}", h.height());
                assert!(h.width() >= MIN_TARGET - 0.01, "{id}: hit w {}", h.width());
            }
            // The first filled rect is the text button's shape: the skin's height at the scale, centred on its hit rect.
            let shape = seen.fills[0];
            let want = button::drawn_h(&ctx);
            assert!(
                (shape.height() - want).abs() < 0.05,
                "{id}: {} vs {want}",
                shape.height()
            );
            assert!(
                (shape.center().y - seen.hits[0].center().y).abs() < 0.01,
                "{id}"
            );
            // Down to 22 px the hit rect reaches 1 px past the shape each side; a smaller text scale only widens it to 24.
            if want >= 22.0 {
                assert!(seen.hits[0].height() - shape.height() <= 2.0 + 0.01, "{id}");
            }
            assert!(seen.hits[0].contains_rect(shape), "{id}");
        }
    }
}

#[test]
fn macos_draws_a_22_px_control_and_a_24_px_target_at_scale_one() {
    let (ctx, t) = ctx_for(Skin::MacOs, 1.0);
    let seen = run(&ctx, &t);
    assert_eq!(seen.fills[0].height(), 22.0);
    assert_eq!(seen.hits[0].height(), 24.0);
}

#[test]
fn gnome_and_windows_slots_match_their_drawn_height() {
    // N1 gave GNOME 34; only macOS takes the N1 density now, so Windows and GNOME draw the pre-N1 32 px control.
    for (skin, want) in [(Skin::Windows, 32.0), (Skin::Gnome, 32.0)] {
        let (ctx, t) = ctx_for(skin, 1.0);
        let seen = run(&ctx, &t);
        assert_eq!(seen.hits[0].height(), want, "{}", skin.id());
        assert_eq!(seen.fills[0].height(), want, "{}", skin.id());
    }
}

#[test]
fn row_h_follows_the_skin_and_never_drops_under_the_target() {
    for (skin, want) in [
        (Skin::MacOs, 28.0),
        (Skin::Windows, 32.0),
        // N1 gave GNOME 36; restored to the pre-N1 32 so only macOS moves.
        (Skin::Gnome, 32.0),
    ] {
        let (ctx, _) = ctx_for(skin, 1.0);
        assert_eq!(button::row_h(&ctx, 99.0), want, "{}", skin.id());
        for k in SCALES {
            let (ctx, _) = ctx_for(skin, k);
            assert!(
                button::row_h(&ctx, 99.0) >= MIN_TARGET,
                "{} x{k}",
                skin.id()
            );
        }
    }
    // No skin applied: the caller's own height.
    assert_eq!(button::row_h(&egui::Context::default(), 30.0), 30.0);
}

#[test]
fn a_hover_fill_fades_in_over_120_ms_and_a_capture_or_reduced_motion_jumps() {
    use bevy_ui_kit::motion;
    let t = Tokens::for_theme(Theme::all()[0], false);
    let fill_after = |ctx: &egui::Context, frames: &[(f64, bool)]| -> Vec<Option<egui::Color32>> {
        let mut out = Vec::new();
        for &(time, hover) in frames {
            let mut raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 100.0),
                )),
                time: Some(time),
                ..Default::default()
            };
            if hover {
                raw.events
                    .push(egui::Event::PointerMoved(egui::pos2(30.0, 20.0)));
            }
            let o = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    Button::new(Kind::Secondary, "Save").show(ui, &t, Motion::FULL);
                });
            });
            out.push(o.shapes.iter().find_map(|c| match &c.shape {
                Shape::Rect(r) if r.rect.height() < 100.0 && r.fill.a() > 0 => Some(r.fill),
                _ => None,
            }));
        }
        out
    };
    let frames = [
        (0.0, false),
        (0.1, false),
        (0.2, true),
        (0.26, true),
        (0.4, true),
        (0.5, true),
    ];
    let ctx = egui::Context::default();
    theme::apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, false);
    let v = fill_after(&ctx, &frames);
    let (rest, mid, end) = (v[1], v[3], v[5]);
    assert_ne!(rest, end, "hover changes the fill");
    assert!(
        mid != rest && mid != end,
        "a frame 60 ms in is between: {v:?}"
    );
    // In a capture the first hovered frame already has the end fill.
    let cap = egui::Context::default();
    theme::apply(&cap, &t, &Skin::MacOs.metrics(), 1.0, false);
    motion::set_capture(&cap, true);
    let v = fill_after(&cap, &frames);
    assert_eq!(v[2], v[5], "{v:?}");
    let red = egui::Context::default();
    theme::apply(&red, &t, &Skin::MacOs.metrics(), 1.0, true);
    let v = fill_after(&red, &frames);
    assert_eq!(v[2], v[5], "{v:?}");
}
