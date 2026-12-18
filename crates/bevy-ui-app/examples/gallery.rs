//! Full native Bevy 0.18 component gallery with live OS Skin/Theme switching, Control State Matrix,
//! `UiClusterBar`, `UiStatusStrip`, `UiSettingsGroup`, `UiPopover`, `UiKeySheet`, and Appearance sheet.
//!
//! `cargo run -p bevy-ui-app --example gallery`

use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ValueChange};
use bevy_ui_app::core::keys::command_keys;
use bevy_ui_app::core::skin::{Skin, SkinChoice};
use bevy_ui_app::core::tokens::{Theme, ThemeChoice};
use bevy_ui_app::kit::button::{Badge, Kind, PreviewState, UiButton};
use bevy_ui_app::kit::card::UiCard;
use bevy_ui_app::kit::chip::{ChipKind, UiChip};
use bevy_ui_app::kit::controls::{ClusterItem, ClusterPressed, UiClusterBar};
use bevy_ui_app::kit::diff::{DiffOptions, parse_unified, spawn_diff};
use bevy_ui_app::kit::disclosure::UiDisclosure;
use bevy_ui_app::kit::divider::UiDivider;
use bevy_ui_app::kit::empty::UiEmptyState;
use bevy_ui_app::kit::field::UiTextField;
use bevy_ui_app::kit::icons::Icon;
use bevy_ui_app::kit::keysheet::{KeySheetClosed, UiKeySheet};
use bevy_ui_app::kit::list::{TableColumn, UiTable};
use bevy_ui_app::kit::markdown::spawn_markdown;
use bevy_ui_app::kit::meter::{MeterTone, UiMeter};
use bevy_ui_app::kit::popover::{PopoverClosed, UiPopover};
use bevy_ui_app::kit::scroll::UiScrollArea;
use bevy_ui_app::kit::select::UiSelect;
use bevy_ui_app::kit::settings::{UiSettingsGroup, UiSettingsRow};
use bevy_ui_app::kit::sheet::{SheetClosed, UiSheet};
use bevy_ui_app::kit::slider::{UiSlider, UiStepper};
use bevy_ui_app::kit::stat::UiStatCard;
use bevy_ui_app::kit::status_strip::{StatusCounts, StatusFilterChanged, UiStatusStrip};
use bevy_ui_app::kit::tabs::{TabItem, UiTabStrip};
use bevy_ui_app::kit::theme::{SurfaceKind, TextRole, UiFonts, UiTheme, surface_node};
use bevy_ui_app::kit::toast::{ToastQueue, ToastTone};
use bevy_ui_app::kit::toggle::{UiRadioGroup, UiSegmented, UiToggle};
use bevy_ui_app::{BevyUiPlugin, BevyUiStartup, UiSettings, UiShell, UserThemes, appearance};

#[derive(Resource, Default)]
struct GalleryState {
    sheet: Option<Entity>,
    popover: Option<Entity>,
    keysheet: Option<Entity>,
}

const SKIN_OPTIONS: [(&str, SkinChoice); 5] = [
    ("Auto", SkinChoice::Auto),
    ("macOS", SkinChoice::Fixed(Skin::MacOs)),
    ("Windows", SkinChoice::Fixed(Skin::Windows)),
    ("GNOME", SkinChoice::Fixed(Skin::Gnome)),
    ("KDE", SkinChoice::Fixed(Skin::Kde)),
];

const THEME_OPTIONS: [(&str, ThemeChoice); 5] = [
    ("Dark", ThemeChoice::Fixed(Theme::Dark)),
    ("Light", ThemeChoice::Fixed(Theme::Light)),
    ("Glass Dark", ThemeChoice::Fixed(Theme::LiquidGlassDark)),
    ("Glass Light", ThemeChoice::Fixed(Theme::LiquidGlassLight)),
    ("High Contrast", ThemeChoice::Fixed(Theme::HighContrast)),
];

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin("Gallery")))
        .add_plugins(
            BevyUiPlugin::new("bevy-ui-gallery")
                .title(Some("Gallery"))
                .persist(true),
        )
        .init_resource::<GalleryState>()
        .add_systems(Startup, setup.after(BevyUiStartup))
        .add_systems(Update, handle_shortcuts)
        .run();
}

fn setup(
    mut commands: Commands,
    shell: Res<UiShell>,
    theme: Res<UiTheme>,
    fonts: Res<UiFonts>,
    settings: Res<UiSettings>,
) {
    let t = theme.tokens().clone();
    let f = fonts.clone();
    let current_skin_idx = SKIN_OPTIONS
        .iter()
        .position(|(_, s)| *s == settings.0.skin)
        .unwrap_or(0);
    let current_theme_idx = THEME_OPTIONS
        .iter()
        .position(|(_, th)| *th == settings.0.theme)
        .unwrap_or(0);

    commands.entity(shell.content).with_children(|root| {
        UiScrollArea::vertical().spawn_in(root, |page| {
            page.spawn(Node {
                width: Val::Percent(100.0_f32),
                max_width: Val::Px(980.0_f32),
                padding: UiRect::all(Val::Px(24.0_f32)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(20.0_f32),
                ..default()
            })
            .with_children(|col| {
                // Header row (keeps "Controls" at top-left for zoom E2E verification)
                col.spawn(Node {
                    width: Val::Percent(100.0_f32),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn((
                        Text::new("Controls"),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::heading(),
                    ));
                    hdr.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(8.0_f32),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|btns| {
                        let keys_btn = UiButton::ghost("Shortcuts").spawn_in(btns);
                        btns.commands().entity(keys_btn).observe(
                            |_: On<Activate>,
                             mut commands: Commands,
                             mut st: ResMut<GalleryState>,
                             focus: Res<InputFocus>| {
                                toggle_keysheet(&mut commands, &mut st, focus.0);
                            },
                        );

                        let pop_btn = UiButton::secondary("Popover").spawn_in(btns);
                        btns.commands().entity(pop_btn).observe(
                            |_: On<Activate>,
                             mut commands: Commands,
                             mut st: ResMut<GalleryState>| {
                                if let Some(prev) = st.popover.take() {
                                    commands.entity(prev).despawn();
                                    return;
                                }
                                let pop = UiPopover::at(580.0_f32, 108.0_f32)
                                    .title("Quick Inspector")
                                    .width(280.0_f32)
                                    .spawn_overlay(&mut commands, |body| {
                                        body.spawn((
                                            Text::new(
                                                "Anchored OS-native popover with click-outside and Escape dismissal.",
                                            ),
                                            TextFont::default(),
                                            TextColor::WHITE,
                                            TextRole::caption(),
                                        ));
                                        UiToggle::switch("Compact chrome", false).spawn_in(body);
                                        UiToggle::checkbox("Show focus outlines", true)
                                            .spawn_in(body);
                                    });
                                commands.entity(pop).observe(
                                    |ev: On<PopoverClosed>, mut st: ResMut<GalleryState>| {
                                        if st.popover == Some(ev.entity) {
                                            st.popover = None;
                                        }
                                    },
                                );
                                st.popover = Some(pop);
                            },
                        );

                        let toast_btn = UiButton::secondary("Show toast")
                            .icon(Icon::Bell)
                            .spawn_in(btns);
                        btns.commands().entity(toast_btn).observe(
                            |_: On<Activate>, mut q: ResMut<ToastQueue>| {
                                q.push(ToastTone::Success, "Native Bevy UI toast notification");
                            },
                        );

                        let app_btn = UiButton::primary("Appearance")
                            .icon(Icon::Sliders)
                            .spawn_in(btns);
                        btns.commands().entity(app_btn).observe(
                            |_: On<Activate>,
                             mut commands: Commands,
                             mut st: ResMut<GalleryState>,
                             focus: Res<InputFocus>,
                             settings: Res<UiSettings>,
                             themes: Res<UserThemes>| {
                                if let Some(prev) = st.sheet.take() {
                                    commands.entity(prev).despawn();
                                }
                                let s = settings.0.clone();
                                let th = themes.set.clone();
                                let sheet = UiSheet::new("Appearance").spawn_overlay(
                                    &mut commands,
                                    focus.0,
                                    |body| {
                                        appearance::spawn_panel(body, &s, &th);
                                    },
                                );
                                commands.entity(sheet).observe(
                                    |ev: On<SheetClosed>,
                                     mut commands: Commands,
                                     mut st: ResMut<GalleryState>| {
                                        commands.entity(ev.entity).despawn();
                                        if st.sheet == Some(ev.entity) {
                                            st.sheet = None;
                                        }
                                    },
                                );
                                st.sheet = Some(sheet);
                            },
                        );
                    });
                });

                // KPI StatCards row
                col.spawn(Node {
                    width: Val::Percent(100.0_f32),
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(12.0_f32),
                    ..default()
                })
                .with_children(|row| {
                    UiStatCard::new("VRAM", "10.4 / 16 GB")
                        .detail("Metal M5 Pro")
                        .chip(ChipKind::Good, "Optimal")
                        .meter(0.65_f32, MeterTone::Good)
                        .spawn_in(row);
                    UiStatCard::new("Throughput", "142 tok/s")
                        .detail("Q4_K_M \u{00b7} 8k context")
                        .chip(ChipKind::Accent, "Streaming")
                        .meter(0.82_f32, MeterTone::Accent)
                        .spawn_in(row);
                    UiStatCard::new("Queue", "2 jobs")
                        .detail("1 download \u{00b7} 1 quant")
                        .chip(ChipKind::Warn, "Active")
                        .spawn_in(row);
                });

                // Buttons, Cluster Bar & Chips (keeps Primary button anchored for hot-reload E2E)
                col.spawn(surface_node(
                    SurfaceKind::Card,
                    Node {
                        width: Val::Percent(100.0_f32),
                        padding: UiRect::all(Val::Px(16.0_f32)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0_f32),
                        border: UiRect::all(Val::Px(1.0_f32)),
                        ..default()
                    },
                ))
                .with_children(|sec| {
                    sec.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(8.0_f32),
                        row_gap: Val::Px(8.0_f32),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        UiButton::primary("Primary").icon(Icon::Check).spawn_in(row);
                        UiButton::secondary("Secondary")
                            .badge(Badge::Count(3))
                            .spawn_in(row);
                        UiButton::ghost("Ghost").icon(Icon::Search).spawn_in(row);
                        UiButton::destructive("Delete")
                            .icon(Icon::Trash)
                            .spawn_in(row);
                        UiButton::secondary("Busy").busy(true).spawn_in(row);
                        UiButton::icon_only(Kind::Secondary, Icon::Gear, "Settings").spawn_in(row);
                        let cluster = UiClusterBar::new(vec![
                            ClusterItem::new(Icon::Play, "Run").active(true),
                            ClusterItem::new(Icon::Terminal, "Build"),
                            ClusterItem::new(Icon::Check, "Check"),
                            ClusterItem::new(Icon::Bell, "Notify"),
                        ])
                        .spawn_in(row);
                        row.commands().entity(cluster).observe(
                            |ev: On<ClusterPressed>, mut q: ResMut<ToastQueue>| {
                                q.push(ToastTone::Info, format!("Cluster action: {}", ev.name));
                            },
                        );
                    });
                    UiDivider::horizontal().spawn_in(sec);
                    sec.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(8.0_f32),
                        row_gap: Val::Px(8.0_f32),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        UiChip::new(ChipKind::Neutral, "Neutral").spawn_in(row);
                        UiChip::new(ChipKind::Accent, "Accent").dot().spawn_in(row);
                        UiChip::new(ChipKind::Good, "Healthy").dot().spawn_in(row);
                        UiChip::new(ChipKind::Warn, "Degraded").dot().spawn_in(row);
                        UiChip::new(ChipKind::Danger, "Blocked").dot().spawn_in(row);
                    });
                });

                // Live OS Skin & Theme Switcher
                col.spawn(surface_node(
                    SurfaceKind::Card,
                    Node {
                        width: Val::Percent(100.0_f32),
                        padding: UiRect::all(Val::Px(16.0_f32)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0_f32),
                        border: UiRect::all(Val::Px(1.0_f32)),
                        ..default()
                    },
                ))
                .with_children(|sec| {
                    sec.spawn(Node {
                        width: Val::Percent(100.0_f32),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        flex_wrap: FlexWrap::Wrap,
                        row_gap: Val::Px(8.0_f32),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Text::new("Live OS Skin & Theme"),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole::semibold(),
                        ));
                        row.spawn((
                            Text::new("Press ? for keyboard shortcuts"),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole::caption(),
                        ));
                    });

                    sec.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(12.0_f32),
                        row_gap: Val::Px(10.0_f32),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        let skin_labels: Vec<&str> =
                            SKIN_OPTIONS.iter().map(|(l, _)| *l).collect();
                        let skin_seg = UiSegmented::text_options(
                            "OS Skin",
                            skin_labels,
                            current_skin_idx,
                        )
                        .spawn_in(row);
                        row.commands().entity(skin_seg).observe(
                            |ev: On<ValueChange<usize>>, mut ui_settings: ResMut<UiSettings>| {
                                if let Some((_, choice)) = SKIN_OPTIONS.get(ev.value) {
                                    ui_settings.0.skin = *choice;
                                }
                            },
                        );

                        let theme_labels: Vec<&str> =
                            THEME_OPTIONS.iter().map(|(l, _)| *l).collect();
                        let theme_seg = UiSegmented::text_options(
                            "Theme",
                            theme_labels,
                            current_theme_idx,
                        )
                        .spawn_in(row);
                        row.commands().entity(theme_seg).observe(
                            |ev: On<ValueChange<usize>>, mut ui_settings: ResMut<UiSettings>| {
                                if let Some((_, choice)) = THEME_OPTIONS.get(ev.value) {
                                    ui_settings.0.theme = choice.clone();
                                }
                            },
                        );
                    });
                });

                // Inputs, Search, Toggles, Sliders, Select
                col.spawn(surface_node(
                    SurfaceKind::Card,
                    Node {
                        width: Val::Percent(100.0_f32),
                        padding: UiRect::all(Val::Px(16.0_f32)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0_f32),
                        border: UiRect::all(Val::Px(1.0_f32)),
                        ..default()
                    },
                ))
                .with_children(|sec| {
                    sec.spawn(Node {
                        width: Val::Percent(100.0_f32),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(12.0_f32),
                        ..default()
                    })
                    .with_children(|inputs| {
                        inputs
                            .spawn(Node {
                                flex_grow: 1.0_f32,
                                ..default()
                            })
                            .with_children(|slot| {
                                UiTextField::search("Search controls")
                                    .placeholder("Search components (Esc clears)...")
                                    .spawn_in(slot);
                            });
                        inputs
                            .spawn(Node {
                                flex_grow: 1.0_f32,
                                ..default()
                            })
                            .with_children(|slot| {
                                UiTextField::new("Filter")
                                    .placeholder("Standard text field with clipboard & IME...")
                                    .spawn_in(slot);
                            });
                    });

                    sec.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(18.0_f32),
                        row_gap: Val::Px(10.0_f32),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        UiToggle::switch("Notifications", true).spawn_in(row);
                        UiToggle::checkbox("Auto-reload themes", true).spawn_in(row);
                        UiSegmented::text_options("Density", ["Compact", "Default", "Relaxed"], 1)
                            .spawn_in(row);
                        UiStepper::new("Context", 8.0_f32, 2.0_f32, 128.0_f32, 2.0_f32)
                            .spawn_in(row);
                        UiSelect::new("Backend", ["Metal", "Vulkan", "CUDA", "CPU"], 0)
                            .width(170.0_f32)
                            .spawn_in(row);
                    });
                    UiSlider::new("Temperature", 0.7_f32, 0.0_f32, 2.0_f32)
                        .step(0.05_f32)
                        .spawn_in(sec);
                    UiMeter::new(0.72_f32)
                        .label("Model download")
                        .value_text("3.6 / 5.0 GB")
                        .tone(MeterTone::Accent)
                        .spawn_in(sec);
                    UiRadioGroup::new("Quantization", ["Q4_K_M", "Q6_K", "Q8_0"], 0).spawn_in(sec);
                });

                // Control State Matrix (Kit Board)
                col.spawn(surface_node(
                    SurfaceKind::Card,
                    Node {
                        width: Val::Percent(100.0_f32),
                        padding: UiRect::all(Val::Px(16.0_f32)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(10.0_f32),
                        border: UiRect::all(Val::Px(1.0_f32)),
                        ..default()
                    },
                ))
                .with_children(|sec| {
                    sec.spawn((
                        Text::new("Control State Matrix"),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::semibold(),
                    ));
                    sec.spawn((
                        Text::new(
                            "Forced Rest / Hover / Focus / Pressed / Disabled / Busy previews adapting per OS skin.",
                        ),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::caption(),
                    ));

                    // Column headers
                    sec.spawn(Node {
                        width: Val::Percent(100.0_f32),
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(8.0_f32),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(Node {
                            width: Val::Px(96.0_f32),
                            flex_shrink: 0.0_f32,
                            ..default()
                        });
                        for state in PreviewState::ALL {
                            hdr.spawn(Node {
                                flex_grow: 1.0_f32,
                                flex_basis: Val::Px(0.0_f32),
                                justify_content: JustifyContent::Center,
                                ..default()
                            })
                            .with_children(|c| {
                                c.spawn((
                                    Text::new(state.label()),
                                    TextFont::default(),
                                    TextColor::WHITE,
                                    TextRole::micro(),
                                ));
                            });
                        }
                    });

                    for kind in Kind::ALL {
                        sec.spawn(Node {
                            width: Val::Percent(100.0_f32),
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(8.0_f32),
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(Node {
                                width: Val::Px(96.0_f32),
                                flex_shrink: 0.0_f32,
                                ..default()
                            })
                            .with_children(|lbl| {
                                lbl.spawn((
                                    Text::new(kind.label()),
                                    TextFont::default(),
                                    TextColor::WHITE,
                                    TextRole::caption(),
                                ));
                            });
                            for state in PreviewState::ALL {
                                row.spawn(Node {
                                    flex_grow: 1.0_f32,
                                    flex_basis: Val::Px(0.0_f32),
                                    justify_content: JustifyContent::Center,
                                    ..default()
                                })
                                .with_children(|cell| {
                                    let btn = match kind {
                                        Kind::Primary => UiButton::primary("Action"),
                                        Kind::Secondary => UiButton::secondary("Action"),
                                        Kind::Ghost => UiButton::ghost("Action"),
                                        Kind::Destructive => UiButton::destructive("Delete"),
                                    };
                                    btn.preview_state(state).spawn_in(cell);
                                });
                            }
                        });
                    }
                });

                // Status Strip & OS-Native Settings Group
                col.spawn(surface_node(
                    SurfaceKind::Card,
                    Node {
                        width: Val::Percent(100.0_f32),
                        padding: UiRect::all(Val::Px(16.0_f32)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0_f32),
                        border: UiRect::all(Val::Px(1.0_f32)),
                        ..default()
                    },
                ))
                .with_children(|sec| {
                    let strip = UiStatusStrip::new(StatusCounts {
                        blocked: 2,
                        working: 4,
                        idle: 3,
                        done: 18,
                        exited: 0,
                    })
                    .spawn_in(sec);
                    sec.commands().entity(strip).observe(
                        |ev: On<StatusFilterChanged>, mut q: ResMut<ToastQueue>| {
                            q.push(
                                ToastTone::Info,
                                format!("Toggled {} status filter", ev.toggled.label()),
                            );
                        },
                    );
                });

                UiSettingsGroup::new("Workspace Preferences")
                    .subtitle("Adapts layout & borders per OS (macOS / GNOME / Windows / KDE)")
                    .spawn_in(col, |rows| {
                        UiSettingsRow::new(0, "Follow system accent")
                            .description("Sync accent colour with desktop appearance settings.")
                            .spawn_in(rows, |c| {
                                UiToggle::switch("Follow system accent", true)
                                    .hide_label()
                                    .spawn_in(c);
                            });
                        UiSettingsRow::new(1, "Hardware acceleration")
                            .description("Prefer native GPU presentation when available.")
                            .spawn_in(rows, |c| {
                                UiSelect::new("Renderer", ["Auto", "Vulkan", "Metal"], 0)
                                    .width(140.0_f32)
                                    .spawn_in(c);
                            });
                    });

                // Tabs, Disclosure, Table, Card, EmptyState
                UiTabStrip::new(
                    "Sections",
                    vec![
                        TabItem::new(1, "Overview").icon(Icon::Columns),
                        TabItem::new(2, "Telemetry").icon(Icon::Terminal).busy(),
                        TabItem::new(3, "Diff").icon(Icon::Branch).closable(),
                    ],
                    Some(1),
                )
                .add_button("New tab")
                .spawn_in(col);

                UiTable::new(
                    "Models",
                    vec![
                        TableColumn::new("Model", 2.0_f32),
                        TableColumn::new("Quant", 1.0_f32),
                        TableColumn::new("Size", 1.0_f32),
                    ],
                    vec![
                        vec![
                            "Qwen2.5-14B-Instruct".into(),
                            "Q4_K_M".into(),
                            "8.9 GB".into(),
                        ],
                        vec!["Llama-3.3-8B".into(), "Q6_K".into(), "6.6 GB".into()],
                    ],
                    Some(0),
                )
                .spawn_in(col);

                UiDisclosure::new("Reasoning & Markdown Preview", true)
                    .subtitle("CommonMark + syntax highlight")
                    .spawn_in(col, |body| {
                        spawn_markdown(
                            body,
                            "Native **Bevy 0.18** markdown with inline `code`:\n\n```rust\npub fn greet(name: &str) {\n    println!(\"hello {name}\");\n}\n```",
                            &t,
                            &f,
                        );
                    });

                let files = parse_unified(
                    "diff --git a/src/ui.rs b/src/ui.rs\n--- a/src/ui.rs\n+++ b/src/ui.rs\n@@ -1,3 +1,3 @@ fn render()\n fn render() {\n-    egui::CentralPanel::default();\n+    bevy_ui_kit::button::UiButton::primary(\"Run\");\n }\n",
                );
                spawn_diff(col, &files, &t, &f, &DiffOptions::default());

                UiCard::new("Workspace card")
                    .subtitle("Native Bevy UI")
                    .selected(true)
                    .spawn_in(col, |c| {
                        UiEmptyState::new(
                            Icon::Search,
                            "No active alerts",
                            "Everything across the native component kit is healthy.",
                        )
                        .action("Refresh")
                        .spawn_in(c);
                    });
            });
        });
    });
}

fn toggle_keysheet(commands: &mut Commands, st: &mut GalleryState, previous_focus: Option<Entity>) {
    if let Some(prev) = st.keysheet.take() {
        commands.entity(prev).despawn();
        return;
    }
    let ks = UiKeySheet::new(command_keys())
        .title("Gallery Shortcuts")
        .spawn_overlay(commands, previous_focus);
    commands
        .entity(ks)
        .observe(|ev: On<KeySheetClosed>, mut st: ResMut<GalleryState>| {
            if st.keysheet == Some(ev.entity) {
                st.keysheet = None;
            }
        });
    st.keysheet = Some(ks);
}

fn handle_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut st: ResMut<GalleryState>,
    focus: Res<InputFocus>,
    text_fields: Query<(), With<bevy_ui_app::kit::field::UiTextFieldState>>,
) {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let cmd = if cfg!(target_os = "macos") {
        keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight])
    } else {
        keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
    };
    let in_text_field = focus.0.is_some_and(|e| text_fields.contains(e));
    if (cmd || (shift && !in_text_field)) && keys.just_pressed(KeyCode::Slash) {
        toggle_keysheet(&mut commands, &mut st, focus.0);
    }
}
