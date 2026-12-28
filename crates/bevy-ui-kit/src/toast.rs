//! Toast notification queue and bottom-right native overlay host (with optional Undo action).

use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use crate::button::{Kind, UiButton};
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{SurfaceKind, TextRole, TokenColor, surface_node};

/// Tone of a toast notification.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastTone {
    #[default]
    Info,
    Success,
    Error,
}

/// One active toast notification.
#[derive(Clone, Debug)]
pub struct ToastItem {
    pub id: u64,
    pub message: String,
    pub tone: ToastTone,
    pub action_label: Option<String>,
    pub ttl_secs: f32,
}

/// Resource managing active toasts; push toasts here from any system.
#[derive(Resource, Default, Debug)]
pub struct ToastQueue {
    next_id: u64,
    pub items: Vec<ToastItem>,
    pub dirty: bool,
}

impl ToastQueue {
    pub fn push(&mut self, tone: ToastTone, message: impl Into<String>) -> u64 {
        self.push_with_action(tone, message, None, 4.5_f32)
    }

    pub fn push_with_action(
        &mut self,
        tone: ToastTone,
        message: impl Into<String>,
        action_label: Option<String>,
        ttl_secs: f32,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.items.push(ToastItem {
            id,
            message: message.into(),
            tone,
            action_label,
            ttl_secs,
        });
        if self.items.len() > 4 {
            self.items.remove(0);
        }
        self.dirty = true;
        id
    }

    pub fn dismiss(&mut self, id: u64) {
        let before = self.items.len();
        self.items.retain(|t| t.id != id);
        if self.items.len() != before {
            self.dirty = true;
        }
    }

    pub fn clear(&mut self) {
        if !self.items.is_empty() {
            self.items.clear();
            self.dirty = true;
        }
    }
}

/// Message emitted when a toast's action button (e.g. "Undo") is clicked.
#[derive(Message, Clone, Copy, Debug)]
pub struct ToastActionTriggered {
    pub id: u64,
}

#[derive(Component)]
struct ToastHostRoot;

#[derive(Component, Clone, Copy)]
struct ToastActionButton(u64);

#[derive(Component, Clone, Copy)]
struct ToastDismissButton(u64);

/// Plugin spawning the bottom-right toast host and ticking toast lifetimes.
pub struct ToastPlugin;

impl Plugin for ToastPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ToastQueue>()
            .add_message::<ToastActionTriggered>()
            .add_observer(on_toast_action)
            .add_observer(on_toast_dismiss)
            .add_systems(Startup, spawn_toast_host)
            .add_systems(
                Update,
                (tick_toasts, render_toasts)
                    .chain()
                    .before(crate::motion::MotionTickSet),
            );
    }
}

fn spawn_toast_host(mut commands: Commands) {
    commands.spawn((
        ToastHostRoot,
        GlobalZIndex(400),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(16.0_f32),
            bottom: Val::Px(16.0_f32),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexEnd,
            row_gap: Val::Px(8.0_f32),
            ..default()
        },
    ));
}

fn tick_toasts(time: Option<Res<Time>>, mut queue: ResMut<ToastQueue>) {
    let dt = time.map_or(0.0_f32, |t| t.delta_secs());
    if dt <= 0.0_f32 || queue.items.is_empty() {
        return;
    }
    let before = queue.items.len();
    for item in &mut queue.items {
        item.ttl_secs -= dt;
    }
    queue.items.retain(|t| t.ttl_secs > 0.0_f32);
    if queue.items.len() != before {
        queue.dirty = true;
    }
}

#[derive(Component)]
struct ToastRow(u64);

fn render_toasts(
    mut queue: ResMut<ToastQueue>,
    hosts: Query<(Entity, Option<&Children>), With<ToastHostRoot>>,
    rows: Query<&ToastRow>,
    mut commands: Commands,
) {
    if !queue.dirty {
        return;
    }
    let Ok((host, children)) = hosts.single() else {
        return;
    };
    queue.dirty = false;
    let mut existing = Vec::new();
    if let Some(children) = children {
        for child in children.iter() {
            if let Ok(row) = rows.get(child) {
                if queue.items.iter().any(|item| item.id == row.0) {
                    existing.push(row.0);
                } else {
                    commands.entity(child).despawn();
                }
            }
        }
    }
    let items: Vec<_> = queue
        .items
        .iter()
        .filter(|item| !existing.contains(&item.id))
        .cloned()
        .collect();
    commands.entity(host).with_children(|p| {
        for item in items {
            let (icon, tone_color) = match item.tone {
                ToastTone::Info => (Icon::Bell, TokenColor::Accent),
                ToastTone::Success => (Icon::Check, TokenColor::Done),
                ToastTone::Error => (Icon::Close, TokenColor::Danger),
            };
            p.spawn((
                ToastRow(item.id),
                crate::motion::OverlayMotion::new(crate::motion::OverlayKind::Toast),
                bevy::ui::UiTransform::IDENTITY,
                surface_node(
                    SurfaceKind::Popover,
                    Node {
                        min_width: Val::Px(260.0_f32),
                        max_width: Val::Px(460.0_f32),
                        padding: UiRect::axes(Val::Px(12.0_f32), Val::Px(10.0_f32)),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: Val::Px(10.0_f32),
                        border: UiRect::all(Val::Px(1.0_f32)),
                        ..default()
                    },
                ),
            ))
            .with_children(|row| {
                row.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0_f32),
                    flex_shrink: 1.0_f32,
                    ..default()
                })
                .with_children(|lhs| {
                    lhs.spawn(icon_node(icon, EM_SMALL, tone_color));
                    lhs.spawn((
                        Text::new(item.message),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::body(),
                    ));
                });

                row.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(4.0_f32),
                    ..default()
                })
                .with_children(|rhs| {
                    if let Some(lbl) = item.action_label {
                        let act_e = UiButton::secondary(lbl).small().spawn_in(rhs);
                        rhs.commands()
                            .entity(act_e)
                            .insert(ToastActionButton(item.id));
                    }
                    let dis_e = UiButton::icon_only(Kind::Ghost, Icon::Close, "Dismiss")
                        .small()
                        .spawn_in(rhs);
                    rhs.commands()
                        .entity(dis_e)
                        .insert(ToastDismissButton(item.id));
                });
            });
        }
    });
}

fn on_toast_action(
    activate: On<Activate>,
    btns: Query<&ToastActionButton>,
    mut queue: ResMut<ToastQueue>,
    mut writer: MessageWriter<ToastActionTriggered>,
) {
    if let Ok(btn) = btns.get(activate.entity) {
        writer.write(ToastActionTriggered { id: btn.0 });
        queue.dismiss(btn.0);
    }
}

fn on_toast_dismiss(
    activate: On<Activate>,
    btns: Query<&ToastDismissButton>,
    mut queue: ResMut<ToastQueue>,
) {
    if let Ok(btn) = btns.get(activate.entity) {
        queue.dismiss(btn.0);
    }
}
