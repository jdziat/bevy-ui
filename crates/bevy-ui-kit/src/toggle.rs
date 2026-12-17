//! Native Bevy 0.18 toggles: Switch, Checkbox, RadioGroup, and Segmented control.

use accesskit::Toggled;
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, Checked, InteractionDisabled, Pressed};
use bevy::ui_widgets::{
    Activate, Button as CoreButton, Checkbox as CoreCheckbox, RadioButton as CoreRadioButton,
    RadioGroup as CoreRadioGroup, ValueChange,
};

use crate::a11y::{ax_button, ax_checkbox, ax_switch};
use crate::focus::FocusRing;
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{
    FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, lerp_rgb, rgb, rim_color,
};

/// Visual style of a boolean toggle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToggleKind {
    #[default]
    Switch,
    Checkbox,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct UiSwitchTrack;

#[derive(Component, Clone, Copy, Debug)]
pub struct UiSwitchThumb;

#[derive(Component, Clone, Copy, Debug)]
pub struct UiCheckboxBox;

#[derive(Component, Clone, Copy, Debug)]
pub struct UiCheckboxMark;

/// Native toggle switch (or checkbox) builder wrapping `bevy_ui_widgets::Checkbox`.
/// Emits [`ValueChange<bool>`] when clicked or toggled via Space/Enter/AccessKit.
#[derive(Clone, Debug)]
pub struct UiToggle {
    pub kind: ToggleKind,
    pub label: String,
    pub checked: bool,
    pub disabled: bool,
}

impl UiToggle {
    pub fn switch(label: impl Into<String>, checked: bool) -> Self {
        Self {
            kind: ToggleKind::Switch,
            label: label.into(),
            checked,
            disabled: false,
        }
    }

    pub fn checkbox(label: impl Into<String>, checked: bool) -> Self {
        Self {
            kind: ToggleKind::Checkbox,
            label: label.into(),
            checked,
            disabled: false,
        }
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let ax = match self.kind {
            ToggleKind::Switch => ax_switch(&self.label, self.checked),
            ToggleKind::Checkbox => ax_checkbox(&self.label, self.checked),
        };
        let mut cmd = parent.spawn((
            Node {
                min_height: Val::Px(26.0_f32),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0_f32),
                ..default()
            },
            CoreCheckbox,
            Hovered::default(),
            TabIndex(0),
            FocusRing::new(),
            ax,
        ));
        if self.checked {
            cmd.insert(Checked);
        }
        if self.disabled {
            cmd.insert(InteractionDisabled);
        }
        let kind = self.kind;
        let label = self.label;
        cmd.with_children(|p| {
            match kind {
                ToggleKind::Switch => {
                    p.spawn((
                        UiSwitchTrack,
                        Node {
                            width: Val::Px(38.0_f32),
                            height: Val::Px(22.0_f32),
                            padding: UiRect::all(Val::Px(2.0_f32)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::FlexStart,
                            border: UiRect::all(Val::Px(1.0_f32)),
                            border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                            ..default()
                        },
                        BackgroundColor::default(),
                        BorderColor::default(),
                        children![(
                            UiSwitchThumb,
                            Node {
                                width: Val::Px(16.0_f32),
                                height: Val::Px(16.0_f32),
                                border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                                ..default()
                            },
                            BackgroundColor(Color::WHITE),
                        )],
                    ));
                }
                ToggleKind::Checkbox => {
                    p.spawn((
                        UiCheckboxBox,
                        Node {
                            width: Val::Px(18.0_f32),
                            height: Val::Px(18.0_f32),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.0_f32)),
                            border_radius: BorderRadius::all(Val::Px(4.0_f32)),
                            ..default()
                        },
                        BackgroundColor::default(),
                        BorderColor::default(),
                        children![(
                            UiCheckboxMark,
                            icon_node(Icon::Check, EM_SMALL, TokenColor::OnAccent)
                        )],
                    ));
                }
            }
            if !label.is_empty() {
                p.spawn((
                    Text::new(label),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::body(),
                ));
            }
        });
        cmd.id()
    }
}

/// Marker on a radio option holding its index.
#[derive(Component, Clone, Copy, Debug)]
pub struct RadioOptionIndex(pub usize);

/// Native radio group built on `bevy_ui_widgets::RadioGroup` + `RadioButton`.
pub struct UiRadioGroup {
    pub label: String,
    pub options: Vec<String>,
    pub selected: usize,
}

impl UiRadioGroup {
    pub fn new(
        label: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
        selected: usize,
    ) -> Self {
        Self {
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected,
        }
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let mut cmd = parent.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0_f32),
                ..default()
            },
            CoreRadioGroup,
            crate::a11y::ax_node(accesskit::Role::RadioGroup, self.label),
        ));
        let selected = self.selected;
        cmd.with_children(|p| {
            for (idx, opt) in self.options.into_iter().enumerate() {
                let mut row = p.spawn((
                    Node {
                        min_height: Val::Px(26.0_f32),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(8.0_f32),
                        ..default()
                    },
                    CoreRadioButton,
                    RadioOptionIndex(idx),
                    Hovered::default(),
                    TabIndex(0),
                    FocusRing::new(),
                    crate::a11y::ax_node(accesskit::Role::RadioButton, &opt),
                ));
                if idx == selected {
                    row.insert(Checked);
                }
                row.with_children(|r| {
                    r.spawn((
                        UiCheckboxBox,
                        Node {
                            width: Val::Px(18.0_f32),
                            height: Val::Px(18.0_f32),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.0_f32)),
                            border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                            ..default()
                        },
                        BackgroundColor::default(),
                        BorderColor::default(),
                        children![(
                            UiCheckboxMark,
                            Node {
                                width: Val::Px(8.0_f32),
                                height: Val::Px(8.0_f32),
                                border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                                ..default()
                            },
                            BackgroundColor(Color::WHITE),
                        )],
                    ));
                    r.spawn((
                        Text::new(opt),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::body(),
                    ));
                });
            }
        });
        cmd.id()
    }
}

/// Marker on a [`UiSegmented`] container tracking the active segment index.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiSegmentedState {
    pub selected: usize,
}

/// Marker on each segment button inside a [`UiSegmented`] control.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiSegmentItem {
    pub group: Entity,
    pub index: usize,
}

/// One segment of a [`UiSegmented`] control (text, icon, or both).
#[derive(Clone, Debug)]
pub struct Segment {
    pub label: String,
    pub icon: Option<Icon>,
    pub accessible_name: String,
}

impl Segment {
    pub fn text(label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            accessible_name: label.clone(),
            label,
            icon: None,
        }
    }

    pub fn icon(icon: Icon, accessible_name: impl Into<String>) -> Self {
        Self {
            label: String::new(),
            icon: Some(icon),
            accessible_name: accessible_name.into(),
        }
    }
}

/// Segmented control / view switcher emitting [`ValueChange<usize>`] on the group entity.
pub struct UiSegmented {
    pub label: String,
    pub segments: Vec<Segment>,
    pub selected: usize,
    pub full_width: bool,
}

impl UiSegmented {
    pub fn new(label: impl Into<String>, segments: Vec<Segment>, selected: usize) -> Self {
        Self {
            label: label.into(),
            segments,
            selected,
            full_width: false,
        }
    }

    pub fn text_options(
        label: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
        selected: usize,
    ) -> Self {
        Self::new(
            label,
            options.into_iter().map(Segment::text).collect(),
            selected,
        )
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let mut cmd = parent.spawn((
            Node {
                width: if self.full_width {
                    Val::Percent(100.0_f32)
                } else {
                    Val::Auto
                },
                min_height: Val::Px(30.0_f32),
                padding: UiRect::all(Val::Px(3.0_f32)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(2.0_f32),
                border: UiRect::all(Val::Px(1.0_f32)),
                border_radius: BorderRadius::all(Val::Px(8.0_f32)),
                ..default()
            },
            BackgroundColor::default(),
            BorderColor::default(),
            crate::theme::BgRole(TokenColor::Input),
            crate::theme::BorderRole(TokenColor::Line),
            UiSegmentedState {
                selected: self.selected,
            },
            crate::a11y::ax_node(accesskit::Role::RadioGroup, self.label),
        ));
        let group = cmd.id();
        let selected = self.selected;
        let full_width = self.full_width;
        cmd.with_children(|p| {
            for (index, seg) in self.segments.into_iter().enumerate() {
                let mut item = p.spawn((
                    Node {
                        flex_grow: if full_width { 1.0_f32 } else { 0.0_f32 },
                        min_height: Val::Px(24.0_f32),
                        min_width: Val::Px(28.0_f32),
                        padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(2.0_f32)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(5.0_f32),
                        border_radius: BorderRadius::all(Val::Px(6.0_f32)),
                        ..default()
                    },
                    CoreButton,
                    UiSegmentItem { group, index },
                    Hovered::default(),
                    TabIndex(0),
                    FocusRing::inset(),
                    ax_button(&seg.accessible_name),
                    BackgroundColor::default(),
                ));
                if index == selected {
                    item.insert(Checked);
                }
                item.with_children(|s| {
                    let color = if index == selected {
                        TokenColor::OnAccent
                    } else {
                        TokenColor::Text
                    };
                    if let Some(ic) = seg.icon {
                        s.spawn(icon_node(ic, EM_SMALL, color));
                    }
                    if !seg.label.is_empty() {
                        s.spawn((
                            Text::new(seg.label),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole {
                                color,
                                size: TextSizeRole::Caption,
                                font: FontRole::Semibold,
                            },
                        ));
                    }
                });
            }
        });
        group
    }
}

/// Plugin maintaining switch, checkbox, radio, and segmented visual styles & selection transitions.
pub struct TogglePlugin;

impl Plugin for TogglePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_segment_activate).add_systems(
            PostUpdate,
            (
                sync_switch_styles,
                sync_checkbox_styles,
                sync_segmented_styles,
                sync_toggle_a11y,
            ),
        );
    }
}

fn on_segment_activate(
    activate: On<Activate>,
    items: Query<&UiSegmentItem>,
    mut groups: Query<&mut UiSegmentedState>,
    mut commands: Commands,
) {
    let Ok(item) = items.get(activate.entity) else {
        return;
    };
    if let Ok(mut state) = groups.get_mut(item.group) {
        state.selected = item.index;
        commands.trigger(ValueChange {
            source: item.group,
            value: item.index,
        });
    }
}

#[allow(clippy::type_complexity)]
fn sync_switch_styles(
    theme: Res<UiTheme>,
    parents: Query<(Has<Checked>, &Hovered, Has<InteractionDisabled>), With<CoreCheckbox>>,
    mut tracks: Query<
        (&ChildOf, &mut BackgroundColor, &mut BorderColor, &mut Node),
        With<UiSwitchTrack>,
    >,
) {
    let t = theme.tokens();
    for (parent, mut bg, mut border, mut node) in &mut tracks {
        let Ok((checked, hovered, disabled)) = parents.get(parent.parent()) else {
            continue;
        };
        let fill = if disabled {
            lerp_rgb(t.input, t.app_bg, 0.3_f32)
        } else if checked {
            if hovered.get() {
                lerp_rgb(t.accent, [255, 255, 255], 0.10_f32)
            } else {
                t.accent
            }
        } else if hovered.get() {
            lerp_rgb(t.input, t.text, 0.10_f32)
        } else {
            t.input
        };
        bg.0 = rgb(fill);
        *border = BorderColor::all(if checked {
            rgb(t.accent)
        } else {
            rgb(t.border)
        });
        node.justify_content = if checked {
            JustifyContent::FlexEnd
        } else {
            JustifyContent::FlexStart
        };
    }
}

#[allow(clippy::type_complexity)]
fn sync_checkbox_styles(
    theme: Res<UiTheme>,
    parents: Query<
        (Has<Checked>, &Hovered, Has<InteractionDisabled>),
        Or<(With<CoreCheckbox>, With<CoreRadioButton>)>,
    >,
    mut boxes: Query<
        (&ChildOf, &Children, &mut BackgroundColor, &mut BorderColor),
        With<UiCheckboxBox>,
    >,
    mut marks: Query<&mut Visibility, With<UiCheckboxMark>>,
) {
    let t = theme.tokens();
    for (parent, children, mut bg, mut border) in &mut boxes {
        let Ok((checked, hovered, disabled)) = parents.get(parent.parent()) else {
            continue;
        };
        bg.0 = if disabled {
            rgb(lerp_rgb(t.input, t.app_bg, 0.3_f32))
        } else if checked {
            rgb(t.accent)
        } else if hovered.get() {
            rgb(t.hover)
        } else {
            rgb(t.input)
        };
        *border = BorderColor::all(if checked {
            rgb(t.accent)
        } else {
            rgb(t.border)
        });
        for child in children.iter() {
            if let Ok(mut vis) = marks.get_mut(child) {
                *vis = if checked {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn sync_segmented_styles(
    theme: Res<UiTheme>,
    groups: Query<&UiSegmentedState>,
    mut items: Query<(
        &UiSegmentItem,
        &Hovered,
        Has<Pressed>,
        &Children,
        &mut BackgroundColor,
        &mut Node,
    )>,
    mut roles: Query<&mut TextRole>,
) {
    let t = theme.tokens();
    for (item, hovered, pressed, children, mut bg, mut node) in &mut items {
        let Ok(group) = groups.get(item.group) else {
            continue;
        };
        let active = group.selected == item.index;
        node.border_radius = BorderRadius::all(Val::Px(if t.is_macos_family() {
            999.0_f32
        } else {
            t.r_control.min(6.0_f32)
        }));
        bg.0 = if active {
            if t.is_macos_family() {
                rgb(t.accent)
            } else {
                rgb(t.segment)
            }
        } else if pressed {
            rgb(lerp_rgb(t.input, t.text, 0.12_f32))
        } else if hovered.get() {
            rgb(t.hover)
        } else {
            Color::NONE
        };
        let fg = if active && t.is_macos_family() {
            TokenColor::OnAccent
        } else {
            TokenColor::Text
        };
        for child in children.iter() {
            if let Ok(mut role) = roles.get_mut(child) {
                role.color = fg;
            }
        }
    }
    let _ = rim_color;
}

fn sync_toggle_a11y(mut q: Query<(&mut AccessibilityNode, Has<Checked>), With<CoreCheckbox>>) {
    for (mut ax, checked) in &mut q {
        ax.set_toggled(if checked {
            Toggled::True
        } else {
            Toggled::False
        });
    }
}
