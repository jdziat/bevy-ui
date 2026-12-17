//! Compact KPI / telemetry StatCard (label, prominent value, optional status chip and meter).

use bevy::prelude::*;

use crate::chip::{ChipKind, UiChip};
use crate::meter::{MeterTone, UiMeter};
use crate::theme::{FontRole, SurfaceKind, TextRole, TextSizeRole, TokenColor, surface_node};

/// KPI metric card built on [`SurfaceKind::Card`].
pub struct UiStatCard {
    pub label: String,
    pub value: String,
    pub detail: Option<String>,
    pub chip: Option<(ChipKind, String)>,
    pub meter: Option<(f32, MeterTone)>,
}

impl UiStatCard {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            detail: None,
            chip: None,
            meter: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn chip(mut self, kind: ChipKind, text: impl Into<String>) -> Self {
        self.chip = Some((kind, text.into()));
        self
    }

    pub fn meter(mut self, fraction: f32, tone: MeterTone) -> Self {
        self.meter = Some((fraction, tone));
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        parent
            .spawn(surface_node(
                SurfaceKind::Card,
                Node {
                    flex_grow: 1.0_f32,
                    min_width: Val::Px(150.0_f32),
                    padding: UiRect::all(Val::Px(12.0_f32)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0_f32),
                    border: UiRect::all(Val::Px(1.0_f32)),
                    ..default()
                },
            ))
            .with_children(|p| {
                p.spawn(Node {
                    width: Val::Percent(100.0_f32),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0_f32),
                    ..default()
                })
                .with_children(|top| {
                    top.spawn((
                        Text::new(self.label),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::micro(),
                    ));
                    if let Some((kind, text)) = self.chip {
                        UiChip::new(kind, text).dot().spawn_in(top);
                    }
                });

                p.spawn((
                    Text::new(self.value),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole {
                        color: TokenColor::Text,
                        size: TextSizeRole::Display,
                        font: FontRole::Semibold,
                    },
                ));

                if let Some(detail) = self.detail {
                    p.spawn((
                        Text::new(detail),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::caption(),
                    ));
                }

                if let Some((frac, tone)) = self.meter {
                    UiMeter::new(frac).tone(tone).spawn_in(p);
                }
            })
            .id()
    }
}
