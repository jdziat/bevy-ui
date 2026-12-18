//! Code Review / Diff Workbench example (ported from manta-ray's Q7 Changes surface).
//!
//! Features a split pane with a searchable file list (`M`/`A`/`D` status chips + `+N/-M` line
//! stats), `UiClusterBar` view controls, live OS skin switcher, and a syntax-highlighted unified
//! diff viewer with hunk headers and line numbers.
//!
//! `cargo run -p bevy-ui-app --example changes`

use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ValueChange};
use bevy_ui_app::core::skin::{Skin, SkinChoice};
use bevy_ui_app::kit::chip::{ChipKind, UiChip};
use bevy_ui_app::kit::controls::{ClusterItem, ClusterPressed, UiClusterBar};
use bevy_ui_app::kit::diff::{DiffOptions, parse_unified, spawn_diff};
use bevy_ui_app::kit::divider::UiDivider;
use bevy_ui_app::kit::field::UiTextField;
use bevy_ui_app::kit::icons::Icon;
use bevy_ui_app::kit::scroll::UiScrollArea;
use bevy_ui_app::kit::sidebar::UiNavRow;
use bevy_ui_app::kit::theme::{SurfaceKind, TextRole, UiFonts, UiTheme, surface_node};
use bevy_ui_app::kit::toast::{ToastQueue, ToastTone};
use bevy_ui_app::kit::toggle::UiSegmented;
use bevy_ui_app::kit::toolbar::UiToolbar;
use bevy_ui_app::{
    BevyUiPlugin, BevyUiStartup, ChromeMode, CurrentLook, UiSettings, UiShell, WindowChrome, chrome,
};

struct ChangedFile {
    path: &'static str,
    status: &'static str,
    added: usize,
    removed: usize,
    diff: &'static str,
}

const CHANGED_FILES: [ChangedFile; 5] = [
    ChangedFile {
        path: "crates/bevy-ui-kit/src/button.rs",
        status: "M",
        added: 48,
        removed: 12,
        diff: "\
diff --git a/crates/bevy-ui-kit/src/button.rs b/crates/bevy-ui-kit/src/button.rs
--- a/crates/bevy-ui-kit/src/button.rs
+++ b/crates/bevy-ui-kit/src/button.rs
@@ -180,14 +180,26 @@ pub fn resolve_button_visuals(
     let m = controls::control_metrics(t, text_scale, size.to_control_size());
-    let fill = match kind {
-        Kind::Primary => t.accent,
-        Kind::Destructive => t.blocked,
-        _ => t.card,
-    };
-    let border = Some(rim_color(t));
+    if t.gnome_flat {
+        let fill = match kind {
+            Kind::Primary => t.accent,
+            Kind::Destructive => t.blocked,
+            Kind::Secondary => fg_wash(t, t.card, 0.09),
+            Kind::Ghost => if hovered { fg_wash(t, t.card, 0.08) } else { t.card },
+        };
+        return ButtonVisuals { fill, border: None, radius: m.radius_px(), ..default() };
+    }
+    if t.windows_fluent {
+        let border = match kind {
+            Kind::Secondary => Some(windows_control_edge(t)),
+            _ => None,
+        };
+        return ButtonVisuals { border, radius: 4.0, ..default() };
+    }
     ButtonVisuals::default()
 }
",
    },
    ChangedFile {
        path: "crates/bevy-ui-kit/src/focus.rs",
        status: "M",
        added: 34,
        removed: 5,
        diff: "\
diff --git a/crates/bevy-ui-kit/src/focus.rs b/crates/bevy-ui-kit/src/focus.rs
--- a/crates/bevy-ui-kit/src/focus.rs
+++ b/crates/bevy-ui-kit/src/focus.rs
@@ -42,8 +42,19 @@ pub fn resolve_ring_colors(t: &Tokens, control_fill: Rgb) -> (Rgb, Option<Rgb>,
-    (t.accent, None, 2.0)
+    if t.windows_fluent {
+        let outer = if t.scheme == Scheme::Light { [0, 0, 0] } else { [255, 255, 255] };
+        let inner = if t.scheme == Scheme::Light { [255, 255, 255] } else { [0, 0, 0] };
+        return (outer, Some(inner), 2.0);
+    }
+    if t.gnome_flat || t.kde_flat {
+        let ring = t.accent;
+        let sep = twotone_ink(ring, control_fill);
+        return (ring, Some(sep), 2.0);
+    }
+    (t.accent, None, 3.0)
 }
",
    },
    ChangedFile {
        path: "crates/bevy-ui-kit/src/status_strip.rs",
        status: "A",
        added: 729,
        removed: 0,
        diff: "\
diff --git a/crates/bevy-ui-kit/src/status_strip.rs b/crates/bevy-ui-kit/src/status_strip.rs
--- /dev/null
+++ b/crates/bevy-ui-kit/src/status_strip.rs
@@ -0,0 +1,22 @@
+//! Compact 5-cell sidebar status filter bar (`UiStatusStrip`), ported from manta-ray's G21 spec.
+
+pub enum StatusCellKind {
+    Blocked,
+    Working,
+    Idle,
+    Done,
+    Exited,
+}
+
+impl StatusCounts {
+    pub fn format_count(n: usize) -> String {
+        if n > 99 { \"99+\".to_string() } else { n.to_string() }
+    }
+}
",
    },
    ChangedFile {
        path: "crates/bevy-ui-kit/src/data_view.rs",
        status: "A",
        added: 1404,
        removed: 0,
        diff: "\
diff --git a/crates/bevy-ui-kit/src/data_view.rs b/crates/bevy-ui-kit/src/data_view.rs
--- /dev/null
+++ b/crates/bevy-ui-kit/src/data_view.rs
@@ -0,0 +1,18 @@
+//! Flagship data view component (`UiDataView`) powered by `bevy_ui_core::datalist`.
+
+impl DataViewState {
+    /// Compute the filtered + sorted view using `bevy_ui_core::datalist::apply`.
+    pub fn compute_view(&self) -> datalist::View {
+        datalist::apply(&self.rows, &self.list)
+    }
+}
",
    },
    ChangedFile {
        path: "crates/bevy-ui-kit/src/settings.rs",
        status: "A",
        added: 587,
        removed: 0,
        diff: "\
diff --git a/crates/bevy-ui-kit/src/settings.rs b/crates/bevy-ui-kit/src/settings.rs
--- /dev/null
+++ b/crates/bevy-ui-kit/src/settings.rs
@@ -0,0 +1,16 @@
+//! OS-native settings groups, rows, and visual skin swatches (`UiSettingsGroup`, `UiSettingsRow`).
+
+pub fn spawn_skin_swatch(parent: &mut ChildSpawnerCommands, skin: Skin, scheme: Scheme) -> Entity {
+    let t = Tokens::for_look_user_scheme(base_theme, false, skin, None, TermScheme::Follow);
+    parent.spawn((Node { width: Val::Px(148.0), height: Val::Px(88.0), ..default() },)).id()
+}
",
    },
];

#[derive(Resource)]
struct ChangesState {
    selected: usize,
    filter: String,
    list_host: Entity,
    diff_host: Entity,
    diff_title: Entity,
    wrap_lines: bool,
}

impl Default for ChangesState {
    fn default() -> Self {
        Self {
            selected: 0,
            filter: String::new(),
            list_host: Entity::PLACEHOLDER,
            diff_host: Entity::PLACEHOLDER,
            diff_title: Entity::PLACEHOLDER,
            wrap_lines: true,
        }
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin_for(
            "Changes",
            ChromeMode::Unified,
        )))
        .add_plugins(
            BevyUiPlugin::new("bevy-ui-changes")
                .title(Some("Changes"))
                .chrome(ChromeMode::Unified)
                .persist(true),
        )
        .init_resource::<ChangesState>()
        .add_systems(Startup, setup.after(BevyUiStartup))
        .add_systems(Update, sync_diff_on_theme_change)
        .run();
}

fn setup(
    mut commands: Commands,
    shell: Res<UiShell>,
    current: Res<CurrentLook>,
    chrome_state: Res<WindowChrome>,
    theme: Res<UiTheme>,
    fonts: Res<UiFonts>,
    mut state: ResMut<ChangesState>,
) {
    let total_added: usize = CHANGED_FILES.iter().map(|f| f.added).sum();
    let total_removed: usize = CHANGED_FILES.iter().map(|f| f.removed).sum();
    let mut list_host = Entity::PLACEHOLDER;
    let mut diff_host = Entity::PLACEHOLDER;
    let mut diff_title = Entity::PLACEHOLDER;

    commands.entity(shell.content).with_children(|root| {
        chrome::spawn_toolbar(
            root,
            chrome_state.mode,
            &current.look.metrics,
            current.look.text_scale,
            chrome_state.maximised,
            UiToolbar::new()
                .title("Changes", None)
                .status(format!("+{} -{}", total_added, total_removed)),
        );

        // Header bar
        root.spawn(Node {
            width: Val::Percent(100.0_f32),
            padding: UiRect::axes(Val::Px(16.0_f32), Val::Px(12.0_f32)),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            flex_wrap: FlexWrap::Wrap,
            row_gap: Val::Px(8.0_f32),
            ..default()
        })
        .with_children(|hdr| {
            hdr.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0_f32),
                ..default()
            })
            .with_children(|lhs| {
                lhs.spawn((
                    Text::new("Changes"),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::title(),
                ));
                UiChip::new(ChipKind::Accent, "feat/native-bevy-ui").spawn_in(lhs);
                UiChip::new(ChipKind::Neutral, format!("{} files", CHANGED_FILES.len()))
                    .spawn_in(lhs);
                UiChip::new(ChipKind::Good, format!("+{total_added}")).spawn_in(lhs);
                UiChip::new(ChipKind::Danger, format!("-{total_removed}")).spawn_in(lhs);
            });

            hdr.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0_f32),
                ..default()
            })
            .with_children(|rhs| {
                let cluster = UiClusterBar::new(vec![
                    ClusterItem::new(Icon::Branch, "Unified").active(true),
                    ClusterItem::new(Icon::Rows, "Toggle wrap"),
                    ClusterItem::new(Icon::Check, "Mark reviewed"),
                ])
                .spawn_in(rhs);
                rhs.commands().entity(cluster).observe(
                    |ev: On<ClusterPressed>,
                     mut cmds: Commands,
                     mut st: ResMut<ChangesState>,
                     theme: Res<UiTheme>,
                     fonts: Res<UiFonts>,
                     mut toasts: ResMut<ToastQueue>| match ev.index {
                        1 => {
                            st.wrap_lines = !st.wrap_lines;
                            rebuild_diff(&mut cmds, &st, &theme, &fonts);
                        }
                        2 => {
                            let path = CHANGED_FILES[st.selected].path;
                            toasts.push(ToastTone::Success, format!("Marked {path} reviewed"));
                        }
                        _ => {}
                    },
                );

                let skin_seg = UiSegmented::text_options(
                    "Skin",
                    ["Auto", "macOS", "Windows", "GNOME", "KDE"],
                    0,
                )
                .spawn_in(rhs);
                rhs.commands().entity(skin_seg).observe(
                    |ev: On<ValueChange<usize>>, mut settings: ResMut<UiSettings>| {
                        let choices = [
                            SkinChoice::Auto,
                            SkinChoice::Fixed(Skin::MacOs),
                            SkinChoice::Fixed(Skin::Windows),
                            SkinChoice::Fixed(Skin::Gnome),
                            SkinChoice::Fixed(Skin::Kde),
                        ];
                        if let Some(s) = choices.get(ev.value) {
                            settings.0.skin = *s;
                        }
                    },
                );
            });
        });

        UiDivider::horizontal().spawn_in(root);

        // Split workspace: left file list + right unified diff
        root.spawn(Node {
            width: Val::Percent(100.0_f32),
            flex_grow: 1.0_f32,
            min_height: Val::Px(0.0_f32),
            flex_direction: FlexDirection::Row,
            ..default()
        })
        .with_children(|split| {
            // Left file sidebar
            split
                .spawn(surface_node(
                    SurfaceKind::Panel,
                    Node {
                        width: Val::Px(310.0_f32),
                        flex_shrink: 0.0_f32,
                        height: Val::Percent(100.0_f32),
                        padding: UiRect::all(Val::Px(12.0_f32)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(10.0_f32),
                        border: UiRect::right(Val::Px(1.0_f32)),
                        ..default()
                    },
                ))
                .with_children(|side| {
                    let search = UiTextField::search("Filter files")
                        .placeholder("Filter changed files...")
                        .spawn_in(side);
                    side.commands().entity(search).observe(
                        |ev: On<ValueChange<String>>,
                         mut cmds: Commands,
                         mut st: ResMut<ChangesState>| {
                            st.filter = ev.value.to_lowercase();
                            rebuild_file_list(&mut cmds, &st);
                        },
                    );

                    UiScrollArea::vertical().spawn_in(side, |scroll| {
                        list_host = scroll
                            .spawn(Node {
                                width: Val::Percent(100.0_f32),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(3.0_f32),
                                ..default()
                            })
                            .id();
                    });
                });

            // Right diff viewer pane
            split
                .spawn(Node {
                    flex_grow: 1.0_f32,
                    min_width: Val::Px(0.0_f32),
                    height: Val::Percent(100.0_f32),
                    padding: UiRect::all(Val::Px(16.0_f32)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0_f32),
                    ..default()
                })
                .with_children(|pane| {
                    diff_title = pane
                        .spawn((
                            Text::new(CHANGED_FILES[0].path),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole::semibold(),
                        ))
                        .id();

                    UiScrollArea::vertical().spawn_in(pane, |scroll| {
                        diff_host = scroll
                            .spawn(Node {
                                width: Val::Percent(100.0_f32),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(8.0_f32),
                                ..default()
                            })
                            .id();
                    });
                });
        });
    });

    state.list_host = list_host;
    state.diff_host = diff_host;
    state.diff_title = diff_title;

    rebuild_file_list(&mut commands, &state);
    rebuild_diff(&mut commands, &state, &theme, &fonts);
}

fn rebuild_file_list(commands: &mut Commands, state: &ChangesState) {
    commands
        .entity(state.list_host)
        .despawn_related::<Children>();
    let selected = state.selected;
    let filter = state.filter.clone();

    commands.entity(state.list_host).with_children(|host| {
        for (idx, file) in CHANGED_FILES.iter().enumerate() {
            if !filter.is_empty() && !file.path.to_lowercase().contains(&filter) {
                continue;
            }
            let short_name = file.path.rsplit('/').next().unwrap_or(file.path);
            let dir = file.path.rsplit_once('/').map_or("", |(d, _)| d);
            let badge = format!("{} +{}/-{}", file.status, file.added, file.removed);
            let row = UiNavRow::new(short_name)
                .icon(Icon::Branch)
                .subtitle(dir)
                .badge(badge)
                .selected(idx == selected)
                .spawn_in(host);
            host.commands().entity(row).observe(
                move |_: On<Activate>,
                      mut cmds: Commands,
                      mut st: ResMut<ChangesState>,
                      theme: Res<UiTheme>,
                      fonts: Res<UiFonts>,
                      mut texts: Query<&mut Text>| {
                    st.selected = idx;
                    if let Ok(mut t) = texts.get_mut(st.diff_title) {
                        t.0 = CHANGED_FILES[idx].path.to_string();
                    }
                    rebuild_file_list(&mut cmds, &st);
                    rebuild_diff(&mut cmds, &st, &theme, &fonts);
                },
            );
        }
    });
}

fn rebuild_diff(commands: &mut Commands, state: &ChangesState, theme: &UiTheme, fonts: &UiFonts) {
    commands
        .entity(state.diff_host)
        .despawn_related::<Children>();
    let file = &CHANGED_FILES[state.selected];
    let parsed = parse_unified(file.diff);
    let t = theme.tokens().clone();
    let f = fonts.clone();
    let opts = DiffOptions {
        wrap: state.wrap_lines,
        ..DiffOptions::default()
    };
    commands.entity(state.diff_host).with_children(|host| {
        spawn_diff(host, &parsed, &t, &f, &opts);
    });
}

fn sync_diff_on_theme_change(
    mut commands: Commands,
    state: Res<ChangesState>,
    theme: Res<UiTheme>,
    fonts: Res<UiFonts>,
) {
    if (theme.is_changed() || fonts.is_changed()) && state.diff_host != Entity::PLACEHOLDER {
        rebuild_diff(&mut commands, &state, &theme, &fonts);
    }
}
