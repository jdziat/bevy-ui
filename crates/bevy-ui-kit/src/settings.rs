//! OS-native settings groups, rows, and visual skin swatches (`UiSettingsGroup`, `UiSettingsRow`,
//! and [`spawn_skin_swatch`]), ported from manta-ray's G11 settings specification.
//!
//! Each OS skin renders settings groups the way its native Settings app does:
//! - **macOS**: 44 px rows inside a radius-10 card with inset hairlines and sentence-case semibold label.
//! - **GNOME 48 (`AdwPreferencesGroup`)**: 50 px rows inside a radius-12 boxed list card with full hairlines and bold title.
//! - **Windows 11 (`SettingsCard`)**: separate 60 px elevated cards stacked 4 px apart (radius 6, crisp elevation border).
//! - **KDE Plasma 6 (Breeze)**: clean form rows with hairline section header and subtle Breeze spacing.

use bevy::prelude::*;
use bevy::ui::{BorderRadius, BoxShadow};
use bevy_ui_core::skin::Skin;
use bevy_ui_core::tokens::macos_spacing as mac;
use bevy_ui_core::tokens::{Scheme, TermScheme, Theme, Tokens};

use crate::controls::{fg_wash, windows_control_edge};
use crate::theme::{TextRole, TextSizeRole, UiTheme, lerp_rgb, rgb, rim_color};

#[derive(Component, Clone, Copy, Debug)]
struct SettingsGroupHeader;

#[derive(Component)]
struct SettingsSectionLabel;

#[derive(Component)]
struct SettingsRowLabels;

#[derive(Component, Clone, Copy, Debug)]
struct SettingsGroupBody;

#[derive(Component, Clone, Copy, Debug)]
struct SettingsRowNode {
    index: usize,
}

/// A grouped section of settings rows that adapts its chrome to the active OS skin.
#[derive(Clone, Debug)]
pub struct UiSettingsGroup {
    pub title: String,
    pub subtitle: Option<String>,
}

impl UiSettingsGroup {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Spawn the settings group and populate its rows using [`UiSettingsRow::spawn_in`].
    pub fn spawn_in(
        self,
        parent: &mut ChildSpawnerCommands,
        build_rows: impl FnOnce(&mut ChildSpawnerCommands),
    ) -> Entity {
        let title = self.title;
        let subtitle = self.subtitle;
        let mut cmd = parent.spawn(Node {
            width: Val::Percent(100.0_f32),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(mac::STEP),
            ..default()
        });
        let id = cmd.id();
        cmd.with_children(|col| {
            col.spawn((
                Node {
                    width: Val::Percent(100.0_f32),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0_f32),
                    padding: UiRect::horizontal(Val::Px(4.0_f32)),
                    ..default()
                },
                SettingsGroupHeader,
            ))
            .with_children(|hdr| {
                hdr.spawn((
                    SettingsSectionLabel,
                    Text::new(title),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::semibold(),
                ));
                if let Some(sub) = subtitle {
                    hdr.spawn((
                        Text::new(sub),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::caption(),
                    ));
                }
            });

            col.spawn((
                Node {
                    width: Val::Percent(100.0_f32),
                    flex_direction: FlexDirection::Column,
                    border: UiRect::all(Val::Px(1.0_f32)),
                    border_radius: BorderRadius::all(Val::Px(10.0_f32)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                BorderColor::all(Color::NONE),
                SettingsGroupBody,
            ))
            .with_children(build_rows);
        });
        id
    }
}

/// One row inside a [`UiSettingsGroup`]: title + optional description on the left, trailing control on the right.
#[derive(Clone, Debug)]
pub struct UiSettingsRow {
    pub index: usize,
    pub title: String,
    pub description: Option<String>,
}

impl UiSettingsRow {
    pub fn new(index: usize, title: impl Into<String>) -> Self {
        Self {
            index,
            title: title.into(),
            description: None,
        }
    }

    pub fn description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    pub fn spawn_in(
        self,
        parent: &mut ChildSpawnerCommands,
        build_control: impl FnOnce(&mut ChildSpawnerCommands),
    ) -> Entity {
        let index = self.index;
        let title = self.title;
        let description = self.description;
        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                min_height: Val::Px(50.0_f32),
                padding: UiRect::axes(Val::Px(16.0_f32), Val::Px(10.0_f32)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: Val::Px(16.0_f32),
                border: UiRect::top(if index == 0 {
                    Val::Px(0.0_f32)
                } else {
                    Val::Px(1.0_f32)
                }),
                ..default()
            },
            BackgroundColor(Color::NONE),
            BorderColor::all(Color::NONE),
            SettingsRowNode { index },
        ));
        let id = cmd.id();
        cmd.with_children(|row| {
            row.spawn((
                SettingsRowLabels,
                Node {
                    flex_grow: 1.0_f32,
                    flex_shrink: 1.0_f32,
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0_f32),
                    ..default()
                },
            ))
            .with_children(|meta| {
                meta.spawn((
                    Text::new(title),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::semibold(),
                ));
                if let Some(desc) = description {
                    meta.spawn((
                        Text::new(desc),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::caption(),
                    ));
                }
            });

            row.spawn(Node {
                flex_shrink: 0.0_f32,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0_f32),
                ..default()
            })
            .with_children(build_control);
        });
        id
    }
}

/// Spawn a miniature OS window preview swatch for `skin` at `scheme` (ported from manta-ray's
/// `pages_look.rs` swatch renderer). Shows authentic window chrome (macOS traffic lights,
/// GNOME wash close disc, Windows 11 caption glyphs, KDE Breeze slots), sidebar + card + accent bar.
pub fn spawn_skin_swatch(parent: &mut ChildSpawnerCommands, skin: Skin, scheme: Scheme) -> Entity {
    let base_theme = match scheme {
        Scheme::Dark => Theme::Dark,
        Scheme::Light => Theme::Light,
    };
    let t: Tokens = Tokens::for_look_user_scheme(base_theme, false, skin, None, TermScheme::Follow);
    let corner = if t.is_macos_family() || t.gnome_flat {
        10.0_f32
    } else if t.windows_fluent {
        6.0_f32
    } else {
        5.0_f32
    };

    let mut cmd = parent.spawn((
        Node {
            width: Val::Px(136.0_f32),
            height: Val::Px(82.0_f32),
            flex_direction: FlexDirection::Column,
            border: UiRect::all(Val::Px(1.0_f32)),
            border_radius: BorderRadius::all(Val::Px(corner)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(rgb(t.app_bg)),
        BorderColor::all(rgb(t.line)),
    ));
    let id = cmd.id();

    cmd.with_children(|win| {
        // Mini titlebar
        win.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                height: Val::Px(18.0_f32),
                padding: UiRect::horizontal(Val::Px(7.0_f32)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: if t.is_macos_family() {
                    JustifyContent::FlexStart
                } else {
                    JustifyContent::FlexEnd
                },
                column_gap: Val::Px(4.0_f32),
                border: UiRect::bottom(Val::Px(1.0_f32)),
                ..default()
            },
            BackgroundColor(rgb(t.dune)),
            BorderColor::all(rgb(lerp_rgb(t.dune, t.line, 0.7_f32))),
        ))
        .with_children(|bar| {
            if t.is_macos_family() {
                for c in [[255, 95, 87], [254, 188, 46], [40, 200, 64]] {
                    bar.spawn((
                        Node {
                            width: Val::Px(6.0_f32),
                            height: Val::Px(6.0_f32),
                            border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                            ..default()
                        },
                        BackgroundColor(rgb(c)),
                    ));
                }
            } else if t.gnome_flat {
                bar.spawn((
                    Node {
                        width: Val::Px(9.0_f32),
                        height: Val::Px(9.0_f32),
                        border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                        ..default()
                    },
                    BackgroundColor(rgb(fg_wash(&t, t.dune, 0.14_f32))),
                ));
            } else if t.windows_fluent {
                for _ in 0..3 {
                    bar.spawn((
                        Node {
                            width: Val::Px(7.0_f32),
                            height: Val::Px(2.0_f32),
                            ..default()
                        },
                        BackgroundColor(rgb(t.text_dim)),
                    ));
                }
            } else {
                for _ in 0..3 {
                    bar.spawn((
                        Node {
                            width: Val::Px(6.0_f32),
                            height: Val::Px(6.0_f32),
                            border_radius: BorderRadius::all(Val::Px(2.0_f32)),
                            ..default()
                        },
                        BackgroundColor(rgb(lerp_rgb(t.dune, t.text_dim, 0.45_f32))),
                    ));
                }
            }
        });

        // Mini body: sidebar + main content with miniature accent primary button
        win.spawn(Node {
            width: Val::Percent(100.0_f32),
            flex_grow: 1.0_f32,
            flex_direction: FlexDirection::Row,
            padding: UiRect::all(Val::Px(if t.is_macos_family() {
                5.0_f32
            } else {
                0.0_f32
            })),
            column_gap: Val::Px(if t.is_macos_family() {
                5.0_f32
            } else {
                0.0_f32
            }),
            ..default()
        })
        .with_children(|body| {
            // Mini sidebar
            body.spawn((
                Node {
                    width: Val::Px(36.0_f32),
                    height: Val::Percent(100.0_f32),
                    padding: UiRect::all(Val::Px(5.0_f32)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0_f32),
                    border_radius: BorderRadius::all(Val::Px(if t.is_macos_family() {
                        6.0_f32
                    } else {
                        0.0_f32
                    })),
                    border: if t.is_macos_family() {
                        UiRect::all(Val::Px(1.0_f32))
                    } else {
                        UiRect::right(Val::Px(1.0_f32))
                    },
                    ..default()
                },
                BackgroundColor(rgb(t.dune)),
                BorderColor::all(rgb(t.line)),
            ))
            .with_children(|sb| {
                // Selected row pill
                sb.spawn((
                    Node {
                        width: Val::Percent(100.0_f32),
                        height: Val::Px(7.0_f32),
                        border_radius: BorderRadius::all(Val::Px(3.0_f32)),
                        ..default()
                    },
                    BackgroundColor(rgb(lerp_rgb(t.dune, t.accent, 0.30_f32))),
                ));
                for _ in 0..2 {
                    sb.spawn((
                        Node {
                            width: Val::Percent(82.0_f32),
                            height: Val::Px(5.0_f32),
                            border_radius: BorderRadius::all(Val::Px(2.0_f32)),
                            ..default()
                        },
                        BackgroundColor(rgb(lerp_rgb(t.dune, t.text_dim, 0.25_f32))),
                    ));
                }
            });

            // Mini main pane
            body.spawn(Node {
                flex_grow: 1.0_f32,
                height: Val::Percent(100.0_f32),
                padding: UiRect::all(Val::Px(6.0_f32)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|main| {
                // Mini card
                main.spawn((
                    Node {
                        width: Val::Percent(100.0_f32),
                        height: Val::Px(26.0_f32),
                        padding: UiRect::all(Val::Px(5.0_f32)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        border: UiRect::all(Val::Px(1.0_f32)),
                        border_radius: BorderRadius::all(Val::Px(
                            if t.windows_fluent || t.kde_flat {
                                4.0_f32
                            } else {
                                6.0_f32
                            },
                        )),
                        ..default()
                    },
                    BackgroundColor(rgb(t.card)),
                    BorderColor::all(rgb(t.line)),
                ))
                .with_children(|card| {
                    card.spawn((
                        Node {
                            width: Val::Percent(68.0_f32),
                            height: Val::Px(4.0_f32),
                            border_radius: BorderRadius::all(Val::Px(2.0_f32)),
                            ..default()
                        },
                        BackgroundColor(rgb(lerp_rgb(t.card, t.text, 0.65_f32))),
                    ));
                    card.spawn((
                        Node {
                            width: Val::Percent(45.0_f32),
                            height: Val::Px(3.0_f32),
                            border_radius: BorderRadius::all(Val::Px(2.0_f32)),
                            ..default()
                        },
                        BackgroundColor(rgb(lerp_rgb(t.card, t.text_dim, 0.55_f32))),
                    ));
                });

                // Mini action pill row
                main.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(5.0_f32),
                    ..default()
                })
                .with_children(|btns| {
                    let btn_r = if t.is_macos_family() {
                        999.0_f32
                    } else if t.gnome_flat {
                        4.0_f32
                    } else {
                        2.0_f32
                    };
                    btns.spawn((
                        Node {
                            width: Val::Px(28.0_f32),
                            height: Val::Px(10.0_f32),
                            border_radius: BorderRadius::all(Val::Px(btn_r)),
                            ..default()
                        },
                        BackgroundColor(rgb(t.accent)),
                    ));
                    btns.spawn((
                        Node {
                            width: Val::Px(22.0_f32),
                            height: Val::Px(10.0_f32),
                            border_radius: BorderRadius::all(Val::Px(btn_r)),
                            ..default()
                        },
                        BackgroundColor(rgb(lerp_rgb(t.app_bg, t.text, 0.14_f32))),
                    ));
                });
            });
        });
    });

    id
}

/// Add to a preferences content column to opt into the macOS pane inset and group spacing.
/// The authored node spacing is preserved on other skins, including when switching skins live.
#[derive(Component, Default)]
pub struct UiSettingsContent {
    authored: Option<(UiRect, Val)>,
}

fn sync_settings_content(
    theme: Res<UiTheme>,
    mut panes: Query<(&mut UiSettingsContent, &mut Node)>,
) {
    let macos = theme.tokens().is_macos_family();
    for (mut pane, mut node) in &mut panes {
        if macos {
            if pane.authored.is_none() {
                pane.authored = Some((node.padding, node.row_gap));
                node.padding = UiRect::all(Val::Px(mac::PREFERENCES_INSET));
                node.row_gap = Val::Px(mac::GROUP_GAP);
            }
        } else if let Some((padding, gap)) = pane.authored {
            pane.authored = None;
            node.padding = padding;
            node.row_gap = gap;
        }
    }
}

/// Plugin synchronizing [`UiSettingsGroup`] and [`UiSettingsRow`] geometry with the active OS skin.
pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            (
                sync_settings_groups,
                sync_settings_rows,
                sync_settings_labels,
                sync_settings_content,
            )
                .before(crate::theme::ThemeSyncSet),
        );
    }
}

fn sync_settings_labels(
    theme: Res<UiTheme>,
    mut labels: Query<(Ref<SettingsSectionLabel>, &mut TextRole)>,
    mut stacks: Query<&mut Node, Or<(With<SettingsGroupHeader>, With<SettingsRowLabels>)>>,
) {
    let macos = theme.tokens().is_macos_family();
    let size = if macos {
        TextSizeRole::Caption
    } else {
        TextSizeRole::Body
    };
    for mut stack in &mut stacks {
        let gap = Val::Px(if macos { mac::TIGHT } else { 2.0 });
        if stack.row_gap != gap {
            stack.row_gap = gap;
        }
    }
    for (label, mut role) in &mut labels {
        if (theme.is_changed() || label.is_added()) && role.size != size {
            role.size = size;
        }
    }
}

type SettingsGroupBodyQuery<'a> = (
    Ref<'a, SettingsGroupBody>,
    &'a mut Node,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    Option<&'a mut BoxShadow>,
);

fn sync_settings_groups(theme: Res<UiTheme>, mut bodies: Query<SettingsGroupBodyQuery<'_>>) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    for (body_ref, mut node, mut bg, mut border, shadow) in &mut bodies {
        if !theme_changed && !body_ref.is_added() && !body_ref.is_changed() {
            continue;
        }
        if t.windows_fluent {
            // Windows 11 SettingsCards are individual cards stacked 4 px apart, so the group container is transparent.
            node.row_gap = Val::Px(4.0_f32);
            node.border = UiRect::all(Val::Px(0.0_f32));
            node.border_radius = BorderRadius::all(Val::Px(0.0_f32));
            bg.0 = Color::NONE;
            *border = BorderColor::all(Color::NONE);
        } else if t.gnome_flat {
            // AdwPreferencesGroup: radius 12 boxed card, zero stroke (light relies on subtle shadow/card contrast).
            node.row_gap = Val::Px(0.0_f32);
            node.border = UiRect::all(Val::Px(if t.scheme == Scheme::Light {
                1.0_f32
            } else {
                0.0_f32
            }));
            node.border_radius = BorderRadius::all(Val::Px(12.0_f32));
            bg.0 = rgb(t.card);
            *border = BorderColor::all(if t.scheme == Scheme::Light {
                rgb(lerp_rgb(t.app_bg, t.line, 0.65_f32))
            } else {
                Color::NONE
            });
        } else if t.kde_flat {
            node.row_gap = Val::Px(0.0_f32);
            node.border = UiRect::all(Val::Px(1.0_f32));
            node.border_radius = BorderRadius::all(Val::Px(5.0_f32));
            bg.0 = rgb(t.card);
            *border = BorderColor::all(rgb(t.line));
        } else {
            // macOS System Settings grouped card (radius 10, subtle rim)
            node.row_gap = Val::Px(0.0_f32);
            node.border = UiRect::all(Val::Px(1.0_f32));
            node.border_radius = BorderRadius::all(Val::Px(10.0_f32));
            bg.0 = rgb(t.card);
            *border = BorderColor::all(rim_color(t));
        }
        if let Some(mut s) = shadow {
            s.0.clear();
        }
    }
}

fn sync_settings_rows(
    theme: Res<UiTheme>,
    mut rows: Query<(
        Ref<SettingsRowNode>,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let dirty = theme.is_changed();
    let t = theme.tokens();
    for (row, mut node, mut bg, mut border) in &mut rows {
        if !dirty && !row.is_changed() {
            continue;
        }
        if t.windows_fluent {
            node.min_height = Val::Px(58.0_f32);
            node.padding = UiRect::axes(Val::Px(16.0_f32), Val::Px(12.0_f32));
            node.border = UiRect::all(Val::Px(1.0_f32));
            node.border_radius = BorderRadius::all(Val::Px(6.0_f32));
            bg.0 = rgb(t.card);
            *border = BorderColor::all(rgb(windows_control_edge(t)));
        } else if t.gnome_flat {
            node.min_height = Val::Px(50.0_f32);
            node.padding = UiRect::axes(Val::Px(16.0_f32), Val::Px(11.0_f32));
            node.border = UiRect::top(if row.index == 0 {
                Val::Px(0.0_f32)
            } else {
                Val::Px(1.0_f32)
            });
            node.border_radius = BorderRadius::all(Val::Px(0.0_f32));
            bg.0 = Color::NONE;
            *border = BorderColor::all(rgb(lerp_rgb(t.card, t.line, 0.7_f32)));
        } else if t.kde_flat {
            node.min_height = Val::Px(46.0_f32);
            node.padding = UiRect::axes(Val::Px(14.0_f32), Val::Px(9.0_f32));
            node.border = UiRect::top(if row.index == 0 {
                Val::Px(0.0_f32)
            } else {
                Val::Px(1.0_f32)
            });
            node.border_radius = BorderRadius::all(Val::Px(0.0_f32));
            bg.0 = Color::NONE;
            *border = BorderColor::all(rgb(t.line));
        } else {
            // macOS 44 px grouped rows
            node.min_height = Val::Px(if t.is_macos_family() {
                mac::SETTINGS_ROW
            } else {
                44.0
            });
            node.padding = if t.is_macos_family() {
                UiRect::axes(Val::Px(mac::WINDOW_INSET), Val::Px(mac::STEP))
            } else {
                UiRect::axes(Val::Px(14.0), Val::Px(9.0))
            };
            node.border = UiRect::top(if row.index == 0 {
                Val::Px(0.0_f32)
            } else {
                Val::Px(1.0_f32)
            });
            node.border_radius = BorderRadius::all(Val::Px(0.0_f32));
            bg.0 = Color::NONE;
            *border = BorderColor::all(rgb(lerp_rgb(t.card, t.line, 0.65_f32)));
        }
    }
}
