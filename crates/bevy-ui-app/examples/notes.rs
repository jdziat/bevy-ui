//! A small, complete app: a list of notes beside an editor, a toolbar, a confirm dialog, toasts with Undo, and the
//! platform's own shortcut keys (Cmd on macOS, Ctrl elsewhere).
//!
//! `cargo run -p bevy-ui-app --example notes`

use bevy::prelude::*;
use bevy_ui_app::dialogs::{self, Dialog as FileDialog, Pending};
use bevy_ui_app::kit::button::{Button, Kind};
use bevy_ui_app::kit::dialog::{Action, Dialog, Outcome, Tone};
use bevy_ui_app::kit::field::TextField;
use bevy_ui_app::kit::list::{ListState, list};
use bevy_ui_app::kit::pane::rgb;
use bevy_ui_app::kit::split::{self, SplitDir, SplitOptions};
use bevy_ui_app::kit::surface;
use bevy_ui_app::kit::toast::{Spec, Toasts};
use bevy_ui_app::kit::virtual_list::RowInfo;
use bevy_ui_app::{BevyUiPlugin, BevyUiSet, UiContext, UiPass, egui};

#[derive(Clone)]
struct Note {
    title: String,
    body: String,
}

#[derive(Resource)]
struct Notes {
    notes: Vec<Note>,
    list: ListState,
    split: f32,
    confirm_delete: bool,
    /// The last deleted note and where it was, for Undo.
    undo: Option<(usize, Note, u64)>,
    toasts: Toasts,
    /// A file dialog that is open, and whether it is to save the note or to open one.
    picking: Option<(Pending, bool)>,
}

impl Default for Notes {
    fn default() -> Self {
        let mut list = ListState::default();
        list.select(0, None);
        Self {
            notes: vec![
                Note {
                    title: "Welcome".into(),
                    body: "This app follows your system's look: light or dark, accent colour, text size and motion.\n\nTry the \
                           new note shortcut."
                        .into(),
                },
                Note {
                    title: "Groceries".into(),
                    body: "Oat milk\nCoffee\nLemons".into(),
                },
            ],
            list,
            split: 0.3,
            confirm_delete: false,
            undo: None,
            toasts: Toasts::default(),
            picking: None,
        }
    }
}

const NEW: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::N);
const DELETE: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Backspace);

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin("Notes")))
        .add_plugins(BevyUiPlugin::new("notes").persist(true))
        .init_resource::<Notes>()
        .add_systems(UiPass, ui.after(BevyUiSet))
        .run();
}

fn new_note(n: &mut Notes) {
    n.notes.push(Note {
        title: format!("Untitled {}", n.notes.len() + 1),
        body: String::new(),
    });
    let at = n.notes.len() - 1;
    n.list.select(at, None);
}

fn ui(mut ui: UiContext, mut notes: ResMut<Notes>) {
    let Some(cx) = ui.get() else { return };
    let (t, m) = (cx.tokens, cx.motion);
    let ctx = cx.ctx;
    let n = &mut *notes;
    let now = ctx.input(|i| i.time);

    if ctx.input_mut(|i| i.consume_shortcut(&NEW)) {
        new_note(n);
    }
    if ctx.input_mut(|i| i.consume_shortcut(&DELETE)) && n.list.selected.is_some() {
        n.confirm_delete = true;
    }

    egui::TopBottomPanel::top("notes-toolbar")
        .frame(
            // On the ground, like the rest of the window; the panels below float on it.
            egui::Frame::NONE
                .fill(surface::ground_color(t))
                .inner_margin(egui::Margin::symmetric(12, 6)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let new_label = format!("New note ({})", ctx.format_shortcut(&NEW));
                if Button::new(Kind::Primary, &new_label)
                    .show(ui, t, m)
                    .clicked()
                {
                    new_note(n);
                }
                let delete = Button::new(Kind::Danger, "Delete");
                let delete = if n.list.selected.is_none() {
                    delete.state(bevy_ui_app::kit::button::State::Disabled)
                } else {
                    delete
                };
                if delete.show(ui, t, m).clicked() {
                    n.confirm_delete = true;
                }
                // The dialogs are the platform's own; one at a time.
                let idle = n.picking.is_none();
                let open = Button::new(Kind::Secondary, "Open\u{2026}");
                let open = if idle {
                    open
                } else {
                    open.state(bevy_ui_app::kit::button::State::Disabled)
                };
                if open.show(ui, t, m).clicked() {
                    n.picking = Some((
                        FileDialog::open_file("Open a note")
                            .filter("Text", &["txt", "md"])
                            .spawn(),
                        false,
                    ));
                }
                let save = Button::new(Kind::Secondary, "Save as\u{2026}");
                let save = if idle && n.list.selected.is_some() {
                    save
                } else {
                    save.state(bevy_ui_app::kit::button::State::Disabled)
                };
                if save.show(ui, t, m).clicked() {
                    let name = n
                        .list
                        .selected
                        .and_then(|i| n.notes.get(i))
                        .map_or_else(|| "note".to_string(), |note| format!("{}.txt", note.title));
                    n.picking = Some((
                        FileDialog::save_file("Save the note")
                            .file_name(&name)
                            .spawn(),
                        true,
                    ));
                }
            });
        });

    egui::CentralPanel::default()
        .frame(surface::ground(t))
        .show(ctx, |ui| {
            // Both sides of the split read and change the notes: share them for the length of the split.
            let Notes {
                notes: items,
                list: state,
                split: ratio,
                ..
            } = n;
            let cell = std::cell::RefCell::new((items, state));
            let opts = SplitOptions::for_dir(SplitDir::Row);
            split::show(
                ui,
                "notes-split",
                SplitDir::Row,
                ratio,
                "Resize the note list",
                t,
                &opts,
                |ui| {
                    let mut guard = cell.borrow_mut();
                    let (items, state) = &mut *guard;
                    let titles: Vec<String> = items.iter().map(|n| n.title.clone()).collect();
                    surface::region(ui, t, 10.0, |ui| {
                        list(
                            ui,
                            "notes-list",
                            t,
                            state,
                            "Notes",
                            titles.len(),
                            bevy_ui_app::kit::theme::text_height(ui.ctx(), 32.0),
                            |i| RowInfo::new(titles[i].clone()),
                            |ui, rc| {
                                ui.painter().text(
                                    egui::pos2(rc.rect.left() + 12.0, rc.rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    &titles[rc.index],
                                    bevy_ui_app::kit::theme::font_px(
                                        ui.ctx(),
                                        bevy_ui_app::core::tokens::type_scale::BODY,
                                    ),
                                    rgb(t.text),
                                );
                            },
                        );
                    });
                },
                |ui| {
                    let mut guard = cell.borrow_mut();
                    let (items, state) = &mut *guard;
                    let selected = state.selected;
                    surface::region(ui, t, 10.0, |ui| {
                        egui::Frame::NONE.inner_margin(16).show(ui, |ui| {
                            match selected.and_then(|i| items.get_mut(i)) {
                                Some(note) => {
                                    TextField::new(&mut note.title, "Title")
                                        .width(ui.available_width().min(480.0))
                                        .id_salt("note-title")
                                        .show(ui, t);
                                    ui.add_space(12.0);
                                    let room = ui.available_size();
                                    ui.add_sized(
                                        egui::vec2((room.x - 1.0).max(120.0), room.y.max(120.0)),
                                        egui::TextEdit::multiline(&mut note.body)
                                            .hint_text("Write something"),
                                    );
                                }
                                None => {
                                    ui.label(
                                        egui::RichText::new("No note selected")
                                            .color(rgb(t.text_dim)),
                                    );
                                }
                            }
                        });
                    });
                },
            );
        });

    // The answer of a file dialog, once there is one.
    if let Some(outcome) = n.picking.as_ref().and_then(|(p, _)| p.poll()) {
        let saving = n.picking.take().is_some_and(|(_, saving)| saving);
        match outcome {
            dialogs::Outcome::Picked(path) if saving => {
                let text = n
                    .list
                    .selected
                    .and_then(|i| n.notes.get(i))
                    .map(|note| note.body.clone())
                    .unwrap_or_default();
                let msg = match std::fs::write(&path, text) {
                    Ok(()) => format!("Saved {}", path.display()),
                    Err(e) => format!("Could not save: {e}"),
                };
                n.toasts.push(Spec::info(msg));
            }
            dialogs::Outcome::Picked(path) => match std::fs::read_to_string(&path) {
                Ok(body) => {
                    let title = path
                        .file_stem()
                        .map_or_else(|| "Imported".into(), |s| s.to_string_lossy().into_owned());
                    n.notes.push(Note { title, body });
                    let at = n.notes.len() - 1;
                    n.list.select(at, None);
                }
                Err(e) => {
                    n.toasts.push(Spec::error(format!("Could not open: {e}")));
                }
            },
            dialogs::Outcome::PickedMany(_) | dialogs::Outcome::Cancelled => {}
            dialogs::Outcome::Failed(why) => {
                n.toasts.push(Spec::error(why));
            }
        }
    }

    if n.confirm_delete {
        let title = n
            .list
            .selected
            .and_then(|i| n.notes.get(i))
            .map_or_else(String::new, |n| n.title.clone());
        let out = Dialog::new("notes-delete", format!("Delete \u{201c}{title}\u{201d}?"))
            .body("You can undo this for a few seconds.")
            .action(Action::new("Cancel"))
            .action(Action::new("Delete").primary())
            .tone(Tone::Destructive)
            .show(ctx, t);
        match out {
            Outcome::Action(1) => {
                if let Some(i) = n.list.selected.filter(|&i| i < n.notes.len()) {
                    let note = n.notes.remove(i);
                    let id = n.toasts.push(
                        Spec::info(format!("Deleted \u{201c}{}\u{201d}", note.title))
                            .action("Undo"),
                    );
                    n.undo = Some((i, note, id));
                    if n.notes.is_empty() {
                        n.list.selected = None;
                    } else {
                        n.list.select(i.min(n.notes.len() - 1), None);
                    }
                }
                n.confirm_delete = false;
            }
            Outcome::Action(_) | Outcome::Dismissed => n.confirm_delete = false,
            Outcome::Open => {}
        }
    }

    for pressed in n.toasts.show(ctx, t, now) {
        if let Some((i, note, id)) = n.undo.take() {
            if id == pressed {
                let at = i.min(n.notes.len());
                n.notes.insert(at, note);
                n.list.select(at, None);
            } else {
                n.undo = Some((i, note, id));
            }
        }
    }
}
