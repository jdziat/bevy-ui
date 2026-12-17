//! Focus ring rendering and modal focus trapping for native Bevy 0.18 UI.

use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::ui::Outline;

use crate::theme::{TokenColor, UiTheme};

/// Marker component: draws a 2 px OS-accent focus ring ([`Outline`]) when this entity has visible keyboard focus.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct FocusRing {
    pub offset: f32,
}

impl FocusRing {
    pub const fn new() -> Self {
        Self { offset: 2.0_f32 }
    }

    pub const fn inset() -> Self {
        Self { offset: -2.0_f32 }
    }
}

/// Event emitted when `Escape` is pressed while a [`FocusTrap`] is active.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct FocusTrapEscape {
    pub entity: Entity,
}

/// Modal focus trap (dialogs, sheets, command palette): keeps focus inside its subtree and restores
/// the previously focused entity when despawned.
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

/// Plugin managing visible focus rings and modal focus traps.
pub struct FocusPlugin;

impl Plugin for FocusPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (handle_focus_trap_keys, sync_focus_rings));
    }
}

fn handle_focus_trap_keys(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    traps: Query<(Entity, &FocusTrap)>,
    mut commands: Commands,
) {
    let Some(keys) = keys else { return };
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    if let Some((entity, trap)) = traps.iter().last()
        && trap.close_on_escape
    {
        commands.trigger(FocusTrapEscape { entity });
    }
}

fn sync_focus_rings(
    theme: Res<UiTheme>,
    focus: Res<InputFocus>,
    focus_visible: Res<InputFocusVisible>,
    mut commands: Commands,
    mut q: Query<(Entity, &FocusRing, Option<&mut Outline>)>,
) {
    if !focus.is_changed() && !focus_visible.is_changed() && !theme.is_changed() {
        return;
    }
    let accent = theme.color(TokenColor::Accent);
    for (entity, ring, outline) in &mut q {
        let active = focus_visible.0 && focus.0 == Some(entity);
        let target = if active {
            Outline::new(Val::Px(2.0_f32), Val::Px(ring.offset), accent)
        } else {
            Outline::default()
        };
        if let Some(mut out) = outline {
            *out = target;
        } else if active {
            commands.entity(entity).insert(target);
        }
    }
}
