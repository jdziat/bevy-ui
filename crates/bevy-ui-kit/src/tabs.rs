//! Native Bevy 0.18 TabStrip with OS-authentic per-skin visuals:
//! - **macOS**: raised capsule/rounded tab with soft elevation and no underline
//! - **GNOME**: AdwTabBar filled pill (radius 9) and no underline
//! - **Windows 11**: TabView top-rounded attached card tab and no underline
//! - **KDE Plasma 6**: Breeze tab with 3 px accent underline sitting on the bar border

use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyCode, KeyboardInput};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, BoxShadow, ShadowStyle};
use bevy::ui_widgets::{Activate, Button as CoreButton, ValueChange};
use bevy_ui_core::tokens::Scheme;

use crate::a11y::{ax_button, ax_node};
use crate::controls::fg_wash;
use crate::focus::FocusRing;
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{
    BgRole, FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, lerp_rgb, rgb, rim_color,
};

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
    /// Position in the strip, so arrow keys can find the neighbour.
    index: usize,
    /// A busy tab shows progress and does not take selection.
    busy: bool,
}

#[derive(Component, Clone, Copy, Debug)]
struct TabLabel {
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
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Stretch,
                    column_gap: Val::Px(4.0_f32),
                    overflow: Overflow::clip(),
                    ..default()
                },
                // Bevy attaches an accessible child to its parent only when the parent is also accessible.
                ax_node(accesskit::Role::GenericContainer, ""),
            ))
            .with_children(|row| {
                for (index, item) in items.into_iter().enumerate() {
                    let is_active = active == Some(item.id);
                    let tab_id = item.id;
                    let mut ax = accesskit::Node::new(accesskit::Role::Tab);
                    ax.set_label(item.label.clone());
                    ax.set_selected(is_active);
                    ax.add_action(accesskit::Action::Click);
                    ax.add_action(accesskit::Action::Focus);

                    row.spawn((
                        TabButton {
                            strip,
                            id: tab_id,
                            index,
                            busy: item.busy,
                        },
                        Node {
                            min_height: Val::Px(32.0_f32),
                            padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(0.0_f32)),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::SpaceBetween,
                            border: UiRect::ZERO,
                            border_radius: BorderRadius::top(Val::Px(6.0_f32)),
                            ..default()
                        },
                        CoreButton,
                        Hovered::default(),
                        FocusRing::inset(),
                        bevy::a11y::AccessibilityNode::from(ax),
                        BackgroundColor::default(),
                        BorderColor::default(),
                        BoxShadow::default(),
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
                                TabLabel { strip, id: tab_id },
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
                                        width: Val::Px(24.0_f32),
                                        height: Val::Px(24.0_f32),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        border_radius: BorderRadius::all(Val::Px(4.0_f32)),
                                        ..default()
                                    },
                                    CoreButton,
                                    Hovered::default(),
                                    TabIndex(0),
                                    FocusRing::inset(),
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

/// Plugin handling tab selection, closing, adding, and OS-native active tab styling.
pub struct TabsPlugin;

impl Plugin for TabsPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_tab_activate)
            .add_observer(on_tab_close_activate)
            .add_observer(on_tab_add_activate)
            .add_systems(Update, handle_tab_arrows)
            .add_systems(PostUpdate, sync_tab_stops)
            .add_systems(
                PostUpdate,
                sync_tabs
                    .before(crate::theme::ThemeSyncSet)
                    .in_set(crate::UiStyleSet),
            );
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

/// Arrow keys move focus along a tab strip and select the tab they land on (AppKit tab view and segmented control).
/// Left and right step one tab and stop at the ends; Home and End jump to the first and last tab.
fn handle_tab_arrows(
    mut keys: MessageReader<KeyboardInput>,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
    tabs: Query<(Entity, &TabButton)>,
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
    let Some(current) = focus.0 else {
        return;
    };
    let Ok((_, here)) = tabs.get(current) else {
        return;
    };
    let mut strip_tabs: Vec<(usize, Entity)> = tabs
        .iter()
        .filter(|(_, t)| t.strip == here.strip)
        .map(|(e, t)| (t.index, e))
        .collect();
    strip_tabs.sort_unstable_by_key(|(i, _)| *i);
    let Some(mut pos) = strip_tabs.iter().position(|(_, e)| *e == current) else {
        return;
    };
    let last = strip_tabs.len().saturating_sub(1);
    for key in pressed {
        pos = match key {
            KeyCode::ArrowLeft => pos.saturating_sub(1),
            KeyCode::ArrowRight => (pos + 1).min(last),
            KeyCode::Home => 0,
            KeyCode::End => last,
            _ => pos,
        };
    }
    let target = strip_tabs[pos].1;
    if target != current {
        focus.set(target);
        focus_visible.0 = true;
        commands.trigger(Activate { entity: target });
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

type TabButtonMut<'a> = (
    Ref<'a, TabButton>,
    Ref<'a, Hovered>,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut Node,
    &'a mut BoxShadow,
    &'a mut bevy::a11y::AccessibilityNode,
);

#[allow(clippy::type_complexity)]
/// Roving tab stop: only the active tab takes Tab focus, and the arrow keys move among the rest.
/// A strip with no active tab gives its first tab the stop, so the strip stays reachable.
fn sync_tab_stops(
    mut commands: Commands,
    strips: Query<&UiTabStripState>,
    buttons: Query<(Entity, &TabButton, Has<TabIndex>)>,
) {
    // A strip's stop is its active tab if that tab exists, otherwise its first tab, so a stale
    // `active` id (a tab that was removed) never leaves the strip without a Tab stop.
    let mut ids: std::collections::HashMap<Entity, Vec<(usize, u64)>> =
        std::collections::HashMap::new();
    for (_, btn, _) in &buttons {
        ids.entry(btn.strip).or_default().push((btn.index, btn.id));
    }
    for (entity, btn, has_stop) in &buttons {
        let Ok(strip) = strips.get(btn.strip) else {
            continue;
        };
        let tabs = ids.get(&btn.strip).map(Vec::as_slice).unwrap_or_default();
        let stop_id = match strip.active {
            Some(active) if tabs.iter().any(|(_, id)| *id == active) => Some(active),
            _ => tabs
                .iter()
                .min_by_key(|(index, _)| *index)
                .map(|(_, id)| *id),
        };
        let is_stop = stop_id == Some(btn.id);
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

fn sync_tabs(
    theme: Res<UiTheme>,
    strips: Query<Ref<UiTabStripState>>,
    mut buttons: Query<TabButtonMut<'_>, Without<TabUnderline>>,
    mut underlines: Query<(Ref<TabUnderline>, &mut Node, &mut BackgroundColor), Without<TabButton>>,
    mut labels: Query<(Ref<TabLabel>, &mut TextRole)>,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    let dark = t.scheme != Scheme::Light;

    for (btn, hovered, mut bg, mut border, mut node, mut shadow, mut ax) in &mut buttons {
        let strip_ref = strips.get(btn.strip).ok();
        let strip_changed = strip_ref.as_ref().is_some_and(|s| s.is_changed());
        if !theme_changed && !strip_changed && !hovered.is_changed() && !btn.is_changed() {
            continue;
        }
        let active = strip_ref.is_some_and(|s| s.active == Some(btn.id));
        if strip_changed || btn.is_changed() {
            ax.set_selected(active);
        }
        if t.gnome_flat {
            // GNOME AdwTabBar: rounded pill fill, no underline.
            let rad = BorderRadius::all(Val::Px(9.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            if node.border != UiRect::ZERO {
                node.border = UiRect::ZERO;
            }
            *border = BorderColor::all(Color::NONE);
            if !shadow.0.is_empty() {
                shadow.0.clear();
            }
            bg.0 = if active {
                rgb(fg_wash(t, t.app_bg, 0.11_f32))
            } else if hovered.get() {
                rgb(fg_wash(t, t.app_bg, 0.06_f32))
            } else {
                Color::NONE
            };
        } else if t.windows_fluent {
            // Windows 11 TabView: attached top-rounded card tab, no underline.
            let rad = BorderRadius::top(Val::Px(6.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            if !shadow.0.is_empty() {
                shadow.0.clear();
            }
            if active {
                bg.0 = rgb(t.card);
                let b = UiRect {
                    left: Val::Px(1.0_f32),
                    right: Val::Px(1.0_f32),
                    top: Val::Px(1.0_f32),
                    bottom: Val::Px(0.0_f32),
                };
                if node.border != b {
                    node.border = b;
                }
                *border = BorderColor::all(rgb(t.line));
            } else {
                if node.border != UiRect::ZERO {
                    node.border = UiRect::ZERO;
                }
                *border = BorderColor::all(Color::NONE);
                bg.0 = if hovered.get() {
                    rgb(t.hover)
                } else {
                    Color::NONE
                };
            }
        } else if t.kde_flat {
            // KDE Plasma 6 Breeze: top-rounded tab with 3 px accent underline.
            let rad = BorderRadius::top(Val::Px(5.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            if node.border != UiRect::ZERO {
                node.border = UiRect::ZERO;
            }
            *border = BorderColor::all(Color::NONE);
            if !shadow.0.is_empty() {
                shadow.0.clear();
            }
            bg.0 = if hovered.get() && !active {
                rgb(lerp_rgb(t.card, t.accent, 0.10_f32))
            } else {
                Color::NONE
            };
        } else {
            // macOS: raised rounded tab pill with crisp surface separation.
            let rad = BorderRadius::all(Val::Px(7.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            if active {
                bg.0 = rgb(if dark {
                    lerp_rgb(t.panel_top, [255, 255, 255], 0.11_f32)
                } else {
                    [255, 255, 255]
                });
                let b = UiRect::all(Val::Px(1.0_f32));
                if node.border != b {
                    node.border = b;
                }
                *border = BorderColor::all(rim_color(t));
                *shadow = BoxShadow(vec![ShadowStyle {
                    color: Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, if dark { 0.25 } else { 0.10 }),
                    x_offset: Val::Px(0.0_f32),
                    y_offset: Val::Px(1.0_f32),
                    spread_radius: Val::Px(0.0_f32),
                    blur_radius: Val::Px(3.0_f32),
                }]);
            } else {
                if node.border != UiRect::ZERO {
                    node.border = UiRect::ZERO;
                }
                *border = BorderColor::all(Color::NONE);
                if !shadow.0.is_empty() {
                    shadow.0.clear();
                }
                bg.0 = if hovered.get() {
                    rgb(t.hover)
                } else {
                    Color::NONE
                };
            }
        }
    }

    // Only KDE (and generic non-overlay themes) draw the bottom accent underline.
    let uses_underline = t.kde_flat || !(t.gnome_flat || t.windows_fluent || t.is_macos_family());
    let ul_h = Val::Px(if t.kde_flat { 3.0_f32 } else { 2.0_f32 });
    for (ul, mut unode, mut bg) in &mut underlines {
        let strip_ref = strips.get(ul.strip).ok();
        let strip_changed = strip_ref.as_ref().is_some_and(|s| s.is_changed());
        if !theme_changed && !strip_changed && !ul.is_changed() {
            continue;
        }
        let active = strip_ref.is_some_and(|s| s.active == Some(ul.id));
        if unode.height != ul_h {
            unode.height = ul_h;
        }
        bg.0 = if active && uses_underline {
            rgb(t.accent)
        } else {
            Color::NONE
        };
    }

    for (lbl, mut role) in &mut labels {
        let strip_ref = strips.get(lbl.strip).ok();
        let strip_changed = strip_ref.as_ref().is_some_and(|s| s.is_changed());
        if !theme_changed && !strip_changed && !lbl.is_changed() {
            continue;
        }
        let active = strip_ref.is_some_and(|s| s.active == Some(lbl.id));
        let want_color = if active {
            TokenColor::Text
        } else {
            TokenColor::TextDim
        };
        let want_font = if active {
            FontRole::Semibold
        } else {
            FontRole::Ui
        };
        if role.color != want_color {
            role.color = want_color;
        }
        if role.font != want_font {
            role.font = want_font;
        }
    }
}
