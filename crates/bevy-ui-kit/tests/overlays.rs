//! Overlays driven through headless egui frames, reading the AccessKit tree the frames publish: roles, names, the modal flag,
//! the live region, focus trap and restore, nested overlays, menu keys, and toast timing on a fake clock.

use std::collections::HashMap;

use bevy_ui_core::tokens::{Theme, Tokens};
use bevy_ui_kit::dialog::{self, Action, Dialog};
use bevy_ui_kit::egui::{self, Event, Id, Key, Modifiers, Pos2, Rect, accesskit};
use bevy_ui_kit::menu::{self, Item, Menu};
use bevy_ui_kit::sheet::{self, Sheet};
use bevy_ui_kit::toast::{Spec, Toasts};

/// A headless egui context with AccessKit on and a fake clock.
struct Rig {
    ctx: egui::Context,
    now: f64,
    tokens: Tokens,
    tree: HashMap<accesskit::NodeId, accesskit::Node>,
    focus: Option<accesskit::NodeId>,
}

impl Rig {
    fn new() -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        Self {
            ctx,
            now: 0.0,
            tokens: Tokens::for_theme(Theme::all()[0], false),
            tree: HashMap::new(),
            focus: None,
        }
    }

    /// One frame at the fake time `now + dt`, with `events`; draws the page's one opener button, then `ui`.
    fn frame(
        &mut self,
        dt: f64,
        events: Vec<Event>,
        mut ui: impl FnMut(&egui::Context, &Tokens, f64),
    ) {
        self.now += dt;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0))),
            time: Some(self.now),
            events,
            ..Default::default()
        };
        let (tokens, now) = (self.tokens.clone(), self.now);
        let out = self.ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.interact(
                    Rect::from_min_size(Pos2::new(10.0, 10.0), egui::vec2(80.0, 30.0)),
                    opener(),
                    egui::Sense::click(),
                );
            });
            ui(ctx, &tokens, now);
        });
        if let Some(u) = out.platform_output.accesskit_update {
            self.tree = u.nodes.into_iter().collect();
            self.focus = Some(u.focus);
        }
    }

    /// Quiet frames, so a key press is never in the frame right after another (the focus lock renews each frame).
    fn settle(&mut self, n: usize, mut ui: impl FnMut(&egui::Context, &Tokens, f64)) {
        for _ in 0..n {
            self.frame(0.016, vec![], &mut ui);
        }
    }

    fn press(&mut self, key: Key, shift: bool, ui: impl FnMut(&egui::Context, &Tokens, f64)) {
        let modifiers = if shift {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        };
        self.frame(
            0.016,
            vec![Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ui,
        );
    }

    fn focused(&self) -> Option<Id> {
        self.ctx.memory(|m| m.focused())
    }

    fn nodes(&self, role: accesskit::Role) -> Vec<&accesskit::Node> {
        let mut v: Vec<_> = self.tree.values().filter(|n| n.role() == role).collect();
        v.sort_by_key(|n| n.label().map(str::to_owned));
        v
    }

    fn named(
        &self,
        role: accesskit::Role,
        label: &str,
    ) -> Option<(&accesskit::NodeId, &accesskit::Node)> {
        self.tree
            .iter()
            .find(|(_, n)| n.role() == role && n.label() == Some(label))
    }
}

fn opener() -> Id {
    Id::new("opener")
}

// ---- dialog ----

fn confirm(out: &mut dialog::Outcome) -> impl FnMut(&egui::Context, &Tokens, f64) + '_ {
    move |ctx, t, _| {
        *out = Dialog::new("c", "Approve a high-risk request?")
            .body("Sam wants to run: rm -rf build")
            .action(Action::new("Approve once").primary())
            .action(Action::new("Cancel"))
            .default_action(1)
            .show(ctx, t);
    }
}

fn dlg_id() -> Id {
    Id::new(("bevy_ui_kit::dialog", "c"))
}

#[test]
fn dialog_publishes_a_modal_dialog_with_a_name_and_named_buttons() {
    let mut r = Rig::new();
    let mut out = dialog::Outcome::Open;
    r.settle(3, confirm(&mut out));
    let d = r
        .named(accesskit::Role::Dialog, "Approve a high-risk request?")
        .expect("a dialog node named by its title")
        .1;
    assert!(d.is_modal(), "the dialog node is flagged modal");
    assert_eq!(d.description(), Some("Sam wants to run: rm -rf build"));
    let buttons: Vec<_> = r
        .nodes(accesskit::Role::Button)
        .iter()
        .filter_map(|n| n.label().map(str::to_owned))
        .collect();
    assert_eq!(buttons, ["Approve once", "Cancel"]);
    assert_eq!(out, dialog::Outcome::Open);
}

#[test]
fn dialog_starts_focus_on_the_default_action_and_publishes_it_as_the_accesskit_focus() {
    let mut r = Rig::new();
    let mut out = dialog::Outcome::Open;
    r.settle(3, confirm(&mut out));
    assert_eq!(
        r.focused(),
        Some(dialog::action_id(dlg_id(), 1)),
        "starts on Cancel, the safe answer"
    );
    assert_eq!(
        r.focus,
        Some(accesskit::NodeId(dialog::action_id(dlg_id(), 1).value()))
    );
}

#[test]
fn tab_and_shift_tab_wrap_inside_the_dialog() {
    let mut r = Rig::new();
    let mut out = dialog::Outcome::Open;
    r.settle(3, confirm(&mut out));
    let (approve, cancel) = (
        dialog::action_id(dlg_id(), 0),
        dialog::action_id(dlg_id(), 1),
    );
    assert_eq!(r.focused(), Some(cancel));
    r.press(Key::Tab, false, confirm(&mut out));
    r.settle(2, confirm(&mut out));
    assert_eq!(
        r.focused(),
        Some(approve),
        "Tab from the last control goes to the first"
    );
    r.press(Key::Tab, true, confirm(&mut out));
    r.settle(2, confirm(&mut out));
    assert_eq!(
        r.focused(),
        Some(cancel),
        "Shift+Tab from the first goes to the last"
    );
    r.press(Key::Tab, true, confirm(&mut out));
    r.settle(2, confirm(&mut out));
    assert_eq!(
        r.focused(),
        Some(approve),
        "and inside the ring it steps one back"
    );
    for _ in 0..6 {
        r.press(Key::Tab, false, confirm(&mut out));
        r.settle(2, confirm(&mut out));
        assert!([approve, cancel].contains(&r.focused().expect("focus never leaves the dialog")));
    }
}

#[test]
fn tab_brings_focus_in_when_it_is_on_the_page_behind() {
    let mut r = Rig::new();
    let mut out = dialog::Outcome::Open;
    r.settle(3, confirm(&mut out));
    r.ctx.memory_mut(|m| m.request_focus(opener()));
    r.press(Key::Tab, false, confirm(&mut out));
    r.settle(2, confirm(&mut out));
    assert_eq!(r.focused(), Some(dialog::action_id(dlg_id(), 0)));
}

#[test]
fn escape_dismisses_and_focus_goes_back_to_the_opener() {
    let mut r = Rig::new();
    r.settle(2, |_, _, _| {});
    r.ctx.memory_mut(|m| m.request_focus(opener()));
    r.settle(2, |_, _, _| {});
    assert_eq!(r.focused(), Some(opener()));
    let mut out = dialog::Outcome::Open;
    r.settle(3, confirm(&mut out));
    assert_ne!(r.focused(), Some(opener()));
    r.press(Key::Escape, false, confirm(&mut out));
    assert_eq!(out, dialog::Outcome::Dismissed);
    r.settle(2, |_, _, _| {});
    assert_eq!(
        r.focused(),
        Some(opener()),
        "focus is back on the control that opened it"
    );
}

#[test]
fn a_disabled_opener_hands_focus_to_the_fallback() {
    let mut r = Rig::new();
    let row = Id::new("row");
    let page = |ctx: &egui::Context, open: bool, out: &mut dialog::Outcome, t: &Tokens| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.interact(
                Rect::from_min_size(Pos2::new(10.0, 60.0), egui::vec2(80.0, 30.0)),
                row,
                egui::Sense::click(),
            );
            ui.add_enabled_ui(false, |ui| {
                ui.interact(
                    Rect::from_min_size(Pos2::new(10.0, 100.0), egui::vec2(80.0, 30.0)),
                    Id::new("approve-btn"),
                    egui::Sense::click(),
                )
            });
        });
        if open {
            *out = Dialog::new("c", "T")
                .action(Action::new("Cancel"))
                .opener(Id::new("approve-btn"))
                .fallback(row)
                .show(ctx, t);
        }
    };
    let mut out = dialog::Outcome::Open;
    r.settle(3, |c, t, _| page(c, true, &mut out, t));
    r.press(Key::Escape, false, |c, t, _| page(c, true, &mut out, t));
    assert_eq!(out, dialog::Outcome::Dismissed);
    r.settle(2, |c, t, _| page(c, false, &mut out, t));
    assert_eq!(
        r.focused(),
        Some(row),
        "the disabled Approve cannot take focus, so the row does"
    );
}

#[test]
fn enter_runs_the_focused_button_and_does_nothing_when_focus_is_not_a_button() {
    let mut r = Rig::new();
    let mut out = dialog::Outcome::Open;
    r.settle(3, confirm(&mut out));
    // Focus is on a non-button: Enter must not run the default action.
    r.ctx.memory_mut(|m| m.request_focus(Id::new("body-text")));
    r.settle(1, confirm(&mut out));
    r.press(Key::Enter, false, confirm(&mut out));
    assert_eq!(
        out,
        dialog::Outcome::Open,
        "Enter with focus off the buttons runs nothing"
    );
    // Focus on Approve: Enter runs Approve, not the default (Cancel).
    r.ctx
        .memory_mut(|m| m.request_focus(dialog::action_id(dlg_id(), 0)));
    r.settle(2, confirm(&mut out));
    r.press(Key::Enter, false, confirm(&mut out));
    assert_eq!(out, dialog::Outcome::Action(0));
}

#[test]
fn enter_on_the_default_button_runs_the_default_action() {
    let mut r = Rig::new();
    let mut out = dialog::Outcome::Open;
    r.settle(3, confirm(&mut out));
    r.press(Key::Enter, false, confirm(&mut out));
    assert_eq!(out, dialog::Outcome::Action(1));
}

#[test]
fn a_press_outside_the_dialog_dismisses_it_and_a_press_inside_does_not() {
    let mut r = Rig::new();
    let mut out = dialog::Outcome::Open;
    r.settle(3, confirm(&mut out));
    let press = |p: Pos2| {
        vec![
            Event::PointerMoved(p),
            Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ]
    };
    r.frame(0.016, press(Pos2::new(400.0, 300.0)), confirm(&mut out));
    assert_eq!(
        out,
        dialog::Outcome::Open,
        "the centre of the screen is the dialog"
    );
    r.settle(2, confirm(&mut out));
    r.frame(
        0.016,
        vec![Event::PointerButton {
            pos: Pos2::new(400.0, 300.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
        confirm(&mut out),
    );
    r.frame(0.016, press(Pos2::new(5.0, 590.0)), confirm(&mut out));
    assert_eq!(out, dialog::Outcome::Dismissed);
}

fn stacked<'a>(
    a: &'a mut dialog::Outcome,
    b: &'a mut Option<dialog::Outcome>,
) -> impl FnMut(&egui::Context, &Tokens, f64) + 'a {
    move |ctx, t, _| {
        *a = Dialog::new("a", "First")
            .action(Action::new("A1"))
            .action(Action::new("A2"))
            .show(ctx, t);
        if b.is_some() {
            *b = Some(
                Dialog::new("b", "Second")
                    .action(Action::new("B1"))
                    .action(Action::new("B2"))
                    .show(ctx, t),
            );
        }
    }
}

#[test]
fn nested_dialogs_trap_in_the_top_one_and_escape_closes_them_in_order() {
    let mut r = Rig::new();
    let (mut a, mut b) = (dialog::Outcome::Open, None);
    let ida = |i| dialog::action_id(Id::new(("bevy_ui_kit::dialog", "a")), i);
    let idb = |i| dialog::action_id(Id::new(("bevy_ui_kit::dialog", "b")), i);
    r.settle(3, stacked(&mut a, &mut b));
    assert_eq!(r.focused(), Some(ida(0)));
    b = Some(dialog::Outcome::Open);
    r.settle(3, stacked(&mut a, &mut b));
    assert_eq!(r.focused(), Some(idb(0)), "the second dialog takes focus");
    // Tab stays in B, wrapping.
    for _ in 0..3 {
        r.press(Key::Tab, false, stacked(&mut a, &mut b));
        r.settle(2, stacked(&mut a, &mut b));
        assert!(
            [idb(0), idb(1)].contains(&r.focused().expect("focus")),
            "Tab never reaches the dialog underneath"
        );
    }
    r.ctx.memory_mut(|m| m.request_focus(idb(1)));
    r.settle(2, stacked(&mut a, &mut b));
    r.press(Key::Escape, false, stacked(&mut a, &mut b));
    assert_eq!(b, Some(dialog::Outcome::Dismissed));
    assert_eq!(
        a,
        dialog::Outcome::Open,
        "Escape closed the top dialog only"
    );
    b = None;
    r.settle(3, stacked(&mut a, &mut b));
    assert_eq!(
        r.focused(),
        Some(ida(0)),
        "focus went back into the first dialog (its first control, where it opened B from)"
    );
    r.press(Key::Escape, false, stacked(&mut a, &mut b));
    assert_eq!(a, dialog::Outcome::Dismissed);
}

// ---- sheet ----

fn sheet_ui(
    reduced: bool,
    out: &mut sheet::Outcome,
) -> impl FnMut(&egui::Context, &Tokens, f64) + '_ {
    move |ctx, t, _| {
        *out = Sheet::new("s", "Approvals")
            .reduced_motion(reduced)
            .show(ctx, t, |ui, ring| {
                let r = ui.interact(
                    Rect::from_min_size(Pos2::new(500.0, 100.0), egui::vec2(80.0, 30.0)),
                    Id::new("sheet-extra"),
                    egui::Sense::click(),
                );
                ring.add(&r);
            });
    }
}

fn sheet_x(r: &Rig) -> f32 {
    r.ctx
        .memory(|m| m.area_rect(Id::new(("bevy_ui_kit::sheet", "s")).with("area")))
        .expect("sheet area")
        .min
        .x
}

#[test]
fn sheet_slides_in_normally_and_appears_in_place_under_reduced_motion() {
    let mut out = sheet::Outcome::Open;
    let mut normal = Rig::new();
    normal.frame(0.016, vec![], sheet_ui(false, &mut out));
    let first = sheet_x(&normal);
    normal.settle(30, sheet_ui(false, &mut out));
    assert!(
        first > sheet_x(&normal) + 50.0,
        "frame one is off to the right and later frames slide left: {first} vs {}",
        sheet_x(&normal)
    );
    let mut reduced = Rig::new();
    reduced.frame(0.016, vec![], sheet_ui(true, &mut out));
    assert_eq!(
        sheet_x(&reduced),
        sheet_x(&normal),
        "no animation: in place on the first frame"
    );
}

#[test]
fn sheet_publishes_a_modal_dialog_and_traps_tab_across_its_header_and_content() {
    let mut r = Rig::new();
    let mut out = sheet::Outcome::Open;
    r.settle(3, sheet_ui(true, &mut out));
    let d = r
        .named(accesskit::Role::Dialog, "Approvals")
        .expect("sheet dialog node")
        .1;
    assert!(d.is_modal());
    let close = sheet::close_id(Id::new(("bevy_ui_kit::sheet", "s")));
    let extra = Id::new("sheet-extra");
    assert_eq!(r.focused(), Some(close));
    r.press(Key::Tab, false, sheet_ui(true, &mut out));
    r.settle(2, sheet_ui(true, &mut out));
    assert_eq!(r.focused(), Some(extra));
    r.press(Key::Tab, false, sheet_ui(true, &mut out));
    r.settle(2, sheet_ui(true, &mut out));
    assert_eq!(
        r.focused(),
        Some(close),
        "wraps from the last control to the first"
    );
    r.press(Key::Escape, false, sheet_ui(true, &mut out));
    assert_eq!(out, sheet::Outcome::Closed);
}

// ---- menu ----

fn menu_ui<'a>(
    out: &'a mut menu::Outcome,
    items: &'a [Item],
) -> impl FnMut(&egui::Context, &Tokens, f64) + 'a {
    move |ctx, t, now| {
        *out = Menu::new("m", "View", Pos2::new(20.0, 50.0), items.to_vec()).show(ctx, t, now);
    }
}

fn items() -> Vec<Item> {
    vec![
        Item::new("Copy"),
        Item::new("Cut").disabled(),
        Item::new("Paste"),
        Item::new("Sort by name").checked(true),
        Item::new("Sort by date").checked(false),
    ]
}

fn mid() -> Id {
    Id::new(("bevy_ui_kit::menu", "m"))
}

#[test]
fn menu_publishes_menu_items_and_checked_state() {
    let mut r = Rig::new();
    let (mut out, it) = (menu::Outcome::Open, items());
    r.settle(3, menu_ui(&mut out, &it));
    assert!(r.named(accesskit::Role::Menu, "View").is_some());
    let labels: Vec<_> = r
        .nodes(accesskit::Role::MenuItem)
        .iter()
        .filter_map(|n| n.label().map(str::to_owned))
        .collect();
    assert_eq!(labels, ["Copy", "Cut", "Paste"]);
    assert!(
        r.named(accesskit::Role::MenuItem, "Cut")
            .expect("Cut")
            .1
            .is_disabled()
    );
    assert_eq!(
        r.named(accesskit::Role::MenuItemCheckBox, "Sort by name")
            .expect("checked item")
            .1
            .toggled(),
        Some(accesskit::Toggled::True)
    );
    assert_eq!(
        r.named(accesskit::Role::MenuItemCheckBox, "Sort by date")
            .expect("unchecked item")
            .1
            .toggled(),
        Some(accesskit::Toggled::False)
    );
    assert_eq!(
        r.focus,
        Some(accesskit::NodeId(menu::item_id(mid(), 0).value())),
        "focus is on the first enabled item"
    );
}

#[test]
fn menu_roves_with_up_down_home_end_and_skips_disabled_items() {
    let mut r = Rig::new();
    let (mut out, it) = (menu::Outcome::Open, items());
    r.settle(3, menu_ui(&mut out, &it));
    let want = |r: &Rig, i| {
        assert_eq!(
            r.focused(),
            Some(menu::item_id(mid(), i)),
            "focus should be on item {i}"
        )
    };
    r.press(Key::ArrowDown, false, menu_ui(&mut out, &it));
    r.settle(2, menu_ui(&mut out, &it));
    want(&r, 2);
    r.press(Key::End, false, menu_ui(&mut out, &it));
    r.settle(2, menu_ui(&mut out, &it));
    want(&r, 4);
    r.press(Key::ArrowDown, false, menu_ui(&mut out, &it));
    r.settle(2, menu_ui(&mut out, &it));
    want(&r, 0);
    r.press(Key::ArrowUp, false, menu_ui(&mut out, &it));
    r.settle(2, menu_ui(&mut out, &it));
    want(&r, 4);
    r.press(Key::Home, false, menu_ui(&mut out, &it));
    r.settle(2, menu_ui(&mut out, &it));
    want(&r, 0);
}

#[test]
fn menu_type_ahead_moves_to_the_matching_item() {
    let mut r = Rig::new();
    let (mut out, it) = (menu::Outcome::Open, items());
    r.settle(3, menu_ui(&mut out, &it));
    r.frame(0.016, vec![Event::Text("p".into())], menu_ui(&mut out, &it));
    r.settle(2, menu_ui(&mut out, &it));
    assert_eq!(r.focused(), Some(menu::item_id(mid(), 2)));
    r.frame(2.0, vec![Event::Text("s".into())], menu_ui(&mut out, &it));
    r.frame(0.016, vec![Event::Text("o".into())], menu_ui(&mut out, &it));
    r.frame(0.016, vec![Event::Text("r".into())], menu_ui(&mut out, &it));
    r.frame(0.016, vec![Event::Text("t".into())], menu_ui(&mut out, &it));
    r.frame(0.016, vec![Event::Text(" ".into())], menu_ui(&mut out, &it));
    r.frame(0.016, vec![Event::Text("b".into())], menu_ui(&mut out, &it));
    r.settle(2, menu_ui(&mut out, &it));
    assert_eq!(
        r.focused(),
        Some(menu::item_id(mid(), 3)),
        "'sort b' is Sort by name"
    );
}

#[test]
fn menu_enter_chooses_and_escape_and_tab_close_with_focus_back_on_the_opener() {
    for key in [Key::Escape, Key::Tab] {
        let mut r = Rig::new();
        r.settle(2, |_, _, _| {});
        r.ctx.memory_mut(|m| m.request_focus(opener()));
        r.settle(2, |_, _, _| {});
        let (mut out, it) = (menu::Outcome::Open, items());
        r.settle(3, menu_ui(&mut out, &it));
        r.press(key, false, menu_ui(&mut out, &it));
        assert_eq!(out, menu::Outcome::Closed, "{key:?} closes");
        r.settle(2, |_, _, _| {});
        assert_eq!(r.focused(), Some(opener()), "{key:?} restores focus");
    }
    let mut r = Rig::new();
    let (mut out, it) = (menu::Outcome::Open, items());
    r.settle(3, menu_ui(&mut out, &it));
    r.press(Key::ArrowDown, false, menu_ui(&mut out, &it));
    r.settle(2, menu_ui(&mut out, &it));
    r.press(Key::Enter, false, menu_ui(&mut out, &it));
    assert_eq!(out, menu::Outcome::Chosen(2));
}

// ---- toasts ----

fn toast_ui<'a>(
    toasts: &'a mut Toasts,
    acted: &'a mut Vec<u64>,
) -> impl FnMut(&egui::Context, &Tokens, f64) + 'a {
    move |ctx, t, now| acted.extend(toasts.show(ctx, t, now))
}

fn live(r: &Rig) -> String {
    let n = r.nodes(accesskit::Role::Status);
    assert_eq!(n.len(), 1, "exactly one live region");
    assert_eq!(n[0].live(), Some(accesskit::Live::Polite));
    n[0].value().unwrap_or_default().to_owned()
}

#[test]
fn the_live_region_is_a_polite_status_node_that_holds_the_announcement() {
    let (mut r, mut toasts, mut acted) = (Rig::new(), Toasts::new(), vec![]);
    r.settle(2, toast_ui(&mut toasts, &mut acted));
    assert_eq!(
        live(&r),
        "",
        "an empty region is there before anything is said"
    );
    toasts.push(Spec::info("Command text copied"));
    r.settle(2, toast_ui(&mut toasts, &mut acted));
    assert_eq!(live(&r), "Command text copied");
    assert!(
        r.named(accesskit::Role::Group, "Command text copied")
            .is_some(),
        "the toast itself is a group, not a second live region"
    );
}

#[test]
fn a_burst_announces_each_message_once_and_at_most_one_per_second() {
    let (mut r, mut toasts, mut acted) = (Rig::new(), Toasts::new(), vec![]);
    r.settle(1, toast_ui(&mut toasts, &mut acted));
    for m in ["a", "b", "c", "d"] {
        toasts.push(Spec::info(m).secs(60.0));
    }
    let mut seen: Vec<(f64, String)> = vec![];
    for _ in 0..70 {
        r.frame(0.1, vec![], toast_ui(&mut toasts, &mut acted));
        let text = live(&r);
        if seen.last().is_none_or(|(_, t)| *t != text) {
            seen.push((r.now, text));
        }
    }
    let words: Vec<_> = seen.iter().map(|(_, t)| t.as_str()).collect();
    assert_eq!(words, ["a", "b", "c", "d"], "each once, in order");
    assert!(
        seen.windows(2).all(|w| w[1].0 - w[0].0 >= 0.99),
        "gaps in seconds: {:?}",
        seen.iter().map(|s| s.0).collect::<Vec<_>>()
    );
}

#[test]
fn a_toast_times_out_on_the_fake_clock_and_waits_while_hovered_or_focused() {
    let (mut r, mut toasts, mut acted) = (Rig::new(), Toasts::new(), vec![]);
    r.settle(1, toast_ui(&mut toasts, &mut acted));
    let id = toasts.push(Spec::info("Saved").secs(2.0));
    r.settle(2, toast_ui(&mut toasts, &mut acted));
    // Hover: the pointer over the toast's Dismiss button holds it.
    let dismiss = r
        .named(accesskit::Role::Button, "Dismiss")
        .expect("dismiss button")
        .1
        .bounds()
        .expect("bounds");
    let over = Pos2::new(
        ((dismiss.x0 + dismiss.x1) / 2.0) as f32,
        ((dismiss.y0 + dismiss.y1) / 2.0) as f32,
    );
    r.frame(
        0.016,
        vec![Event::PointerMoved(over)],
        toast_ui(&mut toasts, &mut acted),
    );
    r.frame(10.0, vec![], toast_ui(&mut toasts, &mut acted));
    r.frame(10.0, vec![], toast_ui(&mut toasts, &mut acted));
    assert_eq!(toasts.visible().len(), 1, "hovered for 20 s and still here");
    // Pointer leaves; focus holds it instead.
    r.frame(
        0.016,
        vec![Event::PointerMoved(Pos2::new(5.0, 5.0))],
        toast_ui(&mut toasts, &mut acted),
    );
    r.ctx
        .memory_mut(|m| m.request_focus(Id::new(("bevy_ui_kit::toast", id)).with("dismiss")));
    r.settle(2, toast_ui(&mut toasts, &mut acted));
    r.frame(10.0, vec![], toast_ui(&mut toasts, &mut acted));
    r.frame(10.0, vec![], toast_ui(&mut toasts, &mut acted));
    assert_eq!(toasts.visible().len(), 1, "focused for 20 s and still here");
    // Focus leaves: the rest of the time runs out.
    r.ctx
        .memory_mut(|m| m.surrender_focus(Id::new(("bevy_ui_kit::toast", id)).with("dismiss")));
    r.settle(2, toast_ui(&mut toasts, &mut acted));
    r.frame(5.0, vec![], toast_ui(&mut toasts, &mut acted));
    r.frame(0.1, vec![], toast_ui(&mut toasts, &mut acted));
    assert!(toasts.visible().is_empty());
}

#[test]
fn an_error_with_an_action_stays_and_its_action_returns_its_id_and_dismisses() {
    let (mut r, mut toasts, mut acted) = (Rig::new(), Toasts::new(), vec![]);
    r.settle(1, toast_ui(&mut toasts, &mut acted));
    let id = toasts.push(Spec::error("Could not save").action("Retry"));
    r.settle(2, toast_ui(&mut toasts, &mut acted));
    r.frame(600.0, vec![], toast_ui(&mut toasts, &mut acted));
    r.frame(600.0, vec![], toast_ui(&mut toasts, &mut acted));
    assert_eq!(toasts.visible().len(), 1);
    assert!(r.named(accesskit::Role::Button, "Retry").is_some());
    r.ctx
        .memory_mut(|m| m.request_focus(Id::new(("bevy_ui_kit::toast", id)).with("action")));
    r.settle(2, toast_ui(&mut toasts, &mut acted));
    r.press(Key::Enter, false, toast_ui(&mut toasts, &mut acted));
    assert_eq!(acted, [id]);
    assert!(toasts.visible().is_empty());
}

// ---------------------------------------------------------------- show_inline (defect 9)

/// Run `f` for a few frames in a bare page and return the last tree and shapes.
fn inline_frames(
    mut f: impl FnMut(&mut egui::Ui, &Tokens),
) -> (
    Vec<(accesskit::NodeId, accesskit::Node)>,
    Vec<egui::epaint::Shape>,
    bool,
) {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let tokens = Tokens::for_theme(Theme::all()[0], false);
    let mut nodes = Vec::new();
    let mut shapes = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0))),
            time: Some(1.0 + i as f64 * 0.1),
            focused: true,
            ..Default::default()
        };
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| f(ui, &tokens));
        });
        if let Some(u) = out.platform_output.accesskit_update {
            nodes = u.nodes;
        }
        shapes = out.shapes.into_iter().map(|c| c.shape).collect();
    }
    let modal_layer = ctx.memory(|m| m.top_modal_layer().is_some());
    (nodes, shapes, modal_layer)
}

fn has_scrim(shapes: &[egui::epaint::Shape]) -> bool {
    use egui::epaint::Shape;
    shapes.iter().any(|s| match s {
        Shape::Rect(r) => r.fill.a() == bevy_ui_kit_scrim_alpha(),
        Shape::Vec(v) => has_scrim(v),
        _ => false,
    })
}

fn bevy_ui_kit_scrim_alpha() -> u8 {
    140
}

fn node<'a>(
    nodes: &'a [(accesskit::NodeId, accesskit::Node)],
    role: accesskit::Role,
    name: &str,
) -> &'a accesskit::Node {
    nodes
        .iter()
        .map(|(_, n)| n)
        .find(|n| n.role() == role && n.label() == Some(name))
        .unwrap_or_else(|| panic!("no {role:?} {name:?}"))
}

#[test]
fn the_inline_dialog_has_the_real_card_and_no_scrim_trap_or_modal_flag() {
    let mut outcome = None;
    let (nodes, shapes, modal) = inline_frames(|ui, t| {
        outcome = Some(
            Dialog::new("d", "Close all tabs?")
                .body("Running commands in them will stop.")
                .action(Action::new("Cancel"))
                .action(Action::new("Close all").primary())
                .show_inline(ui, t),
        );
    });
    assert_eq!(outcome, Some(dialog::Outcome::Open));
    let d = node(&nodes, accesskit::Role::Dialog, "Close all tabs?");
    assert!(!d.is_modal());
    assert_eq!(d.description(), Some("Running commands in them will stop."));
    node(&nodes, accesskit::Role::Button, "Cancel");
    node(&nodes, accesskit::Role::Button, "Close all");
    assert!(!modal, "no modal layer");
    assert!(!has_scrim(&shapes), "no scrim");
    // The action row is as tall as a button, not the rest of the page: the page below the dialog starts near its buttons.
    let close = node(&nodes, accesskit::Role::Button, "Close all");
    let bb = close.bounds().unwrap();
    assert!(bb.y1 < 200.0 && bb.y1 - bb.y0 < 40.0, "{bb:?}");
}

#[test]
fn the_inline_sheet_menu_and_toasts_are_the_real_widgets_in_flow() {
    let mut toasts = Toasts::new();
    toasts.push(Spec::info("Saved"));
    toasts.push(Spec::error("Could not reach the hub").action("Retry"));
    toasts.tick(0.0);
    let (nodes, shapes, modal) = inline_frames(|ui, t| {
        Sheet::new("s", "Settings").show_inline(ui, t, |ui, _| {
            ui.label("Sheet content");
        });
        Menu::new(
            "m",
            "Edit",
            Pos2::ZERO,
            vec![
                Item::new("Copy"),
                Item::new("Paste").disabled(),
                Item::new("Wrap").checked(true),
            ],
        )
        .show_inline(ui, t);
        toasts.show_inline(ui, t);
    });
    assert!(!node(&nodes, accesskit::Role::Dialog, "Settings").is_modal());
    node(&nodes, accesskit::Role::Button, "Close");
    node(&nodes, accesskit::Role::Menu, "Edit");
    node(&nodes, accesskit::Role::MenuItem, "Copy");
    assert!(node(&nodes, accesskit::Role::MenuItem, "Paste").is_disabled());
    node(&nodes, accesskit::Role::MenuItemCheckBox, "Wrap");
    node(&nodes, accesskit::Role::Group, "Saved");
    node(&nodes, accesskit::Role::Button, "Retry");
    assert_eq!(
        nodes
            .iter()
            .filter(|(_, n)| n.label() == Some("Dismiss"))
            .count(),
        2
    );
    assert!(!modal && !has_scrim(&shapes));
    // The stack stays: nothing ages without a clock.
    assert_eq!(toasts.visible().len(), 2);
}
