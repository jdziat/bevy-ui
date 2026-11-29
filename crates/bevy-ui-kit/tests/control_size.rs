//! The control size scale (G1 round 6, `docs/design/bevy/g1-macos-glass.md` section 11): Regular is 22 high with radius 6 and 12 px of
//! padding, Large is 28 high with radius 8 and 16 px of padding, in the macOS skin with a Liquid Glass theme; every other pair has one
//! size and `Large` draws as `Regular` there.

use bevy_ui_core::skin::Skin;
use bevy_ui_core::tokens::{Theme, Tokens};
use bevy_ui_kit::button::{self, Button, ControlSize, Kind, Motion};
use bevy_ui_kit::egui::{self, Pos2, Rect};
use bevy_ui_kit::field::TextField;
use bevy_ui_kit::select::Select;
use bevy_ui_kit::toggle::{Segmented, Toggle};
use bevy_ui_kit::{motion, theme};

fn ctx_for(theme_id: Theme, skin: Skin) -> (egui::Context, Tokens) {
    let t = Tokens::for_look(theme_id, false, skin);
    let ctx = egui::Context::default();
    theme::install_look_fonts(&ctx, skin, t.macos_glass);
    theme::apply(&ctx, &t, &skin.metrics(), 1.0, true);
    (ctx, t)
}

/// Draw `add` for three frames in a capture and return what the kit recorded.
fn painted(ctx: &egui::Context, mut add: impl FnMut(&mut egui::Ui)) -> Vec<button::PaintedControl> {
    motion::set_capture(ctx, true);
    let mut out = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 400.0))),
            time: Some(1.0 + i as f64 * 0.1),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    add(ui);
                });
            out = button::painted_controls(ctx);
        });
    }
    out
}

const GLASS: [Theme; 2] = [Theme::LiquidGlassDark, Theme::LiquidGlassLight];

#[test]
fn the_scale_is_28_and_34_with_radius_8_and_10_and_padding_16_and_20() {
    assert_eq!(ControlSize::Regular.height(), 28.0);
    assert_eq!(ControlSize::Large.height(), 34.0);
    assert_eq!(ControlSize::Regular.radius(), 8.0);
    assert_eq!(ControlSize::Large.radius(), 10.0);
    assert_eq!(ControlSize::Regular.pad_x(), 16.0);
    assert_eq!(ControlSize::Large.pad_x(), 20.0);
    assert_eq!(ControlSize::ALL.len(), 2, "no third size");
    assert_eq!(button::GLASS_ICON_SIZE, 16.0);
    assert_eq!(button::ICON_GAP, 6.0);
}

#[test]
fn a_large_button_of_the_glass_pair_is_a_34_high_capsule_and_a_regular_one_28_with_radius_8() {
    for theme_id in GLASS {
        let (ctx, t) = ctx_for(theme_id, Skin::MacOs);
        let shapes = painted(&ctx, |ui| {
            Button::new(Kind::Primary, "Launch")
                .large()
                .id_salt("large")
                .show(ui, &t, Motion::REDUCED);
            Button::new(Kind::Primary, "Launch")
                .id_salt("regular")
                .show(ui, &t, Motion::REDUCED);
        });
        let prim: Vec<_> = shapes
            .iter()
            .filter(|c| c.kind == "button-primary")
            .collect();
        assert_eq!(prim.len(), 2, "{theme_id:?}");
        assert_eq!(prim[0].rect.height(), 34.0, "{theme_id:?} Large");
        assert_eq!(
            prim[0].radius,
            Some(17.0),
            "{theme_id:?} Large is a capsule"
        );
        assert_eq!(prim[1].rect.height(), 28.0, "{theme_id:?} Regular");
        assert_eq!(prim[1].radius, Some(8.0), "{theme_id:?} Regular");
    }
}

#[test]
fn a_large_button_has_20_px_of_padding_each_side_and_a_regular_one_16() {
    for theme_id in GLASS {
        let (ctx, t) = ctx_for(theme_id, Skin::MacOs);
        let shapes = painted(&ctx, |ui| {
            let label_w = ui
                .painter()
                .layout_no_wrap(
                    "Launch".to_string(),
                    egui::FontId::proportional(theme::sizes(ui.ctx()).body),
                    egui::Color32::PLACEHOLDER,
                )
                .size()
                .x;
            ui.data_mut(|d| d.insert_temp(egui::Id::new("label_w"), label_w));
            // A Large capsule sets its label in the semibold face.
            let large_w = ui
                .painter()
                .layout_no_wrap(
                    "Launch".to_string(),
                    button::capsule_font(ui.ctx(), ControlSize::Large),
                    egui::Color32::PLACEHOLDER,
                )
                .size()
                .x;
            ui.data_mut(|d| d.insert_temp(egui::Id::new("large_w"), large_w));
            Button::new(Kind::Primary, "Launch")
                .large()
                .id_salt("large")
                .show(ui, &t, Motion::REDUCED);
            Button::new(Kind::Primary, "Launch")
                .id_salt("regular")
                .show(ui, &t, Motion::REDUCED);
        });
        let label_w: f32 = ctx.data(|d| d.get_temp(egui::Id::new("label_w"))).unwrap();
        let large_w: f32 = ctx.data(|d| d.get_temp(egui::Id::new("large_w"))).unwrap();
        let prim: Vec<_> = shapes
            .iter()
            .filter(|c| c.kind == "button-primary")
            .collect();
        // A Large capsule is on whole device pixels (at most half a pixel off the natural width).
        assert!(
            (prim[0].rect.width() - (large_w + 40.0)).abs() <= 0.5,
            "{theme_id:?} Large"
        );
        assert!(
            (prim[1].rect.width() - (label_w + 32.0)).abs() < 0.01,
            "{theme_id:?} Regular"
        );
        let want = |size| button::text_button_width_for(&ctx, label_w, false, size);
        assert!(
            (button::text_button_width_for(&ctx, large_w, false, ControlSize::Large)
                - prim[0].rect.width())
            .abs()
                <= 0.5
        );
        assert!((want(ControlSize::Regular) - prim[1].rect.width()).abs() < 0.01);
    }
}

#[test]
fn a_field_and_a_select_take_the_size_too() {
    for theme_id in GLASS {
        let (ctx, t) = ctx_for(theme_id, Skin::MacOs);
        let mut text = String::new();
        let shapes = painted(&ctx, |ui| {
            TextField::new(&mut text, "Large field")
                .size(ControlSize::Large)
                .width(200.0)
                .show(ui, &t);
            TextField::new(&mut text, "Regular field")
                .width(200.0)
                .id_salt("r")
                .show(ui, &t);
            let mut sel = 0;
            Select::new("Large select", &["A", "B"])
                .size(ControlSize::Large)
                .width(200.0)
                .show(ui, &t, Motion::REDUCED, &mut sel);
            Select::new("Regular select", &["A", "B"])
                .width(200.0)
                .id_salt("r")
                .show(ui, &t, Motion::REDUCED, &mut sel);
        });
        let get = |kind: &str| -> Vec<&button::PaintedControl> {
            shapes.iter().filter(|c| c.kind == kind).collect()
        };
        for kind in ["field", "select"] {
            let v = get(kind);
            assert_eq!(v.len(), 2, "{theme_id:?} {kind}");
            assert_eq!(v[0].rect.height(), 34.0, "{theme_id:?} {kind} Large");
            // A Large field is a capsule in the capsule family (the controls table); a select keeps the Large radius 8.
            assert_eq!(
                v[0].radius,
                Some(if kind == "field" { 17.0 } else { 10.0 }),
                "{theme_id:?} {kind} Large"
            );
            assert_eq!(v[1].rect.height(), 28.0, "{theme_id:?} {kind} Regular");
            assert_eq!(v[1].radius, Some(8.0), "{theme_id:?} {kind} Regular");
        }
    }
}

#[test]
fn a_large_toggle_row_and_segmented_control_take_the_large_slot_and_the_mark_keeps_its_size() {
    for theme_id in GLASS {
        let (ctx, t) = ctx_for(theme_id, Skin::MacOs);
        let mut rows = Vec::new();
        let shapes = painted(&ctx, |ui| {
            let r = Toggle::checkbox(true, "Large checkbox")
                .size(ControlSize::Large)
                .id_salt("l")
                .show(ui, &t, Motion::REDUCED);
            let r2 = Toggle::checkbox(true, "Regular checkbox")
                .id_salt("r")
                .show(ui, &t, Motion::REDUCED);
            Toggle::switch(true, "Switch")
                .size(ControlSize::Large)
                .id_salt("s")
                .show(ui, &t, Motion::REDUCED);
            rows = vec![r.rect.height(), r2.rect.height()];
            let mut sel = 0;
            Segmented::new("Large seg", &["One", "Two"])
                .size(ControlSize::Large)
                .show(ui, &t, &mut sel);
        });
        assert_eq!(rows[0], 34.0, "{theme_id:?} Large row");
        assert_eq!(rows[1], 24.0, "{theme_id:?} Regular checkbox row");
        let on: Vec<_> = shapes
            .iter()
            .filter(|c| c.kind.starts_with("toggle"))
            .collect();
        assert!(
            !on.is_empty()
                && on
                    .iter()
                    .all(|c| c.rect.width() == 38.0 && c.rect.height() == 22.0),
            "{theme_id:?}: the switch mark is 38 x 22 at the Large size too"
        );
        let seg: Vec<_> = shapes.iter().filter(|c| c.kind == "segmented").collect();
        assert_eq!(seg[0].rect.height(), 34.0, "{theme_id:?} Large segmented");
    }
}

#[test]
fn every_other_pair_draws_large_as_regular() {
    for (theme_id, skin) in [
        // The Windows skin in Dark and Light has its own Large (40, `tests/windows_controls.rs`); in High contrast it is plain.
        (Theme::HighContrast, Skin::Windows),
        // The GNOME skin in Dark and Light has its own Large (42, `tests/gnome_controls.rs`); in High contrast it is plain.
        (Theme::HighContrast, Skin::Gnome),
    ] {
        let (ctx, t) = ctx_for(theme_id, skin);
        let mut heights = Vec::new();
        let mut widths = Vec::new();
        let mut text = String::new();
        let mut field_h = Vec::new();
        painted(&ctx, |ui| {
            heights.clear();
            widths.clear();
            field_h.clear();
            for (i, size) in [ControlSize::Regular, ControlSize::Large]
                .into_iter()
                .enumerate()
            {
                let r = Button::new(Kind::Primary, "Launch")
                    .size(size)
                    .id_salt(i)
                    .show(ui, &t, Motion::REDUCED);
                heights.push(r.rect.height());
                widths.push(r.rect.width());
                let f = TextField::new(&mut text, "f")
                    .size(size)
                    .width(100.0)
                    .id_salt(("f", i))
                    .show(ui, &t);
                field_h.push(f.rect.height());
            }
        });
        assert_eq!(heights[0], heights[1], "{theme_id:?} {skin:?}");
        assert_eq!(widths[0], widths[1], "{theme_id:?} {skin:?}");
        assert_eq!(field_h[0], field_h[1], "{theme_id:?} {skin:?}");
    }
}

#[test]
fn a_text_scale_grows_both_sizes_and_keeps_the_radii() {
    for theme_id in GLASS {
        let t = Tokens::for_look(theme_id, false, Skin::MacOs);
        let ctx = egui::Context::default();
        theme::install_look_fonts(&ctx, Skin::MacOs, true);
        theme::apply(&ctx, &t, &Skin::MacOs.metrics(), 1.3, true);
        let shapes = painted(&ctx, |ui| {
            Button::new(Kind::Primary, "Launch")
                .large()
                .id_salt("l")
                .show(ui, &t, Motion::REDUCED);
            Button::new(Kind::Primary, "Launch")
                .id_salt("r")
                .show(ui, &t, Motion::REDUCED);
        });
        let prim: Vec<_> = shapes
            .iter()
            .filter(|c| c.kind == "button-primary")
            .collect();
        assert!(
            (prim[0].rect.height() - 34.0 * 1.3).abs() <= 0.5,
            "whole pixels: 44 of 44.2"
        );
        assert!((prim[1].rect.height() - 28.0 * 1.3).abs() < 0.5);
        assert_eq!(prim[0].radius, Some(22.0), "a capsule: half of 44");
        assert_eq!(prim[1].radius, Some(8.0));
    }
}
