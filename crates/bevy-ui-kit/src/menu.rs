//! Floating popup Menu / context menu with icons, keyboard shortcuts, checkmarks, dividers, and disabled items.

use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, InteractionDisabled};
use bevy::ui_widgets::{Activate, Button as CoreButton};

use crate::a11y::{ax_button, ax_modal, ax_node};
use crate::divider::UiDivider;
use crate::focus::{FocusRing, FocusTrap, FocusTrapEscape};
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::popover::{MAC_MENU_ROW_HEIGHT, style_mac_menu_panel};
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
    /// Position in the menu, so Up and Down find the next enabled row.
    index: usize,
}

#[derive(Component, Clone, Copy, Debug)]
struct MenuRowInk {
    row: Entity,
    base_color: TokenColor,
    is_shortcut: bool,
}

#[derive(Component)]
struct MenuRoot;

#[derive(Component)]
struct MenuSeparator;

#[derive(Component)]
struct MenuMarkSlot(bool);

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
            // A modal Tab group: Tab and Shift-Tab stay among the menu's rows, never the page behind it.
            TabGroup::modal(),
            ax_modal(accesskit::Role::Menu, &self.label),
            crate::motion::OverlayMotion::new(crate::motion::OverlayKind::Anchored),
            bevy::ui::UiTransform::IDENTITY,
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
        let has_marks = self.items.iter().any(|item| {
            matches!(
                item,
                MenuItem::Action { checked: true, .. } | MenuItem::Action { icon: Some(_), .. }
            )
        });
        root_cmd.with_children(|p| {
            for (index, item) in self.items.into_iter().enumerate() {
                match item {
                    MenuItem::Separator => {
                        p.spawn((
                            MenuSeparator,
                            Node {
                                width: Val::Percent(100.0_f32),
                                padding: UiRect::vertical(Val::Px(3.0_f32)),
                                ..default()
                            },
                        ))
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
                                min_height: Val::Px(26.0_f32),
                                padding: UiRect::axes(Val::Px(8.0_f32), Val::Px(3.0_f32)),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::SpaceBetween,
                                column_gap: Val::Px(14.0_f32),
                                border_radius: BorderRadius::all(Val::Px(5.0_f32)),
                                ..default()
                            },
                            CoreButton,
                            Hovered::default(),
                            TabIndex(0),
                            FocusRing::inset(),
                            ax_button(&label),
                            BackgroundColor::default(),
                            MenuRowBinding { menu, id, index },
                        ));
                        if disabled {
                            row.insert(InteractionDisabled);
                        }
                        let row_id = row.id();
                        let fg = if disabled {
                            TokenColor::TextTertiary
                        } else {
                            TokenColor::Text
                        };
                        row.with_children(|r| {
                            r.spawn(Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(6.0_f32),
                                ..default()
                            })
                            .with_children(|lhs| {
                                // Left 16 px checkmark/icon column so labels stay vertically aligned (AppKit NSMenu).
                                lhs.spawn((
                                    MenuMarkSlot(has_marks),
                                    Node {
                                        width: Val::Px(16.0_f32),
                                        height: Val::Px(16.0_f32),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                ))
                                .with_children(|slot| {
                                    if checked {
                                        slot.spawn((
                                            MenuRowInk {
                                                row: row_id,
                                                base_color: fg,
                                                is_shortcut: false,
                                            },
                                            icon_node(Icon::Check, EM_SMALL, fg),
                                        ));
                                    } else if let Some(ic) = icon {
                                        slot.spawn((
                                            MenuRowInk {
                                                row: row_id,
                                                base_color: fg,
                                                is_shortcut: false,
                                            },
                                            icon_node(ic, EM_SMALL, fg),
                                        ));
                                    }
                                });
                                lhs.spawn((
                                    MenuRowInk {
                                        row: row_id,
                                        base_color: fg,
                                        is_shortcut: false,
                                    },
                                    Text::new(label),
                                    TextFont::default(),
                                    TextColor::WHITE,
                                    TextRole::body().with_color(fg),
                                ));
                            });
                            if let Some(sc) = shortcut {
                                r.spawn((
                                    MenuRowInk {
                                        row: row_id,
                                        base_color: TokenColor::TextDim,
                                        is_shortcut: true,
                                    },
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
            .add_systems(Update, handle_menu_arrows)
            .add_systems(
                PostUpdate,
                (sync_menu_rows, sync_menu_layout)
                    .before(crate::theme::ThemeSyncSet)
                    .in_set(crate::UiStyleSet),
            );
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

/// Where arrow keys take the focus inside one menu. `enabled` lists the enabled rows as `(index, entity)` in menu order.
/// `current` is the focused row; when it is no longer enabled (a row disabled while focused), it sits between its neighbours, so
/// Down goes to the first enabled row after it and Up to the last enabled row before it. Returns `None` for no enabled row.
pub fn arrow_target(
    enabled: &[(usize, Entity)],
    current: Entity,
    current_index: usize,
    keys: &[KeyCode],
) -> Option<Entity> {
    if enabled.is_empty() {
        return None;
    }
    let last = enabled.len() - 1;
    // `Ok(p)`: the focus is on enabled row `p`. `Err(g)`: it sits in the gap before enabled row `g` (its own index is disabled).
    let mut at: Result<usize, usize> = match enabled.iter().position(|(_, e)| *e == current) {
        Some(p) => Ok(p),
        None => Err(enabled.partition_point(|(i, _)| *i < current_index)),
    };
    for key in keys {
        at = match (*key, at) {
            (KeyCode::ArrowDown, Err(g)) => Ok(g.min(last)),
            (KeyCode::ArrowUp, Err(g)) => Ok(g.saturating_sub(1)),
            (KeyCode::ArrowDown, Ok(p)) => Ok((p + 1).min(last)),
            (KeyCode::ArrowUp, Ok(p)) => Ok(p.saturating_sub(1)),
            (KeyCode::Home, _) => Ok(0),
            (KeyCode::End, _) => Ok(last),
            (_, a) => a,
        };
    }
    at.ok().map(|pos| enabled[pos].1)
}

/// Up and Down move focus between the enabled rows of the open menu, stopping at the ends, and skip disabled items.
/// Home and End jump to the first and last enabled row. The menu does not wrap, as an AppKit NSMenu does not.
fn handle_menu_arrows(
    mut keys: MessageReader<KeyboardInput>,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
    rows: Query<(Entity, &MenuRowBinding, Has<InteractionDisabled>)>,
) {
    let pressed: Vec<KeyCode> = keys
        .read()
        .filter(|e| e.state == ButtonState::Pressed)
        .map(|e| e.key_code)
        .collect();
    if pressed.is_empty() {
        return;
    }
    let Some(current) = focus.0 else {
        return;
    };
    let Ok((_, here, _)) = rows.get(current) else {
        return;
    };
    let menu = here.menu;
    let mut enabled: Vec<(usize, Entity)> = rows
        .iter()
        .filter(|(_, b, disabled)| b.menu == menu && !disabled)
        .map(|(e, b, _)| (b.index, e))
        .collect();
    enabled.sort_unstable_by_key(|(i, _)| *i);
    let Some(target) = arrow_target(&enabled, current, here.index, &pressed) else {
        return;
    };
    if target != current {
        focus.set(target);
        focus_visible.0 = true;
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

fn sync_menu_layout(
    theme: Res<UiTheme>,
    mut nodes: Query<
        (
            &mut Node,
            Option<Ref<MenuRoot>>,
            Option<Ref<MenuRowBinding>>,
            Option<Ref<MenuSeparator>>,
            Option<Ref<MenuMarkSlot>>,
        ),
        Or<(
            With<MenuRoot>,
            With<MenuRowBinding>,
            With<MenuSeparator>,
            With<MenuMarkSlot>,
        )>,
    >,
) {
    let mac = theme.tokens().is_macos_family();
    for (mut node, root, row, separator, mark) in &mut nodes {
        if !theme.is_changed()
            && !root.as_ref().is_some_and(|c| c.is_added())
            && !row.as_ref().is_some_and(|c| c.is_added())
            && !separator.as_ref().is_some_and(|c| c.is_added())
            && !mark.as_ref().is_some_and(|c| c.is_added())
        {
            continue;
        }
        if root.is_some() {
            if mac {
                style_mac_menu_panel(&mut node);
            } else {
                node.padding = UiRect::all(Val::Px(4.0));
                node.row_gap = Val::Px(2.0);
            }
        } else if row.is_some() {
            node.min_height = Val::Px(if mac { MAC_MENU_ROW_HEIGHT } else { 26.0 });
            node.padding = if mac {
                UiRect::horizontal(Val::Px(14.0))
            } else {
                UiRect::axes(Val::Px(8.0), Val::Px(3.0))
            };
        } else if separator.is_some() {
            // NSMenu.size adds 11 pt for one separator: a 1 pt rule with 5 pt above and below.
            node.padding = UiRect::axes(
                Val::Px(if mac { 6.0 } else { 0.0 }),
                Val::Px(if mac { 5.0 } else { 3.0 }),
            );
        } else if let Some(mark) = mark {
            node.display = if mac && !mark.0 {
                Display::None
            } else {
                Display::Flex
            };
        }
    }
}

type MenuRowQuery<'a> = (
    Ref<'a, Hovered>,
    Has<InteractionDisabled>,
    &'a mut BackgroundColor,
);

fn sync_menu_rows(
    theme: Res<UiTheme>,
    mut rows: Query<MenuRowQuery<'_>, With<MenuRowBinding>>,
    mut inks: Query<(Ref<MenuRowInk>, &mut TextRole)>,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    let mac = t.is_macos_family();
    for (hovered, disabled, mut bg) in &mut rows {
        if !theme_changed && !hovered.is_changed() {
            continue;
        }
        bg.0 = if !disabled && hovered.get() {
            if mac { rgb(t.accent) } else { rgb(t.hover) }
        } else {
            Color::NONE
        };
    }
    for (ink, mut role) in &mut inks {
        let Ok((hovered, disabled, _)) = rows.get(ink.row) else {
            continue;
        };
        if !theme_changed && !hovered.is_changed() && !ink.is_changed() {
            continue;
        }
        let want = if !disabled && hovered.get() && mac {
            if ink.is_shortcut {
                TokenColor::Custom(crate::theme::lerp_rgb(t.accent, t.on_accent, 0.78_f32))
            } else {
                TokenColor::OnAccent
            }
        } else {
            ink.base_color
        };
        if role.color != want {
            role.color = want;
        }
    }
}
