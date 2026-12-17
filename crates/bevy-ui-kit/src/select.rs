//! Native Bevy 0.18 dropdown Select control with anchored option list and keyboard/pointer support.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, InteractionDisabled};
use bevy::ui_widgets::{Activate, Button as CoreButton, ValueChange};

use crate::a11y::ax_button;
use crate::focus::FocusRing;
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{
    FontRole, SurfaceKind, TextRole, TextSizeRole, TokenColor, UiTheme, rgb, surface_node,
};

/// State component on a [`UiSelect`] trigger entity.
#[derive(Component, Clone, Debug)]
pub struct UiSelectState {
    pub options: Vec<String>,
    pub selected: usize,
    pub open: bool,
}

#[derive(Component, Clone, Copy, Debug)]
struct SelectLabel(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct SelectPopup(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct SelectOptionRow {
    select: Entity,
    index: usize,
}

/// Dropdown selector emitting [`ValueChange<usize>`] on the select entity.
pub struct UiSelect {
    pub label: String,
    pub options: Vec<String>,
    pub selected: usize,
    pub width: f32,
    pub disabled: bool,
}

impl UiSelect {
    pub fn new(
        label: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
        selected: usize,
    ) -> Self {
        Self {
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected,
            width: 220.0_f32,
            disabled: false,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let current = self.options.get(self.selected).cloned().unwrap_or_default();
        let mut cmd = parent.spawn((
            Node {
                width: Val::Px(self.width),
                min_height: Val::Px(30.0_f32),
                padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(4.0_f32)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0_f32),
                border: UiRect::all(Val::Px(1.0_f32)),
                border_radius: BorderRadius::all(Val::Px(6.0_f32)),
                position_type: PositionType::Relative,
                ..default()
            },
            CoreButton,
            Hovered::default(),
            TabIndex(0),
            FocusRing::new(),
            ax_button(format!("{}: {}", self.label, current)),
            BackgroundColor::default(),
            BorderColor::default(),
            UiSelectState {
                options: self.options,
                selected: self.selected,
                open: false,
            },
        ));
        if self.disabled {
            cmd.insert(InteractionDisabled);
        }
        let select_entity = cmd.id();
        cmd.with_children(|p| {
            p.spawn((
                SelectLabel(select_entity),
                Text::new(current),
                TextFont::default(),
                TextColor::WHITE,
                TextRole::body(),
            ));
            p.spawn(icon_node(Icon::CaretUpDown, EM_SMALL, TokenColor::TextDim));
        });
        select_entity
    }
}

/// Plugin managing select popup open/close and option picking.
pub struct SelectPlugin;

impl Plugin for SelectPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_select_activate)
            .add_observer(on_select_option_activate)
            .add_systems(PostUpdate, sync_select_visuals);
    }
}

fn on_select_activate(
    activate: On<Activate>,
    mut selects: Query<&mut UiSelectState>,
    popups: Query<(Entity, &SelectPopup)>,
    mut commands: Commands,
) {
    let Ok(mut st) = selects.get_mut(activate.entity) else {
        return;
    };
    st.open = !st.open;
    for (pe, p) in &popups {
        if p.0 == activate.entity {
            commands.entity(pe).despawn();
        }
    }
    if st.open {
        let options = st.options.clone();
        let selected = st.selected;
        let select = activate.entity;
        commands.entity(select).with_children(|p| {
            p.spawn((
                SelectPopup(select),
                GlobalZIndex(200),
                surface_node(
                    SurfaceKind::Popover,
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(34.0_f32),
                        left: Val::Px(0.0_f32),
                        min_width: Val::Percent(100.0_f32),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::all(Val::Px(4.0_f32)),
                        row_gap: Val::Px(2.0_f32),
                        border: UiRect::all(Val::Px(1.0_f32)),
                        ..default()
                    },
                ),
            ))
            .with_children(|menu| {
                for (index, label) in options.into_iter().enumerate() {
                    let is_sel = index == selected;
                    menu.spawn((
                        Node {
                            width: Val::Percent(100.0_f32),
                            min_height: Val::Px(28.0_f32),
                            padding: UiRect::axes(Val::Px(8.0_f32), Val::Px(4.0_f32)),
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            border_radius: BorderRadius::all(Val::Px(5.0_f32)),
                            ..default()
                        },
                        CoreButton,
                        SelectOptionRow { select, index },
                        Hovered::default(),
                        TabIndex(0),
                        FocusRing::inset(),
                        ax_button(&label),
                        BackgroundColor::default(),
                    ))
                    .with_children(|row| {
                        row.spawn((
                            Text::new(label),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole {
                                color: TokenColor::Text,
                                size: TextSizeRole::Body,
                                font: if is_sel {
                                    FontRole::Semibold
                                } else {
                                    FontRole::Ui
                                },
                            },
                        ));
                        if is_sel {
                            row.spawn(icon_node(Icon::Check, EM_SMALL, TokenColor::Accent));
                        }
                    });
                }
            });
        });
    }
}

fn on_select_option_activate(
    activate: On<Activate>,
    rows: Query<&SelectOptionRow>,
    mut selects: Query<&mut UiSelectState>,
    popups: Query<(Entity, &SelectPopup)>,
    mut commands: Commands,
) {
    let Ok(row) = rows.get(activate.entity) else {
        return;
    };
    if let Ok(mut st) = selects.get_mut(row.select) {
        st.selected = row.index;
        st.open = false;
        commands.trigger(ValueChange {
            source: row.select,
            value: row.index,
        });
    }
    for (pe, p) in &popups {
        if p.0 == row.select {
            commands.entity(pe).despawn();
        }
    }
}

type SelectRowFilter = (With<SelectOptionRow>, Without<UiSelectState>);

fn sync_select_visuals(
    theme: Res<UiTheme>,
    mut selects: Query<(
        &UiSelectState,
        &Hovered,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut labels: Query<(&SelectLabel, &mut Text)>,
    mut rows: Query<(&Hovered, &mut BackgroundColor), SelectRowFilter>,
) {
    let t = theme.tokens();
    for (st, hovered, mut bg, mut border) in &mut selects {
        bg.0 = if hovered.get() || st.open {
            rgb(t.hover)
        } else {
            rgb(t.input)
        };
        *border = BorderColor::all(if st.open {
            rgb(t.accent)
        } else {
            rgb(t.border)
        });
    }
    for (lbl, mut text) in &mut labels {
        if let Ok((st, ..)) = selects.get(lbl.0)
            && let Some(val) = st.options.get(st.selected)
            && text.0 != *val
        {
            text.0 = val.clone();
        }
    }
    for (hovered, mut bg) in &mut rows {
        bg.0 = if hovered.get() {
            rgb(t.hover)
        } else {
            Color::NONE
        };
    }
}
