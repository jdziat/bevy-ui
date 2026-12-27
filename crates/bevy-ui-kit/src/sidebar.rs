//! Sidebar state, collapsible/resizable sidebar panel, NavRow, section header, worktree rows,
//! and active agent rows for native Bevy 0.18 UI.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::events::{Drag, DragStart, Pointer};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy::ui_widgets::Button as CoreButton;
use bevy_ui_core::status::Activity;
use bevy_ui_core::tokens::Rgb;

use crate::a11y::ax_button;
use crate::chip::{ChipKind, UiChip};
use crate::focus::FocusRing;
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{
    FontRole, SurfaceKind, TextRole, TextSizeRole, TokenColor, UiTheme, UiWindowActive, lerp_rgb,
    rgb, surface_floats, surface_node,
};

pub const SASH_WIDTH: f32 = 8.0_f32;
pub const MIN_WIDTH: f32 = 160.0_f32;
pub const MAX_WIDTH: f32 = 480.0_f32;
pub const COLLAPSE_THRESHOLD: f32 = 110.0_f32;
pub const REPO_ROW_H: f32 = 28.0_f32;
pub const WORKTREE_ROW_H: f32 = 42.0_f32;

/// Persistent width and collapsed state of a named sidebar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarState {
    pub width: f32,
    pub collapsed: bool,
}

impl SidebarState {
    pub fn new(default_width: f32) -> Self {
        Self {
            width: default_width.clamp(MIN_WIDTH, MAX_WIDTH),
            collapsed: false,
        }
    }

    pub fn toggle(&mut self) {
        self.collapsed = !self.collapsed;
    }

    pub fn set_width(&mut self, width: f32) {
        if width < COLLAPSE_THRESHOLD {
            self.collapsed = true;
        } else {
            self.collapsed = false;
            self.width = width.clamp(MIN_WIDTH, MAX_WIDTH);
        }
    }

    /// Rendered width given `window_w` (0 when collapsed).
    pub fn shown_width(&self, window_w: f32) -> f32 {
        if self.collapsed {
            0.0_f32
        } else {
            self.width.min((window_w * 0.45_f32).max(MIN_WIDTH))
        }
    }
}

/// Event emitted on the sidebar resize handle when dragged.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct SidebarResized {
    pub entity: Entity,
    pub delta_x: f32,
    pub target_width: f32,
}

/// Marker for a draggable sidebar edge handle.
#[derive(Component, Clone, Copy, Debug)]
pub struct SidebarResizeHandle {
    pub sidebar: Entity,
    pub drag_width: f32,
}

/// Navigation row state for reactive selected/hover styling.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiNavRowState {
    pub selected: bool,
}

#[derive(Component, Clone, Copy, Debug)]
struct NavRowFluentPill(Entity);

/// Sidebar navigation row (`icon + label + optional subtitle/badge/status dot`).
pub struct UiNavRow {
    pub icon: Option<Icon>,
    /// Optional colorful rounded-square icon tile (macOS System Settings style).
    pub icon_badge: Option<Rgb>,
    pub label: String,
    pub subtitle: Option<String>,
    pub badge: Option<String>,
    pub dot: Option<Rgb>,
    pub selected: bool,
}

impl UiNavRow {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            icon: None,
            icon_badge: None,
            label: label.into(),
            subtitle: None,
            badge: None,
            dot: None,
            selected: false,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Wrap the leading icon in a crisp 22×22 rounded-square colored badge (macOS System Settings style).
    pub fn icon_badge(mut self, color: Rgb) -> Self {
        self.icon_badge = Some(color);
        self
    }

    pub fn subtitle(mut self, sub: impl Into<String>) -> Self {
        self.subtitle = Some(sub.into());
        self
    }

    pub fn badge(mut self, text: impl Into<String>) -> Self {
        self.badge = Some(text.into());
        self
    }

    pub fn dot(mut self, color: Rgb) -> Self {
        self.dot = Some(color);
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let row_h = if self.subtitle.is_some() {
            WORKTREE_ROW_H
        } else if self.icon_badge.is_some() {
            32.0_f32
        } else {
            REPO_ROW_H
        };
        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                height: Val::Px(row_h),
                min_height: Val::Px(row_h),
                flex_shrink: 0.0_f32,
                padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(4.0_f32)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: Val::Px(8.0_f32),
                border_radius: BorderRadius::all(Val::Px(7.0_f32)),
                overflow: Overflow::clip(),
                position_type: PositionType::Relative,
                ..default()
            },
            CoreButton,
            Hovered::default(),
            TabIndex(0),
            FocusRing::inset(),
            ax_button(&self.label),
            BackgroundColor::default(),
            UiNavRowState {
                selected: self.selected,
            },
        ));
        let row_entity = cmd.id();
        let icon = self.icon;
        let icon_badge = self.icon_badge;
        let dot = self.dot;
        let label = self.label;
        let subtitle = self.subtitle;
        let badge = self.badge;
        let selected = self.selected;

        cmd.with_children(|row| {
            // Windows 11 Fluent NavigationView 3 x 16 vertical accent pill (shown only on Windows Fluent when selected).
            row.spawn((
                NavRowFluentPill(row_entity),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(3.0_f32),
                    width: Val::Px(3.0_f32),
                    height: Val::Px(16.0_f32),
                    border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
            ));
            row.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0_f32),
                flex_shrink: 1.0_f32,
                ..default()
            })
            .with_children(|left| {
                if let Some(d) = dot {
                    left.spawn((
                        Node {
                            width: Val::Px(7.0_f32),
                            height: Val::Px(7.0_f32),
                            border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                            ..default()
                        },
                        BackgroundColor(rgb(d)),
                    ));
                }
                if let Some(ic) = icon {
                    if let Some(tile_bg) = icon_badge {
                        left.spawn((
                            Node {
                                width: Val::Px(22.0_f32),
                                height: Val::Px(22.0_f32),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border_radius: BorderRadius::all(Val::Px(6.0_f32)),
                                border: UiRect::all(Val::Px(0.5_f32)),
                                ..default()
                            },
                            BackgroundColor(rgb(tile_bg)),
                            BorderColor::all(Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.16_f32)),
                            children![
                                icon_node(ic, 12.5_f32, TokenColor::Custom([255, 255, 255]),)
                            ],
                        ));
                    } else {
                        left.spawn((
                            NavRowIcon(row_entity),
                            icon_node(
                                ic,
                                EM_SMALL,
                                if selected {
                                    TokenColor::Accent
                                } else {
                                    TokenColor::TextDim
                                },
                            ),
                        ));
                    }
                }
                left.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(1.0_f32),
                    min_width: Val::Px(0.0_f32),
                    overflow: Overflow::clip(),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn((
                        NavRowLabel(row_entity),
                        Text::new(label),
                        TextLayout::new_with_linebreak(LineBreak::NoWrap),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole {
                            color: TokenColor::Text,
                            size: TextSizeRole::Body,
                            font: if selected {
                                FontRole::Semibold
                            } else {
                                FontRole::Ui
                            },
                        },
                    ));
                    if let Some(sub) = subtitle {
                        col.spawn((
                            NavRowSubtitle(row_entity),
                            Text::new(sub),
                            TextLayout::new_with_linebreak(LineBreak::NoWrap),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole::caption(),
                        ));
                    }
                });
            });

            if let Some(b) = badge {
                UiChip::new(ChipKind::Neutral, b).spawn_in(row);
            }
        });
        cmd.id()
    }
}

/// Active agent status row for the bottom of a workspace sidebar.
pub struct AgentRow<'a> {
    pub harness: &'a str,
    pub project: &'a str,
    pub project_tint: Rgb,
    pub branch: &'a str,
    pub state: Activity,
}

/// Spawn a floating (macOS) or flush (Linux/Windows) sidebar container with a right-edge resize sash.
pub fn spawn_sidebar(
    parent: &mut ChildSpawnerCommands,
    width: f32,
    floats: bool,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) -> (Entity, Entity) {
    let mut handle_entity = Entity::PLACEHOLDER;
    let sidebar = parent
        .spawn(Node {
            width: Val::Px(width + SASH_WIDTH),
            min_width: Val::Px(width + SASH_WIDTH),
            height: Val::Percent(100.0_f32),
            flex_direction: FlexDirection::Row,
            padding: if floats {
                UiRect {
                    left: Val::Px(8.0_f32),
                    bottom: Val::Px(8.0_f32),
                    top: Val::Px(0.0_f32),
                    right: Val::Px(0.0_f32),
                }
            } else {
                UiRect::ZERO
            },
            ..default()
        })
        .id();
    parent.commands().entity(sidebar).with_children(|outer| {
        outer
            .spawn(surface_node(
                SurfaceKind::Sidebar,
                Node {
                    flex_grow: 1.0_f32,
                    min_width: Val::Px(0.0_f32),
                    height: Val::Percent(100.0_f32),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(10.0_f32)),
                    row_gap: Val::Px(8.0_f32),
                    border: UiRect::all(Val::Px(1.0_f32)),
                    overflow: Overflow::clip(),
                    ..default()
                },
            ))
            .with_children(content);

        handle_entity = outer
            .spawn((
                SidebarResizeHandle {
                    sidebar,
                    drag_width: width,
                },
                Node {
                    width: Val::Px(SASH_WIDTH),
                    min_width: Val::Px(SASH_WIDTH),
                    flex_shrink: 0.0_f32,
                    height: Val::Percent(100.0_f32),
                    ..default()
                },
                Hovered::default(),
                BackgroundColor(Color::NONE),
            ))
            .id();
    });
    (sidebar, handle_entity)
}

/// Spawn a compact active agent row inside a sidebar.
pub fn spawn_agent_row(parent: &mut ChildSpawnerCommands, a: &AgentRow<'_>) -> Entity {
    let (chip_kind, label) = match a.state {
        Activity::Blocked => (ChipKind::Danger, "Blocked"),
        Activity::Done => (ChipKind::Good, "Done"),
        Activity::Working => (ChipKind::Accent, "Working"),
        Activity::Idle => (ChipKind::Neutral, "Idle"),
    };
    parent
        .spawn(Node {
            width: Val::Percent(100.0_f32),
            padding: UiRect::axes(Val::Px(6.0_f32), Val::Px(4.0_f32)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(2.0_f32),
            ..default()
        })
        .with_children(|col| {
            col.spawn(Node {
                width: Val::Percent(100.0_f32),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|top| {
                top.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(6.0_f32),
                    ..default()
                })
                .with_children(|lhs| {
                    lhs.spawn((
                        Text::new(a.harness.to_string()),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::semibold(),
                    ));
                    lhs.spawn((
                        Text::new(a.project.to_string()),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::caption().with_color(TokenColor::Custom(a.project_tint)),
                    ));
                });
                UiChip::new(chip_kind, label).spawn_in(top);
            });
            col.spawn((
                Text::new(a.branch.to_string()),
                TextFont::default(),
                TextColor::WHITE,
                TextRole::caption(),
            ));
        })
        .id()
}

/// Plugin maintaining [`UiNavRow`] highlights and sidebar resize handle drag events.
pub struct SidebarPlugin;

impl Plugin for SidebarPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_sidebar_handle_drag_start)
            .add_observer(on_sidebar_handle_drag)
            .add_systems(PostUpdate, sync_nav_row_accessibility)
            .add_systems(
                PostUpdate,
                sync_nav_rows
                    .before(crate::theme::ThemeSyncSet)
                    .in_set(crate::UiStyleSet),
            );
    }
}

fn on_sidebar_handle_drag_start(
    drag: On<Pointer<DragStart>>,
    mut handles: Query<&mut SidebarResizeHandle>,
    computed: Query<&ComputedNode>,
) {
    if let Ok(mut h) = handles.get_mut(drag.entity)
        && let Ok(c) = computed.get(h.sidebar)
    {
        h.drag_width = (c.size.x * c.inverse_scale_factor - SASH_WIDTH).max(0.0_f32);
    }
}

fn on_sidebar_handle_drag(
    drag: On<Pointer<Drag>>,
    mut handles: Query<&mut SidebarResizeHandle>,
    mut commands: Commands,
) {
    if let Ok(mut h) = handles.get_mut(drag.entity) {
        h.drag_width += drag.delta.x;
        commands.trigger(SidebarResized {
            entity: drag.entity,
            delta_x: drag.delta.x,
            target_width: h.drag_width,
        });
    }
}

#[derive(Component, Clone, Copy, Debug)]
struct NavRowIcon(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct NavRowLabel(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct NavRowSubtitle(Entity);

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
/// Report the selected navigation row to assistive tech, so VoiceOver announces which page is current.
fn sync_nav_row_accessibility(
    mut rows: Query<(Ref<UiNavRowState>, &mut bevy::a11y::AccessibilityNode)>,
) {
    for (state, mut ax) in &mut rows {
        if state.is_changed() || ax.is_selected() != Some(state.selected) {
            ax.set_selected(state.selected);
        }
    }
}

fn sync_nav_rows(
    theme: Res<UiTheme>,
    window_active: Option<Res<UiWindowActive>>,
    mut rows: Query<
        (
            Ref<UiNavRowState>,
            Ref<Hovered>,
            &mut BackgroundColor,
            &mut Node,
        ),
        Without<NavRowFluentPill>,
    >,
    mut pills: Query<(Ref<NavRowFluentPill>, &mut BackgroundColor), Without<UiNavRowState>>,
    mut nav_icons: Query<
        (Ref<NavRowIcon>, &mut TextRole),
        (Without<NavRowLabel>, Without<NavRowSubtitle>),
    >,
    mut nav_labels: Query<
        (Ref<NavRowLabel>, &mut TextRole),
        (Without<NavRowIcon>, Without<NavRowSubtitle>),
    >,
    mut nav_subtitles: Query<
        (Ref<NavRowSubtitle>, &mut TextRole),
        (Without<NavRowIcon>, Without<NavRowLabel>),
    >,
) {
    let theme_changed = theme.is_changed();
    let active_changed = window_active.as_ref().is_some_and(|w| w.is_changed());
    let is_active = window_active.as_ref().is_none_or(|w| w.0);
    let global_dirty = theme_changed || active_changed;
    let t = theme.tokens();
    let floats = surface_floats(t);
    let mac_solid_selection = floats && !t.glass_material;
    let r = if t.gnome_flat {
        9.0_f32
    } else if t.windows_fluent {
        4.0_f32
    } else if t.kde_flat {
        5.0_f32
    } else {
        7.0_f32
    };
    let rad = BorderRadius::all(Val::Px(r));
    for (st, hovered, mut bg, mut node) in &mut rows {
        if !global_dirty && !st.is_changed() && !hovered.is_changed() {
            continue;
        }
        if node.border_radius != rad {
            node.border_radius = rad;
        }
        bg.0 = if st.selected {
            rgb(if mac_solid_selection {
                if is_active {
                    t.accent
                } else {
                    t.selection_inactive
                }
            } else if floats {
                if is_active {
                    t.selection
                } else {
                    t.selection_inactive
                }
            } else if t.windows_fluent {
                t.hover
            } else if t.kde_flat {
                lerp_rgb(
                    t.dune,
                    t.accent,
                    if t.scheme == bevy_ui_core::tokens::Scheme::Light {
                        0.22_f32
                    } else {
                        0.30_f32
                    },
                )
            } else {
                t.selection
            })
        } else if hovered.get() {
            rgb(if t.kde_flat {
                lerp_rgb(t.dune, t.accent, 0.10_f32)
            } else {
                t.hover
            })
        } else {
            Color::NONE
        };
    }
    for (pill, mut pbg) in &mut pills {
        let Ok((st, ..)) = rows.get(pill.0) else {
            continue;
        };
        if !global_dirty && !st.is_changed() && !pill.is_changed() {
            continue;
        }
        let show = t.windows_fluent && st.selected;
        pbg.0 = if show { rgb(t.accent) } else { Color::NONE };
    }
    for (ic, mut role) in &mut nav_icons {
        if let Ok((st, ..)) = rows.get(ic.0)
            && (global_dirty || st.is_changed() || ic.is_changed())
        {
            let want = if st.selected {
                if mac_solid_selection && is_active {
                    TokenColor::OnAccent
                } else {
                    TokenColor::Accent
                }
            } else {
                TokenColor::TextDim
            };
            if role.color != want {
                role.color = want;
            }
        }
    }
    for (lbl, mut role) in &mut nav_labels {
        if let Ok((st, ..)) = rows.get(lbl.0)
            && (global_dirty || st.is_changed() || lbl.is_changed())
        {
            let want_font = if st.selected {
                FontRole::Semibold
            } else {
                FontRole::Ui
            };
            let want_color = if st.selected && mac_solid_selection && is_active {
                TokenColor::OnAccent
            } else {
                TokenColor::Text
            };
            if role.font != want_font {
                role.font = want_font;
            }
            if role.color != want_color {
                role.color = want_color;
            }
        }
    }
    for (sub, mut role) in &mut nav_subtitles {
        if let Ok((st, ..)) = rows.get(sub.0)
            && (global_dirty || st.is_changed() || sub.is_changed())
        {
            let want_color = if st.selected && mac_solid_selection && is_active {
                TokenColor::Custom(lerp_rgb(t.accent, t.on_accent, 0.84_f32))
            } else {
                TokenColor::TextDim
            };
            if role.color != want_color {
                role.color = want_color;
            }
        }
    }
}
