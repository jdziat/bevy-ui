//! Full native Bevy 0.18 component gallery with a live Appearance sheet.
//!
//! `cargo run -p bevy-ui-app --example gallery`

use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use bevy_ui_app::kit::button::{Badge, Kind, UiButton};
use bevy_ui_app::kit::card::UiCard;
use bevy_ui_app::kit::chip::{ChipKind, UiChip};
use bevy_ui_app::kit::diff::{DiffOptions, parse_unified, spawn_diff};
use bevy_ui_app::kit::disclosure::UiDisclosure;
use bevy_ui_app::kit::divider::UiDivider;
use bevy_ui_app::kit::empty::UiEmptyState;
use bevy_ui_app::kit::field::UiTextField;
use bevy_ui_app::kit::icons::Icon;
use bevy_ui_app::kit::list::{TableColumn, UiTable};
use bevy_ui_app::kit::markdown::spawn_markdown;
use bevy_ui_app::kit::meter::{MeterTone, UiMeter};
use bevy_ui_app::kit::scroll::UiScrollArea;
use bevy_ui_app::kit::select::UiSelect;
use bevy_ui_app::kit::sheet::{SheetClosed, UiSheet};
use bevy_ui_app::kit::slider::{UiSlider, UiStepper};
use bevy_ui_app::kit::stat::UiStatCard;
use bevy_ui_app::kit::tabs::{TabItem, UiTabStrip};
use bevy_ui_app::kit::theme::{SurfaceKind, TextRole, UiFonts, UiTheme, surface_node};
use bevy_ui_app::kit::toast::{ToastQueue, ToastTone};
use bevy_ui_app::kit::toggle::{UiRadioGroup, UiSegmented, UiToggle};
use bevy_ui_app::{BevyUiPlugin, BevyUiStartup, UiSettings, UiShell, UserThemes, appearance};

#[derive(Resource, Default)]
struct GalleryState {
    sheet: Option<Entity>,
}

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
        .run();
}

fn setup(mut commands: Commands, shell: Res<UiShell>, theme: Res<UiTheme>, fonts: Res<UiFonts>) {
    let t = theme.tokens().clone();
    let f = fonts.clone();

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
                // Header row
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
                        ..default()
                    })
                    .with_children(|btns| {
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
                        .detail("Q4_K_M · 8k context")
                        .chip(ChipKind::Accent, "Streaming")
                        .meter(0.82_f32, MeterTone::Accent)
                        .spawn_in(row);
                    UiStatCard::new("Queue", "2 jobs")
                        .detail("1 download · 1 quant")
                        .chip(ChipKind::Warn, "Active")
                        .spawn_in(row);
                });

                // Buttons & Chips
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
                        UiButton::secondary("Secondary").badge(Badge::Count(3)).spawn_in(row);
                        UiButton::ghost("Ghost").icon(Icon::Search).spawn_in(row);
                        UiButton::destructive("Delete").icon(Icon::Trash).spawn_in(row);
                        UiButton::secondary("Busy").busy(true).spawn_in(row);
                        UiButton::icon_only(Kind::Secondary, Icon::Gear, "Settings").spawn_in(row);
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

                // Inputs, Toggles, Sliders, Select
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
                    UiTextField::new("Filter")
                        .placeholder("Type to edit (native Bevy TextField with clipboard & IME)...")
                        .spawn_in(sec);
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
                        vec!["Qwen2.5-14B-Instruct".into(), "Q4_K_M".into(), "8.9 GB".into()],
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
