//! Native Bevy 0.18 text input (`UiTextField`, `UiTextField::search`, and `UiTextArea`) with
//! OS-authentic chrome (macOS borderless recessed / search capsule, GNOME borderless wash,
//! Windows 11 Fluent 2 px accent bottom focus line, KDE Breeze 1 px -> 2 px accent frame),
//! caret, keyboard editing, IME composition, clipboard (`arboard`), clear button, and AccessKit.

use bevy::a11y::AccessibilityNode;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::events::{Pointer, Press};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, InteractionDisabled};
use bevy::ui_widgets::{Activate, Button as CoreButton, ValueChange};
use bevy::window::Ime;
use bevy_ui_core::tokens::Scheme;
use bevy_ui_core::tokens::macos_spacing as mac;

use crate::a11y::{ax_button, ax_text_input};
use crate::controls::{self, Size, fg_wash, windows_control_edge};
use crate::focus::FocusRing;
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, lerp_rgb, rgb};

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
    /// Anchor byte offset of the active selection, or `None` when no text is selected.
    pub selection_anchor: Option<usize>,
    pub multiline: bool,
    pub search: bool,
    pub error: Option<String>,
    pub preedit: Option<String>,
}

impl UiTextFieldState {
    /// Sorted byte range `(start, end)` of the current selection, if non-empty.
    pub fn selection_range(&self) -> Option<(usize, usize)> {
        let anchor = self.selection_anchor?;
        let a = self.clamp_idx(anchor);
        let b = self.clamped_cursor();
        if a == b {
            None
        } else if a < b {
            Some((a, b))
        } else {
            Some((b, a))
        }
    }

    pub fn selected_text(&self) -> Option<&str> {
        let (a, b) = self.selection_range()?;
        self.value.get(a..b)
    }

    pub fn select_all(&mut self) {
        if self.value.is_empty() {
            self.selection_anchor = None;
            self.cursor = 0;
        } else {
            self.selection_anchor = Some(0);
            self.cursor = self.value.len();
        }
    }

    pub fn clear_selection(&mut self) {
        self.selection_anchor = None;
    }

    pub fn delete_selection(&mut self) -> bool {
        let Some((a, b)) = self.selection_range() else {
            self.selection_anchor = None;
            return false;
        };
        self.value.replace_range(a..b, "");
        self.cursor = a;
        self.selection_anchor = None;
        true
    }

    pub fn insert_str(&mut self, s: &str) {
        self.delete_selection();
        let idx = self.clamped_cursor();
        self.value.insert_str(idx, s);
        self.cursor = idx + s.len();
    }

    pub fn backspace(&mut self) -> bool {
        if self.delete_selection() {
            return true;
        }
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
        if self.delete_selection() {
            return true;
        }
        let idx = self.clamped_cursor();
        if idx >= self.value.len() {
            return false;
        }
        let next = next_char_boundary(&self.value, idx);
        self.value.replace_range(idx..next, "");
        true
    }

    /// Delete one word backward (`⌥⌫` on macOS, `Ctrl+Backspace` elsewhere).
    pub fn delete_word_backward(&mut self) -> bool {
        if self.delete_selection() {
            return true;
        }
        let idx = self.clamped_cursor();
        if idx == 0 {
            return false;
        }
        let target = prev_word_boundary(&self.value, idx);
        self.value.replace_range(target..idx, "");
        self.cursor = target;
        true
    }

    /// Delete from the caret back to the start of the current line (`⌘⌫` on macOS).
    pub fn delete_to_line_start(&mut self) -> bool {
        if self.delete_selection() {
            return true;
        }
        let idx = self.clamped_cursor();
        let start = line_start_boundary(&self.value, idx);
        if start == idx {
            return false;
        }
        self.value.replace_range(start..idx, "");
        self.cursor = start;
        true
    }

    /// Delete from the caret to the end of the current line (`Ctrl+K` Cocoa kill).
    pub fn delete_to_line_end(&mut self) -> bool {
        if self.delete_selection() {
            return true;
        }
        let idx = self.clamped_cursor();
        let end = line_end_boundary(&self.value, idx);
        if end == idx {
            return false;
        }
        self.value.replace_range(idx..end, "");
        true
    }

    fn set_cursor_with_extend(&mut self, new_pos: usize, extend: bool) {
        if extend {
            if self.selection_anchor.is_none() {
                self.selection_anchor = Some(self.clamped_cursor());
            }
            self.cursor = new_pos;
            if self.selection_anchor == Some(self.cursor) {
                self.selection_anchor = None;
            }
        } else {
            self.selection_anchor = None;
            self.cursor = new_pos;
        }
    }

    pub fn move_left(&mut self) {
        self.move_left_ext(false);
    }

    pub fn move_left_ext(&mut self, extend: bool) {
        if !extend && let Some((a, _)) = self.selection_range() {
            self.selection_anchor = None;
            self.cursor = a;
            return;
        }
        let idx = self.clamped_cursor();
        let next = prev_char_boundary(&self.value, idx);
        self.set_cursor_with_extend(next, extend);
    }

    pub fn move_right(&mut self) {
        self.move_right_ext(false);
    }

    pub fn move_right_ext(&mut self, extend: bool) {
        if !extend && let Some((_, b)) = self.selection_range() {
            self.selection_anchor = None;
            self.cursor = b;
            return;
        }
        let idx = self.clamped_cursor();
        let next = next_char_boundary(&self.value, idx);
        self.set_cursor_with_extend(next, extend);
    }

    pub fn move_word_left(&mut self, extend: bool) {
        let idx = self.clamped_cursor();
        let target = prev_word_boundary(&self.value, idx);
        self.set_cursor_with_extend(target, extend);
    }

    pub fn move_word_right(&mut self, extend: bool) {
        let idx = self.clamped_cursor();
        let target = next_word_boundary(&self.value, idx);
        self.set_cursor_with_extend(target, extend);
    }

    pub fn move_line_start(&mut self, extend: bool) {
        let idx = self.clamped_cursor();
        let target = line_start_boundary(&self.value, idx);
        self.set_cursor_with_extend(target, extend);
    }

    pub fn move_line_end(&mut self, extend: bool) {
        let idx = self.clamped_cursor();
        let target = line_end_boundary(&self.value, idx);
        self.set_cursor_with_extend(target, extend);
    }

    pub fn move_home(&mut self) {
        self.set_cursor_with_extend(0, false);
    }

    pub fn move_end(&mut self) {
        self.set_cursor_with_extend(self.value.len(), false);
    }

    pub fn clear(&mut self) {
        self.value.clear();
        self.cursor = 0;
        self.selection_anchor = None;
    }

    fn clamp_idx(&self, raw: usize) -> usize {
        let mut idx = raw.min(self.value.len());
        while idx > 0 && !self.value.is_char_boundary(idx) {
            idx -= 1;
        }
        idx
    }

    fn clamped_cursor(&self) -> usize {
        self.clamp_idx(self.cursor)
    }

    /// Rendered text string (with visual caret bar when focused, or placeholder when empty).
    pub fn display_text(&self, focused: bool) -> (String, bool) {
        self.display_text_with_caret(focused, true)
    }

    /// Rendered text string with optional blinking caret visibility.
    pub fn display_text_with_caret(&self, focused: bool, caret_visible: bool) -> (String, bool) {
        if self.value.is_empty() && self.preedit.is_none() && !focused {
            return (self.placeholder.clone(), true);
        }
        let idx = self.clamped_cursor();
        let has_sel = self.selection_range().is_some();
        let mut out = String::with_capacity(self.value.len() + 8);
        out.push_str(&self.value[..idx]);
        if let Some(pre) = &self.preedit {
            out.push_str(pre);
        }
        if focused && caret_visible && !has_sel {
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

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn prev_word_boundary(s: &str, idx: usize) -> usize {
    let mut chars = s[..idx].char_indices().rev().peekable();
    while let Some(&(_, c)) = chars.peek() {
        if is_word_char(c) {
            break;
        }
        chars.next();
    }
    let mut pos = 0;
    for (i, c) in chars {
        if !is_word_char(c) {
            return pos;
        }
        pos = i;
    }
    pos
}

fn next_word_boundary(s: &str, idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    let mut chars = s[idx..].char_indices().peekable();
    while let Some(&(_, c)) = chars.peek() {
        if is_word_char(c) {
            break;
        }
        chars.next();
    }
    for (rel, c) in chars {
        if !is_word_char(c) {
            return idx + rel;
        }
    }
    s.len()
}

fn line_start_boundary(s: &str, idx: usize) -> usize {
    s[..idx].rfind('\n').map_or(0, |nl| nl + 1)
}

fn line_end_boundary(s: &str, idx: usize) -> usize {
    s[idx..].find('\n').map_or(s.len(), |rel| idx + rel)
}

/// Blinking insertion caret phase for the currently focused text field (530 ms native cadence).
#[derive(Resource, Clone, Copy, Debug)]
struct CaretBlink {
    visible: bool,
    reset_epoch: u64,
}

impl Default for CaretBlink {
    fn default() -> Self {
        Self {
            visible: true,
            reset_epoch: 0,
        }
    }
}

impl CaretBlink {
    fn reset(&mut self) {
        self.visible = true;
        self.reset_epoch = self.reset_epoch.wrapping_add(1);
    }
}

#[derive(Component, Clone, Copy, Debug)]
struct TextFieldDisplay(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct TextFieldClearBtn(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct TextFieldBottomLine(Entity);

/// Native single-line, search, or multi-line text input builder.
#[derive(Clone, Debug)]
pub struct UiTextField {
    pub label: String,
    pub value: String,
    pub placeholder: String,
    pub multiline: bool,
    pub search: bool,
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
            search: false,
            min_height: 32.0_f32,
            error: None,
            disabled: false,
        }
    }

    /// Search field with leading magnifier icon, trailing clear button when non-empty,
    /// and capsule corners on macOS.
    pub fn search(label: impl Into<String>) -> Self {
        Self {
            search: true,
            ..Self::new(label)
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
        let is_search = self.search;
        let is_multiline = self.multiline;
        let state = UiTextFieldState {
            value: self.value.clone(),
            placeholder: self.placeholder.clone(),
            cursor,
            selection_anchor: None,
            multiline: is_multiline,
            search: is_search,
            error: self.error.clone(),
            preedit: None,
        };
        let (initial_text, is_placeholder) = state.display_text(false);

        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                min_height: Val::Px(self.min_height.max(28.0_f32)),
                padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(5.0_f32)),
                flex_direction: FlexDirection::Row,
                align_items: if is_multiline {
                    AlignItems::FlexStart
                } else {
                    AlignItems::Center
                },
                column_gap: Val::Px(7.0_f32),
                border: UiRect::all(Val::Px(1.0_f32)),
                border_radius: BorderRadius::all(Val::Px(6.0_f32)),
                overflow: Overflow::clip(),
                position_type: PositionType::Relative,
                ..default()
            },
            BackgroundColor::default(),
            BorderColor::default(),
            Hovered::default(),
            TabIndex(0),
            FocusRing::new(),
            ax_text_input(&self.label, &self.value, is_multiline),
            state,
        ));
        if self.disabled {
            cmd.insert(InteractionDisabled);
        }
        let field_entity = cmd.id();
        cmd.with_children(|p| {
            if is_search {
                p.spawn(icon_node(Icon::Search, EM_SMALL, TokenColor::TextDim));
            }
            p.spawn((
                TextFieldDisplay(field_entity),
                Node {
                    flex_grow: 1.0_f32,
                    min_width: Val::Px(0.0_f32),
                    border_radius: BorderRadius::all(Val::Px(3.0_f32)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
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
            if is_search {
                p.spawn((
                    TextFieldClearBtn(field_entity),
                    Node {
                        width: Val::Px(24.0_f32),
                        height: Val::Px(24.0_f32),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                        ..default()
                    },
                    CoreButton,
                    Hovered::default(),
                    ax_button("Clear search"),
                    BackgroundColor(Color::NONE),
                    Visibility::Hidden,
                    children![icon_node(Icon::Close, 11.0_f32, TokenColor::TextDim)],
                ));
            }
            // Windows 11 Fluent signature bottom focus / resting stroke bar.
            p.spawn((
                TextFieldBottomLine(field_entity),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0_f32),
                    right: Val::Px(0.0_f32),
                    bottom: Val::Px(0.0_f32),
                    height: Val::Px(1.0_f32),
                    ..default()
                },
                BackgroundColor(Color::NONE),
            ));
        });
        field_entity
    }
}

/// System set in [`Update`] where [`TextFieldPlugin`] handles text field keyboard input.
/// [`crate::focus::FocusTrapSet`] runs `.after(FieldInputSet)` so clearing a search field with
/// `Escape` suppresses modal dismissal on the same keystroke.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FieldInputSet;

/// Plugin handling focus, keyboard editing, clipboard, IME, search clear, and OS-native field styling.
pub struct TextFieldPlugin;

impl Plugin for TextFieldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CaretBlink>()
            .add_message::<KeyboardInput>()
            .add_message::<Ime>()
            .add_observer(on_field_pointer_press)
            .add_observer(on_field_a11y_set_value)
            .add_observer(on_field_clear_click)
            .add_systems(
                Update,
                (
                    handle_field_keyboard.in_set(FieldInputSet),
                    handle_field_ime,
                    tick_caret_blink,
                ),
            )
            .add_systems(PostUpdate, sync_field_visuals.in_set(crate::UiStyleSet));
    }
}

fn tick_caret_blink(
    mut elapsed: Local<f32>,
    mut last_epoch: Local<u64>,
    time: Option<Res<Time<Real>>>,
    theme: Res<UiTheme>,
    focus: Res<InputFocus>,
    fields: Query<(), With<UiTextFieldState>>,
    mut blink: ResMut<CaretBlink>,
) {
    if blink.reset_epoch != *last_epoch {
        *last_epoch = blink.reset_epoch;
        *elapsed = 0.0_f32;
    }
    if focus.is_changed() {
        *elapsed = 0.0_f32;
        if !blink.visible {
            blink.visible = true;
        }
        return;
    }
    let Some(focused) = focus.0 else {
        *elapsed = 0.0_f32;
        return;
    };
    if !fields.contains(focused) {
        return;
    }
    if theme.look.reduced_motion {
        *elapsed = 0.0_f32;
        if !blink.visible {
            blink.visible = true;
        }
        return;
    }
    let Some(t) = time else { return };
    let dt = t.delta_secs();
    if dt <= 0.0_f32 {
        return;
    }
    *elapsed += dt;
    if *elapsed >= 0.53_f32 {
        *elapsed %= 0.53_f32;
        blink.visible = !blink.visible;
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

fn on_field_clear_click(
    activate: On<Activate>,
    clears: Query<&TextFieldClearBtn>,
    mut fields: Query<&mut UiTextFieldState>,
    mut commands: Commands,
) {
    if let Ok(c) = clears.get(activate.entity)
        && let Ok(mut st) = fields.get_mut(c.0)
        && !st.value.is_empty()
    {
        st.clear();
        commands.trigger(ValueChange {
            source: c.0,
            value: String::new(),
        });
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

#[allow(clippy::too_many_arguments)]
fn handle_field_keyboard(
    mut key_events: MessageReader<KeyboardInput>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    focus: Res<InputFocus>,
    mut blink: ResMut<CaretBlink>,
    mut escape_consumed: Option<ResMut<crate::focus::EscapeConsumedThisFrame>>,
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
    let shift = keys
        .as_ref()
        .is_some_and(|k| k.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]));
    let alt = keys
        .as_ref()
        .is_some_and(|k| k.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]));
    let ctrl = keys
        .as_ref()
        .is_some_and(|k| k.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]));
    let super_mod = keys
        .as_ref()
        .is_some_and(|k| k.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight]));
    let cmd_mod = super_mod || ctrl;
    let word_mod = alt || (ctrl && !super_mod);

    let mut changed = false;
    let mut interacted = false;
    for ev in key_events.read() {
        if ev.state != ButtonState::Pressed {
            continue;
        }
        interacted = true;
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
                        let copy_text = st
                            .selected_text()
                            .map(str::to_string)
                            .unwrap_or_else(|| st.value.clone());
                        let _ = cb.set_text(copy_text);
                    }
                    continue;
                }
                KeyCode::KeyX => {
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        let cut_text = st
                            .selected_text()
                            .map(str::to_string)
                            .unwrap_or_else(|| st.value.clone());
                        let _ = cb.set_text(cut_text);
                    }
                    if st.selection_range().is_some() {
                        changed |= st.delete_selection();
                    } else if !st.value.is_empty() {
                        st.clear();
                        changed = true;
                    }
                    continue;
                }
                KeyCode::KeyA => {
                    st.select_all();
                    continue;
                }
                KeyCode::KeyK if ctrl && !super_mod => {
                    changed |= st.delete_to_line_end();
                    continue;
                }
                KeyCode::ArrowLeft if super_mod => {
                    st.move_line_start(shift);
                    continue;
                }
                KeyCode::ArrowRight if super_mod => {
                    st.move_line_end(shift);
                    continue;
                }
                KeyCode::Backspace if super_mod => {
                    changed |= st.delete_to_line_start();
                    continue;
                }
                _ => {}
            }
        }

        match &ev.logical_key {
            Key::Backspace => {
                if word_mod {
                    changed |= st.delete_word_backward();
                } else {
                    changed |= st.backspace();
                }
            }
            Key::Delete => {
                changed |= st.delete_forward();
            }
            Key::ArrowLeft => {
                if word_mod {
                    st.move_word_left(shift);
                } else {
                    st.move_left_ext(shift);
                }
            }
            Key::ArrowRight => {
                if word_mod {
                    st.move_word_right(shift);
                } else {
                    st.move_right_ext(shift);
                }
            }
            Key::Home => st.move_line_start(shift),
            Key::End => st.move_line_end(shift),
            Key::Escape if st.search && !st.value.is_empty() => {
                st.clear();
                changed = true;
                if let Some(ref mut ec) = escape_consumed {
                    ec.0 = true;
                }
            }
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
            Key::Space if !cmd_mod => {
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

    if interacted {
        blink.reset();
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

type FieldQuery<'a> = (
    Entity,
    Ref<'a, UiTextFieldState>,
    Ref<'a, Hovered>,
    Has<InteractionDisabled>,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut Node,
    &'a mut AccessibilityNode,
);

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn sync_field_visuals(
    theme: Res<UiTheme>,
    focus: Res<InputFocus>,
    blink: Res<CaretBlink>,
    added_disabled: Query<(), Added<InteractionDisabled>>,
    mut removed_disabled: RemovedComponents<InteractionDisabled>,
    mut fields: Query<
        FieldQuery<'_>,
        (
            Without<TextFieldClearBtn>,
            Without<TextFieldBottomLine>,
            Without<TextFieldDisplay>,
        ),
    >,
    mut displays: Query<
        (
            &TextFieldDisplay,
            &mut Text,
            &mut TextRole,
            &mut BackgroundColor,
        ),
        (
            Without<UiTextFieldState>,
            Without<TextFieldClearBtn>,
            Without<TextFieldBottomLine>,
        ),
    >,
    mut clears: Query<
        (
            &TextFieldClearBtn,
            Ref<Hovered>,
            &mut Visibility,
            &mut BackgroundColor,
        ),
        (
            Without<UiTextFieldState>,
            Without<TextFieldBottomLine>,
            Without<TextFieldDisplay>,
        ),
    >,
    mut lines: Query<
        (&TextFieldBottomLine, &mut Node, &mut BackgroundColor),
        (
            Without<UiTextFieldState>,
            Without<TextFieldClearBtn>,
            Without<TextFieldDisplay>,
        ),
    >,
) {
    let disabled_changed = !added_disabled.is_empty() || removed_disabled.read().next().is_some();
    let global_dirty = theme.is_changed() || focus.is_changed() || disabled_changed;
    let blink_dirty = blink.is_changed();
    let t = theme.tokens();
    let dark = t.scheme != Scheme::Light;
    let m = controls::control_metrics(t, theme.look.text_scale, Size::Regular);

    for (entity, st, hovered, disabled, mut bg, mut border, mut node, mut ax) in &mut fields {
        if !global_dirty && !st.is_changed() && !hovered.is_changed() {
            continue;
        }
        let is_focused = focus.0 == Some(entity);
        if !st.multiline {
            let height = if t.is_macos_family() {
                theme.scaled_px(mac::FIELD_REGULAR).max(mac::FIELD_REGULAR)
            } else {
                m.height
            };
            let mh = Val::Px(height);
            if node.min_height != mh {
                node.min_height = mh;
            }
        }

        let (pad_x, pad_y, gap) = if t.is_macos_family() && !st.multiline {
            (mac::STEP, mac::FIELD_PAD_Y, mac::TIGHT)
        } else {
            (10.0, 5.0, 7.0)
        };
        let padding = UiRect::axes(Val::Px(pad_x), Val::Px(pad_y));
        if node.padding != padding {
            node.padding = padding;
        }
        if node.column_gap != Val::Px(gap) {
            node.column_gap = Val::Px(gap);
        }

        if t.gnome_flat {
            // GNOME 48 / Adwaita: borderless fg wash (10% rest, 15% hover), radius 9.
            let rad = BorderRadius::all(Val::Px(9.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            let a = if disabled {
                0.05_f32
            } else if hovered.get() || is_focused {
                0.15_f32
            } else {
                0.10_f32
            };
            bg.0 = rgb(fg_wash(t, t.app_bg, a));
            if st.error.is_some() {
                node.border = UiRect::all(Val::Px(1.5_f32));
                *border = BorderColor::all(rgb(t.blocked));
            } else {
                if node.border != UiRect::ZERO {
                    node.border = UiRect::ZERO;
                }
                *border = BorderColor::all(Color::NONE);
            }
        } else if t.windows_fluent {
            // Windows 11 Fluent TextBox: hairline + bottom line (handled by TextFieldBottomLine).
            let rad = BorderRadius::all(Val::Px(4.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            bg.0 = if is_focused {
                rgb(if dark {
                    lerp_rgb(t.panel_top, [0x1e, 0x1e, 0x1e], 0.7_f32)
                } else {
                    [255, 255, 255]
                })
            } else if hovered.get() {
                rgb(if dark {
                    lerp_rgb(t.input, [255, 255, 255], 0.04_f32)
                } else {
                    lerp_rgb(t.input, [0, 0, 0], 0.02_f32)
                })
            } else {
                rgb(t.input)
            };
            *border = BorderColor::all(if st.error.is_some() {
                rgb(t.blocked)
            } else {
                rgb(windows_control_edge(t))
            });
        } else if t.kde_flat {
            // KDE Plasma 6 Breeze: 1 px frame -> 2 px accent frame on focus, radius 5.
            let rad = BorderRadius::all(Val::Px(5.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            bg.0 = rgb(t.input);
            let b = UiRect::all(Val::Px(if is_focused || st.error.is_some() {
                2.0_f32
            } else {
                1.0_f32
            }));
            if node.border != b {
                node.border = b;
            }
            *border = BorderColor::all(if st.error.is_some() {
                rgb(t.blocked)
            } else if is_focused || hovered.get() {
                rgb(t.accent)
            } else {
                rgb(t.line)
            });
        } else if t.is_macos_family() {
            // macOS AppKit NSTextField / NSSearchField:
            // Search fields use a soft recessed capsule; regular NSTextField uses a crisp
            // inset-hairline well (white in Light mode, recessed dark charcoal in Dark mode).
            let r = if st.search && !st.multiline {
                999.0_f32
            } else {
                6.0_f32
            };
            let rad = BorderRadius::all(Val::Px(r));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            if st.search {
                let base = if dark {
                    lerp_rgb(t.panel_top, [255, 255, 255], 0.08_f32)
                } else {
                    lerp_rgb(t.panel_top, [0, 0, 0], 0.055_f32)
                };
                bg.0 = rgb(if hovered.get() {
                    lerp_rgb(base, t.text, 0.035_f32)
                } else {
                    base
                });
                if st.error.is_some() {
                    node.border = UiRect::all(Val::Px(1.5_f32));
                    *border = BorderColor::all(rgb(t.blocked));
                } else {
                    let b = UiRect::all(Val::Px(1.0_f32));
                    if node.border != b {
                        node.border = b;
                    }
                    *border = BorderColor::all(if dark {
                        Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.08_f32)
                    } else {
                        Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.08_f32)
                    });
                }
            } else {
                bg.0 = if dark {
                    Color::srgb_u8(0x23, 0x23, 0x26)
                } else {
                    Color::WHITE
                };
                if st.error.is_some() {
                    node.border = UiRect::all(Val::Px(1.5_f32));
                    *border = BorderColor::all(rgb(t.blocked));
                } else {
                    let b = UiRect::all(Val::Px(1.0_f32));
                    if node.border != b {
                        node.border = b;
                    }
                    *border = BorderColor::all(if is_focused {
                        rgb(t.accent)
                    } else if dark {
                        Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.13_f32)
                    } else {
                        Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.16_f32)
                    });
                }
            }
        } else {
            let rad = BorderRadius::all(Val::Px(t.r_control));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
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
        }
        if st.is_changed() {
            ax.set_value(st.value.clone());
        }
    }

    for (disp, mut text, mut role, mut dbg) in &mut displays {
        if let Ok((_, st, ..)) = fields.get(disp.0) {
            let is_focused = focus.0 == Some(disp.0);
            if !global_dirty && !st.is_changed() && !(is_focused && blink_dirty) {
                continue;
            }
            let (shown, is_placeholder) = st.display_text_with_caret(is_focused, blink.visible);
            if text.0 != shown {
                text.0 = shown;
            }
            let has_selection = is_focused && st.selection_range().is_some();
            dbg.0 = if has_selection {
                if t.is_macos_family() {
                    Color::srgba(
                        t.accent[0] as f32 / 255.0_f32,
                        t.accent[1] as f32 / 255.0_f32,
                        t.accent[2] as f32 / 255.0_f32,
                        0.32_f32,
                    )
                } else {
                    rgb(t.selection)
                }
            } else {
                Color::NONE
            };
            let want_color = if is_placeholder {
                TokenColor::TextTertiary
            } else {
                TokenColor::Text
            };
            if role.color != want_color {
                role.color = want_color;
            }
        }
    }

    for (clear, hovered, mut vis, mut cbg) in &mut clears {
        if let Ok((_, st, ..)) = fields.get(clear.0) {
            if !global_dirty && !st.is_changed() && !hovered.is_changed() {
                continue;
            }
            let want_vis = if st.value.is_empty() {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
            if *vis != want_vis {
                *vis = want_vis;
            }
            cbg.0 = if hovered.get() {
                rgb(t.hover)
            } else {
                Color::NONE
            };
        }
    }

    for (line, mut ln, mut lbg) in &mut lines {
        if let Ok((entity, st, _, disabled, ..)) = fields.get(line.0) {
            if !global_dirty && !st.is_changed() {
                continue;
            }
            if t.windows_fluent && !disabled {
                let is_focused = focus.0 == Some(entity);
                let h = Val::Px(if is_focused { 2.0_f32 } else { 1.0_f32 });
                if ln.height != h {
                    ln.height = h;
                }
                lbg.0 = if st.error.is_some() {
                    rgb(t.blocked)
                } else if is_focused {
                    rgb(t.accent)
                } else {
                    rgb(t.border)
                };
            } else if lbg.0 != Color::NONE {
                lbg.0 = Color::NONE;
            }
        }
    }
}
