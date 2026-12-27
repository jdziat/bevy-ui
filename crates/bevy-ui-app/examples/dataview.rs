//! Flagship `UiDataView` showcase: 1,000 deterministic seeded jobs with live search syntax
//! (`status:failed`, `"exact phrase"`, `-cancelled`), multi-facet filter chips, sortable column
//! headers, bulk selection & contextual action bar, density switcher, pagination, and live
//! `Ready` / `Loading` / `Empty` / `Error` state toggles.
//!
//! `cargo run -p bevy-ui-app --example dataview`

use bevy::prelude::*;
use bevy::ui_widgets::ValueChange;
use bevy_ui_app::core::datalist::Value;
use bevy_ui_app::core::status::Status;
use bevy_ui_app::kit::data_view::{
    DataViewAction, DataViewActionKind, DataViewBulkAction, DataViewColumn, DataViewDensity,
    DataViewFacet, DataViewMode, DataViewRowData, DataViewState, UiDataView,
};
use bevy_ui_app::kit::icons::Icon;
use bevy_ui_app::kit::popover::UiPopover;
use bevy_ui_app::kit::theme::TextRole;
use bevy_ui_app::kit::toast::{ToastQueue, ToastTone};
use bevy_ui_app::kit::toggle::UiSegmented;
use bevy_ui_app::kit::toolbar::{ToolbarItem, ToolbarPressed, ToolbarScrollSource, UiToolbar};
use bevy_ui_app::{
    BevyUiPlugin, BevyUiStartup, ChromeMode, CurrentLook, UiSettings, UiShell, UserThemes,
    WindowChrome, appearance, chrome,
};

const OWNERS: [&str; 6] = [
    "Ada Lovelace",
    "Grace Hopper",
    "Alan Turing",
    "Edsger Dijkstra",
    "Margaret Hamilton",
    "Linus Torvalds",
];
const HOSTS: [&str; 5] = ["build-01", "build-02", "gpu-box", "mac-mini", "ci-runner-7"];
const TASKS: [&str; 8] = [
    "Rebuild native renderer",
    "Run headless kit suite",
    "Audit WCAG focus contrast",
    "Fix Wayland resize race",
    "Verify macOS Retina smoke",
    "Profile 100k virtual list",
    "Generate release changelog",
    "Sync OS skin tokens",
];
const MIX: [Status; 20] = [
    Status::Succeeded,
    Status::Succeeded,
    Status::Failed,
    Status::Succeeded,
    Status::Running,
    Status::Succeeded,
    Status::Queued,
    Status::Succeeded,
    Status::Succeeded,
    Status::Failed,
    Status::Succeeded,
    Status::Cancelled,
    Status::Succeeded,
    Status::Running,
    Status::Succeeded,
    Status::Queued,
    Status::Succeeded,
    Status::Failed,
    Status::Succeeded,
    Status::Succeeded,
];

#[derive(Resource)]
struct DemoHandle {
    view: Entity,
}

fn seeded_rows(count: usize) -> Vec<DataViewRowData> {
    let mut rows = Vec::with_capacity(count);
    for i in 0..count {
        let h = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 24;
        let id = format!("job-{:04x}{:02x}", (h & 0xffff) as u16, i % 256);
        let title = format!("{} #{}", TASKS[i % TASKS.len()], i + 1);
        let status = MIX[(i * 7 + (h as usize % 3)) % MIX.len()];
        let owner = OWNERS[(h as usize / 7) % OWNERS.len()];
        let host = HOSTS[(h as usize / 3) % HOSTS.len()];
        let secs = 12 + (h % 540);
        let duration = format!("{}m {:02}s", secs / 60, secs % 60);
        let cost = ((h % 4000) as f64) / 100.0;
        let cost_str = format!("${cost:.2}");
        let status_label = status.label().to_string();

        rows.push(DataViewRowData {
            key: id.clone(),
            cells: vec![
                title.clone(),
                status_label.clone(),
                id.clone(),
                owner.to_string(),
                host.to_string(),
                duration,
                cost_str,
            ],
            sort_values: vec![
                ("title", Value::Text(title.clone())),
                ("status", Value::Num(f64::from(status.rank()))),
                ("id", Value::Text(id.clone())),
                ("owner", Value::Text(owner.to_string())),
                ("host", Value::Text(host.to_string())),
                ("duration", Value::Num(secs as f64)),
                ("cost", Value::Num(cost)),
            ],
            facets: vec![
                ("status", status.id().to_string()),
                ("host", host.to_string()),
                ("owner", owner.to_string()),
            ],
            search_text: format!("{id} {title} {owner} {host} {status_label}"),
        });
    }
    rows
}

fn initial_mode() -> DataViewMode {
    match std::env::var("DATAVIEW_STATE").as_deref() {
        Ok("loading") => DataViewMode::Loading,
        Ok("empty") => DataViewMode::Empty,
        Ok("error") => {
            DataViewMode::Error("Could not reach job controller (connection timed out).".into())
        }
        _ => DataViewMode::Ready,
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin_for(
            "Jobs Data View",
            ChromeMode::Unified,
        )))
        .add_plugins(
            BevyUiPlugin::new("bevy-ui-dataview")
                .title(Some("Jobs Data View"))
                .chrome(ChromeMode::Unified)
                .persist(true),
        )
        .add_systems(Startup, setup.after(BevyUiStartup))
        .add_systems(Update, bind_table_scroll)
        .run();
}

#[derive(Component)]
struct TableToolbar(Entity);

fn bind_table_scroll(
    mut commands: Commands,
    bars: Query<(Entity, &TableToolbar), Without<ToolbarScrollSource>>,
    hierarchy: Query<&Children>,
    scrolls: Query<(), With<bevy_ui_app::kit::scroll::UiScrollContainer>>,
) {
    for (toolbar, view) in &bars {
        if let Some(viewport) = hierarchy
            .iter_descendants(view.0)
            .find(|e| scrolls.contains(*e))
        {
            commands
                .entity(toolbar)
                .insert(ToolbarScrollSource(viewport));
        }
    }
}

fn setup(
    mut commands: Commands,
    shell: Res<UiShell>,
    current: Res<CurrentLook>,
    chrome_state: Res<WindowChrome>,
) {
    let count = std::env::var("DATAVIEW_ROWS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1000);
    let rows = seeded_rows(count);
    let mode = initial_mode();
    let initial_mode_idx = match mode {
        DataViewMode::Ready => 0,
        DataViewMode::Loading => 1,
        DataViewMode::Empty => 2,
        DataViewMode::Error(_) => 3,
    };

    let mut toolbar = Entity::PLACEHOLDER;
    let mut view_entity = Entity::PLACEHOLDER;

    commands.entity(shell.content).with_children(|root| {
        toolbar = chrome::spawn_toolbar(
            root,
            chrome_state.mode,
            &current.look.metrics,
            current.look.text_scale,
            chrome_state.maximised,
            UiToolbar::new()
                .title("Jobs Data View", None)
                .summary(format!("{count} jobs"))
                .trailing(vec![ToolbarItem::icon(Icon::Gear, "Appearance settings")]),
        );
        root.commands().entity(toolbar).observe(open_appearance);


        root.spawn(Node {
            width: Val::Percent(100.0_f32),
            flex_grow: 1.0_f32,
            min_height: Val::Px(0.0_f32),
            padding: UiRect::all(Val::Px(20.0_f32)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(14.0_f32),
            ..default()
        })
        .with_children(|page| {
            // Header row: title + demo mode switcher
            page.spawn(Node {
                width: Val::Percent(100.0_f32),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                row_gap: Val::Px(8.0_f32),
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0_f32),
                    ..default()
                })
                .with_children(|lhs| {
                    lhs.spawn((
                        Text::new("Fleet Jobs"),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::heading(),
                    ));
                    lhs.spawn((
                        Text::new(format!(
                            "{count} deterministic runs \u{00b7} search, facet filter, sort, bulk select & paginate"
                        )),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::caption(),
                    ));
                });

                hdr.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(10.0_f32),
                    align_items: AlignItems::Center,
                    flex_wrap: FlexWrap::Wrap,
                    ..default()
                })
                .with_children(|rhs| {
                    let mode_seg = UiSegmented::text_options(
                        "View state",
                        ["Ready", "Loading", "Empty", "Error"],
                        initial_mode_idx,
                    )
                    .spawn_in(rhs);
                    rhs.commands().entity(mode_seg).observe(
                        |ev: On<ValueChange<usize>>,
                         handle: Res<DemoHandle>,
                         mut views: Query<&mut DataViewState>| {
                            if let Ok(mut st) = views.get_mut(handle.view) {
                                st.mode = match ev.value {
                                    1 => DataViewMode::Loading,
                                    2 => DataViewMode::Empty,
                                    3 => DataViewMode::Error(
                                        "Could not reach job controller (connection timed out)."
                                            .into(),
                                    ),
                                    _ => DataViewMode::Ready,
                                };
                            }
                        },
                    );

                });
            });

            let columns = vec![
                DataViewColumn::new("title", "Job", 2.8_f32),
                DataViewColumn::new("status", "Status", 1.1_f32).status_badge(),
                DataViewColumn::new("id", "Run ID", 1.2_f32).mono(),
                DataViewColumn::new("owner", "Owner", 1.5_f32),
                DataViewColumn::new("host", "Host", 1.1_f32).mono(),
                DataViewColumn::new("duration", "Duration", 0.9_f32)
                    .mono()
                    .right_align(),
                DataViewColumn::new("cost", "Cost", 0.8_f32)
                    .mono()
                    .right_align(),
            ];

            let facets = vec![
                DataViewFacet::new(
                    "status",
                    "Status",
                    vec![
                        "running".into(),
                        "failed".into(),
                        "succeeded".into(),
                        "queued".into(),
                        "cancelled".into(),
                    ],
                ),
                DataViewFacet::new(
                    "host",
                    "Host",
                    HOSTS.iter().map(|s| (*s).to_string()).collect(),
                ),
            ];

            let bulk_actions = vec![
                DataViewBulkAction::new("retry", "Retry selected"),
                DataViewBulkAction::new("export", "Export CSV"),
                DataViewBulkAction::new("cancel", "Cancel").destructive(),
            ];

            view_entity = UiDataView::new("Fleet Jobs", columns, rows)
                .facets(facets)
                .bulk_actions(bulk_actions)
                .page_size(25)
                .density(DataViewDensity::Default)
                .mode(mode)
                .spawn_in(page);

            page.commands().entity(view_entity).observe(
                |ev: On<DataViewAction>,
                 mut views: Query<&mut DataViewState>,
                 mut toasts: ResMut<ToastQueue>| match &ev.kind {
                    DataViewActionKind::RowActivated { key } => {
                        toasts.push(ToastTone::Info, format!("Opened run {key}"));
                    }
                    DataViewActionKind::BulkAction { id, keys } => {
                        let tone = if id == "cancel" {
                            ToastTone::Error
                        } else {
                            ToastTone::Success
                        };
                        toasts.push(
                            tone,
                            format!("Triggered '{id}' on {} selected run(s)", keys.len()),
                        );
                    }
                    DataViewActionKind::Retry => {
                        if let Ok(mut st) = views.get_mut(ev.entity) {
                            st.mode = DataViewMode::Ready;
                        }
                        toasts.push(ToastTone::Success, "Reconnected to job controller");
                    }
                },
            );
        });
    });

    commands.entity(toolbar).insert(TableToolbar(view_entity));
    commands.insert_resource(DemoHandle { view: view_entity });
}

fn open_appearance(
    event: On<ToolbarPressed>,
    mut commands: Commands,
    settings: Res<UiSettings>,
    themes: Res<UserThemes>,
) {
    if event.name == "Appearance settings" {
        UiPopover::at(12.0, bevy_ui_app::kit::toolbar::HEIGHT)
            .width(450.0)
            .title("Settings")
            .spawn_overlay(&mut commands, |panel| {
                appearance::spawn_panel(panel, &settings.0, &themes.set);
            });
    }
}
