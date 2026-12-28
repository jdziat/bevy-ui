//! Scrollable container (`UiScrollArea`) with smooth mouse-wheel handling, native `ScrollPosition`,
//! and macOS-style floating overlay scrollbars (`NSScroller`).

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::picking::Pickable;
use bevy::picking::events::{Pointer, Scroll};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy_ui_core::tokens::Scheme;

use bevy_ui_core::tokens::macos_motion as mac;

use crate::theme::UiTheme;

/// Marker component enabling wheel scrolling on a [`Node`] with `Overflow::scroll_y()` / `scroll()`.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiScrollContainer {
    pub line_height: f32,
    pub horizontal: bool,
    /// Seconds remaining for the overlay scrollbar to remain visible after the last scroll event.
    pub fade_remaining: f32,
}

impl Default for UiScrollContainer {
    fn default() -> Self {
        Self {
            line_height: 32.0_f32,
            horizontal: false,
            fade_remaining: 0.0_f32,
        }
    }
}

#[derive(Component, Clone, Copy, Debug)]
struct OverlayScrollThumb(Entity);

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
        let mut cmd = parent.spawn((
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
                fade_remaining: 0.0_f32,
            },
            // Bevy attaches an accessible child to its parent only when the parent is also accessible.
            crate::a11y::ax_node(accesskit::Role::GenericContainer, ""),
        ));
        let scroll_entity = cmd.id();
        let horizontal = self.horizontal;
        cmd.with_children(|sc| {
            content(sc);
            if !horizontal {
                // Floating macOS NSScroller-style overlay pill thumb (ignored by picking).
                sc.spawn((
                    OverlayScrollThumb(scroll_entity),
                    Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(2.0_f32),
                        top: Val::Px(4.0_f32),
                        width: Val::Px(6.0_f32),
                        height: Val::Px(24.0_f32),
                        border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                    Visibility::Hidden,
                    Pickable::IGNORE,
                ));
            }
        });
        scroll_entity
    }
}

/// Plugin routing `Pointer<Scroll>` events to [`UiScrollContainer`] entities and maintaining
/// overlay scrollbar thumbs.
pub struct ScrollPlugin;

impl Plugin for ScrollPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<MouseWheel>()
            .add_observer(on_pointer_scroll)
            .add_systems(
                Update,
                tick_overlay_scrollbars
                    .after(crate::motion::tick_transitions)
                    .in_set(crate::motion::MotionTickSet),
            )
            .add_systems(
                PostUpdate,
                sync_overlay_scrollbars.in_set(crate::UiStyleSet),
            );
    }
}

fn on_pointer_scroll(
    mut scroll: On<Pointer<Scroll>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut q: Query<(&mut UiScrollContainer, &ComputedNode, &mut ScrollPosition)>,
) {
    let Ok((mut cfg, computed, mut pos)) = q.get_mut(scroll.entity) else {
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
        let shift = keys
            .as_ref()
            .is_some_and(|k| k.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]));
        let delta = if dx.abs() > 0.01_f32 {
            dx
        } else if shift {
            dy
        } else {
            0.0_f32
        };
        if delta.abs() <= 0.01_f32 {
            return;
        }
        let next = (pos.x - delta).clamp(0.0_f32, max_x);
        if (next - pos.x).abs() > 0.01_f32 {
            pos.x = next;
            cfg.fade_remaining = (mac::SCROLL_HOLD_MS + mac::SCROLL_FADE_MS) / 1000.0;
            scroll.propagate(false);
        }
    } else {
        let next = (pos.y - dy).clamp(0.0_f32, max_y);
        if (next - pos.y).abs() > 0.01_f32 {
            pos.y = next;
            cfg.fade_remaining = (mac::SCROLL_HOLD_MS + mac::SCROLL_FADE_MS) / 1000.0;
            scroll.propagate(false);
        }
    }
}

fn tick_overlay_scrollbars(
    time: Option<Res<Time<Real>>>,
    mut active: Option<ResMut<crate::motion::ActiveTransitions>>,
    mut containers: Query<&mut UiScrollContainer>,
) {
    let dt = crate::motion::frame_secs(time.as_deref());
    let mut any = false;
    for mut cfg in &mut containers {
        if cfg.fade_remaining > 0.0_f32 {
            cfg.fade_remaining = (cfg.fade_remaining - dt).max(0.0_f32);
            if cfg.fade_remaining > 0.0_f32 {
                any = true;
            }
        }
    }
    if any && let Some(ref mut act) = active {
        act.0 = true;
    }
}

#[allow(clippy::type_complexity)]
fn sync_overlay_scrollbars(
    theme: Res<UiTheme>,
    containers: Query<(&UiScrollContainer, &ComputedNode, &ScrollPosition, &Hovered)>,
    mut thumbs: Query<(
        &OverlayScrollThumb,
        &mut Node,
        &mut BackgroundColor,
        &mut Visibility,
    )>,
) {
    let t = theme.tokens();
    let dark = t.scheme != Scheme::Light;

    for (thumb, mut node, mut bg, mut vis) in &mut thumbs {
        let Ok((cfg, computed, pos, hovered)) = containers.get(thumb.0) else {
            continue;
        };
        let scale = computed.inverse_scale_factor;
        let view_h = computed.size.y * scale;
        let content_h = computed.content_size.y * scale;
        let max_scroll = content_h - view_h;

        if view_h <= 16.0_f32 || max_scroll <= 2.0_f32 {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        }

        let show = cfg.fade_remaining > 0.0_f32;
        if !show {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        }

        let inset = 4.0_f32;
        let track_h = (view_h - inset * 2.0_f32).max(20.0_f32);
        let ratio = (view_h / content_h).clamp(0.08_f32, 1.0_f32);
        let thumb_h = (track_h * ratio).clamp(24.0_f32, track_h);
        let frac = (pos.y / max_scroll).clamp(0.0_f32, 1.0_f32);
        // Absolute child inside scrolling container is offset by scroll position: pin to viewport.
        let top_px = pos.y + inset + (track_h - thumb_h) * frac;

        let fade = indicator_alpha(
            cfg.fade_remaining,
            t.is_macos_family(),
            theme.reduced_motion(),
        );
        let max_alpha = if hovered.get() {
            if dark { 0.42_f32 } else { 0.36_f32 }
        } else if dark {
            0.34_f32
        } else {
            0.28_f32
        };
        let alpha = fade * max_alpha;
        let base_rgb = if dark { 1.0_f32 } else { 0.0_f32 };
        bg.0 = Color::srgba(base_rgb, base_rgb, base_rgb, alpha);
        if node.top != Val::Px(top_px) {
            node.top = Val::Px(top_px);
        }
        if node.height != Val::Px(thumb_h) {
            node.height = Val::Px(thumb_h);
        }
        if *vis != Visibility::Inherited {
            *vis = Visibility::Inherited;
        }
    }
}

fn indicator_alpha(remaining: f32, macos: bool, reduced: bool) -> f32 {
    if remaining <= 0.0 {
        return 0.0;
    }
    if reduced {
        return 1.0;
    }
    let remaining_fraction = (remaining * 1000.0 / mac::SCROLL_FADE_MS).clamp(0.0, 1.0);
    if macos {
        1.0 - crate::motion::Ease::MacOut.sample(1.0 - remaining_fraction)
    } else {
        remaining_fraction
    }
}

#[cfg(test)]
mod motion_tests {
    use super::*;

    #[test]
    fn overlay_scrollbar_holds_then_fades_on_the_macos_token_schedule() {
        let total = (mac::SCROLL_HOLD_MS + mac::SCROLL_FADE_MS) / 1000.0;
        assert_eq!(total, 0.9);
        assert!((indicator_alpha(total - 0.550, true, false) - 1.0).abs() < 0.0001);
        assert!(indicator_alpha(total - 0.725, true, false) < 0.5);
        assert_eq!(indicator_alpha(total - 0.725, true, true), 1.0);
        assert_eq!(indicator_alpha(0.0, true, true), 0.0);
    }
}
