//! The one popup path (`bevy_ui_kit::popover`): a popover opened from a button at the left, middle and right edge of a 1280 px and a
//! 390 px window, at ui scale 1.0 and 1.6, in every look. It lies inside the window, lines up with its anchor, has a surface, stays open
//! for 30 frames, closes on an outside press and on Escape, and does not close on the press that opened it.

use bevy_ui_kit::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2};
use bevy_ui_kit::menu::{Item, Menu, Outcome};
use bevy_ui_kit::popover::{self, Align, Close, Popover, Record};
use bevy_ui_kit::select::Select;
use bevy_ui_kit::{button::Motion, motion, theme};
use bevy_ui_core::skin::Skin;
use bevy_ui_core::tokens::{Theme, Tokens};

const WIDTHS: [f32; 2] = [1280.0, 390.0];
const SCALES: [f32; 2] = [1.0, 1.6];

fn looks() -> Vec<(&'static str, Skin, Tokens)> {
    vec![
        (
            "glass",
            Skin::MacOs,
            Tokens::macos_glass(Theme::LiquidGlassDark, false),
        ),
        (
            "macos",
            Skin::MacOs,
            Tokens::for_look(Theme::Dark, false, Skin::MacOs),
        ),
        (
            "gnome",
            Skin::Gnome,
            Tokens::for_look(Theme::Light, false, Skin::Gnome),
        ),
        (
            "windows",
            Skin::Windows,
            Tokens::for_look(Theme::Dark, false, Skin::Windows),
        ),
        (
            "kde",
            Skin::Kde,
            Tokens::for_look(Theme::Light, false, Skin::Kde),
        ),
    ]
}

struct Rig {
    ctx: egui::Context,
    t: Tokens,
    win: Vec2,
    time: f64,
}

impl Rig {
    fn new(t: &Tokens, skin: Skin, width: f32, scale: f32) -> Self {
        let ctx = egui::Context::default();
        theme::install_look_fonts(&ctx, skin, t.macos_glass || t.gnome_flat);
        theme::apply(&ctx, t, &skin.metrics(), 1.0, true);
        ctx.set_zoom_factor(scale);
        motion::set_capture(&ctx, true);
        Self {
            ctx,
            t: t.clone(),
            win: Vec2::new(width, 700.0),
            time: 1.0,
        }
    }

    fn run(&mut self, events: Vec<Event>, mut f: impl FnMut(&egui::Context, &Tokens)) {
        self.time += 0.016;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.win)),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        let t = self.t.clone();
        let _ = self.ctx.run(raw, |ctx| f(ctx, &t));
    }
}

fn press(pos: Pos2, down: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: down,
        modifiers: Modifiers::NONE,
    }
}

/// The three places a button sits: against the left edge, the middle and the right edge of the window.
fn anchors(content: Rect) -> [(&'static str, Rect, Align); 3] {
    let size = Vec2::new(36.0, 32.0);
    let y = content.top() + 10.0;
    [
        (
            "left",
            Rect::from_min_size(Pos2::new(content.left() + 8.0, y), size),
            Align::Left,
        ),
        (
            "middle",
            Rect::from_min_size(Pos2::new(content.center().x - 18.0, y), size),
            Align::Left,
        ),
        (
            "right",
            Rect::from_min_size(Pos2::new(content.right() - 8.0 - size.x, y), size),
            Align::Right,
        ),
    ]
}

fn content_rect(rig: &mut Rig) -> Rect {
    let mut r = Rect::NOTHING;
    // The zoom factor takes effect on the second pass.
    for _ in 0..2 {
        rig.run(vec![], |ctx, _| r = ctx.content_rect());
    }
    r
}

fn surface_ok(t: &Tokens, rec: &Record) -> bool {
    let need = if t.macos_glass { 0.6 } else { 0.9 };
    f32::from(rec.fill_alpha) / 255.0 >= need && (rec.stroke > 0.0 || rec.shadow_blur > 0)
}

fn rows(ui: &mut egui::Ui) {
    for l in ["Restart", "Add pane", "Split right", "Close pane"] {
        ui.label(l);
    }
}

/// Draw the popover, one frame; returns how it closed, if it did.
fn draw(ctx: &egui::Context, t: &Tokens, anchor: Rect, align: Align, min_w: f32) -> Option<Close> {
    Popover::new("t", anchor)
        .align(align)
        .min_width(min_w)
        .show(ctx, t, rows)
        .0
        .closed
}

#[test]
fn a_popover_is_inside_aligned_wide_enough_and_has_a_surface_at_every_edge_scale_and_look() {
    for (look, skin, t) in looks() {
        for width in WIDTHS {
            for scale in SCALES {
                let mut rig = Rig::new(&t, skin, width, scale);
                let content = content_rect(&mut rig);
                for (place, anchor, align) in anchors(content) {
                    let tag = format!("{look} {width} x{scale} {place}");
                    let mut closed = None;
                    for _ in 0..4 {
                        rig.run(vec![], |ctx, t| closed = draw(ctx, t, anchor, align, 0.0));
                    }
                    assert_eq!(closed, None, "{tag}: still open");
                    let mut rec = None;
                    rig.run(vec![], |ctx, t| {
                        draw(ctx, t, anchor, align, 0.0);
                        rec = popover::open_popups(ctx).pop();
                    });
                    let rec = rec.unwrap_or_else(|| panic!("{tag}: no record"));
                    assert!(
                        content.contains_rect(rec.rect),
                        "{tag}: {:?} outside {content:?}",
                        rec.rect
                    );
                    let left = (rec.rect.left() - anchor.left()).abs() <= 2.0;
                    let right = (rec.rect.right() - anchor.right()).abs() <= 2.0;
                    // A popup wider than the room (390 px, scale 1.6) is moved in, and then neither edge need line up.
                    let squeezed = rec.rect.left() <= content.left() + popover::EDGE + 0.5
                        || rec.rect.right() >= content.right() - popover::EDGE - 0.5;
                    assert!(left || right || squeezed, "{tag}: not aligned {rec:?}");
                    assert!(rec.rect.width() >= anchor.width(), "{tag}: narrower");
                    assert!(surface_ok(&t, &rec), "{tag}: no surface {rec:?}");
                    assert!(
                        rec.rect.min.y >= anchor.max.y || rec.rect.max.y <= anchor.min.y,
                        "{tag}: covers its anchor"
                    );
                }
            }
        }
    }
}

#[test]
fn a_popover_stays_open_for_30_frames_with_no_input() {
    for (look, skin, t) in looks() {
        let mut rig = Rig::new(&t, skin, 1280.0, 1.0);
        let content = content_rect(&mut rig);
        let (_, anchor, align) = anchors(content)[2];
        for frame in 0..34 {
            let mut closed = None;
            rig.run(vec![], |ctx, t| closed = draw(ctx, t, anchor, align, 0.0));
            assert_eq!(closed, None, "{look}: closed itself at frame {frame}");
        }
    }
}

#[test]
fn the_press_that_opens_it_does_not_close_it() {
    for (look, skin, t) in looks() {
        let mut rig = Rig::new(&t, skin, 1280.0, 1.0);
        let content = content_rect(&mut rig);
        let (_, anchor, align) = anchors(content)[2];
        let over = anchor.center();
        // The worst opener opens on the press: the popup's first frame sees the press, and the release after it.
        let mut open = false;
        let mut closed = None;
        for (i, ev) in [
            vec![Event::PointerMoved(over)],
            vec![press(over, true)],
            vec![press(over, false)],
            vec![],
            vec![],
            vec![],
        ]
        .into_iter()
        .enumerate()
        {
            if i == 1 {
                open = true;
            }
            rig.run(ev, |ctx, t| {
                if open {
                    closed = draw(ctx, t, anchor, align, 0.0);
                }
            });
            assert_eq!(
                closed, None,
                "{look}: closed on the opening press, frame {i}"
            );
        }
    }
}

#[test]
fn an_outside_press_closes_it_and_a_press_inside_does_not() {
    for (look, skin, t) in looks() {
        let mut rig = Rig::new(&t, skin, 1280.0, 1.0);
        let content = content_rect(&mut rig);
        let (_, anchor, align) = anchors(content)[1];
        let mut rect = Rect::NOTHING;
        for _ in 0..4 {
            rig.run(vec![], |ctx, t| {
                Popover::new("t", anchor).align(align).show(ctx, t, rows);
                rect = popover::open_popups(ctx)[0].rect;
            });
        }
        // Inside the popup.
        let inside = rect.center();
        let mut closed = None;
        for ev in [
            vec![Event::PointerMoved(inside)],
            vec![press(inside, true)],
            vec![press(inside, false)],
        ] {
            rig.run(ev, |ctx, t| closed = draw(ctx, t, anchor, align, 0.0));
        }
        assert_eq!(closed, None, "{look}: a press inside closed it");
        // Outside it.
        let outside = Pos2::new(content.left() + 40.0, content.bottom() - 40.0);
        let mut closed = None;
        for ev in [
            vec![Event::PointerMoved(outside)],
            vec![press(outside, true)],
        ] {
            rig.run(ev, |ctx, t| closed = draw(ctx, t, anchor, align, 0.0));
        }
        assert_eq!(closed, Some(Close::Outside), "{look}");
    }
}

#[test]
fn escape_closes_it() {
    for (look, skin, t) in looks() {
        let mut rig = Rig::new(&t, skin, 1280.0, 1.0);
        let content = content_rect(&mut rig);
        let (_, anchor, align) = anchors(content)[0];
        for _ in 0..3 {
            rig.run(vec![], |ctx, t| {
                draw(ctx, t, anchor, align, 0.0);
            });
        }
        let esc = Event::Key {
            key: Key::Escape,
            physical_key: Some(Key::Escape),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let mut closed = None;
        rig.run(vec![esc], |ctx, t| {
            closed = draw(ctx, t, anchor, align, 0.0)
        });
        assert_eq!(closed, Some(Close::Escape), "{look}");
    }
}

#[test]
fn a_popover_flips_above_when_the_anchor_is_at_the_bottom() {
    let (_, skin, t) = looks().remove(2);
    let mut rig = Rig::new(&t, skin, 1280.0, 1.0);
    let content = content_rect(&mut rig);
    let anchor = Rect::from_min_size(
        Pos2::new(300.0, content.bottom() - 40.0),
        Vec2::new(80.0, 32.0),
    );
    let mut rec = None;
    for _ in 0..4 {
        rig.run(vec![], |ctx, t| {
            draw(ctx, t, anchor, Align::Left, 0.0);
            rec = popover::open_popups(ctx).pop();
        });
    }
    let rec = rec.unwrap();
    assert_eq!(rec.side, "above");
    assert!(rec.rect.max.y <= anchor.min.y && content.contains_rect(rec.rect));
}

#[test]
fn a_menu_anchored_to_a_button_stays_inside_open_and_closes_on_escape() {
    for (look, skin, t) in looks() {
        for width in WIDTHS {
            let mut rig = Rig::new(&t, skin, width, 1.0);
            let content = content_rect(&mut rig);
            let (_, anchor, align) = anchors(content)[2];
            let items = || {
                vec![
                    Item::new("Restart"),
                    Item::new("Add pane"),
                    Item::new("Close pane"),
                ]
            };
            let mut out = Outcome::Open;
            let mut rec = None;
            for _ in 0..32 {
                rig.run(vec![], |ctx, t| {
                    out = Menu::new("m", "Pane actions", anchor.left_bottom(), items())
                        .anchor(anchor, align)
                        .show(ctx, t, 1.0);
                    rec = popover::open_popups(ctx).pop();
                });
                assert_eq!(out, Outcome::Open, "{look} {width}");
            }
            let rec = rec.unwrap();
            assert!(
                content.contains_rect(rec.rect),
                "{look} {width}: {:?}",
                rec.rect
            );
            assert!(
                (rec.rect.right() - anchor.right()).abs() <= 2.0,
                "{look} {width}: not right aligned"
            );
            assert!(surface_ok(&t, &rec), "{look} {width}: {rec:?}");
            assert!(
                rec.rect.width() >= 100.0,
                "{look} {width}: collapsed {rec:?}"
            );
            let esc = Event::Key {
                key: Key::Escape,
                physical_key: Some(Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            rig.run(vec![esc], |ctx, t| {
                out = Menu::new("m", "Pane actions", anchor.left_bottom(), items())
                    .anchor(anchor, align)
                    .show(ctx, t, 1.0);
            });
            assert_eq!(out, Outcome::Closed, "{look} {width}: escape");
        }
    }
}

struct SelectState {
    sel: usize,
    box_rect: Rect,
    rec: Option<Record>,
}

impl Default for SelectState {
    fn default() -> Self {
        Self {
            sel: 0,
            box_rect: Rect::NOTHING,
            rec: None,
        }
    }
}

fn select_frame(rig: &mut Rig, st: &mut SelectState, ev: Vec<Event>) {
    rig.run(ev, |ctx, t| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    let r = Select::new("Sort agents", &["Recent", "Name", "State"])
                        .width(120.0)
                        .show(ui, t, Motion::REDUCED, &mut st.sel);
                    st.box_rect = r.rect;
                });
            });
        st.rec = popover::open_popups(ctx).pop();
    });
}

#[test]
fn a_select_list_opens_under_its_box_as_wide_as_it_and_stays_open() {
    for (look, skin, t) in looks() {
        for width in WIDTHS {
            let mut rig = Rig::new(&t, skin, width, 1.0);
            let content = content_rect(&mut rig);
            let mut st = SelectState::default();
            select_frame(&mut rig, &mut st, vec![]);
            select_frame(&mut rig, &mut st, vec![]);
            let c = st.box_rect.center();
            select_frame(&mut rig, &mut st, vec![Event::PointerMoved(c)]);
            select_frame(&mut rig, &mut st, vec![press(c, true)]);
            select_frame(&mut rig, &mut st, vec![press(c, false)]);
            for i in 0..32 {
                select_frame(&mut rig, &mut st, vec![]);
                assert!(
                    st.rec.is_some(),
                    "{look} {width}: closed itself at frame {i}"
                );
            }
            let got = st.rec.clone().unwrap();
            let b = st.box_rect;
            assert!(
                content.contains_rect(got.rect),
                "{look} {width}: {:?}",
                got.rect
            );
            assert!(
                (got.rect.left() - b.left()).abs() <= 2.0,
                "{look} {width}: left edge {:?} box {:?}",
                got.rect,
                b
            );
            assert!(
                got.rect.width() >= b.width() - 0.5,
                "{look} {width}: narrower"
            );
            assert!(got.rect.min.y >= b.max.y - 0.5, "{look} {width}: not below");
            assert!(surface_ok(&t, &got), "{look} {width}: {got:?}");
            // An outside press closes it.
            let outside = Pos2::new(content.right() - 20.0, content.bottom() - 20.0);
            select_frame(&mut rig, &mut st, vec![Event::PointerMoved(outside)]);
            select_frame(&mut rig, &mut st, vec![press(outside, true)]);
            select_frame(&mut rig, &mut st, vec![press(outside, false)]);
            select_frame(&mut rig, &mut st, vec![]);
            assert!(
                st.rec.is_none(),
                "{look} {width}: still open after an outside press"
            );
        }
    }
}

#[test]
fn a_popover_taller_than_the_window_scrolls_inside_the_room_and_never_covers_its_anchor() {
    for (look, skin, t) in looks() {
        let mut rig = Rig::new(&t, skin, 390.0, 1.0);
        let content = content_rect(&mut rig);
        let anchor = Rect::from_min_size(
            Pos2::new(content.left() + 8.0, content.top() + 10.0),
            Vec2::new(60.0, 30.0),
        );
        let mut rec = None;
        for _ in 0..6 {
            rig.run(vec![], |ctx, t| {
                Popover::new("tall", anchor).show(ctx, t, |ui| {
                    for i in 0..60 {
                        ui.label(format!("Row {i}"));
                    }
                });
                rec = popover::open_popups(ctx).pop();
            });
        }
        let rec = rec.unwrap();
        assert!(content.contains_rect(rec.rect), "{look}: {:?}", rec.rect);
        assert!(
            rec.rect.min.y >= anchor.max.y || rec.rect.max.y <= anchor.min.y,
            "{look}: covers its anchor {:?}",
            rec.rect
        );
    }
}

/// A press outside a Select list or a Menu closes it within two frames, even when the list was opened only a frame before.
#[test]
fn an_outside_press_closes_a_select_and_a_menu_a_frame_after_they_open() {
    for (look, skin, t) in looks() {
        // Select: open it, one frame, then press outside.
        let mut rig = Rig::new(&t, skin, 1280.0, 1.0);
        let content = content_rect(&mut rig);
        let mut st = SelectState::default();
        select_frame(&mut rig, &mut st, vec![]);
        select_frame(&mut rig, &mut st, vec![]);
        let c = st.box_rect.center();
        select_frame(&mut rig, &mut st, vec![Event::PointerMoved(c)]);
        select_frame(&mut rig, &mut st, vec![press(c, true)]);
        select_frame(&mut rig, &mut st, vec![press(c, false)]);
        select_frame(&mut rig, &mut st, vec![]);
        assert!(st.rec.is_some(), "{look}: select did not open");
        let outside = Pos2::new(content.right() - 20.0, content.bottom() - 20.0);
        select_frame(&mut rig, &mut st, vec![Event::PointerMoved(outside)]);
        select_frame(&mut rig, &mut st, vec![press(outside, true)]);
        select_frame(&mut rig, &mut st, vec![]);
        assert!(
            st.rec.is_none(),
            "{look}: select open 2 frames after an outside press"
        );

        // Menu: shown, one frame, then press outside.
        let mut rig = Rig::new(&t, skin, 1280.0, 1.0);
        let content = content_rect(&mut rig);
        let (_, anchor, align) = anchors(content)[1];
        let items = || vec![Item::new("Restart"), Item::new("Add pane")];
        let mut out = Outcome::Open;
        let mut frame = |rig: &mut Rig, ev: Vec<Event>| {
            rig.run(ev, |ctx, t| {
                out = Menu::new("m", "Pane actions", anchor.left_bottom(), items())
                    .anchor(anchor, align)
                    .show(ctx, t, 1.0);
            });
            out
        };
        frame(&mut rig, vec![]);
        frame(&mut rig, vec![]);
        let outside = Pos2::new(content.left() + 40.0, content.bottom() - 40.0);
        frame(&mut rig, vec![Event::PointerMoved(outside)]);
        // The caller stops showing a menu once it reports `Closed`; this test keeps calling, so the frame after reopens it.
        let on_press = frame(&mut rig, vec![press(outside, true)]);
        let after = frame(&mut rig, vec![]);
        assert!(
            on_press == Outcome::Closed || after == Outcome::Closed,
            "{look}: menu still open 2 frames after an outside press ({on_press:?}, {after:?})"
        );
    }
}

/// A popover first shown on the frame of a press that is NOT on its anchor (a menu opened by a chord or a click that moved) stays
/// open for that press: the opening press is not an outside press.
#[test]
fn a_popover_opened_by_a_press_away_from_its_anchor_stays_open() {
    for (look, skin, t) in looks() {
        let mut rig = Rig::new(&t, skin, 1280.0, 1.0);
        let content = content_rect(&mut rig);
        let (_, anchor, align) = anchors(content)[2];
        let away = Pos2::new(content.left() + 120.0, content.bottom() - 80.0);
        let mut closed = None;
        // The popover is first shown on the frame the press lands, and the button is still down on the frame after.
        for (i, ev) in [
            vec![Event::PointerMoved(away)],
            vec![press(away, true)],
            vec![],
            vec![press(away, false)],
            vec![],
        ]
        .into_iter()
        .enumerate()
        {
            rig.run(ev, |ctx, t| {
                if i >= 1 {
                    closed = draw(ctx, t, anchor, align, 0.0);
                }
            });
            assert_eq!(
                closed, None,
                "{look}: closed on a press away from the anchor"
            );
        }
    }
}
