//! Horizontal and vertical 1 px hairline dividers with optional centered label.

use bevy::prelude::*;

use crate::theme::{BgRole, TextRole, TokenColor};

/// Hairline separator driven by `Tokens::line`.
pub struct UiDivider {
    pub vertical: bool,
    pub label: Option<String>,
}

impl UiDivider {
    pub fn horizontal() -> Self {
        Self {
            vertical: false,
            label: None,
        }
    }

    pub fn vertical() -> Self {
        Self {
            vertical: true,
            label: None,
        }
    }

    pub fn with_label(label: impl Into<String>) -> Self {
        Self {
            vertical: false,
            label: Some(label.into()),
        }
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        if self.vertical {
            return parent
                .spawn((
                    Node {
                        width: Val::Px(1.0_f32),
                        align_self: AlignSelf::Stretch,
                        ..default()
                    },
                    BackgroundColor::default(),
                    BgRole(TokenColor::Line),
                ))
                .id();
        }
        if let Some(label) = self.label {
            return parent
                .spawn((
                    Node {
                        width: Val::Percent(100.0_f32),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0_f32),
                        ..default()
                    },
                    children![
                        (
                            Node {
                                flex_grow: 1.0_f32,
                                height: Val::Px(1.0_f32),
                                ..default()
                            },
                            BackgroundColor::default(),
                            BgRole(TokenColor::Line),
                        ),
                        (
                            Text::new(label),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole::micro(),
                        ),
                        (
                            Node {
                                flex_grow: 1.0_f32,
                                height: Val::Px(1.0_f32),
                                ..default()
                            },
                            BackgroundColor::default(),
                            BgRole(TokenColor::Line),
                        ),
                    ],
                ))
                .id();
        }
        parent
            .spawn((
                Node {
                    width: Val::Percent(100.0_f32),
                    height: Val::Px(1.0_f32),
                    ..default()
                },
                BackgroundColor::default(),
                BgRole(TokenColor::Line),
            ))
            .id()
    }
}
