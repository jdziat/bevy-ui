//! Headless tests of the K2 widgets: list, virtual list, tree and scroll. Each frame runs through `Context::run` with
//! AccessKit on and the tree read back, so roles, set size, position, selected and expanded are checked as a reader sees them.

use std::collections::HashMap;
use std::time::Instant;

use bevy_ui_kit::egui::{self, Event, Key, Modifiers, accesskit};
use bevy_ui_kit::list::{ListState, list};
use bevy_ui_kit::tree::{TreeNode, TreeState, tree, visible_rows};
use bevy_ui_kit::virtual_list::{RowInfo, VirtualOptions, scroll_to_index, virtual_list};
use bevy_ui_core::tokens::{Theme, Tokens};

const W: f32 = 300.0;
const H: f32 = 200.0;
const ROW: f32 = 20.0;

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
            tokens: Tokens::for_theme(Theme::Dark, false),
        }
    }

    fn frame<R>(
        &mut self,
        events: Vec<Event>,
        mut f: impl FnMut(&mut egui::Ui, &Tokens) -> R,
    ) -> (egui::FullOutput, R) {
        self.time += 0.1;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(W, H),
            )),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        let mut r = None;
        let tokens = self.tokens.clone();
        let out = self.ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    r = Some(f(ui, &tokens));
                });
        });
        (out, r.unwrap())
    }
}

fn key(k: Key) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

struct Nodes(HashMap<accesskit::NodeId, accesskit::Node>);

impl Nodes {
    fn of(out: &egui::FullOutput) -> Nodes {
        let u = out
            .platform_output
            .accesskit_update
            .as_ref()
            .expect("accesskit tree update");
        Nodes(u.nodes.iter().cloned().collect())
    }
    fn with_role(&self, role: accesskit::Role) -> Vec<(accesskit::NodeId, &accesskit::Node)> {
        let mut v: Vec<_> = self
            .0
            .iter()
            .filter(|(_, n)| n.role() == role)
            .map(|(i, n)| (*i, n))
            .collect();
        v.sort_by(|a, b| {
            let ay = a.1.bounds().map_or(0.0, |r| r.y0);
            let by = b.1.bounds().map_or(0.0, |r| r.y0);
            ay.partial_cmp(&by).unwrap()
        });
        v
    }
    fn one(&self, role: accesskit::Role) -> (accesskit::NodeId, &accesskit::Node) {
        let v = self.with_role(role);
        assert_eq!(v.len(), 1, "expected one {role:?}, got {}", v.len());
        v[0]
    }
}

fn labels(n: usize) -> impl Fn(usize) -> RowInfo {
    move |i| {
        assert!(i < n, "info asked for row {i} of {n}");
        RowInfo::new(format!("Item {i}")).copyable()
    }
}

fn show_virtual(
    h: &mut Harness,
    st: &mut ListState,
    count: usize,
    events: Vec<Event>,
) -> (egui::FullOutput, bevy_ui_kit::virtual_list::ListOutput) {
    h.frame(events, |ui, t| {
        let opts = VirtualOptions {
            name: "Things",
            row_height: ROW,
            count,
            reduced_motion: true,
            ..Default::default()
        };
        virtual_list(ui, "vl", t, st, &opts, labels(count), |ui, rc| {
            ui.painter().text(
                rc.rect.left_center(),
                egui::Align2::LEFT_CENTER,
                format!("Item {}", rc.index),
                egui::FontId::proportional(13.0),
                egui::Color32::WHITE,
            );
        })
    })
}

/// Run one frame to learn the list id, focus it, and run another so the focus is live.
fn focused(h: &mut Harness, st: &mut ListState, count: usize) {
    let (_, o) = show_virtual(h, st, count, vec![]);
    h.ctx.memory_mut(|m| m.request_focus(o.id));
    let (_, o) = show_virtual(h, st, count, vec![]);
    assert!(o.has_focus, "list took focus");
}

#[test]
fn accesskit_roles_set_size_position_and_selected() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    st.select(2, None);
    let (out, o) = show_virtual(&mut h, &mut st, 5, vec![]);
    let nodes = Nodes::of(&out);
    let (list_id, list_node) = nodes.one(accesskit::Role::List);
    assert_eq!(list_node.label(), Some("Things"));
    let rows = nodes.with_role(accesskit::Role::ListItem);
    assert_eq!(rows.len(), 5);
    for (i, (id, n)) in rows.iter().enumerate() {
        assert_eq!(n.size_of_set(), Some(5), "row {i}");
        assert_eq!(n.position_in_set(), Some(i + 1), "row {i}");
        assert_eq!(n.label(), Some(format!("Item {i}").as_str()));
        assert_eq!(n.is_selected(), Some(i == 2), "row {i} selected");
        if i == 2 {
            assert_eq!(list_node.active_descendant(), Some(*id));
        }
    }
    assert_eq!(o.id.value(), list_id.0);
    // Rows hang under the list.
    for (id, _) in &rows {
        assert!(
            list_node.children().contains(id),
            "row is a child of the list"
        );
    }
}

#[test]
fn keyboard_moves_the_selection_at_the_boundaries() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    focused(&mut h, &mut st, 100);
    assert_eq!(st.selected, None);
    show_virtual(&mut h, &mut st, 100, vec![key(Key::ArrowDown)]);
    assert_eq!(st.selected, Some(0));
    show_virtual(&mut h, &mut st, 100, vec![key(Key::ArrowUp)]);
    assert_eq!(st.selected, Some(0), "no wrap at the top");
    show_virtual(
        &mut h,
        &mut st,
        100,
        vec![key(Key::ArrowDown), key(Key::ArrowDown)],
    );
    assert_eq!(st.selected, Some(2));
    show_virtual(&mut h, &mut st, 100, vec![key(Key::PageDown)]);
    assert_eq!(
        st.selected,
        Some(12),
        "a 200 point viewport of 20 point rows pages by 10"
    );
    show_virtual(&mut h, &mut st, 100, vec![key(Key::End)]);
    assert_eq!(st.selected, Some(99));
    // The selected row was scrolled into view.
    let (_, o) = show_virtual(&mut h, &mut st, 100, vec![]);
    assert!(o.range.contains(&99), "{:?}", o.range);
    show_virtual(&mut h, &mut st, 100, vec![key(Key::ArrowDown)]);
    assert_eq!(st.selected, Some(99), "no wrap at the end");
    show_virtual(&mut h, &mut st, 100, vec![key(Key::Home)]);
    assert_eq!(st.selected, Some(0));
    let (_, o) = show_virtual(&mut h, &mut st, 100, vec![]);
    assert_eq!(o.range.start, 0);
}

#[test]
fn zero_one_and_shrinking_lists() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    focused(&mut h, &mut st, 0);
    let (out, o) = show_virtual(&mut h, &mut st, 0, vec![key(Key::ArrowDown), key(Key::End)]);
    assert_eq!(st.selected, None);
    assert!(o.range.is_empty());
    assert!(
        Nodes::of(&out)
            .with_role(accesskit::Role::ListItem)
            .is_empty()
    );
    // One row.
    show_virtual(
        &mut h,
        &mut st,
        1,
        vec![key(Key::ArrowDown), key(Key::ArrowDown), key(Key::End)],
    );
    assert_eq!(st.selected, Some(0));
    // The list shrinks under a selection that is now past the end.
    st.selected = Some(50);
    show_virtual(&mut h, &mut st, 10, vec![]);
    assert_eq!(st.selected, Some(9));
    show_virtual(&mut h, &mut st, 0, vec![]);
    assert_eq!(st.selected, None);
}

#[test]
fn ten_thousand_rows_build_only_the_visible_ones() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    let built = std::cell::Cell::new(0usize);
    let n = 10_000;
    let (out, o) = h.frame(vec![], |ui, t| {
        let opts = VirtualOptions {
            name: "Big",
            row_height: ROW,
            count: n,
            ..Default::default()
        };
        virtual_list(
            ui,
            "big",
            t,
            &mut st,
            &opts,
            |i| {
                assert!(i < n);
                RowInfo::new(format!("Item {i}"))
            },
            |ui, rc| {
                built.set(built.get() + 1);
                ui.painter().text(
                    rc.rect.left_center(),
                    egui::Align2::LEFT_CENTER,
                    format!("Item {}", rc.index),
                    egui::FontId::proportional(13.0),
                    egui::Color32::WHITE,
                );
            },
        )
    });
    let visible = (H / ROW).ceil() as usize;
    assert!(
        built.get() <= visible + 1,
        "built {} rows for {visible} visible",
        built.get()
    );
    assert_eq!(built.get(), o.range.len());
    assert_eq!(st.rows_built, o.range.len());
    let nodes = Nodes::of(&out);
    let items = nodes.with_role(accesskit::Role::ListItem);
    assert_eq!(items.len(), o.range.len());
    // The reader is still told about all 10,000.
    assert_eq!(items[0].1.size_of_set(), Some(n));
    // Shapes are bounded by visible rows: a fill, a stroke at most and the text, plus the chrome.
    assert!(
        out.shapes.len() <= (visible + 1) * 4 + 8,
        "{} shapes",
        out.shapes.len()
    );
}

#[test]
fn scroll_to_index_and_wheel() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    show_virtual(&mut h, &mut st, 10_000, vec![]);
    scroll_to_index(&mut st, 5_000, ROW);
    let (_, o) = show_virtual(&mut h, &mut st, 10_000, vec![]);
    assert!(o.range.contains(&5_000), "{:?}", o.range);
    // Wheel with the pointer over the list; reduced motion applies the raw delta at once and keeps no inertia.
    let before = st.scroll.model.offset;
    let ev = vec![
        Event::PointerMoved(egui::pos2(50.0, 50.0)),
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -60.0),
            modifiers: Modifiers::NONE,
        },
    ];
    show_virtual(&mut h, &mut st, 10_000, ev);
    assert_eq!(st.scroll.model.offset, before + 60.0);
    assert_eq!(st.scroll.velocity, 0.0, "no inertia under reduced motion");
    // The wheel does nothing with the pointer elsewhere.
    let before = st.scroll.model.offset;
    let ev = vec![
        Event::PointerMoved(egui::pos2(W + 100.0, 50.0)),
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -60.0),
            modifiers: Modifiers::NONE,
        },
    ];
    show_virtual(&mut h, &mut st, 10_000, ev);
    assert_eq!(st.scroll.model.offset, before);
}

#[test]
fn click_selects_and_takes_focus() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    show_virtual(&mut h, &mut st, 50, vec![]);
    let p = egui::pos2(40.0, ROW * 3.0 + 5.0);
    let btn = |pressed| Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    show_virtual(&mut h, &mut st, 50, vec![Event::PointerMoved(p)]);
    show_virtual(&mut h, &mut st, 50, vec![btn(true)]);
    let (_, o) = show_virtual(&mut h, &mut st, 50, vec![btn(false)]);
    assert_eq!(st.selected, Some(3));
    assert_eq!(o.clicked, Some(3));
    let (_, o) = show_virtual(&mut h, &mut st, 50, vec![]);
    assert!(o.has_focus);
}

#[test]
fn type_ahead_selects_by_prefix() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    let names = ["Alpha", "Beta", "Bravo", "Charlie"];
    let run = |h: &mut Harness, st: &mut ListState, ev: Vec<Event>| {
        h.frame(ev, |ui, t| {
            let opts = VirtualOptions {
                name: "Names",
                row_height: ROW,
                count: 4,
                ..Default::default()
            };
            virtual_list(
                ui,
                "ta",
                t,
                st,
                &opts,
                |i| RowInfo::new(names[i]),
                |_, _| {},
            )
        })
        .1
    };
    let o = run(&mut h, &mut st, vec![]);
    h.ctx.memory_mut(|m| m.request_focus(o.id));
    run(&mut h, &mut st, vec![]);
    run(&mut h, &mut st, vec![Event::Text("c".into())]);
    assert_eq!(st.selected, Some(3));
    h.time += 5.0; // past the type-ahead timeout: a new prefix
    run(&mut h, &mut st, vec![Event::Text("b".into())]);
    assert_eq!(st.selected, Some(1));
    run(&mut h, &mut st, vec![Event::Text("b".into())]);
    assert_eq!(
        st.selected,
        Some(2),
        "the same letter again moves to the next match"
    );
}

#[test]
fn ctrl_c_copies_the_focused_rows_text() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    focused(&mut h, &mut st, 10);
    show_virtual(
        &mut h,
        &mut st,
        10,
        vec![key(Key::ArrowDown), key(Key::ArrowDown)],
    );
    let copies = |out: &egui::FullOutput| -> Vec<String> {
        out.platform_output
            .commands
            .iter()
            .filter_map(|c| match c {
                egui::OutputCommand::CopyText(t) => Some(t.clone()),
                _ => None,
            })
            .collect()
    };
    // The integration's copy event.
    let (out, o) = show_virtual(&mut h, &mut st, 10, vec![Event::Copy]);
    assert_eq!(copies(&out), vec!["Item 1".to_string()]);
    assert_eq!(o.copied.as_deref(), Some("Item 1"));
    // The raw key chord, with no copy event.
    let chord = Event::Key {
        key: Key::C,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    let (out, _) = show_virtual(&mut h, &mut st, 10, vec![chord]);
    assert_eq!(copies(&out), vec!["Item 1".to_string()]);
    // Nothing is copied by a list that does not have focus.
    h.ctx.memory_mut(|m| m.surrender_focus(egui::Id::NULL));
    let id = o.id;
    h.ctx.memory_mut(|m| m.surrender_focus(id));
    let (out, _) = show_virtual(&mut h, &mut st, 10, vec![Event::Copy]);
    assert!(copies(&out).is_empty());
}

#[test]
fn a_row_that_is_not_copyable_copies_nothing() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    let run = |h: &mut Harness, st: &mut ListState, ev: Vec<Event>| {
        h.frame(ev, |ui, t| {
            let opts = VirtualOptions {
                name: "L",
                row_height: ROW,
                count: 3,
                ..Default::default()
            };
            virtual_list(
                ui,
                "nc",
                t,
                st,
                &opts,
                |i| {
                    if i == 0 {
                        RowInfo::new("plain")
                    } else {
                        RowInfo::new("copyable").copyable()
                    }
                },
                |_, _| {},
            )
        })
    };
    let (_, o) = run(&mut h, &mut st, vec![]);
    h.ctx.memory_mut(|m| m.request_focus(o.id));
    run(&mut h, &mut st, vec![key(Key::ArrowDown)]);
    assert_eq!(st.selected, Some(0));
    let (out, o) = run(&mut h, &mut st, vec![Event::Copy]);
    assert!(o.copied.is_none());
    assert!(
        out.platform_output
            .commands
            .iter()
            .all(|c| !matches!(c, egui::OutputCommand::CopyText(_)))
    );
}

#[test]
fn short_list_roles_and_enter_activates() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    let run = |h: &mut Harness, st: &mut ListState, ev: Vec<Event>| {
        h.frame(ev, |ui, t| {
            list(ui, "short", t, st, "Short", 3, ROW, labels(3), |_, _| {})
        })
    };
    let (_, o) = run(&mut h, &mut st, vec![]);
    h.ctx.memory_mut(|m| m.request_focus(o.id));
    run(&mut h, &mut st, vec![]);
    run(&mut h, &mut st, vec![key(Key::ArrowDown)]);
    let (out, o) = run(&mut h, &mut st, vec![key(Key::Enter)]);
    assert_eq!(o.activated, Some(0));
    let nodes = Nodes::of(&out);
    assert_eq!(nodes.with_role(accesskit::Role::ListItem).len(), 3);
    assert_eq!(
        o.rect.height(),
        3.0 * ROW,
        "a short list is as tall as its rows"
    );
}

#[test]
fn selection_stays_on_the_same_item_when_rows_move() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    let data = std::cell::RefCell::new(vec![10u64, 20, 30]);
    let run = |h: &mut Harness, st: &mut ListState| {
        let d = data.borrow().clone();
        st.reconcile(d.len(), |i| d[i]);
        h.frame(vec![], |ui, t| {
            let opts = VirtualOptions {
                name: "L",
                row_height: ROW,
                count: d.len(),
                ..Default::default()
            };
            virtual_list(
                ui,
                "st",
                t,
                st,
                &opts,
                |i| RowInfo::new(format!("k{}", d[i])),
                |_, _| {},
            )
        })
        .0
    };
    st.select(1, Some(20));
    run(&mut h, &mut st);
    data.borrow_mut().insert(0, 5);
    let out = run(&mut h, &mut st);
    let nodes = Nodes::of(&out);
    let sel: Vec<_> = nodes
        .with_role(accesskit::Role::ListItem)
        .into_iter()
        .filter(|(_, n)| n.is_selected() == Some(true))
        .collect();
    assert_eq!(sel.len(), 1);
    assert_eq!(sel[0].1.label(), Some("k20"));
}

// ---- tree ----

fn node(key: u64, level: usize, kids: bool) -> TreeNode {
    TreeNode {
        key,
        level,
        label: format!("node {key}"),
        has_children: kids,
    }
}

fn sample() -> Vec<TreeNode> {
    vec![
        node(1, 0, true),
        node(2, 1, true),
        node(3, 2, false),
        node(4, 1, false),
        node(5, 0, false),
    ]
}

fn show_tree(
    h: &mut Harness,
    st: &mut TreeState,
    nodes: &[TreeNode],
    ev: Vec<Event>,
) -> (egui::FullOutput, bevy_ui_kit::tree::TreeOutput) {
    h.frame(ev, |ui, t| {
        tree(
            ui,
            "tree",
            t,
            st,
            "Files",
            nodes,
            ROW,
            true,
            |_, _, _, _| {},
        )
    })
}

#[test]
fn tree_roles_levels_and_expanded_state() {
    let mut h = Harness::new();
    let mut st = TreeState::default();
    let nodes = sample();
    st.expanded.insert(1);
    let (out, _) = show_tree(&mut h, &mut st, &nodes, vec![]);
    let n = Nodes::of(&out);
    let (_, t) = n.one(accesskit::Role::Tree);
    assert_eq!(t.label(), Some("Files"));
    let rows = n.with_role(accesskit::Role::TreeItem);
    assert_eq!(rows.len(), 4, "node 3 is under the closed node 2");
    let by = |label: &str| {
        rows.iter()
            .find(|(_, r)| r.label() == Some(label))
            .unwrap()
            .1
    };
    assert_eq!(by("node 1").level(), Some(1));
    assert_eq!(by("node 1").is_expanded(), Some(true));
    assert_eq!(by("node 2").level(), Some(2));
    assert_eq!(by("node 2").is_expanded(), Some(false));
    assert_eq!(
        by("node 4").is_expanded(),
        None,
        "a leaf has no expanded state"
    );
    // Set size and position count siblings.
    assert_eq!(
        (by("node 2").size_of_set(), by("node 2").position_in_set()),
        (Some(2), Some(1))
    );
    assert_eq!(
        (by("node 4").size_of_set(), by("node 4").position_in_set()),
        (Some(2), Some(2))
    );
    assert_eq!(
        (by("node 5").size_of_set(), by("node 5").position_in_set()),
        (Some(2), Some(2))
    );
}

#[test]
fn tree_keys_expand_collapse_and_walk() {
    let mut h = Harness::new();
    let mut st = TreeState::default();
    let nodes = sample();
    let (_, o) = show_tree(&mut h, &mut st, &nodes, vec![]);
    h.ctx.memory_mut(|m| m.request_focus(o.list.id));
    show_tree(&mut h, &mut st, &nodes, vec![]);
    show_tree(&mut h, &mut st, &nodes, vec![key(Key::ArrowDown)]);
    assert_eq!(st.list.selected, Some(0));
    // Right opens node 1; right again steps into node 2.
    let (_, o) = show_tree(&mut h, &mut st, &nodes, vec![key(Key::ArrowRight)]);
    assert_eq!(o.toggled, Some((1, true)));
    assert!(st.expanded.contains(&1));
    show_tree(&mut h, &mut st, &nodes, vec![key(Key::ArrowRight)]);
    assert_eq!(st.list.selected, Some(1));
    // Right opens node 2, down walks into node 3, left climbs back to node 2, left closes it, left climbs to node 1.
    show_tree(&mut h, &mut st, &nodes, vec![key(Key::ArrowRight)]);
    show_tree(&mut h, &mut st, &nodes, vec![key(Key::ArrowDown)]);
    assert_eq!(
        nodes[visible_rows(&nodes, &st.expanded)[st.list.selected.unwrap()]].key,
        3
    );
    show_tree(&mut h, &mut st, &nodes, vec![key(Key::ArrowLeft)]);
    assert_eq!(st.list.selected, Some(1));
    show_tree(&mut h, &mut st, &nodes, vec![key(Key::ArrowLeft)]);
    assert!(!st.expanded.contains(&2));
    show_tree(&mut h, &mut st, &nodes, vec![key(Key::ArrowLeft)]);
    assert_eq!(st.list.selected, Some(0));
    // Left on node 1 closes it, and the selection stays on node 1.
    show_tree(&mut h, &mut st, &nodes, vec![key(Key::ArrowLeft)]);
    assert!(!st.expanded.contains(&1));
    assert_eq!(st.list.selected, Some(0));
    // Space toggles it open again.
    show_tree(&mut h, &mut st, &nodes, vec![key(Key::Space)]);
    assert!(st.expanded.contains(&1));
}

#[test]
fn tree_selection_follows_its_node_when_an_earlier_row_collapses() {
    let mut h = Harness::new();
    let mut st = TreeState::default();
    let nodes = sample();
    st.expanded.extend([1, 2]);
    st.list.select(4, Some(5)); // node 5, the last of five visible rows
    show_tree(&mut h, &mut st, &nodes, vec![]);
    // Collapse node 1 from the outside: node 5 is now the second visible row.
    st.expanded.remove(&1);
    let (out, _) = show_tree(&mut h, &mut st, &nodes, vec![]);
    assert_eq!(st.list.selected, Some(1));
    let n = Nodes::of(&out);
    let sel: Vec<_> = n
        .with_role(accesskit::Role::TreeItem)
        .into_iter()
        .filter(|(_, r)| r.is_selected() == Some(true))
        .collect();
    assert_eq!(sel.len(), 1);
    assert_eq!(sel[0].1.label(), Some("node 5"));
}

// ---- bench ----

/// Run with `cargo test --release -p bevy-ui-kit --test lists -- --ignored --nocapture`.
/// Layout and paint-shape build for a frame of a 10,000 row list, with `Context::run` (no tessellation, no GPU).
#[test]
#[ignore]
fn bench_ten_thousand_rows_under_four_ms() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    st.select(5_000, None);
    let frame = |h: &mut Harness, st: &mut ListState| {
        h.frame(vec![], |ui, t| {
            let opts = VirtualOptions {
                name: "Big",
                row_height: 28.0,
                count: 10_000,
                ..Default::default()
            };
            virtual_list(
                ui,
                "bench",
                t,
                st,
                &opts,
                |i| RowInfo::new(format!("Agent {i}")),
                |ui, rc| {
                    let p = ui.painter();
                    p.text(
                        rc.rect.left_center() + egui::vec2(8.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        format!("Agent {} on host-{}", rc.index, rc.index % 7),
                        egui::FontId::proportional(bevy_ui_core::tokens::type_scale::BODY),
                        egui::Color32::WHITE,
                    );
                    p.text(
                        rc.rect.right_center() - egui::vec2(8.0, 0.0),
                        egui::Align2::RIGHT_CENTER,
                        "12s",
                        egui::FontId::proportional(11.0),
                        egui::Color32::GRAY,
                    );
                },
            )
        })
    };
    // Warm the fonts and the galley cache, then scroll every frame so each frame lays out fresh rows.
    for _ in 0..3 {
        frame(&mut h, &mut st);
    }
    let n = 200;
    let t0 = Instant::now();
    let mut shapes = 0;
    for k in 0..n {
        st.scroll.model.offset = (k as f32 * 28.0 * 17.0) % (28.0 * 9_900.0);
        shapes = frame(&mut h, &mut st).0.shapes.len();
    }
    let per = t0.elapsed().as_secs_f64() * 1000.0 / n as f64;
    println!(
        "10,000 rows: {per:.3} ms per frame, {shapes} shapes, {} rows built",
        st.rows_built
    );
    assert!(per < 4.0, "{per:.3} ms per frame");
}

// ---------------------------------------------------------------- selection marks (defect 4)

use bevy_ui_kit::list::{row_marks, select_bar};
use bevy_ui_core::tokens::contrast;

/// Selected rows carry the fill and the accent bar and no outline; the outline is drawn only for focus (one 2 px accent ring) and,
/// where a fill alone is not enough, in High Contrast (`selection_border`). Hover is a fill only, and differs from selected.
#[test]
fn selected_rows_have_a_fill_and_a_bar_no_outline_and_hover_is_a_fill_only() {
    for theme in Theme::all() {
        let t = Tokens::for_theme(theme, false);
        let sel = row_marks(&t, true, false, false);
        let sel_focus = row_marks(&t, true, true, false);
        let hov = row_marks(&t, false, false, true);
        if theme == Theme::HighContrast {
            assert_eq!(sel.border, Some((1.0, t.selection_border)), "high contrast");
        } else {
            assert_eq!(
                sel.border,
                None,
                "{}: selection draws no outline",
                theme.id()
            );
        }
        // Focus is one ring, never an outline and a ring: a single border entry, the accent at 2 px, in every theme.
        assert_eq!(sel_focus.border, Some((2.0, t.accent)), "{}", theme.id());
        assert_eq!(sel.fill, Some(t.segment), "{}", theme.id());
        assert_eq!(sel.bar, Some(t.accent));
        assert_eq!(sel_focus.bar, Some(t.accent));
        assert_eq!(hov.border, None, "{}: hover has no border", theme.id());
        assert_eq!(hov.bar, None, "{}: hover has no bar", theme.id());
        assert_ne!(sel.fill, hov.fill, "{}", theme.id());
        // The token stays 3:1 on the sidebar ground (High Contrast draws it), and the bar reads at 3:1 on the selected fill.
        assert!(
            contrast(t.selection_border, t.dune) >= 3.0,
            "{} border on dune",
            theme.id()
        );
        assert!(
            contrast(t.accent, t.segment) >= 3.0,
            "{} bar on fill",
            theme.id()
        );
    }
}

/// The bar is the window sidebar's geometry: 3 px wide, 4 px in, and for a tall row the same rect as `scene::sidebar::select_bar`.
#[test]
fn the_selection_bar_matches_the_sidebar_geometry() {
    use bevy_ui_core::layout::Rect as SRect;
    let fill = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(200.0, 52.0));
    let ours = select_bar(fill);
    let theirs = bevy_ui_core::layout::select_bar(SRect {
        x: 10.0,
        y: 20.0,
        w: 200.0,
        h: 52.0,
    });
    assert_eq!(
        (ours.left(), ours.top(), ours.width(), ours.height()),
        (theirs.x, theirs.y, theirs.w, theirs.h)
    );
    // A 24 px kit row keeps a bar you can see (the sidebar's 10 px of room would leave 2 px).
    let row = select_bar(egui::Rect::from_min_size(
        egui::pos2(0.0, 0.0),
        egui::vec2(200.0, 22.0),
    ));
    assert_eq!(row.width(), 3.0);
    assert!(row.height() >= 8.0, "{}", row.height());
}

fn bar_drawn(shapes: &[egui::epaint::Shape], accent: egui::Color32) -> bool {
    use egui::epaint::Shape;
    shapes.iter().any(|s| match s {
        Shape::Rect(r) => r.fill == accent && (r.rect.width() - 3.0).abs() < 0.01,
        Shape::Vec(v) => bar_drawn(v, accent),
        _ => false,
    })
}

/// The list draws the bar for its selected row, and only one.
#[test]
fn a_list_draws_the_accent_bar_on_its_selected_row() {
    let mut h = Harness::new();
    let mut st = ListState::default();
    st.select(1, None);
    let mut shape_frame = None;
    for _ in 0..3 {
        let (out, _) = h.frame(vec![], |ui, t| {
            list(
                ui,
                "l",
                t,
                &mut st,
                "Rows",
                5,
                ROW,
                |i| RowInfo::new(format!("r{i}")),
                |_, _| {},
            );
        });
        shape_frame = Some(out);
    }
    let shapes: Vec<_> = shape_frame
        .unwrap()
        .shapes
        .into_iter()
        .map(|c| c.shape)
        .collect();
    let a = h.tokens.accent;
    assert!(bar_drawn(
        &shapes,
        egui::Color32::from_rgb(a[0], a[1], a[2])
    ));
}
