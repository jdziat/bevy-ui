//! Controls: pure token tests, headless AccessKit tests, and the kit board (task K1).

use bevy_ui_core::tokens::{Rgb, Theme, Tokens, contrast};
use bevy_ui_kit::button::{self, Button, Kind, MIN_TARGET, Motion, RING_W, State, TOUCH_TARGET};
use bevy_ui_kit::chip::{self, ChipKind};
use bevy_ui_kit::egui::{self, accesskit};
use bevy_ui_kit::field::{self, TextField};
use bevy_ui_kit::select::Select;
use bevy_ui_kit::toggle::{self, Segmented, Toggle};

fn themes() -> Vec<Tokens> {
    Theme::all()
        .into_iter()
        .map(|t| Tokens::for_theme(t, false))
        .collect()
}

fn grounds(t: &Tokens) -> Vec<(&'static str, Rgb)> {
    let mut v = t.surfaces().to_vec();
    v.push(("dune", t.dune));
    v
}

fn ok(label: String, ratio: f64, floor: f64, fails: &mut Vec<String>) {
    if ratio < floor {
        fails.push(format!("{label}: {ratio:.2}:1 is under {floor}:1"));
    }
}

fn assert_clean(fails: Vec<String>) {
    assert!(
        fails.is_empty(),
        "{} problems:\n{}",
        fails.len(),
        fails.join("\n")
    );
}

// ---------------------------------------------------------------- (1) pure token tests

#[test]
fn button_text_reads_on_its_fill_in_every_state_and_theme() {
    let mut f = Vec::new();
    for t in themes() {
        for kind in Kind::ALL {
            for state in State::ALL {
                let lk = button::look(&t, kind, state);
                let name = format!("{} {kind:?} {state:?}", t.theme.id());
                // A disabled control is held to 3:1 (`DISABLED_TEXT_FLOOR`), the rest to 4.5:1.
                let floor = if state == State::Disabled {
                    button::DISABLED_TEXT_FLOOR
                } else {
                    4.5
                };
                match lk.fill {
                    Some(fill) => ok(
                        format!("{name} text on fill"),
                        contrast(lk.text, fill),
                        floor,
                        &mut f,
                    ),
                    None => {
                        for (g, c) in grounds(&t) {
                            ok(
                                format!("{name} text on {g}"),
                                contrast(lk.text, c),
                                4.5,
                                &mut f,
                            );
                        }
                    }
                }
            }
        }
    }
    assert_clean(f);
}

#[test]
fn button_edge_reads_on_the_ground_in_every_state_and_theme() {
    let mut f = Vec::new();
    for t in themes() {
        for kind in Kind::ALL {
            for state in State::ALL {
                let lk = button::look(&t, kind, state);
                if let Some(e) = lk.edge {
                    for (g, c) in grounds(&t) {
                        ok(
                            format!("{} {kind:?} {state:?} edge on {g}", t.theme.id()),
                            contrast(e, c),
                            3.0,
                            &mut f,
                        );
                    }
                }
            }
        }
    }
    // A button with no edge of its own (primary has its fill, ghost has text) is not interactive-looking by edge alone:
    // the primary fill itself must read on the ground.
    for t in themes() {
        for state in State::ALL.into_iter().filter(|s| *s != State::Disabled) {
            let lk = button::look(&t, Kind::Primary, state);
            for (g, c) in grounds(&t) {
                ok(
                    format!("{} primary {state:?} fill on {g}", t.theme.id()),
                    contrast(lk.fill.unwrap(), c),
                    3.0,
                    &mut f,
                );
            }
        }
    }
    assert_clean(f);
}

#[test]
fn disabled_is_still_readable_and_keeps_its_edge() {
    let mut f = Vec::new();
    for t in themes() {
        for kind in Kind::ALL {
            let lk = button::look(&t, kind, State::Disabled);
            if kind == Kind::Ghost {
                // No surface and no outline: the dim text on every ground.
                assert_eq!(
                    (lk.fill, lk.edge),
                    (None, None),
                    "{}: ghost disabled",
                    t.theme.id()
                );
                for (name, bg) in t.surfaces() {
                    ok(
                        format!("{} ghost disabled text on {name}", t.theme.id()),
                        contrast(lk.text, bg),
                        4.5,
                        &mut f,
                    );
                }
                continue;
            }
            ok(
                format!("{} {kind:?} disabled text", t.theme.id()),
                contrast(lk.text, lk.fill.unwrap()),
                button::DISABLED_TEXT_FLOOR,
                &mut f,
            );
            ok(
                format!("{} {kind:?} disabled edge", t.theme.id()),
                contrast(lk.edge.unwrap(), t.panel_top),
                3.0,
                &mut f,
            );
        }
    }
    assert_clean(f);
}

#[test]
fn the_focus_ring_reads_on_every_ground_in_every_theme() {
    assert_eq!(RING_W, 2.0);
    let mut f = Vec::new();
    for t in themes() {
        for (g, c) in grounds(&t) {
            ok(
                format!("{} ring on {g}", t.theme.id()),
                contrast(button::ring_color(&t), c),
                3.0,
                &mut f,
            );
        }
        // The ring is also drawn beside the primary fill, with a gap: the ring must differ from nothing but the ground, so
        // check the ring against the card the controls sit on.
        ok(
            format!("{} ring on card", t.theme.id()),
            contrast(button::ring_color(&t), t.card),
            3.0,
            &mut f,
        );
    }
    assert_clean(f);
}

#[test]
fn hit_targets_are_at_least_24_and_44_on_request() {
    assert!(button::hit_size(false).min_elem() >= 24.0);
    assert!(button::hit_size(true).min_elem() >= 44.0);
    const _: () = assert!(MIN_TARGET >= 24.0 && TOUCH_TARGET >= 44.0);
}

#[test]
fn chip_text_reads_on_its_fill_in_all_five_themes() {
    let mut f = Vec::new();
    assert_eq!(themes().len(), 5);
    for t in themes() {
        for kind in ChipKind::ALL {
            let lk = chip::look(&t, kind);
            ok(
                format!("{} {kind:?}", t.theme.id()),
                contrast(lk.text, lk.fill.unwrap()),
                4.5,
                &mut f,
            );
        }
    }
    assert_clean(f);
}

#[test]
fn field_text_placeholder_edge_and_selection_read_in_every_theme() {
    let mut f = Vec::new();
    for t in themes() {
        for state in [State::Rest, State::Hover, State::Focus, State::Disabled] {
            let lk = field::look(&t, state);
            let n = format!("{} field {state:?}", t.theme.id());
            let fill = lk.fill.unwrap();
            ok(format!("{n} text"), contrast(lk.text, fill), 4.5, &mut f);
            ok(
                format!("{n} placeholder"),
                contrast(field::placeholder_color(&t), fill),
                4.5,
                &mut f,
            );
            for (g, c) in grounds(&t) {
                ok(
                    format!("{n} edge on {g}"),
                    contrast(lk.edge.unwrap(), c),
                    3.0,
                    &mut f,
                );
            }
        }
        ok(
            format!("{} selection", t.theme.id()),
            contrast(t.text, field::selection_fill(&t)),
            4.5,
            &mut f,
        );
    }
    assert_clean(f);
}

#[test]
fn toggle_marks_labels_and_segments_read_in_every_state_and_theme() {
    let mut f = Vec::new();
    for t in themes() {
        for checked in [false, true] {
            for state in State::ALL {
                let lk = toggle::look(&t, checked, state);
                let n = format!("{} toggle checked={checked} {state:?}", t.theme.id());
                // The knob, tick or dot is a graphic: 3:1 on the box it sits on.
                ok(
                    format!("{n} mark on box"),
                    contrast(lk.text, lk.fill.unwrap()),
                    3.0,
                    &mut f,
                );
                for (g, c) in grounds(&t) {
                    ok(
                        format!("{n} edge on {g}"),
                        contrast(lk.edge.unwrap(), c),
                        3.0,
                        &mut f,
                    );
                }
                for (g, c) in grounds(&t) {
                    ok(
                        format!("{n} label on {g}"),
                        contrast(toggle::label_color(&t, state), c),
                        4.5,
                        &mut f,
                    );
                }
            }
        }
        for selected in [false, true] {
            for state in State::ALL {
                let lk = toggle::segment_look(&t, selected, state);
                let n = format!("{} segment selected={selected} {state:?}", t.theme.id());
                ok(
                    format!("{n} text"),
                    contrast(lk.text, lk.fill.unwrap()),
                    4.5,
                    &mut f,
                );
                if let Some(e) = lk.edge {
                    for (g, c) in grounds(&t) {
                        ok(format!("{n} edge on {g}"), contrast(e, c), 3.0, &mut f);
                    }
                }
            }
        }
    }
    assert_clean(f);
}

#[test]
fn surfaces_are_solid() {
    for t in themes() {
        assert_eq!(t.surface_alpha, 255, "{}", t.theme.id());
    }
}

// ---------------------------------------------------------------- (2) headless AccessKit tests

const SIZE: (f32, f32) = (900.0, 700.0);

/// One frame in an egui context with AccessKit on and no window; the nodes of the update.
struct Frame {
    ctx: egui::Context,
    now: f64,
}

struct Nodes {
    update: accesskit::TreeUpdate,
}

impl Nodes {
    fn find(&self, role: accesskit::Role, name: &str) -> &accesskit::Node {
        self.update
            .nodes
            .iter()
            .map(|(_, n)| n)
            .find(|n| n.role() == role && n.label() == Some(name))
            .unwrap_or_else(|| panic!("no {role:?} named {name:?}; have {:?}", self.names()))
    }

    fn names(&self) -> Vec<String> {
        self.update
            .nodes
            .iter()
            .map(|(_, n)| format!("{:?}:{:?}", n.role(), n.label()))
            .collect()
    }
}

impl Frame {
    fn new() -> Frame {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        Frame { ctx, now: 0.0 }
    }

    fn run(&mut self, mut add: impl FnMut(&mut egui::Ui)) -> Nodes {
        self.now += 0.1;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(SIZE.0, SIZE.1),
            )),
            time: Some(self.now),
            ..Default::default()
        };
        let out = self.ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| add(ui));
        });
        Nodes {
            update: out.platform_output.accesskit_update.expect("a tree update"),
        }
    }
}

fn dark() -> Tokens {
    Tokens::for_theme(Theme::Dark, false)
}

#[test]
fn buttons_publish_role_name_and_flags() {
    let t = dark();
    let mut f = Frame::new();
    let n = f.run(|ui| {
        Button::new(Kind::Primary, "Save").show(ui, &t, Motion::REDUCED);
        Button::new(Kind::Secondary, "Cancel")
            .enabled(false)
            .show(ui, &t, Motion::REDUCED);
        Button::new(Kind::Danger, "Delete")
            .busy(true)
            .show(ui, &t, Motion::FULL);
        Button::icon_only(Kind::Ghost, "x", "Close panel").show(ui, &t, Motion::REDUCED);
    });
    let save = n.find(accesskit::Role::Button, "Save");
    assert!(!save.is_disabled() && !save.is_busy());
    assert!(save.supports_action(accesskit::Action::Click));
    assert!(n.find(accesskit::Role::Button, "Cancel").is_disabled());
    let del = n.find(accesskit::Role::Button, "Delete");
    assert!(del.is_busy() && !del.is_disabled());
    n.find(accesskit::Role::Button, "Close panel");
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "accessible name")]
fn an_icon_only_button_without_a_name_is_an_error() {
    let t = dark();
    let mut f = Frame::new();
    f.run(|ui| {
        Button::icon_only(Kind::Ghost, "x", "  ").show(ui, &t, Motion::REDUCED);
    });
}

#[test]
fn chips_are_named_by_their_caption() {
    let t = dark();
    let mut f = Frame::new();
    let n = f.run(|ui| {
        for k in ChipKind::ALL {
            chip::chip(ui, &t, k, k.caption());
        }
    });
    for k in ChipKind::ALL {
        n.find(accesskit::Role::Label, k.caption());
    }
}

#[test]
fn a_press_low_in_a_field_focuses_it() {
    let t = dark();
    let mut f = Frame::new();
    let mut a = "hello".to_string();
    let n = f.run(|ui| {
        TextField::new(&mut a, "Project name").show(ui, &t);
    });
    let b = n
        .find(accesskit::Role::TextInput, "Project name")
        .bounds()
        .expect("the text input has bounds");
    // The control is 32 px tall; a press 6 px above its bottom edge is well under the first text row.
    let at = egui::pos2(
        ((b.x0 + b.x1) / 2.0) as f32,
        (b.y0 + (button::MIN_TARGET + 4.0) as f64) as f32,
    );
    let press = |pressed: bool| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let frames = [
        vec![egui::Event::PointerMoved(at), press(true)],
        vec![press(false)],
        vec![],
    ]
    .into_iter();
    for events in frames {
        f.now += 0.1;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(SIZE.0, SIZE.1),
            )),
            time: Some(f.now),
            events,
            ..Default::default()
        };
        let _ = f.ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                TextField::new(&mut a, "Project name").show(ui, &t);
            });
        });
    }
    assert!(
        f.ctx.memory(|m| m.focused()).is_some(),
        "a press low in the field must focus it (the edit was only one text row tall)"
    );
}

#[test]
fn fields_publish_name_value_and_state() {
    let t = dark();
    let mut f = Frame::new();
    let (mut a, mut b, mut c) = ("hello".to_string(), "query".to_string(), String::new());
    let n = f.run(|ui| {
        TextField::new(&mut a, "Project name")
            .hint("Name")
            .show(ui, &t);
        TextField::search(&mut b, "Search agents")
            .hint("Search")
            .show(ui, &t);
        TextField::new(&mut c, "Locked").enabled(false).show(ui, &t);
    });
    let name = n.find(accesskit::Role::TextInput, "Project name");
    assert_eq!(name.value(), Some("hello"));
    assert_eq!(name.placeholder(), Some("Name"));
    let search = n.find(accesskit::Role::SearchInput, "Search agents");
    assert_eq!(search.value(), Some("query"));
    assert!(n.find(accesskit::Role::TextInput, "Locked").is_disabled());
    // Text in a search field gives it a named clear button; an empty one does not.
    n.find(accesskit::Role::Button, "Clear search");
}

#[test]
fn toggles_publish_checked_and_disabled() {
    let t = dark();
    let mut f = Frame::new();
    let n = f.run(|ui| {
        Toggle::switch(true, "Notifications").show(ui, &t, Motion::REDUCED);
        Toggle::checkbox(false, "Auto update").show(ui, &t, Motion::REDUCED);
        Toggle::radio(true, "Small").show(ui, &t, Motion::REDUCED);
        Toggle::radio(false, "Large")
            .enabled(false)
            .show(ui, &t, Motion::REDUCED);
    });
    assert_eq!(
        n.find(accesskit::Role::Switch, "Notifications").toggled(),
        Some(accesskit::Toggled::True)
    );
    assert_eq!(
        n.find(accesskit::Role::CheckBox, "Auto update").toggled(),
        Some(accesskit::Toggled::False)
    );
    assert_eq!(
        n.find(accesskit::Role::RadioButton, "Small").toggled(),
        Some(accesskit::Toggled::True)
    );
    let large = n.find(accesskit::Role::RadioButton, "Large");
    assert!(large.is_disabled());
    assert_eq!(large.toggled(), Some(accesskit::Toggled::False));
}

#[test]
fn a_segmented_control_is_a_radio_group_with_one_chosen() {
    let t = dark();
    let mut f = Frame::new();
    let mut sel = 1usize;
    let n = f.run(|ui| {
        Segmented::new("View", &["List", "Grid", "Board"]).show(ui, &t, &mut sel);
    });
    n.find(accesskit::Role::RadioGroup, "View");
    assert_eq!(
        n.find(accesskit::Role::RadioButton, "Grid").toggled(),
        Some(accesskit::Toggled::True)
    );
    assert_eq!(
        n.find(accesskit::Role::RadioButton, "List").toggled(),
        Some(accesskit::Toggled::False)
    );
}

/// Debug builds treat an empty option list as a contract error (like an icon-only button with no name).
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "at least one option")]
fn a_select_with_no_options_is_a_contract_error_in_debug() {
    let none: [&str; 0] = [];
    let _ = Select::new("Theme", &none);
}

/// Release builds draw an inert box of the control's size instead of panicking on `len() - 1`.
#[cfg(not(debug_assertions))]
#[test]
fn a_select_with_no_options_draws_an_inert_box_and_does_not_panic() {
    let t = Tokens::for_theme(Theme::Dark, false);
    let mut f = Frame::new();
    let mut sel = 3usize;
    let none: [&str; 0] = [];
    let _ = f.run(|ui| {
        Select::new("Theme", &none).show(ui, &t, Motion::REDUCED, &mut sel);
    });
    assert_eq!(sel, 3, "an empty list leaves the selection alone");
}

#[test]
fn a_select_publishes_value_and_expanded_and_lists_options_when_open() {
    let t = dark();
    let mut f = Frame::new();
    let mut sel = 0usize;
    let n = f.run(|ui| {
        Select::new("Theme", &["Dark", "Light", "High contrast"]).show(
            ui,
            &t,
            Motion::REDUCED,
            &mut sel,
        );
    });
    let cb = n.find(accesskit::Role::ComboBox, "Theme");
    assert_eq!(cb.value(), Some("Dark"));
    assert_eq!(cb.is_expanded(), Some(false));
    // Open it by clicking the closed control, then read the list.
    let rect = cb.bounds().unwrap();
    let at = egui::pos2(
        ((rect.x0 + rect.x1) / 2.0) as f32,
        ((rect.y0 + rect.y1) / 2.0) as f32,
    );
    let click = |f: &mut Frame, pressed: bool, sel: &mut usize, t: &Tokens| {
        f.now += 0.1;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(SIZE.0, SIZE.1),
            )),
            time: Some(f.now),
            events: vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
            ..Default::default()
        };
        let out = f.ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                Select::new("Theme", &["Dark", "Light", "High contrast"]).show(
                    ui,
                    t,
                    Motion::REDUCED,
                    sel,
                );
            });
        });
        Nodes {
            update: out.platform_output.accesskit_update.expect("update"),
        }
    };
    click(&mut f, true, &mut sel, &t);
    click(&mut f, false, &mut sel, &t);
    let open = f.run(|ui| {
        Select::new("Theme", &["Dark", "Light", "High contrast"]).show(
            ui,
            &t,
            Motion::REDUCED,
            &mut sel,
        );
    });
    assert_eq!(
        open.find(accesskit::Role::ComboBox, "Theme").is_expanded(),
        Some(true)
    );
    assert_eq!(
        open.find(accesskit::Role::ListBoxOption, "Dark")
            .is_selected(),
        Some(true)
    );
    assert_eq!(
        open.find(accesskit::Role::ListBoxOption, "Light")
            .is_selected(),
        Some(false)
    );
}

// ---------------------------------------------------------------- (3) the kit board

/// Every control in every state in a grid, for the lead to wire to a window flag.
pub fn board(ui: &mut egui::Ui, t: &Tokens) {
    // The controls grid now lives in the library (`kit::board`), where the whole kit board is.
    bevy_ui_kit::board::controls(ui, t, Motion::REDUCED);
}

#[test]
fn the_board_draws_every_control_in_every_theme_without_panicking() {
    for t in themes() {
        let mut f = Frame::new();
        let n = f.run(|ui| board(ui, &t));
        // Six states of four kinds of button plus the rest is well over a hundred nodes.
        assert!(
            n.update.nodes.len() > 100,
            "{}: {} nodes",
            t.theme.id(),
            n.update.nodes.len()
        );
    }
}

/// A disabled button keeps the one raised fill every button has (a disabled Primary is not the darkest fill on the page), the
/// control edge and 40 percent text (3:1 at least, solid, no alpha).
#[test]
fn a_disabled_button_keeps_the_raised_fill_and_the_edge() {
    let mut f = Vec::new();
    for t in themes() {
        let rest = button::look(&t, Kind::Secondary, State::Rest);
        for kind in [Kind::Primary, Kind::Secondary, Kind::Danger] {
            let d = button::look(&t, kind, State::Disabled);
            let n = format!("{} {kind:?}", t.theme.id());
            assert_eq!(d.fill, rest.fill, "{n}: disabled fill is the raised fill");
            assert_eq!(d.edge, rest.edge, "{n}: disabled edge is the control edge");
            ok(
                format!("{n} disabled text on its fill"),
                contrast(d.text, d.fill.unwrap()),
                button::DISABLED_TEXT_FLOOR,
                &mut f,
            );
            // The text sits between the fill and the full text colour: it is the dimmed text, not a third colour.
            assert!(
                contrast(d.text, d.fill.unwrap()) < contrast(t.text, d.fill.unwrap()),
                "{n}: dimmer than live text"
            );
        }
    }
    assert_clean(f);
}

/// Inputs are the recessed surface and buttons share one raised fill; the two are never the same colour, in any theme, and the
/// field keeps its 1 px border.
#[test]
fn inputs_are_recessed_and_buttons_are_raised_and_the_two_differ_in_every_theme() {
    use bevy_ui_core::tokens::{Scheme, luminance};
    for t in themes() {
        let id = t.theme.id();
        let input = button::input_fill(&t);
        let raised = button::control_fill(&t);
        assert_ne!(input, raised, "{id}");
        assert!(
            contrast(input, raised) >= 1.04,
            "{id}: input vs button fill"
        );
        for state in [State::Rest, State::Focus, State::Disabled] {
            assert_eq!(field::look(&t, state).fill, Some(input), "{id} {state:?}");
            assert!(field::look(&t, state).edge.is_some(), "{id}: field edge");
        }
        for kind in [Kind::Secondary, Kind::Danger] {
            assert_eq!(button::look(&t, kind, State::Rest).fill, Some(raised));
        }
        if t.scheme == Scheme::Dark {
            assert!(
                luminance(input) < luminance(t.app_bg).max(luminance(t.panel_top)),
                "{id}: dark input is recessed"
            );
            assert!(
                luminance(raised) > luminance(input),
                "{id}: raised above the well"
            );
        } else {
            for s in [t.card, t.panel_top, t.segment] {
                assert!(
                    luminance(input) >= luminance(s),
                    "{id}: light input is the lightest surface"
                );
            }
            assert!(
                luminance(input) > luminance(raised),
                "{id}: light input lighter than the button"
            );
        }
    }
}

/// A secret field draws dots, never the typed text (a client secret on a shared screen or in a capture).
#[test]
fn a_secret_field_never_draws_what_was_typed() {
    let ctx = egui::Context::default();
    let mut typed = String::from("hunter2-SECRET");
    let t = Tokens::for_theme(Theme::Dark, false);
    let mut shown = Vec::new();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            TextField::new(&mut typed, "Client secret")
                .secret()
                .show(ui, &t);
        });
        shown = ctx
            .fonts(|f| f.font_image_size())
            .iter()
            .map(|_| ())
            .collect::<Vec<_>>();
    });
    let _ = shown;
    // The painted text is dots: the shapes of the frame carry no galley with the secret in it.
    let out = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            TextField::new(&mut typed, "Client secret")
                .secret()
                .show(ui, &t);
        });
    });
    for clipped in &out.shapes {
        if let egui::epaint::Shape::Text(text) = &clipped.shape {
            assert!(
                !text.galley.text().contains("SECRET"),
                "the secret reached the screen: {:?}",
                text.galley.text()
            );
        }
    }
}
