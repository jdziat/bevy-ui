//! AccessKit accessibility helpers and live `ActionRequest` bridging for VoiceOver, Orca, and Narrator.

use accesskit::{Action, ActionData, Node as AxNode, Role, Toggled};
use bevy::a11y::{AccessibilityNode, ActionRequest};
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, SliderRange, SliderStep, SliderValue, ValueChange};

/// Build an [`AccessibilityNode`] with role and accessible name.
pub fn ax_node(role: Role, label: impl Into<String>) -> AccessibilityNode {
    let mut node = AxNode::new(role);
    let label = label.into();
    if !label.is_empty() {
        node.set_label(label);
    }
    AccessibilityNode::from(node)
}

/// Build an [`AccessibilityNode`] for an overlay root that blocks the content behind it, so
/// screen readers keep their virtual cursor inside the overlay.
pub fn ax_modal(role: Role, label: impl Into<String>) -> AccessibilityNode {
    let mut node = ax_node(role, label);
    node.set_modal();
    node
}

/// Build an interactive button [`AccessibilityNode`] supporting `Action::Click` and `Action::Focus`.
pub fn ax_button(label: impl Into<String>) -> AccessibilityNode {
    let mut node = AxNode::new(Role::Button);
    node.set_label(label.into());
    node.add_action(Action::Click);
    node.add_action(Action::Focus);
    AccessibilityNode::from(node)
}

/// Build a selectable row of a list box: a named `ListBoxOption` with Click and Focus, whose `selected` flag the
/// owning widget keeps current.
pub fn ax_option(label: impl Into<String>, selected: bool) -> AccessibilityNode {
    let mut node = AxNode::new(Role::ListBoxOption);
    node.set_label(label.into());
    node.set_selected(selected);
    node.add_action(Action::Click);
    node.add_action(Action::Focus);
    AccessibilityNode::from(node)
}

/// Build an interactive toggle/switch [`AccessibilityNode`].
pub fn ax_switch(label: impl Into<String>, checked: bool) -> AccessibilityNode {
    let mut node = AxNode::new(Role::Switch);
    node.set_label(label.into());
    node.set_toggled(if checked {
        Toggled::True
    } else {
        Toggled::False
    });
    node.add_action(Action::Click);
    node.add_action(Action::Focus);
    AccessibilityNode::from(node)
}

/// Build an interactive checkbox [`AccessibilityNode`].
pub fn ax_checkbox(label: impl Into<String>, checked: bool) -> AccessibilityNode {
    let mut node = AxNode::new(Role::CheckBox);
    node.set_label(label.into());
    node.set_toggled(if checked {
        Toggled::True
    } else {
        Toggled::False
    });
    node.add_action(Action::Click);
    node.add_action(Action::Focus);
    AccessibilityNode::from(node)
}

/// Build a slider [`AccessibilityNode`].
pub fn ax_slider(label: impl Into<String>, value: f32, min: f32, max: f32) -> AccessibilityNode {
    let mut node = AxNode::new(Role::Slider);
    node.set_label(label.into());
    node.set_numeric_value(value as f64);
    node.set_min_numeric_value(min as f64);
    node.set_max_numeric_value(max as f64);
    node.add_action(Action::Focus);
    node.add_action(Action::Increment);
    node.add_action(Action::Decrement);
    node.add_action(Action::SetValue);
    AccessibilityNode::from(node)
}

/// Build a text input [`AccessibilityNode`].
pub fn ax_text_input(label: impl Into<String>, value: &str, multiline: bool) -> AccessibilityNode {
    let mut node = AxNode::new(if multiline {
        Role::MultilineTextInput
    } else {
        Role::TextInput
    });
    let label = label.into();
    if !label.is_empty() {
        node.set_label(label);
    }
    node.set_value(value.to_string());
    node.add_action(Action::Focus);
    node.add_action(Action::SetValue);
    AccessibilityNode::from(node)
}

/// Plugin bridging incoming OS assistive-technology [`ActionRequest`]s into Bevy UI widget events.
pub struct A11yBridgePlugin;

impl Plugin for A11yBridgePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ActionRequest>()
            .add_systems(Update, dispatch_a11y_actions)
            .add_systems(PostUpdate, sync_disabled_accessibility);
    }
}

/// Mirror `InteractionDisabled` into the AccessKit node, so VoiceOver, Orca and Narrator announce a
/// disabled control as disabled. Dispatch already drops the actions of disabled entities.
fn sync_disabled_accessibility(
    mut nodes: Query<(&mut AccessibilityNode, Has<bevy::ui::InteractionDisabled>)>,
) {
    for (mut ax, disabled) in &mut nodes {
        if ax.is_disabled() != disabled {
            if disabled {
                ax.set_disabled();
            } else {
                ax.clear_disabled();
            }
        }
    }
}

/// Routes AccessKit `ActionRequest`s (from VoiceOver / Orca / Narrator) to the target entity.
#[allow(clippy::too_many_arguments)]
fn dispatch_a11y_actions(
    mut requests: MessageReader<ActionRequest>,
    mut commands: Commands,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
    disabled: Query<&bevy::ui::InteractionDisabled>,
    nodes: Query<&AccessibilityNode>,
    sliders: Query<(&SliderValue, &SliderRange, Option<&SliderStep>)>,
    mut steppers: Query<&mut crate::slider::UiStepperState>,
    checked: Query<Has<bevy::ui::Checked>, With<bevy::ui_widgets::Checkbox>>,
) {
    for req in requests.read() {
        let Some(entity) = Entity::try_from_bits(req.0.target.0) else {
            continue;
        };
        if disabled.contains(entity) || nodes.get(entity).is_ok_and(|node| node.is_hidden()) {
            continue;
        }
        match req.0.action {
            Action::Expand | Action::Collapse => {
                if nodes.get(entity).is_ok_and(|node| {
                    node.role() == Role::TreeItem && node.supports_action(req.0.action)
                }) {
                    commands.trigger(crate::list::SetTreeExpanded {
                        entity,
                        expanded: req.0.action == Action::Expand,
                    });
                }
            }
            Action::Focus => {
                focus.set(entity);
                focus_visible.0 = true;
            }
            Action::Click => {
                if let Ok(is_checked) = checked.get(entity) {
                    commands.trigger(ValueChange {
                        source: entity,
                        value: !is_checked,
                    });
                } else {
                    commands.trigger(Activate { entity });
                }
            }
            Action::Increment => {
                if let Ok((val, range, step)) = sliders.get(entity) {
                    let s = step.map_or(1.0_f32, |s| s.0);
                    let next = (val.0 + s).clamp(range.start(), range.end());
                    commands.trigger(ValueChange {
                        source: entity,
                        value: next,
                    });
                } else if let Ok(mut st) = steppers.get_mut(entity) {
                    let next = (st.value + st.step).clamp(st.min, st.max);
                    if (next - st.value).abs() > 1e-6_f32 {
                        st.value = next;
                        commands.trigger(ValueChange {
                            source: entity,
                            value: next,
                        });
                    }
                }
            }
            Action::Decrement => {
                if let Ok((val, range, step)) = sliders.get(entity) {
                    let s = step.map_or(1.0_f32, |s| s.0);
                    let next = (val.0 - s).clamp(range.start(), range.end());
                    commands.trigger(ValueChange {
                        source: entity,
                        value: next,
                    });
                } else if let Ok(mut st) = steppers.get_mut(entity) {
                    let next = (st.value - st.step).clamp(st.min, st.max);
                    if (next - st.value).abs() > 1e-6_f32 {
                        st.value = next;
                        commands.trigger(ValueChange {
                            source: entity,
                            value: next,
                        });
                    }
                }
            }
            Action::SetValue => {
                if let Some(ActionData::NumericValue(n)) = &req.0.data {
                    if let Ok((_, range, _)) = sliders.get(entity) {
                        let next = (*n as f32).clamp(range.start(), range.end());
                        commands.trigger(ValueChange {
                            source: entity,
                            value: next,
                        });
                    } else if let Ok(mut st) = steppers.get_mut(entity) {
                        let next = (*n as f32).clamp(st.min, st.max);
                        if (next - st.value).abs() > 1e-6_f32 {
                            st.value = next;
                            commands.trigger(ValueChange {
                                source: entity,
                                value: next,
                            });
                        }
                    }
                } else if let Some(ActionData::Value(text)) = &req.0.data {
                    commands.trigger(ValueChange {
                        source: entity,
                        value: text.to_string(),
                    });
                }
            }
            _ => {}
        }
    }
}
