//! Native Bevy 0.18 Slider (wrapping `bevy_ui_widgets::Slider`) and numeric Stepper controls,
//! with OS-authentic thumb contrast, shadow, Windows Fluent inner dot, and per-OS stepper chrome.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, BoxShadow, InteractionDisabled, ShadowStyle};
use bevy::ui_widgets::{
    Activate, Button as CoreButton, Slider as CoreSlider, SliderRange, SliderStep, SliderThumb,
    SliderValue, TrackClick, ValueChange,
};
use bevy_ui_core::tokens::Scheme;

use crate::a11y::{ax_button, ax_slider};
use crate::controls::{fg_wash, windows_control_edge};
use crate::focus::FocusRing;
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, lerp_rgb, rgb};

#[derive(Component, Clone, Copy, Debug)]
pub struct UiSliderFill;

#[derive(Component, Clone, Copy, Debug)]
pub struct UiSliderThumbNode;

#[derive(Component, Clone, Copy, Debug)]
struct UiSliderThumbCore;

#[derive(Component, Clone, Copy, Debug)]
struct UiSliderTrackNode;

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
                UiSliderTrackNode,
                Node {
                    width: Val::Percent(100.0_f32),
                    height: Val::Px(5.0_f32),
                    border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor::default(),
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
            // Thumb with crisp contrasting edge, elevation shadow, and Fluent inner dot.
            p.spawn((
                SliderThumb,
                UiSliderThumbNode,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(0.0_f32),
                    margin: UiRect::left(Val::Px(-9.0_f32)),
                    width: Val::Px(18.0_f32),
                    height: Val::Px(18.0_f32),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.0_f32)),
                    border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                    ..default()
                },
                BackgroundColor(Color::WHITE),
                BorderColor::default(),
                BoxShadow::default(),
                children![(
                    UiSliderThumbCore,
                    Node {
                        width: Val::Px(10.0_f32),
                        height: Val::Px(10.0_f32),
                        border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                        ..default()
                    },
                    BackgroundColor::default(),
                    Visibility::Hidden,
                )],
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
                min_height: Val::Px(30.0_f32),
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
            BoxShadow::default(),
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
                    width: Val::Px(26.0_f32),
                    height: Val::Px(26.0_f32),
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
                    width: Val::Px(26.0_f32),
                    height: Val::Px(26.0_f32),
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
        app.add_observer(on_stepper_btn).add_systems(
            PostUpdate,
            (sync_slider_visuals, sync_stepper_visuals).in_set(crate::UiStyleSet),
        );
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

type SliderThumbMut<'a> = (
    &'a Children,
    &'a mut Node,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut BoxShadow,
);

type SliderTrackMut<'a> = (&'a Children, &'a mut Node, &'a mut BackgroundColor);

#[allow(clippy::type_complexity)]
fn sync_slider_visuals(
    theme: Res<UiTheme>,
    mut sliders: Query<(
        Ref<SliderValue>,
        Ref<SliderRange>,
        Ref<Hovered>,
        &Children,
        &mut bevy::a11y::AccessibilityNode,
    )>,
    mut tracks: Query<
        SliderTrackMut<'_>,
        (
            With<UiSliderTrackNode>,
            Without<UiSliderThumbNode>,
            Without<UiSliderThumbCore>,
        ),
    >,
    mut fills: Query<
        &mut Node,
        (
            With<UiSliderFill>,
            Without<UiSliderThumbNode>,
            Without<UiSliderTrackNode>,
            Without<UiSliderThumbCore>,
        ),
    >,
    mut thumbs: Query<
        SliderThumbMut<'_>,
        (
            With<UiSliderThumbNode>,
            Without<UiSliderTrackNode>,
            Without<UiSliderThumbCore>,
        ),
    >,
    mut cores: Query<
        (&mut Node, &mut BackgroundColor, &mut Visibility),
        (
            With<UiSliderThumbCore>,
            Without<UiSliderThumbNode>,
            Without<UiSliderTrackNode>,
        ),
    >,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    let dark = t.scheme != Scheme::Light;
    let track_bg = if dark {
        lerp_rgb(t.panel_top, [255, 255, 255], 0.14_f32)
    } else {
        lerp_rgb(t.panel_top, [0, 0, 0], 0.14_f32)
    };
    let thumb_border = if dark {
        Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.25_f32)
    } else {
        Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.22_f32)
    };

    for (val, range, hovered, children, mut ax) in &mut sliders {
        if !theme_changed && !val.is_changed() && !range.is_changed() && !hovered.is_changed() {
            continue;
        }
        if val.is_changed() {
            ax.set_numeric_value(val.0 as f64);
        }
        let span = (range.end() - range.start()).max(1e-6_f32);
        let pct = (((val.0 - range.start()) / span) * 100.0_f32).clamp(0.0_f32, 100.0_f32);
        for child in children.iter() {
            if let Ok((thumb_children, mut thumb_node, mut thumb_bg, mut border, mut shadow)) =
                thumbs.get_mut(child)
            {
                let size = if t.gnome_flat || t.windows_fluent {
                    20.0_f32
                } else {
                    18.0_f32
                };
                if thumb_node.width != Val::Px(size) {
                    thumb_node.width = Val::Px(size);
                }
                if thumb_node.height != Val::Px(size) {
                    thumb_node.height = Val::Px(size);
                }
                let margin = UiRect::left(Val::Px(-size * 0.5_f32));
                if thumb_node.margin != margin {
                    thumb_node.margin = margin;
                }
                if thumb_node.left != Val::Percent(pct) {
                    thumb_node.left = Val::Percent(pct);
                }

                thumb_bg.0 = if t.windows_fluent && dark {
                    rgb([0x45, 0x45, 0x45])
                } else {
                    Color::WHITE
                };
                *border = BorderColor::all(if t.kde_flat {
                    rgb(t.accent)
                } else {
                    thumb_border
                });
                let want_shadow = BoxShadow(vec![ShadowStyle {
                    color: Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, if dark { 0.35 } else { 0.22 }),
                    x_offset: Val::Px(0.0_f32),
                    y_offset: Val::Px(1.5_f32),
                    spread_radius: Val::Px(0.0_f32),
                    blur_radius: Val::Px(4.0_f32),
                }]);
                if *shadow != want_shadow {
                    *shadow = want_shadow;
                }

                // Windows 11 Fluent inner accent circle (grows subtly on hover).
                for tc in thumb_children.iter() {
                    if let Ok((mut cn, mut cbg, mut cvis)) = cores.get_mut(tc) {
                        if t.windows_fluent {
                            let d = if hovered.get() { 12.0_f32 } else { 10.0_f32 };
                            if cn.width != Val::Px(d) {
                                cn.width = Val::Px(d);
                            }
                            if cn.height != Val::Px(d) {
                                cn.height = Val::Px(d);
                            }
                            cbg.0 = rgb(t.accent);
                            *cvis = Visibility::Inherited;
                        } else if *cvis != Visibility::Hidden {
                            *cvis = Visibility::Hidden;
                        }
                    }
                }
            } else if let Ok((track_children, mut track_node, mut tbg)) = tracks.get_mut(child) {
                let th = Val::Px(if t.is_macos_family() {
                    4.0_f32
                } else {
                    5.0_f32
                });
                if track_node.height != th {
                    track_node.height = th;
                }
                tbg.0 = rgb(track_bg);
                for tc in track_children.iter() {
                    if let Ok(mut fill_node) = fills.get_mut(tc)
                        && fill_node.width != Val::Percent(pct)
                    {
                        fill_node.width = Val::Percent(pct);
                    }
                }
            }
        }
    }
}

type StepperContainerMut<'a> = (
    Ref<'a, UiStepperState>,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut Node,
    Option<&'a mut BoxShadow>,
    &'a mut bevy::a11y::AccessibilityNode,
);

type StepperBtnQuery<'a> = (Ref<'a, Hovered>, &'a mut BackgroundColor);
type StepperBtnFilter = (With<StepperBtn>, Without<UiStepperState>);

fn sync_stepper_visuals(
    theme: Res<UiTheme>,
    mut steppers: Query<StepperContainerMut<'_>, Without<StepperBtn>>,
    readouts: Query<(&StepperReadout, &Children)>,
    mut texts: Query<&mut Text>,
    mut btns: Query<StepperBtnQuery<'_>, StepperBtnFilter>,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    let dark = t.scheme != Scheme::Light;
    for (st, mut bg, mut border, mut node, shadow, mut ax) in &mut steppers {
        if !theme_changed && !st.is_changed() {
            continue;
        }
        if st.is_changed() {
            ax.set_numeric_value(st.value as f64);
        }
        if t.gnome_flat {
            bg.0 = rgb(fg_wash(t, t.app_bg, 0.10_f32));
            *border = BorderColor::all(Color::NONE);
            if node.border != UiRect::ZERO {
                node.border = UiRect::ZERO;
            }
            let rad = BorderRadius::all(Val::Px(9.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            if let Some(mut sh) = shadow {
                sh.0.clear();
            }
        } else if t.windows_fluent {
            bg.0 = rgb(t.input);
            *border = BorderColor::all(rgb(windows_control_edge(t)));
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            let rad = BorderRadius::all(Val::Px(4.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            if let Some(mut sh) = shadow {
                sh.0.clear();
            }
        } else if t.kde_flat {
            bg.0 = rgb(t.input);
            *border = BorderColor::all(rgb(t.line));
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            let rad = BorderRadius::all(Val::Px(5.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            if let Some(mut sh) = shadow {
                sh.0.clear();
            }
        } else {
            // AppKit NSStepper + numeric readout: crisp white in Light, graphite in Dark, hairline & shadow.
            bg.0 = if dark {
                Color::srgb_u8(0x3c, 0x3c, 0x40)
            } else {
                Color::WHITE
            };
            *border = BorderColor::all(if dark {
                Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.13_f32)
            } else {
                Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.14_f32)
            });
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            let rad =
                BorderRadius::all(Val::Px(if t.glass_material { 999.0_f32 } else { 6.0_f32 }));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            if let Some(mut sh) = shadow {
                let want = BoxShadow(vec![ShadowStyle {
                    color: Color::srgba(
                        0.0_f32,
                        0.0_f32,
                        0.0_f32,
                        if dark { 0.24_f32 } else { 0.11_f32 },
                    ),
                    x_offset: Val::Px(0.0_f32),
                    y_offset: Val::Px(0.75_f32),
                    spread_radius: Val::Px(0.0_f32),
                    blur_radius: Val::Px(1.75_f32),
                }]);
                if *sh != want {
                    *sh = want;
                }
            }
        }
    }
    for (readout, children) in &readouts {
        if let Ok((st, ..)) = steppers.get(readout.0)
            && st.is_changed()
        {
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
        if !theme_changed && !hovered.is_changed() {
            continue;
        }
        bg.0 = if hovered.get() {
            rgb(t.hover)
        } else {
            Color::NONE
        };
    }
}
