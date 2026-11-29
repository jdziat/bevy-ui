//! The F7 foundation fixes from the design review (grade B): weight tier, code surface, busy button, destructive dialog,
//! container edges, hover and pressed steps, focus ring geometry, tab strip, menu, overlay widths, icon-only buttons, pane
//! chrome and the radius contract. Headless: egui frames, the painted shapes and the AccessKit tree are read back.

#![allow(dead_code)]

use bevy_ui_kit::a11y::{NodeInfo, Tree};
use bevy_ui_kit::egui::{self, Color32, Pos2, Rect, accesskit, epaint::Shape};
use bevy_ui_kit::theme;
use bevy_ui_core::tokens::{Rgb, Theme, Tokens, contrast};

pub struct Frame {
    pub shapes: Vec<Shape>,
    pub tree: Tree,
}

/// Run `ui` for three frames in a `w` x `h` screen with the fonts installed and the theme applied; return the last frame.
pub fn run(t: &Tokens, (w, h): (f32, f32), mut ui: impl FnMut(&mut egui::Ui)) -> Frame {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    theme::install_fonts(&ctx);
    // The Windows geometry with the theme's own accent: these tests assert on `t.accent` (the skin accent has its own tests in
    // `skin_accent.rs`).
    let mut m = bevy_ui_core::skin::Skin::Windows.metrics();
    m.accent_light = None;
    m.accent_dark = None;
    theme::apply(&ctx, t, &m, 1.0, true);
    let mut out = Frame {
        shapes: vec![],
        tree: Tree::default(),
    };
    for i in 0..3 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h))),
            time: Some(1.0 + i as f64 * 0.1),
            focused: true,
            ..Default::default()
        };
        let o = ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |p| ui(p));
        });
        if let Some(u) = o.platform_output.accesskit_update {
            out.tree = Tree::from_update(&u);
        }
        out.shapes = o.shapes.into_iter().map(|c| c.shape).collect();
    }
    out
}

pub fn all() -> Vec<Tokens> {
    Theme::all()
        .into_iter()
        .map(|t| Tokens::for_theme(t, false))
        .collect()
}

pub fn flat(shapes: &[Shape]) -> Vec<&Shape> {
    let mut v = Vec::new();
    for s in shapes {
        if let Shape::Vec(inner) = s {
            v.extend(flat(inner));
        } else {
            v.push(s);
        }
    }
    v
}

/// The font a painted text run was laid out in, found by its text.
pub fn font_of(shapes: &[Shape], text: &str) -> Option<egui::FontId> {
    flat(shapes).into_iter().find_map(|s| match s {
        Shape::Text(ts) if ts.galley.text() == text => ts
            .galley
            .job
            .sections
            .first()
            .map(|sec| sec.format.font_id.clone()),
        _ => None,
    })
}

pub fn rgb_of(c: Color32) -> Rgb {
    [c.r(), c.g(), c.b()]
}

pub fn node_named<'a>(tree: &'a Tree, role: accesskit::Role, name: &str) -> Option<&'a NodeInfo> {
    tree.by_role(role)
        .into_iter()
        .find(|n| n.name.as_deref() == Some(name))
}

// ---------------------------------------------------------------- 2: weight tier

#[test]
fn titles_and_h1_to_h3_are_semibold_and_h4_is_not() {
    use bevy_ui_kit::dialog::{Action, Dialog};
    use bevy_ui_kit::pane::Pane;
    use bevy_ui_kit::sheet::Sheet;
    // The harness applies the Windows skin at scale 1, so the sizes are that skin's.
    let z = theme::TypeSizes::of(&bevy_ui_core::skin::Skin::Windows.metrics(), 1.0);
    let semibold = theme::semibold_family();
    for t in all() {
        let f = run(&t, (700.0, 900.0), |ui| {
            Dialog::new("d", "Dialog title")
                .body("body")
                .action(Action::new("OK"))
                .show_inline(ui, &t);
            Sheet::new("s", "Sheet title").show_inline(ui, &t, |_, _| {});
            bevy_ui_kit::markdown::show(
                ui,
                &t,
                "# One\n\n## Two\n\n### Three\n\n#### Four\n",
                &mut |_| {},
            );
            ui.allocate_ui(egui::vec2(400.0, 120.0), |ui| {
                Pane::new("p", "pane", "Pane title").show(ui, &t, |_| {});
            });
        });
        let id = t.theme.id();
        for (text, size) in [
            ("Dialog title", z.title),
            ("Sheet title", z.title),
            ("Pane title", z.title),
            ("One", z.display),
            ("Two", z.heading),
            ("Three", z.title),
        ] {
            let font = font_of(&f.shapes, text).unwrap_or_else(|| panic!("{id}: {text} not drawn"));
            assert_eq!(font.family, semibold, "{id}: {text} is not semibold");
            assert_eq!(font.size, size, "{id}: {text} size");
        }
        let four = font_of(&f.shapes, "Four").expect("h4 drawn");
        assert_ne!(four.family, semibold, "{id}: h4 stays in the body weight");
    }
}

// ---------------------------------------------------------------- 3: code and diff surface

pub fn rects(shapes: &[Shape]) -> Vec<&egui::epaint::RectShape> {
    flat(shapes)
        .into_iter()
        .filter_map(|s| match s {
            Shape::Rect(r) => Some(r),
            _ => None,
        })
        .collect()
}

fn px(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn code_page(t: &Tokens) -> Frame {
    run(t, (900.0, 1400.0), |ui| {
        bevy_ui_kit::board::text_widgets(ui, t, 880.0);
    })
}

#[test]
fn every_code_block_and_the_diff_have_a_one_pixel_outline_in_line_or_border() {
    use bevy_ui_kit::highlight;
    for t in all() {
        let id = t.theme.id();
        let want = if t.theme == Theme::HighContrast {
            t.border
        } else {
            t.line
        };
        assert_eq!(highlight::outline(&t), want, "{id}");
        let f = code_page(&t);
        let outlined: Vec<Rect> = rects(&f.shapes)
            .into_iter()
            .filter(|r| {
                r.stroke.width == 1.0 && r.stroke.color == px(want) && r.fill == px(t.code_bg)
            })
            .map(|r| r.rect)
            .collect();
        let pres = f.tree.by_role(accesskit::Role::Pre);
        assert!(pres.len() >= 2, "{id}: fence and board block");
        for n in pres {
            let b = n.bounds.unwrap();
            let c = Pos2::new(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
            assert!(
                outlined.iter().any(|r| r.contains(c)),
                "{id}: code block has no outline"
            );
        }
        // The diff container: an outlined code-surface rect that holds the file line.
        let c = flat(&f.shapes)
            .into_iter()
            .find_map(|s| match s {
                Shape::Text(ts) if ts.galley.text().starts_with("src/lib.rs") => {
                    Some(ts.pos + ts.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("diff file line text");
        assert!(
            outlined.iter().any(|r| r.contains(c)),
            "{id}: diff has no outline"
        );
    }
}

#[test]
fn the_code_surface_is_not_the_panel_or_the_terminal_and_the_board_seats_it_on_the_panel() {
    for t in all() {
        let id = t.theme.id();
        let f = code_page(&t);
        let seat = rects(&f.shapes)
            .into_iter()
            .any(|r| r.fill == px(t.panel_top) && r.rect.width() > 600.0);
        assert!(seat, "{id}: markdown and diff are not seated on panel_top");
        assert_ne!(t.code_bg, t.panel_top, "{id}");
        if t.theme != Theme::HighContrast {
            assert_ne!(t.code_bg, t.terminal, "{id}");
        }
        if t.scheme == bevy_ui_core::tokens::Scheme::Light {
            assert!(
                bevy_ui_core::tokens::luminance(t.code_bg)
                    < bevy_ui_core::tokens::luminance(t.panel_top),
                "{id}: light code surface is a step darker than the panel"
            );
            // The second palette is what the highlighter draws with on a light surface.
            for kind in bevy_ui_kit::highlight::TokenKind::ALL {
                let c = bevy_ui_kit::highlight::color(kind, &t);
                assert!(
                    contrast(c, t.code_bg) >= 4.5,
                    "{id}: {kind:?} on the light code surface"
                );
            }
            assert!(
                contrast(
                    bevy_ui_kit::highlight::color(
                        bevy_ui_kit::highlight::TokenKind::Keyword,
                        &t
                    ),
                    t.ansi[13]
                ) > 1.0
            );
        }
    }
}

#[test]
fn a_one_line_block_is_a_rounded_rectangle_never_a_capsule_and_a_tall_one_takes_the_card_radius() {
    use bevy_ui_kit::highlight::{ONE_LINE_MAX_RADIUS, block_radius, inline_radius};
    for t in all() {
        let id = t.theme.id();
        let one = t.r_control.min(ONE_LINE_MAX_RADIUS);
        assert_eq!(block_radius(&t, 1), one, "{id}");
        assert_eq!(block_radius(&t, 0), one, "{id}");
        assert_eq!(block_radius(&t, 2), t.r_card, "{id}");
        assert!(t.r_card > t.r_control, "{id}");
        let f = run(&t, (600.0, 300.0), |ui| {
            bevy_ui_kit::markdown::code_block(ui, &t, "let x = 1;", None, "plain text");
            ui.add_space(8.0);
            bevy_ui_kit::markdown::code_block(ui, &t, "a\nb\nc", None, "plain text");
        });
        let blocks: Vec<_> = rects(&f.shapes)
            .into_iter()
            .filter(|r| r.fill == px(t.code_bg))
            .collect();
        assert_eq!(blocks.len(), 2, "{id}");
        // A one-line block's corner is under half its height (a rounded rectangle, not a pill).
        let (h1, r1) = (blocks[0].rect.height(), blocks[0].corner_radius.nw as f32);
        assert!(
            r1 < h1 / 2.0 - 2.0,
            "{id}: one-line block radius {r1} on {h1} is a capsule"
        );
        assert_eq!(r1, one.round(), "{id}");
        assert_eq!(blocks[1].corner_radius.nw as f32, t.r_card.round(), "{id}");
        // Inline code: a small radius under half the line's height.
        assert!(inline_radius(&t) <= 4.0 && inline_radius(&t) > 0.0, "{id}");
        let f = run(&t, (600.0, 200.0), |ui| {
            bevy_ui_kit::markdown::show(ui, &t, "Use `agent` here", &mut |_| {});
        });
        let wells: Vec<_> = rects(&f.shapes)
            .into_iter()
            .filter(|r| r.fill == px(t.input))
            .collect();
        assert_eq!(wells.len(), 1, "{id}: one inline code well");
        let w = wells[0];
        assert_eq!(w.corner_radius.nw as f32, inline_radius(&t).round(), "{id}");
        assert!(
            (w.corner_radius.nw as f32) < w.rect.height() / 2.0 - 2.0,
            "{id}: inline code is a capsule"
        );
    }
}

// The chip's corner is one rule: r_control held to half the height, on the kit chip, the board and the sidebar row.
#[test]
fn a_chip_radius_is_r_control_held_to_half_its_height_and_is_tinted() {
    use bevy_ui_kit::chip::{CHIP_H, ChipKind, chip, chip_radius, fill};
    for t in all() {
        let id = t.theme.id();
        assert_eq!(chip_radius(&t), t.r_control.min(CHIP_H / 2.0), "{id}");
        let f = run(&t, (300.0, 100.0), |ui| {
            chip(ui, &t, ChipKind::Working, "Working");
        });
        let well = rects(&f.shapes)
            .into_iter()
            .find(|r| r.rect.height() == CHIP_H)
            .expect("chip well");
        assert_eq!(
            well.corner_radius.nw as f32,
            chip_radius(&t).round(),
            "{id}"
        );
        assert_eq!(well.fill, px(fill(&t, ChipKind::Working)), "{id}");
        // Tinted: the four states are not the plain recessed well.
        for k in [
            ChipKind::Blocked,
            ChipKind::Done,
            ChipKind::Working,
            ChipKind::Idle,
        ] {
            assert_ne!(fill(&t, k), t.input, "{id} {k:?}: chip well is not tinted");
        }
        assert_eq!(fill(&t, ChipKind::Neutral), t.input, "{id}");
    }
}

// The rendered chip text is lighter than its token colour (antialiased 12 px text), so the token ratio keeps a margin: 5.3:1 on
// the well, in every theme and for every kind, keeps the rendered ratio over the rig's 4.5:1.
#[test]
fn chip_text_keeps_a_contrast_margin_on_its_well_in_every_theme() {
    use bevy_ui_kit::chip::{ChipKind, fill, ink};
    use bevy_ui_core::tokens::contrast;
    for t in all() {
        for k in ChipKind::ALL {
            let ratio = contrast(ink(&t, k), fill(&t, k));
            assert!(
                ratio >= 5.3,
                "{} {k:?}: chip text on its well is {ratio:.2}:1, under 5.3:1",
                t.theme.id()
            );
        }
    }
}

// ---------------------------------------------------------------- 4: busy button keeps its width, 12: icon-only square

use bevy_ui_kit::button::{self, Button, Kind, Motion, State};

fn button_rect(t: &Tokens, make: impl Fn() -> Button<'static>) -> Rect {
    let mut r = Rect::NOTHING;
    run(t, (600.0, 200.0), |ui| {
        r = make().show(ui, t, Motion::REDUCED).rect;
    });
    r
}

#[test]
fn a_text_button_has_the_same_width_at_rest_and_busy_with_or_without_an_icon() {
    for t in all() {
        for kind in Kind::ALL {
            let rest = button_rect(&t, || Button::new(kind, "Save").state(State::Rest));
            let busy = button_rect(&t, || Button::new(kind, "Save").state(State::Busy));
            assert_eq!(rest.width(), busy.width(), "{} {kind:?}", t.theme.id());
            assert_eq!(rest.height(), busy.height());
            let rest = button_rect(&t, || {
                Button::new(kind, "Save").icon("+").state(State::Rest)
            });
            let busy = button_rect(&t, || {
                Button::new(kind, "Save").icon("+").state(State::Busy)
            });
            assert_eq!(rest.width(), busy.width(), "{} {kind:?} icon", t.theme.id());
            // Every other state too.
            for s in State::ALL {
                let r = button_rect(&t, || Button::new(kind, "Save").state(s));
                assert_eq!(
                    r.width(),
                    button_rect(&t, || Button::new(kind, "Save").state(State::Rest)).width(),
                    "{s:?}"
                );
            }
        }
    }
}

#[test]
fn the_icon_only_busy_ring_is_smaller_and_sits_inside_the_square() {
    const { assert!(button::BUSY_RADIUS_ICON < button::BUSY_RADIUS) };
    for t in all() {
        let r = button_rect(&t, || {
            Button::icon_only(Kind::Secondary, "+", "Add").state(State::Busy)
        });
        assert!(
            button::BUSY_RADIUS_ICON + 1.8 < r.width() / 2.0 - 4.0,
            "ring clear of the edge"
        );
    }
}

#[test]
fn an_icon_only_button_is_a_32_px_rounded_square_not_a_circle() {
    assert_eq!(
        button::ICON_BUTTON,
        button::CONTROL_H,
        "same height as the other controls"
    );
    for t in all() {
        let id = t.theme.id();
        for s in State::ALL {
            let r = button_rect(&t, || {
                Button::icon_only(Kind::Secondary, "+", "Add").state(s)
            });
            assert_eq!(r.size(), egui::vec2(32.0, 32.0), "{id} {s:?}");
            let text = button_rect(&t, || Button::new(Kind::Secondary, "Add").state(s));
            assert_eq!(
                r.height(),
                text.height(),
                "{id} {s:?}: as tall as a text button"
            );
        }
        // The 44 px touch variant stays.
        let touch = button_rect(&t, || {
            Button::icon_only(Kind::Secondary, "+", "Add").touch(true)
        });
        assert_eq!(touch.size(), egui::vec2(44.0, 44.0), "{id}");
        let f = run(&t, (200.0, 100.0), |ui| {
            Button::icon_only(Kind::Secondary, "+", "Add")
                .state(State::Rest)
                .show(ui, &t, Motion::REDUCED);
        });
        let corner = rects(&f.shapes)
            .into_iter()
            .find(|r| r.rect.size() == egui::vec2(32.0, 32.0))
            .expect("the button rect")
            .corner_radius
            .nw;
        assert_eq!(
            corner as f32,
            bevy_ui_core::skin::Skin::Windows
                .metrics()
                .control_radius,
            "{id}: radius from the skin"
        );
        assert!(
            (corner as f32) < 16.0,
            "{id}: not a circle (half the side is 16)"
        );
    }
}

// ---------------------------------------------------------------- 14: radius contract

#[test]
fn buttons_use_the_skin_radius_in_every_theme() {
    let mut seen = Vec::new();
    for t in all() {
        let f = run(&t, (300.0, 100.0), |ui| {
            Button::new(Kind::Secondary, "Save")
                .state(State::Rest)
                .show(ui, &t, Motion::REDUCED);
        });
        let r = rects(&f.shapes)
            .into_iter()
            .find(|r| r.rect.height() == button::CONTROL_H)
            .expect("button rect");
        assert_eq!(
            r.corner_radius.nw as f32,
            bevy_ui_core::skin::Skin::Windows
                .metrics()
                .control_radius,
            "{}",
            t.theme.id()
        );
        assert!(
            (r.corner_radius.nw as f32) < r.rect.height() / 2.0,
            "{}: a pill",
            t.theme.id()
        );
        seen.push((t.theme, r.corner_radius.nw));
    }
    // The radius is the skin's, so every theme draws the same corner (the skins differ: tests/skin_controls.rs).
    let radii: std::collections::BTreeSet<u8> = seen.iter().map(|s| s.1).collect();
    assert_eq!(radii.into_iter().collect::<Vec<_>>(), vec![4]);
}

#[test]
fn a_selected_row_is_a_rounded_rectangle_from_r_control_not_a_capsule() {
    use bevy_ui_kit::list::row_radius;
    for t in all() {
        for h in [22.0, 24.0, 28.0, 36.0] {
            let r = row_radius(&t, h);
            assert!(r <= t.r_control, "{}: from r_control", t.theme.id());
            assert!(
                r < h / 2.0 - 2.0,
                "{}: {r} on {h} is a capsule",
                t.theme.id()
            );
            assert!(r > 4.0, "{}: still rounded", t.theme.id());
        }
        // The painted selected row of the board list.
        let d = run(&t, (700.0, 1000.0), |ui| {
            bevy_ui_kit::board::lists(ui, &t, Motion::REDUCED, 680.0);
        });
        let sel = rects(&d.shapes)
            .into_iter()
            .find(|r| r.fill == px(t.segment) && r.rect.height() <= 24.0 && r.rect.width() > 200.0)
            .expect("selected row fill");
        assert!(
            (sel.corner_radius.nw as f32) < sel.rect.height() / 2.0 - 2.0,
            "{}: capsule",
            t.theme.id()
        );
    }
}

// ---------------------------------------------------------------- 5: destructive confirm

#[test]
fn a_destructive_dialog_confirms_with_danger_and_a_normal_one_with_primary() {
    use bevy_ui_kit::dialog::{Action, Dialog, Tone};
    assert_eq!(Tone::Normal.kind(), Kind::Primary);
    assert_eq!(Tone::Destructive.kind(), Kind::Danger);
    for t in all() {
        for (tone, kind) in [
            (Tone::Normal, Kind::Primary),
            (Tone::Destructive, Kind::Danger),
        ] {
            let f = run(&t, (700.0, 400.0), |ui| {
                Dialog::new("d", "Close all tabs?")
                    .action(Action::new("Cancel"))
                    .action(Action::new("Close all").primary())
                    .tone(tone)
                    .show_inline(ui, &t);
            });
            // The destructive confirm is a solid Danger fill (on-danger text at 4.5:1), which outweighs the Secondary Cancel.
            let want = if tone == Tone::Destructive {
                let solid = button::solid_danger_look(&t, State::Rest);
                assert_eq!(solid.fill, Some(t.blocked), "{}", t.theme.id());
                assert_eq!(solid.text, t.on_danger, "{}", t.theme.id());
                assert!(
                    contrast(solid.text, solid.fill.unwrap()) >= 4.5,
                    "{}: on-danger text",
                    t.theme.id()
                );
                for s in [State::Hover, State::Pressed] {
                    let l = button::solid_danger_look(&t, s);
                    assert!(
                        contrast(l.text, l.fill.unwrap()) >= 4.5,
                        "{} {s:?}: on-danger text",
                        t.theme.id()
                    );
                }
                solid
            } else {
                button::look(&t, kind, State::Rest)
            };
            let ink = font_text_color(&f.shapes, "Close all").expect("label drawn");
            assert_eq!(
                ink,
                px(want.text),
                "{} {tone:?}: confirm text",
                t.theme.id()
            );
            let fill_ok = want.fill.is_some_and(|c| {
                rects(&f.shapes)
                    .iter()
                    .any(|r| r.fill == px(c) && r.rect.height() >= 28.0)
            });
            assert!(fill_ok, "{} {tone:?}: confirm fill", t.theme.id());
            // The cancel button stays Secondary in both.
            let cancel = font_text_color(&f.shapes, "Cancel").unwrap();
            assert_eq!(
                cancel,
                px(button::look(&t, Kind::Secondary, State::Rest).text)
            );
        }
    }
}

fn font_text_color(shapes: &[Shape], text: &str) -> Option<Color32> {
    flat(shapes).into_iter().find_map(|s| match s {
        Shape::Text(ts) if ts.galley.text() == text => Some(
            ts.galley
                .job
                .sections
                .first()
                .map(|s| s.format.color)
                .filter(|c| *c != Color32::PLACEHOLDER)
                .unwrap_or(ts.override_text_color.unwrap_or(ts.fallback_color)),
        ),
        _ => None,
    })
}

#[test]
fn the_board_close_all_tabs_dialog_is_destructive() {
    let t = Tokens::for_theme(Theme::Dark, false);
    let f = run(&t, (900.0, 1400.0), |ui| {
        bevy_ui_kit::board::overlays(ui, &t, 600.0)
    });
    let danger = button::solid_danger_look(&t, State::Rest);
    assert_eq!(
        font_text_color(&f.shapes, "Close all"),
        Some(px(danger.text))
    );
}

/// The sheet has the dialog's rounded corners (`r_panel`), not square ones.
#[test]
fn the_sheet_has_the_dialogs_corner_radius() {
    use bevy_ui_kit::dialog::{Action, Dialog};
    use bevy_ui_kit::sheet::Sheet;
    for t in all() {
        let f = run(&t, (700.0, 900.0), |ui| {
            Dialog::new("d", "Dialog title")
                .body("body")
                .action(Action::new("OK"))
                .show_inline(ui, &t);
            Sheet::new("s", "Sheet title").show_inline(ui, &t, |_, _| {});
        });
        let panels: Vec<u8> = rects(&f.shapes)
            .into_iter()
            .filter(|r| r.fill == px(t.panel_top) && r.rect.width() > 200.0)
            .map(|r| r.corner_radius.nw)
            .collect();
        assert_eq!(panels.len(), 2, "{}: dialog and sheet cards", t.theme.id());
        assert_eq!(
            panels[0],
            panels[1],
            "{}: sheet matches dialog",
            t.theme.id()
        );
        assert_eq!(
            f32::from(panels[1]),
            bevy_ui_core::skin::Skin::Windows.metrics().dialog_radius,
            "{}",
            t.theme.id()
        );
    }
}

// ---------------------------------------------------------------- 6: container edges

#[test]
fn containers_use_the_container_edge_and_controls_keep_the_border() {
    use bevy_ui_kit::dialog::{Action, Dialog};
    use bevy_ui_kit::menu::{Item, Menu};
    use bevy_ui_kit::pane::Pane;
    use bevy_ui_kit::sheet::Sheet;
    for t in all() {
        let id = t.theme.id();
        let edge = px(t.container_edge());
        let f = run(&t, (700.0, 1100.0), |ui| {
            Dialog::new("d", "T")
                .body("b")
                .action(Action::new("OK"))
                .show_inline(ui, &t);
            Sheet::new("s", "S").show_inline(ui, &t, |_, _| {});
            Menu::new("m", "M", Pos2::ZERO, vec![Item::new("A")]).show_inline(ui, &t);
            ui.allocate_ui(egui::vec2(300.0, 100.0), |ui| {
                Pane::new("p", "pane", "Pane").show(ui, &t, |_| {});
            });
            let mut toasts = bevy_ui_kit::toast::Toasts::new();
            toasts.push(bevy_ui_kit::toast::Spec::info("Hello"));
            toasts.tick(0.0);
            toasts.show_inline(ui, &t);
        });
        let n = rects(&f.shapes)
            .iter()
            .filter(|r| r.stroke.width == 1.0 && r.stroke.color == edge && r.rect.width() > 120.0)
            .count();
        // The glass popover's edge is its own light hairline (`menu::popover_edge`), so it is not counted there.
        let want = if bevy_ui_kit::menu::glass_surface(&t) {
            4
        } else {
            5
        };
        assert!(
            n >= want,
            "{id}: only {n} containers use the container edge"
        );
        if t.theme == Theme::HighContrast {
            assert_eq!(
                t.container_edge(),
                t.border,
                "{id}: High Contrast keeps the border"
            );
        } else {
            assert_ne!(t.container_edge(), t.border, "{id}");
        }
        // A control keeps the 3:1 border.
        let b = run(&t, (300.0, 100.0), |ui| {
            Button::new(Kind::Secondary, "Save")
                .state(State::Rest)
                .show(ui, &t, Motion::REDUCED);
        });
        assert!(
            rects(&b.shapes)
                .iter()
                .any(|r| r.stroke.color == px(t.border)),
            "{id}: control border"
        );
        for (name, g) in [
            ("app_bg", t.app_bg),
            ("panel_top", t.panel_top),
            ("card", t.card),
        ] {
            assert!(
                contrast(t.container_edge(), g) >= 1.5,
                "{id}: edge on {name}"
            );
        }
    }
}

// ---------------------------------------------------------------- 7: hover and pressed

#[test]
fn primary_rest_hover_and_pressed_differ_measurably_in_every_theme() {
    for t in all() {
        let [rest, hover, pressed] = [State::Rest, State::Hover, State::Pressed]
            .map(|s| button::look(&t, Kind::Primary, s).fill.expect("fill"));
        let id = t.theme.id();
        assert!(
            contrast(rest, hover) >= 1.12,
            "{id}: rest to hover {:.3}",
            contrast(rest, hover)
        );
        assert!(
            contrast(hover, pressed) >= 1.12,
            "{id}: hover to pressed {:.3}",
            contrast(hover, pressed)
        );
        assert!(
            contrast(rest, pressed) >= 1.3,
            "{id}: rest to pressed {:.3}",
            contrast(rest, pressed)
        );
    }
}

#[test]
fn pressed_is_never_lighter_than_hover_for_ghost_secondary_and_danger() {
    use bevy_ui_core::tokens::luminance;
    for t in all() {
        for kind in [Kind::Ghost, Kind::Secondary, Kind::Danger] {
            let hover = button::look(&t, kind, State::Hover).fill.unwrap();
            let pressed = button::look(&t, kind, State::Pressed).fill.unwrap();
            assert!(
                luminance(pressed) < luminance(hover),
                "{} {kind:?}: pressed is not darker",
                t.theme.id()
            );
            assert!(
                contrast(hover, pressed) >= 1.05,
                "{} {kind:?}: not visible",
                t.theme.id()
            );
        }
    }
}

#[test]
fn the_hover_fill_reaches_1_25_against_the_card_in_the_light_themes() {
    for t in all() {
        if t.scheme == bevy_ui_core::tokens::Scheme::Light {
            assert!(
                contrast(t.hover, t.card) >= 1.25,
                "{}: {:.3}",
                t.theme.id(),
                contrast(t.hover, t.card)
            );
        }
    }
}

#[test]
fn the_keyboard_row_of_a_menu_wears_the_selection_treatment() {
    use bevy_ui_kit::menu::{Item, Menu};
    for t in all() {
        if bevy_ui_kit::menu::glass_surface(&t) {
            continue; // the glass popover's row is a neutral glass step (`glass_controls.rs`)
        }
        let id = t.theme.id();
        let f = run(&t, (500.0, 400.0), |ui| {
            Menu::new(
                "m",
                "M",
                Pos2::ZERO,
                vec![Item::new("Copy"), Item::new("Paste")],
            )
            .show_inline(ui, &t);
        });
        let row = rects(&f.shapes)
            .into_iter()
            .find(|r| r.fill == px(t.segment) && r.rect.height() == 28.0)
            .unwrap_or_else(|| panic!("{id}: no highlighted row"));
        // The Windows skin (this harness) marks the row with a 3 x 16 px pill in the system accent, 4 px in and centred.
        // (High contrast keeps its own accent.)
        let acc = if t.theme == Theme::HighContrast {
            t.accent
        } else {
            bevy_ui_core::skin::windows_accent(t.scheme)
        };
        let acc = Color32::from_rgb(acc[0], acc[1], acc[2]);
        assert!(
            rects(&f.shapes).iter().any(|r| r.fill == acc
                && (r.rect.min.x - row.rect.min.x - 4.0).abs() < 0.5
                && (r.rect.width() - 3.0).abs() < 0.5
                && (r.rect.height() - 16.0).abs() < 0.5
                && (r.rect.center().y - row.rect.center().y).abs() < 0.5),
            "{id}: no accent pill"
        );
        // No outline: the fill and the bar are the whole mark (the outline is for focus, and for High Contrast).
        let outlined = rects(&f.shapes).iter().any(|r| {
            r.rect == row.rect && r.stroke.width > 0.0 && r.stroke.color == px(t.selection_border)
        });
        assert_eq!(
            outlined,
            t.theme == Theme::HighContrast,
            "{id}: the selection border is drawn only in High Contrast"
        );
    }
}

// ---------------------------------------------------------------- 8: focus ring on small controls

#[test]
fn the_ring_is_two_px_with_a_one_px_gap_from_28_up_and_flush_and_thin_under_20() {
    let small = button::ring_metrics(egui::vec2(16.0, 16.0));
    let icon = button::ring_metrics(egui::vec2(32.0, 32.0));
    let big = button::ring_metrics(egui::vec2(120.0, 32.0));
    assert_eq!(small, (1.5, 0.0), "under 20: 1.5 px, no gap");
    assert_eq!(icon, (2.0, 1.0), "28 and taller: 2 px with a 1 px gap");
    assert_eq!(button::ring_metrics(egui::vec2(28.0, 28.0)), (2.0, 1.0));
    assert_eq!(big, (2.0, 1.0));
    assert_eq!(
        button::ring_metrics(egui::vec2(19.9, 40.0)),
        small,
        "the shorter side decides"
    );
}

fn stroked(shapes: &[Shape], color: Color32) -> Vec<(f32, Rect)> {
    rects(shapes)
        .into_iter()
        .filter(|r| r.stroke.color == color && r.stroke.width > 0.0)
        .map(|r| (r.stroke.width, r.rect))
        .collect()
}

#[test]
fn a_focused_checkbox_and_radio_draw_one_thin_ring_at_the_measured_gap() {
    use bevy_ui_kit::toggle::{Toggle, ToggleKind};
    for t in all() {
        let id = t.theme.id();
        for kind in [ToggleKind::Checkbox, ToggleKind::Radio] {
            let f = run(&t, (300.0, 100.0), |ui| {
                Toggle::new(kind, true, "On")
                    .state(State::Focus)
                    .show(ui, &t, Motion::REDUCED);
            });
            let ring = stroked(&f.shapes, px(t.accent))
                .into_iter()
                .filter(|(w, _)| *w == 1.5)
                .collect::<Vec<_>>();
            assert_eq!(ring.len(), 1, "{id} {kind:?}: one ring, got {ring:?}");
            let (w, r) = ring[0];
            // The mark is 16 px; the ring's centre line sits gap (none) + w/2 outside it.
            let grow = 0.0 + w / 2.0;
            assert_eq!(
                r.size(),
                egui::vec2(16.0 + 2.0 * grow, 16.0 + 2.0 * grow),
                "{id} {kind:?}"
            );
            if kind == ToggleKind::Radio {
                // Nothing else is stroked in the accent inside the ring: no second and third concentric ring.
                let inside: Vec<_> = stroked(&f.shapes, px(t.accent))
                    .into_iter()
                    .filter(|(_, rr)| r.contains_rect(*rr) && *rr != r)
                    .collect();
                assert!(
                    inside.is_empty(),
                    "{id}: radio draws {inside:?} inside its ring"
                );
                let edge: Vec<_> = stroked(&f.shapes, px(t.border))
                    .into_iter()
                    .filter(|(_, rr)| r.contains_rect(*rr))
                    .collect();
                assert!(edge.is_empty(), "{id}: radio edge under its focus ring");
            }
        }
    }
}

#[test]
fn a_focused_segmented_control_has_one_ring_on_its_track() {
    use bevy_ui_kit::toggle::Segmented;
    for t in all() {
        let id = t.theme.id();
        let f = run(&t, (400.0, 100.0), |ui| {
            let mut sel = 1usize;
            Segmented::new("View", &["List", "Grid"])
                .state(State::Focus)
                .show(ui, &t, &mut sel);
        });
        let rings: Vec<_> = stroked(&f.shapes, px(t.accent))
            .into_iter()
            .filter(|(w, _)| *w == 2.0)
            .collect();
        assert_eq!(rings.len(), 1, "{id}: {rings:?}");
        let track = rects(&f.shapes)
            .into_iter()
            .find(|r| r.fill == px(t.input))
            .expect("track")
            .rect;
        assert!(
            rings[0].1.contains_rect(track),
            "{id}: the ring is around the whole track"
        );
        assert!(
            // The harness registers the Windows skin: a 2 px inner line, then the 2 px ring (no gap).
            (rings[0].1.height() - (track.height() + 2.0 * (2.0 + 1.0))).abs() < 0.01,
            "{id}: 2 px inner line, 2 px width"
        );
    }
}

/// Item 4: one ring per focused control, measured: a 2 px accent ring with a 1 px gap on controls 28 px and taller, 1.5 px with no
/// gap under 20 px, and nothing else stroked in the accent at the ring's width (no second, thick ring inside it: the field's accent
/// edge and the Primary's ring read as a double ring).
#[test]
fn a_focused_control_draws_one_ring_measured_per_size() {
    use bevy_ui_kit::field::TextField;
    use bevy_ui_kit::select::Select;
    use bevy_ui_kit::toggle::Toggle;
    for t in all() {
        let id = t.theme.id();
        let accent = px(t.accent);
        let mut cases: Vec<(String, Frame, Rect)> = Vec::new();
        for kind in Kind::ALL {
            let mut r = Rect::NOTHING;
            let f = run(&t, (500.0, 200.0), |ui| {
                r = Button::new(kind, "Save")
                    .state(State::Focus)
                    .show(ui, &t, Motion::REDUCED)
                    .rect;
            });
            cases.push((format!("{kind:?} button"), f, r));
        }
        let mut r = Rect::NOTHING;
        let f = run(&t, (500.0, 200.0), |ui| {
            r = Button::icon_only(Kind::Secondary, "+", "Add")
                .state(State::Focus)
                .show(ui, &t, Motion::REDUCED)
                .rect;
        });
        cases.push(("icon-only button".into(), f, r));
        let mut r = Rect::NOTHING;
        let f = run(&t, (500.0, 200.0), |ui| {
            let mut sel = 0;
            r = Select::new("Theme", &["Dark", "Light"])
                .state(State::Focus)
                .show(ui, &t, Motion::REDUCED, &mut sel)
                .rect;
        });
        cases.push(("select".into(), f, r));
        let mut r = Rect::NOTHING;
        let f = run(&t, (500.0, 200.0), |ui| {
            let mut text = String::new();
            let top = ui.cursor().min;
            TextField::new(&mut text, "Name")
                .state(State::Focus)
                .show(ui, &t);
            r = Rect::from_min_size(top, egui::vec2(220.0, 32.0));
        });
        cases.push(("field".into(), f, r));
        let mut r = Rect::NOTHING;
        let f = run(&t, (500.0, 200.0), |ui| {
            r = Toggle::switch(true, "On")
                .state(State::Focus)
                .show(ui, &t, Motion::REDUCED)
                .rect;
            // the response covers the label too: the mark is 30 x 18 at its left
            r = Rect::from_min_size(
                r.min + egui::vec2(0.0, (r.height() - 18.0) / 2.0),
                egui::vec2(30.0, 18.0),
            );
        });
        cases.push(("switch".into(), f, r));
        for (name, f, ctl) in cases {
            let (w, gap) = button::ring_metrics(ctl.size());
            let want = if ctl.size().min_elem() >= 28.0 {
                (2.0, 1.0)
            } else {
                (1.5, 0.0)
            };
            assert_eq!(
                (w, gap),
                want,
                "{id} {name}: ring metrics for {:?}",
                ctl.size()
            );
            if name == "field" && t.theme != Theme::HighContrast {
                // The Windows skin marks a focused field with a 2 px accent bottom edge instead of a ring.
                let acc = bevy_ui_core::skin::windows_accent(t.scheme);
                let acc = Color32::from_rgb(acc[0], acc[1], acc[2]);
                assert!(
                    rects(&f.shapes).iter().any(|r| r.fill == acc
                        && (r.rect.height() - 2.0).abs() < 0.01
                        && (r.rect.max.y - ctl.max.y).abs() < 0.5),
                    "{id} field: the 2 px accent edge"
                );
                continue;
            }
            let rings: Vec<Rect> = stroked(&f.shapes, accent)
                .into_iter()
                .filter(|(sw, _)| *sw >= 1.5)
                .map(|(_, r)| r)
                .collect();
            assert_eq!(rings.len(), 1, "{id} {name}: one ring, got {rings:?}");
            // The harness registers the Windows skin: the ring sits outside its 2 px inner line.
            let grow = if ctl.size().min_elem() >= 28.0 {
                gap - 1.0 + 2.0 + w / 2.0
            } else {
                gap + w / 2.0
            };
            let got = rings[0];
            assert!(
                (got.width() - (ctl.width() + 2.0 * grow)).abs() < 0.01
                    && (got.height() - (ctl.height() + 2.0 * grow)).abs() < 0.01,
                "{id} {name}: ring {:?} is not {:?} grown by {grow}",
                got.size(),
                ctl.size()
            );
            assert!(
                (got.min.x - (ctl.min.x - grow)).abs() < 0.01
                    && (got.min.y - (ctl.min.y - grow)).abs() < 0.01,
                "{id} {name}: ring is off centre"
            );
        }
    }
}

// ---------------------------------------------------------------- 10: menu

#[test]
fn a_menu_has_padding_separators_shortcuts_destructive_items_and_a_submenu_indicator() {
    use bevy_ui_kit::menu::{Item, ItemKind, Menu, POPUP_PAD};
    let items = || {
        vec![
            Item::new("Copy").shortcut("Ctrl+C"),
            Item::separator(),
            Item::submenu("Share", false),
            Item::submenu("Recent", true),
            Item::new("Close all tabs").destructive(),
        ]
    };
    let v = items();
    assert_eq!(v[0].kind(), ItemKind::Action);
    assert_eq!(v[1].kind(), ItemKind::Separator);
    assert_eq!(v[2].kind(), ItemKind::Submenu { open: false });
    assert_eq!(v[3].kind(), ItemKind::Submenu { open: true });
    assert_eq!(Item::new("x").checked(true).kind(), ItemKind::Check(true));
    // Navigation skips the separator.
    let mut nav = bevy_ui_kit::menu::Nav::open(&v);
    nav.down(&v);
    assert_eq!(nav.active, Some(2));
    for t in all() {
        if bevy_ui_kit::menu::glass_surface(&t) {
            continue; // the glass popover is judged in `glass_controls.rs`
        }
        let id = t.theme.id();
        let f = run(&t, (500.0, 500.0), |ui| {
            Menu::new("m", "M", Pos2::ZERO, items()).show_inline(ui, &t);
        });
        // Padding: the highlighted row is POPUP_PAD in from the popup's border on every side that touches it.
        let frame = rects(&f.shapes)
            .into_iter()
            .find(|r| r.fill == px(t.panel_top) && r.stroke.width == 1.0)
            .expect("popup")
            .rect;
        let row = rects(&f.shapes)
            .into_iter()
            .find(|r| r.fill == px(t.segment) && r.rect.height() == 28.0)
            .expect("row")
            .rect;
        assert!(
            row.min.y - frame.min.y >= POPUP_PAD + 1.0 - 0.01,
            "{id}: highlight touches the top border"
        );
        assert!(
            row.min.x - frame.min.x >= POPUP_PAD,
            "{id}: highlight touches the left border"
        );
        assert!(
            frame.max.x - row.max.x >= POPUP_PAD,
            "{id}: highlight touches the right border"
        );
        // Separator: a hairline between the groups.
        assert!(
            flat(&f.shapes).into_iter().any(|s| matches!(s, Shape::LineSegment { stroke, points } if stroke.color == px(t.line) && points[0].y == points[1].y && points[1].x - points[0].x > 60.0)),
            "{id}: no separator rule"
        );
        // Shortcut: right aligned, dim.
        let (pos, galley) = flat(&f.shapes)
            .into_iter()
            .find_map(|s| match s {
                Shape::Text(ts) if ts.galley.text() == "Ctrl+C" => {
                    Some((ts.pos, ts.galley.clone()))
                }
                _ => None,
            })
            .expect("shortcut text");
        assert_eq!(
            font_text_color(&f.shapes, "Ctrl+C"),
            Some(px(t.text_dim)),
            "{id}: dim"
        );
        assert!(
            (frame.max.x - (pos.x + galley.size().x)) < 20.0
                && (frame.max.x - (pos.x + galley.size().x)) > 4.0,
            "{id}: right aligned"
        );
        // Destructive: danger text.
        assert_eq!(
            font_text_color(&f.shapes, "Close all tabs"),
            Some(px(t.blocked)),
            "{id}"
        );
        assert!(
            contrast(t.blocked, t.panel_top) >= 4.5 && contrast(t.blocked, t.segment) >= 4.5,
            "{id}: danger text reads"
        );
        // Submenu indicator + role + expanded state.
        let share = node_named(&f.tree, accesskit::Role::MenuItem, "Share").expect("Share item");
        let recent = node_named(&f.tree, accesskit::Role::MenuItem, "Recent").expect("Recent item");
        assert_eq!(share.expanded, Some(false), "{id}");
        assert_eq!(recent.expanded, Some(true), "{id}");
        // The chevrons are glyphs of the icon font (caret right when closed, caret left when open).
        assert!(
            font_text_color(&f.shapes, "\u{e13a}").is_some(),
            "{id}: chevron for the closed submenu"
        );
        assert!(
            font_text_color(&f.shapes, "\u{e138}").is_some(),
            "{id}: open submenu chevron"
        );
        assert!(
            node_named(&f.tree, accesskit::Role::MenuItem, "Copy")
                .expect("Copy")
                .expanded
                .is_none()
        );
    }
}
