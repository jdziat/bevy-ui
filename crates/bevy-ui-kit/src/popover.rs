//! Native floating [`UiPopover`] overlay with transparent click-outside backdrop, topmost-z
//! Escape dismissal via [`FocusTrap`], viewport clamping, OS-native `SurfaceKind::Popover` chrome,
//! and [`PopoverClosed`] event.

use bevy::input_focus::tab_navigation::TabGroup;
use bevy::picking::events::{Click, Pointer};
use bevy::prelude::*;
use bevy::ui::GlobalZIndex;
use bevy::window::PrimaryWindow;

use crate::a11y::{ax_modal, ax_node};
use crate::focus::{FocusTrap, FocusTrapEscape};
use crate::theme::{SurfaceKind, TextRole, surface_node};

/// Regular item height measured by the change in NSMenu.size on macOS 26.5.
pub(crate) const MAC_MENU_ROW_HEIGHT: f32 = 24.0;
/// Inset from the outer edge to the item highlight, including the 1 pt border.
pub(crate) const MAC_MENU_INSET: f32 = 4.0;

/// Keep each owned popover one layer above its owner, so Escape and rendering agree. An owner can be
/// a popover too, so the layers are resolved until none changes, which covers any nesting depth.
fn stack_popovers_above_owners(
    mut layers: Query<(Entity, Option<&PopoverOwner>, &mut GlobalZIndex)>,
    parents: Query<&ChildOf>,
) {
    for _ in 0..layers.iter().count().max(1) {
        let current: std::collections::HashMap<Entity, i32> =
            layers.iter().map(|(e, _, z)| (e, z.0)).collect();
        let updates: Vec<(Entity, i32)> = layers
            .iter()
            .filter_map(|(entity, owner, z)| {
                let owner = owner?;
                let owner_z = std::iter::once(owner.0)
                    .chain(parents.iter_ancestors(owner.0))
                    .filter_map(|e| current.get(&e).copied())
                    .max()?;
                (z.0 <= owner_z).then_some((entity, owner_z.saturating_add(1)))
            })
            .collect();
        if updates.is_empty() {
            break;
        }
        for (entity, z) in updates {
            if let Ok((_, _, mut layer)) = layers.get_mut(entity) {
                layer.0 = z;
            }
        }
    }
}

pub(crate) fn style_mac_menu_panel(node: &mut Node) {
    node.padding = UiRect::all(Val::Px(MAC_MENU_INSET - 1.0));
    node.row_gap = Val::ZERO;
}

/// Event emitted on the popover root entity right before it is dismissed.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct PopoverClosed {
    pub entity: Entity,
}

#[derive(Component, Clone, Copy, Debug)]
struct PopoverBackdrop(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct PopoverRoot;

#[derive(Component, Clone, Copy, Debug)]
struct PopoverPanel {
    desired_left: f32,
    desired_top: f32,
    desired_width: f32,
}

/// Anchored or positioned floating popover overlay.
#[derive(Clone, Debug)]
pub struct UiPopover {
    pub title: Option<String>,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub owner: Option<Entity>,
}

/// The entity that opened a popover. The popover stacks above its owner's overlay layer, so a
/// popover opened from a sheet takes Escape before the sheet does.
#[derive(Component, Clone, Copy, Debug)]
struct PopoverOwner(Entity);

impl UiPopover {
    pub fn at(left: f32, top: f32) -> Self {
        Self {
            title: None,
            left,
            top,
            width: 280.0_f32,
            owner: None,
        }
    }

    /// Stack this popover above `owner`'s overlay layer.
    pub fn owned_by(mut self, owner: Entity) -> Self {
        self.owner = Some(owner);
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Spawn the popover overlay at `(left, top)` and build its inner content via `build_body`.
    /// Returns the popover root entity (which emits [`PopoverClosed`] when dismissed).
    pub fn spawn_overlay(
        self,
        commands: &mut Commands,
        build_body: impl FnOnce(&mut ChildSpawnerCommands),
    ) -> Entity {
        let mut root_cmd = commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0_f32),
                left: Val::Px(0.0_f32),
                width: Val::Percent(100.0_f32),
                height: Val::Percent(100.0_f32),
                ..default()
            },
            GlobalZIndex(260),
            PopoverRoot,
            FocusTrap::modal(None),
            TabGroup::modal(),
            ax_modal(
                accesskit::Role::Dialog,
                self.title.as_deref().unwrap_or("Popover"),
            ),
        ));
        if let Some(owner) = self.owner {
            root_cmd.insert(PopoverOwner(owner));
        }
        let root_id = root_cmd.id();
        let title = self.title;
        let left = self.left.max(8.0_f32);
        let top = self.top.max(8.0_f32);
        let width = self.width;

        root_cmd.with_children(|layer| {
            // Transparent click-outside backdrop behind the panel.
            layer.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(0.0_f32),
                    left: Val::Px(0.0_f32),
                    width: Val::Percent(100.0_f32),
                    height: Val::Percent(100.0_f32),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                PopoverBackdrop(root_id),
            ));

            layer
                .spawn((
                    crate::motion::OverlayMotion::new(crate::motion::OverlayKind::Anchored),
                    bevy::ui::UiTransform::IDENTITY,
                    PopoverPanel {
                        desired_left: left,
                        desired_top: top,
                        desired_width: width,
                    },
                    // Bevy attaches an accessible child to its parent only when the parent is also accessible.
                    ax_node(accesskit::Role::GenericContainer, ""),
                    surface_node(
                        SurfaceKind::Popover,
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(left),
                            top: Val::Px(top),
                            width: Val::Px(width),
                            max_width: Val::Percent(92.0_f32),
                            padding: UiRect::all(Val::Px(14.0_f32)),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(10.0_f32),
                            border: UiRect::all(Val::Px(1.0_f32)),
                            ..default()
                        },
                    ),
                ))
                .with_children(|panel| {
                    if let Some(t) = title {
                        panel.spawn((
                            Text::new(t),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole::semibold(),
                        ));
                    }
                    build_body(panel);
                });
        });

        root_id
    }
}

/// Plugin handling click-outside, Escape dismissal, and viewport clamping for [`UiPopover`].
pub struct PopoverPlugin;

impl Plugin for PopoverPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_backdrop_click)
            .add_observer(on_popover_escape)
            .add_systems(
                Update,
                stack_popovers_above_owners.before(crate::focus::FocusTrapSet),
            )
            .add_systems(PostUpdate, clamp_popover_panels.in_set(crate::UiStyleSet));
    }
}

fn on_backdrop_click(
    click: On<Pointer<Click>>,
    backdrops: Query<&PopoverBackdrop>,
    mut commands: Commands,
) {
    if let Ok(backdrop) = backdrops.get(click.entity) {
        commands.trigger(PopoverClosed { entity: backdrop.0 });
        commands.entity(backdrop.0).despawn();
    }
}

fn on_popover_escape(
    esc: On<FocusTrapEscape>,
    popovers: Query<(), With<PopoverRoot>>,
    mut commands: Commands,
) {
    if popovers.contains(esc.entity) {
        commands.trigger(PopoverClosed { entity: esc.entity });
        commands.entity(esc.entity).despawn();
    }
}

fn clamp_popover_panels(
    windows: Query<&Window, With<PrimaryWindow>>,
    ui_scale: Option<Res<UiScale>>,
    mut panels: Query<(&PopoverPanel, Ref<ComputedNode>, &mut Node)>,
) {
    let Ok(win) = windows.single() else { return };
    let scale = ui_scale
        .as_deref()
        .map(|s| s.0.max(0.1_f32))
        .unwrap_or(1.0_f32);
    let vw = win.width() / scale;
    let vh = win.height() / scale;
    for (panel, computed, mut node) in &mut panels {
        if !computed.is_changed() {
            continue;
        }
        let inv = computed.inverse_scale_factor();
        let pw = (computed.size().x * inv).max(panel.desired_width);
        let ph = computed.size().y * inv;
        let max_left = (vw - pw - 8.0_f32).max(8.0_f32);
        let max_top = (vh - ph - 8.0_f32).max(8.0_f32);
        let clamped_left = Val::Px(panel.desired_left.clamp(8.0_f32, max_left));
        let clamped_top = Val::Px(panel.desired_top.clamp(8.0_f32, max_top));
        if node.left != clamped_left {
            node.left = clamped_left;
        }
        if node.top != clamped_top {
            node.top = clamped_top;
        }
    }
}
