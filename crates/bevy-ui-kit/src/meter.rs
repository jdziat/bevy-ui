//! Determinate and indeterminate progress / resource meter bars (e.g., VRAM/RAM/download gauges).

use bevy::prelude::*;
use bevy::ui::BorderRadius;

use crate::theme::{BgRole, FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, rgb};

/// Semantic fill tone for a [`UiMeter`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeterTone {
    #[default]
    Accent,
    Good,
    Warn,
    Danger,
}

impl MeterTone {
    pub const fn color(self) -> TokenColor {
        match self {
            MeterTone::Accent => TokenColor::Accent,
            MeterTone::Good => TokenColor::Done,
            MeterTone::Warn => TokenColor::Working,
            MeterTone::Danger => TokenColor::Danger,
        }
    }
}

/// Reactive meter state (update `fraction` in `0.0..=1.0` to animate live).
#[derive(Component, Clone, Copy, Debug)]
pub struct UiMeterState {
    pub fraction: f32,
    pub tone: MeterTone,
    pub indeterminate: bool,
}

#[derive(Component, Clone, Copy, Debug)]
struct MeterFill(Entity);

/// Horizontal progress / resource utilization bar with optional label and right-aligned value readout.
pub struct UiMeter {
    pub label: Option<String>,
    pub value_text: Option<String>,
    pub fraction: f32,
    pub tone: MeterTone,
    pub height: f32,
    pub indeterminate: bool,
}

impl UiMeter {
    pub fn new(fraction: f32) -> Self {
        Self {
            label: None,
            value_text: None,
            fraction: fraction.clamp(0.0_f32, 1.0_f32),
            tone: MeterTone::Accent,
            height: 6.0_f32,
            indeterminate: false,
        }
    }

    pub fn indeterminate() -> Self {
        Self {
            indeterminate: true,
            ..Self::new(0.35_f32)
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn value_text(mut self, text: impl Into<String>) -> Self {
        self.value_text = Some(text.into());
        self
    }

    pub fn tone(mut self, tone: MeterTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(3.0_f32);
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let mut ax = accesskit::Node::new(accesskit::Role::ProgressIndicator);
        if let Some(lbl) = &self.label {
            ax.set_label(lbl.clone());
        }
        if !self.indeterminate {
            ax.set_numeric_value((self.fraction * 100.0_f32) as f64);
            ax.set_min_numeric_value(0.0_f64);
            ax.set_max_numeric_value(100.0_f64);
        }

        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0_f32),
                ..default()
            },
            UiMeterState {
                fraction: self.fraction,
                tone: self.tone,
                indeterminate: self.indeterminate,
            },
            bevy::a11y::AccessibilityNode::from(ax),
        ));
        let meter_entity = cmd.id();
        let label = self.label;
        let value_text = self.value_text;
        let height = self.height;
        let pct = self.fraction * 100.0_f32;
        let tone = self.tone;
        cmd.with_children(|p| {
            if label.is_some() || value_text.is_some() {
                p.spawn(Node {
                    width: Val::Percent(100.0_f32),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    if let Some(l) = label {
                        row.spawn((
                            Text::new(l),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole::caption(),
                        ));
                    }
                    if let Some(v) = value_text {
                        row.spawn((
                            Text::new(v),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole {
                                color: TokenColor::Text,
                                size: TextSizeRole::Caption,
                                font: FontRole::Semibold,
                            },
                        ));
                    }
                });
            }
            p.spawn((
                Node {
                    width: Val::Percent(100.0_f32),
                    height: Val::Px(height),
                    border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                    overflow: Overflow::clip(),
                    position_type: PositionType::Relative,
                    ..default()
                },
                BackgroundColor::default(),
                BgRole(TokenColor::Input),
                children![(
                    MeterFill(meter_entity),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(0.0_f32),
                        width: Val::Percent(pct),
                        height: Val::Percent(100.0_f32),
                        border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                        ..default()
                    },
                    BackgroundColor::default(),
                    BgRole(tone.color()),
                )],
            ));
        });
        meter_entity
    }
}

/// Plugin updating [`UiMeter`] fill widths and indeterminate animation.
pub struct MeterPlugin;

impl Plugin for MeterPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, sync_meters);
    }
}

fn sync_meters(
    time: Option<Res<Time>>,
    theme: Res<UiTheme>,
    meters: Query<&UiMeterState>,
    mut fills: Query<(&MeterFill, &mut Node, &mut BackgroundColor)>,
) {
    let elapsed = time.map_or(0.0_f32, |t| t.elapsed_secs());
    let reduced = theme.reduced_motion();
    let t = theme.tokens();
    for (fill, mut node, mut bg) in &mut fills {
        let Ok(st) = meters.get(fill.0) else {
            continue;
        };
        bg.0 = match st.tone {
            MeterTone::Accent => rgb(t.accent),
            MeterTone::Good => rgb(t.done),
            MeterTone::Warn => rgb(t.working),
            MeterTone::Danger => rgb(t.blocked),
        };
        if st.indeterminate && !reduced {
            let phase = (elapsed * 0.75_f32) % 1.4_f32 - 0.35_f32;
            node.left = Val::Percent((phase * 100.0_f32).clamp(0.0_f32, 70.0_f32));
            node.width = Val::Percent(32.0_f32);
        } else {
            node.left = Val::Percent(0.0_f32);
            node.width = Val::Percent(st.fraction.clamp(0.0_f32, 1.0_f32) * 100.0_f32);
        }
    }
}
