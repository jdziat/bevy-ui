//! Native Bevy 0.18 TabStrip with active accent underline, busy indicator, closable tabs, and `+` button.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy::ui_widgets::{Activate, Button as CoreButton, ValueChange};

use crate::a11y::{ax_button, ax_node};
use crate::focus::FocusRing;
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{BgRole, FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, rgb};

/// One tab in a [`UiTabStrip`].
#[derive(Clone, Debug)]
pub struct TabItem {
    pub id: u64,
    pub label: String,
    pub icon: Option<Icon>,
    pub closable: bool,
    pub busy: bool,
}

impl TabItem {
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            icon: None,
            closable: false,
            busy: false,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn closable(mut self) -> Self {
        self.closable = true;
        self
    }

    pub fn busy(mut self) -> Self {
        self.busy = true;
        self
    }
}

/// Active tab state on a [`UiTabStrip`] container.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiTabStripState {
    pub active: Option<u64>,
}

/// Event emitted on a [`UiTabStrip`] when a tab's close button is pressed.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct TabClosed {
    pub entity: Entity,
    pub id: u64,
}

/// Event emitted on a [`UiTabStrip`] when the `+` add button is pressed.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct TabAddRequested {
    pub entity: Entity,
}

#[derive(Component, Clone, Copy, Debug)]
struct TabButton {
    strip: Entity,
    id: u64,
}

#[derive(Component, Clone, Copy, Debug)]
struct TabUnderline {
    strip: Entity,
    id: u64,
}

#[derive(Component, Clone, Copy, Debug)]
struct TabCloseButton {
    strip: Entity,
    id: u64,
}

#[derive(Component, Clone, Copy, Debug)]
struct TabAddButton(Entity);

/// Horizontal tab strip emitting [`ValueChange<u64>`] when the selected tab changes.
pub struct UiTabStrip {
    pub label: String,
    pub items: Vec<TabItem>,
    pub active: Option<u64>,
    pub add_button: Option<String>,
}

impl UiTabStrip {
    pub fn new(label: impl Into<String>, items: Vec<TabItem>, active: Option<u64>) -> Self {
        Self {
            label: label.into(),
            items,
            active,
            add_button: None,
        }
    }

    pub fn add_button(mut self, accessible_name: impl Into<String>) -> Self {
        self.add_button = Some(accessible_name.into());
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                height: Val::Px(34.0_f32),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Stretch,
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::bottom(Val::Px(1.0_f32)),
                ..default()
            },
            BorderColor::default(),
            crate::theme::BorderRole(TokenColor::Line),
            UiTabStripState {
                active: self.active,
            },
            ax_node(accesskit::Role::TabList, self.label),
        ));
        let strip = cmd.id();
        let items = self.items;
        let active = self.active;
        let add_button = self.add_button;

        cmd.with_children(|root| {
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Stretch,
                column_gap: Val::Px(4.0_f32),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|row| {
                for item in items {
                    let is_active = active == Some(item.id);
                    let tab_id = item.id;
                    let mut ax = accesskit::Node::new(accesskit::Role::Tab);
                    ax.set_label(item.label.clone());
                    ax.set_selected(is_active);
                    ax.add_action(accesskit::Action::Click);

                    row.spawn((
                        TabButton { strip, id: tab_id },
                        Node {
                            min_height: Val::Px(32.0_f32),
                            padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(0.0_f32)),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::SpaceBetween,
                            border_radius: BorderRadius::top(Val::Px(6.0_f32)),
                            ..default()
                        },
                        CoreButton,
                        Hovered::default(),
                        TabIndex(0),
                        FocusRing::inset(),
                        bevy::a11y::AccessibilityNode::from(ax),
                        BackgroundColor::default(),
                    ))
                    .with_children(|tab| {
                        tab.spawn(Node {
                            flex_grow: 1.0_f32,
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(6.0_f32),
                            ..default()
                        })
                        .with_children(|inner| {
                            if item.busy {
                                inner.spawn((
                                    Node {
                                        width: Val::Px(6.0_f32),
                                        height: Val::Px(6.0_f32),
                                        border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                                        ..default()
                                    },
                                    BackgroundColor::default(),
                                    BgRole(TokenColor::Working),
                                ));
                            } else if let Some(ic) = item.icon {
                                inner.spawn(icon_node(ic, EM_SMALL, TokenColor::TextDim));
                            }
                            inner.spawn((
                                Text::new(item.label),
                                TextFont::default(),
                                TextColor::WHITE,
                                TextRole {
                                    color: if is_active {
                                        TokenColor::Text
                                    } else {
                                        TokenColor::TextDim
                                    },
                                    size: TextSizeRole::Caption,
                                    font: if is_active {
                                        FontRole::Semibold
                                    } else {
                                        FontRole::Ui
                                    },
                                },
                            ));
                            if item.closable {
                                inner.spawn((
                                    TabCloseButton { strip, id: tab_id },
                                    Node {
                                        width: Val::Px(18.0_f32),
                                        height: Val::Px(18.0_f32),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        border_radius: BorderRadius::all(Val::Px(4.0_f32)),
                                        ..default()
                                    },
                                    CoreButton,
                                    Hovered::default(),
                                    ax_button("Close tab"),
                                    BackgroundColor::default(),
                                    children![icon_node(
                                        Icon::Close,
                                        12.0_f32,
                                        TokenColor::TextDim
                                    )],
                                ));
                            }
                        });

                        tab.spawn((
                            TabUnderline { strip, id: tab_id },
                            Node {
                                width: Val::Percent(100.0_f32),
                                height: Val::Px(2.0_f32),
                                ..default()
                            },
                            BackgroundColor::default(),
                        ));
                    });
                }
            });

            if let Some(add_name) = add_button {
                root.spawn((
                    TabAddButton(strip),
                    Node {
                        width: Val::Px(28.0_f32),
                        height: Val::Px(28.0_f32),
                        align_self: AlignSelf::Center,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(Val::Px(6.0_f32)),
                        ..default()
                    },
                    CoreButton,
                    Hovered::default(),
                    TabIndex(0),
                    FocusRing::inset(),
                    ax_button(add_name),
                    BackgroundColor::default(),
                    children![icon_node(Icon::Plus, EM_SMALL, TokenColor::TextDim)],
                ));
            }
        });
        strip
    }
}

/// Plugin handling tab selection, closing, adding, and active underline styling.
pub struct TabsPlugin;

impl Plugin for TabsPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_tab_activate)
            .add_observer(on_tab_close_activate)
            .add_observer(on_tab_add_activate)
            .add_systems(PostUpdate, sync_tabs);
    }
}

fn on_tab_activate(
    activate: On<Activate>,
    tabs: Query<&TabButton>,
    mut strips: Query<&mut UiTabStripState>,
    mut commands: Commands,
) {
    let Ok(tab) = tabs.get(activate.entity) else {
        return;
    };
    if let Ok(mut st) = strips.get_mut(tab.strip) {
        st.active = Some(tab.id);
        commands.trigger(ValueChange {
            source: tab.strip,
            value: tab.id,
        });
    }
}

fn on_tab_close_activate(
    activate: On<Activate>,
    closes: Query<&TabCloseButton>,
    mut commands: Commands,
) {
    if let Ok(c) = closes.get(activate.entity) {
        commands.trigger(TabClosed {
            entity: c.strip,
            id: c.id,
        });
    }
}

fn on_tab_add_activate(activate: On<Activate>, adds: Query<&TabAddButton>, mut commands: Commands) {
    if let Ok(a) = adds.get(activate.entity) {
        commands.trigger(TabAddRequested { entity: a.0 });
    }
}

fn sync_tabs(
    theme: Res<UiTheme>,
    strips: Query<&UiTabStripState>,
    mut buttons: Query<(&TabButton, &Hovered, &mut BackgroundColor)>,
    mut underlines: Query<(&TabUnderline, &mut BackgroundColor), Without<TabButton>>,
) {
    let t = theme.tokens();
    for (btn, hovered, mut bg) in &mut buttons {
        bg.0 = if hovered.get() {
            rgb(t.hover)
        } else {
            Color::NONE
        };
        let _ = btn;
    }
    for (ul, mut bg) in &mut underlines {
        let active = strips.get(ul.strip).is_ok_and(|s| s.active == Some(ul.id));
        bg.0 = if active { rgb(t.accent) } else { Color::NONE };
    }
}
