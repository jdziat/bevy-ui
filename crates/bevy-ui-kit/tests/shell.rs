//! Headless egui tests of the shell widgets (task K4): the AccessKit roles and names of the pane, split and tab strip, and
//! their keyboard and pointer handling. Nothing opens a window: a bare `egui::Context` runs frames and the tests read the
//! `AccessKit` tree update and the painted shapes back.

use bevy_ui_core::tokens::{Theme, Tokens, contrast};
use bevy_ui_kit::egui::{self, Event, Key, Modifiers, PointerButton, RawInput, accesskit};
use bevy_ui_kit::pane::{Pane, PaneAction, PaneRole, RING_W};
use bevy_ui_kit::split::{self, SplitDir, SplitOptions};
use bevy_ui_kit::tabs::{self, TabItem, TabStrip, TabsOutput};

const SCREEN: (f32, f32) = (800.0, 600.0);

struct Frame {
    nodes: Vec<(accesskit::NodeId, accesskit::Node)>,
    shapes: Vec<egui::epaint::Shape>,
}

impl Frame {
    fn with_role(&self, role: accesskit::Role) -> Vec<&(accesskit::NodeId, accesskit::Node)> {
        self.nodes
            .iter()
            .filter(|(_, n)| n.role() == role)
            .collect()
    }
    fn named(&self, role: accesskit::Role, name: &str) -> &(accesskit::NodeId, accesskit::Node) {
        self.nodes
            .iter()
            .find(|(_, n)| n.role() == role && n.label() == Some(name))
            .unwrap_or_else(|| panic!("no {role:?} named {name:?}; have {:?}", self.names()))
    }
    fn names(&self) -> Vec<(accesskit::Role, String)> {
        self.nodes
            .iter()
            .filter_map(|(_, n)| n.label().map(|l| (n.role(), l.to_owned())))
            .collect()
    }
    fn center(&self, role: accesskit::Role, name: &str) -> egui::Pos2 {
        let b = self.named(role, name).1.bounds().expect("bounds");
        egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)
    }
}

struct Harness {
    ctx: egui::Context,
    time: f64,
    tokens: Tokens,
}

impl Harness {
    fn new() -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        Self {
            ctx,
            time: 1.0,
            tokens: Tokens::for_theme(Theme::all()[0], false),
        }
    }

    /// One frame with `add` run in a child `ui` of exactly `size`.
    fn frame_in(
        &mut self,
        size: egui::Vec2,
        events: Vec<Event>,
        mut add: impl FnMut(&mut egui::Ui, &Tokens),
    ) -> Frame {
        self.frame(events, |ui, tokens| {
            let rect = egui::Rect::from_min_size(ui.min_rect().min, size);
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| add(ui, tokens));
        })
    }

    fn frame(&mut self, events: Vec<Event>, mut add: impl FnMut(&mut egui::Ui, &Tokens)) -> Frame {
        self.time += 0.05;
        let raw = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(SCREEN.0, SCREEN.1),
            )),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let tokens = self.tokens.clone();
        let out = self.ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| add(ui, &tokens));
        });
        Frame {
            nodes: out
                .platform_output
                .accesskit_update
                .map(|u| u.nodes)
                .unwrap_or_default(),
            shapes: out.shapes.into_iter().map(|s| s.shape).collect(),
        }
    }

    fn focus(&self, id: egui::Id) {
        self.ctx.memory_mut(|m| m.request_focus(id));
    }

    fn focused(&self) -> Option<egui::Id> {
        self.ctx.memory(|m| m.focused())
    }
}

fn key(k: Key, mods: Modifiers) -> Vec<Event> {
    vec![
        Event::Key {
            key: k,
            physical_key: Some(k),
            pressed: true,
            repeat: false,
            modifiers: mods,
        },
        Event::Key {
            key: k,
            physical_key: Some(k),
            pressed: false,
            repeat: false,
            modifiers: mods,
        },
    ]
}

fn plain(k: Key) -> Vec<Event> {
    key(k, Modifiers::NONE)
}

fn press(pos: egui::Pos2) -> Vec<Event> {
    vec![Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    }]
}

fn release(pos: egui::Pos2) -> Vec<Event> {
    vec![Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]
}

fn moved(pos: egui::Pos2) -> Vec<Event> {
    vec![Event::PointerMoved(pos)]
}

fn items3() -> Vec<TabItem> {
    vec![
        TabItem::new(1, "main").pinned(),
        TabItem::new(2, "shell"),
        TabItem::new(3, "logs").dirty(),
    ]
}

// ---------------------------------------------------------------------------------------------------------------------
// Tabs
// ---------------------------------------------------------------------------------------------------------------------

/// Run one frame of a strip and return its output and the frame.
fn strip_frame(
    h: &mut Harness,
    events: Vec<Event>,
    items: &[TabItem],
    selected: &mut Option<u64>,
    width: f32,
) -> (TabsOutput, Frame) {
    let mut out = None;
    let sel = *selected;
    let frame = h.frame(events, |ui, tokens| {
        ui.set_max_width(width);
        let o = TabStrip::new("strip", "Tabs for agent-1", items, sel)
            .add_button("New shell tab")
            .show(ui, tokens);
        if let Some(id) = o.strip_id {
            tabs::panel(ui, id, sel.unwrap_or(0), "Panel", |ui| {
                ui.label("body");
            });
        }
        out = Some(o);
    });
    let out = out.expect("strip ran");
    if let Some(s) = out.selected {
        *selected = Some(s);
    }
    (out, frame)
}

#[test]
fn a_tab_strip_publishes_tablist_tab_and_tabpanel_nodes_with_names() {
    let mut h = Harness::new();
    let items = items3();
    let mut sel = Some(2);
    let (out, f) = strip_frame(&mut h, vec![], &items, &mut sel, 600.0);

    let list = f.with_role(accesskit::Role::TabList);
    assert_eq!(list.len(), 1, "{:?}", f.names());
    assert_eq!(list[0].1.label(), Some("Tabs for agent-1"));

    let tabs_found = f.with_role(accesskit::Role::Tab);
    assert_eq!(tabs_found.len(), 3);
    for (title, selected) in [("main", false), ("shell", true), ("logs", false)] {
        let (_, n) = f.named(accesskit::Role::Tab, title);
        assert_eq!(n.is_selected(), Some(selected), "{title}");
    }
    // The tab strip is the tab list's child, so the tabs are listed under it.
    let strip_children: Vec<_> = list[0].1.children().to_vec();
    for t in &tabs_found {
        assert!(
            strip_children.contains(&t.0),
            "tab {:?} is not a child of the tab list",
            t.1.label()
        );
    }
    // Status words are the description; a title alone is the name.
    assert_eq!(
        f.named(accesskit::Role::Tab, "logs").1.description(),
        Some("unsaved changes")
    );
    assert_eq!(f.named(accesskit::Role::Tab, "shell").1.description(), None);
    assert_eq!(
        f.named(accesskit::Role::Tab, "shell").1.position_in_set(),
        Some(2)
    );
    assert_eq!(
        f.named(accesskit::Role::Tab, "shell").1.size_of_set(),
        Some(3)
    );

    // Every closable tab has a close button with a name; the pinned first tab has none.
    f.named(accesskit::Role::Button, "Close shell");
    f.named(accesskit::Role::Button, "Close logs");
    assert!(f.nodes.iter().all(|(_, n)| n.label() != Some("Close main")));
    f.named(accesskit::Role::Button, "New shell tab");

    let panel = f.named(accesskit::Role::TabPanel, "Panel");
    assert_eq!(panel.1.labelled_by().len(), 1);
    assert!(out.strip_id.is_some());
}

#[test]
fn only_the_selected_tab_is_a_tab_stop_and_tab_lands_on_it() {
    let mut h = Harness::new();
    let items = items3();
    let mut sel = Some(2);
    let (out, f) = strip_frame(&mut h, vec![], &items, &mut sel, 600.0);
    let focusable = |name: &str| {
        f.named(accesskit::Role::Tab, name)
            .1
            .supports_action(accesskit::Action::Focus)
    };
    assert!(focusable("shell"));
    assert!(!focusable("main"));
    assert!(!focusable("logs"));

    // Tab from nothing goes to the selected tab, not to the first one.
    let strip = out.strip_id.unwrap();
    let (_, _) = strip_frame(&mut h, plain(Key::Tab), &items, &mut sel, 600.0);
    let (_, _) = strip_frame(&mut h, vec![], &items, &mut sel, 600.0);
    assert_eq!(h.focused(), Some(tabs::tab_id(strip, 2)));
}

/// A frame with no input. A key that moved focus is followed by one before the next key, as it always is for a person: egui
/// learns a widget wants the arrow keys for itself one frame after the widget gets focus.
fn idle(h: &mut Harness, items: &[TabItem], sel: &mut Option<u64>) {
    strip_frame(h, vec![], items, sel, 600.0);
}

#[test]
fn arrows_home_end_move_selection_with_focus_and_wrap() {
    let mut h = Harness::new();
    let items = items3();
    let mut sel = Some(2);
    let (out, _) = strip_frame(&mut h, vec![], &items, &mut sel, 600.0);
    let strip = out.strip_id.unwrap();
    h.focus(tabs::tab_id(strip, 2));
    strip_frame(&mut h, vec![], &items, &mut sel, 600.0);

    let (o, _) = strip_frame(&mut h, plain(Key::ArrowRight), &items, &mut sel, 600.0);
    assert_eq!(o.selected, Some(3));
    assert_eq!(
        h.focused(),
        Some(tabs::tab_id(strip, 3)),
        "focus follows selection"
    );
    idle(&mut h, &items, &mut sel);
    let (o, _) = strip_frame(&mut h, plain(Key::ArrowRight), &items, &mut sel, 600.0);
    assert_eq!(o.selected, Some(1), "Right wraps to the first tab");
    idle(&mut h, &items, &mut sel);
    let (o, _) = strip_frame(&mut h, plain(Key::ArrowLeft), &items, &mut sel, 600.0);
    assert_eq!(o.selected, Some(3), "Left wraps to the last tab");
    idle(&mut h, &items, &mut sel);
    let (o, _) = strip_frame(&mut h, plain(Key::Home), &items, &mut sel, 600.0);
    assert_eq!(o.selected, Some(1));
    idle(&mut h, &items, &mut sel);
    let (o, _) = strip_frame(&mut h, plain(Key::End), &items, &mut sel, 600.0);
    assert_eq!(o.selected, Some(3));
    assert_eq!(sel, Some(3));
    // An unrelated key does nothing.
    idle(&mut h, &items, &mut sel);
    let (o, _) = strip_frame(&mut h, plain(Key::A), &items, &mut sel, 600.0);
    assert_eq!((o.selected, o.closed, o.moved), (None, None, None));
}

#[test]
fn alt_arrows_move_the_tab_and_delete_closes_it() {
    let mut h = Harness::new();
    let items = items3();
    let mut sel = Some(2);
    let (out, _) = strip_frame(&mut h, vec![], &items, &mut sel, 600.0);
    let strip = out.strip_id.unwrap();
    h.focus(tabs::tab_id(strip, 2));
    strip_frame(&mut h, vec![], &items, &mut sel, 600.0);
    let (o, _) = strip_frame(
        &mut h,
        key(Key::ArrowRight, Modifiers::ALT),
        &items,
        &mut sel,
        600.0,
    );
    assert_eq!(o.moved, Some((1, 2)));
    assert_eq!(o.selected, None, "a move does not change the selection");
    let (o, _) = strip_frame(
        &mut h,
        key(Key::ArrowLeft, Modifiers::ALT),
        &items,
        &mut sel,
        600.0,
    );
    assert_eq!(o.moved, Some((1, 0)));
    let (o, _) = strip_frame(&mut h, plain(Key::Delete), &items, &mut sel, 600.0);
    assert_eq!(o.closed, Some(2));
    // The pinned tab cannot be closed with Delete.
    h.focus(tabs::tab_id(strip, 1));
    let mut sel1 = Some(1);
    strip_frame(&mut h, vec![], &items, &mut sel1, 600.0);
    let (o, _) = strip_frame(&mut h, plain(Key::Delete), &items, &mut sel1, 600.0);
    assert_eq!(o.closed, None);
}

#[test]
fn clicking_a_tab_selects_it_and_its_close_button_closes_it() {
    let mut h = Harness::new();
    let items = items3();
    let mut sel = Some(1);
    let (_, f) = strip_frame(&mut h, vec![], &items, &mut sel, 600.0);
    // Aim at the left part of the "logs" tab: the close button sits at its right end.
    let tab = f.named(accesskit::Role::Tab, "logs").1.bounds().unwrap();
    let at = egui::pos2((tab.x0 + 20.0) as f32, ((tab.y0 + tab.y1) / 2.0) as f32);
    strip_frame(&mut h, moved(at), &items, &mut sel, 600.0);
    strip_frame(&mut h, press(at), &items, &mut sel, 600.0);
    let (o, _) = strip_frame(&mut h, release(at), &items, &mut sel, 600.0);
    assert_eq!(o.selected, Some(3));

    let close = f.center(accesskit::Role::Button, "Close shell");
    strip_frame(&mut h, moved(close), &items, &mut sel, 600.0);
    strip_frame(&mut h, press(close), &items, &mut sel, 600.0);
    let (o, _) = strip_frame(&mut h, release(close), &items, &mut sel, 600.0);
    assert_eq!(o.closed, Some(2));
    assert_eq!(o.selected, None, "closing a tab does not also pick it");
}

#[test]
fn the_add_button_reports_a_press() {
    let mut h = Harness::new();
    let items = items3();
    let mut sel = Some(1);
    let (_, f) = strip_frame(&mut h, vec![], &items, &mut sel, 600.0);
    let add = f.center(accesskit::Role::Button, "New shell tab");
    strip_frame(&mut h, moved(add), &items, &mut sel, 600.0);
    strip_frame(&mut h, press(add), &items, &mut sel, 600.0);
    let (o, _) = strip_frame(&mut h, release(add), &items, &mut sel, 600.0);
    assert!(o.add);
}

#[test]
fn many_tabs_scroll_and_the_selected_tab_is_brought_into_view() {
    let mut h = Harness::new();
    let items: Vec<TabItem> = (1..=14)
        .map(|i| TabItem::new(i, &format!("session {i}")))
        .collect();
    let mut sel = Some(1);
    let (o, f) = strip_frame(&mut h, vec![], &items, &mut sel, 300.0);
    assert!(o.overflowing, "14 tabs do not fit 300 px");
    assert_eq!(o.scroll, 0.0);
    let strip_right = o.rect.max.x as f64;
    let first = f
        .named(accesskit::Role::Tab, "session 1")
        .1
        .bounds()
        .unwrap();
    assert!(first.x1 <= strip_right);

    // Pick the last tab (as the arrow keys or the sidebar would): the strip scrolls to show it.
    let mut sel = Some(14);
    let (o, f) = strip_frame(&mut h, vec![], &items, &mut sel, 300.0);
    assert!(o.scroll > 0.0, "scrolled {}", o.scroll);
    let last = f
        .named(accesskit::Role::Tab, "session 14")
        .1
        .bounds()
        .unwrap();
    assert!(
        last.x0 >= o.rect.min.x as f64 - 0.5 && last.x1 <= strip_right + 0.5,
        "the selected tab {last:?} is outside the strip {:?}",
        o.rect
    );
    // The first tab is now scrolled out to the left, but it is still in the tree.
    f.named(accesskit::Role::Tab, "session 1");

    // And back.
    let mut sel = Some(1);
    let (o, _) = strip_frame(&mut h, vec![], &items, &mut sel, 300.0);
    assert_eq!(o.scroll, 0.0);
}

#[test]
fn few_tabs_never_scroll() {
    let mut h = Harness::new();
    let items = items3();
    let mut sel = Some(3);
    let (o, _) = strip_frame(&mut h, vec![], &items, &mut sel, 600.0);
    assert!(!o.overflowing);
    assert_eq!(o.scroll, 0.0);
}

#[test]
fn dragging_a_tab_past_its_neighbour_reports_the_move() {
    let mut h = Harness::new();
    let items = vec![
        TabItem::new(1, "one"),
        TabItem::new(2, "two"),
        TabItem::new(3, "three"),
    ];
    let mut sel = Some(1);
    let (_, f) = strip_frame(&mut h, vec![], &items, &mut sel, 600.0);
    let from = f.named(accesskit::Role::Tab, "one").1.bounds().unwrap();
    let to = f.named(accesskit::Role::Tab, "three").1.bounds().unwrap();
    let start = egui::pos2((from.x0 + 30.0) as f32, ((from.y0 + from.y1) / 2.0) as f32);
    let end = egui::pos2((to.x1 - 6.0) as f32, start.y);
    strip_frame(&mut h, moved(start), &items, &mut sel, 600.0);
    strip_frame(&mut h, press(start), &items, &mut sel, 600.0);
    let mut moved_to = None;
    let steps = 12;
    for i in 1..=steps {
        let x = start.x + (end.x - start.x) * i as f32 / steps as f32;
        let (o, _) = strip_frame(
            &mut h,
            moved(egui::pos2(x, start.y)),
            &items,
            &mut sel,
            600.0,
        );
        moved_to = moved_to.or(o.moved);
    }
    let (o, _) = strip_frame(&mut h, release(end), &items, &mut sel, 600.0);
    assert_eq!(
        o.moved.or(moved_to),
        Some((0, 2)),
        "the first tab dropped past the last"
    );
}

// ---------------------------------------------------------------------------------------------------------------------
// Split
// ---------------------------------------------------------------------------------------------------------------------

fn split_frame(
    h: &mut Harness,
    events: Vec<Event>,
    dir: SplitDir,
    ratio: &mut f32,
) -> (split::SplitResponse, Frame) {
    let mut r = None;
    let mut value = *ratio;
    let frame = h.frame_in(egui::vec2(600.0, 400.0), events, |ui, tokens| {
        let opts = SplitOptions::for_dir(dir);
        r = Some(split::show(
            ui,
            "split",
            dir,
            &mut value,
            "Resize panes",
            tokens,
            &opts,
            |_| {},
            |_| {},
        ));
    });
    *ratio = value;
    (r.unwrap(), frame)
}

#[test]
fn a_split_handle_is_a_named_splitter_with_a_percentage_value() {
    let mut h = Harness::new();
    let mut ratio = 0.5;
    let (r, f) = split_frame(&mut h, vec![], SplitDir::Row, &mut ratio);
    let n = &f.named(accesskit::Role::Splitter, "Resize panes").1;
    assert_eq!(n.numeric_value(), Some(50.0));
    assert_eq!(
        (n.min_numeric_value(), n.max_numeric_value()),
        (Some(15.0), Some(85.0))
    );
    assert_eq!(n.orientation(), Some(accesskit::Orientation::Vertical));
    assert!(n.supports_action(accesskit::Action::Focus));
    assert!(
        r.rects.handle.width() >= 8.0,
        "hit width {}",
        r.rects.handle.width()
    );
    let (_, f) = split_frame(&mut h, vec![], SplitDir::Col, &mut ratio);
    let n = &f.named(accesskit::Role::Splitter, "Resize panes").1;
    assert_eq!(n.orientation(), Some(accesskit::Orientation::Horizontal));
}

#[test]
fn arrows_on_the_focused_handle_resize_by_three_percent_and_only_on_its_axis() {
    let mut h = Harness::new();
    let mut ratio = 0.5;
    let (r, _) = split_frame(&mut h, vec![], SplitDir::Row, &mut ratio);
    h.focus(r.handle.id);
    split_frame(&mut h, vec![], SplitDir::Row, &mut ratio);

    let (r, f) = split_frame(&mut h, plain(Key::ArrowRight), SplitDir::Row, &mut ratio);
    assert!(r.changed);
    assert!((ratio - 0.53).abs() < 1e-4, "{ratio}");
    let (_, f2) = split_frame(&mut h, vec![], SplitDir::Row, &mut ratio);
    assert_eq!(
        f2.named(accesskit::Role::Splitter, "Resize panes")
            .1
            .numeric_value(),
        Some(53.0)
    );
    let _ = f;
    split_frame(&mut h, plain(Key::ArrowLeft), SplitDir::Row, &mut ratio);
    split_frame(&mut h, plain(Key::ArrowLeft), SplitDir::Row, &mut ratio);
    assert!((ratio - 0.47).abs() < 1e-4, "{ratio}");
    // Up and Down belong to a stacked split, not this one.
    let before = ratio;
    split_frame(&mut h, plain(Key::ArrowUp), SplitDir::Row, &mut ratio);
    split_frame(&mut h, plain(Key::ArrowDown), SplitDir::Row, &mut ratio);
    assert_eq!(ratio, before);
    // Home and End go to the ends of the range.
    split_frame(&mut h, plain(Key::End), SplitDir::Row, &mut ratio);
    assert!((ratio - 0.85).abs() < 1e-4, "{ratio}");
    split_frame(&mut h, plain(Key::Home), SplitDir::Row, &mut ratio);
    assert!((ratio - 0.15).abs() < 1e-3, "{ratio}");
}

#[test]
fn a_stacked_split_uses_up_and_down() {
    let mut h = Harness::new();
    let mut ratio = 0.5;
    let (r, _) = split_frame(&mut h, vec![], SplitDir::Col, &mut ratio);
    h.focus(r.handle.id);
    split_frame(&mut h, vec![], SplitDir::Col, &mut ratio);
    split_frame(&mut h, plain(Key::ArrowDown), SplitDir::Col, &mut ratio);
    assert!((ratio - 0.53).abs() < 1e-4, "{ratio}");
    split_frame(&mut h, plain(Key::ArrowLeft), SplitDir::Col, &mut ratio);
    assert!(
        (ratio - 0.53).abs() < 1e-4,
        "Left does nothing in a stacked split"
    );
}

#[test]
fn keys_do_nothing_while_the_handle_is_not_focused() {
    let mut h = Harness::new();
    let mut ratio = 0.5;
    split_frame(&mut h, vec![], SplitDir::Row, &mut ratio);
    split_frame(&mut h, plain(Key::ArrowRight), SplitDir::Row, &mut ratio);
    assert_eq!(ratio, 0.5);
}

#[test]
fn dragging_the_handle_moves_it_one_to_one_and_double_click_resets_it() {
    let mut h = Harness::new();
    let mut ratio = 0.5;
    let (r, _) = split_frame(&mut h, vec![], SplitDir::Row, &mut ratio);
    let c = r.rects.handle.center();
    let avail = 600.0 - split::MIN_HIT.max(8.0);
    split_frame(&mut h, moved(c), SplitDir::Row, &mut ratio);
    split_frame(&mut h, press(c), SplitDir::Row, &mut ratio);
    for i in 1..=5 {
        split_frame(
            &mut h,
            moved(egui::pos2(c.x + 20.0 * i as f32, c.y)),
            SplitDir::Row,
            &mut ratio,
        );
    }
    split_frame(
        &mut h,
        release(egui::pos2(c.x + 100.0, c.y)),
        SplitDir::Row,
        &mut ratio,
    );
    let want = 0.5 + 100.0 / avail;
    assert!(
        (ratio - want).abs() < 0.01,
        "ratio {ratio}, wanted about {want}"
    );

    // Double click: two quick press and release pairs on the handle.
    let (r, _) = split_frame(&mut h, vec![], SplitDir::Row, &mut ratio);
    let c = r.rects.handle.center();
    split_frame(&mut h, moved(c), SplitDir::Row, &mut ratio);
    for _ in 0..2 {
        split_frame(&mut h, press(c), SplitDir::Row, &mut ratio);
        split_frame(&mut h, release(c), SplitDir::Row, &mut ratio);
    }
    assert!((ratio - 0.5).abs() < 1e-3, "reset to {ratio}");
}

#[test]
fn a_drag_cannot_cross_the_minimum_sizes_or_the_range() {
    let mut h = Harness::new();
    let mut ratio = 0.5;
    let (r, _) = split_frame(&mut h, vec![], SplitDir::Row, &mut ratio);
    let c = r.rects.handle.center();
    split_frame(&mut h, moved(c), SplitDir::Row, &mut ratio);
    split_frame(&mut h, press(c), SplitDir::Row, &mut ratio);
    split_frame(
        &mut h,
        moved(egui::pos2(c.x - 5000.0, c.y)),
        SplitDir::Row,
        &mut ratio,
    );
    let (r, _) = split_frame(
        &mut h,
        moved(egui::pos2(c.x - 5000.0, c.y)),
        SplitDir::Row,
        &mut ratio,
    );
    assert!(ratio >= 0.15 - 1e-6, "{ratio}");
    assert!(r.rects.a.width() >= 96.0, "left pane {}", r.rects.a.width());
}

// ---------------------------------------------------------------------------------------------------------------------
// Pane
// ---------------------------------------------------------------------------------------------------------------------

fn has_ring(shapes: &[egui::epaint::Shape], color: egui::Color32) -> bool {
    use egui::epaint::Shape;
    shapes.iter().any(|s| match s {
        Shape::Rect(r) => r.stroke.width == RING_W && r.stroke.color == color,
        Shape::Vec(v) => has_ring(v, color),
        _ => false,
    })
}

fn pane_frame(
    h: &mut Harness,
    events: Vec<Event>,
    focused: bool,
    role: PaneRole,
    width: f32,
    actions: &[PaneAction],
) -> (Option<String>, usize, Frame) {
    let mut res = (None, 0);
    let frame = h.frame_in(egui::vec2(width, 300.0), events, |ui, tokens| {
        let o = Pane::new("p", "agent-1 terminal pane", "agent-1")
            .subtitle("working, main")
            .actions(actions)
            .focused(focused)
            .role(role)
            .show(ui, tokens, |ui| {
                ui.label("terminal");
            });
        res = (o.action, o.hidden_actions);
    });
    (res.0, res.1, frame)
}

fn actions() -> Vec<PaneAction> {
    vec![
        PaneAction::new("restart", "Restart agent-1", "R"),
        PaneAction::new("split-right", "Split right with agent-1", "|"),
        PaneAction::new("split-down", "Split down with agent-1", "-"),
        PaneAction::new("close", "Close pane agent-1", "x").danger(),
    ]
}

#[test]
fn a_pane_is_a_named_group_or_region_with_named_header_buttons() {
    let mut h = Harness::new();
    let acts = actions();
    let (_, hidden, f) = pane_frame(&mut h, vec![], false, PaneRole::Group, 700.0, &acts);
    assert_eq!(hidden, 0);
    assert_eq!(
        f.with_role(accesskit::Role::Group)
            .iter()
            .filter(|(_, n)| n.label() == Some("agent-1 terminal pane"))
            .count(),
        1
    );
    for a in &acts {
        f.named(accesskit::Role::Button, &a.name);
    }
    let (_, _, f) = pane_frame(&mut h, vec![], false, PaneRole::Region, 700.0, &acts);
    f.named(accesskit::Role::Region, "agent-1 terminal pane");
}

#[test]
fn the_focus_ring_shows_only_while_the_pane_has_focus() {
    let mut h = Harness::new();
    let border =
        egui::Color32::from_rgb(h.tokens.border[0], h.tokens.border[1], h.tokens.border[2]);
    let (_, _, f) = pane_frame(&mut h, vec![], false, PaneRole::Group, 700.0, &[]);
    assert!(!has_ring(&f.shapes, border), "no ring without focus");
    let (_, _, f) = pane_frame(&mut h, vec![], true, PaneRole::Group, 700.0, &[]);
    assert!(has_ring(&f.shapes, border), "ring with focus");
}

#[test]
fn a_header_button_press_comes_back_by_id() {
    let mut h = Harness::new();
    let acts = actions();
    let (_, _, f) = pane_frame(&mut h, vec![], false, PaneRole::Group, 700.0, &acts);
    let at = f.center(accesskit::Role::Button, "Split down with agent-1");
    pane_frame(&mut h, moved(at), false, PaneRole::Group, 700.0, &acts);
    pane_frame(&mut h, press(at), false, PaneRole::Group, 700.0, &acts);
    let (act, _, _) = pane_frame(&mut h, release(at), false, PaneRole::Group, 700.0, &acts);
    assert_eq!(act.as_deref(), Some("split-down"));
    // A disabled action does nothing.
    let mut dis = actions();
    dis[1] = PaneAction::new("split-right", "Split right with agent-1", "|").disabled();
    let (_, _, f) = pane_frame(&mut h, vec![], false, PaneRole::Group, 700.0, &dis);
    let at = f.center(accesskit::Role::Button, "Split right with agent-1");
    pane_frame(&mut h, moved(at), false, PaneRole::Group, 700.0, &dis);
    pane_frame(&mut h, press(at), false, PaneRole::Group, 700.0, &dis);
    let (act, _, _) = pane_frame(&mut h, release(at), false, PaneRole::Group, 700.0, &dis);
    assert_eq!(act, None);
}

#[test]
fn a_narrow_pane_drops_the_first_actions_and_keeps_every_button_inside_it() {
    let mut h = Harness::new();
    let acts: Vec<PaneAction> = (0..9)
        .map(|i| PaneAction::new(&format!("a{i}"), &format!("Action {i}"), "o"))
        .collect();
    let (_, hidden, f) = pane_frame(&mut h, vec![], false, PaneRole::Group, 252.0, &acts);
    assert!(hidden > 0 && hidden < 9, "{hidden}");
    let shown: Vec<_> = f.with_role(accesskit::Role::Button);
    assert_eq!(shown.len(), 9 - hidden);
    let pane = f.with_role(accesskit::Role::Group)[0].1.bounds().unwrap();
    for (_, b) in shown {
        let r = b.bounds().unwrap();
        assert!(
            r.x0 >= pane.x0 - 0.5 && r.x1 <= pane.x1 + 0.5,
            "{r:?} outside {pane:?}"
        );
    }
    f.named(accesskit::Role::Button, "Action 8");
}

// ---------------------------------------------------------------------------------------------------------------------
// Defects 3, 6, 7 (board captures)
// ---------------------------------------------------------------------------------------------------------------------

fn flat<'a>(shapes: &'a [egui::epaint::Shape], out: &mut Vec<&'a egui::epaint::Shape>) {
    for s in shapes {
        match s {
            egui::epaint::Shape::Vec(v) => flat(v, out),
            o => out.push(o),
        }
    }
}

/// The x of the first painted text equal to `text`.
fn text_x(shapes: &[egui::epaint::Shape], text: &str) -> f32 {
    let mut all = Vec::new();
    flat(shapes, &mut all);
    all.iter()
        .find_map(|s| match s {
            egui::epaint::Shape::Text(t) if t.galley.job.text == text => Some(t.pos.x),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no text {text:?}"))
}

/// Defect 7: every tab reserves the marker slot, so a label starts the same distance from its tab's left edge whether or not the tab
/// has a dot or a ring.
#[test]
fn tab_labels_start_at_the_same_offset_with_or_without_a_marker() {
    let mut h = Harness::new();
    let items = vec![
        TabItem::new(1, "plain"),
        TabItem::new(2, "dirty").dirty(),
        TabItem::new(3, "busy").busy(),
        TabItem::new(4, "pinned").pinned(),
    ];
    let mut sel = Some(1);
    let (_, f) = strip_frame(&mut h, vec![], &items, &mut sel, 700.0);
    let offset = |title: &str| {
        let b = f.named(accesskit::Role::Tab, title).1.bounds().unwrap();
        text_x(&f.shapes, title) - b.x0 as f32
    };
    let base = offset("plain");
    for t in ["dirty", "busy", "pinned"] {
        assert!(
            (offset(t) - base).abs() < 0.6,
            "{t}: label at {} from its tab edge, plain at {base}",
            offset(t)
        );
    }
}

/// Defect 6: a tab panel body does not touch the panel's edge: it starts `BODY_PAD` in from the left and down from the strip.
#[test]
fn a_tab_panel_body_is_padded() {
    let mut h = Harness::new();
    let items = items3();
    let mut sel = Some(2);
    let (_, f) = strip_frame(&mut h, vec![], &items, &mut sel, 600.0);
    let panel = f
        .named(accesskit::Role::TabPanel, "Panel")
        .1
        .bounds()
        .unwrap();
    let x = text_x(&f.shapes, "body");
    assert!(
        x - panel.x0 as f32 >= bevy_ui_kit::pane::BODY_PAD - 0.01,
        "body at {x}, panel at {}",
        panel.x0
    );
}

/// Defect 6: a padded pane's body area is the pane less header, border and `BODY_PAD`; the default pane (the window's terminal) is not.
#[test]
fn a_padded_pane_body_keeps_the_spacing_pad_from_the_border() {
    let mut h = Harness::new();
    let mut rects = Vec::new();
    for padded in [false, true] {
        let mut got = None;
        h.frame_in(egui::vec2(300.0, 200.0), vec![], |ui, tokens| {
            let p = Pane::new(("p", padded), "pane", "agent-1");
            let p = if padded { p.padded() } else { p };
            let o = p.show(ui, tokens, |ui| ui.max_rect());
            got = Some((o.rect, o.inner));
        });
        rects.push(got.unwrap());
    }
    let (pane, flush) = rects[0];
    let (_, padded) = rects[1];
    assert!(
        (flush.min.x - pane.min.x - 1.0).abs() < 0.01,
        "default body is edge to edge less the border"
    );
    let pad = bevy_ui_kit::pane::BODY_PAD;
    assert_eq!(pad, bevy_ui_core::tokens::SPACING[1]);
    assert!((padded.min.x - flush.min.x - pad).abs() < 0.01);
    assert!((padded.min.y - flush.min.y - pad).abs() < 0.01);
    assert!((flush.max.x - padded.max.x - pad).abs() < 0.01);
    assert!((flush.max.y - padded.max.y - pad).abs() < 0.01);
}

/// Defect 3: header actions are at least the 24 px target, their glyph size is a step of the type scale (and larger than the 15 px
/// the first version used), and the close glyph is red only where `blocked` reads at 3:1 on the header, else the text colour.
#[test]
fn pane_header_actions_have_a_target_a_scale_glyph_and_a_readable_ink() {
    use bevy_ui_core::tokens::{contrast, type_scale};
    const { assert!(bevy_ui_kit::pane::ACTION_W >= bevy_ui_kit::button::MIN_TARGET) };
    let g = bevy_ui_kit::pane::ACTION_GLYPH;
    let scale = [
        type_scale::MICRO,
        type_scale::CAPTION,
        type_scale::BODY,
        type_scale::TITLE,
        type_scale::HEADING,
        type_scale::DISPLAY,
    ];
    assert!(scale.contains(&g), "{g} is not on the type scale");
    assert!(
        g > type_scale::TITLE,
        "{g}: the glyph must out-size the 15 px title"
    );
    for theme in Theme::all() {
        let t = Tokens::for_theme(theme, false);
        let ink = bevy_ui_kit::pane::action_ink(&t, true, true);
        assert_eq!(
            bevy_ui_kit::pane::action_ink(&t, true, false),
            t.text,
            "{}: neutral at rest",
            theme.id()
        );
        assert!(
            contrast(ink, t.card) >= 3.0,
            "{}: close glyph on the header",
            theme.id()
        );
        assert!(ink == t.blocked || ink == t.text, "{}", theme.id());
        assert_eq!(bevy_ui_kit::pane::action_ink(&t, false, true), t.text);
    }
    // Where blocked fails 3:1 the text colour is used.
    let mut t = Tokens::for_theme(Theme::all()[0], false);
    t.blocked = t.card;
    assert_eq!(bevy_ui_kit::pane::action_ink(&t, true, true), t.text);
}

// ---------------------------------------------------------------------------------------------------------------------
// F7: tab strip (9), pane chrome (13)
// ---------------------------------------------------------------------------------------------------------------------

fn flat_shapes(shapes: &[egui::epaint::Shape]) -> Vec<&egui::epaint::Shape> {
    let mut v = Vec::new();
    for s in shapes {
        if let egui::epaint::Shape::Vec(inner) = s {
            v.extend(flat_shapes(inner));
        } else {
            v.push(s);
        }
    }
    v
}

fn px(c: [u8; 3]) -> egui::Color32 {
    egui::Color32::from_rgb(c[0], c[1], c[2])
}

#[test]
fn a_narrow_strip_scrolls_with_named_chevrons_and_keeps_the_add_button_in_view() {
    let items: Vec<TabItem> = (1..=14)
        .map(|i| TabItem::new(i, &format!("session {i}")))
        .collect();
    let mut h = Harness::new();
    let mut sel = Some(1);
    let (o, f) = strip_frame(&mut h, vec![], &items, &mut sel, 300.0);
    assert!(o.overflowing);
    let left = f.named(accesskit::Role::Button, "Scroll tabs left");
    let right = f.named(accesskit::Role::Button, "Scroll tabs right");
    assert!(
        left.1.is_disabled(),
        "nothing to scroll to on the left at the start"
    );
    assert!(!right.1.is_disabled());
    // The add button stays inside the strip, to the right of the chevrons.
    let add = f
        .named(accesskit::Role::Button, "New shell tab")
        .1
        .bounds()
        .unwrap();
    let rb = right.1.bounds().unwrap();
    assert!(add.x1 <= o.rect.max.x as f64 + 0.5, "add button is cut off");
    assert!(rb.x1 <= add.x0 + 0.5, "chevrons sit before the add button");
    // The tabs end where the chevrons begin: no tab is drawn under them.
    let lb = left.1.bounds().unwrap();
    assert!(lb.x0 > o.rect.min.x as f64 + 100.0);
    // The chevrons are at least 32 x 32 (the strip's height), both of them.
    for (name, b) in [("left", lb), ("right", rb)] {
        assert!(
            b.width() >= 32.0 - 1e-6 && b.height() >= 32.0 - 1e-6,
            "{name} chevron is {:.0}x{:.0}",
            b.width(),
            b.height()
        );
    }
    // Pressing the right chevron scrolls the strip.
    let at = f.center(accesskit::Role::Button, "Scroll tabs right");
    strip_frame(&mut h, moved(at), &items, &mut sel, 300.0);
    strip_frame(&mut h, press(at), &items, &mut sel, 300.0);
    let (o2, _) = strip_frame(&mut h, release(at), &items, &mut sel, 300.0);
    let (o3, f3) = strip_frame(&mut h, vec![], &items, &mut sel, 300.0);
    assert!(
        o2.scroll > 0.0 || o3.scroll > 0.0,
        "the strip did not scroll"
    );
    assert!(
        !f3.named(accesskit::Role::Button, "Scroll tabs left")
            .1
            .is_disabled()
    );
    // Tabs that fit have no chevrons.
    let few = items3();
    let (o, f) = strip_frame(&mut h, vec![], &few, &mut sel, 600.0);
    assert!(!o.overflowing);
    assert!(!f.names().iter().any(|(_, n)| n.starts_with("Scroll tabs")));
}

/// The flat tab bars (GNOME, Windows, KDE) put the add button right after the last tab. When the tabs overflow and the strip is
/// scrolled to its end, that place is under the scroll chevrons: the button must stay clear of them.
#[test]
fn the_flat_add_button_clears_the_chevrons_when_the_strip_is_scrolled_to_its_end() {
    use bevy_ui_core::skin::Skin;
    let items: Vec<TabItem> = (1..=14)
        .map(|i| TabItem::new(i, &format!("session {i}")))
        .collect();
    for skin in [Skin::Gnome, Skin::Windows, Skin::Kde] {
        let mut h = Harness::new();
        h.tokens = Tokens::for_look(Theme::Dark, false, skin);
        let sel = Some(14);
        let mut last = None;
        // A few frames: the selected tab is brought into view, so the strip ends up scrolled to its end.
        for _ in 0..4 {
            let mut o = None;
            let f = h.frame(vec![], |ui, tokens| {
                ui.set_max_width(300.0);
                o = Some(
                    TabStrip::new("strip", "Tabs", &items, sel)
                        .add_button("New shell tab")
                        .bar(true)
                        .show(ui, tokens),
                );
            });
            last = Some((o.expect("strip ran"), f));
        }
        let (o, f) = last.unwrap();
        assert!(o.overflowing, "{skin:?}: 14 tabs do not fit 300 px");
        assert!(o.scroll > 0.0, "{skin:?}: scrolled {}", o.scroll);
        let add = f
            .named(accesskit::Role::Button, "New shell tab")
            .1
            .bounds()
            .unwrap();
        let right = f
            .named(accesskit::Role::Button, "Scroll tabs right")
            .1
            .bounds()
            .unwrap();
        assert!(
            right.x1 <= add.x0 + 0.5,
            "{skin:?}: the add button ({:.1}..{:.1}) overlaps the right chevron ({:.1}..{:.1})",
            add.x0,
            add.x1,
            right.x0,
            right.x1
        );
        assert!(
            add.x1 <= o.rect.max.x as f64 + 0.5,
            "{skin:?}: add button is cut off"
        );
    }
}

#[test]
fn the_baseline_draws_in_every_theme_and_the_active_tab_has_a_two_pixel_underline() {
    for theme in Theme::all() {
        let mut h = Harness::new();
        h.tokens = Tokens::for_theme(theme, false);
        let t = h.tokens.clone();
        for width in [600.0, 300.0] {
            let items: Vec<TabItem> = (1..=if width > 400.0 { 3 } else { 14 })
                .map(|i| TabItem::new(i, &format!("session {i}")))
                .collect();
            let mut sel = Some(2);
            strip_frame(&mut h, vec![], &items, &mut sel, width);
            let (o, f) = strip_frame(&mut h, vec![], &items, &mut sel, width);
            let id = theme.id();
            let base = px(tabs::baseline_color(&t));
            let hline = flat_shapes(&f.shapes).into_iter().any(|s| match s {
                egui::epaint::Shape::LineSegment { points, stroke } => {
                    stroke.color == base
                        && stroke.width == tabs::BASELINE_W
                        && (points[0].x - o.rect.min.x).abs() < 1.0
                        && (points[1].x - o.rect.max.x).abs() < 1.0
                }
                _ => false,
            });
            assert!(hline, "{id} {width}: no baseline across the strip");
            // The rule is quieter than the underline in every theme (High Contrast included): a wide luminance gap against the accent.
            let gap = (bevy_ui_core::tokens::luminance(t.accent)
                - bevy_ui_core::tokens::luminance(tabs::baseline_color(&t)))
            .abs();
            assert!(
                gap >= 0.25,
                "{id}: baseline vs accent luminance gap is {gap:.3}"
            );
            assert!(
                contrast(tabs::baseline_color(&t), t.panel_top) >= 1.1,
                "{id}: the baseline still shows on the panel"
            );
            // One mark for the active tab: no segment fill behind it (the underline is the mark).
            assert!(
                !flat_shapes(&f.shapes).into_iter().any(|s| matches!(
                    s,
                    egui::epaint::Shape::Rect(r) if r.fill == px(t.segment) && r.rect.height() > 20.0 && r.rect.height() < 40.0 && r.rect.width() > 40.0
                )),
                "{id} {width}: the active tab has a fill as well as the underline"
            );
            // The underline: accent, 2 px, on the strip's bottom edge, and no vertical tick (3 px wide accent bar) in the strip.
            let rects: Vec<_> = flat_shapes(&f.shapes)
                .into_iter()
                .filter_map(|s| match s {
                    egui::epaint::Shape::Rect(r) if r.fill == px(t.accent) => Some(r.rect),
                    _ => None,
                })
                .collect();
            assert!(
                rects.iter().any(|r| r.height() == 2.0
                    && tabs::UNDERLINE_W == 2.0
                    && (r.max.y - o.rect.max.y).abs() < 0.01
                    && r.width() > 40.0),
                "{id} {width}: no underline: {rects:?}"
            );
            assert!(
                !rects.iter().any(|r| r.width() <= 4.0
                    && r.height() > 4.0
                    && r.min.y >= o.rect.min.y
                    && r.max.y <= o.rect.max.y),
                "{id} {width}: a vertical tick is still drawn"
            );
        }
    }
}

#[test]
fn the_pane_ring_is_one_and_a_half_pixels_and_the_accent_is_on_the_header_only() {
    assert_eq!(RING_W, 1.5);
    for theme in Theme::all() {
        let mut h = Harness::new();
        h.tokens = Tokens::for_theme(theme, false);
        let t = h.tokens.clone();
        let acts = vec![PaneAction::new("close", "Close pane", "\u{d7}").danger()];
        let (_, _, f) = pane_frame(&mut h, vec![], true, PaneRole::Group, 400.0, &acts);
        let id = theme.id();
        let shapes = flat_shapes(&f.shapes);
        // The ring: 1.5 px, neutral (the control border).
        let ring: Vec<_> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::epaint::Shape::Rect(r) if r.stroke.width == RING_W => Some(r),
                _ => None,
            })
            .collect();
        assert_eq!(ring.len(), 1, "{id}: one ring");
        assert_eq!(
            ring[0].stroke.color,
            px(t.border),
            "{id}: the ring is neutral"
        );
        // No accent stroke anywhere on the pane body: the accent is a fill along the header (2 px) and nothing else.
        let accent_strokes = shapes
            .iter()
            .filter(|s| matches!(s, egui::epaint::Shape::Rect(r) if r.stroke.color == px(t.accent) && r.stroke.width > 0.0))
            .count();
        assert_eq!(accent_strokes, 0, "{id}: accent stroke on the pane");
        let bar: Vec<_> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::epaint::Shape::Rect(r) if r.fill == px(t.accent) => Some(r.rect),
                _ => None,
            })
            .collect();
        assert_eq!(bar.len(), 1, "{id}: one accent bar");
        assert_eq!(
            bar[0].width(),
            bevy_ui_kit::pane::HEADER_ACCENT_W,
            "{id}: the bar is 2 px wide (a left bar, not an underline)"
        );
        assert!(
            bar[0].height() > bar[0].width(),
            "{id}: the bar is taller than wide"
        );
        assert!(
            bar[0].max.y <= bevy_ui_kit::pane::HEADER_H + 40.0,
            "{id}: on the header"
        );
        // Unfocused: no ring and no bar.
        let (_, _, f) = pane_frame(&mut h, vec![], false, PaneRole::Group, 400.0, &acts);
        assert!(
            !flat_shapes(&f.shapes)
                .iter()
                .any(|s| matches!(s, egui::epaint::Shape::Rect(r) if r.fill == px(t.accent))),
            "{id}"
        );
    }
}

/// Item 5: a quiet hairline (`container_edge`) under the header, and the focused pane's header gets a 2 px accent bar at its left
/// edge only: no accent underline, no accent along the header's bottom.
#[test]
fn the_header_rule_is_the_container_edge_and_the_focus_mark_is_a_left_bar() {
    for theme in Theme::all() {
        let mut h = Harness::new();
        h.tokens = Tokens::for_theme(theme, false);
        let t = h.tokens.clone();
        let id = theme.id();
        let (_, _, f) = pane_frame(&mut h, vec![], true, PaneRole::Group, 400.0, &[]);
        let pane = f.with_role(accesskit::Role::Group)[0].1.bounds().unwrap();
        let (x0, y0) = (pane.x0 as f32, pane.y0 as f32);
        let shapes = flat_shapes(&f.shapes);
        // The rule under the header: 1 px, the container edge, across the pane at the header's bottom.
        let rules: Vec<_> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::epaint::Shape::LineSegment { points, stroke }
                    if points[0].y == points[1].y
                        && (points[0].y - (y0 + bevy_ui_kit::pane::HEADER_H)).abs() < 0.6 =>
                {
                    Some(*stroke)
                }
                _ => None,
            })
            .collect();
        assert_eq!(rules.len(), 1, "{id}: one header rule");
        assert_eq!(rules[0].width, 1.0, "{id}");
        assert_eq!(
            rules[0].color,
            px(t.container_edge()),
            "{id}: container edge"
        );
        if theme != Theme::HighContrast {
            assert_ne!(rules[0].color, px(t.border), "{id}: not the control border");
        }
        // The accent: one bar at the left edge, inside the ring, and nothing accent along the header's bottom.
        let accent: Vec<egui::Rect> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::epaint::Shape::Rect(r) if r.fill == px(t.accent) => Some(r.rect),
                _ => None,
            })
            .collect();
        assert_eq!(accent.len(), 1, "{id}: {accent:?}");
        let bar = accent[0];
        assert!(
            (bar.min.x - (x0 + RING_W)).abs() < 0.01,
            "{id}: bar is at the left edge"
        );
        assert!(bar.width() <= 2.0 + 1e-3, "{id}: not an underline");
        assert!(
            (bar.max.y - (y0 + bevy_ui_kit::pane::HEADER_H)).abs() < 0.6,
            "{id}: the bar ends at the header's bottom"
        );
        // It stays under the pane's rounded corner: the bar starts below where the curve reaches the bar's edge.
        assert!(bar.min.y > y0 + RING_W, "{id}: clear of the corner");
    }
}

#[test]
fn the_pane_close_glyph_is_neutral_at_rest_and_blocked_on_hover_or_focus() {
    let acts = vec![PaneAction::new("close", "Close pane", "\u{d7}").danger()];
    for theme in Theme::all() {
        let mut h = Harness::new();
        h.tokens = Tokens::for_theme(theme, false);
        let t = h.tokens.clone();
        let glyph_color = |f: &Frame| {
            flat_shapes(&f.shapes).into_iter().find_map(|s| match s {
                egui::epaint::Shape::Text(ts) if ts.galley.text() == "\u{d7}" => {
                    ts.galley.job.sections.first().map(|s| s.format.color)
                }
                _ => None,
            })
        };
        let (_, _, f) = pane_frame(&mut h, vec![], false, PaneRole::Group, 400.0, &acts);
        assert_eq!(
            glyph_color(&f),
            Some(px(t.text)),
            "{}: neutral at rest",
            theme.id()
        );
        let at = f.center(accesskit::Role::Button, "Close pane");
        pane_frame(&mut h, moved(at), false, PaneRole::Group, 400.0, &acts);
        let (_, _, f) = pane_frame(&mut h, moved(at), false, PaneRole::Group, 400.0, &acts);
        let want = bevy_ui_kit::pane::action_ink(&t, true, true);
        assert_eq!(
            glyph_color(&f),
            Some(px(want)),
            "{}: engaged on hover",
            theme.id()
        );
    }
}
