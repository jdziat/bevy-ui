//! Scrollable container (`UiScrollArea`) with smooth mouse-wheel handling and native `ScrollPosition`.

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::picking::events::{Pointer, Scroll};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;

/// Marker component enabling wheel scrolling on a [`Node`] with `Overflow::scroll_y()` / `scroll()`.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiScrollContainer {
    pub line_height: f32,
    pub horizontal: bool,
}

impl Default for UiScrollContainer {
    fn default() -> Self {
        Self {
            line_height: 32.0_f32,
            horizontal: false,
        }
    }
}

/// Builder for a vertical (or horizontal) native scroll area.
pub struct UiScrollArea {
    pub horizontal: bool,
    pub line_height: f32,
}

impl UiScrollArea {
    pub fn vertical() -> Self {
        Self {
            horizontal: false,
            line_height: 32.0_f32,
        }
    }

    pub fn horizontal() -> Self {
        Self {
            horizontal: true,
            line_height: 32.0_f32,
        }
    }

    pub fn spawn_in(
        self,
        parent: &mut ChildSpawnerCommands,
        content: impl FnOnce(&mut ChildSpawnerCommands),
    ) -> Entity {
        parent
            .spawn((
                Node {
                    width: Val::Percent(100.0_f32),
                    flex_grow: 1.0_f32,
                    min_height: Val::Px(0.0_f32),
                    min_width: Val::Px(0.0_f32),
                    flex_direction: if self.horizontal {
                        FlexDirection::Row
                    } else {
                        FlexDirection::Column
                    },
                    overflow: if self.horizontal {
                        Overflow::scroll_x()
                    } else {
                        Overflow::scroll_y()
                    },
                    ..default()
                },
                ScrollPosition::default(),
                Hovered::default(),
                UiScrollContainer {
                    line_height: self.line_height,
                    horizontal: self.horizontal,
                },
            ))
            .with_children(content)
            .id()
    }
}

/// Plugin routing `Pointer<Scroll>` events (bubbling from descendants) to [`UiScrollContainer`] entities.
pub struct ScrollPlugin;

impl Plugin for ScrollPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<MouseWheel>()
            .add_observer(on_pointer_scroll);
    }
}

fn on_pointer_scroll(
    mut scroll: On<Pointer<Scroll>>,
    mut q: Query<(&UiScrollContainer, &ComputedNode, &mut ScrollPosition)>,
) {
    let Ok((cfg, computed, mut pos)) = q.get_mut(scroll.entity) else {
        return;
    };
    let scale = computed.inverse_scale_factor;
    let max_x = ((computed.content_size.x - computed.size.x) * scale).max(0.0_f32);
    let max_y = ((computed.content_size.y - computed.size.y) * scale).max(0.0_f32);
    let (dx, dy) = match scroll.unit {
        MouseScrollUnit::Line => (scroll.x * cfg.line_height, scroll.y * cfg.line_height),
        MouseScrollUnit::Pixel => (scroll.x, scroll.y),
    };
    if cfg.horizontal {
        let delta = if dx.abs() > 0.01_f32 { dx } else { dy };
        let next = (pos.x - delta).clamp(0.0_f32, max_x);
        if (next - pos.x).abs() > 0.01_f32 {
            pos.x = next;
            scroll.propagate(false);
        }
    } else {
        let next = (pos.y - dy).clamp(0.0_f32, max_y);
        if (next - pos.y).abs() > 0.01_f32 {
            pos.y = next;
            scroll.propagate(false);
        }
    }
}
