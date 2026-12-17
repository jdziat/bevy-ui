//! Native Bevy 0.18 Slider (wrapping `bevy_ui_widgets::Slider`) and numeric Stepper controls.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, InteractionDisabled};
use bevy::ui_widgets::{
    Activate, Button as CoreButton, Slider as CoreSlider, SliderRange, SliderStep, SliderThumb,
    SliderValue, TrackClick, ValueChange,
};

use crate::a11y::{ax_button, ax_slider};
use crate::focus::FocusRing;
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, rgb, rim_color};

#[derive(Component, Clone, Copy, Debug)]
pub struct UiSliderFill;

#[derive(Component, Clone, Copy, Debug)]
pub struct UiSliderThumbNode;

/// Continuous or stepped slider wrapping `bevy_ui_widgets::Slider`.
/// Emits [`ValueChange<f32>`] on drag, track click, arrow keys, and AccessKit Increment/Decrement.
#[derive(Clone, Debug)]
pub struct UiSlider {
    pub label: String,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub disabled: bool,
}

impl UiSlider {
    pub fn new(label: impl Into<String>, value: f32, min: f32, max: f32) -> Self {
        Self {
            label: label.into(),
            value: value.clamp(min, max),
            min,
            max,
            step: ((max - min) / 20.0_f32).max(0.01_f32),
            disabled: false,
        }
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = step.max(1e-4_f32);
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                min_height: Val::Px(26.0_f32),
                align_items: AlignItems::Center,
                position_type: PositionType::Relative,
                ..default()
            },
            CoreSlider {
                track_click: TrackClick::Snap,
            },
            SliderValue(self.value),
            SliderRange::new(self.min, self.max),
            SliderStep(self.step),
            Hovered::default(),
            TabIndex(0),
            FocusRing::new(),
            ax_slider(&self.label, self.value, self.min, self.max),
        ));
        if self.disabled {
            cmd.insert(InteractionDisabled);
        }
        cmd.with_children(|p| {
            // Track background
            p.spawn((
                Node {
                    width: Val::Percent(100.0_f32),
                    height: Val::Px(6.0_f32),
                    border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor::default(),
                crate::theme::BgRole(TokenColor::Input),
                children![(
                    UiSliderFill,
                    Node {
                        width: Val::Percent(0.0_f32),
                        height: Val::Percent(100.0_f32),
                        border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                        ..default()
                    },
                    BackgroundColor::default(),
                    crate::theme::BgRole(TokenColor::Accent),
                )],
            ));
            // Thumb
            p.spawn((
                SliderThumb,
                UiSliderThumbNode,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(0.0_f32),
                    margin: UiRect::left(Val::Px(-9.0_f32)),
                    width: Val::Px(18.0_f32),
                    height: Val::Px(18.0_f32),
                    border: UiRect::all(Val::Px(1.0_f32)),
                    border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                    ..default()
                },
                BackgroundColor(Color::WHITE),
                BorderColor::default(),
            ));
        });
        cmd.id()
    }
}

/// Numeric stepper state component (`-` / value / `+`).
#[derive(Component, Clone, Copy, Debug)]
pub struct UiStepperState {
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub decimals: usize,
}

#[derive(Component, Clone, Copy, Debug)]
struct StepperBtn {
    stepper: Entity,
    delta: f32,
}

#[derive(Component, Clone, Copy, Debug)]
struct StepperReadout(Entity);

/// Numeric stepper control emitting [`ValueChange<f32>`] on the stepper entity.
pub struct UiStepper {
    pub label: String,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub decimals: usize,
}

impl UiStepper {
    pub fn new(label: impl Into<String>, value: f32, min: f32, max: f32, step: f32) -> Self {
        Self {
            label: label.into(),
            value: value.clamp(min, max),
            min,
            max,
            step,
            decimals: 0,
        }
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let mut cmd = parent.spawn((
            Node {
                min_height: Val::Px(28.0_f32),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(4.0_f32),
                padding: UiRect::all(Val::Px(2.0_f32)),
                border: UiRect::all(Val::Px(1.0_f32)),
                border_radius: BorderRadius::all(Val::Px(7.0_f32)),
                ..default()
            },
            BackgroundColor::default(),
            BorderColor::default(),
            crate::theme::BgRole(TokenColor::Input),
            crate::theme::BorderRole(TokenColor::Border),
            UiStepperState {
                value: self.value,
                min: self.min,
                max: self.max,
                step: self.step,
                decimals: self.decimals,
            },
            ax_slider(&self.label, self.value, self.min, self.max),
        ));
        let stepper = cmd.id();
        let initial = format!("{:.*}", self.decimals, self.value);
        let dec_label = format!("Decrease {}", self.label);
        let inc_label = format!("Increase {}", self.label);
        cmd.with_children(|p| {
            p.spawn((
                Node {
                    width: Val::Px(24.0_f32),
                    height: Val::Px(24.0_f32),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(5.0_f32)),
                    ..default()
                },
                CoreButton,
                StepperBtn {
                    stepper,
                    delta: -1.0_f32,
                },
                Hovered::default(),
                TabIndex(0),
                FocusRing::inset(),
                ax_button(dec_label),
                BackgroundColor::default(),
                children![icon_node(Icon::Minus, EM_SMALL, TokenColor::Text)],
            ));
            p.spawn((
                StepperReadout(stepper),
                Node {
                    min_width: Val::Px(42.0_f32),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![(
                    Text::new(initial),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole {
                        color: TokenColor::Text,
                        size: TextSizeRole::Body,
                        font: FontRole::Semibold,
                    },
                )],
            ));
            p.spawn((
                Node {
                    width: Val::Px(24.0_f32),
                    height: Val::Px(24.0_f32),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(5.0_f32)),
                    ..default()
                },
                CoreButton,
                StepperBtn {
                    stepper,
                    delta: 1.0_f32,
                },
                Hovered::default(),
                TabIndex(0),
                FocusRing::inset(),
                ax_button(inc_label),
                BackgroundColor::default(),
                children![icon_node(Icon::Plus, EM_SMALL, TokenColor::Text)],
            ));
        });
        stepper
    }
}

/// Plugin updating slider visual thumb/fill positions and handling stepper increments.
pub struct SliderStylePlugin;

impl Plugin for SliderStylePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_stepper_btn)
            .add_systems(PostUpdate, (sync_slider_visuals, sync_stepper_visuals));
    }
}

fn on_stepper_btn(
    activate: On<Activate>,
    btns: Query<&StepperBtn>,
    mut steppers: Query<&mut UiStepperState>,
    mut commands: Commands,
) {
    let Ok(btn) = btns.get(activate.entity) else {
        return;
    };
    let Ok(mut st) = steppers.get_mut(btn.stepper) else {
        return;
    };
    let next = (st.value + st.step * btn.delta).clamp(st.min, st.max);
    if (next - st.value).abs() > 1e-6_f32 {
        st.value = next;
        commands.trigger(ValueChange {
            source: btn.stepper,
            value: next,
        });
    }
}

fn sync_slider_visuals(
    theme: Res<UiTheme>,
    sliders: Query<(&SliderValue, &SliderRange, &Children)>,
    tracks: Query<&Children, Without<SliderValue>>,
    mut fills: Query<&mut Node, (With<UiSliderFill>, Without<UiSliderThumbNode>)>,
    mut thumbs: Query<(&mut Node, &mut BorderColor), With<UiSliderThumbNode>>,
) {
    let t = theme.tokens();
    for (val, range, children) in &sliders {
        let span = (range.end() - range.start()).max(1e-6_f32);
        let pct = (((val.0 - range.start()) / span) * 100.0_f32).clamp(0.0_f32, 100.0_f32);
        for child in children.iter() {
            if let Ok((mut thumb_node, mut border)) = thumbs.get_mut(child) {
                thumb_node.left = Val::Percent(pct);
                *border = BorderColor::all(rim_color(t));
            } else if let Ok(track_children) = tracks.get(child) {
                for tc in track_children.iter() {
                    if let Ok(mut fill_node) = fills.get_mut(tc) {
                        fill_node.width = Val::Percent(pct);
                    }
                }
            }
        }
    }
}

fn sync_stepper_visuals(
    theme: Res<UiTheme>,
    steppers: Query<&UiStepperState>,
    readouts: Query<(&StepperReadout, &Children)>,
    mut texts: Query<&mut Text>,
    mut btns: Query<(&Hovered, &mut BackgroundColor), With<StepperBtn>>,
) {
    let t = theme.tokens();
    for (readout, children) in &readouts {
        if let Ok(st) = steppers.get(readout.0) {
            for child in children.iter() {
                if let Ok(mut txt) = texts.get_mut(child) {
                    let formatted = format!("{:.*}", st.decimals, st.value);
                    if txt.0 != formatted {
                        txt.0 = formatted;
                    }
                }
            }
        }
    }
    for (hovered, mut bg) in &mut btns {
        bg.0 = if hovered.get() {
            rgb(t.hover)
        } else {
            Color::NONE
        };
    }
}
