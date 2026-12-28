//! Slide-over Sheet / modal drawer with header, close button, scrollable body, and FocusTrap.

use bevy::input_focus::tab_navigation::TabGroup;
use bevy::prelude::*;
use bevy::ui::UiTransform;

use crate::motion::{MotionTickSet, OverlayKind, OverlayMotion, OverlayPanel};
use crate::theme::UiTheme;
use bevy::ui_widgets::Activate;

use crate::a11y::{ax_modal, ax_node};
use crate::button::{Kind, UiButton};
use crate::divider::UiDivider;
use crate::focus::{FocusTrap, FocusTrapEscape};
use crate::icons::Icon;
use crate::scroll::UiScrollArea;
use crate::theme::{SurfaceKind, TextRole, surface_node};

/// Event emitted when a [`UiSheet`] requests dismissal (close button or Escape).
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct SheetClosed {
    pub entity: Entity,
}

#[derive(Component, Clone, Copy, Debug)]
struct SheetRoot;

#[derive(Component, Clone, Copy, Debug)]
struct SheetCloseButton(Entity);

/// Side slide-over sheet overlay.
pub struct UiSheet {
    pub title: String,
    pub width: f32,
}

impl UiSheet {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            width: 440.0_f32,
        }
    }

    pub fn width(mut self, px: f32) -> Self {
        self.width = px.max(280.0_f32);
        self
    }

    pub fn spawn_overlay(
        self,
        commands: &mut Commands,
        previous_focus: Option<Entity>,
        body: impl FnOnce(&mut ChildSpawnerCommands),
    ) -> Entity {
        let mut root_cmd = commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0_f32),
                left: Val::Px(0.0_f32),
                width: Val::Percent(100.0_f32),
                height: Val::Percent(100.0_f32),
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::Stretch,
                ..default()
            },
            GlobalZIndex(280),
            BackgroundColor(Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.42_f32)),
            SheetRoot,
            OverlayMotion::new(OverlayKind::Sheet),
            FocusTrap::modal(previous_focus),
            TabGroup::modal(),
            ax_modal(accesskit::Role::Dialog, &self.title),
        ));
        let sheet = root_cmd.id();
        let title = self.title;
        let width = self.width;
        root_cmd.with_children(|scrim| {
            scrim
                .spawn(surface_node(
                    SurfaceKind::Popover,
                    Node {
                        width: Val::Px(width),
                        max_width: Val::Percent(92.0_f32),
                        height: Val::Percent(100.0_f32),
                        padding: UiRect::all(Val::Px(18.0_f32)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0_f32),
                        border: UiRect::left(Val::Px(1.0_f32)),
                        ..default()
                    },
                ))
                .insert((
                    OverlayPanel(sheet),
                    UiTransform::IDENTITY,
                    crate::a11y::ax_node(accesskit::Role::GenericContainer, ""),
                ))
                .with_children(|panel| {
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
                            crate::a11y::ax_node(accesskit::Role::GenericContainer, ""),
                        ))
                        .with_children(|hdr| {
                            hdr.spawn((
                                Text::new(title),
                                TextFont::default(),
                                TextColor::WHITE,
                                TextRole::heading(),
                            ));
                            let close_e = UiButton::icon_only(Kind::Ghost, Icon::Close, "Close")
                                .small()
                                .spawn_in(hdr);
                            hdr.commands()
                                .entity(close_e)
                                .insert(SheetCloseButton(sheet));
                        });
                    UiDivider::horizontal().spawn_in(panel);
                    UiScrollArea::vertical().spawn_in(panel, body);
                });
        });
        sheet
    }
}

/// Plugin handling [`UiSheet`] close button and Escape events.
pub struct SheetPlugin;

impl Plugin for SheetPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_sheet_close)
            .add_observer(on_sheet_escape)
            .add_systems(Update, finish_sheet_close.after(MotionTickSet));
    }
}

#[derive(Component)]
struct ClosingSheet;

#[derive(Component)]
struct ClosedSheet;

fn on_sheet_close(activate: On<Activate>, btns: Query<&SheetCloseButton>, mut commands: Commands) {
    if let Ok(b) = btns.get(activate.entity) {
        request_close(&mut commands, b.0);
    }
}

fn on_sheet_escape(
    esc: On<FocusTrapEscape>,
    sheets: Query<(), With<SheetRoot>>,
    mut commands: Commands,
) {
    if sheets.contains(esc.entity) {
        request_close(&mut commands, esc.entity);
    }
}

fn request_close(commands: &mut Commands, entity: Entity) {
    commands.queue(move |world: &mut World| {
        if world.get::<ClosingSheet>(entity).is_some() || world.get::<ClosedSheet>(entity).is_some()
        {
            return;
        }
        let theme = world.resource::<UiTheme>();
        if !theme.reduced_motion()
            && theme.tokens().is_macos_family()
            && let Some(mut motion) = world.get_mut::<OverlayMotion>(entity)
        {
            motion.close();
            world.entity_mut(entity).insert(ClosingSheet);
        } else {
            if let Ok(mut overlay) = world.get_entity_mut(entity) {
                overlay
                    .insert((Visibility::Hidden, ClosedSheet))
                    .remove::<FocusTrap>()
                    .remove::<TabGroup>();
            }
            world.trigger(SheetClosed { entity });
        }
    });
}

fn finish_sheet_close(
    sheets: Query<(Entity, &OverlayMotion), (With<ClosingSheet>, Without<ClosedSheet>)>,
    mut commands: Commands,
) {
    for (entity, motion) in &sheets {
        if motion.finished() {
            commands
                .entity(entity)
                .insert((Visibility::Hidden, ClosedSheet))
                .remove::<FocusTrap>()
                .remove::<TabGroup>();
            commands.trigger(SheetClosed { entity });
        }
    }
}
