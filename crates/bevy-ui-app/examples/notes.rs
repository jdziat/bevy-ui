//! Complete native Bevy 0.18 Notes app: sidebar list, note editor, confirmation dialog, Undo toast, and native file dialog.
//!
//! `cargo run -p bevy-ui-app --example notes`

use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui_widgets::ValueChange;
use bevy_ui_app::kit::dialog::{DialogResolved, DialogTone, UiDialog};
use bevy_ui_app::kit::field::{UiTextField, UiTextFieldState};
use bevy_ui_app::kit::icons::Icon;
use bevy_ui_app::kit::list::UiList;
use bevy_ui_app::kit::theme::{SurfaceKind, TextRole, surface_node};
use bevy_ui_app::kit::toast::{ToastActionTriggered, ToastQueue, ToastTone};
use bevy_ui_app::kit::toolbar::{ToolbarItem, ToolbarPressed, UiToolbar};
use bevy_ui_app::{
    BevyUiPlugin, BevyUiStartup, ChromeMode, CurrentLook, UiShell, WindowChrome, chrome,
};

#[derive(Clone, Debug)]
struct Note {
    title: String,
    body: String,
}

#[derive(Resource)]
struct NotesState {
    notes: Vec<Note>,
    selected: usize,
    deleted: Option<(usize, Note)>,
    undo_toast_id: Option<u64>,
    list_host: Entity,
    title_field: Entity,
    body_field: Entity,
    #[cfg(feature = "dialogs")]
    pending_open: Option<bevy_ui_app::dialogs::Pending>,
}

impl Default for NotesState {
    fn default() -> Self {
        Self {
            notes: vec![
                Note {
                    title: "Welcome".into(),
                    body: "Native Bevy 0.18 notes app with dialogs and Undo toasts.".into(),
                },
                Note {
                    title: "Checklist".into(),
                    body: "Try New note, edit the title, Delete, and click Undo.".into(),
                },
            ],
            selected: 0,
            deleted: None,
            undo_toast_id: None,
            list_host: Entity::PLACEHOLDER,
            title_field: Entity::PLACEHOLDER,
            body_field: Entity::PLACEHOLDER,
            #[cfg(feature = "dialogs")]
            pending_open: None,
        }
    }
}

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins.set(bevy_ui_app::window_plugin_for("Notes", ChromeMode::Unified)),
        )
        .add_plugins(
            BevyUiPlugin::new("notes")
                .title(Some("Notes"))
                .chrome(ChromeMode::Unified),
        )
        .init_resource::<NotesState>()
        .add_systems(Startup, setup.after(BevyUiStartup))
        .add_systems(Update, (handle_undo_toast, poll_open_dialog))
        .run();
}

fn setup(
    mut commands: Commands,
    shell: Res<UiShell>,
    current: Res<CurrentLook>,
    window: Res<WindowChrome>,
    mut state: ResMut<NotesState>,
) {
    let mut list_host = Entity::PLACEHOLDER;
    let mut title_field = Entity::PLACEHOLDER;
    let mut body_field = Entity::PLACEHOLDER;
    let initial_title = state.notes[0].title.clone();
    let initial_body = state.notes[0].body.clone();

    commands.entity(shell.content).with_children(|root| {
        // Action bar
        let toolbar = chrome::spawn_toolbar(
            root,
            window.mode,
            &current.look.metrics,
            current.look.text_scale,
            window.maximised,
            UiToolbar::new()
                .title("Notes", None)
                .leading(vec![ToolbarItem::icon(Icon::Plus, "New note")])
                .trailing(vec![
                    ToolbarItem::icon(Icon::Trash, "Delete"),
                    ToolbarItem::icon(Icon::FolderPlus, "Open"),
                ]),
        );
        root.commands()
            .entity(toolbar)
            .observe(on_new_note)
            .observe(on_request_delete)
            .observe(on_open_file);

        // Two-column workspace
        root.spawn(Node {
            width: Val::Percent(100.0_f32),
            flex_grow: 1.0_f32,
            flex_direction: FlexDirection::Row,
            ..default()
        })
        .with_children(|body| {
            list_host = body
                .spawn(surface_node(
                    SurfaceKind::Panel,
                    Node {
                        width: Val::Px(280.0_f32),
                        height: Val::Percent(100.0_f32),
                        padding: UiRect::all(Val::Px(10.0_f32)),
                        flex_direction: FlexDirection::Column,
                        border: UiRect::right(Val::Px(1.0_f32)),
                        ..default()
                    },
                ))
                .id();

            body.spawn(Node {
                flex_grow: 1.0_f32,
                height: Val::Percent(100.0_f32),
                padding: UiRect::all(Val::Px(20.0_f32)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0_f32),
                ..default()
            })
            .with_children(|ed| {
                ed.spawn((
                    Text::new("Title"),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::micro(),
                ));
                title_field = UiTextField::new("Note title")
                    .value(initial_title)
                    .spawn_in(ed);
                ed.commands().entity(title_field).observe(
                    |ev: On<ValueChange<String>>,
                     mut st: ResMut<NotesState>,
                     mut cmds: Commands| {
                        let sel = st.selected;
                        if let Some(n) = st.notes.get_mut(sel) {
                            n.title = ev.value.clone();
                        }
                        rebuild_note_list(&mut cmds, &st);
                    },
                );

                ed.spawn((
                    Text::new("Body"),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::micro(),
                ));
                body_field = UiTextField::multiline("Note body", 260.0_f32)
                    .value(initial_body)
                    .spawn_in(ed);
                ed.commands().entity(body_field).observe(
                    |ev: On<ValueChange<String>>, mut st: ResMut<NotesState>| {
                        let sel = st.selected;
                        if let Some(n) = st.notes.get_mut(sel) {
                            n.body = ev.value.clone();
                        }
                    },
                );
            });
        });
    });

    state.list_host = list_host;
    state.title_field = title_field;
    state.body_field = body_field;
    rebuild_note_list(&mut commands, &state);
}

fn rebuild_note_list(commands: &mut Commands, state: &NotesState) {
    commands
        .entity(state.list_host)
        .despawn_related::<Children>();
    let rows: Vec<(String, Option<String>)> = state
        .notes
        .iter()
        .map(|n| (n.title.clone(), Some(n.body.chars().take(36).collect())))
        .collect();
    let selected = (!state.notes.is_empty()).then_some(state.selected);
    commands.entity(state.list_host).with_children(|host| {
        let list = UiList::new("Notes", rows, selected).spawn_in(host);
        host.commands().entity(list).observe(
            |ev: On<ValueChange<usize>>,
             mut st: ResMut<NotesState>,
             mut fields: Query<&mut UiTextFieldState>| {
                if ev.value < st.notes.len() {
                    st.selected = ev.value;
                    let note = st.notes[st.selected].clone();
                    if let Ok(mut tf) = fields.get_mut(st.title_field) {
                        tf.value = note.title;
                        tf.cursor = tf.value.len();
                    }
                    if let Ok(mut bf) = fields.get_mut(st.body_field) {
                        bf.value = note.body;
                        bf.cursor = bf.value.len();
                    }
                }
            },
        );
    });
}

fn on_new_note(
    event: On<ToolbarPressed>,
    mut commands: Commands,
    mut state: ResMut<NotesState>,
    mut fields: Query<&mut UiTextFieldState>,
) {
    if event.name != "New note" {
        return;
    }
    let n = state.notes.len() + 1;
    state.notes.push(Note {
        title: format!("Untitled {n}"),
        body: String::new(),
    });
    state.selected = state.notes.len() - 1;
    let note = state.notes[state.selected].clone();
    if let Ok(mut tf) = fields.get_mut(state.title_field) {
        tf.value = note.title;
        tf.cursor = tf.value.len();
    }
    if let Ok(mut bf) = fields.get_mut(state.body_field) {
        bf.value = note.body;
        bf.cursor = 0;
    }
    rebuild_note_list(&mut commands, &state);
}

fn on_request_delete(
    event: On<ToolbarPressed>,
    mut commands: Commands,
    state: Res<NotesState>,
    focus: Res<InputFocus>,
) {
    if event.name != "Delete" {
        return;
    }
    if state.notes.is_empty() {
        return;
    }
    let title = state.notes[state.selected].title.clone();
    let dlg = UiDialog::new(
        format!("Delete \"{title}\"?"),
        "You can restore it from the Undo toast.",
    )
    .confirm_label("Delete")
    .tone(DialogTone::Destructive)
    .spawn_overlay(&mut commands, focus.0);

    commands.entity(dlg).observe(
        |ev: On<DialogResolved>,
         mut commands: Commands,
         mut state: ResMut<NotesState>,
         mut toasts: ResMut<ToastQueue>,
         mut fields: Query<&mut UiTextFieldState>| {
            commands.entity(ev.entity).despawn();
            if ev.confirmed && !state.notes.is_empty() {
                let idx = state.selected;
                let removed = state.notes.remove(idx);
                state.selected = idx.min(state.notes.len().saturating_sub(1));
                let toast_id = toasts.push_with_action(
                    ToastTone::Info,
                    format!("Deleted \"{}\"", removed.title),
                    Some("Undo".into()),
                    8.0_f32,
                );
                state.deleted = Some((idx, removed));
                state.undo_toast_id = Some(toast_id);
                let (t, b) = state
                    .notes
                    .get(state.selected)
                    .map_or((String::new(), String::new()), |n| {
                        (n.title.clone(), n.body.clone())
                    });
                if let Ok(mut tf) = fields.get_mut(state.title_field) {
                    tf.value = t;
                    tf.cursor = tf.value.len();
                }
                if let Ok(mut bf) = fields.get_mut(state.body_field) {
                    bf.value = b;
                    bf.cursor = bf.value.len();
                }
                rebuild_note_list(&mut commands, &state);
            }
        },
    );
}

fn handle_undo_toast(
    mut events: MessageReader<ToastActionTriggered>,
    mut commands: Commands,
    mut state: ResMut<NotesState>,
    mut fields: Query<&mut UiTextFieldState>,
) {
    for ev in events.read() {
        if state.undo_toast_id == Some(ev.id)
            && let Some((idx, note)) = state.deleted.take()
        {
            let at = idx.min(state.notes.len());
            state.notes.insert(at, note.clone());
            state.selected = at;
            state.undo_toast_id = None;
            if let Ok(mut tf) = fields.get_mut(state.title_field) {
                tf.value = note.title;
                tf.cursor = tf.value.len();
            }
            if let Ok(mut bf) = fields.get_mut(state.body_field) {
                bf.value = note.body;
                bf.cursor = bf.value.len();
            }
            rebuild_note_list(&mut commands, &state);
        }
    }
}

fn on_open_file(event: On<ToolbarPressed>, mut _state: ResMut<NotesState>) {
    if event.name != "Open" {
        return;
    }
    #[cfg(feature = "dialogs")]
    {
        _state.pending_open = Some(
            bevy_ui_app::dialogs::Dialog::open_file("Open note")
                .filter("Text", &["txt", "md"])
                .spawn(),
        );
    }
}

fn poll_open_dialog(
    mut _state: ResMut<NotesState>,
    mut _toasts: ResMut<ToastQueue>,
    mut _commands: Commands,
) {
    #[cfg(feature = "dialogs")]
    {
        if let Some(outcome) = _state
            .pending_open
            .as_ref()
            .and_then(bevy_ui_app::dialogs::Pending::poll)
        {
            _state.pending_open = None;
            match outcome {
                bevy_ui_app::dialogs::Outcome::Picked(path) => {
                    if let Ok(text) = std::fs::read_to_string(&path) {
                        let title = path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Note")
                            .to_string();
                        _state.notes.push(Note { title, body: text });
                        _state.selected = _state.notes.len() - 1;
                        rebuild_note_list(&mut _commands, &_state);
                    }
                }
                bevy_ui_app::dialogs::Outcome::PickedMany(_)
                | bevy_ui_app::dialogs::Outcome::Cancelled => {}
                bevy_ui_app::dialogs::Outcome::Failed(err) => {
                    _toasts.push(ToastTone::Error, format!("Could not open file: {err}"));
                }
            }
        }
    }
}
