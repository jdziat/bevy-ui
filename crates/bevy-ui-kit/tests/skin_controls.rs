//! The skin reaches the controls (task P1): the corner radius of a button, field, combo, popup, segment and dialog comes from the
//! skin by every theme, the three skins differ, non-glass themes stay flat, and a text button with no icon has its label centred.

use bevy_ui_kit::button::{self, BUTTON_PAD_X, Button, Kind, Motion, State};
use bevy_ui_kit::egui::{self, Color32, Pos2, Rect, Shape};
use bevy_ui_kit::field::TextField;
use bevy_ui_kit::select::Select;
use bevy_ui_kit::toggle::Segmented;
use bevy_ui_kit::{menu, theme};
use bevy_ui_core::skin::Skin;
use bevy_ui_core::tokens::{Theme, Tokens};

fn flatten<'a>(shapes: &'a [Shape], out: &mut Vec<&'a Shape>) {
    for s in shapes {
        match s {
            Shape::Vec(v) => flatten(v, out),
            other => out.push(other),
        }
    }
}

struct Drawn {
    shapes: Vec<Shape>,
    button: Rect,
}

/// One button drawn in `skin` by `t`, after three frames so the layout has settled.
fn draw_button(t: &Tokens, skin: Skin, kind: Kind, label: &str, icon: Option<&str>) -> Drawn {
    let ctx = egui::Context::default();
    theme::install_skin_fonts(&ctx, skin);
    theme::apply(&ctx, t, &skin.metrics(), 1.0, true);
    let mut rect = Rect::NOTHING;
    let mut shapes = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 400.0))),
            time: Some(1.0 + i as f64 * 0.1),
            ..Default::default()
        };
        let o = ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    ui.add_space(20.0);
                    let mut b = Button::new(kind, label);
                    if let Some(g) = icon {
                        b = b.icon(g);
                    }
                    rect = b.show(ui, t, Motion::REDUCED).rect;
                });
        });
        shapes = o.shapes.into_iter().map(|c| c.shape).collect();
    }
    Drawn {
        shapes,
        button: rect,
    }
}

fn text_rect(shapes: &[Shape], text: &str) -> Rect {
    let mut flat = Vec::new();
    flatten(shapes, &mut flat);
    flat.iter()
        .find_map(|s| match s {
            Shape::Text(ts) if ts.galley.job.text == text => {
                Some(Rect::from_min_size(ts.pos, ts.galley.size()))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{text:?} not drawn"))
}

fn rect_radii(shapes: &[Shape]) -> Vec<(Rect, u8)> {
    let mut flat = Vec::new();
    flatten(shapes, &mut flat);
    flat.iter()
        .filter_map(|s| match s {
            Shape::Rect(r) => Some((r.rect, r.corner_radius.nw)),
            _ => None,
        })
        .collect()
}

#[test]
fn an_icon_less_button_has_its_label_centred_with_twelve_pixels_each_side() {
    for skin in Skin::all() {
        for t in Theme::all().map(|th| Tokens::for_theme(th, false)) {
            for kind in [Kind::Primary, Kind::Secondary] {
                let d = draw_button(&t, skin, kind, "Add repository", None);
                let l = text_rect(&d.shapes, "Add repository");
                let id = format!("{} {} {kind:?}", skin.id(), t.theme.id());
                let left = l.min.x - d.button.min.x;
                let right = d.button.max.x - l.max.x;
                assert!(
                    (left - right).abs() <= 0.6,
                    "{id}: left {left} right {right}"
                );
                assert!((left - BUTTON_PAD_X).abs() <= 0.6, "{id}: pad {left}");
                let up = l.min.y - d.button.min.y;
                let down = d.button.max.y - l.max.y;
                assert!((up - down).abs() <= 1.5, "{id}: up {up} down {down}");
            }
        }
    }
}

#[test]
fn a_button_with_an_icon_has_a_14_px_icon_slot_and_a_6_px_gap() {
    let t = Tokens::for_theme(Theme::Dark, false);
    let plain = draw_button(&t, Skin::Windows, Kind::Secondary, "Browse", None);
    let with = draw_button(&t, Skin::Windows, Kind::Secondary, "Browse", Some("+"));
    let grown = with.button.width() - plain.button.width();
    assert!(
        (grown - (button::ICON_SIZE + button::ICON_GAP)).abs() <= 0.6,
        "icon slot plus gap: {grown}"
    );
    let l = text_rect(&with.shapes, "Browse");
    assert!(
        (l.min.x - with.button.min.x - (BUTTON_PAD_X + button::ICON_SIZE + button::ICON_GAP)).abs()
            <= 0.6
    );
}

#[test]
fn the_skin_radius_reaches_the_button_field_combo_segment_popup_and_dialog() {
    let mut seen: Vec<(Skin, Vec<u8>)> = Vec::new();
    for skin in Skin::all() {
        let m = skin.metrics();
        for t in Theme::all().map(|th| Tokens::for_theme(th, false)) {
            let id = format!("{} {}", skin.id(), t.theme.id());
            let ctx = egui::Context::default();
            theme::install_skin_fonts(&ctx, skin);
            theme::apply(&ctx, &t, &m, 1.0, true);
            assert_eq!(theme::control_radius(&ctx), m.control_radius, "{id}");
            assert_eq!(theme::dialog_radius(&ctx), m.dialog_radius, "{id}");
            assert_eq!(menu::popup_radius_in(&ctx), m.control_radius, "{id}");
            let mut text = String::new();
            let mut sel = 0usize;
            let mut seg = 0usize;
            let mut shapes = Vec::new();
            for i in 0..3 {
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(700.0, 400.0))),
                    time: Some(1.0 + i as f64 * 0.1),
                    ..Default::default()
                };
                let o = ctx.run(raw, |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                Button::new(Kind::Secondary, "Open").show(ui, &t, Motion::REDUCED);
                                TextField::new(&mut text, "Filter").show(ui, &t);
                                Select::new("Mode", &["One", "Two"]).show(
                                    ui,
                                    &t,
                                    Motion::REDUCED,
                                    &mut sel,
                                );
                                Segmented::new("View", &["List", "Grid"]).show(ui, &t, &mut seg);
                            });
                        });
                });
                shapes = o.shapes.into_iter().map(|c| c.shape).collect();
            }
            let radii = rect_radii(&shapes);
            // Four 1 px edges and fills of the controls (drawn 22 to 34 px tall), every one at the skin's radius; the segments inside the
            // track sit two pixels in and are the same radius or less.
            let ctrl: Vec<u8> = radii
                .iter()
                .filter(|(r, _)| r.height() >= 20.0 && r.height() <= 40.0 && r.width() > 24.0)
                .map(|(_, c)| *c)
                .collect();
            assert!(ctrl.len() >= 8, "{id}: {} control rects", ctrl.len());
            for c in &ctrl {
                assert!(
                    f32::from(*c) <= m.control_radius + 0.5 && *c > 0,
                    "{id}: radius {c} over the skin's {}",
                    m.control_radius
                );
            }
            assert!(
                ctrl.iter().any(|c| f32::from(*c) == m.control_radius),
                "{id}: no control at exactly {}: {ctrl:?}",
                m.control_radius
            );
            if t.theme == Theme::Dark {
                seen.push((skin, ctrl));
            }
        }
    }
    // The three skins draw different corners.
    let max: Vec<u8> = seen.iter().map(|(_, c)| *c.iter().max().unwrap()).collect();
    assert_eq!(
        max,
        vec![6, 4, 8, 8],
        "macOS, Windows, GNOME, KDE (a copy of GNOME until G4 U1)"
    );
}

/// Non-glass themes stay flat: no gradient mesh, no shadow, and every fill the controls draw is opaque.
#[test]
fn controls_stay_flat_and_opaque_in_every_skin_and_non_glass_theme() {
    for skin in Skin::all() {
        for t in Theme::all()
            .map(|th| Tokens::for_theme(th, false))
            .into_iter()
            .filter(|t| !t.theme.is_glass())
        {
            for state in State::ALL {
                let ctx = egui::Context::default();
                theme::install_skin_fonts(&ctx, skin);
                theme::apply(&ctx, &t, &skin.metrics(), 1.0, true);
                let mut shapes = Vec::new();
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 200.0))),
                    ..Default::default()
                };
                let o = ctx.run(raw, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        Button::new(Kind::Primary, "Go")
                            .state(state)
                            .show(ui, &t, Motion::REDUCED);
                        Button::new(Kind::Secondary, "Stop").state(state).show(
                            ui,
                            &t,
                            Motion::REDUCED,
                        );
                    });
                });
                shapes.extend(o.shapes.into_iter().map(|c| c.shape));
                let mut flat = Vec::new();
                flatten(&shapes, &mut flat);
                for s in flat {
                    match s {
                        Shape::Mesh(_) => {
                            panic!("{} {}: a mesh (gradient)", skin.id(), t.theme.id())
                        }
                        Shape::Rect(r) => {
                            assert!(
                                r.fill == Color32::TRANSPARENT || r.fill.a() == 255,
                                "{} {} alpha",
                                skin.id(),
                                t.theme.id()
                            );
                            assert_eq!(r.blur_width, 0.0);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

/// A segmented control in a column narrower than its options at full padding squeezes its padding so the track stays in the column,
/// in every skin (GNOME's 15 px body made the four coordination views 298 px wide in a 279 px column).
#[test]
fn a_segmented_control_that_would_overflow_its_column_squeezes_its_padding() {
    let options = ["roster", "file claims", "leases", "inbox"];
    for skin in Skin::all() {
        let t = Tokens::for_theme(Theme::Dark, false);
        for column in [279.0_f32, 252.0] {
            let ctx = egui::Context::default();
            theme::install_skin_fonts(&ctx, skin);
            theme::apply(&ctx, &t, &skin.metrics(), 1.0, true);
            let mut track = Rect::NOTHING;
            let mut seg = 0usize;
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
                            ui.allocate_ui(egui::vec2(column, 100.0), |ui| {
                                track =
                                    Segmented::new("View", &options).show(ui, &t, &mut seg).rect;
                            });
                        });
                });
            }
            assert!(
                track.width() <= column + 0.5,
                "{skin:?}: the track is {} wide in a {column} px column",
                track.width()
            );
        }
    }
}

/// A long button label or toggle label in a narrow column stays inside it in every skin: the button gives up padding (4 px each side
/// at the least) and the toggle's label wraps.
#[test]
fn a_long_button_and_toggle_stay_inside_a_narrow_column() {
    use bevy_ui_kit::toggle::{Toggle, ToggleKind};
    for skin in Skin::all() {
        let t = Tokens::for_theme(Theme::Dark, false);
        let ctx = egui::Context::default();
        theme::install_skin_fonts(&ctx, skin);
        theme::apply(&ctx, &t, &skin.metrics(), 1.0, true);
        let column = 266.0_f32;
        let (mut button, mut toggle) = (Rect::NOTHING, Rect::NOTHING);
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
                        ui.allocate_ui(egui::vec2(column, 200.0), |ui| {
                            button =
                                Button::new(Kind::Secondary, "Pause continuous fleet scheduling")
                                    .show(ui, &t, Motion::REDUCED)
                                    .rect;
                            toggle = Toggle::new(
                                ToggleKind::Switch,
                                false,
                                "Keep job job-alpha-1 on build-box-01",
                            )
                            .show(ui, &t, Motion::REDUCED)
                            .rect;
                        });
                    });
            });
        }
        assert!(
            button.width() <= column + 0.5,
            "{skin:?}: button {}",
            button.width()
        );
        assert!(
            toggle.width() <= column + 0.5,
            "{skin:?}: toggle {}",
            toggle.width()
        );
    }
}
