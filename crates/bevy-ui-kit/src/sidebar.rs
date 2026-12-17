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
    FontRole, SurfaceKind, TextRole, TextSizeRole, TokenColor, UiTheme, lerp_rgb, rgb,
    surface_floats, surface_node,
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

/// Sidebar navigation row (`icon + label + optional subtitle/badge/status dot`).
pub struct UiNavRow {
    pub icon: Option<Icon>,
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
        let icon = self.icon;
        let dot = self.dot;
        let label = self.label;
        let subtitle = self.subtitle;
        let badge = self.badge;
        let selected = self.selected;

        cmd.with_children(|row| {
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
                    left.spawn(icon_node(
                        ic,
                        EM_SMALL,
                        if selected {
                            TokenColor::Accent
                        } else {
                            TokenColor::TextDim
                        },
                    ));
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
                SurfaceKind::FloatingPanel,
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
            .add_systems(PostUpdate, sync_nav_rows);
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

fn sync_nav_rows(
    theme: Res<UiTheme>,
    mut rows: Query<(&UiNavRowState, &Hovered, &mut BackgroundColor)>,
) {
    let t = theme.tokens();
    let floats = surface_floats(t);
    for (st, hovered, mut bg) in &mut rows {
        bg.0 = if st.selected {
            rgb(if floats {
                lerp_rgb(t.panel_top, t.accent, 0.22_f32)
            } else {
                t.selection
            })
        } else if hovered.get() {
            rgb(t.hover)
        } else {
            Color::NONE
        };
    }
}
