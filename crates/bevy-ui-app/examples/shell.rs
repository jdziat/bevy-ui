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
use bevy_ui_app::kit::virtual_rows;
use bevy_ui_app::{BevyUiPlugin, BevyUiSet, UiContext, UiLayout, UiPass, egui};

#[derive(Resource)]
struct State {
    view: usize,
    worktree: usize,
    card: usize,
    tab: u64,
    repos_open: bool,
    /// The sidebar's repositories and worktrees, flattened, and the height of each row (`SHELL_ROWS=50000` makes it big).
    rows: Vec<Row>,
    heights: Vec<f32>,
    palette: bool,
    query: String,
    highlight: usize,
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin_for(
            "Shell",
            bevy_ui_app::ChromeMode::Unified,
        )))
        .add_plugins(
            BevyUiPlugin::new("shell")
                .chrome(bevy_ui_app::ChromeMode::Unified)
                .persist(true),
        )
        .insert_resource(State {
            view: 1,
            worktree: 2,
            card: 0,
            tab: 1,
            repos_open: true,
            rows: demo_rows(),
            heights: Vec::new(),
            palette: std::env::var("SHELL_PALETTE").is_ok_and(|v| !v.is_empty()),
            query: std::env::var("SHELL_PALETTE").unwrap_or_default(),
            highlight: 0,
        })
        .add_systems(UiPass, ui.after(BevyUiSet))
        .run();
}

/// One row of the sidebar list.
enum Row {
    Repo(String, [u8; 3]),
    Worktree {
        name: String,
        detail: String,
        count: Option<u32>,
        diff: Option<(u32, u32)>,
        attention: bool,
    },
}

/// The demo data: the three repositories of the screenshots, or `SHELL_ROWS` worktrees spread over repositories of eight.
fn demo_rows() -> Vec<Row> {
    let n: usize = std::env::var("SHELL_ROWS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if n == 0 {
        let wt = |name: &str, detail: &str, count, diff, attention| Row::Worktree {
            name: name.into(),
            detail: detail.into(),
            count,
            diff,
            attention,
        };
        return vec![
            Row::Repo("Kingfisher".into(), BLUE),
            wt("main", "Default", None, None, false),
            wt("fix/cache-expiry", "cache-expiry", None, None, false),
            wt(
                "feature/retry-downloader",
                "retry-downloader",
                Some(1),
                Some((26, 0)),
                true,
            ),
            Row::Repo("Prowl".into(), TEAL),
            Row::Repo("MeetCat".into(), AMBER),
        ];
    }
    let mut rows = Vec::with_capacity(n + n / 8 + 1);
    for i in 0..n {
        if i % 8 == 0 {
            rows.push(Row::Repo(
                format!("repository-{:05}", i / 8),
                [BLUE, TEAL, AMBER][(i / 8) % 3],
            ));
        }
        rows.push(Row::Worktree {
            name: format!("feature/worktree-{i:06}-with-a-long-branch-name"),
            detail: format!("worktree-{i:06}"),
            count: (i % 5 == 0).then_some((i % 7) as u32 + 1),
            diff: (i % 9 == 0).then_some(((i % 40) as u32, (i % 11) as u32)),
            attention: i % 13 == 0,
        });
    }
    rows
}

const BLUE: [u8; 3] = [0x3b, 0x82, 0xf6];
const TEAL: [u8; 3] = [0x14, 0xb8, 0xa6];
const AMBER: [u8; 3] = [0xf5, 0x9e, 0x0b];

fn ui(
    mut ui: UiContext,
    mut st: ResMut<State>,
    mut layout: ResMut<UiLayout>,
    mut window: ResMut<bevy_ui_app::WindowChrome>,
) {
    let Some(cx) = ui.get() else { return };
    let (t, m) = (cx.tokens, cx.motion);
    let ctx = cx.ctx;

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
            let out = bevy_ui_app::chrome::toolbar(
                ui,
                cx.look,
                &mut window,
                m,
                Toolbar::new("shell")
                    .leading(vec![Item::icon(Icon::Sidebar, "Toggle sidebar")])
                    .title("Claude Code", Some(Icon::Play))
                    .status("20:53 \u{2014} Open Command Palette")
                    .picker("Zed", [0xf9, 0x73, 0x16])
                    .trailing(vec![
                        Item::action(Icon::Play, "Run"),
                        Item::action(Icon::Terminal, "Build"),
                        Item::action(Icon::Check, "Check"),
                        Item::action(Icon::Bell, "Test"),
                    ]),
            );
            if out.pressed.as_deref() == Some("Toggle sidebar") {
                layout.sidebar("main", 268.0).toggle();
            }
        });

    // The sidebar: its width and collapse state live in the plugin's layout (saved between runs); the edge is a draggable handle.
    let window_w = ctx.content_rect().width();
    let side = layout.sidebar("main", 268.0);
    let shown = side.shown_width(window_w);
    if shown > 0.0 {
        if st.heights.len() != st.rows.len() {
            st.heights = st
                .rows
                .iter()
                .map(|r| match r {
                    Row::Repo(..) => sidebar::REPO_ROW_H,
                    Row::Worktree { .. } => sidebar::WORKTREE_ROW_H,
                })
                .collect();
        }
        let panel = egui::SidePanel::left("shell-sidebar")
            .resizable(false)
            .exact_width(shown)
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
                            // The agents sit at the bottom at their own height; the list takes the room between and is virtualized, so
                            // fifty thousand worktrees cost what fifty do.
                            let agents_h = 3.0 * 52.0 + 40.0;
                            let list_h = (ui.available_height() - agents_h - 8.0).max(60.0);
                            if st.repos_open {
                                ui.allocate_ui(egui::vec2(ui.available_width(), list_h), |ui| {
                                    let State {
                                        rows,
                                        heights,
                                        worktree,
                                        ..
                                    } = &mut *st;
                                    let sel = *worktree;
                                    let mut clicked = None;
                                    virtual_rows::show(
                                        ui,
                                        "shell-repos",
                                        heights,
                                        4,
                                        |ui, i, rect| {
                                            let mut row_ui =
                                                ui.new_child(egui::UiBuilder::new().max_rect(rect));
                                            match &rows[i] {
                                                Row::Repo(name, tint) => {
                                                    sidebar::repo_row(
                                                        &mut row_ui,
                                                        t,
                                                        name,
                                                        Some(*tint),
                                                    );
                                                }
                                                Row::Worktree {
                                                    name,
                                                    detail,
                                                    count,
                                                    diff,
                                                    attention,
                                                } => {
                                                    let w = Worktree {
                                                        name,
                                                        detail,
                                                        icon: if *attention {
                                                            Icon::Branch
                                                        } else {
                                                            Icon::Star
                                                        },
                                                        count: *count,
                                                        diff: *diff,
                                                        icon_tint: attention.then_some(t.blocked),
                                                    };
                                                    if sidebar::worktree_row(
                                                        &mut row_ui,
                                                        t,
                                                        &w,
                                                        sel == i,
                                                        true,
                                                    )
                                                    .clicked()
                                                    {
                                                        clicked = Some(i);
                                                    }
                                                }
                                            }
                                        },
                                    );
                                    if let Some(i) = clicked {
                                        *worktree = i;
                                    }
                                });
                            } else {
                                ui.allocate_space(egui::vec2(ui.available_width(), list_h));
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
        let side = layout.sidebar("main", 268.0);
        sidebar::resize_handle(ctx, t, "main", panel.response.rect, side, window_w, 268.0);
    }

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
