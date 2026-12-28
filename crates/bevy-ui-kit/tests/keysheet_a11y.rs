//! Static AccessKit coverage for shortcut rows (no OS screen reader required).

use accesskit::{Action, Role};
use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::ui_widgets::ValueChange;
use bevy_ui_core::keys::KeyEntry;
use bevy_ui_kit::{keysheet::UiKeySheet, testing::TestUiApp};

#[test]
fn shortcut_rows_are_static_text_with_readable_key_names_inside_the_dialog() {
    let mut app = TestUiApp::new();
    let sheet = spawn_sheet(&mut app);
    let row = shortcut_row(
        &mut app,
        "Open palette, Control plus Option plus Shift plus Command plus K. Find commands",
    );
    let ax = app.world().get::<AccessibilityNode>(row).unwrap();
    assert!(!ax.supports_action(Action::Click));
    assert!(!ax.supports_action(Action::Focus));
    assert!(app.world().get::<TabIndex>(row).is_none());
    assert!(
        app.world()
            .get::<Children>(row)
            .unwrap()
            .iter()
            .any(|child| {
                app.world().get::<Children>(child).is_some_and(|children| {
                    children
                        .iter()
                        .any(|e| app.world().get::<Text>(e).is_some_and(|t| t.0 == "⌃⌥⇧⌘K"))
                })
            }),
        "the visual keycap still uses the original glyphs"
    );

    let mut ancestor = row;
    while ancestor != sheet {
        ancestor = parent(&app, ancestor);
        assert!(app.world().get::<AccessibilityNode>(ancestor).is_some());
    }
    let dialog = app.world().get::<AccessibilityNode>(sheet).unwrap();
    assert_eq!(dialog.role(), Role::Dialog);
    assert!(dialog.is_modal());
    shortcut_row(&mut app, "Zoom in, Control plus Plus");
    shortcut_row(&mut app, "Help, Question Mark");
    shortcut_row(&mut app, "Dismiss, Escape");
}

#[test]
fn filtering_updates_shortcut_and_group_visibility_in_the_accessibility_tree() {
    let mut app = TestUiApp::new();
    spawn_sheet(&mut app);
    let search = app.find_a11y(Role::TextInput, "Filter shortcuts").unwrap();
    let palette = shortcut_row(
        &mut app,
        "Open palette, Control plus Option plus Shift plus Command plus K. Find commands",
    );
    let zoom = shortcut_row(&mut app, "Zoom in, Control plus Plus");
    let help = shortcut_row(&mut app, "Help, Question Mark");
    let dismiss = shortcut_row(&mut app, "Dismiss, Escape");
    let tools = parent(&app, palette);
    let navigation = parent(&app, help);
    assert_eq!(tools, parent(&app, zoom));
    assert_ne!(tools, navigation);

    for (query, visible) in [
        ("", [true, true, true, true]),
        ("  FIND COMMANDS  ", [true, false, false, false]),
        ("?", [false, false, true, false]),
        ("navigation", [false, false, true, true]),
        ("zoom in", [false, true, false, false]),
        ("does not match", [false, false, false, false]),
        ("  ", [true, true, true, true]),
    ] {
        app.world_mut().trigger(ValueChange {
            source: search,
            value: query.to_string(),
        });
        app.tick();
        for (entity, expected) in [palette, zoom, help, dismiss].into_iter().zip(visible) {
            assert_visible(&app, entity, expected);
        }
        assert_visible(&app, tools, visible[0] || visible[1]);
        assert_visible(&app, navigation, visible[2] || visible[3]);
    }
}

fn spawn_sheet(app: &mut TestUiApp) -> Entity {
    let entries = vec![
        KeyEntry::new(
            "palette",
            "⌃⌥⇧⌘K",
            "Open palette",
            "Find commands",
            "Tools",
            false,
        ),
        KeyEntry::new("zoom", "Ctrl++", "Zoom in", "", "Tools", false),
        KeyEntry::new("help", "?", "Help", "", "Navigation", false),
        KeyEntry::new("dismiss", "Esc", "Dismiss", "", "Navigation", false),
    ];
    let sheet = UiKeySheet::new(entries).spawn_overlay(&mut app.world_mut().commands(), None);
    app.world_mut().flush();
    app.tick();
    sheet
}

fn shortcut_row(app: &mut TestUiApp, value: &str) -> Entity {
    let mut query = app.world_mut().query::<(Entity, &AccessibilityNode)>();
    query
        .iter(app.world())
        .find(|(_, ax)| ax.role() == Role::Label && ax.value() == Some(value))
        .map(|(entity, _)| entity)
        .unwrap_or_else(|| panic!("missing static shortcut row: {value}"))
}

fn parent(app: &TestUiApp, entity: Entity) -> Entity {
    app.world().get::<ChildOf>(entity).unwrap().parent()
}

fn assert_visible(app: &TestUiApp, entity: Entity, visible: bool) {
    assert_eq!(
        app.world().get::<Node>(entity).unwrap().display != Display::None,
        visible
    );
    assert_eq!(
        !app.world()
            .get::<AccessibilityNode>(entity)
            .unwrap()
            .is_hidden(),
        visible
    );
}
