//! A Prowl-style window: a toolbar on the ground, a sidebar and a canvas of cards floating on it.
//!
//! `cargo run -p bevy-ui-app --example shell`   (`BEVY_UI_DESKTOP=macos` for the macOS look from any OS)

use bevy::prelude::*;
use bevy_ui_app::core::status::Activity;
use bevy_ui_app::kit::card::Card;
use bevy_ui_app::kit::icons::Icon;
use bevy_ui_app::kit::palette::{self, Entry, Palette};
use bevy_ui_app::kit::pane::rgb;
use bevy_ui_app::kit::sidebar::{self, Agent, Worktree};
use bevy_ui_app::kit::surface;
use bevy_ui_app::kit::tabs::{TabItem, TabStrip};
use bevy_ui_app::kit::toolbar::{self, Item, Toolbar};
use bevy_ui_app::{BevyUiPlugin, BevyUiSet, UiContext, UiPass, egui};

#[derive(Resource)]
struct State {
    view: usize,
    worktree: usize,
    card: usize,
    tab: u64,
    repos_open: bool,
    palette: bool,
    query: String,
    highlight: usize,
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin("Shell")))
        .add_plugins(BevyUiPlugin::new("shell").persist(true))
        .insert_resource(State {
            view: 1,
            worktree: 2,
            card: 0,
            tab: 1,
            repos_open: true,
            palette: std::env::var("SHELL_PALETTE").is_ok_and(|v| !v.is_empty()),
            query: std::env::var("SHELL_PALETTE").unwrap_or_default(),
            highlight: 0,
        })
        .add_systems(UiPass, ui.after(BevyUiSet))
        .run();
}

const BLUE: [u8; 3] = [0x3b, 0x82, 0xf6];
const TEAL: [u8; 3] = [0x14, 0xb8, 0xa6];
const AMBER: [u8; 3] = [0xf5, 0x9e, 0x0b];

fn ui(mut ui: UiContext, mut st: ResMut<State>) {
    let Some(cx) = ui.get() else { return };
    let (t, m) = (cx.tokens, cx.motion);
    let ctx = cx.ctx;
    let mac = cfg!(target_os = "macos")
        || std::env::var_os("BEVY_UI_DESKTOP").is_some_and(|v| v == "macos");

    // Cmd+K on macOS, Ctrl+K elsewhere (egui's COMMAND), opens the palette; it is also opened by the toolbar's status pill.
    if ctx.input_mut(|i| {
        i.consume_shortcut(&egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND,
            egui::Key::K,
        ))
    }) {
        st.palette = !st.palette;
        st.query.clear();
        st.highlight = 0;
    }

    egui::TopBottomPanel::top("shell-toolbar")
        .frame(egui::Frame::NONE.fill(surface::ground_color(t)))
        .exact_height(toolbar::HEIGHT)
        .show(ctx, |ui| {
            Toolbar::new("shell")
                .lights_room(mac)
                .leading(vec![Item::icon(Icon::Sidebar, "Toggle sidebar")])
                .title("Claude Code", Some(Icon::Play))
                .status("20:53 \u{2014} Open Command Palette")
                .picker("Zed", [0xf9, 0x73, 0x16])
                .trailing(vec![
                    Item::action(Icon::Play, "Run"),
                    Item::action(Icon::Terminal, "Build"),
                    Item::action(Icon::Check, "Check"),
                    Item::action(Icon::Bell, "Test"),
                ])
                .show(ui, t, m);
        });

    egui::SidePanel::left("shell-sidebar")
        .resizable(false)
        .exact_width(268.0)
        .frame(
            egui::Frame::NONE
                .fill(surface::ground_color(t))
                .inner_margin(egui::Margin {
                    left: 8,
                    right: 0,
                    top: 0,
                    bottom: 8,
                }),
        )
        .show(ctx, |ui| {
            surface::region(ui, t, 10.0, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        sidebar::icon_switcher(
                            ui,
                            t,
                            "shell-switcher",
                            &[
                                (Icon::List, "List"),
                                (Icon::Columns, "Canvas"),
                                (Icon::Rows, "Shelf"),
                            ],
                            &mut st.view,
                        );
                        ui.add_space(8.0);
                        if sidebar::section_header(ui, t, "Repositories", Some(st.repos_open)) {
                            st.repos_open = !st.repos_open;
                        }
                        if st.repos_open {
                            sidebar::repo_row(ui, t, "Kingfisher", Some(BLUE));
                            let rows = [
                                Worktree {
                                    name: "main",
                                    detail: "Default",
                                    icon: Icon::Star,
                                    count: None,
                                    diff: None,
                                    icon_tint: None,
                                },
                                Worktree {
                                    name: "fix/cache-expiry",
                                    detail: "cache-expiry",
                                    icon: Icon::Branch,
                                    count: None,
                                    diff: None,
                                    icon_tint: None,
                                },
                                Worktree {
                                    name: "feature/retry-downloader",
                                    detail: "retry-downloader",
                                    icon: Icon::Branch,
                                    count: Some(1),
                                    diff: Some((26, 0)),
                                    icon_tint: Some(t.blocked),
                                },
                            ];
                            for (i, w) in rows.iter().enumerate() {
                                if sidebar::worktree_row(ui, t, w, st.worktree == i, true).clicked()
                                {
                                    st.worktree = i;
                                }
                            }
                            ui.add_space(4.0);
                            sidebar::repo_row(ui, t, "Prowl", Some(TEAL));
                            sidebar::repo_row(ui, t, "MeetCat", Some(AMBER));
                        }
                        ui.add_space(8.0);
                        sidebar::active_agents(
                            ui,
                            t,
                            &[
                                Agent {
                                    harness: "Claude Code",
                                    project: "Kingfisher",
                                    project_tint: BLUE,
                                    branch: "feature/retry-downloader",
                                    state: Activity::Blocked,
                                },
                                Agent {
                                    harness: "Codex",
                                    project: "MeetCat",
                                    project_tint: AMBER,
                                    branch: "feature/auth",
                                    state: Activity::Done,
                                },
                                Agent {
                                    harness: "Claude Code",
                                    project: "Prowl",
                                    project_tint: TEAL,
                                    branch: "feature/agent-island-roster",
                                    state: Activity::Idle,
                                },
                            ],
                        );
                    });
            });
        });

    egui::CentralPanel::default().frame(surface::ground(t)).show(ctx, |ui| {
        // The session tab strip across the top of the canvas.
        let items = [
            TabItem::new(1, "Action Required | Add per-token rate limit").with_mark(Icon::Terminal, "Codex"),
            TabItem::new(2, "Trace chat request routing").with_mark(Icon::Terminal, "Claude Code").busy(),
            TabItem::new(3, "Summarize remote folders docs").with_mark(Icon::Terminal, "Pi"),
        ];
        let strip = ui.scope(|ui| {
            TabStrip::new("shell-tabs", "Sessions", &items, Some(st.tab))
                .add_button("New session")
                .show(ui, t)
        });
        if let Some(id) = strip.inner.selected {
            st.tab = id;
        }
        ui.add_space(surface::GAP);
        let gap = surface::GAP;
        let full = ui.available_size();
        let w = (full.x - gap) / 2.0;
        let h = (full.y - gap) / 2.0;
        let cards = [
            ("Prowl", "AgentIslandWindowController", BLUE, Some(BLUE)),
            ("Prowl", "git log --oneline --graph", TEAL, Some(TEAL)),
            ("Kingfisher", "ImageDownloader exponential-backoff", AMBER, Some(t.blocked)),
            ("MeetCat", "Inspect project structure", t.accent, Some(t.done)),
        ];
        ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
        egui::Grid::new("shell-cards").spacing([gap, gap]).show(ui, |ui| {
            for (i, (title, sub, tint, dot)) in cards.iter().enumerate() {
                let mut c = Card::new(("shell-card", i), title)
                    .subtitle(sub)
                    .tint(*tint)
                    .selected(st.card == i);
                if let Some(d) = dot {
                    c = c.dot(*d);
                }
                if c.show(ui, t, egui::vec2(w, h), |ui| {
                    ui.label(
                        egui::RichText::new("$ cargo test --workspace\n   Compiling bevy-ui-kit\n    Finished in 4.2s")
                            .monospace()
                            .color(rgb(t.terminal_text)),
                    );
                }) {
                    st.card = i;
                }
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    });

    if st.palette {
        let entries = palette_entries();
        let State {
            query, highlight, ..
        } = &mut *st;
        match Palette::new("shell", &entries).show(ctx, t, query, highlight) {
            palette::Outcome::Open => {}
            palette::Outcome::Chosen(_) | palette::Outcome::Closed => st.palette = false,
        }
    }
}

const _: fn() = || {
    let _ = palette::WIDTH;
};

fn palette_entries() -> Vec<Entry> {
    vec![
        Entry::new(
            Icon::Terminal,
            "Launch Agent: Pi",
            "New Pi in feature/agent-island-roster",
            "\u{2318} 1",
        ),
        Entry::new(
            Icon::Terminal,
            "Launch Agent: Amp",
            "New Amp in feature/agent-island-roster",
            "\u{2318} 2",
        ),
        Entry::new(
            Icon::Terminal,
            "Launch Agent: Cline",
            "New Cline in feature/agent-island-roster",
            "\u{2318} 3",
        ),
        Entry::new(
            Icon::Terminal,
            "Launch Agent: Codex",
            "New Codex in feature/agent-island-roster",
            "\u{2318} 4",
        ),
        Entry::new(Icon::Gear, "Open Settings", "Preferences", "\u{2318} ,"),
        Entry::new(
            Icon::Sidebar,
            "Toggle Sidebar",
            "Show or hide the repositories",
            "\u{2318} B",
        ),
    ]
}
