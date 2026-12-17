//! Integration tests verifying native Bevy 0.18 `bevy-ui-kit` components, states,
//! AccessKit tree & `ActionRequest` bridging, contrast, target sizes, and new widgets.

use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use accesskit::{Action, ActionData, Role};
use bevy::a11y::ActionRequest;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::ui::Outline;
use bevy::ui_widgets::{Activate, ValueChange};
use bevy_ui_core::look::{Look, LookSettings, SystemPrefs};
use bevy_ui_core::skin::Skin;
use bevy_ui_core::tokens::{Theme, ThemeChoice};
use bevy_ui_core::usertheme::ThemeSet;

use bevy_ui_kit::button::{Badge, ControlSize, UiButton};
use bevy_ui_kit::card::UiCard;
use bevy_ui_kit::chip::{ChipKind, UiChip};
use bevy_ui_kit::dialog::{DialogResolved, DialogTone, UiDialog};
use bevy_ui_kit::disclosure::{UiDisclosure, UiDisclosureState};
use bevy_ui_kit::divider::UiDivider;
use bevy_ui_kit::empty::UiEmptyState;
use bevy_ui_kit::field::{UiTextField, UiTextFieldState};
use bevy_ui_kit::focus::FocusTrapEscape;
use bevy_ui_kit::icons::Icon;
use bevy_ui_kit::list::{TableColumn, TreeNode, UiList, UiSelectionState, UiTable, UiTree};
use bevy_ui_kit::markdown::{MdBlock, parse_markdown};
use bevy_ui_kit::menu::{MenuChosen, MenuItem, UiMenu};
use bevy_ui_kit::meter::{MeterTone, UiMeter};
use bevy_ui_kit::motion::LookKnobs;
use bevy_ui_kit::palette::{PaletteChosen, PaletteEntry, UiPalette, filter_entries};
use bevy_ui_kit::select::{UiSelect, UiSelectState};
use bevy_ui_kit::sheet::{SheetClosed, UiSheet};
use bevy_ui_kit::sidebar::{SidebarState, UiNavRow};
use bevy_ui_kit::slider::{UiSlider, UiStepper, UiStepperState};
use bevy_ui_kit::stat::UiStatCard;
use bevy_ui_kit::tabs::{TabItem, UiTabStrip, UiTabStripState};
use bevy_ui_kit::testing::TestUiApp;
use bevy_ui_kit::theme::{UiTheme, bundled_face, bundled_faces, contrast_ratio, ink_on};
use bevy_ui_kit::toast::{ToastActionTriggered, ToastQueue, ToastTone};
use bevy_ui_kit::toggle::{Segment, UiRadioGroup, UiSegmented, UiSegmentedState, UiToggle};
use bevy_ui_kit::toolbar::{Labels, Plan, ToolbarItem, ToolbarPressed, UiToolbar, plan};

#[test]
fn all_bundled_fonts_present_and_within_budget() {
    assert_eq!(bundled_face(Skin::MacOs).0, "Inter");
    assert_eq!(bundled_face(Skin::Windows).0, "Selawik");
    assert_eq!(bundled_face(Skin::Gnome).0, "Adwaita Sans");
    assert_eq!(bundled_face(Skin::Kde).0, "Noto Sans");
    let total: usize = bundled_faces().iter().map(|(_, n)| *n).sum();
    assert!(
        total > 500_000 && total < 6_000_000,
        "total bytes = {total}"
    );
    let mut db = fontdb::Database::new();
    db.load_font_data(bevy_ui_kit::icons::FONT_BYTES.to_vec());
    assert!(
        db.faces().next().is_some(),
        "BevyUiIcons.ttf must load in fontdb with a valid family name"
    );
    for skin in Skin::all() {
        let mut sdb = fontdb::Database::new();
        sdb.load_font_data(bundled_face(skin).1.to_vec());
        assert!(
            sdb.faces().next().is_some(),
            "{skin:?} bundled font failed fontdb"
        );
    }
}

#[test]
fn contrast_and_ink_on_meet_wcag_aa_across_all_themes_and_skins() {
    for skin in Skin::all() {
        for theme in Theme::all() {
            let look = Look::resolve(
                &LookSettings {
                    theme: ThemeChoice::Fixed(theme),
                    ..Default::default()
                },
                &SystemPrefs::default(),
                &ThemeSet::default(),
                skin,
            );
            let t = &look.tokens;
            assert!(
                contrast_ratio(t.text, t.panel_top) >= 4.5_f32,
                "{skin:?} {theme:?}: text on panel_top"
            );
            assert!(
                contrast_ratio(t.on_accent, t.accent) >= 4.5_f32,
                "{skin:?} {theme:?}: on_accent on accent"
            );
            assert!(
                contrast_ratio(t.on_danger, t.blocked) >= 4.5_f32,
                "{skin:?} {theme:?}: on_danger on danger"
            );
            let chosen = ink_on(t.accent);
            assert!(contrast_ratio(chosen, t.accent) >= 4.5_f32);
        }
    }
}

#[test]
fn button_sizes_meet_24px_target_and_respond_to_a11y_click_and_focus_ring() {
    let mut app = TestUiApp::new();
    let clicked = Arc::new(AtomicUsize::new(0));
    let clicked_c = clicked.clone();

    let btn_entity = app.spawn_ui(|p| {
        for size in [ControlSize::Small, ControlSize::Medium, ControlSize::Large] {
            assert!(size.height() >= 24.0_f32);
        }
        UiButton::primary("Save changes")
            .icon(Icon::Check)
            .badge(Badge::Count(2))
            .spawn_in(p)
    });
    app.world_mut()
        .entity_mut(btn_entity)
        .observe(move |_: On<Activate>| {
            clicked_c.fetch_add(1, Ordering::SeqCst);
        });
    app.tick();

    // Verify AccessKit node exists with Button role & label.
    let found = app.find_a11y(Role::Button, "Save changes");
    assert_eq!(found, Some(btn_entity));

    // Focus ring appears when visibly focused via AccessKit Focus action.
    app.send_a11y_action(btn_entity, Action::Focus);
    let outline = app
        .world()
        .get::<Outline>(btn_entity)
        .expect("focus ring outline");
    assert_eq!(outline.width, Val::Px(2.0_f32));

    // AccessKit Click action (VoiceOver / Orca / Narrator) activates the button!
    app.send_a11y_action(btn_entity, Action::Click);
    assert_eq!(clicked.load(Ordering::SeqCst), 1);
}

#[test]
fn toggle_switch_checkbox_radio_and_segmented_controls_work() {
    let mut app = TestUiApp::new();
    let toggled = Arc::new(AtomicBool::new(false));
    let toggled_c = toggled.clone();
    let seg_selected = Arc::new(AtomicUsize::new(99));
    let seg_c = seg_selected.clone();

    let (switch_e, seg_e) = app.spawn_ui(|p| {
        let sw = UiToggle::switch("Notifications", false).spawn_in(p);
        UiToggle::checkbox("Auto save", true).spawn_in(p);
        UiRadioGroup::new("Density", ["Compact", "Default", "Comfortable"], 1).spawn_in(p);
        let seg = UiSegmented::new(
            "View",
            vec![
                Segment::icon(Icon::List, "List"),
                Segment::icon(Icon::Columns, "Canvas"),
                Segment::icon(Icon::Rows, "Shelf"),
            ],
            1,
        )
        .spawn_in(p);
        (sw, seg)
    });
    app.world_mut()
        .entity_mut(switch_e)
        .observe(move |ev: On<ValueChange<bool>>| {
            toggled_c.store(ev.value, Ordering::SeqCst);
        });
    app.world_mut()
        .entity_mut(seg_e)
        .observe(move |ev: On<ValueChange<usize>>| {
            seg_c.store(ev.value, Ordering::SeqCst);
        });
    app.tick();

    assert_eq!(app.find_a11y(Role::Switch, "Notifications"), Some(switch_e));
    app.send_a11y_action(switch_e, Action::Click);
    assert!(toggled.load(Ordering::SeqCst));

    let shelf_btn = app.find_a11y(Role::Button, "Shelf").expect("Shelf segment");
    app.activate(shelf_btn);
    assert_eq!(seg_selected.load(Ordering::SeqCst), 2);
    assert_eq!(
        app.world().get::<UiSegmentedState>(seg_e).unwrap().selected,
        2
    );
}

#[test]
fn slider_and_stepper_respond_to_actions() {
    let mut app = TestUiApp::new();
    let last_slider = Arc::new(AtomicUsize::new(0));
    let ls = last_slider.clone();
    let last_stepper = Arc::new(AtomicUsize::new(0));
    let lst = last_stepper.clone();

    let (slider_e, stepper_e) = app.spawn_ui(|p| {
        let sl = UiSlider::new("Temperature", 0.5_f32, 0.0_f32, 1.0_f32)
            .step(0.1_f32)
            .spawn_in(p);
        let st = UiStepper::new("Threads", 4.0_f32, 1.0_f32, 16.0_f32, 2.0_f32).spawn_in(p);
        (sl, st)
    });
    app.world_mut()
        .entity_mut(slider_e)
        .observe(move |ev: On<ValueChange<f32>>| {
            ls.store((ev.value * 100.0_f32).round() as usize, Ordering::SeqCst);
        });
    app.world_mut()
        .entity_mut(stepper_e)
        .observe(move |ev: On<ValueChange<f32>>| {
            lst.store(ev.value.round() as usize, Ordering::SeqCst);
        });
    app.tick();

    app.send_a11y_action(slider_e, Action::Increment);
    assert_eq!(last_slider.load(Ordering::SeqCst), 60);

    let inc_btn = app
        .find_a11y(Role::Button, "Increase Threads")
        .expect("stepper +");
    app.activate(inc_btn);
    assert_eq!(last_stepper.load(Ordering::SeqCst), 6);
    assert_eq!(
        app.world().get::<UiStepperState>(stepper_e).unwrap().value,
        6.0_f32
    );
}

#[test]
fn text_field_edits_and_accepts_a11y_set_value() {
    let mut app = TestUiApp::new();
    let field_e = app.spawn_ui(|p| {
        UiTextField::new("Model filter")
            .placeholder("Search...")
            .value("llama")
            .spawn_in(p)
    });

    assert_eq!(
        app.find_a11y(Role::TextInput, "Model filter"),
        Some(field_e)
    );
    {
        let mut st = app
            .world_mut()
            .get_mut::<UiTextFieldState>(field_e)
            .unwrap();
        st.insert_str("-3");
        assert_eq!(st.value, "llama-3");
        st.backspace();
        assert_eq!(st.value, "llama-");
    }
    app.world_mut()
        .write_message(ActionRequest(accesskit::ActionRequest {
            action: Action::SetValue,
            target: accesskit::NodeId(field_e.to_bits()),
            data: Some(ActionData::Value("qwen2.5".into())),
        }));
    app.tick_n(2);
    assert_eq!(
        app.world().get::<UiTextFieldState>(field_e).unwrap().value,
        "qwen2.5"
    );
}

#[test]
fn disclosure_meter_divider_empty_stat_card_and_select_render_and_interact() {
    let mut app = TestUiApp::new();
    let (disc_e, select_e) = app.spawn_ui(|p| {
        let disc = UiDisclosure::new("Reasoning", false)
            .subtitle("3 steps")
            .spawn_in(p, |b| {
                UiMeter::new(0.65_f32)
                    .label("VRAM")
                    .value_text("10.4 / 16 GB")
                    .tone(MeterTone::Good)
                    .spawn_in(b);
                UiDivider::with_label("Metrics").spawn_in(b);
                UiStatCard::new("Throughput", "142 tok/s")
                    .detail("Metal M5 Pro")
                    .chip(ChipKind::Good, "Healthy")
                    .meter(0.8_f32, MeterTone::Accent)
                    .spawn_in(b);
                UiEmptyState::new(Icon::Search, "No results", "Try another query")
                    .action("Clear filter")
                    .spawn_in(b);
                UiCard::new("Prowl")
                    .subtitle("AgentIsland")
                    .selected(true)
                    .spawn_in(b, |c| {
                        UiChip::new(ChipKind::Accent, "Active").dot().spawn_in(c);
                    });
            });
        let sel = UiSelect::new("Theme", ["Dark", "Light", "High contrast"], 0).spawn_in(p);
        (disc, sel)
    });

    // Toggle disclosure
    let disc_btn = app
        .find_a11y(Role::Button, "Reasoning")
        .expect("disclosure header");
    app.activate(disc_btn);
    assert!(
        app.world()
            .get::<UiDisclosureState>(disc_e)
            .unwrap()
            .expanded
    );

    // Open select & pick "Light"
    app.activate(select_e);
    assert!(app.world().get::<UiSelectState>(select_e).unwrap().open);
    let light_opt = app.find_a11y(Role::Button, "Light").expect("Light option");
    app.activate(light_opt);
    let st = app.world().get::<UiSelectState>(select_e).unwrap();
    assert_eq!(st.selected, 1);
    assert!(!st.open);
}

#[test]
fn toolbar_overflow_plan_and_clickable_status_pill_work() {
    let lab = [80.0_f32, 84.0_f32, 88.0_f32, 76.0_f32];
    let ico = [34.0_f32; 4];
    assert_eq!(
        plan(&lab, &ico, 2.0_f32, 34.0_f32, 334.0_f32, Labels::Auto),
        Plan {
            labels: true,
            visible: 4,
            overflow: false
        }
    );
    assert_eq!(
        plan(&lab, &ico, 2.0_f32, 34.0_f32, 200.0_f32, Labels::Auto),
        Plan {
            labels: false,
            visible: 4,
            overflow: false
        }
    );
    assert_eq!(
        plan(&lab, &ico, 2.0_f32, 34.0_f32, 100.0_f32, Labels::Auto),
        Plan {
            labels: false,
            visible: 1,
            overflow: true
        }
    );

    let mut app = TestUiApp::new();
    let pressed = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let pressed_c = pressed.clone();
    let tb_e = app.spawn_ui(|p| {
        UiToolbar::new()
            .leading(vec![ToolbarItem::icon(Icon::Sidebar, "Toggle sidebar")])
            .title("Newt", None)
            .status("Open Command Palette")
            .trailing(vec![ToolbarItem::action(Icon::Play, "Run")])
            .spawn_in(p)
    });
    app.world_mut()
        .entity_mut(tb_e)
        .observe(move |ev: On<ToolbarPressed>| {
            pressed_c.lock().unwrap().push(ev.name.clone());
        });
    app.tick();

    let toggle_btn = app.find_a11y(Role::Button, "Toggle sidebar").unwrap();
    let status_btn = app.find_a11y(Role::Button, "Status").unwrap();
    app.activate(toggle_btn);
    app.activate(status_btn);
    assert_eq!(
        *pressed.lock().unwrap(),
        vec!["Toggle sidebar".to_string(), "Status".to_string()]
    );
}

#[test]
fn overlays_palette_menu_dialog_sheet_toast_tabs_list_tree_table_and_markdown() {
    // Palette filtering
    let entries = vec![
        PaletteEntry::new(
            Icon::Terminal,
            "Launch Agent: Codex",
            "New session",
            "Cmd 1",
        ),
        PaletteEntry::new(Icon::Gear, "Open Settings", "Preferences", "Cmd ,"),
    ];
    assert_eq!(filter_entries(&entries, "codex"), vec![0]);
    assert_eq!(filter_entries(&entries, "pref"), vec![1]);

    // Markdown parser
    let blocks =
        parse_markdown("# Title\n\nHello **world** with `code`.\n\n```rust\nfn f() {}\n```\n");
    assert!(matches!(&blocks[0], MdBlock::Heading { level: 1, text } if text == "Title"));
    assert!(matches!(&blocks[2], MdBlock::CodeBlock { lang: Some(l), .. } if l == "rust"));

    let mut app = TestUiApp::new();
    let (tab_e, list_e) = app.spawn_ui(|p| {
        let tab = UiTabStrip::new(
            "Sessions",
            vec![
                TabItem::new(1, "Chat 1").closable(),
                TabItem::new(2, "Chat 2").busy(),
            ],
            Some(1),
        )
        .add_button("New session")
        .spawn_in(p);
        let list = UiList::new(
            "Notes",
            vec![
                ("First".into(), Some("Summary".into())),
                ("Second".into(), None),
            ],
            Some(0),
        )
        .spawn_in(p);
        UiTree::new(
            "Files",
            vec![
                TreeNode {
                    id: 1,
                    label: "src".into(),
                    depth: 0,
                    has_children: true,
                    expanded: true,
                },
                TreeNode {
                    id: 2,
                    label: "lib.rs".into(),
                    depth: 1,
                    has_children: false,
                    expanded: false,
                },
            ],
            Some(1),
        )
        .spawn_in(p);
        UiTable::new(
            "Models",
            vec![
                TableColumn::new("Name", 2.0_f32),
                TableColumn::new("Quant", 1.0_f32),
            ],
            vec![vec!["Llama 3".into(), "Q4_K_M".into()]],
            Some(0),
        )
        .spawn_in(p);
        UiNavRow::new("Models")
            .icon(Icon::FolderPlus)
            .selected(true)
            .spawn_in(p);
        (tab, list)
    });

    // Activate tab 2
    let tab2 = app.find_a11y(Role::Tab, "Chat 2").unwrap();
    app.activate(tab2);
    assert_eq!(
        app.world().get::<UiTabStripState>(tab_e).unwrap().active,
        Some(2)
    );

    // Select second list item
    let row2 = app.find_a11y(Role::Button, "Second").unwrap();
    app.activate(row2);
    assert_eq!(
        app.world()
            .get::<UiSelectionState>(list_e)
            .unwrap()
            .selected,
        Some(1)
    );

    // Dialog confirm
    let confirmed = Arc::new(AtomicBool::new(false));
    let confirmed_c = confirmed.clone();
    let dlg = {
        let mut cmds = app.world_mut().commands();
        let e = UiDialog::new("Delete note?", "This cannot be undone.")
            .confirm_label("Delete")
            .tone(DialogTone::Destructive)
            .spawn_overlay(&mut cmds, None);
        app.world_mut().flush();
        e
    };
    app.world_mut()
        .entity_mut(dlg)
        .observe(move |ev: On<DialogResolved>| {
            confirmed_c.store(ev.confirmed, Ordering::SeqCst);
        });
    app.tick();
    let del_btn = app.find_a11y(Role::Button, "Delete").unwrap();
    app.activate(del_btn);
    assert!(confirmed.load(Ordering::SeqCst));

    // Sheet & Menu & Palette & Toast
    let sheet_closed = Arc::new(AtomicBool::new(false));
    let sc = sheet_closed.clone();
    let sheet_e = {
        let mut cmds = app.world_mut().commands();
        let e = UiSheet::new("Appearance").spawn_overlay(&mut cmds, None, |_| {});
        app.world_mut().flush();
        e
    };
    app.world_mut()
        .entity_mut(sheet_e)
        .observe(move |_: On<SheetClosed>| {
            sc.store(true, Ordering::SeqCst);
        });
    app.tick();
    app.world_mut().trigger(FocusTrapEscape { entity: sheet_e });
    app.tick();
    assert!(sheet_closed.load(Ordering::SeqCst));

    let menu_id = Arc::new(std::sync::Mutex::new(String::new()));
    let mi = menu_id.clone();
    let menu_e = {
        let mut cmds = app.world_mut().commands();
        let e = UiMenu::new(
            "Actions",
            Vec2::new(20.0_f32, 20.0_f32),
            vec![
                MenuItem::action("copy", "Copy").with_shortcut("Cmd C"),
                MenuItem::Separator,
            ],
        )
        .spawn_overlay(&mut cmds, None);
        app.world_mut().flush();
        e
    };
    app.world_mut()
        .entity_mut(menu_e)
        .observe(move |ev: On<MenuChosen>| {
            *mi.lock().unwrap() = ev.id.clone();
        });
    app.tick();
    let copy_btn = app.find_a11y(Role::Button, "Copy").unwrap();
    app.activate(copy_btn);
    assert_eq!(*menu_id.lock().unwrap(), "copy");

    let chosen_idx = Arc::new(AtomicUsize::new(99));
    let ci = chosen_idx.clone();
    let pal_e = {
        let mut focus = InputFocus::default();
        let mut fv = InputFocusVisible::default();
        let mut cmds = app.world_mut().commands();
        let e = UiPalette::new(entries).spawn_overlay(&mut cmds, &mut focus, &mut fv);
        app.world_mut().flush();
        e
    };
    app.world_mut()
        .entity_mut(pal_e)
        .observe(move |ev: On<PaletteChosen>| {
            ci.store(ev.index, Ordering::SeqCst);
        });
    app.tick();
    let pal_row = app.find_a11y(Role::Button, "Open Settings").unwrap();
    app.activate(pal_row);
    assert_eq!(chosen_idx.load(Ordering::SeqCst), 1);

    // Toast queue with Undo action
    let toast_id = app
        .world_mut()
        .resource_mut::<ToastQueue>()
        .push_with_action(
            ToastTone::Info,
            "Deleted note",
            Some("Undo".into()),
            5.0_f32,
        );
    app.tick();
    let undo_btn = app.find_a11y(Role::Button, "Undo").unwrap();
    app.activate(undo_btn);
    let triggered: Vec<u64> = app
        .world_mut()
        .resource_mut::<Messages<ToastActionTriggered>>()
        .drain()
        .map(|m| m.id)
        .collect();
    assert_eq!(triggered, vec![toast_id]);

    // Sidebar state & theme swap
    let mut side = SidebarState::new(268.0_f32);
    assert_eq!(side.shown_width(1200.0_f32), 268.0_f32);
    side.toggle();
    assert_eq!(side.shown_width(1200.0_f32), 0.0_f32);
    side.set_width(320.0_f32);
    assert!(!side.collapsed && side.width == 320.0_f32);

    let light = Look::resolve(
        &LookSettings {
            theme: ThemeChoice::Fixed(Theme::Light),
            ..Default::default()
        },
        &SystemPrefs::default(),
        &ThemeSet::default(),
        Skin::Gnome,
    );
    app.set_theme(UiTheme::from_look(light, LookKnobs::default()));
    assert!(!app.a11y_nodes().is_empty());
}
