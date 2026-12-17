//! Floating popup Menu / context menu with icons, keyboard shortcuts, checkmarks, dividers, and disabled items.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, InteractionDisabled};
use bevy::ui_widgets::{Activate, Button as CoreButton};

use crate::a11y::{ax_button, ax_node};
use crate::divider::UiDivider;
use crate::focus::{FocusRing, FocusTrap, FocusTrapEscape};
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{SurfaceKind, TextRole, TokenColor, UiTheme, rgb, surface_node};

/// One entry in a [`UiMenu`].
#[derive(Clone, Debug)]
pub enum MenuItem {
    Action {
        id: String,
        label: String,
        icon: Option<Icon>,
        shortcut: Option<String>,
        checked: bool,
        disabled: bool,
    },
    Separator,
}

impl MenuItem {
    pub fn action(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::Action {
            id: id.into(),
            label: label.into(),
            icon: None,
            shortcut: None,
            checked: false,
            disabled: false,
        }
    }

    pub fn with_icon(mut self, ic: Icon) -> Self {
        if let MenuItem::Action { icon, .. } = &mut self {
            *icon = Some(ic);
        }
        self
    }

    pub fn with_shortcut(mut self, sc: impl Into<String>) -> Self {
        if let MenuItem::Action { shortcut, .. } = &mut self {
            *shortcut = Some(sc.into());
        }
        self
    }

    pub fn with_checked(mut self, on: bool) -> Self {
        if let MenuItem::Action { checked, .. } = &mut self {
            *checked = on;
        }
        self
    }

    pub fn with_disabled(mut self, on: bool) -> Self {
        if let MenuItem::Action { disabled, .. } = &mut self {
            *disabled = on;
        }
        self
    }
}

/// Event emitted on a [`UiMenu`] when an item is chosen.
#[derive(EntityEvent, Clone, Debug)]
pub struct MenuChosen {
    pub entity: Entity,
    pub id: String,
}

/// Event emitted on a [`UiMenu`] when dismissed via Escape.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct MenuClosed {
    pub entity: Entity,
}

#[derive(Component, Clone, Debug)]
struct MenuRowBinding {
    menu: Entity,
    id: String,
}

#[derive(Component)]
struct MenuRoot;

/// Anchored floating menu builder.
pub struct UiMenu {
    pub label: String,
    pub pos: Vec2,
    pub items: Vec<MenuItem>,
}

impl UiMenu {
    pub fn new(label: impl Into<String>, pos: Vec2, items: Vec<MenuItem>) -> Self {
        Self {
            label: label.into(),
            pos,
            items,
        }
    }

    pub fn spawn_overlay(self, commands: &mut Commands, previous_focus: Option<Entity>) -> Entity {
        let mut root_cmd = commands.spawn((
            MenuRoot,
            GlobalZIndex(320),
            FocusTrap::modal(previous_focus),
            ax_node(accesskit::Role::Menu, &self.label),
            surface_node(
                SurfaceKind::Popover,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(self.pos.x.max(4.0_f32)),
                    top: Val::Px(self.pos.y.max(4.0_f32)),
                    min_width: Val::Px(190.0_f32),
                    padding: UiRect::all(Val::Px(4.0_f32)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0_f32),
                    border: UiRect::all(Val::Px(1.0_f32)),
                    ..default()
                },
            ),
        ));
        let menu = root_cmd.id();
        root_cmd.with_children(|p| {
            for item in self.items {
                match item {
                    MenuItem::Separator => {
                        p.spawn(Node {
                            width: Val::Percent(100.0_f32),
                            padding: UiRect::vertical(Val::Px(3.0_f32)),
                            ..default()
                        })
                        .with_children(|d| {
                            UiDivider::horizontal().spawn_in(d);
                        });
                    }
                    MenuItem::Action {
                        id,
                        label,
                        icon,
                        shortcut,
                        checked,
                        disabled,
                    } => {
                        let mut row = p.spawn((
                            Node {
                                width: Val::Percent(100.0_f32),
                                min_height: Val::Px(28.0_f32),
                                padding: UiRect::axes(Val::Px(8.0_f32), Val::Px(4.0_f32)),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::SpaceBetween,
                                column_gap: Val::Px(12.0_f32),
                                border_radius: BorderRadius::all(Val::Px(5.0_f32)),
                                ..default()
                            },
                            CoreButton,
                            Hovered::default(),
                            TabIndex(0),
                            FocusRing::inset(),
                            ax_button(&label),
                            BackgroundColor::default(),
                            MenuRowBinding { menu, id },
                        ));
                        if disabled {
                            row.insert(InteractionDisabled);
                        }
                        let fg = if disabled {
                            TokenColor::TextTertiary
                        } else {
                            TokenColor::Text
                        };
                        row.with_children(|r| {
                            r.spawn(Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(8.0_f32),
                                ..default()
                            })
                            .with_children(|lhs| {
                                if checked {
                                    lhs.spawn(icon_node(Icon::Check, EM_SMALL, TokenColor::Accent));
                                } else if let Some(ic) = icon {
                                    lhs.spawn(icon_node(ic, EM_SMALL, fg));
                                }
                                lhs.spawn((
                                    Text::new(label),
                                    TextFont::default(),
                                    TextColor::WHITE,
                                    TextRole::body().with_color(fg),
                                ));
                            });
                            if let Some(sc) = shortcut {
                                r.spawn((
                                    Text::new(sc),
                                    TextFont::default(),
                                    TextColor::WHITE,
                                    TextRole::caption(),
                                ));
                            }
                        });
                    }
                }
            }
        });
        menu
    }
}

/// Plugin handling [`UiMenu`] item activations, hover highlight, and Escape dismissal.
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_menu_row_activate)
            .add_observer(on_menu_escape)
            .add_systems(PostUpdate, sync_menu_rows);
    }
}

fn on_menu_row_activate(
    activate: On<Activate>,
    rows: Query<&MenuRowBinding>,
    mut commands: Commands,
) {
    if let Ok(r) = rows.get(activate.entity) {
        commands.trigger(MenuChosen {
            entity: r.menu,
            id: r.id.clone(),
        });
    }
}

fn on_menu_escape(
    esc: On<FocusTrapEscape>,
    menus: Query<(), With<MenuRoot>>,
    mut commands: Commands,
) {
    if menus.contains(esc.entity) {
        commands.trigger(MenuClosed { entity: esc.entity });
    }
}

fn sync_menu_rows(
    theme: Res<UiTheme>,
    mut rows: Query<
        (&Hovered, Has<InteractionDisabled>, &mut BackgroundColor),
        With<MenuRowBinding>,
    >,
) {
    let t = theme.tokens();
    for (hovered, disabled, mut bg) in &mut rows {
        bg.0 = if !disabled && hovered.get() {
            rgb(t.hover)
        } else {
            Color::NONE
        };
    }
}
