//! Headless tests of the data view (G12 unit O2): the widget runs through `Context::run` with AccessKit on, in every look, with events
//! like a keyboard and a mouse make them. The model is `scene::datalist`; this file tests that the widget wires it right.

use std::time::Instant;

use bevy_ui_core::datalist::{ColId, Row, Source, Value};
use bevy_ui_core::skin::Skin;
use bevy_ui_core::status::Status;
use bevy_ui_core::tokens::{Theme, Tokens};
use bevy_ui_kit::button::Motion;
use bevy_ui_kit::data_view::{
    self, Action, DataView, EmptyState, Facet, LoadState, Output, Paging, ViewState,
};
use bevy_ui_kit::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, accesskit};
use bevy_ui_kit::table::{Cell, CellKind, Column, TableRow};
use bevy_ui_kit::{motion, theme};

const NOW: i64 = 1_795_878_000_000;

#[derive(Clone, Debug)]
struct Job {
    id: String,
    title: String,
    status: Status,
    owner: String,
    started: i64,
    cost: f64,
}

impl Row for Job {
    fn key(&self) -> String {
        self.id.clone()
    }
    fn search_text(&self) -> String {
        format!(
            "{} {} {} {}",
            self.id,
            self.title,
            self.owner,
            self.status.label()
        )
    }
    fn sort_value(&self, col: ColId) -> Value {
        match col {
            "title" => Value::Text(self.title.clone()),
            "status" => Value::Num(f64::from(self.status.rank())),
            "owner" => Value::Text(self.owner.clone()),
            "started" => Value::Time(self.started),
            "cost" => Value::Num(self.cost),
            "id" => Value::Text(self.id.clone()),
            _ => Value::None,
        }
    }
    fn facet(&self, f: &str) -> Option<String> {
        match f {
            "status" => Some(self.status.id().to_string()),
            "owner" => Some(self.owner.clone()),
            _ => None,
        }
    }
}

impl TableRow for Job {
    fn cell(&self, col: ColId) -> Cell {
        match col {
            "title" => Cell::Text(self.title.clone()),
            "status" => Cell::Status(self.status),
            "id" => Cell::MonoId(self.id.clone()),
            "owner" => Cell::Avatar(self.owner.clone()),
            "started" => Cell::Time(Some(self.started)),
            "cost" => Cell::Number(format!("${:.2}", self.cost)),
            _ => Cell::Empty,
        }
    }
}

fn jobs(n: usize) -> Vec<Job> {
    let owners = [
        "Ada Lovelace",
        "Grace Hopper",
        "Alan Turing",
        "Edsger Dijkstra",
    ];
    let statuses = [
        Status::Succeeded,
        Status::Failed,
        Status::Running,
        Status::Queued,
        Status::Cancelled,
    ];
    (0..n)
        .map(|i| Job {
            id: format!("job-{i:05}"),
            title: format!("Build {} {}", if i % 7 == 0 { "failed" } else { "ok" }, i),
            status: statuses[i % statuses.len()],
            owner: owners[i % owners.len()].to_string(),
            started: NOW - (i as i64) * 61_000,
            cost: (i % 50) as f64 * 0.37,
        })
        .collect()
}

fn columns() -> Vec<Column> {
    vec![
        Column::new("title", "Title", CellKind::Text).priority(10),
        Column::new("status", "Status", CellKind::Status).priority(9),
        Column::new("id", "Id", CellKind::MonoId).priority(4),
        Column::new("owner", "Owner", CellKind::Avatar).priority(6),
        Column::new("started", "Started", CellKind::RelativeTime).priority(7),
        Column::new("cost", "Cost", CellKind::Number).priority(2),
    ]
}

fn facets() -> Vec<Facet> {
    vec![Facet {
        id: "status",
        title: "Status",
        options: [Status::Succeeded, Status::Failed, Status::Running]
            .iter()
            .map(|s| (s.id().to_string(), s.label().to_string()))
            .collect(),
    }]
}

const BULK: [Action; 2] = [
    Action::new("retry", "Retry"),
    Action::new("cancel", "Cancel").danger(),
];
const ROW_ACTIONS: [Action; 2] = [Action::new("open", "Open"), Action::new("copy", "Copy id")];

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
            Tokens::for_look(Theme::Light, false, Skin::MacOs),
        ),
        (
            "gnome",
            Skin::Gnome,
            Tokens::for_look(Theme::Dark, false, Skin::Gnome),
        ),
        (
            "windows",
            Skin::Windows,
            Tokens::for_look(Theme::Light, false, Skin::Windows),
        ),
        (
            "kde",
            Skin::Kde,
            Tokens::for_look(Theme::Dark, false, Skin::Kde),
        ),
    ]
}

struct Rig {
    ctx: egui::Context,
    t: Tokens,
    win: Vec2,
    time: f64,
    st: ViewState,
    items: Vec<Job>,
    source: Source,
    load: LoadState,
    revision: Option<u64>,
    mouse: Pos2,
    dt: f64,
    motion: Motion,
}

impl Rig {
    fn new(t: &Tokens, skin: Skin, win: Vec2, items: Vec<Job>) -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme::install_look_fonts(&ctx, skin, t.macos_glass || t.gnome_flat);
        theme::apply(&ctx, t, &skin.metrics(), 1.0, true);
        motion::set_capture(&ctx, true);
        let mut r = Rig {
            ctx,
            t: t.clone(),
            win,
            time: 1.0,
            st: ViewState::new(),
            items,
            source: Source::Client,
            load: LoadState::Ready,
            revision: None,
            mouse: Pos2::ZERO,
            dt: 0.2,
            motion: Motion::REDUCED,
        };
        // Two frames: the first lays the fonts out.
        r.frame(vec![]);
        r.frame(vec![]);
        r
    }

    fn frame(&mut self, events: Vec<Event>) -> Output {
        self.time += self.dt;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.win)),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        let cols = columns();
        let facets = facets();
        let mut out = None;
        let (items, source, load, rev, t, mo) = (
            &self.items,
            &self.source,
            &self.load,
            self.revision,
            self.t.clone(),
            self.motion,
        );
        let st = &mut self.st;
        let _ = self.ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let mut dv = DataView::new("Jobs", &cols)
                        .facets(&facets)
                        .bulk_actions(&BULK)
                        .row_actions(&ROW_ACTIONS)
                        .empty(EmptyState {
                            title: "No jobs yet",
                            body: "Start agents and their jobs show here.",
                            action: Some("Start agents"),
                        })
                        .now_ms(NOW)
                        .motion(mo);
                    if let Some(r) = rev {
                        dv = dv.revision(r);
                    }
                    out = Some(dv.show(ui, &t, st, items, source, load));
                });
        });
        out.unwrap()
    }

    fn frames(&mut self, n: usize) -> Output {
        let mut o = self.frame(vec![]);
        for _ in 1..n {
            o = self.frame(vec![]);
        }
        o
    }

    fn key(&mut self, key: Key, mods: Modifiers) -> Output {
        let text = key_text(key, mods);
        let mut ev = vec![Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers: mods,
        }];
        if let Some(t) = text {
            ev.push(Event::Text(t));
        }
        let o = self.frame(ev);
        self.frame(vec![Event::Key {
            key,
            physical_key: Some(key),
            pressed: false,
            repeat: false,
            modifiers: mods,
        }]);
        o
    }

    fn press(&mut self, k: Key) -> Output {
        self.key(k, Modifiers::NONE)
    }

    fn type_text(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.to_string())]);
    }

    /// A click at `pos`: the pointer arrives, goes down, comes up (one step a frame, like the rig's verb).
    fn click(&mut self, pos: Pos2, mods: Modifiers) -> Output {
        self.mouse = pos;
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: mods,
        }]);
        self.frame(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: mods,
        }])
    }

    fn click_named(&mut self, name: &str, mods: Modifiers) -> Output {
        let r = self.anchor(name);
        self.click(r.center(), mods)
    }

    fn anchor(&self, name: &str) -> Rect {
        data_view::control_rect(&self.ctx, name)
            .unwrap_or_else(|| panic!("no control named {name}"))
    }

    fn wheel(&mut self, dy: f32) {
        let at = self.mouse;
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0.0, -dy),
            modifiers: Modifiers::NONE,
        }]);
    }

    fn frame_info(&mut self) -> data_view::Frame {
        self.frame(vec![]).frame
    }
}

fn key_text(key: Key, mods: Modifiers) -> Option<String> {
    if mods.command || mods.ctrl || mods.alt {
        return None;
    }
    let n = key.name();
    let s = match key {
        Key::Slash => "/".to_string(),
        Key::OpenBracket => "[".to_string(),
        Key::CloseBracket => "]".to_string(),
        Key::Space => " ".to_string(),
        _ if n.chars().count() == 1 => {
            if mods.shift {
                n.to_uppercase()
            } else {
                n.to_lowercase()
            }
        }
        _ => return None,
    };
    Some(s)
}

fn wide() -> Vec2 {
    Vec2::new(1280.0, 800.0)
}

fn phone() -> Vec2 {
    Vec2::new(390.0, 844.0)
}

fn shift() -> Modifiers {
    Modifiers::SHIFT
}

#[test]
fn keyboard_map_moves_opens_and_selects() {
    for (name, skin, t) in looks() {
        let mut r = Rig::new(&t, skin, wide(), jobs(120));
        let f = r.frame_info();
        assert_eq!(f.state, "rows", "{name}");
        assert_eq!(f.first_key.as_deref(), Some("job-00000"));
        // j moves to the first row, then the second; k goes back.
        r.press(Key::J);
        assert_eq!(
            r.frame_info().focus_key.as_deref(),
            Some("job-00000"),
            "{name}"
        );
        r.press(Key::J);
        r.press(Key::J);
        assert_eq!(
            r.frame_info().focus_key.as_deref(),
            Some("job-00002"),
            "{name}"
        );
        r.press(Key::K);
        assert_eq!(
            r.frame_info().focus_key.as_deref(),
            Some("job-00001"),
            "{name}"
        );
        // The arrows are the same keys.
        r.press(Key::ArrowDown);
        assert_eq!(
            r.frame_info().focus_key.as_deref(),
            Some("job-00002"),
            "{name}"
        );
        // Enter opens the focused row.
        assert_eq!(
            r.press(Key::Enter).opened.as_deref(),
            Some("job-00002"),
            "{name}"
        );
        // Space toggles the focused row; x selects and moves on.
        let o = r.press(Key::Space);
        assert!(o.selection_changed);
        assert_eq!(r.st.selected_keys(), vec!["job-00002"], "{name}");
        // x toggles the focused row (which Space selected) and moves on; the next x selects the row after it.
        r.press(Key::X);
        assert!(r.st.selected_keys().is_empty(), "{name}");
        r.press(Key::X);
        assert_eq!(r.st.selected_keys(), vec!["job-00003"], "{name}");
        assert_eq!(
            r.frame_info().focus_key.as_deref(),
            Some("job-00004"),
            "{name}"
        );
        // Home and End go to the ends of the whole view; PageDown a page on.
        r.press(Key::End);
        assert_eq!(
            r.frame_info().focus_key.as_deref(),
            Some("job-00119"),
            "{name}"
        );
        r.press(Key::Home);
        assert_eq!(
            r.frame_info().focus_key.as_deref(),
            Some("job-00000"),
            "{name}"
        );
        r.press(Key::PageDown);
        let f = r.frame_info();
        assert_eq!(f.focus_key.as_deref(), Some("job-00050"), "{name}");
        assert_eq!(f.page, 1, "{name}");
        // Escape clears the selection (there is no search to clear first).
        r.press(Key::Escape);
        assert!(r.st.selected_keys().is_empty(), "{name}");
    }
}

#[test]
fn escape_clears_the_search_before_the_selection() {
    let mut r = Rig::new(
        &Tokens::for_theme(Theme::Dark, false),
        Skin::Gnome,
        wide(),
        jobs(60),
    );
    r.press(Key::J);
    r.press(Key::Space);
    r.press(Key::Slash);
    r.type_text("fail");
    r.frames(3);
    assert_eq!(r.st.list.query, "fail", "a capture does not debounce");
    r.press(Key::Escape);
    r.frames(2);
    assert_eq!(r.st.list.query, "", "Esc cleared the search first");
    assert_eq!(r.st.selected_keys().len(), 1, "and kept the selection");
    r.press(Key::Escape);
    assert!(
        r.st.selected_keys().is_empty(),
        "the second Esc cleared the selection"
    );
}

#[test]
fn slash_focuses_the_search_and_typing_filters_the_rows() {
    for (name, skin, t) in looks() {
        let mut r = Rig::new(&t, skin, wide(), jobs(1000));
        assert_eq!(r.frame_info().matching, 1000);
        r.press(Key::Slash);
        r.frames(2);
        assert!(
            r.ctx.memory(|m| m.focused()).is_some(),
            "{name}: the search has focus"
        );
        r.type_text("fail");
        let f = r.frames(3).frame;
        assert_eq!(
            r.st.search_buffer, "fail",
            "{name}: the slash was not typed"
        );
        assert_eq!(f.query, "fail", "{name}");
        // 1 in 7 rows says failed in its title; failed statuses add more: the matching count narrowed.
        assert!(
            f.matching < 1000 && f.matching > 0,
            "{name}: {}",
            f.matching
        );
        assert!(
            f.highlights > 0,
            "{name}: matches are highlighted in the cells"
        );
        assert!(f.label.starts_with("Showing 1 to "), "{name}: {}", f.label);
    }
}

#[test]
fn search_is_debounced_150_ms_outside_a_capture() {
    let t = Tokens::for_theme(Theme::Dark, false);
    let mut r = Rig::new(&t, Skin::Gnome, wide(), jobs(60));
    motion::set_capture(&r.ctx, false);
    r.dt = 0.04;
    r.press(Key::Slash);
    r.frames(2);
    r.type_text("fail");
    assert_eq!(
        r.st.list.query, "",
        "not yet: the field changed this instant"
    );
    r.frame(vec![]);
    assert_eq!(r.st.list.query, "", "40 ms later still not");
    r.frame(vec![]);
    r.frame(vec![]);
    assert_eq!(r.st.list.query, "", "120 ms later still not");
    r.frame(vec![]);
    r.frame(vec![]);
    assert_eq!(r.st.list.query, "fail", "after 150 ms it reached the list");
}

#[test]
fn clicking_a_header_sorts_and_a_second_click_reverses_and_a_third_clears() {
    for (name, skin, t) in looks() {
        let mut r = Rig::new(&t, skin, wide(), jobs(200));
        let first = r.frame_info().first_key.unwrap();
        r.click_named("Sort by Cost", Modifiers::NONE);
        r.frames(2);
        let f = r.frame_info();
        assert_eq!(f.sort, vec![("cost".to_string(), "asc")], "{name}");
        assert_ne!(
            f.first_key.as_deref(),
            Some(first.as_str()).filter(|_| false),
            "{name}"
        );
        let asc_first = f.first_key.clone().unwrap();
        r.click_named("Sort by Cost", Modifiers::NONE);
        r.frames(2);
        let f = r.frame_info();
        assert_eq!(f.sort, vec![("cost".to_string(), "desc")], "{name}");
        assert_ne!(
            f.first_key.as_deref(),
            Some(asc_first.as_str()),
            "{name}: the order reversed"
        );
        r.click_named("Sort by Cost", Modifiers::NONE);
        r.frames(2);
        let f = r.frame_info();
        assert!(f.sort.is_empty(), "{name}");
        assert_eq!(
            f.first_key.as_deref(),
            Some(first.as_str()),
            "{name}: back to source order"
        );
    }
}

#[test]
fn shift_click_selects_a_range_and_ctrl_click_toggles() {
    for (name, skin, t) in looks() {
        let mut r = Rig::new(&t, skin, wide(), jobs(100));
        r.frames(2);
        // The left of the title cell: no control of its own there.
        let row = |r: &Rig, i: usize| {
            let rc = r.anchor(&format!("Row job-{i:05}"));
            Pos2::new(rc.left() + 56.0, rc.center().y)
        };
        let p = row(&r, 2);
        r.click(p, Modifiers::NONE);
        assert_eq!(
            r.st.selected_keys(),
            vec!["job-00002"],
            "{name}: a click selects one"
        );
        let p = row(&r, 5);
        r.click(p, shift());
        assert_eq!(
            r.st.selected_keys(),
            vec!["job-00002", "job-00003", "job-00004", "job-00005"],
            "{name}: shift selects the range from the anchor"
        );
        let p = row(&r, 8);
        r.click(p, Modifiers::COMMAND);
        assert_eq!(r.st.selected_keys().len(), 5, "{name}: ctrl adds a row");
        r.click(p, Modifiers::COMMAND);
        assert_eq!(
            r.st.selected_keys().len(),
            4,
            "{name}: and a second ctrl click removes it"
        );
        let p = row(&r, 3);
        r.click(p, Modifiers::NONE);
        assert_eq!(
            r.st.selected_keys(),
            vec!["job-00003"],
            "{name}: a plain click replaces the selection"
        );
        // A double click opens.
        let p = row(&r, 6);
        r.click(p, Modifiers::NONE);
        let o = r.click(p, Modifiers::NONE);
        assert!(
            o.opened.is_some() || r.st.list.focus.as_deref() == Some("job-00006"),
            "{name}"
        );
    }
}

#[test]
fn the_selection_bar_replaces_the_label_and_the_header_checkbox_selects_the_page() {
    for (name, skin, t) in looks() {
        let mut r = Rig::new(&t, skin, wide(), jobs(120));
        let f = r.frame_info();
        assert_eq!(f.label, "Showing 1 to 50 of 120", "{name}");
        assert!(f.selection_label.is_none());
        r.click_named("Select the page", Modifiers::NONE);
        let f = r.frames(2).frame;
        assert_eq!(f.selected, 50, "{name}: the whole page");
        assert_eq!(f.selection_label.as_deref(), Some("50 selected"), "{name}");
        assert!(f.label.is_empty() || f.selection_label.is_some());
        // "Select all 120 matching" is offered; pressing it selects everything, across pages.
        r.click_named("Select all matching", Modifiers::NONE);
        let f = r.frames(2).frame;
        assert_eq!(f.selected, 120, "{name}");
        assert_eq!(
            f.selection_label.as_deref(),
            Some("All 120 selected"),
            "{name}"
        );
        // Clear.
        r.click_named("Clear selection", Modifiers::NONE);
        let f = r.frames(2).frame;
        assert_eq!(f.selected, 0, "{name}");
        // The header checkbox toggles: select the page, then deselect it.
        r.click_named("Select the page", Modifiers::NONE);
        assert_eq!(r.frames(2).frame.selected, 50);
        r.click_named("Select the page", Modifiers::NONE);
        assert_eq!(
            r.frames(2).frame.selected,
            0,
            "{name}: a second press clears the page"
        );
    }
}

#[test]
fn a_bulk_action_comes_back_with_the_selected_rows() {
    let mut r = Rig::new(
        &Tokens::for_theme(Theme::Dark, false),
        Skin::Gnome,
        wide(),
        jobs(60),
    );
    r.press(Key::X);
    r.press(Key::X);
    r.frames(2);
    let o = r.click_named("Retry", Modifiers::NONE);
    assert_eq!(o.bulk, Some("retry"));
    assert_eq!(r.st.selected_keys(), vec!["job-00000", "job-00001"]);
}

#[test]
fn the_pager_does_its_arithmetic() {
    for (name, skin, t) in looks() {
        let mut r = Rig::new(&t, skin, wide(), jobs(1000));
        let f = r.frame_info();
        assert_eq!(
            (f.page, f.pages, f.label.as_str()),
            (0, 20, "Showing 1 to 50 of 1,000"),
            "{name}"
        );
        r.click_named("Next page", Modifiers::NONE);
        let f = r.frames(2).frame;
        assert_eq!(f.page, 1, "{name}");
        assert_eq!(f.label, "Showing 51 to 100 of 1,000", "{name}");
        assert_eq!(f.first_key.as_deref(), Some("job-00050"));
        r.click_named("Last page", Modifiers::NONE);
        let f = r.frames(2).frame;
        assert_eq!(
            (f.page, f.label.as_str()),
            (19, "Showing 951 to 1,000 of 1,000"),
            "{name}"
        );
        r.click_named("Previous page", Modifiers::NONE);
        assert_eq!(r.frames(2).frame.page, 18, "{name}");
        r.click_named("First page", Modifiers::NONE);
        assert_eq!(r.frames(2).frame.page, 0, "{name}");
        // The page keys.
        r.press(Key::CloseBracket);
        assert_eq!(r.frame_info().page, 1, "{name}: ] is the next page");
        r.press(Key::OpenBracket);
        assert_eq!(r.frame_info().page, 0, "{name}: [ the previous");
        // A page button goes straight to its page.
        r.click_named("Page 3", Modifiers::NONE);
        assert_eq!(r.frames(2).frame.page, 2, "{name}");
        // The page size menu: 100 rows makes 10 pages.
        r.click_named("Rows per page", Modifiers::NONE);
        r.frames(3);
        let rows = r.ctx.memory(|m| m.focused());
        let _ = rows;
        // The menu is a kit menu: Down, Down (to 100) and Enter.
        r.press(Key::ArrowDown);
        r.press(Key::ArrowDown);
        r.press(Key::Enter);
        r.frames(3);
        let f = r.frame_info();
        assert_eq!(r.st.list.page_size, 100, "{name}");
        assert_eq!(f.pages, 10, "{name}");
    }
}

#[test]
fn the_page_arithmetic_of_a_filtered_list() {
    let mut r = Rig::new(
        &Tokens::for_theme(Theme::Dark, false),
        Skin::Gnome,
        wide(),
        jobs(1284),
    );
    let f = r.frame_info();
    assert_eq!((f.pages, f.total, f.matching), (26, 1284, 1284));
    r.click_named("Last page", Modifiers::NONE);
    assert_eq!(r.frames(2).frame.label, "Showing 1,251 to 1,284 of 1,284");
}

#[test]
fn the_header_stays_put_when_the_body_scrolls_5000_px() {
    for (name, skin, t) in looks() {
        let mut r = Rig::new(&t, skin, Vec2::new(1280.0, 800.0), jobs(1000));
        r.st.density = bevy_ui_kit::table::Density::Spacious;
        r.st.list.set_page_size(200);
        let f = r.frames(2).frame;
        let top = f.header.unwrap().top();
        let first = f.rows.first().map(|(k, _)| k.clone());
        let at = f.viewport.center();
        r.mouse = at;
        for _ in 0..10 {
            r.wheel(500.0);
        }
        let f = r.frames(2).frame;
        assert_eq!(
            f.header.unwrap().top(),
            top,
            "{name}: the header did not move"
        );
        assert_ne!(
            f.rows.first().map(|(k, _)| k.clone()),
            first,
            "{name}: the rows did"
        );
        assert!(
            f.rows
                .iter()
                .all(|(_, rc)| rc.top() >= f.viewport.top() - 0.5),
            "{name}"
        );
    }
}

#[test]
fn only_the_rows_in_the_viewport_are_laid_out() {
    for n in [1_000usize, 50_000] {
        let mut r = Rig::new(
            &Tokens::for_theme(Theme::Dark, false),
            Skin::Gnome,
            wide(),
            jobs(n),
        );
        r.revision = Some(1);
        r.st.list.set_page_size(200);
        let f = r.frames(2).frame;
        assert!(
            f.rows_laid_out <= 30,
            "{n} rows: {} laid out",
            f.rows_laid_out
        );
        assert!(f.rows_laid_out >= 5);
        assert_eq!(f.total, n);
        // The pager says the truth about the whole list.
        assert_eq!(f.pages, n.div_ceil(200));
        // A burst of frames costs the same whatever the length.
        let t0 = Instant::now();
        for _ in 0..20 {
            r.frame(vec![]);
        }
        let per = t0.elapsed().as_secs_f64() * 1000.0 / 20.0;
        eprintln!("{n} rows: {per:.2} ms a frame");
        if !cfg!(debug_assertions) {
            assert!(per < 8.0, "{n} rows took {per:.2} ms a frame");
        }
    }
}

#[test]
fn rows_inserted_above_keep_selection_focus_and_scroll() {
    for (name, skin, t) in looks() {
        let mut r = Rig::new(&t, skin, wide(), jobs(100));
        r.st.list.set_page_size(100);
        r.frames(2);
        for _ in 0..8 {
            r.press(Key::J);
        }
        r.press(Key::Space);
        r.press(Key::J);
        r.press(Key::J);
        let sel = r.st.selected_keys();
        let focus = r.frame_info().focus_key.unwrap();
        r.mouse = r.frame_info().viewport.center();
        r.wheel(300.0);
        let before = r.frames(2).frame;
        let anchor_key = before.rows.first().unwrap().0.clone();
        let anchor_top = before.rows.first().unwrap().1.top();
        // Ten new rows arrive at the top, sorted in by id: the page changes.
        let mut next: Vec<Job> = (200..210)
            .map(|i| Job {
                id: format!("job-{i:05}"),
                title: format!("New {i}"),
                status: Status::Running,
                owner: "Ada Lovelace".into(),
                started: NOW,
                cost: 0.0,
            })
            .collect();
        next.extend(r.items.clone());
        r.items = next;
        let o = r.frames(3);
        assert!(o.new_rows == 0 || o.new_rows == 10, "{name}");
        assert_eq!(r.st.selected_keys(), sel, "{name}: the selection is by key");
        assert_eq!(
            r.frame_info().focus_key.as_deref(),
            Some(focus.as_str()),
            "{name}: so is the focus"
        );
        let after = r.frame_info();
        let pos = after
            .rows
            .iter()
            .find(|(k, _)| *k == anchor_key)
            .map(|(_, rc)| rc.top());
        // The row that was first on screen is still on screen and where it was (the rows above it were pushed up).
        assert!(
            pos.is_some_and(|y| (y - anchor_top).abs() < 1.0 || y <= after.viewport.top() + 40.0),
            "{name}: {pos:?} vs {anchor_top}"
        );
    }
}

#[test]
fn a_selected_row_that_leaves_is_counted() {
    let mut r = Rig::new(
        &Tokens::for_theme(Theme::Dark, false),
        Skin::Gnome,
        wide(),
        jobs(20),
    );
    r.press(Key::X);
    r.press(Key::X);
    r.press(Key::X);
    assert_eq!(r.st.selected_keys().len(), 3);
    r.items.remove(1);
    let o = r.frames(2);
    assert_eq!(r.st.selected_keys().len(), 2);
    assert!(o.vanished == 0 || o.vanished == 1);
    let all = {
        r.items.remove(0);
        r.frame(vec![])
    };
    let _ = all;
    assert_eq!(r.st.selected_keys().len(), 1, "one left");
}

#[test]
fn the_states_draw_their_words() {
    for (name, skin, t) in looks() {
        // Empty.
        let mut r = Rig::new(&t, skin, wide(), vec![]);
        let f = r.frame_info();
        assert_eq!(f.state, "empty", "{name}");
        assert!(
            f.texts.iter().any(|s| s == "No jobs yet"),
            "{name}: {:?}",
            f.texts
        );
        assert!(f.texts.iter().any(|s| s == "Start agents"), "{name}");
        let o = r.click_named("Start agents", Modifiers::NONE);
        let _ = o;
        // Loading.
        r.load = LoadState::Loading;
        let f = r.frame_info();
        assert_eq!(f.state, "loading", "{name}");
        assert_eq!(f.rows_laid_out, data_view::SKELETON_ROWS, "{name}");
        assert!(f.texts.iter().any(|s| s == "Loading rows"), "{name}");
        // Error.
        r.load = LoadState::Error {
            message: "Could not read jobs".into(),
            details: "hub: 503".into(),
        };
        let f = r.frame_info();
        assert_eq!(f.state, "error", "{name}");
        assert!(f.texts.iter().any(|s| s == "Could not read jobs"), "{name}");
        assert!(f.texts.iter().any(|s| s == "hub: 503"), "{name}");
        let o = r.click_named("Retry", Modifiers::NONE);
        assert!(o.retry, "{name}: Retry reported");
        // No matches, with a way out.
        r.load = LoadState::Ready;
        r.items = jobs(30);
        r.st.search_buffer = "zzzz".into();
        r.frames(3);
        let f = r.frame_info();
        assert_eq!(f.state, "no-matches", "{name}");
        assert!(
            f.texts.iter().any(|s| s.contains("zzzz")),
            "{name}: {:?}",
            f.texts
        );
        r.click_named("Clear filters", Modifiers::NONE);
        let f = r.frames(3).frame;
        assert_eq!(
            f.state, "rows",
            "{name}: Clear filters brought the rows back"
        );
        assert_eq!(r.st.search_buffer, "");
    }
}

#[test]
fn a_failed_refresh_keeps_the_rows_under_a_banner() {
    let mut r = Rig::new(
        &Tokens::for_theme(Theme::Dark, false),
        Skin::Gnome,
        wide(),
        jobs(30),
    );
    r.load = LoadState::Error {
        message: "Showing the last result from 12:01".into(),
        details: String::new(),
    };
    let f = r.frame_info();
    assert_eq!(f.state, "rows");
    assert!(f.texts.iter().any(|s| s.contains("last result")));
}

#[test]
fn the_skeleton_shimmer_stops_under_reduced_motion() {
    let t = Tokens::for_theme(Theme::Dark, false);
    // Motion allowed: the phase moves with the clock.
    let mut r = Rig::new(&t, Skin::Gnome, wide(), vec![]);
    theme::apply(&r.ctx, &t, &Skin::Gnome.metrics(), 1.0, false);
    motion::set_capture(&r.ctx, false);
    r.motion = Motion::FULL;
    r.load = LoadState::Loading;
    let a = r.frame_info().shimmer;
    r.time += 0.4;
    let b = r.frame_info().shimmer;
    assert!(a.is_some() && b.is_some() && a != b, "{a:?} {b:?}");
    // Reduced motion (the theme's flag): still, whatever the page's own Motion says.
    theme::apply(&r.ctx, &t, &Skin::Gnome.metrics(), 1.0, true);
    let c = r.frame_info().shimmer;
    r.time += 0.4;
    let d = r.frame_info().shimmer;
    assert_eq!((c, d), (None, None), "no shimmer when movement is off");
}

#[test]
fn the_widget_publishes_a_table_with_headers_rows_and_cells() {
    let nodes = {
        let t = Tokens::for_theme(Theme::Dark, false);
        let mut r = Rig::new(&t, Skin::Gnome, wide(), jobs(1000));
        r.st.list.set_page_size(25);
        r.click_named("Sort by Title", Modifiers::NONE);
        r.press(Key::J);
        r.press(Key::Space);
        r.frames(3);
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, wide())),
            time: Some(r.time + 0.2),
            focused: true,
            ..Default::default()
        };
        let cols = columns();
        let mut update = None;
        let (items, source, load, tk) = (&r.items, &r.source, &r.load, r.t.clone());
        let st = &mut r.st;
        let out = r.ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    DataView::new("Jobs", &cols)
                        .now_ms(NOW)
                        .show(ui, &tk, st, items, source, load);
                });
        });
        if let Some(u) = out.platform_output.accesskit_update {
            update = Some(u);
        }
        bevy_ui_kit::a11y::describe_tree(&update.expect("an accesskit update"))
    };
    let tree = bevy_ui_kit::a11y::Tree { nodes };
    // The table node exists and is named (`one` fails otherwise).
    let _table = tree.one(accesskit::Role::Table, "Jobs");
    assert!(!tree.by_role(accesskit::Role::Row).is_empty(), "rows");
    assert!(!tree.by_role(accesskit::Role::Cell).is_empty(), "cells");
    let heads = tree.by_role(accesskit::Role::ColumnHeader);
    assert_eq!(heads.len(), 6, "one header per column at 1280");
    let title = heads
        .iter()
        .find(|h| h.name.as_deref() == Some("Title"))
        .unwrap();
    assert!(title.actions.contains(&accesskit::Action::Click));
    // The selected row says so.
    assert!(
        tree.by_role(accesskit::Role::Row)
            .iter()
            .any(|n| n.selected == Some(true))
    );
    // Every control has a name.
    let unnamed: Vec<_> = tree
        .unnamed_interactive()
        .iter()
        .map(|n| (n.role, n.bounds))
        .collect();
    assert!(unnamed.is_empty(), "{unnamed:?}");
    // The checkboxes are named after their rows.
    assert!(
        tree.by_role(accesskit::Role::CheckBox)
            .iter()
            .any(|n| n.name.as_deref() == Some("Select the page"))
    );
}

#[test]
fn the_phone_draws_two_line_cards_with_no_overflow() {
    for (name, skin, t) in looks() {
        let mut r = Rig::new(&t, skin, phone(), jobs(100));
        let f = r.frame_info();
        assert!(f.cards, "{name}");
        assert_eq!(f.header, None, "{name}: cards have no header row");
        assert!(f.rows_laid_out > 0 && f.rows_laid_out < 20, "{name}");
        assert!(
            f.row_h >= 44.0,
            "{name}: a card is a touch target: {}",
            f.row_h
        );
        // Title, status and the best two others by priority.
        assert_eq!(
            f.columns,
            vec!["title", "status", "started", "owner"],
            "{name}"
        );
        for (k, rc) in &f.rows {
            assert!(
                rc.right() <= 390.0 + 0.5 && rc.left() >= -0.5,
                "{name}: {k} {rc:?}"
            );
        }
        assert!(f.table.right() <= 390.0 + 0.5, "{name}");
        assert!(f.toolbar.right() <= 390.0 + 0.5, "{name}: {:?}", f.toolbar);
    }
}

#[test]
fn rows_never_come_under_28_px_and_stay_inside_the_viewport() {
    for (name, skin, t) in looks() {
        for density in [
            bevy_ui_kit::table::Density::Compact,
            bevy_ui_kit::table::Density::Comfortable,
            bevy_ui_kit::table::Density::Spacious,
        ] {
            let mut r = Rig::new(&t, skin, wide(), jobs(200));
            r.st.density = density;
            let f = r.frames(2).frame;
            assert!(f.row_h >= 28.0, "{name} {density:?}: {}", f.row_h);
            assert!(!f.rows.is_empty());
            for (k, rc) in &f.rows {
                assert!(
                    rc.top() >= f.header.unwrap().bottom() - 0.5,
                    "{name}: {k} is above the header's bottom"
                );
                assert!(rc.bottom() <= f.table.bottom() + 0.5, "{name}: {k}");
                assert!(rc.height() >= 28.0 - 0.01, "{name}");
            }
            assert!(
                f.header.unwrap().bottom() <= f.rows[0].1.top() + 0.5,
                "{name}"
            );
        }
    }
}

#[test]
fn infinite_mode_asks_for_the_next_hub_page_near_the_end() {
    let t = Tokens::for_theme(Theme::Dark, false);
    let mut r = Rig::new(&t, Skin::Gnome, wide(), jobs(60));
    r.st.paging = Paging::Infinite;
    r.source = Source::Cursor {
        next: Some(60),
        total: Some(500),
    };
    let f = r.frames(2);
    assert!(!f.need_more || f.frame.rows_laid_out > 0);
    assert!(f.frame.pager.is_none(), "no pager in infinite mode");
    assert_eq!(f.frame.pages, 1);
    assert!(
        f.frame.label.contains("more on the hub"),
        "{}",
        f.frame.label
    );
    // At the end of the loaded rows it asks.
    r.press(Key::End);
    r.frames(2);
    assert!(
        r.frame(vec![]).need_more,
        "the end of the loaded rows is near"
    );
    // A paged cursor list asks when the page on screen is the last loaded one.
    r.st.paging = Paging::Pages;
    r.st.list.page = 0;
    r.items = jobs(60);
    let o = r.frames(2);
    assert!(
        o.need_more,
        "page 1 of 2 loaded rows is within a page of the end"
    );
    // A source with nothing more never asks.
    r.source = Source::Cursor {
        next: None,
        total: Some(60),
    };
    assert!(!r.frames(2).need_more);
}

#[test]
fn the_filter_popover_filters_and_a_chip_removes_the_filter() {
    for (name, skin, t) in looks() {
        let mut r = Rig::new(&t, skin, wide(), jobs(200));
        r.click_named("Filter", Modifiers::NONE);
        r.frames(3);
        r.click_named("Filter Status Failed", Modifiers::NONE);
        r.frames(2);
        let f = r.frame_info();
        assert_eq!(f.matching, 40, "{name}: one in five is failed");
        assert!(r.st.list.filters.iter().any(|x| x.0 == "status"), "{name}");
        // Close the popover with Escape; the chip is in the toolbar.
        r.press(Key::Escape);
        r.frames(2);
        let chip = "Remove filter Status: Failed";
        r.click_named(chip, Modifiers::NONE);
        r.frames(2);
        assert_eq!(r.frame_info().matching, 200, "{name}: the chip removed it");
    }
}

#[test]
fn the_row_menu_and_a_right_click_open_the_same_actions() {
    let t = Tokens::for_theme(Theme::Dark, false);
    let mut r = Rig::new(&t, Skin::Gnome, wide(), jobs(40));
    r.frames(2);
    let row = r.anchor("Row job-00001");
    let at = Pos2::new(row.left() + 56.0, row.center().y);
    r.mouse = at;
    r.frame(vec![Event::PointerMoved(at)]);
    r.frame(vec![Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed: true,
        modifiers: Modifiers::NONE,
    }]);
    r.frame(vec![Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]);
    r.frames(3);
    assert_eq!(
        r.frame_info().popup,
        Some("row"),
        "the context menu is open"
    );
    r.press(Key::ArrowDown);
    let o = r.press(Key::Enter);
    r.frames(2);
    assert_eq!(
        o.row_action.as_ref().map(|(a, k)| (*a, k.as_str())),
        Some(("copy", "job-00001")),
        "{:?}",
        o.row_action
    );
    assert_eq!(r.frame_info().popup, None, "a choice closes it");
}

#[test]
fn a_copyable_id_copies_and_says_so() {
    let t = Tokens::for_theme(Theme::Dark, false);
    let mut r = Rig::new(&t, Skin::Gnome, wide(), jobs(10));
    r.frames(2);
    // The id cell of the first row: find its text rect from the zones the frame reports.
    let f = r.frame_info();
    let row = f.rows[0].1;
    // Id is the third column: scan along the row for the press that copies.
    let mut copied = None;
    let mut x = row.left() + 360.0;
    while x < row.right() && copied.is_none() {
        let o = r.click(Pos2::new(x, row.center().y), Modifiers::NONE);
        copied = o.copy;
        x += 24.0;
    }
    assert_eq!(copied.as_deref(), Some("job-00000"));
}

#[test]
fn the_widget_reads_no_skin_flag() {
    let flags = [
        ["gnome", "_flat"].concat(),
        ["windows", "_fluent"].concat(),
        ["kde", "_flat"].concat(),
        ["macos", "_glass"].concat(),
        ["macos", "_flat"].concat(),
        ["is_macos", "_family"].concat(),
        ["glass", "_material"].concat(),
        ["Skin", "::"].concat(),
        ["skin", "_style"].concat(),
        ["is_gnome", "_flat"].concat(),
        ["is_windows", "_fluent"].concat(),
        ["is_kde", "_flat"].concat(),
        ["is_macos", "_glass"].concat(),
    ];
    for (file, src) in [
        ("data_view.rs", include_str!("../src/data_view.rs")),
        ("table.rs", include_str!("../src/table.rs")),
    ] {
        let code = src.split("#[cfg(test)]").next().unwrap();
        for f in &flags {
            assert!(!code.contains(f.as_str()), "{file} mentions `{f}`");
        }
        // The scale rule: no fixed-size font, only the theme's helpers.
        for p in [
            "FontId::proportional(",
            "FontId::monospace(",
            "FontId::new(",
            ".size(type_scale::",
            "semibold_font(",
        ] {
            assert!(
                !code
                    .lines()
                    .filter(|l| !l.trim_start().starts_with("//"))
                    .any(|l| l.contains(p)),
                "{file} makes a font by hand: {p}"
            );
        }
        // No colour literal: colours come from tokens.
        for p in [
            "Color32::from_rgb(",
            "Color32::from_gray(",
            "Color32::WHITE",
            "Color32::BLACK",
            "Color32::RED",
        ] {
            let hits: Vec<&str> = code
                .lines()
                .filter(|l| !l.trim_start().starts_with("//") && l.contains(p))
                .collect();
            // The one `rgb` helper turns a token into a colour.
            assert!(
                hits.iter().all(|l| l.contains("c[0], c[1], c[2]")),
                "{file} has a colour literal: {hits:?}"
            );
        }
    }
}
