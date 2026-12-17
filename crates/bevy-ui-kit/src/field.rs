//! Native Bevy 0.18 text input (`UiTextField` and `UiTextArea`) with caret, keyboard editing,
//! IME composition, clipboard (`arboard`), error/helper states, and AccessKit `TextInput`.

use bevy::a11y::AccessibilityNode;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::events::{Pointer, Press};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, InteractionDisabled};
use bevy::ui_widgets::ValueChange;
use bevy::window::Ime;

use crate::a11y::ax_text_input;
use crate::focus::FocusRing;
use crate::theme::{FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, rgb};

/// Event emitted when `Enter` is pressed in a single-line [`UiTextField`].
#[derive(EntityEvent, Clone, Debug)]
pub struct TextFieldSubmit {
    pub entity: Entity,
    pub value: String,
}

/// Live state of a [`UiTextField`] or [`UiTextArea`].
#[derive(Component, Clone, Debug)]
pub struct UiTextFieldState {
    pub value: String,
    pub placeholder: String,
    pub cursor: usize,
    pub multiline: bool,
    pub error: Option<String>,
    pub preedit: Option<String>,
}

impl UiTextFieldState {
    pub fn insert_str(&mut self, s: &str) {
        let idx = self.clamped_cursor();
        self.value.insert_str(idx, s);
        self.cursor = idx + s.len();
    }

    pub fn backspace(&mut self) -> bool {
        let idx = self.clamped_cursor();
        if idx == 0 {
            return false;
        }
        let prev = prev_char_boundary(&self.value, idx);
        self.value.replace_range(prev..idx, "");
        self.cursor = prev;
        true
    }

    pub fn delete_forward(&mut self) -> bool {
        let idx = self.clamped_cursor();
        if idx >= self.value.len() {
            return false;
        }
        let next = next_char_boundary(&self.value, idx);
        self.value.replace_range(idx..next, "");
        true
    }

    pub fn move_left(&mut self) {
        let idx = self.clamped_cursor();
        self.cursor = prev_char_boundary(&self.value, idx);
    }

    pub fn move_right(&mut self) {
        let idx = self.clamped_cursor();
        self.cursor = next_char_boundary(&self.value, idx);
    }

    pub fn move_home(&mut self) {
        self.cursor = 0;
    }

    pub fn move_end(&mut self) {
        self.cursor = self.value.len();
    }

    pub fn clear(&mut self) {
        self.value.clear();
        self.cursor = 0;
    }

    fn clamped_cursor(&self) -> usize {
        let mut idx = self.cursor.min(self.value.len());
        while idx > 0 && !self.value.is_char_boundary(idx) {
            idx -= 1;
        }
        idx
    }

    /// Rendered text string (with visual caret bar when focused, or placeholder when empty).
    pub fn display_text(&self, focused: bool) -> (String, bool) {
        if self.value.is_empty() && self.preedit.is_none() && !focused {
            return (self.placeholder.clone(), true);
        }
        let idx = self.clamped_cursor();
        let mut out = String::with_capacity(self.value.len() + 8);
        out.push_str(&self.value[..idx]);
        if let Some(pre) = &self.preedit {
            out.push_str(pre);
        }
        if focused {
            out.push('\u{258F}');
        }
        out.push_str(&self.value[idx..]);
        (out, false)
    }
}

fn prev_char_boundary(s: &str, idx: usize) -> usize {
    s[..idx].char_indices().next_back().map_or(0, |(i, _)| i)
}

fn next_char_boundary(s: &str, idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    s[idx..]
        .chars()
        .next()
        .map_or(s.len(), |c| idx + c.len_utf8())
}

#[derive(Component, Clone, Copy, Debug)]
struct TextFieldDisplay(Entity);

/// Native single-line or multi-line text input builder.
#[derive(Clone, Debug)]
pub struct UiTextField {
    pub label: String,
    pub value: String,
    pub placeholder: String,
    pub multiline: bool,
    pub min_height: f32,
    pub error: Option<String>,
    pub disabled: bool,
}

impl UiTextField {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: String::new(),
            placeholder: String::new(),
            multiline: false,
            min_height: 32.0_f32,
            error: None,
            disabled: false,
        }
    }

    pub fn multiline(label: impl Into<String>, min_height: f32) -> Self {
        Self {
            multiline: true,
            min_height: min_height.max(64.0_f32),
            ..Self::new(label)
        }
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn error(mut self, err: Option<String>) -> Self {
        self.error = err;
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let cursor = self.value.len();
        let state = UiTextFieldState {
            value: self.value.clone(),
            placeholder: self.placeholder.clone(),
            cursor,
            multiline: self.multiline,
            error: self.error.clone(),
            preedit: None,
        };
        let (initial_text, is_placeholder) = state.display_text(false);

        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                min_height: Val::Px(self.min_height.max(28.0_f32)),
                padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(6.0_f32)),
                align_items: if self.multiline {
                    AlignItems::FlexStart
                } else {
                    AlignItems::Center
                },
                border: UiRect::all(Val::Px(1.0_f32)),
                border_radius: BorderRadius::all(Val::Px(6.0_f32)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor::default(),
            BorderColor::default(),
            Hovered::default(),
            TabIndex(0),
            FocusRing::new(),
            ax_text_input(&self.label, &self.value, self.multiline),
            state,
        ));
        if self.disabled {
            cmd.insert(InteractionDisabled);
        }
        let field_entity = cmd.id();
        cmd.with_children(|p| {
            p.spawn((
                TextFieldDisplay(field_entity),
                Text::new(initial_text),
                TextFont::default(),
                TextColor::WHITE,
                TextRole {
                    color: if is_placeholder {
                        TokenColor::TextTertiary
                    } else {
                        TokenColor::Text
                    },
                    size: TextSizeRole::Body,
                    font: FontRole::Ui,
                },
            ));
        });
        field_entity
    }
}

/// Plugin handling focus, keyboard editing, clipboard, IME, and reactive visuals for [`UiTextField`].
pub struct TextFieldPlugin;

impl Plugin for TextFieldPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<KeyboardInput>()
            .add_message::<Ime>()
            .add_observer(on_field_pointer_press)
            .add_observer(on_field_a11y_set_value)
            .add_systems(Update, (handle_field_keyboard, handle_field_ime))
            .add_systems(PostUpdate, sync_field_visuals);
    }
}

fn on_field_pointer_press(
    mut press: On<Pointer<Press>>,
    fields: Query<Has<InteractionDisabled>, With<UiTextFieldState>>,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
) {
    if let Ok(disabled) = fields.get(press.entity)
        && !disabled
    {
        press.propagate(false);
        focus.set(press.entity);
        focus_visible.0 = true;
    }
}

fn on_field_a11y_set_value(
    change: On<ValueChange<String>>,
    mut fields: Query<&mut UiTextFieldState>,
) {
    if let Ok(mut st) = fields.get_mut(change.source)
        && st.value != change.value
    {
        st.value = change.value.clone();
        st.cursor = st.value.len();
    }
}

fn handle_field_keyboard(
    mut key_events: MessageReader<KeyboardInput>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    focus: Res<InputFocus>,
    mut fields: Query<(&mut UiTextFieldState, Has<InteractionDisabled>)>,
    mut commands: Commands,
) {
    let Some(entity) = focus.0 else { return };
    let Ok((mut st, disabled)) = fields.get_mut(entity) else {
        return;
    };
    if disabled {
        return;
    }
    let cmd_mod = keys.as_ref().is_some_and(|k| {
        if cfg!(target_os = "macos") {
            k.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight])
        } else {
            k.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
        }
    });

    let mut changed = false;
    for ev in key_events.read() {
        if ev.state != ButtonState::Pressed {
            continue;
        }
        if cmd_mod {
            match ev.key_code {
                KeyCode::KeyV => {
                    if let Ok(mut cb) = arboard::Clipboard::new()
                        && let Ok(text) = cb.get_text()
                    {
                        let clean = if st.multiline {
                            text
                        } else {
                            text.replace(['\r', '\n'], " ")
                        };
                        st.insert_str(&clean);
                        changed = true;
                    }
                    continue;
                }
                KeyCode::KeyC => {
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        let _ = cb.set_text(st.value.clone());
                    }
                    continue;
                }
                KeyCode::KeyX => {
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        let _ = cb.set_text(st.value.clone());
                    }
                    if !st.value.is_empty() {
                        st.clear();
                        changed = true;
                    }
                    continue;
                }
                KeyCode::KeyA => {
                    st.move_end();
                    continue;
                }
                _ => {}
            }
        }

        match &ev.logical_key {
            Key::Backspace => {
                changed |= st.backspace();
            }
            Key::Delete => {
                changed |= st.delete_forward();
            }
            Key::ArrowLeft => st.move_left(),
            Key::ArrowRight => st.move_right(),
            Key::Home => st.move_home(),
            Key::End => st.move_end(),
            Key::Enter => {
                if st.multiline {
                    st.insert_str("\n");
                    changed = true;
                } else {
                    commands.trigger(TextFieldSubmit {
                        entity,
                        value: st.value.clone(),
                    });
                }
            }
            Key::Space => {
                st.insert_str(" ");
                changed = true;
            }
            Key::Character(text) if !cmd_mod => {
                let s = text.as_str();
                if !s.chars().all(char::is_control) {
                    st.insert_str(s);
                    changed = true;
                }
            }
            _ => {}
        }
    }

    if changed {
        commands.trigger(ValueChange {
            source: entity,
            value: st.value.clone(),
        });
    }
}

fn handle_field_ime(
    mut ime_events: MessageReader<Ime>,
    focus: Res<InputFocus>,
    mut fields: Query<(&mut UiTextFieldState, Has<InteractionDisabled>)>,
    mut commands: Commands,
) {
    let Some(entity) = focus.0 else { return };
    let Ok((mut st, disabled)) = fields.get_mut(entity) else {
        return;
    };
    if disabled {
        return;
    }
    for ev in ime_events.read() {
        match ev {
            Ime::Preedit { value, .. } => {
                st.preedit = if value.is_empty() {
                    None
                } else {
                    Some(value.clone())
                };
            }
            Ime::Commit { value, .. } => {
                st.preedit = None;
                st.insert_str(value);
                commands.trigger(ValueChange {
                    source: entity,
                    value: st.value.clone(),
                });
            }
            Ime::Disabled { .. } => {
                st.preedit = None;
            }
            Ime::Enabled { .. } => {}
        }
    }
}

#[allow(clippy::type_complexity)]
fn sync_field_visuals(
    theme: Res<UiTheme>,
    focus: Res<InputFocus>,
    mut fields: Query<(
        Entity,
        &UiTextFieldState,
        &Hovered,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Node,
        &mut AccessibilityNode,
    )>,
    mut displays: Query<(&TextFieldDisplay, &mut Text, &mut TextRole)>,
) {
    let t = theme.tokens();
    for (entity, st, hovered, mut bg, mut border, mut node, mut ax) in &mut fields {
        let is_focused = focus.0 == Some(entity);
        node.border_radius = BorderRadius::all(Val::Px(t.r_control));
        bg.0 = rgb(t.input);
        *border = BorderColor::all(if st.error.is_some() {
            rgb(t.blocked)
        } else if is_focused {
            rgb(t.accent)
        } else if hovered.get() {
            rgb(t.text_dim)
        } else {
            rgb(t.border)
        });
        ax.set_value(st.value.clone());
    }
    for (disp, mut text, mut role) in &mut displays {
        if let Ok((_, st, ..)) = fields.get(disp.0) {
            let is_focused = focus.0 == Some(disp.0);
            let (shown, is_placeholder) = st.display_text(is_focused);
            if text.0 != shown {
                text.0 = shown;
            }
            role.color = if is_placeholder {
                TokenColor::TextTertiary
            } else {
                TokenColor::Text
            };
        }
    }
}
