//! OS-native Settings Hub showcase (ported from manta-ray's G11 Settings specification).
//!
//! Features a live OS-adapting split settings layout (macOS grouped cards, GNOME `AdwPreferencesGroup`,
//! Windows 11 `NavigationView` + `SettingsCard`, KDE Plasma Breeze form rows), interactive visual
//! OS skin swatches (`spawn_skin_swatch`), theme/accent/zoom/motion controls, and a searchable
//! keyboard shortcuts section.
//!
//! `cargo run -p bevy-ui-app --example settings`

use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy::ui_widgets::{Activate, Button as CoreButton, ValueChange};
use bevy_ui_app::core::keys::{command_keys, sheet_groups};
use bevy_ui_app::core::look::clamp_zoom;
use bevy_ui_app::core::skin::{Skin, SkinChoice};
use bevy_ui_app::core::tokens::{Rgb, Scheme, Theme, ThemeChoice};
use bevy_ui_app::kit::a11y::ax_button;
use bevy_ui_app::kit::button::UiButton;
use bevy_ui_app::kit::field::UiTextField;
use bevy_ui_app::kit::focus::FocusRing;
use bevy_ui_app::kit::icons::Icon;
use bevy_ui_app::kit::keysheet::{KeySheetClosed, UiKeySheet};
use bevy_ui_app::kit::scroll::UiScrollArea;
use bevy_ui_app::kit::select::UiSelect;
use bevy_ui_app::kit::settings::{
    UiSettingsContent, UiSettingsGroup, UiSettingsRow, spawn_skin_swatch,
};
use bevy_ui_app::kit::sidebar::{UiNavRow, UiNavRowState};
use bevy_ui_app::kit::slider::UiStepper;
use bevy_ui_app::kit::theme::{SurfaceKind, TextRole, UiTheme, rgb, rim_color, surface_node};
use bevy_ui_app::kit::toggle::{UiSegmented, UiToggle};
use bevy_ui_app::kit::toolbar::UiToolbar;
use bevy_ui_app::{
    BevyUiPlugin, BevyUiStartup, ChromeMode, CurrentLook, UiSettings, UiShell, WindowChrome,
    appearance, chrome,
};

const PAGES: [(Icon, Rgb, &str); 4] = [
    (Icon::Sliders, [0x00, 0x7a, 0xff], "Appearance"),
    (Icon::Columns, [0xaf, 0x52, 0xde], "Workspace"),
    (Icon::Terminal, [0xff, 0x95, 0x00], "Shortcuts"),
    (Icon::Gear, [0x8e, 0x8e, 0x93], "About"),
];

const SWATCH_SKINS: [(&str, Skin); 4] = [
    ("macOS", Skin::MacOs),
    ("GNOME", Skin::Gnome),
    ("Windows", Skin::Windows),
    ("KDE", Skin::Kde),
];

const THEME_PRESETS: [(&str, ThemeChoice); 6] = [
    ("Match system", ThemeChoice::System),
    ("Dark", ThemeChoice::Fixed(Theme::Dark)),
    ("Light", ThemeChoice::Fixed(Theme::Light)),
    (
        "Liquid Glass Dark",
        ThemeChoice::Fixed(Theme::LiquidGlassDark),
    ),
    (
        "Liquid Glass Light",
        ThemeChoice::Fixed(Theme::LiquidGlassLight),
    ),
    ("High Contrast", ThemeChoice::Fixed(Theme::HighContrast)),
];

#[derive(Resource, Default)]
struct SettingsHubState {
    active_page: usize,
    nav_rows: Vec<Entity>,
    pages: Vec<Entity>,
    keysheet: Option<Entity>,
}

#[derive(Component, Clone, Copy, Debug)]
struct SkinSwatchCard(Skin);

#[derive(Component)]
struct SettingsSplitContainer;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin_for(
            "System Settings",
            ChromeMode::Unified,
        )))
        .add_plugins(
            BevyUiPlugin::new("bevy-ui-settings")
                .title(Some("System Settings"))
                .chrome(ChromeMode::Unified)
                .persist(true),
        )
        .init_resource::<SettingsHubState>()
        .add_systems(Startup, setup.after(BevyUiStartup))
        .add_systems(
            Update,
            (
                sync_page_visibility,
                sync_skin_swatch_borders,
                sync_split_padding,
            ),
        )
        .run();
}

fn sync_split_padding(theme: Res<UiTheme>, mut q: Query<&mut Node, With<SettingsSplitContainer>>) {
    if !theme.is_changed() {
        return;
    }
    let pad = if bevy_ui_app::kit::theme::surface_floats(theme.tokens()) {
        UiRect {
            left: Val::Px(8.0_f32),
            bottom: Val::Px(8.0_f32),
            top: Val::Px(0.0_f32),
            right: Val::Px(0.0_f32),
        }
    } else {
        UiRect::ZERO
    };
    for mut node in &mut q {
        if node.padding != pad {
            node.padding = pad;
        }
    }
}

fn setup(
    mut commands: Commands,
    shell: Res<UiShell>,
    current: Res<CurrentLook>,
    chrome_state: Res<WindowChrome>,
    settings: Res<UiSettings>,
    mut state: ResMut<SettingsHubState>,
) {
    let scheme = current.look.tokens.scheme;
    let initial_theme_idx = THEME_PRESETS
        .iter()
        .position(|(_, t)| *t == settings.0.theme)
        .unwrap_or(0);
    let zoom_pct = (settings.0.zoom * 100.0_f32).round();
    let follow_accent = settings.0.follow_os_accent;
    let mut nav_rows = Vec::new();
    let mut pages = Vec::new();

    commands.entity(shell.content).with_children(|root| {
        chrome::spawn_toolbar(
            root,
            chrome_state.mode,
            &current.look.metrics,
            current.look.text_scale,
            chrome_state.maximised,
            UiToolbar::new().title("System Settings", None),
        );

        let initial_pad = if bevy_ui_app::kit::theme::surface_floats(&current.look.tokens) {
            UiRect {
                left: Val::Px(8.0_f32),
                bottom: Val::Px(8.0_f32),
                top: Val::Px(0.0_f32),
                right: Val::Px(0.0_f32),
            }
        } else {
            UiRect::ZERO
        };

        root.spawn((
            SettingsSplitContainer,
            Node {
                width: Val::Percent(100.0_f32),
                flex_grow: 1.0_f32,
                min_height: Val::Px(0.0_f32),
                flex_direction: FlexDirection::Row,
                padding: initial_pad,
                ..default()
            },
        ))
        .with_children(|split| {
            // Left floating macOS System Settings sidebar (adapts automatically on GNOME/Windows/KDE)
            split
                .spawn(surface_node(
                    SurfaceKind::FloatingPanel,
                    Node {
                        width: Val::Px(228.0_f32),
                        flex_shrink: 0.0_f32,
                        height: Val::Percent(100.0_f32),
                        padding: UiRect::all(Val::Px(10.0_f32)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0_f32),
                        border: UiRect::all(Val::Px(1.0_f32)),
                        ..default()
                    },
                ))
                .with_children(|side| {
                    side.spawn(Node {
                        width: Val::Percent(100.0_f32),
                        margin: UiRect::bottom(Val::Px(8.0_f32)),
                        ..default()
                    })
                    .with_children(|slot| {
                        let search = UiTextField::search("Search settings")
                            .placeholder("Search")
                            .spawn_in(slot);
                        slot.commands().entity(search).observe(
                            |ev: On<ValueChange<String>>,
                             st: Res<SettingsHubState>,
                             mut nodes: Query<&mut Node>| {
                                let q = ev.value.trim().to_ascii_lowercase();
                                for (i, &ent) in st.nav_rows.iter().enumerate() {
                                    if let Ok(mut n) = nodes.get_mut(ent) {
                                        let label = PAGES[i].2.to_ascii_lowercase();
                                        n.display = if q.is_empty() || label.contains(&q) {
                                            Display::Flex
                                        } else {
                                            Display::None
                                        };
                                    }
                                }
                            },
                        );
                    });

                    for (idx, (icon, badge_rgb, label)) in PAGES.into_iter().enumerate() {
                        let row = UiNavRow::new(label)
                            .icon(icon)
                            .icon_badge(badge_rgb)
                            .selected(idx == 0)
                            .spawn_in(side);
                        nav_rows.push(row);
                        side.commands().entity(row).observe(
                            move |_: On<Activate>,
                                  mut st: ResMut<SettingsHubState>,
                                  mut nav_q: Query<&mut UiNavRowState>| {
                                st.active_page = idx;
                                for (i, &ent) in st.nav_rows.iter().enumerate() {
                                    if let Ok(mut ns) = nav_q.get_mut(ent) {
                                        ns.selected = i == idx;
                                    }
                                }
                            },
                        );
                    }
                });

            // Right scrollable detail pane
            split
                .spawn(Node {
                    flex_grow: 1.0_f32,
                    height: Val::Percent(100.0_f32),
                    min_width: Val::Px(0.0_f32),
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|right| {
                    UiScrollArea::vertical().spawn_in(right, |scroll| {
                        // Page 0: Appearance
                        let p0 = scroll
                            .spawn((Node {
                                width: Val::Percent(100.0_f32),
                                max_width: Val::Px(780.0_f32),
                                padding: UiRect::all(Val::Px(24.0_f32)),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(20.0_f32),
                                ..default()
                            }, UiSettingsContent::default()))
                            .with_children(|col| {
                                col.spawn((
                                    Text::new("Appearance"),
                                    TextFont::default(),
                                    TextColor::WHITE,
                                    TextRole::heading(),
                                ));

                                // Visual OS Skin Picker with mini-window swatches
                                col.spawn(Node {
                                    width: Val::Percent(100.0_f32),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(8.0_f32),
                                    ..default()
                                })
                                .with_children(|sec| {
                                    sec.spawn((
                                        Text::new("Desktop Skin"),
                                        TextFont::default(),
                                        TextColor::WHITE,
                                        TextRole::semibold(),
                                    ));
                                    sec.spawn((
                                        Text::new(
                                            "Click any desktop preview to switch window chrome, typography, focus rings, and control geometry live.",
                                        ),
                                        TextFont::default(),
                                        TextColor::WHITE,
                                        TextRole::caption(),
                                    ));

                                    sec.spawn(Node {
                                        width: Val::Percent(100.0_f32),
                                        flex_direction: FlexDirection::Row,
                                        flex_wrap: FlexWrap::Wrap,
                                        column_gap: Val::Px(12.0_f32),
                                        row_gap: Val::Px(12.0_f32),
                                        ..default()
                                    })
                                    .with_children(|grid| {
                                        for (label, skin) in SWATCH_SKINS {
                                            let card = grid
                                                .spawn((
                                                    Node {
                                                        width: Val::Px(168.0_f32),
                                                        padding: UiRect::all(Val::Px(10.0_f32)),
                                                        flex_direction: FlexDirection::Column,
                                                        row_gap: Val::Px(8.0_f32),
                                                        align_items: AlignItems::Center,
                                                        border: UiRect::all(Val::Px(2.0_f32)),
                                                        border_radius: BorderRadius::all(
                                                            Val::Px(10.0_f32),
                                                        ),
                                                        ..default()
                                                    },
                                                    BackgroundColor(Color::NONE),
                                                    BorderColor::all(Color::NONE),
                                                    CoreButton,
                                                    Hovered::default(),
                                                    TabIndex(0),
                                                    FocusRing::default(),
                                                    ax_button(format!("Select {label} skin")),
                                                    SkinSwatchCard(skin),
                                                ))
                                                .with_children(|c| {
                                                    spawn_skin_swatch(c, skin, scheme);
                                                    c.spawn((
                                                        Text::new(label),
                                                        TextFont::default(),
                                                        TextColor::WHITE,
                                                        TextRole::semibold(),
                                                    ));
                                                })
                                                .id();
                                            grid.commands().entity(card).observe(
                                                move |_: On<Activate>,
                                                      mut ui_settings: ResMut<UiSettings>| {
                                                    ui_settings.0.skin = SkinChoice::Fixed(skin);
                                                },
                                            );
                                        }
                                    });
                                });

                                UiSettingsGroup::new("Theme & Colour")
                                    .subtitle("Built-in dark, light, liquid glass, and high-contrast themes.")
                                    .spawn_in(col, |rows| {
                                        UiSettingsRow::new(0, "Colour scheme")
                                            .description("Match OS dark/light preference or lock to a preset.")
                                            .spawn_in(rows, |c| {
                                                let labels: Vec<&str> = THEME_PRESETS
                                                    .iter()
                                                    .map(|(l, _)| *l)
                                                    .collect();
                                                let sel = UiSelect::new(
                                                    "Theme",
                                                    labels,
                                                    initial_theme_idx,
                                                )
                                                .width(200.0_f32)
                                                .spawn_in(c);
                                                c.commands().entity(sel).observe(
                                                    |ev: On<ValueChange<usize>>,
                                                     mut ui_settings: ResMut<UiSettings>| {
                                                        if let Some((_, th)) =
                                                            THEME_PRESETS.get(ev.value)
                                                        {
                                                            ui_settings.0.theme = th.clone();
                                                        }
                                                    },
                                                );
                                            });

                                        UiSettingsRow::new(1, "Follow system accent")
                                            .description("Use the OS accent colour instead of the theme default.")
                                            .spawn_in(rows, |c| {
                                                let sw = UiToggle::switch(
                                                    "Follow system accent",
                                                    follow_accent,
                                                )
                                                .hide_label()
                                                .spawn_in(c);
                                                c.commands().entity(sw).observe(
                                                    |ev: On<ValueChange<bool>>,
                                                     mut ui_settings: ResMut<UiSettings>| {
                                                        ui_settings.0.follow_os_accent = ev.value;
                                                    },
                                                );
                                            });
                                    });

                                UiSettingsGroup::new("Typography & Motion")
                                    .subtitle("WCAG-compliant text scaling and OS-native motion curves.")
                                    .spawn_in(col, |rows| {
                                        UiSettingsRow::new(0, "Text size")
                                            .description("Scales body and control labels cleanly.")
                                            .spawn_in(rows, |c| {
                                                let labels: Vec<&str> = appearance::TEXT_SIZES
                                                    .iter()
                                                    .map(|(l, _)| *l)
                                                    .collect();
                                                let seg = UiSegmented::text_options(
                                                    "Text size",
                                                    labels,
                                                    1,
                                                )
                                                .spawn_in(c);
                                                c.commands().entity(seg).observe(
                                                    |ev: On<ValueChange<usize>>,
                                                     mut ui_settings: ResMut<UiSettings>| {
                                                        if let Some((_, scale)) =
                                                            appearance::TEXT_SIZES.get(ev.value)
                                                        {
                                                            ui_settings.0.text_scale = *scale;
                                                        }
                                                    },
                                                );
                                            });

                                        UiSettingsRow::new(1, "Interface zoom (%)")
                                            .description("Ctrl+= / Ctrl+- / Ctrl+0 also adjust zoom.")
                                            .spawn_in(rows, |c| {
                                                let step = UiStepper::new(
                                                    "Zoom",
                                                    zoom_pct,
                                                    70.0_f32,
                                                    200.0_f32,
                                                    10.0_f32,
                                                )
                                                .spawn_in(c);
                                                c.commands().entity(step).observe(
                                                    |ev: On<ValueChange<f32>>,
                                                     mut ui_settings: ResMut<UiSettings>| {
                                                        ui_settings.0.zoom =
                                                            clamp_zoom(ev.value / 100.0_f32);
                                                    },
                                                );
                                            });

                                        UiSettingsRow::new(2, "Reduce motion")
                                            .description("Shortens transitions and disables springs.")
                                            .spawn_in(rows, |c| {
                                                let seg = UiSegmented::text_options(
                                                    "Reduce motion",
                                                    ["System", "On", "Off"],
                                                    0,
                                                )
                                                .spawn_in(c);
                                                c.commands().entity(seg).observe(
                                                    |ev: On<ValueChange<usize>>,
                                                     mut ui_settings: ResMut<UiSettings>| {
                                                        ui_settings.0.reduced_motion =
                                                            match ev.value {
                                                                1 => Some(true),
                                                                2 => Some(false),
                                                                _ => None,
                                                            };
                                                    },
                                                );
                                            });
                                    });
                            })
                            .id();
                        pages.push(p0);

                        // Page 1: Workspace
                        let p1 = scroll
                            .spawn((Node {
                                width: Val::Percent(100.0_f32),
                                max_width: Val::Px(780.0_f32),
                                padding: UiRect::all(Val::Px(24.0_f32)),
                                display: Display::None,
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(20.0_f32),
                                ..default()
                            }, UiSettingsContent::default()))
                            .with_children(|col| {
                                col.spawn((
                                    Text::new("Workspace"),
                                    TextFont::default(),
                                    TextColor::WHITE,
                                    TextRole::heading(),
                                ));
                                UiSettingsGroup::new("Layout & Persistence")
                                    .subtitle("Saved automatically per application ID.")
                                    .spawn_in(col, |rows| {
                                        UiSettingsRow::new(0, "Remember window geometry")
                                            .description("Restore window bounds and maximised state across launches.")
                                            .spawn_in(rows, |c| {
                                                UiToggle::switch("Remember window geometry", true)
                                                    .hide_label()
                                                    .spawn_in(c);
                                            });
                                        UiSettingsRow::new(1, "Default table density")
                                            .description("Row height used by data views and lists.")
                                            .spawn_in(rows, |c| {
                                                UiSegmented::text_options(
                                                    "Density",
                                                    ["Compact", "Default", "Relaxed"],
                                                    1,
                                                )
                                                .spawn_in(c);
                                            });
                                        UiSettingsRow::new(2, "Hot-reload user themes")
                                            .description("Watch themes/*.json and apply edits live.")
                                            .spawn_in(rows, |c| {
                                                UiToggle::switch("Hot-reload user themes", true)
                                                    .hide_label()
                                                    .spawn_in(c);
                                            });
                                    });
                            })
                            .id();
                        pages.push(p1);

                        // Page 2: Shortcuts
                        let p2 = scroll
                            .spawn((Node {
                                width: Val::Percent(100.0_f32),
                                max_width: Val::Px(780.0_f32),
                                padding: UiRect::all(Val::Px(24.0_f32)),
                                display: Display::None,
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(16.0_f32),
                                ..default()
                            }, UiSettingsContent::default()))
                            .with_children(|col| {
                                col.spawn(Node {
                                    width: Val::Percent(100.0_f32),
                                    flex_direction: FlexDirection::Row,
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_children(|hdr| {
                                    hdr.spawn((
                                        Text::new("Keyboard Shortcuts"),
                                        TextFont::default(),
                                        TextColor::WHITE,
                                        TextRole::heading(),
                                    ));
                                    let btn = UiButton::secondary("Open Interactive Sheet")
                                        .icon(Icon::Search)
                                        .spawn_in(hdr);
                                    hdr.commands().entity(btn).observe(
                                        |_: On<Activate>,
                                         mut commands: Commands,
                                         mut st: ResMut<SettingsHubState>,
                                         focus: Res<InputFocus>| {
                                            if let Some(prev) = st.keysheet.take() {
                                                commands.entity(prev).despawn();
                                            }
                                            let ks = UiKeySheet::new(command_keys())
                                                .spawn_overlay(&mut commands, focus.0);
                                            commands.entity(ks).observe(
                                                |ev: On<KeySheetClosed>,
                                                 mut st: ResMut<SettingsHubState>| {
                                                    if st.keysheet == Some(ev.entity) {
                                                        st.keysheet = None;
                                                    }
                                                },
                                            );
                                            st.keysheet = Some(ks);
                                        },
                                    );
                                });

                                for grp in sheet_groups(&command_keys()) {
                                    UiSettingsGroup::new(grp.group).spawn_in(col, |rows| {
                                        for (idx, entry) in grp.entries.into_iter().enumerate() {
                                            UiSettingsRow::new(idx, entry.label)
                                                .description(entry.description)
                                                .spawn_in(rows, |c| {
                                                    UiKeySheet::spawn_kbd(c, entry.keys);
                                                });
                                        }
                                    });
                                }
                            })
                            .id();
                        pages.push(p2);

                        // Page 3: About
                        let p3 = scroll
                            .spawn(Node {
                                width: Val::Percent(100.0_f32),
                                max_width: Val::Px(780.0_f32),
                                padding: UiRect::all(Val::Px(24.0_f32)),
                                display: Display::None,
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(16.0_f32),
                                ..default()
                            })
                            .with_children(|col| {
                                col.spawn((
                                    Text::new("About bevy-ui"),
                                    TextFont::default(),
                                    TextColor::WHITE,
                                    TextRole::heading(),
                                ));
                                UiSettingsGroup::new("Runtime").spawn_in(col, |rows| {
                                    UiSettingsRow::new(0, "Renderer")
                                        .description("Native Bevy 0.18 ECS UI (zero egui)")
                                        .spawn_in(rows, |c| {
                                            UiKeySheet::spawn_kbd(c, "v0.2.0");
                                        });
                                    UiSettingsRow::new(1, "Accessibility")
                                        .description("AccessKit bridged to VoiceOver, Narrator & Orca")
                                        .spawn_in(rows, |c| {
                                            UiKeySheet::spawn_kbd(c, "WCAG 2.2 AA");
                                        });
                                });
                            })
                            .id();
                        pages.push(p3);
                    });
                });
        });
    });

    state.nav_rows = nav_rows;
    state.pages = pages;
}

fn sync_page_visibility(state: Res<SettingsHubState>, mut nodes: Query<&mut Node>) {
    if !state.is_changed() {
        return;
    }
    for (idx, &page) in state.pages.iter().enumerate() {
        if let Ok(mut n) = nodes.get_mut(page) {
            n.display = if idx == state.active_page {
                Display::Flex
            } else {
                Display::None
            };
        }
    }
}

fn sync_skin_swatch_borders(
    theme: Res<UiTheme>,
    current: Res<CurrentLook>,
    mut cards: Query<(
        Ref<SkinSwatchCard>,
        Ref<Hovered>,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let global_dirty = theme.is_changed() || current.is_changed();
    let t = theme.tokens();
    let active_skin = current.look.skin;
    for (card, hov, mut bg, mut border) in &mut cards {
        if !global_dirty && !card.is_changed() && !hov.is_changed() {
            continue;
        }
        let selected = card.0 == active_skin;
        let fill = if selected {
            let mix = if t.scheme == Scheme::Light {
                0.08_f32
            } else {
                0.14_f32
            };
            bevy_ui_app::kit::theme::lerp_rgb(t.card, t.accent, mix)
        } else if hov.get() {
            bevy_ui_app::kit::controls::fg_wash(t, t.card, 0.06_f32)
        } else {
            t.card
        };
        bg.0 = rgb(fill);
        border.set_all(if selected {
            rgb(t.accent)
        } else if hov.get() {
            rim_color(t)
        } else {
            Color::NONE
        });
    }
}
