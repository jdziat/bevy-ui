//! Searchable keyboard shortcuts modal overlay ([`UiKeySheet`]), ported from manta-ray's D6 spec.
//!
//! Displays grouped shortcuts with styled OS keycap pills (`Kbd`), live filtering via
//! [`UiTextField::search`], and click-outside or Escape dismissal.

use bevy::input_focus::tab_navigation::TabGroup;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::events::{Click, Pointer};
use bevy::prelude::*;
use bevy::ui::{BorderRadius, GlobalZIndex};
use bevy::ui_widgets::{Activate, ValueChange};
use bevy_ui_core::keys::{KeyEntry, sheet_groups};

use crate::a11y::{ax_modal, ax_node};
use crate::button::{Kind, UiButton};
use crate::controls::{fg_wash, windows_control_edge};
use crate::field::UiTextField;
use crate::focus::{FocusTrap, FocusTrapEscape};
use crate::icons::Icon;
use crate::scroll::UiScrollArea;
use crate::theme::{
    FontRole, SurfaceKind, TextRole, TextSizeRole, TokenColor, UiTheme, rgb, surface_node,
};

/// Event emitted on the [`UiKeySheet`] root entity when it closes.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct KeySheetClosed {
    pub entity: Entity,
}

#[derive(Component, Clone, Debug)]
struct KeySheetRoot;

#[derive(Component, Clone, Copy, Debug)]
struct KeySheetBackdrop(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct KeySheetCloseBtn(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct KeySheetSearchField(Entity);

#[derive(Component, Clone, Debug)]
struct KeySheetRow {
    sheet: Entity,
    haystack: String,
}

#[derive(Component, Clone, Debug)]
struct KeySheetGroupBox {
    sheet: Entity,
    group_haystacks: Vec<String>,
}

#[derive(Component, Clone, Copy, Debug)]
struct KbdPill;

/// Searchable keyboard shortcuts overlay builder.
#[derive(Clone, Debug)]
pub struct UiKeySheet {
    pub title: String,
    pub entries: Vec<KeyEntry>,
}

impl UiKeySheet {
    pub fn new(entries: Vec<KeyEntry>) -> Self {
        Self {
            title: "Keyboard Shortcuts".to_string(),
            entries,
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Spawn a styled inline keycap badge (e.g. `⌘K`, `Ctrl+Shift+P`, `Esc`) anywhere in a UI.
    pub fn spawn_kbd(parent: &mut ChildSpawnerCommands, keys: impl Into<String>) -> Entity {
        parent
            .spawn((
                Node {
                    padding: UiRect::axes(Val::Px(7.0_f32), Val::Px(3.0_f32)),
                    border: UiRect::all(Val::Px(1.0_f32)),
                    border_radius: BorderRadius::all(Val::Px(5.0_f32)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::NONE),
                BorderColor::all(Color::NONE),
                KbdPill,
                children![(
                    Text::new(keys.into()),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole {
                        size: TextSizeRole::Caption,
                        color: TokenColor::Text,
                        font: FontRole::Mono,
                    },
                )],
            ))
            .id()
    }

    /// Spawn the modal keyboard shortcuts sheet overlay.
    pub fn spawn_overlay(self, commands: &mut Commands, previous_focus: Option<Entity>) -> Entity {
        let mut root_cmd = commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0_f32),
                left: Val::Px(0.0_f32),
                width: Val::Percent(100.0_f32),
                height: Val::Percent(100.0_f32),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(310),
            KeySheetRoot,
            FocusTrap::modal(previous_focus),
            TabGroup::modal(),
            ax_modal(accesskit::Role::Dialog, &self.title),
        ));
        let sheet_id = root_cmd.id();
        let title = self.title;
        let groups = sheet_groups(&self.entries);

        root_cmd.with_children(|layer| {
            // Scrim backdrop
            layer.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(0.0_f32),
                    left: Val::Px(0.0_f32),
                    width: Val::Percent(100.0_f32),
                    height: Val::Percent(100.0_f32),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.48_f32)),
                KeySheetBackdrop(sheet_id),
            ));

            // Modal card
            layer
                .spawn((
                    surface_node(
                        SurfaceKind::Popover,
                        Node {
                            width: Val::Px(560.0_f32),
                            max_width: Val::Percent(92.0_f32),
                            max_height: Val::Percent(82.0_f32),
                            padding: UiRect::all(Val::Px(20.0_f32)),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(12.0_f32),
                            border: UiRect::all(Val::Px(1.0_f32)),
                            ..default()
                        },
                    ),
                    // Bevy attaches an accessible child to its parent only when the parent is also accessible.
                    ax_node(accesskit::Role::GenericContainer, ""),
                ))
                .with_children(|panel| {
                    // Header row
                    panel
                        .spawn((
                            Node {
                                width: Val::Percent(100.0_f32),
                                flex_direction: FlexDirection::Row,
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            // Bevy attaches an accessible child to its parent only when the parent is also accessible.
                            ax_node(accesskit::Role::GenericContainer, ""),
                        ))
                        .with_children(|hdr| {
                            hdr.spawn((
                                Text::new(title),
                                TextFont::default(),
                                TextColor::WHITE,
                                TextRole::title(),
                            ));
                            let close_e =
                                UiButton::icon_only(Kind::Ghost, Icon::Close, "Close shortcuts")
                                    .spawn_in(hdr);
                            hdr.commands()
                                .entity(close_e)
                                .insert(KeySheetCloseBtn(sheet_id));
                        });

                    // Live search field
                    let search_e = UiTextField::search("Filter shortcuts")
                        .placeholder("Filter by key, action, or group…")
                        .spawn_in(panel);
                    panel
                        .commands()
                        .entity(search_e)
                        .insert(KeySheetSearchField(sheet_id));

                    // Scrollable shortcut groups
                    UiScrollArea::vertical().spawn_in(panel, |body| {
                        body.spawn(Node {
                            width: Val::Percent(100.0_f32),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(14.0_f32),
                            ..default()
                        })
                        .with_children(|list| {
                            for g in groups {
                                let group_haystacks: Vec<String> = g
                                    .entries
                                    .iter()
                                    .map(|e| {
                                        format!(
                                            "{} {} {} {}",
                                            e.group, e.label, e.description, e.keys
                                        )
                                        .to_lowercase()
                                    })
                                    .collect();
                                list.spawn((
                                    Node {
                                        width: Val::Percent(100.0_f32),
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(6.0_f32),
                                        ..default()
                                    },
                                    KeySheetGroupBox {
                                        sheet: sheet_id,
                                        group_haystacks,
                                    },
                                ))
                                .with_children(|gbox| {
                                    gbox.spawn((
                                        Text::new(g.group.to_uppercase()),
                                        TextFont::default(),
                                        TextColor::WHITE,
                                        TextRole::micro(),
                                    ));
                                    for entry in g.entries {
                                        let haystack = format!(
                                            "{} {} {} {}",
                                            entry.group, entry.label, entry.description, entry.keys
                                        )
                                        .to_lowercase();
                                        gbox.spawn((
                                            Node {
                                                width: Val::Percent(100.0_f32),
                                                min_height: Val::Px(32.0_f32),
                                                padding: UiRect::axes(
                                                    Val::Px(4.0_f32),
                                                    Val::Px(4.0_f32),
                                                ),
                                                flex_direction: FlexDirection::Row,
                                                justify_content: JustifyContent::SpaceBetween,
                                                align_items: AlignItems::Center,
                                                column_gap: Val::Px(12.0_f32),
                                                ..default()
                                            },
                                            KeySheetRow {
                                                sheet: sheet_id,
                                                haystack,
                                            },
                                        ))
                                        .with_children(
                                            |row| {
                                                row.spawn(Node {
                                                    flex_direction: FlexDirection::Column,
                                                    row_gap: Val::Px(1.0_f32),
                                                    ..default()
                                                })
                                                .with_children(|info| {
                                                    info.spawn((
                                                        Text::new(entry.label),
                                                        TextFont::default(),
                                                        TextColor::WHITE,
                                                        TextRole::semibold(),
                                                    ));
                                                    if !entry.description.is_empty() {
                                                        info.spawn((
                                                            Text::new(entry.description),
                                                            TextFont::default(),
                                                            TextColor::WHITE,
                                                            TextRole::caption(),
                                                        ));
                                                    }
                                                });
                                                UiKeySheet::spawn_kbd(row, entry.keys);
                                            },
                                        );
                                    }
                                });
                            }
                        });
                    });
                });
        });

        sheet_id
    }
}

/// Plugin maintaining [`UiKeySheet`] filtering, keycap styling, and dismissal.
pub struct KeySheetPlugin;

impl Plugin for KeySheetPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_keysheet_backdrop)
            .add_observer(on_keysheet_close_btn)
            .add_observer(on_keysheet_escape)
            .add_observer(on_keysheet_search)
            .add_systems(Update, auto_focus_keysheet_search)
            .add_systems(PostUpdate, sync_kbd_pills.in_set(crate::UiStyleSet));
    }
}

fn auto_focus_keysheet_search(
    added: Query<Entity, Added<KeySheetSearchField>>,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
) {
    if let Some(search_e) = added.iter().last() {
        focus.set(search_e);
        focus_visible.0 = true;
    }
}

fn close_sheet(commands: &mut Commands, sheet: Entity) {
    commands.trigger(KeySheetClosed { entity: sheet });
    commands.entity(sheet).despawn();
}

fn on_keysheet_backdrop(
    click: On<Pointer<Click>>,
    backdrops: Query<&KeySheetBackdrop>,
    mut commands: Commands,
) {
    if let Ok(b) = backdrops.get(click.entity) {
        close_sheet(&mut commands, b.0);
    }
}

fn on_keysheet_close_btn(
    activate: On<Activate>,
    btns: Query<&KeySheetCloseBtn>,
    mut commands: Commands,
) {
    if let Ok(b) = btns.get(activate.entity) {
        close_sheet(&mut commands, b.0);
    }
}

fn on_keysheet_escape(
    escape: On<FocusTrapEscape>,
    sheets: Query<(), With<KeySheetRoot>>,
    mut commands: Commands,
) {
    if sheets.contains(escape.entity) {
        close_sheet(&mut commands, escape.entity);
    }
}

fn on_keysheet_search(
    change: On<ValueChange<String>>,
    fields: Query<&KeySheetSearchField>,
    mut rows: Query<(&KeySheetRow, &mut Node), Without<KeySheetGroupBox>>,
    mut groups: Query<(&KeySheetGroupBox, &mut Node), Without<KeySheetRow>>,
) {
    let Ok(field) = fields.get(change.source) else {
        return;
    };
    let needle = change.value.trim().to_lowercase();
    for (row, mut node) in &mut rows {
        if row.sheet != field.0 {
            continue;
        }
        let matches = needle.is_empty() || row.haystack.contains(&needle);
        node.display = if matches {
            Display::Flex
        } else {
            Display::None
        };
    }
    for (g, mut node) in &mut groups {
        if g.sheet != field.0 {
            continue;
        }
        let any = needle.is_empty() || g.group_haystacks.iter().any(|h| h.contains(&needle));
        node.display = if any { Display::Flex } else { Display::None };
    }
}

fn sync_kbd_pills(
    theme: Res<UiTheme>,
    mut pills: Query<(
        Ref<KbdPill>,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    let r = if t.windows_fluent {
        4.0_f32
    } else if t.gnome_flat {
        6.0_f32
    } else {
        5.0_f32
    };
    let rad = BorderRadius::all(Val::Px(r));
    for (pill, mut node, mut bg, mut border) in &mut pills {
        if !theme_changed && !pill.is_changed() {
            continue;
        }
        if node.border_radius != rad {
            node.border_radius = rad;
        }
        if t.gnome_flat {
            bg.0 = rgb(fg_wash(t, t.card, 0.10_f32));
            *border = BorderColor::all(Color::NONE);
        } else if t.windows_fluent {
            bg.0 = rgb(t.input);
            *border = BorderColor::all(rgb(windows_control_edge(t)));
        } else {
            bg.0 = rgb(t.input);
            *border = BorderColor::all(rgb(t.line));
        }
    }
}
