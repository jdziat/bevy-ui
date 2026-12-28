//! Selectable List, Tree, and sortable Table widgets for native Bevy 0.18 UI.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy::ui_widgets::{Activate, Button as CoreButton, ValueChange};

use bevy_ui_core::tokens::macos_spacing as mac;

use crate::a11y::{ax_button, ax_node, ax_option};
use crate::focus::FocusRing;
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{
    BgRole, BorderRole, FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, rgb,
};

/// Selected row index on a [`UiList`] or [`UiTable`].
#[derive(Component, Clone, Copy, Debug)]
pub struct UiSelectionState {
    pub selected: Option<usize>,
}

#[derive(Component, Clone, Copy, Debug)]
struct SelectableRow {
    owner: Entity,
    index: usize,
}

#[derive(Component, Default)]
struct ThemedRowPadding(Option<UiRect>);

#[derive(Component)]
#[require(ThemedRowPadding)]
enum ListGeometry {
    List,
    Tree { indent: f32 },
    TableHeader,
    TableRow,
}

/// Simple selectable list builder emitting [`ValueChange<usize>`] on the list entity.
pub struct UiList {
    pub label: String,
    pub rows: Vec<(String, Option<String>)>,
    pub selected: Option<usize>,
}

impl UiList {
    pub fn new(
        label: impl Into<String>,
        rows: Vec<(String, Option<String>)>,
        selected: Option<usize>,
    ) -> Self {
        Self {
            label: label.into(),
            rows,
            selected,
        }
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0_f32),
                ..default()
            },
            UiSelectionState {
                selected: self.selected,
            },
            ax_node(accesskit::Role::ListBox, self.label),
        ));
        let owner = cmd.id();
        cmd.with_children(|p| {
            for (index, (title, sub)) in self.rows.into_iter().enumerate() {
                p.spawn((
                    SelectableRow { owner, index },
                    ListGeometry::List,
                    Node {
                        width: Val::Percent(100.0_f32),
                        min_height: Val::Px(32.0_f32),
                        padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(6.0_f32)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        row_gap: Val::Px(2.0_f32),
                        border_radius: BorderRadius::all(Val::Px(6.0_f32)),
                        ..default()
                    },
                    CoreButton,
                    Hovered::default(),
                    FocusRing::inset(),
                    ax_option(&title, self.selected == Some(index)),
                    BackgroundColor::default(),
                ))
                .with_children(|r| {
                    r.spawn((
                        Text::new(title),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::body(),
                    ));
                    if let Some(s) = sub {
                        r.spawn((
                            Text::new(s),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole::caption(),
                        ));
                    }
                });
            }
        });
        owner
    }
}

/// Tree node model for [`UiTree`].
#[derive(Clone, Debug)]
pub struct TreeNode {
    pub id: u64,
    pub label: String,
    pub depth: usize,
    pub has_children: bool,
    pub expanded: bool,
}

#[derive(Component)]
struct TreeRow {
    depth: usize,
    expanded: Option<bool>,
}

#[derive(EntityEvent)]
pub(crate) struct SetTreeExpanded {
    pub entity: Entity,
    pub expanded: bool,
}

/// Hierarchical indented tree view emitting [`ValueChange<usize>`] on row activation.
pub struct UiTree {
    pub label: String,
    pub nodes: Vec<TreeNode>,
    pub selected: Option<usize>,
}

impl UiTree {
    pub fn new(label: impl Into<String>, nodes: Vec<TreeNode>, selected: Option<usize>) -> Self {
        Self {
            label: label.into(),
            nodes,
            selected,
        }
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0_f32),
                ..default()
            },
            UiSelectionState {
                selected: self.selected,
            },
            ax_node(accesskit::Role::Tree, self.label),
        ));
        let owner = cmd.id();
        cmd.with_children(|p| {
            for (index, item) in self.nodes.into_iter().enumerate() {
                let indent = 8.0_f32 + item.depth as f32 * 16.0_f32;
                let mut ax = accesskit::Node::new(accesskit::Role::TreeItem);
                ax.set_label(item.label.clone());
                ax.set_level(item.depth.saturating_add(1));
                ax.set_selected(self.selected == Some(index));
                if item.has_children {
                    ax.set_expanded(item.expanded);
                }
                ax.add_action(accesskit::Action::Click);
                ax.add_action(accesskit::Action::Focus);
                p.spawn((
                    SelectableRow { owner, index },
                    ListGeometry::Tree { indent },
                    TreeRow {
                        depth: item.depth,
                        expanded: item.has_children.then_some(item.expanded),
                    },
                    Node {
                        width: Val::Percent(100.0_f32),
                        min_height: Val::Px(26.0_f32),
                        padding: UiRect {
                            left: Val::Px(indent),
                            right: Val::Px(8.0_f32),
                            top: Val::Px(3.0_f32),
                            bottom: Val::Px(3.0_f32),
                        },
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(6.0_f32),
                        border_radius: BorderRadius::all(Val::Px(5.0_f32)),
                        ..default()
                    },
                    CoreButton,
                    Hovered::default(),
                    FocusRing::inset(),
                    bevy::a11y::AccessibilityNode::from(ax),
                    BackgroundColor::default(),
                ))
                .with_children(|r| {
                    if item.has_children {
                        // The caret is its own pointer target: a click toggles the branch
                        // without also selecting the row.
                        r.spawn((
                            icon_node(
                                if item.expanded {
                                    Icon::CaretDown
                                } else {
                                    Icon::CaretRight
                                },
                                EM_SMALL,
                                TokenColor::TextDim,
                            ),
                            Pickable::default(),
                        ))
                        .observe(toggle_tree_branch_on_caret_click);
                    } else {
                        r.spawn(Node {
                            width: Val::Px(EM_SMALL),
                            ..default()
                        });
                    }
                    r.spawn((
                        Text::new(item.label),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::body(),
                    ));
                });
            }
        });
        owner
    }
}

/// Column definition for [`UiTable`].
#[derive(Clone, Debug)]
pub struct TableColumn {
    pub title: String,
    pub grow: f32,
}

impl TableColumn {
    pub fn new(title: impl Into<String>, grow: f32) -> Self {
        Self {
            title: title.into(),
            grow: grow.max(0.2_f32),
        }
    }
}

/// Data table with header row and selectable body rows.
pub struct UiTable {
    pub label: String,
    pub columns: Vec<TableColumn>,
    pub rows: Vec<Vec<String>>,
    pub selected: Option<usize>,
}

impl UiTable {
    pub fn new(
        label: impl Into<String>,
        columns: Vec<TableColumn>,
        rows: Vec<Vec<String>>,
        selected: Option<usize>,
    ) -> Self {
        Self {
            label: label.into(),
            columns,
            rows,
            selected,
        }
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(Val::Px(1.0_f32)),
                border_radius: BorderRadius::all(Val::Px(8.0_f32)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor::default(),
            BorderColor::default(),
            BgRole(TokenColor::Card),
            BorderRole(TokenColor::Line),
            UiSelectionState {
                selected: self.selected,
            },
            ax_node(accesskit::Role::Table, self.label),
        ));
        let owner = cmd.id();
        let cols = self.columns;
        cmd.with_children(|tbl| {
            // Header
            tbl.spawn((
                ListGeometry::TableHeader,
                Node {
                    width: Val::Percent(100.0_f32),
                    min_height: Val::Px(30.0_f32),
                    padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(6.0_f32)),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0_f32),
                    border: UiRect::bottom(Val::Px(1.0_f32)),
                    ..default()
                },
                BackgroundColor::default(),
                BorderColor::default(),
                BgRole(TokenColor::Panel),
                BorderRole(TokenColor::Line),
            ))
            .with_children(|hdr| {
                for c in &cols {
                    hdr.spawn((
                        Node {
                            flex_grow: c.grow,
                            flex_basis: Val::Px(0.0_f32),
                            ..default()
                        },
                        children![(
                            Text::new(c.title.clone()),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole {
                                color: TokenColor::TextDim,
                                size: TextSizeRole::Caption,
                                font: FontRole::Semibold,
                            },
                        )],
                    ));
                }
            });

            // Body rows
            for (index, cells) in self.rows.into_iter().enumerate() {
                let first_label = cells.first().cloned().unwrap_or_default();
                tbl.spawn((
                    SelectableRow { owner, index },
                    ListGeometry::TableRow,
                    Node {
                        width: Val::Percent(100.0_f32),
                        min_height: Val::Px(30.0_f32),
                        padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(5.0_f32)),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(8.0_f32),
                        border: UiRect::bottom(Val::Px(1.0_f32)),
                        ..default()
                    },
                    CoreButton,
                    Hovered::default(),
                    FocusRing::inset(),
                    ax_button(first_label),
                    BackgroundColor::default(),
                    BorderColor::default(),
                    BorderRole(TokenColor::Line),
                ))
                .with_children(|row| {
                    for (ci, c) in cols.iter().enumerate() {
                        let text = cells.get(ci).cloned().unwrap_or_default();
                        let label = text.clone();
                        row.spawn((
                            Node {
                                flex_grow: c.grow,
                                flex_basis: Val::Px(0.0_f32),
                                ..default()
                            },
                            // Bevy attaches an accessible child to its parent only when the parent is also accessible.
                            ax_node(accesskit::Role::GenericContainer, ""),
                            children![(
                                Text::new(text),
                                TextFont::default(),
                                TextColor::WHITE,
                                TextRole::body(),
                                // A label node named by the cell text, so VoiceOver reads every cell, not only the row's name.
                                ax_node(accesskit::Role::Label, label),
                            )],
                        ));
                    }
                });
            }
        });
        owner
    }
}

/// Plugin handling row selection across [`UiList`], [`UiTree`], and [`UiTable`].
pub struct ListPlugin;

impl Plugin for ListPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_row_activate)
            .add_observer(on_list_key)
            .add_observer(on_tree_disclosure)
            .add_observer(on_row_press_focus)
            .add_systems(
                PostUpdate,
                (sync_tree_disclosure, sync_row_tab_stops)
                    .chain()
                    .before(bevy::ui::UiSystems::Layout)
                    .before(bevy::a11y::AccessibilitySystems::Update),
            )
            .add_systems(
                PostUpdate,
                (sync_rows, sync_list_geometry)
                    .after(sync_tree_disclosure)
                    .before(crate::theme::ThemeSyncSet)
                    .in_set(crate::UiStyleSet),
            );
    }
}

fn toggle_tree_branch_on_caret_click(
    mut click: On<Pointer<Click>>,
    parents: Query<&ChildOf>,
    rows: Query<&TreeRow>,
    mut commands: Commands,
) {
    click.propagate(false);
    let Ok(row_entity) = parents
        .get(click.original_event_target())
        .map(ChildOf::parent)
    else {
        return;
    };
    if let Ok(row) = rows.get(row_entity)
        && let Some(expanded) = row.expanded
    {
        // A caret click toggles the branch and also selects its row.
        commands.trigger(Activate { entity: row_entity });
        commands.trigger(SetTreeExpanded {
            entity: row_entity,
            expanded: !expanded,
        });
    }
}

fn on_tree_disclosure(
    event: On<SetTreeExpanded>,
    mut rows: Query<(&mut TreeRow, &Node), Without<bevy::ui::InteractionDisabled>>,
) {
    if let Ok((mut row, node)) = rows.get_mut(event.entity)
        && node.display != Display::None
        && row
            .expanded
            .is_some_and(|expanded| expanded != event.expanded)
    {
        row.expanded = Some(event.expanded);
    }
}

fn sync_tree_disclosure(
    owners: Query<(&Children, &UiSelectionState)>,
    changed: Query<&SelectableRow, Changed<TreeRow>>,
    mut rows: Query<(
        &TreeRow,
        &SelectableRow,
        &mut Node,
        &mut bevy::a11y::AccessibilityNode,
        &Children,
    )>,
    mut icons: Query<(&mut crate::icons::UiIcon, &mut Text)>,
    added: Query<(), Added<TreeRow>>,
    mut focus: ResMut<InputFocus>,
    mut commands: Commands,
) {
    let dirty_owners: bevy::platform::collections::HashSet<_> =
        changed.iter().map(|row| row.owner).collect();
    for owner in dirty_owners {
        let Ok((children, selection)) = owners.get(owner) else {
            continue;
        };
        let mut closed: Option<(usize, Entity)> = None;
        for entity in children.iter() {
            let Ok((row, row_id, mut node, mut ax, children)) = rows.get_mut(entity) else {
                continue;
            };
            if closed.is_some_and(|(depth, _)| row.depth <= depth) {
                closed = None;
            }
            let hidden = closed.is_some();
            if hidden != ax.is_hidden() {
                node.display = if hidden { Display::None } else { Display::Flex };
                if hidden {
                    ax.set_hidden();
                } else {
                    ax.clear_hidden();
                }
            }
            // Only a collapse the user made moves focus or selection. A tree that mounts with
            // a collapsed branch keeps both where they were.
            if let Some((_, branch)) = closed
                && !added.contains(entity)
                && (focus.get() == Some(entity) || selection.selected == Some(row_id.index))
            {
                focus.set(branch);
                commands.trigger(Activate { entity: branch });
            }
            if let Some(expanded) = row.expanded {
                let (action, other, caret) = if expanded {
                    (
                        accesskit::Action::Collapse,
                        accesskit::Action::Expand,
                        Icon::CaretDown,
                    )
                } else {
                    (
                        accesskit::Action::Expand,
                        accesskit::Action::Collapse,
                        Icon::CaretRight,
                    )
                };
                if ax.is_expanded() != Some(expanded) || !ax.supports_action(action) {
                    ax.set_expanded(expanded);
                    ax.remove_action(other);
                    ax.add_action(action);
                }
                if let Some(icon_entity) = children.first()
                    && let Ok((mut icon, mut text)) = icons.get_mut(*icon_entity)
                    && icon.0 != caret
                {
                    icon.0 = caret;
                    text.0 = caret.ch().to_string();
                }
                if !expanded && !hidden {
                    closed = Some((row.depth, entity));
                }
            }
        }
    }
}

/// Roving tab stop: a list, tree or table takes one Tab stop, on its selected row when that row is
/// enabled, otherwise on its first enabled row. Arrow keys move among the rows.
fn sync_row_tab_stops(
    mut commands: Commands,
    owners: Query<&UiSelectionState>,
    rows: Query<(
        Entity,
        &SelectableRow,
        Has<bevy::ui::InteractionDisabled>,
        Has<TabIndex>,
        &Node,
    )>,
) {
    use std::collections::HashMap;

    // The stop row per owner: the selected row if enabled, else the first enabled row.
    let mut stop_of: HashMap<Entity, usize> = HashMap::new();
    let mut enabled_first: HashMap<Entity, usize> = HashMap::new();
    for (_, row, disabled, _, node) in &rows {
        if disabled || node.display == Display::None {
            continue;
        }
        enabled_first
            .entry(row.owner)
            .and_modify(|i| *i = (*i).min(row.index))
            .or_insert(row.index);
    }
    for (&owner, &first) in &enabled_first {
        let Ok(state) = owners.get(owner) else {
            continue;
        };
        let selected_enabled = state.selected.filter(|&sel| {
            rows.iter().any(|(_, row, disabled, _, node)| {
                row.owner == owner && row.index == sel && !disabled && node.display != Display::None
            })
        });
        stop_of.insert(owner, selected_enabled.unwrap_or(first));
    }

    for (entity, row, disabled, has_stop, node) in &rows {
        let is_stop = !disabled
            && node.display != Display::None
            && stop_of.get(&row.owner) == Some(&row.index);
        match (is_stop, has_stop) {
            (true, false) => {
                commands.entity(entity).insert(TabIndex(0));
            }
            (false, true) => {
                commands.entity(entity).remove::<TabIndex>();
            }
            _ => {}
        }
    }
}

/// Lists, tree rows and table body rows take arrow-key navigation; the table header does not.
fn is_navigable_row(geometry: &ListGeometry) -> bool {
    !matches!(geometry, ListGeometry::TableHeader)
}

/// A press on a list, tree or table row focuses that row. An unselected row has no Tab stop, so
/// without this the press would bubble to the window and clear focus.
fn on_row_press_focus(
    mut acquire: On<bevy::input_focus::AcquireFocus>,
    rows: Query<Has<bevy::ui::InteractionDisabled>, With<SelectableRow>>,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
) {
    let Ok(disabled) = rows.get(acquire.focused_entity) else {
        return;
    };
    acquire.propagate(false);
    if !disabled {
        focus.set(acquire.focused_entity);
        focus_visible.0 = false;
    }
}

fn on_list_key(
    mut event: On<bevy::input_focus::FocusedInput<bevy::input::keyboard::KeyboardInput>>,
    mut focus: ResMut<bevy::input_focus::InputFocus>,
    mut focus_visible: ResMut<bevy::input_focus::InputFocusVisible>,
    rows: Query<(
        Entity,
        &SelectableRow,
        &ListGeometry,
        &Node,
        Has<bevy::ui::InteractionDisabled>,
        Option<&InheritedVisibility>,
    )>,
    children: Query<&Children>,
    tree_rows: Query<&TreeRow>,
    mut commands: Commands,
) {
    if event.input.state != bevy::input::ButtonState::Pressed
        || focus.0 != Some(event.focused_entity)
    {
        return;
    }
    let key = event.input.key_code;
    if !matches!(
        key,
        KeyCode::ArrowUp
            | KeyCode::ArrowDown
            | KeyCode::ArrowLeft
            | KeyCode::ArrowRight
            | KeyCode::Home
            | KeyCode::End
    ) {
        return;
    }
    let Ok((_, current, geometry, node, false, _)) = rows.get(event.focused_entity) else {
        return;
    };
    if !is_navigable_row(geometry) || node.display == Display::None {
        return;
    }
    let Ok(siblings) = children.get(current.owner) else {
        return;
    };
    let tree = tree_rows.get(event.focused_entity).ok();
    if matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowRight) && tree.is_none() {
        return;
    }
    event.propagate(false);
    if let Some(tree) = tree {
        let requested = match key {
            KeyCode::ArrowRight if tree.expanded == Some(false) => Some(true),
            KeyCode::ArrowLeft if tree.expanded == Some(true) => Some(false),
            _ => None,
        };
        if let Some(expanded) = requested {
            commands.trigger(SetTreeExpanded {
                entity: event.focused_entity,
                expanded,
            });
            return;
        }
    }
    let mut eligible = siblings.iter().filter_map(|entity| {
        let (entity, row, geometry, node, false, visibility) = rows.get(entity).ok()? else {
            return None;
        };
        if !is_navigable_row(geometry) {
            return None;
        }
        (node.display != Display::None && visibility.is_none_or(|visibility| visibility.get()))
            .then_some((row.index, entity))
    });
    let target = match key {
        KeyCode::ArrowUp => eligible
            .filter(|(i, _)| *i < current.index)
            .max_by_key(|(i, _)| *i),
        KeyCode::ArrowDown => eligible
            .filter(|(i, _)| *i > current.index)
            .min_by_key(|(i, _)| *i),
        KeyCode::Home => eligible.min_by_key(|(i, _)| *i),
        KeyCode::End => eligible.max_by_key(|(i, _)| *i),
        KeyCode::ArrowRight => {
            let tree = tree.expect("tree-only key");
            let end = siblings
                .iter()
                .skip(current.index + 1)
                .position(|entity| {
                    tree_rows
                        .get(entity)
                        .is_ok_and(|row| row.depth <= tree.depth)
                })
                .map_or(siblings.len(), |offset| current.index + 1 + offset);
            eligible.find(|&(i, e)| {
                i > current.index
                    && i < end
                    && tree_rows
                        .get(e)
                        .is_ok_and(|row| row.depth == tree.depth.saturating_add(1))
            })
        }
        KeyCode::ArrowLeft => {
            let depth = tree.expect("tree-only key").depth;
            let parent = siblings
                .iter()
                .take(current.index)
                .filter(|&entity| tree_rows.get(entity).is_ok_and(|row| row.depth < depth))
                .last();
            eligible.find(|&(_, entity)| Some(entity) == parent)
        }
        _ => unreachable!(),
    };
    if let Some((_, entity)) = target.filter(|(_, entity)| *entity != event.focused_entity) {
        focus.set(entity);
        focus_visible.0 = true;
        commands.trigger(Activate { entity });
    }
}

fn sync_list_geometry(
    theme: Res<UiTheme>,
    mut rows: Query<(Ref<ListGeometry>, &mut Node, &mut ThemedRowPadding)>,
) {
    let macos = theme.tokens().is_macos_family();
    for (kind, mut node, mut themed_padding) in &mut rows {
        if !theme.is_changed() && !kind.is_added() {
            continue;
        }
        let (portable_height, native_height, portable_x, portable_y) = match *kind {
            ListGeometry::List => (32.0, mac::LIST_ROW, 10.0, 6.0),
            ListGeometry::Tree { .. } => (26.0, mac::LIST_ROW, 8.0, 3.0),
            ListGeometry::TableHeader => (30.0, mac::TABLE_HEADER, 10.0, 6.0),
            ListGeometry::TableRow => (30.0, mac::TABLE_ROW, 10.0, 5.0),
        };
        let min_height = Val::Px(if macos {
            native_height
        } else {
            portable_height
        });
        if node.min_height != min_height {
            node.min_height = min_height;
        }
        let mut portable_padding = UiRect::axes(Val::Px(portable_x), Val::Px(portable_y));
        let mut native_padding = UiRect::axes(Val::Px(mac::STEP), Val::Px(mac::ROW_PAD_Y));
        match *kind {
            ListGeometry::Tree { indent } => {
                portable_padding.left = Val::Px(indent);
                native_padding.left = Val::Px(indent);
                let gap = Val::Px(if macos { mac::TIGHT } else { 6.0 });
                if node.column_gap != gap {
                    node.column_gap = gap;
                }
            }
            ListGeometry::List => {
                let gap = Val::Px(if macos { mac::TIGHT } else { 2.0 });
                if node.row_gap != gap {
                    node.row_gap = gap;
                }
            }
            _ => {}
        }
        // Rows spawn with portable defaults. Only replace padding that still
        // matches the constructor or the last value applied by the theme.
        let previous = themed_padding.0.unwrap_or(portable_padding);
        if node.padding == previous {
            let next = if macos {
                native_padding
            } else {
                portable_padding
            };
            if next != previous {
                node.padding = next;
                themed_padding.0 = Some(next);
            }
        }
    }
}

fn on_row_activate(
    activate: On<Activate>,
    rows: Query<&SelectableRow>,
    mut owners: Query<&mut UiSelectionState>,
    mut commands: Commands,
) {
    let Ok(row) = rows.get(activate.entity) else {
        return;
    };
    if let Ok(mut st) = owners.get_mut(row.owner) {
        st.selected = Some(row.index);
        commands.trigger(ValueChange {
            source: row.owner,
            value: row.index,
        });
    }
}

fn sync_rows(
    theme: Res<UiTheme>,
    owners: Query<&UiSelectionState>,
    mut rows: Query<(
        &SelectableRow,
        &Hovered,
        &mut BackgroundColor,
        &mut bevy::a11y::AccessibilityNode,
    )>,
) {
    let t = theme.tokens();
    for (row, hovered, mut bg, mut ax) in &mut rows {
        let selected = owners
            .get(row.owner)
            .is_ok_and(|s| s.selected == Some(row.index));
        if ax.is_selected() != Some(selected) {
            ax.set_selected(selected);
        }
        bg.0 = if selected {
            rgb(t.selection)
        } else if hovered.get() {
            rgb(t.hover)
        } else {
            Color::NONE
        };
    }
}
