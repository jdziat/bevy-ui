//! Native modal confirmation Dialog with scrim backdrop, FocusTrap, Normal/Destructive tones,
//! and keyboard Escape/Enter handling.

use bevy::prelude::*;
use bevy::ui::UiTransform;

use crate::motion::{MotionTickSet, OverlayKind, OverlayMotion, OverlayPanel};
use crate::theme::UiTheme;
use bevy::ui_widgets::Activate;

use crate::a11y::{ax_modal, ax_node};
use crate::button::{Kind, UiButton};
use crate::focus::{FocusTrap, FocusTrapEscape, InitialFocus};
use crate::theme::{SurfaceKind, TextRole, surface_node};
use bevy::input_focus::tab_navigation::TabGroup;

/// Tone of the dialog's confirm button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogTone {
    #[default]
    Normal,
    Destructive,
}

/// Outcome emitted when a [`UiDialog`] is resolved.
#[derive(EntityEvent, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogResolved {
    pub entity: Entity,
    pub confirmed: bool,
}

#[derive(Component, Clone, Copy, Debug)]
struct DialogRoot;

#[derive(Component, Clone, Copy, Debug)]
struct DialogButton {
    dialog: Entity,
    confirm: bool,
}

/// Modal dialog builder.
pub struct UiDialog {
    pub title: String,
    pub body: String,
    pub confirm_label: String,
    pub cancel_label: String,
    pub tone: DialogTone,
}

impl UiDialog {
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            confirm_label: "OK".to_string(),
            cancel_label: "Cancel".to_string(),
            tone: DialogTone::Normal,
        }
    }

    pub fn confirm_label(mut self, label: impl Into<String>) -> Self {
        self.confirm_label = label.into();
        self
    }

    pub fn cancel_label(mut self, label: impl Into<String>) -> Self {
        self.cancel_label = label.into();
        self
    }

    pub fn tone(mut self, tone: DialogTone) -> Self {
        self.tone = tone;
        self
    }

    /// Spawn the modal dialog overlay (centered with translucent scrim) at top Z-index.
    pub fn spawn_overlay(self, commands: &mut Commands, previous_focus: Option<Entity>) -> Entity {
        let mut root_cmd = commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0_f32),
                left: Val::Px(0.0_f32),
                width: Val::Percent(100.0_f32),
                height: Val::Percent(100.0_f32),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(300),
            BackgroundColor(Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.48_f32)),
            DialogRoot,
            OverlayMotion::new(OverlayKind::Dialog),
            FocusTrap::modal(previous_focus),
            // A modal Tab group: Tab and Shift-Tab cycle inside the dialog and never reach the page behind it.
            TabGroup::modal(),
            ax_modal(accesskit::Role::Dialog, &self.title),
        ));
        let dialog = root_cmd.id();
        let confirm_kind = match self.tone {
            DialogTone::Normal => Kind::Primary,
            DialogTone::Destructive => Kind::Destructive,
        };
        let title = self.title;
        let body = self.body;
        let cancel_label = self.cancel_label;
        let confirm_label = self.confirm_label;

        root_cmd.with_children(|scrim| {
            scrim
                .spawn(surface_node(
                    SurfaceKind::Popover,
                    Node {
                        width: Val::Px(420.0_f32),
                        max_width: Val::Percent(92.0_f32),
                        padding: UiRect::all(Val::Px(20.0_f32)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0_f32),
                        border: UiRect::all(Val::Px(1.0_f32)),
                        ..default()
                    },
                ))
                .insert((
                    OverlayPanel(dialog),
                    UiTransform::IDENTITY,
                    ax_node(accesskit::Role::GenericContainer, ""),
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new(title),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::title(),
                    ));
                    panel.spawn((
                        Text::new(body),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::muted(),
                        ax_node(accesskit::Role::Label, ""),
                    ));
                    panel
                        .spawn((
                            Node {
                                width: Val::Percent(100.0_f32),
                                margin: UiRect::top(Val::Px(6.0_f32)),
                                flex_direction: FlexDirection::Row,
                                justify_content: JustifyContent::FlexEnd,
                                column_gap: Val::Px(8.0_f32),
                                ..default()
                            },
                            ax_node(accesskit::Role::GenericContainer, ""),
                        ))
                        .with_children(|actions| {
                            let cancel_e = UiButton::secondary(cancel_label).spawn_in(actions);
                            actions.commands().entity(cancel_e).insert(DialogButton {
                                dialog,
                                confirm: false,
                            });
                            let ok_e = UiButton::new(confirm_kind, confirm_label).spawn_in(actions);
                            // A normal confirmation opens on its confirm button, so Return confirms, as
                            // the default button does in AppKit. A destructive one opens on Cancel.
                            if confirm_kind == Kind::Primary {
                                actions.commands().entity(ok_e).insert(InitialFocus);
                            }
                            actions.commands().entity(ok_e).insert(DialogButton {
                                dialog,
                                confirm: true,
                            });
                        });
                });
        });
        dialog
    }
}

/// Plugin handling [`UiDialog`] button clicks and Escape dismissal.
pub struct DialogPlugin;

impl Plugin for DialogPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_dialog_button)
            .add_observer(on_dialog_escape)
            .add_systems(Update, finish_dialog_close.after(MotionTickSet));
    }
}

#[derive(Component)]
struct ClosingDialog(bool);

#[derive(Component)]
struct ClosedDialog;

fn on_dialog_button(activate: On<Activate>, btns: Query<&DialogButton>, mut commands: Commands) {
    if let Ok(b) = btns.get(activate.entity) {
        request_close(&mut commands, b.dialog, b.confirm);
    }
}

fn on_dialog_escape(
    esc: On<FocusTrapEscape>,
    dialogs: Query<(), With<DialogRoot>>,
    mut commands: Commands,
) {
    if dialogs.contains(esc.entity) {
        request_close(&mut commands, esc.entity, false);
    }
}

fn request_close(commands: &mut Commands, entity: Entity, confirmed: bool) {
    commands.queue(move |world: &mut World| {
        if world.get::<ClosingDialog>(entity).is_some()
            || world.get::<ClosedDialog>(entity).is_some()
        {
            return;
        }
        let theme = world.resource::<UiTheme>();
        if !theme.reduced_motion()
            && theme.tokens().is_macos_family()
            && let Some(mut motion) = world.get_mut::<OverlayMotion>(entity)
        {
            motion.close();
            world.entity_mut(entity).insert(ClosingDialog(confirmed));
        } else {
            if let Ok(mut overlay) = world.get_entity_mut(entity) {
                overlay
                    .insert((Visibility::Hidden, ClosedDialog))
                    .remove::<FocusTrap>();
            }
            world.trigger(DialogResolved { entity, confirmed });
        }
    });
}

fn finish_dialog_close(
    dialogs: Query<(Entity, &ClosingDialog, &OverlayMotion), Without<ClosedDialog>>,
    mut commands: Commands,
) {
    for (entity, closing, motion) in &dialogs {
        if motion.finished() {
            commands
                .entity(entity)
                .insert((Visibility::Hidden, ClosedDialog))
                .remove::<FocusTrap>();
            commands.trigger(DialogResolved {
                entity,
                confirmed: closing.0,
            });
        }
    }
}
