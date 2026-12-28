//! Command Palette (`Cmd/Ctrl+K`) with fuzzy substring filtering, keyboard highlight navigation,
//! shortcut hints, and FocusTrap.

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy::ui_widgets::{Activate, Button as CoreButton, ValueChange};

use crate::a11y::{ax_button, ax_modal, ax_node};
use crate::divider::UiDivider;
use crate::field::{TextFieldSubmit, UiTextField};
use crate::focus::{FocusTrap, FocusTrapEscape};
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{
    FontRole, SurfaceKind, TextRole, TextSizeRole, TokenColor, UiTheme, rgb, surface_node,
};

pub const WIDTH: f32 = 540.0_f32;

/// One command entry inside [`UiPalette`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteEntry {
    pub icon: Icon,
    pub title: String,
    pub subtitle: String,
    pub shortcut: String,
}

impl PaletteEntry {
    pub fn new(
        icon: Icon,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        shortcut: impl Into<String>,
    ) -> Self {
        Self {
            icon,
            title: title.into(),
            subtitle: subtitle.into(),
            shortcut: shortcut.into(),
        }
    }
}

/// Filter `entries` by case-insensitive query tokens, returning original indices.
pub fn filter_entries(entries: &[PaletteEntry], query: &str) -> Vec<usize> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return (0..entries.len()).collect();
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            let hay = format!("{} {}", e.title, e.subtitle).to_ascii_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .map(|(i, _)| i)
        .collect()
}

/// Event emitted when a command is chosen from a [`UiPalette`].
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct PaletteChosen {
    pub entity: Entity,
    pub index: usize,
}

/// Event emitted when a [`UiPalette`] is dismissed via Escape.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct PaletteClosed {
    pub entity: Entity,
}

/// Live state on an open [`UiPalette`] overlay entity.
#[derive(Component, Clone, Debug)]
pub struct UiPaletteState {
    pub entries: Vec<PaletteEntry>,
    pub query: String,
    pub filtered: Vec<usize>,
    pub highlight: usize,
    pub input_entity: Entity,
    pub list_entity: Entity,
}

#[derive(Component, Clone, Copy, Debug)]
struct PaletteInput(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct PaletteRow {
    palette: Entity,
    filtered_pos: usize,
    entry_index: usize,
}

/// Command palette overlay builder.
pub struct UiPalette {
    pub entries: Vec<PaletteEntry>,
    pub initial_query: String,
}

impl UiPalette {
    pub fn new(entries: Vec<PaletteEntry>) -> Self {
        Self {
            entries,
            initial_query: String::new(),
        }
    }

    pub fn query(mut self, query: impl Into<String>) -> Self {
        self.initial_query = query.into();
        self
    }

    pub fn spawn_overlay(
        self,
        commands: &mut Commands,
        focus: &mut InputFocus,
        focus_visible: &mut InputFocusVisible,
    ) -> Entity {
        let prev = focus.0;
        let filtered = filter_entries(&self.entries, &self.initial_query);
        let mut input_entity = Entity::PLACEHOLDER;
        let mut list_entity = Entity::PLACEHOLDER;

        let mut root_cmd = commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0_f32),
                left: Val::Px(0.0_f32),
                width: Val::Percent(100.0_f32),
                height: Val::Percent(100.0_f32),
                padding: UiRect::top(Val::Px(84.0_f32)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::FlexStart,
                ..default()
            },
            GlobalZIndex(350),
            BackgroundColor(Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.42_f32)),
            FocusTrap::modal(prev),
            TabGroup::modal(),
            ax_modal(accesskit::Role::Dialog, "Command Palette"),
        ));
        let palette = root_cmd.id();
        let initial_query = self.initial_query.clone();

        root_cmd.with_children(|scrim| {
            scrim
                .spawn((
                    surface_node(
                        SurfaceKind::Popover,
                        Node {
                            width: Val::Px(WIDTH),
                            max_width: Val::Percent(92.0_f32),
                            padding: UiRect::all(Val::Px(12.0_f32)),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(8.0_f32),
                            border: UiRect::all(Val::Px(1.0_f32)),
                            ..default()
                        },
                    ),
                    // Bevy attaches an accessible child to its parent only when the parent is also accessible.
                    crate::a11y::ax_node(accesskit::Role::GenericContainer, ""),
                ))
                .with_children(|panel| {
                    input_entity = UiTextField::new("Search commands")
                        .placeholder("Type a command...")
                        .value(initial_query)
                        .spawn_in(panel);
                    panel
                        .commands()
                        .entity(input_entity)
                        .insert(PaletteInput(palette));

                    UiDivider::horizontal().spawn_in(panel);

                    list_entity = panel
                        .spawn((
                            Node {
                                width: Val::Percent(100.0_f32),
                                max_height: Val::Px(320.0_f32),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(4.0_f32),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            // Bevy attaches an accessible child to its parent only when the parent is also accessible.
                            crate::a11y::ax_node(accesskit::Role::GenericContainer, ""),
                        ))
                        .id();
                });
        });

        let state = UiPaletteState {
            entries: self.entries,
            query: self.initial_query,
            filtered,
            highlight: 0,
            input_entity,
            list_entity,
        };
        rebuild_palette_rows(commands, palette, &state);
        commands.entity(palette).insert(state);

        focus.set(input_entity);
        focus_visible.0 = true;
        palette
    }
}

fn rebuild_palette_rows(commands: &mut Commands, palette: Entity, st: &UiPaletteState) {
    commands
        .entity(st.list_entity)
        .despawn_related::<Children>();
    commands.entity(st.list_entity).with_children(|list| {
        if st.filtered.is_empty() {
            list.spawn((
                Node {
                    padding: UiRect::all(Val::Px(12.0_f32)),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                children![(
                    Text::new("No matching commands"),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::muted(),
                )],
            ));
            return;
        }
        for (pos, &entry_index) in st.filtered.iter().enumerate() {
            let entry = &st.entries[entry_index];
            let hi = pos == st.highlight;
            let fg = if hi {
                TokenColor::OnAccent
            } else {
                TokenColor::Text
            };
            let sub_fg = if hi {
                TokenColor::OnAccent
            } else {
                TokenColor::TextDim
            };
            list.spawn((
                PaletteRow {
                    palette,
                    filtered_pos: pos,
                    entry_index,
                },
                Node {
                    width: Val::Percent(100.0_f32),
                    min_height: Val::Px(38.0_f32),
                    padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(6.0_f32)),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: Val::Px(10.0_f32),
                    border_radius: BorderRadius::all(Val::Px(7.0_f32)),
                    ..default()
                },
                CoreButton,
                Hovered::default(),
                ax_button(&entry.title),
                BackgroundColor::default(),
            ))
            .with_children(|row| {
                row.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(10.0_f32),
                    ..default()
                })
                .with_children(|lhs| {
                    lhs.spawn(icon_node(entry.icon, EM_SMALL, fg));
                    lhs.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(1.0_f32),
                        ..default()
                    })
                    .with_children(|col| {
                        col.spawn((
                            Text::new(entry.title.clone()),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole {
                                color: fg,
                                size: TextSizeRole::Body,
                                font: FontRole::Semibold,
                            },
                        ));
                        if !entry.subtitle.is_empty() {
                            col.spawn((
                                Text::new(entry.subtitle.clone()),
                                TextFont::default(),
                                TextColor::WHITE,
                                TextRole::caption().with_color(sub_fg),
                            ));
                        }
                    });
                });
                if !entry.shortcut.is_empty() {
                    row.spawn((
                        Text::new(entry.shortcut.clone()),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::caption().with_color(sub_fg),
                    ));
                }
            });
        }
    });
}

/// Plugin handling palette live filtering, arrow navigation, Enter selection, and Escape close.
pub struct PalettePlugin;

impl Plugin for PalettePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_palette_query_change)
            .add_observer(on_palette_submit)
            .add_observer(on_palette_row_activate)
            .add_observer(on_palette_escape)
            .add_systems(Update, handle_palette_arrows)
            .add_systems(PostUpdate, sync_palette_rows);
    }
}

fn on_palette_query_change(
    change: On<ValueChange<String>>,
    inputs: Query<&PaletteInput>,
    mut palettes: Query<&mut UiPaletteState>,
    mut commands: Commands,
) {
    let Ok(inp) = inputs.get(change.source) else {
        return;
    };
    if let Ok(mut st) = palettes.get_mut(inp.0) {
        st.query = change.value.clone();
        st.filtered = filter_entries(&st.entries, &st.query);
        st.highlight = 0;
        rebuild_palette_rows(&mut commands, inp.0, &st);
    }
}

fn on_palette_submit(
    submit: On<TextFieldSubmit>,
    inputs: Query<&PaletteInput>,
    palettes: Query<&UiPaletteState>,
    mut commands: Commands,
) {
    let Ok(inp) = inputs.get(submit.entity) else {
        return;
    };
    if let Ok(st) = palettes.get(inp.0)
        && let Some(&idx) = st.filtered.get(st.highlight)
    {
        commands.trigger(PaletteChosen {
            entity: inp.0,
            index: idx,
        });
    }
}

fn on_palette_row_activate(
    activate: On<Activate>,
    rows: Query<&PaletteRow>,
    mut commands: Commands,
) {
    if let Ok(r) = rows.get(activate.entity) {
        commands.trigger(PaletteChosen {
            entity: r.palette,
            index: r.entry_index,
        });
    }
}

fn on_palette_escape(
    esc: On<FocusTrapEscape>,
    palettes: Query<(), With<UiPaletteState>>,
    mut commands: Commands,
) {
    if palettes.contains(esc.entity) {
        commands.trigger(PaletteClosed { entity: esc.entity });
    }
}

fn handle_palette_arrows(
    mut keys: MessageReader<KeyboardInput>,
    mut palettes: Query<(Entity, &mut UiPaletteState)>,
    mut commands: Commands,
) {
    let pressed: Vec<KeyCode> = keys
        .read()
        .filter(|e| e.state == ButtonState::Pressed)
        .map(|e| e.key_code)
        .collect();
    if pressed.is_empty() {
        return;
    }
    for (entity, mut st) in &mut palettes {
        if st.filtered.is_empty() {
            continue;
        }
        let mut moved = false;
        for key in &pressed {
            match key {
                KeyCode::ArrowDown => {
                    st.highlight = (st.highlight + 1) % st.filtered.len();
                    moved = true;
                }
                KeyCode::ArrowUp => {
                    st.highlight = (st.highlight + st.filtered.len() - 1) % st.filtered.len();
                    moved = true;
                }
                _ => {}
            }
        }
        if moved {
            rebuild_palette_rows(&mut commands, entity, &st);
        }
    }
}

fn sync_palette_rows(
    theme: Res<UiTheme>,
    palettes: Query<&UiPaletteState>,
    mut rows: Query<(&PaletteRow, &Hovered, &mut BackgroundColor)>,
) {
    let t = theme.tokens();
    for (row, hovered, mut bg) in &mut rows {
        let hi = palettes
            .get(row.palette)
            .is_ok_and(|s| s.highlight == row.filtered_pos);
        bg.0 = if hi {
            rgb(t.accent)
        } else if hovered.get() {
            rgb(t.hover)
        } else {
            Color::NONE
        };
    }
}
