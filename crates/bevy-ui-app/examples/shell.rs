//! A Prowl-style native Bevy 0.18 workspace window: Unified toolbar, collapsible/resizable floating
//! sidebar (with O(log N) virtualized scrolling for 100,000+ rows via `SHELL_ROWS`), session tab
//! strip, live List / Canvas / Shelf views (`UiStatusStrip`, diff preview, 2x2 card canvas, and
//! inline workspace settings), Cmd/Ctrl+K command palette, and `?` / Cmd+/ keyboard shortcuts sheet.
//!
//! `cargo run -p bevy-ui-app --example shell`

use std::ops::Range;

use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ValueChange};
use bevy_ui_app::core::keys::command_keys;
use bevy_ui_app::core::skin::{Skin, SkinChoice};
use bevy_ui_app::core::status::Activity;
use bevy_ui_app::core::tokens::{Theme, ThemeChoice};
use bevy_ui_app::kit::card::{UiCard, UiCardState};
use bevy_ui_app::kit::controls::{ClusterItem, ClusterPressed, UiClusterBar};
use bevy_ui_app::kit::diff::{DiffOptions, parse_unified, spawn_diff};
use bevy_ui_app::kit::field::UiTextField;
use bevy_ui_app::kit::icons::Icon;
use bevy_ui_app::kit::keysheet::{KeySheetClosed, UiKeySheet};
use bevy_ui_app::kit::palette::{PaletteChosen, PaletteClosed, PaletteEntry, UiPalette};
use bevy_ui_app::kit::scroll::UiScrollArea;
use bevy_ui_app::kit::settings::{UiSettingsGroup, UiSettingsRow};
use bevy_ui_app::kit::sidebar::{
    AgentRow, REPO_ROW_H, SidebarResized, UiNavRow, WORKTREE_ROW_H, spawn_agent_row, spawn_sidebar,
};
use bevy_ui_app::kit::status_strip::{StatusCounts, StatusFilterChanged, UiStatusStrip};
use bevy_ui_app::kit::tabs::{TabItem, UiTabStrip};
use bevy_ui_app::kit::theme::{TextRole, TokenColor, UiFonts, UiTheme, surface_floats};
use bevy_ui_app::kit::toast::{ToastQueue, ToastTone};
use bevy_ui_app::kit::toggle::{Segment, UiSegmented, UiToggle};
use bevy_ui_app::kit::toolbar::{ToolbarItem, ToolbarPressed, UiToolbar};
use bevy_ui_app::kit::virtual_list::VirtualMetrics;
use bevy_ui_app::{
    BevyUiPlugin, BevyUiStartup, ChromeMode, CurrentLook, UiLayout, UiSettings, UiShell,
    WindowChrome, chrome,
};

const BLUE: [u8; 3] = [0x3b, 0x82, 0xf6];
const TEAL: [u8; 3] = [0x14, 0xb8, 0xa6];
const AMBER: [u8; 3] = [0xf5, 0x9e, 0x0b];

const SHELL_DIFF: &str = "\
diff --git a/crates/bevy-ui-kit/src/button.rs b/crates/bevy-ui-kit/src/button.rs
--- a/crates/bevy-ui-kit/src/button.rs
+++ b/crates/bevy-ui-kit/src/button.rs
@@ -184,7 +184,11 @@ pub fn resolve_button_visuals(
     if t.gnome_flat {
-        let fill = t.card;
+        let fill = match kind {
+            Kind::Primary => t.accent,
+            Kind::Destructive => t.blocked,
+            _ => fg_wash(t, t.card, 0.08),
+        };
     }
";

enum SidebarRow {
    Repo {
        name: String,
        tint: [u8; 3],
    },
    Worktree {
        name: String,
        subtitle: String,
        badge: Option<String>,
        icon: Icon,
    },
}

fn demo_rows() -> Vec<SidebarRow> {
    let n: usize = std::env::var("SHELL_ROWS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if n == 0 {
        return vec![
            SidebarRow::Repo {
                name: "Kingfisher".into(),
                tint: BLUE,
            },
            SidebarRow::Worktree {
                name: "main".into(),
                subtitle: "Default".into(),
                badge: None,
                icon: Icon::Star,
            },
            SidebarRow::Worktree {
                name: "fix/cache-expiry".into(),
                subtitle: "cache-expiry".into(),
                badge: None,
                icon: Icon::Star,
            },
            SidebarRow::Worktree {
                name: "feature/retry-downloader".into(),
                subtitle: "retry-downloader".into(),
                badge: Some("+26".into()),
                icon: Icon::Branch,
            },
            SidebarRow::Repo {
                name: "Prowl".into(),
                tint: TEAL,
            },
            SidebarRow::Repo {
                name: "MeetCat".into(),
                tint: AMBER,
            },
        ];
    }
    let mut rows = Vec::with_capacity(n + n / 8 + 1);
    for i in 0..n {
        if i % 8 == 0 {
            rows.push(SidebarRow::Repo {
                name: format!("repository-{:05}", i / 8),
                tint: [BLUE, TEAL, AMBER][(i / 8) % 3],
            });
        }
        rows.push(SidebarRow::Worktree {
            name: format!("feature/worktree-{i:06}-with-a-long-branch-name"),
            subtitle: format!("worktree-{i:06}"),
            badge: (i % 9 == 0).then(|| format!("+{}", i % 40)),
            icon: if i % 13 == 0 {
                Icon::Branch
            } else {
                Icon::Star
            },
        });
    }
    rows
}

#[derive(Resource)]
struct ShellState {
    sidebar_entity: Entity,
    scroll_entity: Entity,
    top_spacer: Entity,
    rows_host: Entity,
    bottom_spacer: Entity,
    list_pane: Entity,
    canvas_pane: Entity,
    shelf_pane: Entity,
    active_view: usize,
    palette_entity: Option<Entity>,
    keysheet_entity: Option<Entity>,
    selected_card: usize,
    selected_row: usize,
    card_entities: Vec<Entity>,
    rows: Vec<SidebarRow>,
    metrics: VirtualMetrics,
    rendered_range: Range<usize>,
    rendered_selected: Option<usize>,
}

impl Default for ShellState {
    fn default() -> Self {
        let rows = demo_rows();
        let heights: Vec<f32> = rows
            .iter()
            .map(|r| match r {
                SidebarRow::Repo { .. } => REPO_ROW_H,
                SidebarRow::Worktree { .. } => WORKTREE_ROW_H,
            })
            .collect();
        let metrics = VirtualMetrics::from_heights(&heights);
        Self {
            sidebar_entity: Entity::PLACEHOLDER,
            scroll_entity: Entity::PLACEHOLDER,
            top_spacer: Entity::PLACEHOLDER,
            rows_host: Entity::PLACEHOLDER,
            bottom_spacer: Entity::PLACEHOLDER,
            list_pane: Entity::PLACEHOLDER,
            canvas_pane: Entity::PLACEHOLDER,
            shelf_pane: Entity::PLACEHOLDER,
            active_view: 1,
            palette_entity: None,
            keysheet_entity: None,
            selected_card: 0,
            selected_row: 2,
            card_entities: Vec::new(),
            rows,
            metrics,
            rendered_range: 0..0,
            rendered_selected: None,
        }
    }
}

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins.set(bevy_ui_app::window_plugin_for("Shell", ChromeMode::Unified)),
        )
        .add_plugins(
            BevyUiPlugin::new("shell")
                .title(Some("Shell"))
                .chrome(ChromeMode::Unified)
                .persist(true),
        )
        .init_resource::<ShellState>()
        .add_systems(Startup, setup.after(BevyUiStartup))
        .add_systems(
            Update,
            (
                handle_shortcuts,
                sync_sidebar_layout,
                sync_active_view,
                sync_virtual_rows,
            ),
        )
        .run();
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    shell: Res<UiShell>,
    current: Res<CurrentLook>,
    theme: Res<UiTheme>,
    fonts: Res<UiFonts>,
    chrome_state: Res<WindowChrome>,
    mut layout: ResMut<UiLayout>,
    mut state: ResMut<ShellState>,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
) {
    let look = &current.look;
    let tokens = theme.tokens().clone();
    let f = fonts.clone();
    let floats = surface_floats(&look.tokens);
    let side_w = layout.sidebar("main", 268.0_f32).width;
    let mut sidebar_entity = Entity::PLACEHOLDER;
    let mut scroll_entity = Entity::PLACEHOLDER;
    let mut top_spacer = Entity::PLACEHOLDER;
    let mut rows_host = Entity::PLACEHOLDER;
    let mut bottom_spacer = Entity::PLACEHOLDER;
    let mut list_pane = Entity::PLACEHOLDER;
    let mut canvas_pane = Entity::PLACEHOLDER;
    let mut shelf_pane = Entity::PLACEHOLDER;
    let mut card_entities = Vec::new();

    commands.entity(shell.content).with_children(|root| {
        // Top Unified Toolbar (leading Toggle sidebar stays at exact macOS smoke coordinate)
        let tb = chrome::spawn_toolbar(
            root,
            chrome_state.mode,
            &look.metrics,
            look.text_scale,
            chrome_state.maximised,
            UiToolbar::new()
                .leading(vec![ToolbarItem::icon(Icon::Sidebar, "Toggle sidebar")])
                .title("Claude Code", Some(Icon::Play))
                .status("20:53 \u{2014} Open Command Palette")
                .picker("Zed", [0xf9, 0x73, 0x16])
                .trailing(vec![
                    ToolbarItem::action(Icon::Play, "Run"),
                    ToolbarItem::action(Icon::Terminal, "Build"),
                    ToolbarItem::action(Icon::Check, "Check"),
                    ToolbarItem::action(Icon::Bell, "Test"),
                ]),
        );
        root.commands().entity(tb).observe(on_toolbar_pressed);

        // Main horizontal body: Sidebar + Canvas
        root.spawn(Node {
            width: Val::Percent(100.0_f32),
            flex_grow: 1.0_f32,
            min_height: Val::Px(0.0_f32),
            flex_direction: FlexDirection::Row,
            ..default()
        })
        .with_children(|body| {
            let (sb, handle) = spawn_sidebar(body, side_w, floats, |side| {
                let switcher = UiSegmented::new(
                    "View switcher",
                    vec![
                        Segment::icon(Icon::List, "List"),
                        Segment::icon(Icon::Columns, "Canvas"),
                        Segment::icon(Icon::Rows, "Shelf"),
                    ],
                    1,
                )
                .full_width()
                .spawn_in(side);
                side.commands().entity(switcher).observe(
                    |ev: On<ValueChange<usize>>, mut st: ResMut<ShellState>| {
                        st.active_view = ev.value;
                    },
                );

                side.spawn((
                    Text::new("Repositories"),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::micro(),
                ));

                scroll_entity = UiScrollArea::vertical().spawn_in(side, |list| {
                    top_spacer = list
                        .spawn(Node {
                            width: Val::Percent(100.0_f32),
                            height: Val::Px(0.0_f32),
                            flex_shrink: 0.0_f32,
                            ..default()
                        })
                        .id();
                    rows_host = list
                        .spawn(Node {
                            width: Val::Percent(100.0_f32),
                            flex_direction: FlexDirection::Column,
                            flex_shrink: 0.0_f32,
                            ..default()
                        })
                        .id();
                    bottom_spacer = list
                        .spawn(Node {
                            width: Val::Percent(100.0_f32),
                            height: Val::Px(0.0_f32),
                            flex_shrink: 0.0_f32,
                            ..default()
                        })
                        .id();
                });

                side.spawn((
                    Text::new("Active Agents"),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::micro(),
                ));
                spawn_agent_row(
                    side,
                    &AgentRow {
                        harness: "Claude Code",
                        project: "Kingfisher",
                        project_tint: BLUE,
                        branch: "feature/retry-downloader",
                        state: Activity::Blocked,
                    },
                );
                spawn_agent_row(
                    side,
                    &AgentRow {
                        harness: "Codex",
                        project: "MeetCat",
                        project_tint: AMBER,
                        branch: "feature/auth",
                        state: Activity::Done,
                    },
                );
                spawn_agent_row(
                    side,
                    &AgentRow {
                        harness: "Claude Code",
                        project: "Prowl",
                        project_tint: TEAL,
                        branch: "feature/agent-island-roster",
                        state: Activity::Idle,
                    },
                );
            });
            sidebar_entity = sb;
            body.commands().entity(handle).observe(
                |ev: On<SidebarResized>, mut layout: ResMut<UiLayout>| {
                    layout
                        .sidebar("main", 268.0_f32)
                        .set_width(ev.target_width);
                },
            );

            // Canvas column (session tabs always stay pinned at top across List / Canvas / Shelf)
            body.spawn(Node {
                flex_grow: 1.0_f32,
                height: Val::Percent(100.0_f32),
                padding: UiRect::all(Val::Px(10.0_f32)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0_f32),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|canvas| {
                let strip = UiTabStrip::new(
                    "Sessions",
                    vec![
                        TabItem::new(1, "Action Required | Add per-token rate limit")
                            .icon(Icon::Terminal)
                            .closable(),
                        TabItem::new(2, "Trace chat request routing")
                            .icon(Icon::Terminal)
                            .busy(),
                        TabItem::new(3, "Summarize remote folders docs").icon(Icon::Terminal),
                    ],
                    Some(1),
                )
                .add_button("New session")
                .spawn_in(canvas);
                canvas
                    .commands()
                    .entity(strip)
                    .observe(|_ev: On<ValueChange<u64>>| {});

                // View 0: List / Changes & Fleet Status View
                list_pane = canvas
                    .spawn(Node {
                        width: Val::Percent(100.0_f32),
                        flex_grow: 1.0_f32,
                        min_height: Val::Px(0.0_f32),
                        display: Display::None,
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(10.0_f32),
                        ..default()
                    })
                    .with_children(|view| {
                        let status = UiStatusStrip::new(StatusCounts {
                            blocked: 1,
                            working: 2,
                            idle: 1,
                            done: 4,
                            exited: 0,
                        })
                        .spawn_in(view);
                        view.commands().entity(status).observe(
                            |ev: On<StatusFilterChanged>, mut q: ResMut<ToastQueue>| {
                                q.push(
                                    ToastTone::Info,
                                    format!("Filtered fleet by {}", ev.toggled.label()),
                                );
                            },
                        );

                        view.spawn(Node {
                            width: Val::Percent(100.0_f32),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(10.0_f32),
                            ..default()
                        })
                        .with_children(|bar| {
                            bar.spawn(Node {
                                flex_grow: 1.0_f32,
                                ..default()
                            })
                            .with_children(|slot| {
                                UiTextField::search("Filter diff")
                                    .placeholder("Filter changed files or hunks...")
                                    .spawn_in(slot);
                            });
                            let cluster = UiClusterBar::new(vec![
                                ClusterItem::new(Icon::Branch, "Diff").active(true),
                                ClusterItem::new(Icon::Terminal, "Logs"),
                                ClusterItem::new(Icon::Search, "Shortcuts"),
                            ])
                            .spawn_in(bar);
                            bar.commands().entity(cluster).observe(
                                |ev: On<ClusterPressed>,
                                 mut commands: Commands,
                                 mut st: ResMut<ShellState>,
                                 focus: Res<InputFocus>| {
                                    if ev.name == "Shortcuts" {
                                        toggle_keysheet(&mut commands, &mut st, focus.0);
                                    }
                                },
                            );
                        });

                        UiScrollArea::vertical().spawn_in(view, |scroll| {
                            let files = parse_unified(SHELL_DIFF);
                            spawn_diff(scroll, &files, &tokens, &f, &DiffOptions::default());
                        });
                    })
                    .id();

                // View 1 (Default): 2x2 Card Grid
                let cards = [
                    ("Prowl", "AgentIslandWindowController", BLUE, BLUE),
                    ("Prowl", "git log --oneline --graph", TEAL, TEAL),
                    (
                        "Kingfisher",
                        "ImageDownloader exponential-backoff",
                        AMBER,
                        look.tokens.blocked,
                    ),
                    (
                        "MeetCat",
                        "Inspect project structure",
                        look.tokens.accent,
                        look.tokens.done,
                    ),
                ];
                canvas_pane = canvas
                    .spawn(Node {
                        width: Val::Percent(100.0_f32),
                        flex_grow: 1.0_f32,
                        display: Display::Grid,
                        grid_template_columns: vec![
                            GridTrack::fr(1.0_f32),
                            GridTrack::fr(1.0_f32),
                        ],
                        grid_template_rows: vec![GridTrack::fr(1.0_f32), GridTrack::fr(1.0_f32)],
                        column_gap: Val::Px(10.0_f32),
                        row_gap: Val::Px(10.0_f32),
                        ..default()
                    })
                    .with_children(|grid| {
                        for (idx, (title, sub, tint, dot)) in cards.into_iter().enumerate() {
                            let c = UiCard::new(title)
                                .subtitle(sub)
                                .tint(tint)
                                .dot(dot)
                                .selected(idx == 0)
                                .spawn_in(grid, |b| {
                                    b.spawn((
                                        Text::new("$ cargo test --workspace\n   Compiling bevy-ui-kit\n    Finished in 4.2s"),
                                        TextFont::default(),
                                        TextColor::WHITE,
                                        TextRole::mono().with_color(TokenColor::TerminalText),
                                    ));
                                });
                            card_entities.push(c);
                            grid.commands().entity(c).observe(
                                move |_: On<Activate>,
                                      mut st: ResMut<ShellState>,
                                      mut qs: Query<&mut UiCardState>| {
                                    st.selected_card = idx;
                                    for (i, &ent) in st.card_entities.iter().enumerate() {
                                        if let Ok(mut cs) = qs.get_mut(ent) {
                                            cs.selected = i == idx;
                                        }
                                    }
                                },
                            );
                        }
                    })
                    .id();

                // View 2: Shelf / Inline Workspace Settings
                shelf_pane = canvas
                    .spawn(Node {
                        width: Val::Percent(100.0_f32),
                        flex_grow: 1.0_f32,
                        min_height: Val::Px(0.0_f32),
                        display: Display::None,
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(14.0_f32),
                        ..default()
                    })
                    .with_children(|view| {
                        UiScrollArea::vertical().spawn_in(view, |scroll| {
                            scroll
                                .spawn(Node {
                                    width: Val::Percent(100.0_f32),
                                    max_width: Val::Px(720.0_f32),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(16.0_f32),
                                    padding: UiRect::all(Val::Px(8.0_f32)),
                                    ..default()
                                })
                                .with_children(|col| {
                                    UiSettingsGroup::new("Workspace Look")
                                        .subtitle("Switch OS chrome and colour scheme live.")
                                        .spawn_in(col, |rows| {
                                            UiSettingsRow::new(0, "OS Skin")
                                                .description("Preview native platform styling.")
                                                .spawn_in(rows, |c| {
                                                    let seg = UiSegmented::text_options(
                                                        "Skin",
                                                        ["Auto", "macOS", "Windows", "GNOME", "KDE"],
                                                        0,
                                                    )
                                                    .spawn_in(c);
                                                    c.commands().entity(seg).observe(
                                                        |ev: On<ValueChange<usize>>,
                                                         mut settings: ResMut<UiSettings>| {
                                                            let choices = [
                                                                SkinChoice::Auto,
                                                                SkinChoice::Fixed(Skin::MacOs),
                                                                SkinChoice::Fixed(Skin::Windows),
                                                                SkinChoice::Fixed(Skin::Gnome),
                                                                SkinChoice::Fixed(Skin::Kde),
                                                            ];
                                                            if let Some(skin) =
                                                                choices.get(ev.value)
                                                            {
                                                                settings.0.skin = *skin;
                                                            }
                                                        },
                                                    );
                                                });
                                            UiSettingsRow::new(1, "Theme")
                                                .description("Dark, Light, or Liquid Glass.")
                                                .spawn_in(rows, |c| {
                                                    let seg = UiSegmented::text_options(
                                                        "Theme",
                                                        ["Dark", "Light", "Glass Dark", "Glass Light"],
                                                        0,
                                                    )
                                                    .spawn_in(c);
                                                    c.commands().entity(seg).observe(
                                                        |ev: On<ValueChange<usize>>,
                                                         mut settings: ResMut<UiSettings>| {
                                                            let choices = [
                                                                ThemeChoice::Fixed(Theme::Dark),
                                                                ThemeChoice::Fixed(Theme::Light),
                                                                ThemeChoice::Fixed(
                                                                    Theme::LiquidGlassDark,
                                                                ),
                                                                ThemeChoice::Fixed(
                                                                    Theme::LiquidGlassLight,
                                                                ),
                                                            ];
                                                            if let Some(th) = choices.get(ev.value)
                                                            {
                                                                settings.0.theme = th.clone();
                                                            }
                                                        },
                                                    );
                                                });
                                            UiSettingsRow::new(2, "Notifications")
                                                .description("Alert when an agent blocks or exits.")
                                                .spawn_in(rows, |c| {
                                                    UiToggle::switch("Agent alerts", true)
                                                        .hide_label()
                                                        .spawn_in(c);
                                                });
                                        });
                                });
                        });
                    })
                    .id();
            });
        });
    });

    state.sidebar_entity = sidebar_entity;
    state.scroll_entity = scroll_entity;
    state.top_spacer = top_spacer;
    state.rows_host = rows_host;
    state.bottom_spacer = bottom_spacer;
    state.list_pane = list_pane;
    state.canvas_pane = canvas_pane;
    state.shelf_pane = shelf_pane;
    state.card_entities = card_entities;

    if let Ok(q) = std::env::var("SHELL_PALETTE")
        && !q.is_empty()
    {
        open_palette(&mut commands, &mut state, &mut focus, &mut focus_visible, q);
    }
}

fn sync_active_view(state: Res<ShellState>, mut nodes: Query<&mut Node>) {
    if !state.is_changed() {
        return;
    }
    if let Ok(mut n) = nodes.get_mut(state.list_pane) {
        n.display = if state.active_view == 0 {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Ok(mut n) = nodes.get_mut(state.canvas_pane) {
        n.display = if state.active_view == 1 {
            Display::Grid
        } else {
            Display::None
        };
    }
    if let Ok(mut n) = nodes.get_mut(state.shelf_pane) {
        n.display = if state.active_view == 2 {
            Display::Flex
        } else {
            Display::None
        };
    }
}

fn sync_virtual_rows(
    mut commands: Commands,
    mut state: ResMut<ShellState>,
    scroll_q: Query<(&ScrollPosition, &ComputedNode)>,
    mut nodes: Query<&mut Node>,
) {
    let Ok((scroll, computed)) = scroll_q.get(state.scroll_entity) else {
        return;
    };
    let vp_h = if computed.size.y > 1.0_f32 {
        computed.size.y * computed.inverse_scale_factor
    } else {
        480.0_f32
    };
    let range = state.metrics.visible_range(scroll.y, vp_h, 4);
    if range == state.rendered_range && state.rendered_selected == Some(state.selected_row) {
        return;
    }

    let top_h = state.metrics.row_top(range.start);
    let end_y = state.metrics.row_top(range.end);
    let bottom_h = (state.metrics.total_height() - end_y).max(0.0_f32);
    if let Ok(mut top) = nodes.get_mut(state.top_spacer) {
        top.height = Val::Px(top_h);
    }
    if let Ok(mut bot) = nodes.get_mut(state.bottom_spacer) {
        bot.height = Val::Px(bottom_h);
    }

    let selected = state.selected_row;
    let host = state.rows_host;
    commands.entity(host).despawn_related::<Children>();
    commands.entity(host).with_children(|list| {
        for idx in range.clone() {
            match &state.rows[idx] {
                SidebarRow::Repo { name, tint } => {
                    UiNavRow::new(name).dot(*tint).spawn_in(list);
                }
                SidebarRow::Worktree {
                    name,
                    subtitle,
                    badge,
                    icon,
                } => {
                    let mut r = UiNavRow::new(name)
                        .icon(*icon)
                        .subtitle(subtitle)
                        .selected(idx == selected);
                    if let Some(b) = badge {
                        r = r.badge(b);
                    }
                    let e = r.spawn_in(list);
                    list.commands().entity(e).observe(
                        move |_: On<Activate>, mut st: ResMut<ShellState>| {
                            st.selected_row = idx;
                        },
                    );
                }
            }
        }
    });

    state.rendered_range = range;
    state.rendered_selected = Some(selected);
}

fn on_toolbar_pressed(
    ev: On<ToolbarPressed>,
    mut commands: Commands,
    mut layout: ResMut<UiLayout>,
    mut state: ResMut<ShellState>,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
) {
    match ev.name.as_str() {
        "Toggle sidebar" => {
            layout.sidebar("main", 268.0_f32).toggle();
        }
        "Status" => {
            if let Some(p) = state.palette_entity.take() {
                commands.entity(p).despawn();
            } else {
                open_palette(
                    &mut commands,
                    &mut state,
                    &mut focus,
                    &mut focus_visible,
                    String::new(),
                );
            }
        }
        _ => {}
    }
}

fn toggle_keysheet(
    commands: &mut Commands,
    state: &mut ShellState,
    previous_focus: Option<Entity>,
) {
    if let Some(ks) = state.keysheet_entity.take() {
        commands.entity(ks).despawn();
        return;
    }
    let ks = UiKeySheet::new(command_keys())
        .title("Workspace Shortcuts")
        .spawn_overlay(commands, previous_focus);
    commands
        .entity(ks)
        .observe(|ev: On<KeySheetClosed>, mut st: ResMut<ShellState>| {
            if st.keysheet_entity == Some(ev.entity) {
                st.keysheet_entity = None;
            }
        });
    state.keysheet_entity = Some(ks);
}

fn handle_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut state: ResMut<ShellState>,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
    text_fields: Query<(), With<bevy_ui_app::kit::field::UiTextFieldState>>,
) {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let cmd = if cfg!(target_os = "macos") {
        keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight])
    } else {
        keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
    };
    let in_text_field = focus.0.is_some_and(|e| text_fields.contains(e));
    if cmd && keys.just_pressed(KeyCode::KeyK) {
        if let Some(p) = state.palette_entity.take() {
            commands.entity(p).despawn();
        } else {
            open_palette(
                &mut commands,
                &mut state,
                &mut focus,
                &mut focus_visible,
                String::new(),
            );
        }
    } else if (cmd || (shift && !in_text_field)) && keys.just_pressed(KeyCode::Slash) {
        toggle_keysheet(&mut commands, &mut state, focus.0);
    }
}

fn open_palette(
    commands: &mut Commands,
    state: &mut ShellState,
    focus: &mut InputFocus,
    focus_visible: &mut InputFocusVisible,
    initial_query: String,
) {
    let m = if cfg!(target_os = "macos") {
        "\u{2318} "
    } else {
        "Ctrl+"
    };
    let entries = vec![
        PaletteEntry::new(
            Icon::Terminal,
            "Launch Agent: Pi",
            "New Pi in feature/agent-island-roster",
            format!("{m}1"),
        ),
        PaletteEntry::new(
            Icon::Terminal,
            "Launch Agent: Amp",
            "New Amp in feature/agent-island-roster",
            format!("{m}2"),
        ),
        PaletteEntry::new(
            Icon::Terminal,
            "Launch Agent: Cline",
            "New Cline in feature/agent-island-roster",
            format!("{m}3"),
        ),
        PaletteEntry::new(
            Icon::Terminal,
            "Launch Agent: Codex",
            "New Codex in feature/agent-island-roster",
            format!("{m}4"),
        ),
        PaletteEntry::new(Icon::Gear, "Open Settings", "Preferences", format!("{m},")),
        PaletteEntry::new(
            Icon::Sidebar,
            "Toggle Sidebar",
            "Show or hide the repositories",
            format!("{m}B"),
        ),
    ];
    let pal =
        UiPalette::new(entries)
            .query(initial_query)
            .spawn_overlay(commands, focus, focus_visible);
    commands.entity(pal).observe(
        |ev: On<PaletteChosen>,
         mut cmds: Commands,
         mut st: ResMut<ShellState>,
         mut layout: ResMut<UiLayout>| {
            cmds.entity(ev.entity).despawn();
            st.palette_entity = None;
            if ev.index == 4 {
                st.active_view = 2;
            } else if ev.index == 5 {
                layout.sidebar("main", 268.0_f32).toggle();
            }
        },
    );
    commands.entity(pal).observe(
        |ev: On<PaletteClosed>, mut cmds: Commands, mut st: ResMut<ShellState>| {
            cmds.entity(ev.entity).despawn();
            st.palette_entity = None;
        },
    );
    state.palette_entity = Some(pal);
}

fn sync_sidebar_layout(
    mut layout: ResMut<UiLayout>,
    state: Res<ShellState>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut nodes: Query<&mut Node>,
) {
    let win_w = windows.single().map_or(1200.0_f32, |w| w.width());
    let side = layout.sidebar("main", 268.0_f32);
    let shown = side.shown_width(win_w);
    if let Ok(mut node) = nodes.get_mut(state.sidebar_entity) {
        if shown <= 0.0_f32 {
            if node.display != Display::None {
                node.display = Display::None;
            }
        } else {
            if node.display != Display::Flex {
                node.display = Display::Flex;
            }
            let total = shown + bevy_ui_app::kit::sidebar::SASH_WIDTH;
            if node.width != Val::Px(total) {
                node.width = Val::Px(total);
            }
            if node.min_width != Val::Px(total) {
                node.min_width = Val::Px(total);
            }
        }
    }
}
