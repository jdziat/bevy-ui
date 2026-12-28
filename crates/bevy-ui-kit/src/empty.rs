//! Centered EmptyState component (icon, headline, muted description, optional primary action).

use bevy::prelude::*;
use bevy::ui::BorderRadius;

use crate::button::UiButton;
use crate::icons::{Icon, icon_node};
use crate::theme::{BgRole, BorderRole, TextRole, TokenColor};

/// Centered empty-state placeholder with optional primary action button.
pub struct UiEmptyState {
    pub icon: Icon,
    pub title: String,
    pub description: String,
    pub action_label: Option<String>,
}

impl UiEmptyState {
    pub fn new(icon: Icon, title: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            icon,
            title: title.into(),
            description: description.into(),
            action_label: None,
        }
    }

    pub fn action(mut self, label: impl Into<String>) -> Self {
        self.action_label = Some(label.into());
        self
    }

    /// Spawns the empty state and returns `(container_entity, optional_action_button_entity)`.
    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> (Entity, Option<Entity>) {
        let mut action_entity = None;
        let container = parent
            .spawn(Node {
                width: Val::Percent(100.0_f32),
                padding: UiRect::axes(Val::Px(24.0_f32), Val::Px(36.0_f32)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(10.0_f32),
                ..default()
            })
            .with_children(|p| {
                p.spawn((
                    Node {
                        width: Val::Px(44.0_f32),
                        height: Val::Px(44.0_f32),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.0_f32)),
                        border_radius: BorderRadius::all(Val::Px(12.0_f32)),
                        ..default()
                    },
                    BackgroundColor::default(),
                    BorderColor::default(),
                    BgRole(TokenColor::Card),
                    BorderRole(TokenColor::Line),
                    children![icon_node(self.icon, 22.0_f32, TokenColor::TextDim)],
                ));
                p.spawn((
                    Text::new(self.title),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::title(),
                ));
                if !self.description.is_empty() {
                    p.spawn((
                        Node {
                            max_width: Val::Px(360.0_f32),
                            ..default()
                        },
                        Text::new(self.description),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextLayout::new_with_justify(Justify::Center),
                        TextRole::muted(),
                    ));
                }
                if let Some(lbl) = self.action_label {
                    action_entity = Some(UiButton::primary(lbl).spawn_in(p));
                }
            })
            .id();
        (container, action_entity)
    }
}
