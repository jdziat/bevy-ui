//! Accessible two-tone OS-native focus rings and modal focus trapping for native Bevy 0.18 UI.
//!
//! Ported from manta-ray's G13 two-tone ring decision (`docs/design/bevy/controls.md`):
//! - **Windows 11 Fluent**: 2 px outer ring (`#ffffff` dark / `#000000` light) + 1 px inner opposite halo.
//! - **GNOME 48 & KDE Plasma 6**: 2 px accent ring (using KDE ink `#0b72b0` in light mode) + 1 px
//!   `twotone_ink(ring, fill)` contrast separator so focus rings ALWAYS clear WCAG 1.4.11 (3:1),
//!   even on accent-filled Primary buttons, Danger buttons, and checked switches/checkboxes.
//! - **macOS**: 3 px translucent accent ring (`focus_ring_alpha`) hugging the control edge.

use bevy::ecs::entity::Entities;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex, TabNavigationPlugin};
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::ui::{BoxShadow, GlobalZIndex, Outline, ShadowStyle};
use bevy_ui_core::tokens::{Rgb, Scheme, Tokens};

use crate::theme::{UiTheme, contrast_ratio, rgb};

/// Choose white or black for the 1 px inner separator line of a two-tone focus ring: whichever
/// achieves higher minimum contrast against BOTH `ring` and `fill`.
pub fn twotone_ink(ring: Rgb, fill: Rgb) -> Rgb {
    let score = |ink: Rgb| contrast_ratio(ink, ring).min(contrast_ratio(ink, fill));
    if score([0, 0, 0]) >= score([255, 255, 255]) {
        [0, 0, 0]
    } else {
        [255, 255, 255]
    }
}

/// Resolve the OS-native outer focus ring colour and optional 1 px inner contrast separator colour.
pub fn resolve_ring_colors(t: &Tokens, control_fill: Rgb) -> (Color, Option<Color>, f32) {
    let dark = t.scheme != Scheme::Light;
    if t.windows_fluent {
        let outer = if dark { [255, 255, 255] } else { [0, 0, 0] };
        let inner = if dark { [0, 0, 0] } else { [255, 255, 255] };
        return (rgb(outer), Some(rgb(inner)), 2.0_f32);
    }
    if t.kde_flat {
        let outer = if dark {
            t.accent
        } else {
            // Breeze light accent #3daee9 is 2.4:1 on white; use solved Breeze link ink #0b72b0 (4.5:1).
            [0x0b, 0x72, 0xb0]
        };
        let inner = twotone_ink(outer, control_fill);
        return (rgb(outer), Some(rgb(inner)), 2.0_f32);
    }
    if t.gnome_flat {
        let outer = t.accent;
        let inner = twotone_ink(outer, control_fill);
        return (rgb(outer), Some(rgb(inner)), 2.0_f32);
    }
    if t.is_macos_family() {
        let c = t.accent;
        return (Color::srgba_u8(c[0], c[1], c[2], 192), None, 3.0_f32);
    }
    let outer = t.accent;
    let inner = twotone_ink(outer, control_fill);
    (rgb(outer), Some(rgb(inner)), 2.0_f32)
}

/// Marker component: draws an OS-native accessible focus ring when this entity has visible keyboard focus
/// (or when `forced` is true for state-board previews).
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct FocusRing {
    pub offset: f32,
    pub forced: bool,
    pub on_accent_fill: bool,
}

impl FocusRing {
    pub const fn new() -> Self {
        Self {
            offset: 2.0_f32,
            forced: false,
            on_accent_fill: false,
        }
    }

    pub const fn inset() -> Self {
        Self {
            offset: -2.0_f32,
            forced: false,
            on_accent_fill: false,
        }
    }

    pub const fn forced(mut self, on: bool) -> Self {
        self.forced = on;
        self
    }

    pub const fn on_accent(mut self, on: bool) -> Self {
        self.on_accent_fill = on;
        self
    }
}

/// Event emitted when `Escape` is pressed while a [`FocusTrap`] is active.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct FocusTrapEscape {
    pub entity: Entity,
}

/// Modal focus trap (dialogs, sheets, command palette, popovers): keeps focus inside its subtree and
/// restores the previously focused entity when despawned.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct FocusTrap {
    pub restore_to: Option<Entity>,
    pub close_on_escape: bool,
}

impl FocusTrap {
    pub fn modal(previous_focus: Option<Entity>) -> Self {
        Self {
            restore_to: previous_focus,
            close_on_escape: true,
        }
    }
}

/// Set to `true` when an active search text field consumes `Escape` to clear its query, so
/// [`FocusPlugin`] does not dismiss the enclosing modal trap on the same keystroke.
#[derive(Resource, Default, Debug)]
pub struct EscapeConsumedThisFrame(pub bool);

/// System set in [`Update`] where [`FocusPlugin`] dispatches topmost-z `Escape` events.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FocusTrapSet;

/// Plugin managing visible two-tone focus rings and modal focus traps.
pub struct FocusPlugin;

/// Marks the control that takes focus when its modal overlay opens, when it is enabled. Without it an
/// overlay focuses its first enabled control.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct InitialFocus;

/// When a modal overlay (dialog, menu) opens, move keyboard focus to its first focusable control.
/// A modal Tab group is skipped by Tab when focus sits outside it, so without this Tab cannot reach
/// the overlay at all.
fn focus_new_modal_overlay(
    mut added: Query<(Entity, &mut FocusTrap), Added<FocusTrap>>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    focusable: Query<(), With<TabIndex>>,
    disabled: Query<(), With<bevy::ui::InteractionDisabled>>,
    preferred: Query<(), With<InitialFocus>>,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
) {
    for (overlay, mut trap) in &mut added {
        // Remember the focus the overlay opened from, so closing it puts focus back there.
        if trap.restore_to.is_none() {
            trap.restore_to = focus.0;
        }
        // An overlay that already placed focus on one of its own controls (a search field, say) keeps it.
        if let Some(current) = focus.0
            && is_within(current, overlay, &parents)
        {
            continue;
        }
        let Some(first) = preferred_descendant(overlay, &children, &preferred, &disabled)
            .or_else(|| first_focusable_descendant(overlay, &children, &focusable, &disabled))
        else {
            continue;
        };
        focus.set(first);
        focus_visible.0 = true;
    }
}

fn is_within(mut entity: Entity, root: Entity, parents: &Query<&ChildOf>) -> bool {
    loop {
        if entity == root {
            return true;
        }
        match parents.get(entity) {
            Ok(parent) => entity = parent.parent(),
            Err(_) => return false,
        }
    }
}

/// The first enabled `InitialFocus` control under `root`, if any.
fn preferred_descendant(
    root: Entity,
    children: &Query<&Children>,
    preferred: &Query<(), With<InitialFocus>>,
    disabled: &Query<(), With<bevy::ui::InteractionDisabled>>,
) -> Option<Entity> {
    let mut stack: Vec<Entity> = children
        .get(root)
        .map(|c| c.iter().rev().collect())
        .unwrap_or_default();
    while let Some(e) = stack.pop() {
        if preferred.contains(e) && !disabled.contains(e) {
            return Some(e);
        }
        if let Ok(kids) = children.get(e) {
            stack.extend(kids.iter().rev());
        }
    }
    None
}

fn first_focusable_descendant(
    root: Entity,
    children: &Query<&Children>,
    focusable: &Query<(), With<TabIndex>>,
    disabled: &Query<(), With<bevy::ui::InteractionDisabled>>,
) -> Option<Entity> {
    let mut stack: Vec<Entity> = children
        .get(root)
        .map(|c| c.iter().rev().collect())
        .unwrap_or_default();
    while let Some(e) = stack.pop() {
        // A disabled control can never act, so opening an overlay never lands focus on one.
        if focusable.contains(e) && !disabled.contains(e) {
            return Some(e);
        }
        if let Ok(kids) = children.get(e) {
            stack.extend(kids.iter().rev());
        }
    }
    None
}

/// Group new UI roots, including roots mounted under non-UI scene entities.
/// An ancestor UI root or explicit tab group already owns traversal through that subtree.
fn group_top_level_ui_roots(
    mut commands: Commands,
    roots: Query<Entity, (Added<Node>, Without<TabGroup>)>,
    parents: Query<&ChildOf>,
    scopes: Query<(), Or<(With<Node>, With<TabGroup>)>>,
) {
    for root in &roots {
        if !parents
            .iter_ancestors(root)
            .any(|ancestor| scopes.contains(ancestor))
        {
            commands.entity(root).insert(TabGroup::new(0));
        }
    }
}

impl Plugin for FocusPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<TabNavigationPlugin>() {
            app.add_plugins(TabNavigationPlugin);
        }
        app.init_resource::<EscapeConsumedThisFrame>()
            .add_message::<KeyboardInput>()
            .add_observer(restore_focus_on_trap_remove)
            .add_observer(keep_focus_inside_modal_on_click)
            .add_systems(PreUpdate, group_top_level_ui_roots)
            .add_systems(PostUpdate, focus_new_modal_overlay)
            .add_systems(
                Update,
                handle_focus_trap_keys
                    .in_set(FocusTrapSet)
                    .after(crate::field::FieldInputSet),
            )
            .add_systems(PostUpdate, sync_focus_rings.after(crate::UiStyleSet));
    }
}

/// A press on a modal overlay's non-focusable part (its body text, padding, or a plain wrapper) would
/// bubble to the window and clear focus, so the next Tab reaches the page behind. Stop the request at
/// the overlay and leave focus where it is.
fn keep_focus_inside_modal_on_click(
    mut acquire: On<bevy::input_focus::AcquireFocus>,
    traps: Query<(), With<FocusTrap>>,
    focusable: Query<(), With<TabIndex>>,
) {
    if focusable.contains(acquire.focused_entity) {
        return;
    }
    if traps.contains(acquire.focused_entity) {
        acquire.propagate(false);
    }
}

fn restore_focus_on_trap_remove(
    trigger: On<Remove, FocusTrap>,
    traps: Query<&FocusTrap>,
    entities: &Entities,
    mut focus: ResMut<InputFocus>,
) {
    if let Ok(trap) = traps.get(trigger.entity)
        && let Some(prev) = trap.restore_to
        && entities.contains(prev)
    {
        focus.0 = Some(prev);
    }
}

fn handle_focus_trap_keys(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut key_events: MessageReader<KeyboardInput>,
    mut escape_consumed: ResMut<EscapeConsumedThisFrame>,
    traps: Query<(Entity, &FocusTrap, Option<&GlobalZIndex>)>,
    mut commands: Commands,
) {
    let mut esc = keys.is_some_and(|k| k.just_pressed(KeyCode::Escape));
    for ev in key_events.read() {
        if ev.state == ButtonState::Pressed && ev.logical_key == Key::Escape {
            esc = true;
        }
    }
    if escape_consumed.0 {
        escape_consumed.0 = false;
        return;
    }
    if !esc {
        return;
    }
    if let Some((entity, trap, _)) = traps
        .iter()
        .filter(|(_, t, _)| t.close_on_escape)
        .max_by_key(|(_, _, z)| z.map_or(0, |g| g.0))
        && trap.close_on_escape
    {
        commands.trigger(FocusTrapEscape { entity });
    }
}

/// Internal marker recording the exact inner-halo [`ShadowStyle`] managed by [`sync_focus_rings`]
/// so widget elevation shadows on the same entity are preserved when focus moves.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
struct FocusHaloApplied(ShadowStyle);

type FocusRingQuery<'a> = (
    Entity,
    Ref<'a, FocusRing>,
    Option<&'a mut Outline>,
    Option<&'a mut BoxShadow>,
    Option<&'a FocusHaloApplied>,
);

fn sync_focus_rings(
    theme: Res<UiTheme>,
    focus: Res<InputFocus>,
    focus_visible: Res<InputFocusVisible>,
    mut commands: Commands,
    mut q: Query<FocusRingQuery<'_>>,
) {
    let global_dirty = focus.is_changed() || focus_visible.is_changed() || theme.is_changed();
    let t = theme.tokens();
    for (entity, ring, outline, shadow, applied) in &mut q {
        let shadow_changed = shadow.as_ref().is_some_and(|s| s.is_changed());
        if !global_dirty && !ring.is_changed() && !shadow_changed {
            continue;
        }
        let active = ring.forced || (focus_visible.0 && focus.0 == Some(entity));
        let fill = if ring.on_accent_fill {
            t.accent
        } else {
            t.card
        };
        let (outer_color, inner_color, width) = resolve_ring_colors(t, fill);
        let offset = if t.windows_fluent || t.is_macos_family() {
            0.0_f32
        } else if inner_color.is_some() && ring.offset >= 0.0_f32 {
            1.0_f32
        } else {
            ring.offset
        };
        let target = if active {
            Outline::new(Val::Px(width), Val::Px(offset), outer_color)
        } else {
            Outline::default()
        };
        if let Some(mut out) = outline {
            if *out != target {
                *out = target;
            }
        } else if active {
            commands.entity(entity).insert(target);
        }

        // Two-tone inner separator halo via zero-blur BoxShadow when active.
        // Preserve any widget elevation shadows (cards, tabs, segmented pills) by adding/removing
        // only our tracked FocusHaloApplied ShadowStyle entry.
        if active && let Some(inner) = inner_color {
            let halo_style = ShadowStyle {
                color: inner,
                x_offset: Val::Px(0.0_f32),
                y_offset: Val::Px(0.0_f32),
                spread_radius: Val::Px(1.0_f32),
                blur_radius: Val::Px(0.0_f32),
            };
            if let Some(mut existing) = shadow {
                let already_present =
                    existing.0.contains(&halo_style) && applied.is_none_or(|a| a.0 == halo_style);
                if !already_present {
                    if let Some(prev) = applied {
                        existing.0.retain(|s| *s != prev.0);
                    }
                    if !existing.0.contains(&halo_style) {
                        existing.0.push(halo_style);
                    }
                }
            } else {
                commands.entity(entity).insert(BoxShadow(vec![halo_style]));
            }
            if applied.is_none_or(|a| a.0 != halo_style) {
                commands.entity(entity).insert(FocusHaloApplied(halo_style));
            }
        } else if let Some(prev) = applied {
            if let Some(mut existing) = shadow
                && existing.0.contains(&prev.0)
            {
                existing.0.retain(|s| *s != prev.0);
            }
            commands.entity(entity).remove::<FocusHaloApplied>();
        }
    }
}
