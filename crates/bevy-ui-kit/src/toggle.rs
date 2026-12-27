//! Native Bevy 0.18 toggles: OS-authentic Switch (with smooth animated thumb slide), Checkbox,
//! RadioGroup, and Segmented control ported from manta-ray's per-OS specifications.

use accesskit::Toggled;
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{
    BorderRadius, BoxShadow, Checked, InteractionDisabled, Pressed, ShadowStyle, UiGlobalTransform,
};
use bevy::ui_widgets::{
    Activate, Button as CoreButton, Checkbox as CoreCheckbox, RadioButton as CoreRadioButton,
    RadioGroup as CoreRadioGroup, ValueChange,
};
use bevy_ui_core::tokens::{Rgb, Scheme, Tokens, macos_motion as mac, macos_spacing};

use crate::a11y::{ax_button, ax_checkbox, ax_switch};
use crate::controls::{fg_wash, windows_control_edge};
use crate::focus::FocusRing;
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::motion::{
    ActiveTransitions, Ease, MotionTickSet, UiTransition, frame_secs, select_duration_ms,
    tick_transitions,
};
use crate::theme::{
    FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, UiWindowActive, lerp_rgb, rgb, rim_color,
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
pub struct UiCheckboxBox {
    pub is_radio: bool,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct UiCheckboxMark;

/// Per-OS switch geometry (`track_w, track_h, knob_px, inset_px`).
pub fn switch_metrics(t: &Tokens) -> (f32, f32, f32, f32) {
    if t.gnome_flat {
        (46.0_f32, 26.0_f32, 20.0_f32, 3.0_f32)
    } else if t.windows_fluent {
        (40.0_f32, 20.0_f32, 12.0_f32, 4.0_f32)
    } else if t.kde_flat {
        (38.0_f32, 20.0_f32, 14.0_f32, 3.0_f32)
    } else {
        // macOS glass / solid (38 x 22, 18 px knob, 2 px inset)
        (38.0_f32, 22.0_f32, 18.0_f32, 2.0_f32)
    }
}

/// macOS system green switch ON colours.
pub const MACOS_SWITCH_ON_DARK: Rgb = [0x30, 0xd1, 0x58];
pub const MACOS_SWITCH_ON_LIGHT: Rgb = [0x34, 0xc7, 0x59];

/// Native toggle switch (or checkbox) builder wrapping `bevy_ui_widgets::Checkbox`.
/// Emits [`ValueChange<bool>`] when clicked or toggled via Space/Enter/AccessKit.
#[derive(Clone, Debug)]
pub struct UiToggle {
    pub kind: ToggleKind,
    pub label: String,
    pub checked: bool,
    pub disabled: bool,
    pub show_label: bool,
}

impl UiToggle {
    pub fn switch(label: impl Into<String>, checked: bool) -> Self {
        Self {
            kind: ToggleKind::Switch,
            label: label.into(),
            checked,
            disabled: false,
            show_label: true,
        }
    }

    pub fn checkbox(label: impl Into<String>, checked: bool) -> Self {
        Self {
            kind: ToggleKind::Checkbox,
            label: label.into(),
            checked,
            disabled: false,
            show_label: true,
        }
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Hide the visible label text while keeping `label` as the AccessKit accessible name.
    pub fn hide_label(mut self) -> Self {
        self.show_label = false;
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let ax = match self.kind {
            ToggleKind::Switch => ax_switch(&self.label, self.checked),
            ToggleKind::Checkbox => ax_checkbox(&self.label, self.checked),
        };
        let initial_t = if self.checked { 1.0_f32 } else { 0.0_f32 };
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
            FocusRing::new().on_accent(self.checked),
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
        let show_label = self.show_label;
        cmd.with_children(|p| {
            match kind {
                ToggleKind::Switch => {
                    p.spawn((
                        UiSwitchTrack,
                        UiTransition::new(initial_t, mac::SWITCH_MS),
                        Node {
                            width: Val::Px(38.0_f32),
                            height: Val::Px(22.0_f32),
                            position_type: PositionType::Relative,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.0_f32)),
                            border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                            ..default()
                        },
                        BackgroundColor::default(),
                        BorderColor::default(),
                        children![(
                            UiSwitchThumb,
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(2.0_f32),
                                width: Val::Px(18.0_f32),
                                height: Val::Px(18.0_f32),
                                border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                                ..default()
                            },
                            BackgroundColor(Color::WHITE),
                            BoxShadow::default(),
                        )],
                    ));
                }
                ToggleKind::Checkbox => {
                    p.spawn((
                        UiCheckboxBox { is_radio: false },
                        Node {
                            width: Val::Px(18.0_f32),
                            height: Val::Px(18.0_f32),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.5_f32)),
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
            if show_label && !label.is_empty() {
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
                let is_sel = idx == selected;
                let mut ax = accesskit::Node::new(accesskit::Role::RadioButton);
                ax.set_label(opt.as_str());
                ax.set_toggled(if is_sel {
                    Toggled::True
                } else {
                    Toggled::False
                });
                ax.add_action(accesskit::Action::Click);
                ax.add_action(accesskit::Action::Focus);
                let mut item = p.spawn((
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
                    AccessibilityNode::from(ax),
                ));
                if is_sel {
                    item.insert(Checked);
                }
                item.with_children(|row| {
                    row.spawn((
                        UiCheckboxBox { is_radio: true },
                        Node {
                            width: Val::Px(18.0_f32),
                            height: Val::Px(18.0_f32),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.5_f32)),
                            border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                            ..default()
                        },
                        BackgroundColor::default(),
                        BorderColor::default(),
                        children![(
                            UiCheckboxMark,
                            Node {
                                width: Val::Px(6.0_f32),
                                height: Val::Px(6.0_f32),
                                border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                                ..default()
                            },
                            BackgroundColor(Color::WHITE),
                        )],
                    ));
                    row.spawn((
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

/// One segment in a [`UiSegmented`] control.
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

/// Component storing the active index of a [`UiSegmented`] control.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiSegmentedState {
    pub selected: usize,
    pub accent_active: bool,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct UiSegmentItem {
    pub group: Entity,
    pub index: usize,
}

/// OS-native segmented control emitting [`ValueChange<usize>`] on the group entity.
pub struct UiSegmented {
    pub label: String,
    pub segments: Vec<Segment>,
    pub selected: usize,
    pub full_width: bool,
    pub accent_active: bool,
}

impl UiSegmented {
    pub fn new(label: impl Into<String>, segments: Vec<Segment>, selected: usize) -> Self {
        let icon_only = segments.iter().all(|s| s.label.is_empty());
        Self {
            label: label.into(),
            segments,
            selected,
            full_width: false,
            accent_active: icon_only,
        }
    }

    pub fn text_options(
        label: impl Into<String>,
        labels: impl IntoIterator<Item = impl Into<String>>,
        selected: usize,
    ) -> Self {
        Self::new(
            label,
            labels.into_iter().map(Segment::text).collect(),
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
            UiSegmentedState {
                selected: self.selected,
                accent_active: self.accent_active,
            },
            crate::a11y::ax_node(accesskit::Role::RadioGroup, self.label),
        ));
        let group = cmd.id();
        let full = self.full_width;
        cmd.with_children(|p| {
            p.spawn((
                SegmentCapsule::default(),
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
                BackgroundColor::default(),
                BorderColor::default(),
                BoxShadow::default(),
                Visibility::Hidden,
                Pickable::IGNORE,
            ));
            for (index, seg) in self.segments.into_iter().enumerate() {
                p.spawn((
                    Node {
                        flex_grow: if full { 1.0_f32 } else { 0.0_f32 },
                        min_height: Val::Px(24.0_f32),
                        padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(3.0_f32)),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(5.0_f32),
                        border: UiRect::ZERO,
                        border_radius: BorderRadius::all(Val::Px(6.0_f32)),
                        ..default()
                    },
                    CoreButton,
                    UiSegmentItem { group, index },
                    ZIndex(1),
                    Hovered::default(),
                    TabIndex(0),
                    FocusRing::inset(),
                    ax_button(&seg.accessible_name),
                    BackgroundColor::default(),
                    BorderColor::default(),
                    BoxShadow::default(),
                ))
                .with_children(|cell| {
                    if let Some(ic) = seg.icon {
                        cell.spawn(icon_node(ic, EM_SMALL, TokenColor::Text));
                    }
                    if !seg.label.is_empty() {
                        cell.spawn((
                            Text::new(seg.label),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole {
                                color: TokenColor::Text,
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

#[derive(Component)]
struct SegmentCapsule {
    from: Vec4,
    to: Vec4,
    progress: UiTransition,
    selected: Option<usize>,
}

impl Default for SegmentCapsule {
    fn default() -> Self {
        Self {
            from: Vec4::ZERO,
            to: Vec4::ZERO,
            progress: UiTransition::new(1.0, mac::SEGMENT_MS).with_ease(Ease::MacOut),
            selected: None,
        }
    }
}

impl SegmentCapsule {
    fn advance(&mut self, selected: usize, rect: Vec4, duration: f32, dt: f32, snap: bool) -> Vec4 {
        if self.selected.is_some_and(|i| i != selected) {
            self.from = self.from.lerp(self.to, self.progress.value());
            self.progress = UiTransition::new(0.0, duration).with_ease(Ease::MacOut);
            self.progress.target = 1.0;
        } else if self.selected.is_none() {
            self.from = rect;
        }
        self.selected = Some(selected);
        self.to = rect;
        self.progress.step(dt, snap);
        self.from.lerp(self.to, self.progress.value())
    }
}

#[allow(clippy::type_complexity)]
fn tick_segment_capsules(
    time: Option<Res<Time<Real>>>,
    theme: Res<UiTheme>,
    mut active: ResMut<ActiveTransitions>,
    groups: Query<(
        &UiSegmentedState,
        &ComputedNode,
        &UiGlobalTransform,
        &Children,
    )>,
    items: Query<(&UiSegmentItem, &ComputedNode, &UiGlobalTransform)>,
    mut capsules: Query<(
        &ChildOf,
        &mut SegmentCapsule,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut BoxShadow,
        &mut Visibility,
    )>,
) {
    let t = theme.tokens();
    let dark = t.scheme != Scheme::Light;
    for (parent, mut capsule, mut node, mut bg, mut border, mut shadow, mut visible) in
        &mut capsules
    {
        let target = groups
            .get(parent.parent())
            .ok()
            .filter(|_| t.is_macos_family())
            .and_then(|(group, computed, global, children)| {
                let (_, item, item_global) = children
                    .iter()
                    .filter_map(|id| items.get(id).ok())
                    .find(|(item, _, _)| item.index == group.selected)?;
                if item.size.x <= 0.0 {
                    return None;
                }
                let center = global
                    .try_inverse()?
                    .transform_point2(item_global.translation);
                let top_left = (center + (computed.size - item.size) * 0.5)
                    * computed.inverse_scale_factor
                    - Vec2::ONE; // 1px track border
                let size = item.size * computed.inverse_scale_factor;
                Some((group, Vec4::new(top_left.x, top_left.y, size.x, size.y)))
            });
        let Some((group, target)) = target else {
            visible.set_if_neq(Visibility::Hidden);
            capsule.selected = None;
            continue;
        };
        let rect = capsule.advance(
            group.selected,
            target,
            theme.knobs.select_ms,
            frame_secs(time.as_deref()),
            theme.reduced_motion(),
        );
        active.0 |= capsule.progress.is_animating();
        if capsule.is_added() || *visible != Visibility::Inherited || theme.is_changed() {
            visible.set_if_neq(Visibility::Inherited);
        }
        let accent = group.accent_active;
        bg.set_if_neq(BackgroundColor(rgb(if accent {
            t.accent
        } else if dark {
            lerp_rgb(t.card, [255, 255, 255], 0.14)
        } else {
            [255, 255, 255]
        })));
        border.set_if_neq(BorderColor::all(if accent {
            Color::NONE
        } else {
            rim_color(t)
        }));
        if !accent && shadow.0.is_empty() || accent && !shadow.0.is_empty() || theme.is_changed() {
            *shadow = if accent {
                BoxShadow::default()
            } else {
                BoxShadow(vec![ShadowStyle {
                    color: Color::srgba(0.0, 0.0, 0.0, if dark { 0.28 } else { 0.12 }),
                    x_offset: Val::Px(0.0),
                    y_offset: Val::Px(1.0),
                    spread_radius: Val::Px(0.0),
                    blur_radius: Val::Px(3.0),
                }])
            };
        }
        let (left, top, width, height) = (
            Val::Px(rect.x),
            Val::Px(rect.y),
            Val::Px(rect.z),
            Val::Px(rect.w),
        );
        let edge = UiRect::all(Val::Px(if accent { 0.0 } else { 1.0 }));
        let radius = BorderRadius::all(Val::Px(if t.glass_material { 999.0 } else { 5.0 }));
        if (
            node.left,
            node.top,
            node.width,
            node.height,
            node.border,
            node.border_radius,
        ) != (left, top, width, height, edge, radius)
        {
            (
                node.left,
                node.top,
                node.width,
                node.height,
                node.border,
                node.border_radius,
            ) = (left, top, width, height, edge, radius);
        }
    }
}

/// Plugin maintaining switch, checkbox, radio, and segmented control visuals and interactions.
pub struct TogglePlugin;

impl Plugin for TogglePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_segment_activate)
            .add_systems(
                Update,
                tick_segment_capsules
                    .after(tick_transitions)
                    .in_set(MotionTickSet),
            )
            .add_systems(
                Update,
                arm_switch_transitions.before(crate::motion::MotionTickSet),
            )
            .add_systems(
                PostUpdate,
                (
                    sync_switch_styles,
                    sync_checkbox_styles,
                    sync_segmented_styles.before(crate::theme::ThemeSyncSet),
                    sync_toggle_a11y,
                )
                    .in_set(crate::UiStyleSet),
            );
    }
}

fn arm_switch_transitions(
    theme: Res<UiTheme>,
    parents: Query<Has<Checked>, With<CoreCheckbox>>,
    mut tracks: Query<(&ChildOf, &mut UiTransition), With<UiSwitchTrack>>,
) {
    let t = theme.tokens();
    let ease = if t.is_macos_family() {
        Ease::MacSwitch
    } else {
        Ease::for_tokens(t)
    };
    let dur = select_duration_ms(t);
    for (parent, mut tr) in &mut tracks {
        let Ok(checked) = parents.get(parent.parent()) else {
            continue;
        };
        let want = if checked { 1.0_f32 } else { 0.0_f32 };
        if (tr.target - want).abs() > 1e-6_f32 || tr.duration_ms != dur || tr.ease != ease {
            tr.target = want;
            tr.duration_ms = dur;
            tr.ease = ease;
        }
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

type SwitchTrackQuery<'a> = (
    &'a ChildOf,
    &'a Children,
    Ref<'a, UiTransition>,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut Node,
);

type SwitchThumbQuery<'a> = (&'a mut Node, &'a mut BackgroundColor, &'a mut BoxShadow);

type ToggleParentQuery<'a> = (
    Has<Checked>,
    Ref<'a, Hovered>,
    Has<Pressed>,
    Has<InteractionDisabled>,
);
type CheckboxOrRadioFilter = Or<(With<CoreCheckbox>, With<CoreRadioButton>)>;

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn sync_switch_styles(
    theme: Res<UiTheme>,
    added_pressed: Query<(), Added<Pressed>>,
    mut removed_pressed: RemovedComponents<Pressed>,
    added_disabled: Query<(), Added<InteractionDisabled>>,
    mut removed_checked: RemovedComponents<Checked>,
    mut removed_disabled: RemovedComponents<InteractionDisabled>,
    parents: Query<ToggleParentQuery<'_>, With<CoreCheckbox>>,
    mut tracks: Query<SwitchTrackQuery<'_>, (With<UiSwitchTrack>, Without<UiSwitchThumb>)>,
    mut thumbs: Query<SwitchThumbQuery<'_>, (With<UiSwitchThumb>, Without<UiSwitchTrack>)>,
) {
    let global_dirty = theme.is_changed()
        || !added_pressed.is_empty()
        || removed_pressed.read().next().is_some()
        || !added_disabled.is_empty()
        || removed_checked.read().next().is_some()
        || removed_disabled.read().next().is_some();
    let t = theme.tokens();
    let dark = t.scheme != Scheme::Light;
    let (tw, th, base_knob, inset) = switch_metrics(t);

    for (parent, children, tr, mut bg, mut border, mut node) in &mut tracks {
        let Ok((checked, hovered, pressed, disabled)) = parents.get(parent.parent()) else {
            continue;
        };
        if !global_dirty && !tr.is_changed() && !tr.is_animating() && !hovered.is_changed() {
            continue;
        }
        let progress = tr.value();

        if node.width != Val::Px(tw) {
            node.width = Val::Px(tw);
        }
        if node.height != Val::Px(th) {
            node.height = Val::Px(th);
        }

        let on_track = if t.is_macos_family() {
            if dark {
                MACOS_SWITCH_ON_DARK
            } else {
                MACOS_SWITCH_ON_LIGHT
            }
        } else {
            t.accent
        };

        let (fill, stroke, bordered) = if disabled {
            (
                rgb(lerp_rgb(t.input, t.app_bg, 0.35_f32)),
                if t.windows_fluent {
                    rgb(t.line)
                } else {
                    Color::NONE
                },
                t.windows_fluent,
            )
        } else if t.windows_fluent {
            if checked {
                let c = if hovered.get() {
                    lerp_rgb(t.panel_top, on_track, 0.90_f32)
                } else {
                    on_track
                };
                (rgb(c), Color::NONE, false)
            } else {
                let fill = if hovered.get() {
                    rgb(t.hover)
                } else {
                    Color::NONE
                };
                (fill, rgb(t.border), true)
            }
        } else if t.gnome_flat {
            let off = fg_wash(t, t.app_bg, if hovered.get() { 0.22_f32 } else { 0.16_f32 });
            let c = lerp_rgb(off, on_track, progress);
            (rgb(c), Color::NONE, false)
        } else if t.kde_flat {
            let off = t.border;
            let c = lerp_rgb(off, on_track, progress);
            (rgb(c), Color::NONE, false)
        } else {
            // macOS NSSwitch: subtle off-track rim and crisp green ON state.
            let off = if dark {
                lerp_rgb(t.panel_top, [0x78, 0x78, 0x80], 0.42_f32)
            } else {
                lerp_rgb(t.panel_top, [0x78, 0x78, 0x80], 0.34_f32)
            };
            let on = if hovered.get() {
                lerp_rgb(on_track, [255, 255, 255], 0.06_f32)
            } else {
                on_track
            };
            let rim = if progress < 0.5_f32 {
                if dark {
                    Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.10_f32)
                } else {
                    Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.10_f32)
                }
            } else {
                Color::NONE
            };
            (rgb(lerp_rgb(off, on, progress)), rim, progress < 0.5_f32)
        };

        bg.0 = fill;
        *border = BorderColor::all(stroke);
        let want_b = if bordered {
            UiRect::all(Val::Px(1.0_f32))
        } else {
            UiRect::ZERO
        };
        if node.border != want_b {
            node.border = want_b;
        }

        let knob_h = if t.windows_fluent && hovered.get() && !disabled {
            14.0_f32
        } else {
            base_knob
        };
        // Authentic AppKit NSSwitch press elongation: knob widens horizontally while held down.
        let knob_w = if t.is_macos_family() && pressed && !disabled {
            base_knob + 4.0_f32
        } else {
            knob_h
        };
        let eff_inset = if t.windows_fluent {
            (th - knob_h) * 0.5_f32 - if bordered { 1.0_f32 } else { 0.0_f32 }
        } else if bordered {
            (inset - 1.0_f32).max(1.0_f32)
        } else {
            inset
        };
        let border_loss = if bordered { 2.0_f32 } else { 0.0_f32 };
        let travel = (tw - border_loss - knob_w - 2.0_f32 * eff_inset).max(0.0_f32);
        let left_px = (eff_inset + travel * progress).max(1.0_f32);

        for child in children.iter() {
            if let Ok((mut kn, mut kbg, mut kshadow)) = thumbs.get_mut(child) {
                if kn.width != Val::Px(knob_w) {
                    kn.width = Val::Px(knob_w);
                }
                if kn.height != Val::Px(knob_h) {
                    kn.height = Val::Px(knob_h);
                }
                if kn.left != Val::Px(left_px) {
                    kn.left = Val::Px(left_px);
                }
                kbg.0 = if t.windows_fluent {
                    if checked {
                        rgb(t.on_accent)
                    } else {
                        rgb(t.text_dim)
                    }
                } else {
                    Color::WHITE
                };
                let want_shadow = if t.gnome_flat || t.is_macos_family() {
                    BoxShadow(vec![ShadowStyle {
                        color: Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.22_f32),
                        x_offset: Val::Px(0.0_f32),
                        y_offset: Val::Px(1.5_f32),
                        spread_radius: Val::Px(0.0_f32),
                        blur_radius: Val::Px(3.0_f32),
                    }])
                } else {
                    BoxShadow::default()
                };
                if *kshadow != want_shadow {
                    *kshadow = want_shadow;
                }
            }
        }
    }
}

type CheckboxBoxQuery<'a> = (
    &'a ChildOf,
    &'a Children,
    Ref<'a, UiCheckboxBox>,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut Node,
);

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn sync_checkbox_styles(
    theme: Res<UiTheme>,
    window_active: Option<Res<UiWindowActive>>,
    added_checked: Query<(), Added<Checked>>,
    mut removed_checked: RemovedComponents<Checked>,
    added_disabled: Query<(), Added<InteractionDisabled>>,
    mut removed_disabled: RemovedComponents<InteractionDisabled>,
    mut parents: Query<
        (ToggleParentQuery<'_>, &mut Node),
        (
            CheckboxOrRadioFilter,
            Without<UiCheckboxBox>,
            Without<UiCheckboxMark>,
        ),
    >,
    mut boxes: Query<CheckboxBoxQuery<'_>>,
    mut marks: Query<&mut Visibility, With<UiCheckboxMark>>,
) {
    let active_changed = window_active.as_ref().is_some_and(|w| w.is_changed());
    let is_active = window_active.as_ref().is_none_or(|w| w.0);
    let global_dirty = theme.is_changed()
        || active_changed
        || !added_checked.is_empty()
        || removed_checked.read().next().is_some()
        || !added_disabled.is_empty()
        || removed_disabled.read().next().is_some();
    let t = theme.tokens();
    let dark = t.scheme != Scheme::Light;
    let box_px = if t.is_macos_family() {
        macos_spacing::CHOICE_INDICATOR
    } else {
        20.0_f32
    };
    let box_r = if t.gnome_flat { 6.0_f32 } else { 4.0_f32 };

    for (parent, children, cb, mut bg, mut border, mut node) in &mut boxes {
        let Ok(((checked, hovered, _pressed, disabled), mut root)) =
            parents.get_mut(parent.parent())
        else {
            continue;
        };
        if !global_dirty && !cb.is_changed() && !hovered.is_changed() {
            continue;
        }
        let gap = Val::Px(if t.is_macos_family() {
            macos_spacing::TIGHT
        } else {
            8.0
        });
        if root.column_gap != gap {
            root.column_gap = gap;
        }
        if node.width != Val::Px(box_px) {
            node.width = Val::Px(box_px);
        }
        if node.height != Val::Px(box_px) {
            node.height = Val::Px(box_px);
        }
        let rad = BorderRadius::all(Val::Px(if cb.is_radio { 999.0_f32 } else { box_r }));
        if node.border_radius != rad {
            node.border_radius = rad;
        }
        let b = UiRect::all(Val::Px(if checked {
            0.0_f32
        } else if t.gnome_flat {
            1.5_f32
        } else {
            1.0_f32
        }));
        if node.border != b {
            node.border = b;
        }

        let checked_fill = if t.is_macos_family() && !is_active {
            rgb(if dark {
                [0x56, 0x56, 0x5c]
            } else {
                [0xb5, 0xb5, 0xbc]
            })
        } else {
            rgb(t.accent)
        };
        bg.0 = if disabled {
            rgb(lerp_rgb(t.input, t.app_bg, 0.3_f32))
        } else if checked {
            checked_fill
        } else if hovered.get() {
            rgb(t.hover)
        } else if t.gnome_flat {
            rgb(fg_wash(t, t.app_bg, 0.06_f32))
        } else if t.windows_fluent {
            Color::NONE
        } else if t.is_macos_family() {
            if dark {
                Color::srgb_u8(0x2c, 0x2c, 0x30)
            } else {
                Color::WHITE
            }
        } else {
            rgb(t.input)
        };
        *border = BorderColor::all(if checked {
            checked_fill
        } else if t.is_macos_family() {
            if dark {
                Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.18_f32)
            } else {
                Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.20_f32)
            }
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

type SegmentedGroupQuery<'a> = (
    Ref<'a, UiSegmentedState>,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut Node,
);

type SegmentItemQuery<'a> = (
    Ref<'a, UiSegmentItem>,
    Ref<'a, Hovered>,
    Has<Pressed>,
    &'a Children,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut Node,
    &'a mut BoxShadow,
    &'a mut AccessibilityNode,
);

#[allow(clippy::type_complexity)]
fn sync_segmented_styles(
    theme: Res<UiTheme>,
    added_pressed: Query<(), Added<Pressed>>,
    mut removed_pressed: RemovedComponents<Pressed>,
    mut groups: Query<SegmentedGroupQuery<'_>, Without<UiSegmentItem>>,
    capsules: Query<(&ChildOf, &Visibility), With<SegmentCapsule>>,
    mut items: Query<SegmentItemQuery<'_>, Without<UiSegmentedState>>,
    mut roles: Query<&mut TextRole>,
) {
    let theme_changed = theme.is_changed();
    let press_changed = !added_pressed.is_empty() || removed_pressed.read().next().is_some();
    let t = theme.tokens();
    let dark = t.scheme != Scheme::Light;

    for (st, mut bg, mut border, mut node) in &mut groups {
        if !theme_changed && !st.is_changed() {
            continue;
        }
        if t.gnome_flat {
            bg.0 = rgb(fg_wash(t, t.app_bg, 0.10_f32));
            *border = BorderColor::all(Color::NONE);
            if node.border != UiRect::ZERO {
                node.border = UiRect::ZERO;
            }
            let rad = BorderRadius::all(Val::Px(9.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
        } else if t.windows_fluent {
            let track = if dark {
                lerp_rgb(t.app_bg, [255, 255, 255], 0.04_f32)
            } else {
                lerp_rgb(t.panel_top, [0, 0, 0], 0.06_f32)
            };
            bg.0 = rgb(track);
            *border = BorderColor::all(rgb(windows_control_edge(t)));
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            let rad = BorderRadius::all(Val::Px(4.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
        } else if t.kde_flat {
            bg.0 = rgb(t.input);
            *border = BorderColor::all(rgb(t.line));
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            let rad = BorderRadius::all(Val::Px(5.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
        } else {
            // macOS NSSegmentedControl track: rounded-7px for solid AppKit, capsule for Liquid Glass.
            let track = if dark {
                lerp_rgb(t.panel_top, [255, 255, 255], 0.08_f32)
            } else {
                lerp_rgb(t.panel_top, [0, 0, 0], 0.065_f32)
            };
            bg.0 = rgb(track);
            *border = BorderColor::all(if dark {
                Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.06_f32)
            } else {
                Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.06_f32)
            });
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            let rad =
                BorderRadius::all(Val::Px(if t.glass_material { 999.0_f32 } else { 7.0_f32 }));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
        }
    }

    let seg_r = if t.is_macos_family() {
        if t.glass_material { 999.0_f32 } else { 5.0_f32 }
    } else if t.gnome_flat {
        6.0_f32
    } else if t.windows_fluent {
        3.0_f32
    } else {
        4.0_f32
    };
    let seg_rad = BorderRadius::all(Val::Px(seg_r));

    let has_capsule: bevy::ecs::entity::EntityHashSet = capsules
        .iter()
        .filter_map(|(parent, visible)| (*visible != Visibility::Hidden).then_some(parent.parent()))
        .collect();
    for (item, hovered, pressed, children, mut bg, mut border, mut node, mut shadow, mut ax) in
        &mut items
    {
        let Ok((group, ..)) = groups.get(item.group) else {
            continue;
        };
        let group_changed = group.is_changed();
        if !t.is_macos_family()
            && !theme_changed
            && !group_changed
            && !item.is_changed()
            && !hovered.is_changed()
            && !press_changed
        {
            continue;
        }
        let active = group.selected == item.index;
        if group_changed || item.is_changed() {
            ax.set_toggled(if active {
                Toggled::True
            } else {
                Toggled::False
            });
        }
        if node.border_radius != seg_rad {
            node.border_radius = seg_rad;
        }

        let use_accent = active && group.accent_active && t.is_macos_family();
        if active && !has_capsule.contains(&item.group) {
            if use_accent {
                bg.0 = rgb(t.accent);
                *border = BorderColor::all(Color::NONE);
                if node.border != UiRect::ZERO {
                    node.border = UiRect::ZERO;
                }
                if !shadow.0.is_empty() {
                    shadow.0.clear();
                }
            } else if t.gnome_flat {
                bg.0 = rgb(if dark {
                    fg_wash(t, t.app_bg, 0.22_f32)
                } else {
                    [255, 255, 255]
                });
                *border = BorderColor::all(Color::NONE);
                if node.border != UiRect::ZERO {
                    node.border = UiRect::ZERO;
                }
                if !shadow.0.is_empty() {
                    shadow.0.clear();
                }
            } else if t.windows_fluent {
                bg.0 = rgb(if dark {
                    lerp_rgb(t.card, [255, 255, 255], 0.09_f32)
                } else {
                    [255, 255, 255]
                });
                *border = BorderColor::all(rgb(windows_control_edge(t)));
                let b = UiRect::all(Val::Px(1.0_f32));
                if node.border != b {
                    node.border = b;
                }
                if !shadow.0.is_empty() {
                    shadow.0.clear();
                }
            } else if t.kde_flat {
                bg.0 = rgb(lerp_rgb(t.card, t.accent, 0.24_f32));
                *border = BorderColor::all(rgb(t.accent));
                let b = UiRect::all(Val::Px(1.0_f32));
                if node.border != b {
                    node.border = b;
                }
                if !shadow.0.is_empty() {
                    shadow.0.clear();
                }
            } else {
                // macOS raised pill segment
                bg.0 = rgb(if dark {
                    lerp_rgb(t.card, [255, 255, 255], 0.14_f32)
                } else {
                    [255, 255, 255]
                });
                *border = BorderColor::all(rim_color(t));
                let b = UiRect::all(Val::Px(1.0_f32));
                if node.border != b {
                    node.border = b;
                }
                let want_shadow = BoxShadow(vec![ShadowStyle {
                    color: Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, if dark { 0.28 } else { 0.12 }),
                    x_offset: Val::Px(0.0_f32),
                    y_offset: Val::Px(1.0_f32),
                    spread_radius: Val::Px(0.0_f32),
                    blur_radius: Val::Px(3.0_f32),
                }]);
                if *shadow != want_shadow {
                    *shadow = want_shadow;
                }
            }
        } else {
            if node.border != UiRect::ZERO {
                node.border = UiRect::ZERO;
            }
            *border = BorderColor::all(Color::NONE);
            if !shadow.0.is_empty() {
                shadow.0.clear();
            }
            bg.0 = if pressed {
                rgb(lerp_rgb(t.input, t.text, 0.12_f32))
            } else if hovered.get() {
                rgb(t.hover)
            } else {
                Color::NONE
            };
        }

        let fg = if use_accent {
            TokenColor::OnAccent
        } else if active {
            TokenColor::Text
        } else {
            TokenColor::TextDim
        };
        for child in children.iter() {
            if let Ok(mut role) = roles.get_mut(child)
                && role.color != fg
            {
                role.color = fg;
            }
        }
    }
}

fn sync_toggle_a11y(
    added_checked: Query<(), Added<Checked>>,
    mut removed_checked: RemovedComponents<Checked>,
    mut q: Query<(&mut AccessibilityNode, Has<Checked>), CheckboxOrRadioFilter>,
) {
    if added_checked.is_empty() && removed_checked.read().next().is_none() {
        return;
    }
    for (mut ax, checked) in &mut q {
        let want = if checked {
            Toggled::True
        } else {
            Toggled::False
        };
        if ax.toggled() != Some(want) {
            ax.set_toggled(want);
        }
    }
}

#[cfg(test)]
mod motion_tests {
    use super::*;

    #[test]
    fn segmented_capsule_retargets_its_current_rectangle_and_snaps_with_reduced_motion() {
        let (a, b, c) = (
            Vec4::new(0., 0., 30., 22.),
            Vec4::new(30., 0., 60., 22.),
            Vec4::new(90., 0., 40., 22.),
        );
        let mut capsule = SegmentCapsule::default();
        assert_eq!(mac::SEGMENT_MS, 160.0);
        assert_eq!(capsule.advance(0, a, mac::SEGMENT_MS, 0.0, false), a);
        let halfway = capsule.advance(1, b, mac::SEGMENT_MS, 0.080, false);
        assert!((0.5..1.0).contains(&(halfway.x / b.x)));
        assert_eq!(capsule.advance(2, c, mac::SEGMENT_MS, 0.0, false), halfway);
        assert_eq!(capsule.advance(2, c, mac::SEGMENT_MS, 0.160, false), c);
        assert_eq!(capsule.advance(0, a, mac::SEGMENT_MS, 0.0, true), a);
    }
}
