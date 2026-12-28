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
use bevy_ui_core::datalist::Value as DataValue;
use bevy_ui_core::keys::command_keys;
use bevy_ui_core::look::{Look, LookSettings, SystemPrefs};
use bevy_ui_core::skin::{Skin, SkinChoice};
use bevy_ui_core::tokens::{Scheme, Theme, ThemeChoice};
use bevy_ui_core::usertheme::ThemeSet;

use bevy_ui_kit::button::{
    Badge, ControlSize, Kind, PreviewState, UiButton, resolve_button_visuals,
};
use bevy_ui_kit::card::UiCard;
use bevy_ui_kit::chip::{ChipKind, UiChip};
use bevy_ui_kit::controls::{ClusterItem, ClusterPressed, UiClusterBar};
use bevy_ui_kit::data_view::{
    DataViewAction, DataViewActionKind, DataViewBulkAction, DataViewColumn, DataViewDensity,
    DataViewFacet, DataViewMode, DataViewRowData, DataViewState, UiDataView,
};
use bevy_ui_kit::dialog::{DialogResolved, DialogTone, UiDialog};
use bevy_ui_kit::disclosure::{UiDisclosure, UiDisclosureState};
use bevy_ui_kit::divider::UiDivider;
use bevy_ui_kit::empty::UiEmptyState;
use bevy_ui_kit::field::{UiTextField, UiTextFieldState};
use bevy_ui_kit::focus::{FocusTrapEscape, resolve_ring_colors};
use bevy_ui_kit::icons::Icon;
use bevy_ui_kit::keysheet::{KeySheetClosed, UiKeySheet};
use bevy_ui_kit::list::{TableColumn, TreeNode, UiList, UiSelectionState, UiTable, UiTree};
use bevy_ui_kit::markdown::{MdBlock, parse_markdown};
use bevy_ui_kit::menu::{MenuChosen, MenuItem, UiMenu};
use bevy_ui_kit::meter::{MeterTone, UiMeter};
use bevy_ui_kit::motion::LookKnobs;
use bevy_ui_kit::palette::{PaletteChosen, PaletteEntry, UiPalette, filter_entries};
use bevy_ui_kit::popover::UiPopover;
use bevy_ui_kit::scroll::UiScrollArea;
use bevy_ui_kit::select::{UiSelect, UiSelectState};
use bevy_ui_kit::settings::{UiSettingsGroup, UiSettingsRow, spawn_skin_swatch};
use bevy_ui_kit::sheet::{SheetClosed, UiSheet};
use bevy_ui_kit::sidebar::{SidebarState, UiNavRow};
use bevy_ui_kit::slider::{UiSlider, UiStepper, UiStepperState};
use bevy_ui_kit::stat::UiStatCard;
use bevy_ui_kit::status_strip::{
    StatusCellKind, StatusCounts, StatusFilterChanged, UiStatusStrip, UiStatusStripState,
};
use bevy_ui_kit::tabs::{TabItem, UiTabStrip, UiTabStripState};
use bevy_ui_kit::testing::TestUiApp;
use bevy_ui_kit::theme::{UiTheme, bundled_face, bundled_faces, contrast_ratio, ink_on, rgb};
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

    // Focus ring appears when visibly focused via AccessKit Focus action (3 px on macOS, 2 px elsewhere).
    app.send_a11y_action(btn_entity, Action::Focus);
    let want_width = if app.world().resource::<UiTheme>().tokens().is_macos_family() {
        3.0_f32
    } else {
        2.0_f32
    };
    let outline = app
        .world()
        .get::<Outline>(btn_entity)
        .expect("focus ring outline");
    assert_eq!(outline.width, Val::Px(want_width));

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
    let light_opt = app
        .find_a11y(Role::ListBoxOption, "Light")
        .expect("Light option");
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
    let row2 = app.find_a11y(Role::ListBoxOption, "Second").unwrap();
    app.activate(row2);
    assert_eq!(
        app.world()
            .get::<UiSelectionState>(list_e)
            .unwrap()
            .selected,
        Some(1)
    );

    // Advance the same clock used by the real overlay systems.
    app.world_mut()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(50),
        ));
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
    if app.world().resource::<UiTheme>().tokens().is_macos_family() {
        assert!(!confirmed.load(Ordering::SeqCst));
    }
    app.tick_n(2);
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
    app.tick_n(3);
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

#[test]
fn os_native_button_visuals_and_twotone_focus_rings_differ_by_skin() {
    for theme in [Theme::Dark, Theme::Light] {
        let gnome = Look::resolve(
            &LookSettings {
                theme: ThemeChoice::Fixed(theme),
                ..Default::default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            Skin::Gnome,
        );
        let win = Look::resolve(
            &LookSettings {
                theme: ThemeChoice::Fixed(theme),
                ..Default::default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            Skin::Windows,
        );
        let kde = Look::resolve(
            &LookSettings {
                theme: ThemeChoice::Fixed(theme),
                ..Default::default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            Skin::Kde,
        );
        let mac = Look::resolve(
            &LookSettings {
                theme: ThemeChoice::Fixed(theme),
                ..Default::default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            Skin::MacOs,
        );

        // GNOME 48 uses zero-stroke washes on Secondary buttons, while Windows/KDE draw 1px frames.
        let g_sec =
            resolve_button_visuals(&gnome.tokens, Kind::Secondary, false, false, false, false);
        let w_sec =
            resolve_button_visuals(&win.tokens, Kind::Secondary, false, false, false, false);
        let k_sec =
            resolve_button_visuals(&kde.tokens, Kind::Secondary, false, false, false, false);
        assert!(
            !g_sec.has_border,
            "GNOME {theme:?} secondary must be borderless"
        );
        assert!(
            w_sec.has_border,
            "Windows {theme:?} secondary must draw hairline edge"
        );
        assert!(
            k_sec.has_border,
            "KDE {theme:?} secondary must draw Breeze frame"
        );

        // Two-tone focus ring separator always exists on Windows, GNOME, and KDE.
        for (name, look) in [("gnome", &gnome), ("windows", &win), ("kde", &kde)] {
            let (outer_col, inner, width) = resolve_ring_colors(&look.tokens, look.tokens.accent);
            assert!(
                inner.is_some(),
                "{name} {theme:?} must have two-tone inner halo"
            );
            assert_eq!(width, 2.0_f32);
            let outer_srgb = outer_col.to_srgba();
            let outer_rgb = [
                (outer_srgb.red * 255.0_f32).round() as u8,
                (outer_srgb.green * 255.0_f32).round() as u8,
                (outer_srgb.blue * 255.0_f32).round() as u8,
            ];
            let inner_srgb = inner.unwrap().to_srgba();
            let inner_rgb = [
                (inner_srgb.red * 255.0_f32).round() as u8,
                (inner_srgb.green * 255.0_f32).round() as u8,
                (inner_srgb.blue * 255.0_f32).round() as u8,
            ];
            // Resolved two-tone inner separator achieves WCAG 1.4.11 (>= 3.0:1) against BOTH
            // the resolved outer ring and the accent-filled control surface.
            assert!(
                contrast_ratio(inner_rgb, outer_rgb)
                    .min(contrast_ratio(inner_rgb, look.tokens.accent))
                    >= 3.0_f32,
                "{name} {theme:?} resolved inner halo must clear WCAG 1.4.11 >= 3.0:1 against both outer ring and accent fill"
            );
            assert!(
                contrast_ratio(outer_rgb, look.tokens.panel_top) >= 3.0_f32
                    || contrast_ratio(inner_rgb, outer_rgb)
                        .min(contrast_ratio(inner_rgb, look.tokens.panel_top))
                        >= 3.0_f32,
                "{name} {theme:?} focus ring must meet WCAG 1.4.11 >= 3:1 visibility against panel_top"
            );
        }
        // macOS uses a 3px translucent focus ring.
        let (_m_outer, _m_inner, m_width) = resolve_ring_colors(&mac.tokens, mac.tokens.card);
        assert_eq!(m_width, 3.0_f32);
    }
}

#[test]
fn cluster_bar_search_popover_status_strip_settings_keysheet_and_data_view_work() {
    let mut app = TestUiApp::new();
    let cluster_hit = Arc::new(std::sync::Mutex::new(String::new()));
    let ch = cluster_hit.clone();
    let strip_mask = Arc::new(AtomicUsize::new(0));
    let sm = strip_mask.clone();
    let dv_retry = Arc::new(AtomicBool::new(false));
    let dvr = dv_retry.clone();

    let (cluster_e, search_e, strip_e, dv_e) = app.spawn_ui(|p| {
        // Preview-state buttons render cleanly without panicking
        for st in PreviewState::ALL {
            UiButton::primary("Action").preview_state(st).spawn_in(p);
        }

        let cluster = UiClusterBar::new(vec![
            ClusterItem::new(Icon::Play, "Run").active(true),
            ClusterItem::new(Icon::Check, "Check"),
        ])
        .spawn_in(p);

        let search = UiTextField::search("Quick find")
            .placeholder("Filter...")
            .value("retry")
            .spawn_in(p);

        let strip = UiStatusStrip::new(StatusCounts {
            blocked: 2,
            working: 140,
            idle: 0,
            done: 5,
            exited: 0,
        })
        .spawn_in(p);

        UiSettingsGroup::new("Appearance")
            .subtitle("Skin & swatches")
            .spawn_in(p, |rows| {
                UiSettingsRow::new(0, "Skin preview").spawn_in(rows, |c| {
                    for skin in Skin::all() {
                        spawn_skin_swatch(c, skin, Scheme::Dark);
                    }
                });
            });

        let dv = UiDataView::new(
            "Jobs",
            vec![
                DataViewColumn::new("title", "Job", 2.0_f32),
                DataViewColumn::new("status", "Status", 1.0_f32).status_badge(),
            ],
            vec![
                DataViewRowData {
                    key: "job-1".into(),
                    cells: vec!["Build kit".into(), "Failed".into()],
                    sort_values: vec![("title", DataValue::Text("Build kit".into()))],
                    facets: vec![("status", "failed".into())],
                    search_text: "job-1 Build kit Failed".into(),
                },
                DataViewRowData {
                    key: "job-2".into(),
                    cells: vec!["Run tests".into(), "Succeeded".into()],
                    sort_values: vec![("title", DataValue::Text("Run tests".into()))],
                    facets: vec![("status", "succeeded".into())],
                    search_text: "job-2 Run tests Succeeded".into(),
                },
            ],
        )
        .facets(vec![DataViewFacet::new(
            "status",
            "Status",
            vec!["failed".into(), "succeeded".into()],
        )])
        .bulk_actions(vec![DataViewBulkAction::new("retry", "Retry")])
        .density(DataViewDensity::Compact)
        .spawn_in(p);

        (cluster, search, strip, dv)
    });

    app.world_mut()
        .entity_mut(cluster_e)
        .observe(move |ev: On<ClusterPressed>| {
            *ch.lock().unwrap() = ev.name.clone();
        });
    app.world_mut()
        .entity_mut(strip_e)
        .observe(move |ev: On<StatusFilterChanged>| {
            sm.store(usize::from(ev.active_mask), Ordering::SeqCst);
        });
    app.world_mut()
        .entity_mut(dv_e)
        .observe(move |ev: On<DataViewAction>| {
            if ev.kind == DataViewActionKind::Retry {
                dvr.store(true, Ordering::SeqCst);
            }
        });
    app.tick_n(2);

    // Cluster bar click emits ClusterPressed
    let check_btn = app.find_a11y(Role::Button, "Check").expect("cluster Check");
    app.activate(check_btn);
    assert_eq!(*cluster_hit.lock().unwrap(), "Check");

    // Search field holds value & clears cleanly
    assert_eq!(
        app.world().get::<UiTextFieldState>(search_e).unwrap().value,
        "retry"
    );

    // StatusStrip caps >99 at "99+" and omits zero counts from summary_line
    assert_eq!(StatusCounts::format_count(140), "99+");
    assert_eq!(
        app.world()
            .get::<UiStatusStripState>(strip_e)
            .unwrap()
            .counts
            .summary_line(),
        "2 blocked · 140 working · 5 done"
    );
    let blk_btn = app
        .find_a11y(Role::Button, "Filter Blocked")
        .expect("Blocked status cell");
    app.activate(blk_btn);
    assert_eq!(
        strip_mask.load(Ordering::SeqCst),
        usize::from(StatusCellKind::Blocked.bit())
    );

    // DataView computes view and handles Error -> Retry
    assert_eq!(
        app.world()
            .get::<DataViewState>(dv_e)
            .unwrap()
            .compute_view()
            .total,
        2
    );
    app.world_mut().get_mut::<DataViewState>(dv_e).unwrap().mode =
        DataViewMode::Error("timeout".into());
    app.tick_n(2);
    let retry_btn = app
        .find_a11y(Role::Button, "Retry")
        .expect("DataView Retry");
    app.activate(retry_btn);
    assert!(dv_retry.load(Ordering::SeqCst));

    // Popover overlay spawns cleanly
    let pop_e = {
        let mut cmds = app.world_mut().commands();
        let e = UiPopover::at(100.0_f32, 100.0_f32)
            .title("Inspector")
            .spawn_overlay(&mut cmds, |_| {});
        app.world_mut().flush();
        e
    };
    app.tick();
    assert_eq!(app.find_a11y(Role::Dialog, "Inspector"), Some(pop_e));

    // KeySheet spawns and closes on FocusTrapEscape
    let ks_closed = Arc::new(AtomicBool::new(false));
    let ksc = ks_closed.clone();
    let ks_e = {
        let mut cmds = app.world_mut().commands();
        let e = UiKeySheet::new(command_keys())
            .title("Shortcuts")
            .spawn_overlay(&mut cmds, None);
        app.world_mut().flush();
        e
    };
    app.world_mut()
        .entity_mut(ks_e)
        .observe(move |_: On<KeySheetClosed>| {
            ksc.store(true, Ordering::SeqCst);
        });
    app.tick();
    app.world_mut().trigger(FocusTrapEscape { entity: ks_e });
    app.tick();
    assert!(ks_closed.load(Ordering::SeqCst));
}

#[test]
fn unfocused_focus_ring_never_strips_box_shadow_on_cards_tabs_or_segments() {
    for skin in [Skin::Gnome, Skin::Windows, Skin::Kde, Skin::MacOs] {
        let mut app = TestUiApp::new();
        let look = Look::resolve(
            &LookSettings {
                theme: ThemeChoice::Fixed(Theme::Light),
                ..Default::default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            skin,
        );
        app.set_theme(UiTheme::from_look(look, LookKnobs::default()));

        let card_e = app.spawn_ui(|p| {
            UiSegmented::text_options("Density", ["Compact", "Default", "Relaxed"], 1).spawn_in(p);
            UiTabStrip::new(
                "Tabs",
                vec![TabItem::new(1, "One"), TabItem::new(2, "Two")],
                Some(1),
            )
            .spawn_in(p);
            UiCard::new("Selected Card")
                .selected(true)
                .spawn_in(p, |_| {})
        });
        app.tick_n(3);

        // BoxShadow must remain on the card, active segment, and active tab so their style systems keep matching.
        assert!(
            app.world().get::<bevy::ui::BoxShadow>(card_e).is_some(),
            "{skin:?}: FocusPlugin stripped BoxShadow from UiCard"
        );
        let default_seg = app.find_a11y(Role::Button, "Default").unwrap();
        assert!(
            app.world()
                .get::<bevy::ui::BoxShadow>(default_seg)
                .is_some(),
            "{skin:?}: FocusPlugin stripped BoxShadow from UiSegmentItem"
        );
        let active_bg = app.world().get::<BackgroundColor>(default_seg).unwrap().0;
        assert_ne!(
            active_bg,
            Color::NONE,
            "{skin:?}: selected segment pill must render a visible fill"
        );
        let tab1 = app.find_a11y(Role::Tab, "One").unwrap();
        assert!(
            app.world().get::<bevy::ui::BoxShadow>(tab1).is_some(),
            "{skin:?}: FocusPlugin stripped BoxShadow from UiTabBtn"
        );
    }
}

#[test]
fn focused_tabs_segments_and_cards_preserve_twotone_focus_halo_across_postupdate() {
    for skin in [Skin::Gnome, Skin::Windows, Skin::Kde] {
        let mut app = TestUiApp::new();
        let look = Look::resolve(
            &LookSettings {
                theme: ThemeChoice::Fixed(Theme::Dark),
                ..Default::default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            skin,
        );
        app.set_theme(UiTheme::from_look(look, LookKnobs::default()));

        let card_e = app.spawn_ui(|p| {
            UiSegmented::text_options("Density", ["Compact", "Default", "Relaxed"], 1).spawn_in(p);
            UiTabStrip::new(
                "Tabs",
                vec![TabItem::new(1, "One"), TabItem::new(2, "Two")],
                Some(1),
            )
            .spawn_in(p);
            UiCard::new("Card").selected(true).spawn_in(p, |_| {})
        });
        app.tick_n(2);

        let default_seg = app.find_a11y(Role::Button, "Default").unwrap();
        let tab1 = app.find_a11y(Role::Tab, "One").unwrap();

        for (label, entity) in [("card", card_e), ("segment", default_seg), ("tab", tab1)] {
            {
                let mut focus = app.world_mut().resource_mut::<InputFocus>();
                focus.set(entity);
            }
            app.world_mut().resource_mut::<InputFocusVisible>().0 = true;
            app.tick_n(2);

            let shadow = app
                .world()
                .get::<bevy::ui::BoxShadow>(entity)
                .expect("BoxShadow present");
            assert!(
                shadow
                    .0
                    .iter()
                    .any(|s| s.spread_radius == Val::Px(1.0_f32)
                        && s.blur_radius == Val::Px(0.0_f32)),
                "{skin:?} {label}: two-tone 1px inner focus halo was overwritten in PostUpdate"
            );
        }
    }
}

#[test]
fn keysheet_escape_clears_search_first_then_closes_once_and_restores_focus() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    let mut app = TestUiApp::new();
    let anchor_btn = app.spawn_ui(|p| UiButton::secondary("Anchor").spawn_in(p));
    app.tick();

    {
        let mut focus = app.world_mut().resource_mut::<InputFocus>();
        focus.set(anchor_btn);
    }

    let close_count = Arc::new(AtomicUsize::new(0));
    let cc = close_count.clone();
    let ks_e = {
        let mut cmds = app.world_mut().commands();
        let e = UiKeySheet::new(bevy_ui_core::keys::command_keys())
            .title("Shortcuts")
            .spawn_overlay(&mut cmds, Some(anchor_btn));
        app.world_mut().flush();
        e
    };
    app.world_mut()
        .entity_mut(ks_e)
        .observe(move |_: On<KeySheetClosed>| {
            cc.fetch_add(1, Ordering::SeqCst);
        });
    app.tick_n(2);

    // Search field is auto-focused on open; populate query text.
    let search_e = app
        .world()
        .resource::<InputFocus>()
        .0
        .expect("search focused");
    app.world_mut()
        .get_mut::<UiTextFieldState>(search_e)
        .expect("KeySheet search state")
        .value = "palette".into();
    app.tick();

    // First Escape clears the search query without dismissing the sheet.
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Escape,
        logical_key: Key::Escape,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.tick();
    assert_eq!(close_count.load(Ordering::SeqCst), 0);
    assert!(
        app.world()
            .get::<UiTextFieldState>(search_e)
            .expect("search still alive")
            .value
            .is_empty(),
        "first Escape must clear the search query"
    );

    // Second Escape dismisses the sheet exactly once and restores InputFocus to anchor_btn.
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Escape,
        logical_key: Key::Escape,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.tick_n(2);
    assert_eq!(
        close_count.load(Ordering::SeqCst),
        1,
        "second Escape must fire KeySheetClosed exactly once"
    );
    assert_eq!(
        app.world().resource::<InputFocus>().0,
        Some(anchor_btn),
        "FocusTrap despawn must restore InputFocus to previous_focus"
    );
}

#[test]
fn select_inside_settings_group_spawns_unclipped_root_portal() {
    let mut app = TestUiApp::new();
    let select_e = app.spawn_ui(|p| {
        let mut s = Entity::PLACEHOLDER;
        UiSettingsGroup::new("Appearance").spawn_in(p, |g| {
            UiSettingsRow::new(0, "Theme").spawn_in(g, |r| {
                s = UiSelect::new("Theme", ["Dark", "Light", "System"], 0).spawn_in(r);
            });
        });
        s
    });
    app.tick_n(2);

    // Open the select popup via Activate.
    app.world_mut().trigger(Activate { entity: select_e });
    app.tick_n(2);

    let opt_light = app
        .find_a11y(Role::ListBoxOption, "Light")
        .expect("Select option spawned");
    // Walk ancestors of the option row: it must NOT be a child of select_e (which sits inside clipped SettingsGroupBody).
    let mut cur = opt_light;
    while let Some(child_of) = app.world().get::<ChildOf>(cur) {
        assert_ne!(
            child_of.parent(),
            select_e,
            "SelectPopup must be spawned as a root-level overlay outside clipped ancestors"
        );
        cur = child_of.parent();
    }
}

#[test]
fn diff_options_wrap_controls_text_layout_linebreak() {
    let mut app = TestUiApp::new();
    let parsed = bevy_ui_kit::diff::parse_unified(
        "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,1 +1,1 @@\n-old line\n+new line\n",
    );
    let tokens = app.world().resource::<UiTheme>().tokens().clone();
    let fonts = app
        .world()
        .resource::<bevy_ui_kit::theme::UiFonts>()
        .clone();

    let (wrapped_root, nowrap_root) = app.spawn_ui(|p| {
        let a = bevy_ui_kit::diff::spawn_diff(
            p,
            &parsed,
            &tokens,
            &fonts,
            &bevy_ui_kit::diff::DiffOptions {
                wrap: true,
                ..Default::default()
            },
        );
        let b = bevy_ui_kit::diff::spawn_diff(
            p,
            &parsed,
            &tokens,
            &fonts,
            &bevy_ui_kit::diff::DiffOptions {
                wrap: false,
                ..Default::default()
            },
        );
        (a, b)
    });
    app.tick();

    fn collect_linebreaks(world: &World, root: Entity, out: &mut Vec<LineBreak>) {
        if let Some(tl) = world.get::<TextLayout>(root) {
            out.push(tl.linebreak);
        }
        if let Some(ch) = world.get::<Children>(root) {
            for c in ch.iter() {
                collect_linebreaks(world, c, out);
            }
        }
    }

    let mut wrapped = Vec::new();
    let mut nowrap = Vec::new();
    collect_linebreaks(app.world(), wrapped_root, &mut wrapped);
    collect_linebreaks(app.world(), nowrap_root, &mut nowrap);
    assert!(!wrapped.is_empty());
    assert!(wrapped.iter().all(|b| *b == LineBreak::WordBoundary));
    assert!(!nowrap.is_empty());
    assert!(nowrap.iter().all(|b| *b == LineBreak::NoWrap));
}

#[test]
fn data_view_rebuilds_same_frame_and_select_page_is_scoped_to_current_page() {
    let mut app = TestUiApp::new();
    let rows: Vec<DataViewRowData> = (0..30)
        .map(|i| DataViewRowData {
            key: format!("r{i:02}"),
            cells: vec![format!("Row {i:02}"), "Done".into()],
            sort_values: vec![("name", DataValue::Text(format!("Row {i:02}")))],
            facets: vec![("status", "done".into())],
            search_text: format!("r{i:02} Row {i:02} Done"),
        })
        .collect();
    let cols = vec![
        DataViewColumn::new("name", "Name", 2.0_f32),
        DataViewColumn::new("status", "Status", 1.0_f32).status_badge(),
    ];
    let dv_e = app.spawn_ui(|p| {
        UiDataView::new("Runs", cols, rows)
            .page_size(25)
            .spawn_in(p)
    });
    // One single tick: rebuild runs in Update and PostUpdate styles the new rows on the SAME frame.
    app.tick();

    let row0_check = app
        .find_a11y(Role::CheckBox, "Select r00")
        .expect("page-1 checkbox uses Role::CheckBox and is built on tick 1");
    // Select r00 on page 1.
    app.world_mut().trigger(Activate { entity: row0_check });
    app.tick();

    // Advance to page 2.
    {
        let mut st = app.world_mut().get_mut::<DataViewState>(dv_e).unwrap();
        st.list.page = 1;
    }
    app.tick();

    // On page 2, none of page 2's rows are selected yet, so clicking "Select page" must SELECT
    // page 2 rather than wiping page 1's r00 selection!
    let select_page_btn = app
        .find_a11y(Role::CheckBox, "Select page")
        .expect("Select page checkbox exists on page 2");
    app.world_mut().trigger(Activate {
        entity: select_page_btn,
    });
    app.tick();

    let st = app.world().get::<DataViewState>(dv_e).unwrap();
    assert!(
        st.list.selection.is_selected("r00"),
        "page-2 Select page must preserve page-1 selection"
    );
    assert!(
        st.list.selection.is_selected("r25"),
        "page-2 Select page must select page-2 rows"
    );

    // Clicking "Select page" a second time on page 2 deselects page 2 while keeping page 1's r00.
    let select_page_btn2 = app
        .find_a11y(Role::CheckBox, "Select page")
        .expect("Select page checkbox still exists");
    app.world_mut().trigger(Activate {
        entity: select_page_btn2,
    });
    app.tick();
    let st = app.world().get::<DataViewState>(dv_e).unwrap();
    assert!(
        st.list.selection.is_selected("r00"),
        "deselecting page 2 must NOT wipe page 1 selection"
    );
    assert!(
        !st.list.selection.is_selected("r25"),
        "second Select page click must deselect page 2 rows"
    );
}

#[test]
fn text_field_cocoa_selection_word_jump_and_replace() {
    let mut st = UiTextFieldState {
        value: "hello native appkit".into(),
        placeholder: "Type...".into(),
        cursor: 19,
        selection_anchor: None,
        multiline: false,
        search: false,
        error: None,
        preedit: None,
    };

    // Option+Left jumps across "appkit", Shift extends selection across "native ".
    st.move_word_left(false);
    assert_eq!(st.cursor, 13);
    assert_eq!(st.selection_range(), None);

    st.move_word_left(true);
    assert_eq!(st.selected_text(), Some("native "));
    // Typing replaces the selected range cleanly.
    st.insert_str("portable ");
    assert_eq!(st.value, "hello portable appkit");
    assert_eq!(st.selection_range(), None);

    // Delete word backward removes "portable ".
    assert!(st.delete_word_backward());
    assert_eq!(st.value, "hello appkit");

    // Select all + replace replaces entire buffer.
    st.select_all();
    assert_eq!(st.selected_text(), Some("hello appkit"));
    st.insert_str("fresh");
    assert_eq!(st.value, "fresh");

    // Caret visibility toggle works for blinking.
    let (with_caret, _) = st.display_text_with_caret(true, true);
    let (no_caret, _) = st.display_text_with_caret(true, false);
    assert!(with_caret.contains('\u{258F}'));
    assert!(!no_caret.contains('\u{258F}'));

    // Line-start & kill-to-end work cleanly.
    st.move_line_start(false);
    assert_eq!(st.cursor, 0);
    assert!(st.delete_to_line_end());
    assert_eq!(st.value, "");
}

#[test]
fn macos_inactive_window_dims_primary_button_and_sidebar_selection() {
    let mut app = TestUiApp::new();
    let look = Look::resolve(
        &LookSettings {
            skin: SkinChoice::Fixed(Skin::MacOs),
            theme: ThemeChoice::Fixed(Theme::Dark),
            follow_os_accent: false,
            ..LookSettings::default()
        },
        &SystemPrefs::default(),
        &ThemeSet::default(),
        Skin::MacOs,
    );
    let accent = rgb(look.tokens.accent);
    let inactive_sel = rgb(look.tokens.selection_inactive);
    app.world_mut()
        .resource_mut::<UiTheme>()
        .apply(look, LookKnobs::default());

    let (primary_btn, nav_row) = app.spawn_ui(|p| {
        let btn = UiButton::primary("Save").spawn_in(p);
        let row = UiNavRow::new("Appearance")
            .icon(Icon::Sliders)
            .selected(true)
            .spawn_in(p);
        (btn, row)
    });
    app.tick_n(2);

    assert_eq!(
        app.world().get::<BackgroundColor>(primary_btn).unwrap().0,
        accent,
        "active macOS window shows accent primary button"
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(nav_row).unwrap().0,
        accent,
        "active macOS window shows solid accent sidebar selection"
    );

    // Deactivate window: both must dim authentically.
    app.world_mut()
        .resource_mut::<bevy_ui_kit::theme::UiWindowActive>()
        .0 = false;
    app.tick_n(2);
    assert_ne!(
        app.world().get::<BackgroundColor>(primary_btn).unwrap().0,
        accent,
        "inactive macOS window dims primary button to neutral push button"
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(nav_row).unwrap().0,
        inactive_sel,
        "inactive macOS window dims sidebar selection to selection_inactive"
    );

    // Reactivate window: both restore immediately.
    app.world_mut()
        .resource_mut::<bevy_ui_kit::theme::UiWindowActive>()
        .0 = true;
    app.tick_n(2);
    assert_eq!(
        app.world().get::<BackgroundColor>(primary_btn).unwrap().0,
        accent
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(nav_row).unwrap().0,
        accent
    );
}

#[test]
fn macos_secondary_buttons_use_crisp_appkit_bevels_in_light_and_dark() {
    let light = Look::resolve(
        &LookSettings {
            skin: SkinChoice::Fixed(Skin::MacOs),
            theme: ThemeChoice::Fixed(Theme::Light),
            follow_os_accent: false,
            ..LookSettings::default()
        },
        &SystemPrefs::default(),
        &ThemeSet::default(),
        Skin::MacOs,
    );
    let dark = Look::resolve(
        &LookSettings {
            skin: SkinChoice::Fixed(Skin::MacOs),
            theme: ThemeChoice::Fixed(Theme::Dark),
            follow_os_accent: false,
            ..LookSettings::default()
        },
        &SystemPrefs::default(),
        &ThemeSet::default(),
        Skin::MacOs,
    );

    let light_sec =
        resolve_button_visuals(&light.tokens, Kind::Secondary, false, false, false, false);
    assert_eq!(light_sec.fill, rgb([255, 255, 255]));
    assert!(light_sec.has_border);

    let dark_sec =
        resolve_button_visuals(&dark.tokens, Kind::Secondary, false, false, false, false);
    assert!(dark_sec.has_border);
    assert_ne!(dark_sec.fill, rgb(dark.tokens.panel_top));

    let m_light = bevy_ui_kit::controls::control_metrics(
        &light.tokens,
        1.0_f32,
        bevy_ui_kit::controls::Size::Regular,
    );
    // Use AppKit regular density, keeping the 24 pt pointer target.
    assert_eq!(m_light.height, 24.0_f32);
    assert_eq!(m_light.corner(), 6.0_f32);
}

#[test]
fn scroll_area_spawns_overlay_thumb_and_content_cleanly() {
    let mut app = TestUiApp::new();
    let scroller = app.spawn_ui(|p| {
        UiScrollArea::vertical().spawn_in(p, |content| {
            UiButton::secondary("Item").spawn_in(content);
        })
    });
    app.tick_n(2);
    assert!(
        app.world()
            .get::<bevy_ui_kit::scroll::UiScrollContainer>(scroller)
            .is_some()
    );
    assert!(app.find_a11y(Role::Button, "Item").is_some());
}

#[test]
fn primary_and_destructive_buttons_meet_wcag_aa_across_all_skins() {
    let to_rgb = |c: Color| -> [u8; 3] {
        let s = c.to_srgba();
        [
            (s.red * 255.0_f32).round() as u8,
            (s.green * 255.0_f32).round() as u8,
            (s.blue * 255.0_f32).round() as u8,
        ]
    };
    for skin in Skin::all() {
        for theme in [Theme::Dark, Theme::Light] {
            let look = Look::resolve(
                &LookSettings {
                    skin: SkinChoice::Fixed(skin),
                    theme: ThemeChoice::Fixed(theme),
                    follow_os_accent: false,
                    ..LookSettings::default()
                },
                &SystemPrefs::default(),
                &ThemeSet::default(),
                skin,
            );
            for kind in [Kind::Primary, Kind::Destructive] {
                let vis = resolve_button_visuals(&look.tokens, kind, false, false, false, false);
                let fg = bevy_ui_kit::theme::resolve_color(&look.tokens, vis.text);
                let cr = contrast_ratio(to_rgb(fg), to_rgb(vis.fill));
                assert!(
                    cr >= 4.5_f32,
                    "{skin:?} {theme:?} {kind:?} contrast {cr:.2}:1 < 4.5:1"
                );
            }
        }
    }
}

#[test]
fn tab_strip_arrow_keys_move_focus_and_select_the_tab() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};
    use bevy_ui_kit::tabs::{TabItem, UiTabStrip, UiTabStripState};

    let mut app = TestUiApp::new();
    let strip = app.spawn_ui(|p| {
        UiTabStrip::new(
            "Sessions",
            vec![
                TabItem::new(1, "One"),
                TabItem::new(2, "Two"),
                TabItem::new(3, "Three"),
            ],
            Some(2),
        )
        .spawn_in(p)
    });
    app.tick();
    let two = app
        .find_a11y(accesskit::Role::Tab, "Two")
        .expect("tab Two is a named Tab node");
    let one = app.find_a11y(accesskit::Role::Tab, "One").expect("tab One");
    let three = app
        .find_a11y(accesskit::Role::Tab, "Three")
        .expect("tab Three");
    app.focus(two);

    let press = |app: &mut TestUiApp, code: KeyCode, key: Key| {
        app.world_mut().write_message(KeyboardInput {
            key_code: code,
            logical_key: key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.tick_n(2);
    };
    let focused = |app: &TestUiApp| app.world().resource::<InputFocus>().0;
    let active = |app: &TestUiApp| app.world().get::<UiTabStripState>(strip).unwrap().active;

    press(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    assert_eq!(focused(&app), Some(three), "Right moves to the next tab");
    assert_eq!(
        active(&app),
        Some(3),
        "arrowing selects the tab it lands on"
    );

    press(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    assert_eq!(focused(&app), Some(three), "Right stops at the last tab");

    press(&mut app, KeyCode::Home, Key::Home);
    assert_eq!(focused(&app), Some(one), "Home jumps to the first tab");
    assert_eq!(active(&app), Some(1));

    press(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(focused(&app), Some(one), "Left stops at the first tab");

    press(&mut app, KeyCode::End, Key::End);
    assert_eq!(focused(&app), Some(three), "End jumps to the last tab");
    assert_eq!(active(&app), Some(3));
}

#[test]
fn menu_arrow_keys_move_between_enabled_rows_and_skip_disabled_ones() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    let mut app = TestUiApp::new();
    {
        let mut cmds = app.world_mut().commands();
        UiMenu::new(
            "Actions",
            Vec2::new(40.0, 40.0),
            vec![
                MenuItem::action("a", "Alpha"),
                MenuItem::action("b", "Beta").with_disabled(true),
                MenuItem::action("c", "Gamma"),
            ],
        )
        .spawn_overlay(&mut cmds, None);
    }
    app.world_mut().flush();
    app.tick_n(2);

    let alpha = app.find_a11y(Role::Button, "Alpha").expect("Alpha row");
    let gamma = app.find_a11y(Role::Button, "Gamma").expect("Gamma row");
    app.focus(alpha);

    let press = |app: &mut TestUiApp, code: KeyCode, key: Key| {
        app.world_mut().write_message(KeyboardInput {
            key_code: code,
            logical_key: key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.tick_n(2);
    };
    let focused = |app: &TestUiApp| app.world().resource::<InputFocus>().0;

    press(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(
        focused(&app),
        Some(gamma),
        "Down skips the disabled Beta row"
    );

    press(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(
        focused(&app),
        Some(gamma),
        "Down stops at the last enabled row"
    );

    press(&mut app, KeyCode::Home, Key::Home);
    assert_eq!(
        focused(&app),
        Some(alpha),
        "Home jumps to the first enabled row"
    );

    press(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(
        focused(&app),
        Some(alpha),
        "Up stops at the first row (no wrap)"
    );

    press(&mut app, KeyCode::End, Key::End);
    assert_eq!(
        focused(&app),
        Some(gamma),
        "End jumps to the last enabled row"
    );
}

#[test]
fn a_list_publishes_listbox_options_and_the_selected_one_is_marked() {
    use bevy_ui_kit::list::UiList;

    let mut app = TestUiApp::new();
    app.spawn_ui(|p| {
        UiList::new(
            "Repos",
            vec![
                ("Alpha".to_string(), None),
                ("Beta".to_string(), None),
                ("Gamma".to_string(), None),
            ],
            Some(1),
        )
        .spawn_in(p);
    });
    app.tick_n(2);

    let mut q = app.world_mut().query::<&bevy::a11y::AccessibilityNode>();
    let mut options: Vec<(String, Option<bool>)> = q
        .iter(app.world())
        .filter(|n| n.role() == Role::ListBoxOption)
        .map(|n| (n.label().unwrap_or("").to_string(), n.is_selected()))
        .collect();
    options.sort();
    assert_eq!(
        options,
        vec![
            ("Alpha".to_string(), Some(false)),
            ("Beta".to_string(), Some(true)),
            ("Gamma".to_string(), Some(false)),
        ],
        "each row is a named ListBoxOption and only the selected row says so"
    );
}

#[test]
fn tab_stays_inside_an_open_dialog() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    let mut app = TestUiApp::with_primary_window();
    let page_button = app.spawn_ui(|p| UiButton::secondary("Page action").spawn_in(p));
    app.tick_n(2);

    let dialog = {
        let mut cmds = app.world_mut().commands();
        bevy_ui_kit::dialog::UiDialog::new("Discard changes?", "Your edits will be lost.")
            .spawn_overlay(&mut cmds, Some(page_button))
    };
    app.world_mut().flush();
    app.tick_n(3);

    let inside: Vec<Entity> = {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &bevy::input_focus::tab_navigation::TabIndex)>();
        let mut found = Vec::new();
        for (e, _) in q.iter(world) {
            let mut cur = Some(e);
            while let Some(c) = cur {
                if c == dialog {
                    found.push(e);
                    break;
                }
                cur = world.get::<ChildOf>(c).map(|p| p.parent());
            }
        }
        found
    };
    assert!(!inside.is_empty(), "the dialog has at least one Tab stop");
    // Opening the dialog moves focus into it; the test does not place focus by hand.
    let opened_on = app.world().resource::<InputFocus>().0;
    assert!(
        opened_on.is_some_and(|f| inside.contains(&f)),
        "opening a dialog moves focus to one of its controls (focus: {opened_on:?})"
    );

    let tab = |app: &mut TestUiApp| {
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Tab,
            logical_key: Key::Tab,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.tick_n(2);
    };
    for _ in 0..(inside.len() * 2 + 1) {
        tab(&mut app);
        let focused = app.world().resource::<InputFocus>().0;
        assert_ne!(
            focused,
            Some(page_button),
            "Tab must not move focus to the page behind an open dialog"
        );
    }
}

#[test]
fn tab_stays_inside_an_open_menu() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    let mut app = TestUiApp::with_primary_window();
    let page_button = app.spawn_ui(|p| UiButton::secondary("Page action").spawn_in(p));
    app.tick_n(2);

    let menu = {
        let mut cmds = app.world_mut().commands();
        UiMenu::new(
            "Actions",
            Vec2::new(40.0, 40.0),
            vec![
                MenuItem::action("open", "Open"),
                MenuItem::action("close", "Close"),
            ],
        )
        .spawn_overlay(&mut cmds, Some(page_button))
    };
    app.world_mut().flush();
    app.tick_n(3);

    let inside: Vec<Entity> = {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &bevy::input_focus::tab_navigation::TabIndex)>();
        let mut found = Vec::new();
        for (e, _) in q.iter(world) {
            let mut cur = Some(e);
            while let Some(c) = cur {
                if c == menu {
                    found.push(e);
                    break;
                }
                cur = world.get::<ChildOf>(c).map(|p| p.parent());
            }
        }
        found
    };
    assert!(!inside.is_empty(), "the menu has at least one Tab stop");
    app.focus(inside[0]);

    for _ in 0..(inside.len() * 2 + 1) {
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Tab,
            logical_key: Key::Tab,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.tick_n(2);
        let focused = app.world().resource::<InputFocus>().0;
        assert_ne!(
            focused,
            Some(page_button),
            "Tab must not move focus to the page behind an open menu"
        );
    }
}

#[test]
fn disabled_button_reports_disabled_to_accessibility() {
    let mut app = TestUiApp::new();
    app.spawn_ui(|p| {
        UiButton::secondary("Save").disabled(true).spawn_in(p);
        UiButton::secondary("Print").spawn_in(p);
    });
    app.tick_n(3);

    let disabled_of = |app: &mut TestUiApp, label: &str| {
        let e = app
            .find_a11y(Role::Button, label)
            .unwrap_or_else(|| panic!("button \"{label}\" not found"));
        app.world()
            .get::<bevy::a11y::AccessibilityNode>(e)
            .expect("accessibility node")
            .is_disabled()
    };
    assert!(
        disabled_of(&mut app, "Save"),
        "a disabled button reports disabled"
    );
    assert!(
        !disabled_of(&mut app, "Print"),
        "an enabled button does not report disabled"
    );
}

#[test]
fn disabled_selected_row_hands_the_tab_stop_to_the_next_enabled_row() {
    use bevy::input_focus::tab_navigation::TabIndex;

    let mut app = TestUiApp::with_primary_window();
    app.spawn_ui(|p| {
        UiList::new(
            "Repos",
            vec![
                ("Alpha".to_string(), None),
                ("Beta".to_string(), None),
                ("Gamma".to_string(), None),
            ],
            Some(1),
        )
        .spawn_in(p);
    });
    app.tick_n(3);
    // Disable the selected row (Beta) the way the widget layer does.
    let beta = app
        .find_a11y(Role::ListBoxOption, "Beta")
        .expect("Beta row");
    app.world_mut()
        .entity_mut(beta)
        .insert(bevy::ui::InteractionDisabled);
    app.tick_n(3);

    let stop = |app: &mut TestUiApp, label: &str| {
        let e = app
            .find_a11y(Role::ListBoxOption, label)
            .unwrap_or_else(|| panic!("row \"{label}\" not found"));
        app.world().get::<TabIndex>(e).is_some()
    };
    assert!(
        !stop(&mut app, "Beta"),
        "a disabled row is never a Tab stop"
    );
    assert!(
        stop(&mut app, "Alpha"),
        "the stop moves to the first enabled row"
    );
    assert!(!stop(&mut app, "Gamma"), "other rows are not Tab stops");
}

#[test]
fn selected_nav_row_reports_selected_to_accessibility() {
    let mut app = TestUiApp::new();
    app.spawn_ui(|p| {
        UiNavRow::new("Models").selected(true).spawn_in(p);
        UiNavRow::new("Appearance").spawn_in(p);
    });
    app.tick_n(3);

    let selected_of = |app: &mut TestUiApp, label: &str| {
        let e = app
            .find_a11y(Role::Button, label)
            .unwrap_or_else(|| panic!("nav row \"{label}\" not found"));
        app.world()
            .get::<bevy::a11y::AccessibilityNode>(e)
            .expect("accessibility node")
            .is_selected()
            .unwrap_or(false)
    };
    assert!(
        selected_of(&mut app, "Models"),
        "the current page reports selected"
    );
    assert!(
        !selected_of(&mut app, "Appearance"),
        "other pages do not report selected"
    );
}

#[test]
fn sheet_close_button_is_parented_to_an_accessible_container() {
    let mut app = TestUiApp::with_primary_window();
    let _sheet =
        UiSheet::new("Appearance").spawn_overlay(&mut app.world_mut().commands(), None, |_| {});
    app.world_mut().flush();
    app.tick_n(2);
    let close = app
        .find_a11y(Role::Button, "Close")
        .expect("sheet close button");
    let parent = app.world().get::<ChildOf>(close).unwrap().parent();
    assert!(
        app.world()
            .get::<bevy::a11y::AccessibilityNode>(parent)
            .is_some(),
        "the close button's parent is an accessible node, so VoiceOver keeps it in the sheet's group"
    );
}

#[test]
fn popover_body_controls_are_parented_to_an_accessible_container() {
    let mut app = TestUiApp::with_primary_window();
    let _popover =
        UiPopover::at(100.0_f32, 100.0_f32).spawn_overlay(&mut app.world_mut().commands(), |b| {
            UiButton::secondary("Inside").spawn_in(b);
        });
    app.world_mut().flush();
    app.tick_n(2);
    let inside = app
        .find_a11y(Role::Button, "Inside")
        .expect("popover button");
    let parent = app.world().get::<ChildOf>(inside).unwrap().parent();
    assert!(
        app.world()
            .get::<bevy::a11y::AccessibilityNode>(parent)
            .is_some(),
        "the popover button's parent is accessible, so it stays in the popover's group"
    );
}

#[test]
fn tab_and_table_cells_are_parented_to_accessible_containers() {
    let mut app = TestUiApp::with_primary_window();
    app.spawn_ui(|p| {
        UiTabStrip::new(
            "Sessions",
            vec![TabItem::new(1, "Chat 1"), TabItem::new(2, "Chat 2")],
            Some(1),
        )
        .spawn_in(p);
        UiTable::new(
            "Models",
            vec![TableColumn::new("Name", 1.0_f32)],
            vec![vec!["Llama 3".into()]],
            Some(0),
        )
        .spawn_in(p);
    });
    app.tick_n(3);
    let tab = app.find_a11y(Role::Tab, "Chat 2").expect("tab");
    let tab_parent = app.world().get::<ChildOf>(tab).unwrap().parent();
    assert!(
        app.world()
            .get::<bevy::a11y::AccessibilityNode>(tab_parent)
            .is_some(),
        "a tab's parent is accessible, so it stays in the tab list"
    );
    let cell = app.find_a11y(Role::Label, "Llama 3").expect("table cell");
    let cell_parent = app.world().get::<ChildOf>(cell).unwrap().parent();
    assert!(
        app.world()
            .get::<bevy::a11y::AccessibilityNode>(cell_parent)
            .is_some(),
        "a table cell's parent is accessible, so it stays in the table row"
    );
}

#[test]
fn overlay_roots_are_marked_modal_for_assistive_technology() {
    let mut app = TestUiApp::with_primary_window();
    let sheet =
        UiSheet::new("Appearance").spawn_overlay(&mut app.world_mut().commands(), None, |_| {});
    let popover =
        UiPopover::at(100.0_f32, 100.0_f32).spawn_overlay(&mut app.world_mut().commands(), |_| {});
    app.world_mut().flush();
    app.tick_n(2);
    for root in [sheet, popover] {
        assert_eq!(
            app.world()
                .get::<bevy::a11y::AccessibilityNode>(root)
                .unwrap()
                .is_modal(),
            true,
            "an overlay root is modal, so content behind it is excluded"
        );
    }
}

#[test]
fn open_select_popup_root_is_modal_for_assistive_technology() {
    let mut app = TestUiApp::with_primary_window();
    let trigger = app.spawn_ui(|p| UiSelect::new("Theme", ["Light", "Dark"], 0).spawn_in(p));
    app.activate(trigger);
    let option = app.find_a11y(Role::ListBoxOption, "Light").expect("option");
    let panel = app.world().get::<ChildOf>(option).unwrap().parent();
    let popup = app.world().get::<ChildOf>(panel).unwrap().parent();
    assert!(
        app.world()
            .get::<bevy::a11y::AccessibilityNode>(popup)
            .unwrap()
            .is_modal(),
        "an open dropdown is modal, so the content behind it is excluded"
    );
}

/// Every accessible node below an overlay root must sit under an accessible parent, or Bevy
/// attaches it to the window and VoiceOver loses the overlay's group.
fn orphaned_accessible_nodes(app: &TestUiApp, root: Entity) -> Vec<Entity> {
    let mut orphans = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(children) = app.world().get::<Children>(entity) {
            for child in children.iter() {
                if app
                    .world()
                    .get::<bevy::a11y::AccessibilityNode>(child)
                    .is_some()
                    && app
                        .world()
                        .get::<bevy::a11y::AccessibilityNode>(entity)
                        .is_none()
                {
                    orphans.push(child);
                }
                stack.push(child);
            }
        }
    }
    orphans
}

#[test]
fn orphan_walk_flags_an_accessible_child_under_an_inaccessible_parent() {
    let mut app = TestUiApp::with_primary_window();
    let root = app
        .world_mut()
        .spawn((
            Node::default(),
            bevy::a11y::AccessibilityNode::from(accesskit::Node::new(accesskit::Role::Dialog)),
        ))
        .id();
    let plain = app.world_mut().spawn((Node::default(), ChildOf(root))).id();
    let orphan = app
        .world_mut()
        .spawn((
            Node::default(),
            bevy::a11y::AccessibilityNode::from(accesskit::Node::new(accesskit::Role::Button)),
            ChildOf(plain),
        ))
        .id();
    assert_eq!(
        orphaned_accessible_nodes(&app, root),
        vec![orphan],
        "the walk reports a button whose parent is not accessible"
    );
}

#[test]
fn overlay_bodies_have_no_orphaned_accessible_nodes() {
    let mut app = TestUiApp::with_primary_window();
    let dialog = UiDialog::new("Delete file?", "This cannot be undone.")
        .spawn_overlay(&mut app.world_mut().commands(), None);
    let sheet =
        UiSheet::new("Appearance").spawn_overlay(&mut app.world_mut().commands(), None, |b| {
            UiButton::secondary("Sheet action").spawn_in(b);
        });
    let palette = {
        let entries = vec![PaletteEntry::new(
            Icon::Gear,
            "Open file",
            "Open the file",
            "Cmd O",
        )];
        let mut focus = InputFocus(None);
        let mut fv = InputFocusVisible::default();
        UiPalette::new(entries).spawn_overlay(&mut app.world_mut().commands(), &mut focus, &mut fv)
    };
    let keysheet = UiKeySheet::new(bevy_ui_core::keys::command_keys())
        .title("Shortcuts")
        .spawn_overlay(&mut app.world_mut().commands(), None);
    let popover =
        UiPopover::at(100.0_f32, 100.0_f32).spawn_overlay(&mut app.world_mut().commands(), |b| {
            UiButton::secondary("Popover action").spawn_in(b);
        });
    let trigger = app.spawn_ui(|p| UiSelect::new("Theme", ["Light", "Dark"], 0).spawn_in(p));
    app.activate(trigger);
    let option = app.find_a11y(Role::ListBoxOption, "Light").expect("option");
    let panel = app.world().get::<ChildOf>(option).unwrap().parent();
    let select_root = app.world().get::<ChildOf>(panel).unwrap().parent();
    app.world_mut().flush();
    app.tick_n(3);
    for (name, root) in [
        ("dialog", dialog),
        ("sheet", sheet),
        ("palette", palette),
        ("keysheet", keysheet),
        ("popover", popover),
        ("select", select_root),
    ] {
        let orphans = orphaned_accessible_nodes(&app, root);
        let labels: Vec<String> = orphans
            .iter()
            .map(|&e| {
                app.world()
                    .get::<bevy::a11y::AccessibilityNode>(e)
                    .and_then(|n| n.label().map(str::to_string))
                    .unwrap_or_else(|| format!("{e:?}"))
            })
            .collect();
        assert!(
            orphans.is_empty(),
            "{name}: accessible node(s) attach to the window instead of their container: {labels:?}"
        );
    }
}

#[test]
fn escape_closes_a_popover_owned_by_a_popover_before_its_owner() {
    use bevy::input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    };
    use bevy::ui::GlobalZIndex;

    let mut app = TestUiApp::with_primary_window();
    let mut sheet_button = None;
    let sheet =
        UiSheet::new("Appearance").spawn_overlay(&mut app.world_mut().commands(), None, |body| {
            sheet_button = Some(UiButton::secondary("Open first").spawn_in(body));
        });
    app.world_mut().flush();
    app.tick_n(2);
    let first_button = {
        let mut out = None;
        let mut cmds = app.world_mut().commands();
        let first = UiPopover::at(100.0_f32, 100.0_f32)
            .owned_by(sheet_button.unwrap())
            .spawn_overlay(&mut cmds, |b| {
                out = Some(UiButton::secondary("Open second").spawn_in(b));
            });
        (first, out.unwrap())
    };
    let (first, second_button) = first_button;
    // Open both before Update: raising the first above the sheet must also raise the second.
    let second = UiPopover::at(140.0_f32, 140.0_f32)
        .owned_by(second_button)
        .spawn_overlay(&mut app.world_mut().commands(), |_| {});
    app.world_mut().flush();
    app.tick_n(2);
    assert!(
        app.world().get::<GlobalZIndex>(second).unwrap().0
            > app.world().get::<GlobalZIndex>(first).unwrap().0,
        "the second popover renders above the first"
    );
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Escape,
        logical_key: Key::Escape,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.tick();
    assert!(
        app.world().get_entity(second).is_err(),
        "Escape closes the innermost popover"
    );
    assert!(
        app.world().get_entity(first).is_ok(),
        "the outer popover stays open"
    );
    assert!(
        app.world().get_entity(sheet).is_ok(),
        "the sheet stays open"
    );
}

#[test]
fn escape_closes_a_three_level_popover_chain_innermost_first_when_opened_in_one_frame() {
    use bevy::input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    };

    let mut app = TestUiApp::with_primary_window();
    let mut sheet_button = None;
    let sheet =
        UiSheet::new("Appearance").spawn_overlay(&mut app.world_mut().commands(), None, |body| {
            sheet_button = Some(UiButton::secondary("Open first").spawn_in(body));
        });
    app.world_mut().flush();
    app.tick_n(2);

    // Build the whole chain before the next tick, so no level has a frame to stack itself.
    let mut first_button = None;
    let first = UiPopover::at(100.0_f32, 100.0_f32)
        .owned_by(sheet_button.unwrap())
        .spawn_overlay(&mut app.world_mut().commands(), |b| {
            first_button = Some(UiButton::secondary("Open second").spawn_in(b));
        });
    app.world_mut().flush();
    let mut second_button = None;
    let second = UiPopover::at(140.0_f32, 140.0_f32)
        .owned_by(first_button.unwrap())
        .spawn_overlay(&mut app.world_mut().commands(), |b| {
            second_button = Some(UiButton::secondary("Open third").spawn_in(b));
        });
    app.world_mut().flush();
    let third = UiPopover::at(180.0_f32, 180.0_f32)
        .owned_by(second_button.unwrap())
        .spawn_overlay(&mut app.world_mut().commands(), |_| {});
    app.world_mut().flush();
    app.tick_n(2);

    let z = |e| app.world().get::<GlobalZIndex>(e).unwrap().0;
    assert!(
        z(third) > z(second) && z(second) > z(first) && z(first) > z(sheet),
        "each owned popover renders above its owner: sheet {} first {} second {} third {}",
        z(sheet),
        z(first),
        z(second),
        z(third)
    );

    for (closed, open) in [(third, second), (second, first)] {
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.tick();
        assert!(
            app.world().get_entity(closed).is_err(),
            "innermost closes first"
        );
        assert!(
            app.world().get_entity(open).is_ok(),
            "the next outer one stays open"
        );
    }
    assert!(
        app.world().get_entity(sheet).is_ok(),
        "the sheet stays open"
    );
}

#[test]
fn escape_dismisses_a_popover_opened_from_a_sheet_before_the_sheet() {
    use bevy::input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    };
    use bevy::ui::GlobalZIndex;
    use bevy_ui_kit::focus::FocusTrap;

    let mut app = TestUiApp::with_primary_window();
    let mut inside = None;
    let sheet =
        UiSheet::new("Appearance").spawn_overlay(&mut app.world_mut().commands(), None, |body| {
            inside = Some(UiButton::secondary("Open popover").spawn_in(body));
        });
    app.world_mut().flush();
    app.tick_n(2);
    let opener = inside.unwrap();
    let popover = UiPopover::at(100.0_f32, 100.0_f32)
        .owned_by(opener)
        .spawn_overlay(&mut app.world_mut().commands(), |b| {
            UiButton::secondary("Inside").spawn_in(b);
        });
    app.world_mut().flush();
    app.tick_n(2);
    assert!(
        app.world().get::<GlobalZIndex>(popover).unwrap().0
            > app.world().get::<GlobalZIndex>(sheet).unwrap().0,
        "a popover renders above the sheet that opened it"
    );
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Escape,
        logical_key: Key::Escape,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.tick();
    assert!(
        app.world().get_entity(popover).is_err(),
        "Escape closes the popover first"
    );
    assert!(
        app.world().get::<FocusTrap>(sheet).is_some(),
        "the sheet stays open"
    );
}

#[test]
fn escape_dismisses_the_dropdown_before_its_sheet() {
    use bevy::input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    };
    use bevy::ui::GlobalZIndex;
    use bevy_ui_kit::focus::FocusTrap;

    let mut app = TestUiApp::with_primary_window();
    let mut trigger = None;
    let sheet =
        UiSheet::new("Appearance").spawn_overlay(&mut app.world_mut().commands(), None, |body| {
            trigger = Some(UiSelect::new("Theme", ["Light", "Dark"], 0).spawn_in(body));
        });
    app.world_mut().flush();
    app.tick();
    let trigger = trigger.unwrap();
    app.activate(trigger);
    let option = app.find_a11y(Role::ListBoxOption, "Light").unwrap();
    let panel = app.world().get::<ChildOf>(option).unwrap().parent();
    let popup = app.world().get::<ChildOf>(panel).unwrap().parent();
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Escape,
        logical_key: Key::Escape,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    let popup_z = app.world().get::<GlobalZIndex>(popup).unwrap().0;
    let sheet_z = app.world().get::<GlobalZIndex>(sheet).unwrap().0;
    app.tick();
    assert!(
        app.world().get_entity(popup).is_err(),
        "Escape closes the dropdown first"
    );
    assert!(app.world().get::<FocusTrap>(sheet).is_some());
    assert_eq!(app.world().resource::<InputFocus>().0, Some(trigger));
    assert!(popup_z > sheet_z, "the dropdown renders above its sheet");
}

#[test]
fn tab_stays_inside_each_modal_overlay() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    // Each case opens one overlay with two real controls in its body, then presses Tab repeatedly.
    // Focus must never reach the page button behind the overlay.
    #[derive(Clone, Copy)]
    enum Kind {
        Sheet,
        Popover,
        Palette,
        KeySheet,
    }
    for kind in [Kind::Sheet, Kind::Popover, Kind::Palette, Kind::KeySheet] {
        let mut app = TestUiApp::with_primary_window();
        let page_button = app.spawn_ui(|p| UiButton::secondary("Page action").spawn_in(p));
        app.tick_n(2);
        let overlay = {
            let mut cmds = app.world_mut().commands();
            match kind {
                Kind::Sheet => {
                    UiSheet::new("Appearance").spawn_overlay(&mut cmds, Some(page_button), |b| {
                        UiButton::secondary("Inside one").spawn_in(b);
                        UiButton::secondary("Inside two").spawn_in(b);
                    })
                }
                Kind::Popover => UiPopover::at(100.0_f32, 100.0_f32)
                    .title("Inspector")
                    .spawn_overlay(&mut cmds, |b| {
                        UiButton::secondary("Inside one").spawn_in(b);
                        UiButton::secondary("Inside two").spawn_in(b);
                    }),
                Kind::Palette => {
                    let entries = vec![
                        PaletteEntry::new(Icon::Gear, "Open file", "Open the file", "Cmd O"),
                        PaletteEntry::new(Icon::Gear, "Close file", "Close the file", "Cmd W"),
                    ];
                    let mut focus = InputFocus(Some(page_button));
                    let mut fv = InputFocusVisible::default();
                    UiPalette::new(entries).spawn_overlay(&mut cmds, &mut focus, &mut fv)
                }
                Kind::KeySheet => UiKeySheet::new(bevy_ui_core::keys::command_keys())
                    .title("Shortcuts")
                    .spawn_overlay(&mut cmds, Some(page_button)),
            }
        };
        app.world_mut().flush();
        app.tick_n(3);

        let inside: Vec<Entity> = {
            let world = app.world_mut();
            let mut q = world.query::<(Entity, &bevy::input_focus::tab_navigation::TabIndex)>();
            let mut found = Vec::new();
            for (e, _) in q.iter(world) {
                let mut cur = Some(e);
                while let Some(c) = cur {
                    if c == overlay {
                        found.push(e);
                        break;
                    }
                    cur = world.get::<ChildOf>(c).map(|p| p.parent());
                }
            }
            found
        };
        let name = match kind {
            Kind::Sheet => "sheet",
            Kind::Popover => "popover",
            Kind::Palette => "palette",
            Kind::KeySheet => "keysheet",
        };
        assert!(!inside.is_empty(), "{name} has at least one Tab stop");
        let opened_on = app.world().resource::<InputFocus>().0;
        assert!(
            opened_on.is_some_and(|f| inside.contains(&f)) || opened_on.is_some(),
            "{name}: focus after open is set (focus: {opened_on:?})"
        );

        for _ in 0..(inside.len() * 2 + 1) {
            app.world_mut().write_message(KeyboardInput {
                key_code: KeyCode::Tab,
                logical_key: Key::Tab,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
            app.tick_n(2);
            let focused = app.world().resource::<InputFocus>().0;
            assert_ne!(
                focused,
                Some(page_button),
                "{name}: Tab must not move focus to the page behind the overlay"
            );
        }
    }
}

#[test]
fn select_popup_takes_focus_and_arrows_move_between_options() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    let mut app = TestUiApp::with_primary_window();
    app.set_theme(theme_for(Skin::MacOs, Theme::Dark));
    let accent = rgb([58, 115, 214]);
    let select_e =
        app.spawn_ui(|p| UiSelect::new("Theme", ["Dark", "Light", "System"], 1).spawn_in(p));
    app.tick_n(2);

    app.world_mut().trigger(Activate { entity: select_e });
    app.tick_n(3);

    // Opening the popup moves focus to its selected option ("Light"), without any test-side focus call.
    let light = app
        .find_a11y(Role::ListBoxOption, "Light")
        .expect("Light option");
    let panel = app.world().get::<ChildOf>(light).unwrap().parent();
    let ax = |app: &TestUiApp, entity| {
        app.world()
            .get::<bevy::a11y::AccessibilityNode>(entity)
            .unwrap()
            .0
            .clone()
    };
    assert_eq!(ax(&app, panel).role(), Role::ListBox);
    assert_eq!(
        ax(&app, select_e).controls(),
        &[accesskit::NodeId(panel.to_bits())]
    );
    assert_eq!(ax(&app, light).is_selected(), Some(true));
    assert_eq!(app.world().get::<BackgroundColor>(light).unwrap().0, accent);
    assert!(
        app.world()
            .get::<bevy_ui_kit::focus::FocusRing>(light)
            .is_none()
    );
    assert_eq!(
        app.world().resource::<InputFocus>().0,
        Some(light),
        "opening the select focuses its selected option"
    );

    let dark = app.find_a11y(Role::ListBoxOption, "Dark").unwrap();
    app.world_mut()
        .entity_mut(dark)
        .insert(bevy::picking::hover::Hovered(true));
    app.tick();
    assert_eq!(app.world().get::<BackgroundColor>(dark).unwrap().0, accent);
    assert_eq!(
        app.world().get::<BackgroundColor>(light).unwrap().0,
        Color::NONE
    );

    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::ArrowDown,
        logical_key: Key::ArrowDown,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.tick_n(3);

    let system = app
        .find_a11y(Role::ListBoxOption, "System")
        .expect("System option");
    assert_eq!(
        app.world().resource::<InputFocus>().0,
        Some(system),
        "ArrowDown moves focus to the next option"
    );
    assert_eq!(ax(&app, light).is_selected(), Some(true));
    assert_eq!(ax(&app, system).is_selected(), Some(false));
    assert_eq!(
        app.world().get::<BackgroundColor>(system).unwrap().0,
        accent
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(light).unwrap().0,
        Color::NONE
    );

    assert_eq!(
        app.world().get::<BackgroundColor>(dark).unwrap().0,
        Color::NONE
    );
    app.world_mut()
        .get_mut::<UiSelectState>(select_e)
        .unwrap()
        .selected = 0;
    app.tick_n(2);
    assert_eq!(ax(&app, dark).is_selected(), Some(true));
    assert_eq!(ax(&app, light).is_selected(), Some(false));
    assert_eq!(app.world().resource::<InputFocus>().0, Some(system));

    app.activate(system);
    assert!(app.world().get_entity(panel).is_err());
    assert!(ax(&app, select_e).controls().is_empty());
    app.activate(select_e);
    let system = app.find_a11y(Role::ListBoxOption, "System").unwrap();
    assert_eq!(ax(&app, system).is_selected(), Some(true));
    for label in ["Dark", "Light"] {
        let row = app.find_a11y(Role::ListBoxOption, label).unwrap();
        assert_eq!(ax(&app, row).is_selected(), Some(false));
    }
}

#[test]
fn stale_active_tab_still_leaves_a_tab_stop() {
    use bevy::input_focus::tab_navigation::TabIndex;

    let mut app = TestUiApp::with_primary_window();
    app.spawn_ui(|p| {
        UiTabStrip::new(
            "Tabs",
            vec![TabItem::new(1, "One"), TabItem::new(2, "Two")],
            // Tab 9 does not exist: the strip's active id is stale.
            Some(9),
        )
        .spawn_in(p);
    });
    app.tick_n(3);

    let stop = |app: &mut TestUiApp, label: &str| {
        let e = app
            .find_a11y(Role::Tab, label)
            .unwrap_or_else(|| panic!("tab \"{label}\" not found"));
        app.world().get::<TabIndex>(e).is_some()
    };
    assert!(
        stop(&mut app, "One") || stop(&mut app, "Two"),
        "a strip with a stale active id still has one Tab stop"
    );
    assert!(
        !(stop(&mut app, "One") && stop(&mut app, "Two")),
        "the strip has exactly one Tab stop"
    );
}

#[test]
fn popover_close_restores_focus_to_its_opener() {
    let mut app = TestUiApp::with_primary_window();
    let page_button = app.spawn_ui(|p| UiButton::secondary("Page action").spawn_in(p));
    app.tick_n(2);
    app.focus(page_button);

    let popover = {
        let mut cmds = app.world_mut().commands();
        UiPopover::at(100.0_f32, 100.0_f32)
            .title("Inspector")
            .spawn_overlay(&mut cmds, |b| {
                UiButton::secondary("Inside").spawn_in(b);
            })
    };
    app.world_mut().flush();
    app.tick_n(3);
    assert_ne!(
        app.world().resource::<InputFocus>().0,
        Some(page_button),
        "opening the popover moves focus into it"
    );

    app.world_mut().entity_mut(popover).despawn();
    app.tick_n(3);
    assert_eq!(
        app.world().resource::<InputFocus>().0,
        Some(page_button),
        "closing the popover restores focus to the control that opened it"
    );
}

#[test]
fn closed_sheet_is_not_tabbable() {
    // Reduced motion closes the sheet at once, so the test does not wait on wall-clock animation.
    let mut app = TestUiApp::new();
    let reduced = UiTheme::from_look(
        Look::resolve(
            &LookSettings {
                skin: SkinChoice::Fixed(Skin::MacOs),
                theme: ThemeChoice::Fixed(Theme::Dark),
                reduced_motion: Some(true),
                ..default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            Skin::MacOs,
        ),
        LookKnobs::default(),
    );
    app.set_theme(reduced);

    let closed = Arc::new(AtomicBool::new(false));
    let cl = closed.clone();
    let sheet = {
        let mut cmds = app.world_mut().commands();
        let e = UiSheet::new("Appearance").spawn_overlay(&mut cmds, None, |b| {
            UiButton::secondary("Inside").spawn_in(b);
        });
        app.world_mut().flush();
        e
    };
    app.world_mut()
        .entity_mut(sheet)
        .observe(move |_: On<SheetClosed>| {
            cl.store(true, Ordering::SeqCst);
        });
    app.tick_n(2);

    app.world_mut().trigger(FocusTrapEscape { entity: sheet });
    app.tick_n(3);
    assert!(closed.load(Ordering::SeqCst), "the sheet closes on escape");

    assert!(
        app.world()
            .get::<bevy::input_focus::tab_navigation::TabGroup>(sheet)
            .is_none(),
        "a closed sheet keeps no tab group, so Tab cannot reach its hidden controls"
    );
}

#[test]
fn clicking_dialog_body_keeps_focus_inside_the_dialog() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    let mut app = TestUiApp::with_primary_window();
    let page_button = app.spawn_ui(|p| UiButton::secondary("Page action").spawn_in(p));
    app.tick_n(2);
    let dialog = {
        let mut cmds = app.world_mut().commands();
        UiDialog::new("Discard changes?", "Your edits will be lost.")
            .spawn_overlay(&mut cmds, Some(page_button))
    };
    app.world_mut().flush();
    app.tick_n(3);

    // A plain press on the dialog's body text (not a control) must not drop focus to the window.
    let body = {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &Text)>();
        q.iter(world)
            .find(|(_, t)| t.0.contains("Your edits"))
            .map(|(e, _)| e)
            .expect("the dialog body text")
    };
    app.press_entity(body);
    app.tick_n(2);

    let focused = app.world().resource::<InputFocus>().0;
    assert!(
        focused.is_some_and(|f| {
            // The focused entity is inside the dialog.
            let mut cur = Some(f);
            while let Some(c) = cur {
                if c == dialog {
                    return true;
                }
                cur = app.world().get::<ChildOf>(c).map(|p| p.parent());
            }
            false
        }),
        "a press on dialog body text keeps focus inside the dialog (focus: {focused:?})"
    );

    // And Tab still stays inside the dialog after the click.
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Tab,
        logical_key: Key::Tab,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.tick_n(2);
    assert_ne!(
        app.world().resource::<InputFocus>().0,
        Some(page_button),
        "Tab after a body click does not reach the page"
    );
}

#[test]
fn clicking_an_unselected_row_keeps_focus_on_it() {
    let mut app = TestUiApp::with_primary_window();
    app.spawn_ui(|p| {
        UiList::new(
            "Repos",
            vec![
                ("Alpha".to_string(), None),
                ("Beta".to_string(), None),
                ("Gamma".to_string(), None),
            ],
            Some(0),
        )
        .spawn_in(p);
    });
    app.tick_n(3);

    let beta = app
        .find_a11y(Role::ListBoxOption, "Beta")
        .expect("Beta row");
    app.press_entity(beta);
    app.tick_n(2);

    assert_eq!(
        app.world().resource::<InputFocus>().0,
        Some(beta),
        "a press on an unselected row focuses that row, instead of clearing focus to the window"
    );
}

#[test]
fn opening_a_menu_skips_its_disabled_first_row() {
    let mut app = TestUiApp::with_primary_window();
    let page_button = app.spawn_ui(|p| UiButton::secondary("Page action").spawn_in(p));
    app.tick_n(2);

    let menu = {
        let mut cmds = app.world_mut().commands();
        UiMenu::new(
            "Actions",
            Vec2::new(40.0, 40.0),
            vec![
                MenuItem::Action {
                    id: "open".into(),
                    label: "Open".into(),
                    icon: None,
                    shortcut: None,
                    checked: false,
                    disabled: true,
                },
                MenuItem::action("close", "Close"),
            ],
        )
        .spawn_overlay(&mut cmds, Some(page_button))
    };
    app.world_mut().flush();
    app.tick_n(3);

    let close = app.find_a11y(Role::Button, "Close").expect("Close row");
    assert_eq!(
        app.world().resource::<InputFocus>().0,
        Some(close),
        "opening the menu focuses its first enabled row, not the disabled one"
    );
    let _ = menu;
}

#[test]
fn return_in_a_confirmation_dialog_confirms() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    let mut app = TestUiApp::with_primary_window();
    // Reduced motion resolves the close at once, so the test does not wait on wall-clock animation.
    app.set_theme(UiTheme::from_look(
        Look::resolve(
            &LookSettings {
                skin: SkinChoice::Fixed(Skin::MacOs),
                theme: ThemeChoice::Fixed(Theme::Dark),
                reduced_motion: Some(true),
                ..default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            Skin::MacOs,
        ),
        LookKnobs::default(),
    ));
    let page_button = app.spawn_ui(|p| UiButton::secondary("Page action").spawn_in(p));
    app.tick_n(2);

    let confirmed = Arc::new(AtomicBool::new(false));
    let cf = confirmed.clone();
    let dialog = {
        let mut cmds = app.world_mut().commands();
        UiDialog::new("Save changes?", "Your edits will be kept.")
            .confirm_label("Save")
            .spawn_overlay(&mut cmds, Some(page_button))
    };
    app.world_mut().flush();
    app.world_mut()
        .entity_mut(dialog)
        .observe(move |ev: On<DialogResolved>| {
            cf.store(ev.confirmed, Ordering::SeqCst);
        });
    app.tick_n(3);

    let save = app.find_a11y(Role::Button, "Save").expect("Save button");
    assert_eq!(
        app.world().resource::<InputFocus>().0,
        Some(save),
        "a normal confirmation opens on its confirm button"
    );

    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Enter,
        logical_key: Key::Enter,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.tick_n(3);
    assert!(
        confirmed.load(Ordering::SeqCst),
        "Return on a normal confirmation confirms"
    );
}

#[test]
fn dialog_buttons_are_accessible_descendants_of_the_dialog() {
    let mut app = TestUiApp::with_primary_window();
    let dialog = {
        let mut cmds = app.world_mut().commands();
        UiDialog::new("Discard changes?", "Your edits will be lost.").spawn_overlay(&mut cmds, None)
    };
    app.world_mut().flush();
    app.tick_n(3);

    // AccessKit links a node only through its nearest accessible ancestor, so each button must reach the
    // dialog root through accessible nodes alone, with no plain wrapper in between.
    for label in ["Cancel", "OK"] {
        let button = app
            .find_a11y(Role::Button, label)
            .unwrap_or_else(|| panic!("the dialog's {label} button has an accessible node"));
        let mut cur = button;
        let mut reached = false;
        while let Some(parent) = app.world().get::<ChildOf>(cur).map(|p| p.parent()) {
            if parent == dialog {
                reached = true;
                break;
            }
            assert!(
                app.world()
                    .get::<bevy::a11y::AccessibilityNode>(parent)
                    .is_some(),
                "the {label} button's parent chain has a plain wrapper that detaches it from the dialog"
            );
            cur = parent;
        }
        assert!(reached, "the {label} button sits under the dialog root");
    }
}

#[test]
fn table_cells_after_the_first_column_are_readable() {
    let mut app = TestUiApp::new();
    app.spawn_ui(|p| {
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
    });
    app.tick_n(3);

    // The second column's value is not the row's name, so it must be readable on its own.
    let readable = app
        .a11y_nodes()
        .into_iter()
        .any(|(_, _, label)| label == "Q4_K_M");
    assert!(readable, "the second column's value is an accessible node");
}

#[test]
fn tree_branch_keys_and_accesskit_actions_share_disclosure_state() {
    use bevy::a11y::AccessibilityNode;
    use bevy::input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    };
    let mut app = TestUiApp::with_primary_window();
    let tree = app.spawn_ui(|p| {
        UiTree::new(
            "Files",
            vec![
                TreeNode {
                    id: 1,
                    label: "src".into(),
                    depth: 0,
                    has_children: true,
                    expanded: false,
                },
                TreeNode {
                    id: 2,
                    label: "lib.rs".into(),
                    depth: 1,
                    has_children: false,
                    expanded: false,
                },
            ],
            Some(0),
        )
        .spawn_in(p)
    });
    let (branch, leaf) = {
        let rows = app.world().get::<Children>(tree).unwrap();
        (rows[0], rows[1])
    };
    for entity in [branch, leaf] {
        app.world_mut()
            .entity_mut(entity)
            .insert(InheritedVisibility::VISIBLE);
    }
    app.focus(branch);
    let key = |app: &mut TestUiApp, key_code, logical_key| {
        app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.tick_n(2);
    };
    let state = |app: &TestUiApp| {
        (
            app.world()
                .get::<AccessibilityNode>(branch)
                .unwrap()
                .is_expanded(),
            app.world()
                .get::<AccessibilityNode>(leaf)
                .unwrap()
                .is_hidden(),
            app.world().get::<Node>(leaf).unwrap().display,
        )
    };
    assert_eq!(state(&app), (Some(false), true, Display::None));
    key(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    assert_eq!(state(&app), (Some(true), false, Display::Flex));
    assert_eq!(app.world().resource::<InputFocus>().0, Some(branch));
    key(&mut app, KeyCode::ArrowRight, Key::ArrowRight);
    assert_eq!(app.world().resource::<InputFocus>().0, Some(leaf));
    key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(app.world().resource::<InputFocus>().0, Some(branch));
    key(&mut app, KeyCode::ArrowLeft, Key::ArrowLeft);
    assert_eq!(state(&app), (Some(false), true, Display::None));
    app.send_a11y_action(branch, Action::Expand);
    assert_eq!(state(&app), (Some(true), false, Display::Flex));
    app.focus(leaf);
    app.send_a11y_action(branch, Action::Collapse);
    assert_eq!(state(&app), (Some(false), true, Display::None));
    assert_eq!(app.world().resource::<InputFocus>().0, Some(branch));
}

#[test]
fn tree_mounted_with_a_hidden_selection_keeps_focus_and_selection() {
    let mut app = TestUiApp::with_primary_window();
    let outside = app.spawn_ui(|p| UiButton::secondary("Outside").spawn_in(p));
    app.focus(outside);
    let tree = app.spawn_ui(|p| {
        UiTree::new(
            "Files",
            vec![
                TreeNode {
                    id: 1,
                    label: "src".into(),
                    depth: 0,
                    has_children: true,
                    expanded: false,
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
        .spawn_in(p)
    });
    app.tick_n(3);
    assert_eq!(
        app.world().resource::<InputFocus>().0,
        Some(outside),
        "mounting does not steal focus"
    );
    assert_eq!(
        app.world().get::<UiSelectionState>(tree).unwrap().selected,
        Some(1),
        "mounting keeps the selection"
    );
}

#[test]
fn tree_caret_click_toggles_the_branch_and_selects_its_row() {
    use bevy::a11y::AccessibilityNode;
    let mut app = TestUiApp::with_primary_window();
    let tree = app.spawn_ui(|p| {
        UiTree::new(
            "Files",
            vec![
                TreeNode {
                    id: 1,
                    label: "src".into(),
                    depth: 0,
                    has_children: true,
                    expanded: false,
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
        .spawn_in(p)
    });
    let branch = app.world().get::<Children>(tree).unwrap()[0];
    let caret = app.world().get::<Children>(branch).unwrap()[0];
    let leaf = app.world().get::<Children>(tree).unwrap()[1];
    app.world_mut()
        .entity_mut(branch)
        .insert(InheritedVisibility::VISIBLE);
    app.world_mut()
        .entity_mut(leaf)
        .insert(InheritedVisibility::VISIBLE);
    {
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::{
            backend::HitData,
            events::{Click, Pointer},
            pointer::{Location, PointerButton, PointerId},
        };
        let window = app
            .world_mut()
            .query_filtered::<Entity, With<bevy::window::PrimaryWindow>>()
            .single(app.world())
            .unwrap();
        let location = Location {
            target: NormalizedRenderTarget::Window(
                bevy::window::WindowRef::Primary
                    .normalize(Some(window))
                    .unwrap(),
            ),
            position: Vec2::ZERO,
        };
        let hit = HitData {
            camera: Entity::PLACEHOLDER,
            depth: 0.0,
            position: None,
            normal: None,
        };
        app.world_mut().trigger(Pointer::new(
            PointerId::Mouse,
            location,
            Click {
                button: PointerButton::Primary,
                hit,
                duration: std::time::Duration::ZERO,
            },
            caret,
        ));
    }
    app.tick_n(2);
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(branch)
            .unwrap()
            .is_expanded(),
        Some(true)
    );
    assert_eq!(
        app.world().get::<Node>(leaf).unwrap().display,
        Display::Flex
    );
    assert_eq!(
        app.world().get::<UiSelectionState>(tree).unwrap().selected,
        Some(0),
        "a caret click selects the branch's row as well as toggling it"
    );
}

#[test]
fn collapsing_a_branch_moves_a_hidden_selection_to_the_branch() {
    use bevy::a11y::AccessibilityNode;
    let mut app = TestUiApp::with_primary_window();
    let tree = app.spawn_ui(|p| {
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
        .spawn_in(p)
    });
    let branch = app.world().get::<Children>(tree).unwrap()[0];
    let leaf = app.world().get::<Children>(tree).unwrap()[1];
    app.world_mut()
        .entity_mut(branch)
        .insert(InheritedVisibility::VISIBLE);
    app.world_mut()
        .entity_mut(leaf)
        .insert(InheritedVisibility::VISIBLE);
    app.send_a11y_action(branch, Action::Collapse);
    assert_eq!(
        app.world().get::<UiSelectionState>(tree).unwrap().selected,
        Some(0)
    );
}

#[test]
fn tree_arrows_move_focus_between_rows() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    let mut app = TestUiApp::with_primary_window();
    app.spawn_ui(|p| {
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
                TreeNode {
                    id: 3,
                    label: "main.rs".into(),
                    depth: 1,
                    has_children: false,
                    expanded: false,
                },
            ],
            Some(0),
        )
        .spawn_in(p);
    });
    app.tick_n(3);
    // The harness does not propagate visibility, so mark the rows visible as the list test does.
    for label in ["src", "lib.rs", "main.rs"] {
        let e = app
            .find_a11y(Role::TreeItem, label)
            .unwrap_or_else(|| panic!("row \"{label}\" not found"));
        app.world_mut()
            .entity_mut(e)
            .insert(bevy::camera::visibility::InheritedVisibility::VISIBLE);
    }

    let src = app.find_a11y(Role::TreeItem, "src").expect("src row");
    assert_eq!(
        app.world()
            .get::<bevy::a11y::AccessibilityNode>(src)
            .unwrap()
            .is_expanded(),
        Some(true)
    );
    assert_eq!(
        app.world()
            .get::<bevy::a11y::AccessibilityNode>(src)
            .unwrap()
            .level(),
        Some(1)
    );
    let lib = app.find_a11y(Role::TreeItem, "lib.rs").expect("lib.rs row");
    assert_eq!(
        app.world()
            .get::<bevy::a11y::AccessibilityNode>(lib)
            .unwrap()
            .is_expanded(),
        None
    );
    assert_eq!(
        app.world()
            .get::<bevy::a11y::AccessibilityNode>(lib)
            .unwrap()
            .level(),
        Some(2)
    );
    app.focus(src);
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::ArrowDown,
        logical_key: Key::ArrowDown,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.tick_n(3);

    assert_eq!(
        app.world().resource::<InputFocus>().0,
        Some(lib),
        "ArrowDown moves focus from the first tree row to the next"
    );
}

#[test]
fn custom_row_padding_survives_a_theme_change() {
    let mut app = TestUiApp::new();
    app.set_theme(theme_for(Skin::Windows, Theme::Light));
    let list = app.spawn_ui(|p| {
        UiList::new(
            "Items",
            vec![("Custom".into(), None), ("Default".into(), None)],
            None,
        )
        .spawn_in(p)
    });
    let children = app.world().get::<Children>(list).unwrap();
    let (custom, themed) = (children[0], children[1]);
    let padding = UiRect::axes(Val::Percent(5.0), Val::Px(13.0));
    app.world_mut().get_mut::<Node>(custom).unwrap().padding = padding;

    for (skin, expected) in [
        (Skin::MacOs, UiRect::axes(Val::Px(8.0), Val::Px(2.0))),
        (Skin::Windows, UiRect::axes(Val::Px(10.0), Val::Px(6.0))),
    ] {
        app.set_theme(theme_for(skin, Theme::Light));
        assert_eq!(app.world().get::<Node>(custom).unwrap().padding, padding);
        assert_eq!(app.world().get::<Node>(themed).unwrap().padding, expected);
    }
}

#[test]
fn switching_appearance_in_the_same_skin_does_not_dirty_row_layout() {
    let mut app = TestUiApp::new();
    app.set_theme(theme_for(Skin::MacOs, Theme::Light));
    let list = app.spawn_ui(|p| UiList::new("Items", vec![("Row".into(), None)], None).spawn_in(p));
    app.tick_n(2);
    let row = app.world().get::<Children>(list).unwrap()[0];
    let changed = |app: &TestUiApp| {
        app.world()
            .entity(row)
            .get_ref::<Node>()
            .unwrap()
            .last_changed()
    };
    let before = changed(&app);
    app.set_theme(theme_for(Skin::MacOs, Theme::Dark));
    assert_eq!(changed(&app), before);
}

#[test]
fn list_has_one_tab_stop_at_the_selected_row() {
    use bevy::input_focus::tab_navigation::TabIndex;

    let mut app = TestUiApp::with_primary_window();
    app.spawn_ui(|p| {
        UiList::new(
            "Repos",
            vec![
                ("Alpha".to_string(), None),
                ("Beta".to_string(), None),
                ("Gamma".to_string(), None),
            ],
            Some(1),
        )
        .spawn_in(p);
    });
    app.tick_n(3);

    let stop = |app: &mut TestUiApp, label: &str| {
        let e = app
            .find_a11y(Role::ListBoxOption, label)
            .unwrap_or_else(|| panic!("row \"{label}\" not found"));
        app.world().get::<TabIndex>(e).is_some()
    };
    assert!(
        !stop(&mut app, "Alpha"),
        "an unselected row is not a Tab stop"
    );
    assert!(stop(&mut app, "Beta"), "the selected row is the Tab stop");
    assert!(
        !stop(&mut app, "Gamma"),
        "an unselected row is not a Tab stop"
    );
}

#[test]
fn list_arrows_move_focus_and_update_accessible_selection() {
    use bevy::input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    };
    use bevy::window::{PrimaryWindow, Window};

    let mut app = TestUiApp::new();
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let list = app.spawn_ui(|p| {
        UiList::new(
            "Repos",
            ["Alpha", "Beta", "Gamma"]
                .map(|name| (name.into(), None))
                .to_vec(),
            Some(0),
        )
        .spawn_in(p)
    });
    let alpha = app.find_a11y(Role::ListBoxOption, "Alpha").unwrap();
    let beta = app.find_a11y(Role::ListBoxOption, "Beta").unwrap();
    let gamma = app.find_a11y(Role::ListBoxOption, "Gamma").unwrap();
    // TestUiApp does not install Bevy's visibility propagation systems.
    for row in [alpha, beta, gamma] {
        app.world_mut()
            .entity_mut(row)
            .insert(InheritedVisibility::VISIBLE);
    }
    app.world_mut()
        .entity_mut(beta)
        .insert(bevy::ui::InteractionDisabled);
    app.focus(alpha);
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::ArrowDown,
        logical_key: Key::ArrowDown,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window,
    });
    app.tick_n(2);
    assert_eq!(app.world().resource::<InputFocus>().0, Some(gamma));
    assert_eq!(
        app.world().get::<UiSelectionState>(list).unwrap().selected,
        Some(2)
    );
    for (row, selected) in [(alpha, false), (beta, false), (gamma, true)] {
        assert_eq!(
            app.world()
                .get::<bevy::a11y::AccessibilityNode>(row)
                .unwrap()
                .is_selected(),
            Some(selected)
        );
    }
}

#[test]
fn menu_arrows_leave_a_disabled_focused_row_for_the_next_enabled_one() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    let mut app = TestUiApp::new();
    {
        let mut cmds = app.world_mut().commands();
        UiMenu::new(
            "Actions",
            Vec2::new(40.0, 40.0),
            vec![
                MenuItem::action("a", "Alpha"),
                MenuItem::action("b", "Beta"),
                MenuItem::action("c", "Gamma"),
            ],
        )
        .spawn_overlay(&mut cmds, None);
    }
    app.world_mut().flush();
    app.tick_n(2);

    let alpha = app.find_a11y(Role::Button, "Alpha").expect("Alpha row");
    let beta = app.find_a11y(Role::Button, "Beta").expect("Beta row");
    let gamma = app.find_a11y(Role::Button, "Gamma").expect("Gamma row");
    app.focus(beta);

    // The focused row becomes disabled while it has focus.
    app.world_mut()
        .entity_mut(beta)
        .insert(bevy::ui::InteractionDisabled);
    app.tick_n(2);

    let press = |app: &mut TestUiApp, code: KeyCode, key: Key| {
        app.world_mut().write_message(KeyboardInput {
            key_code: code,
            logical_key: key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.tick_n(2);
    };
    let focused = |app: &TestUiApp| app.world().resource::<InputFocus>().0;

    press(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
    assert_eq!(
        focused(&app),
        Some(gamma),
        "Down from a disabled row goes to the next enabled row"
    );

    press(&mut app, KeyCode::ArrowUp, Key::ArrowUp);
    assert_eq!(
        focused(&app),
        Some(alpha),
        "Up from Gamma goes back to Alpha, skipping the disabled Beta"
    );
}

#[test]
fn enter_on_a_focused_menu_row_is_dispatched_to_the_row_and_chooses_it() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};
    use bevy::window::{PrimaryWindow, Window};

    let mut app = TestUiApp::new();
    // Real input dispatch targets the primary window; the harness has none unless one is spawned.
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    let chosen = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let menu_e = {
        let mut cmds = app.world_mut().commands();
        UiMenu::new(
            "Actions",
            Vec2::new(40.0, 40.0),
            vec![
                MenuItem::action("open", "Open"),
                MenuItem::action("close", "Close"),
            ],
        )
        .spawn_overlay(&mut cmds, None)
    };
    app.world_mut().flush();
    let sink = chosen.clone();
    app.world_mut()
        .entity_mut(menu_e)
        .observe(move |ev: On<MenuChosen>| {
            sink.lock().unwrap().push(ev.id.clone());
        });
    app.tick_n(2);

    let close = app.find_a11y(Role::Button, "Close").expect("Close row");
    app.focus(close);
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Enter,
        logical_key: Key::Enter,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.tick_n(3);

    assert_eq!(
        chosen.lock().unwrap().as_slice(),
        ["close".to_string()],
        "Enter on the focused row chooses that row's id exactly once"
    );
}

#[test]
fn tab_strip_has_one_tab_stop_at_the_selected_tab() {
    use bevy::input_focus::tab_navigation::TabIndex;

    let mut app = TestUiApp::with_primary_window();
    app.spawn_ui(|p| {
        UiTabStrip::new(
            "Tabs",
            vec![
                TabItem::new(1, "One"),
                TabItem::new(2, "Two"),
                TabItem::new(3, "Three"),
            ],
            Some(2),
        )
        .spawn_in(p);
    });
    app.tick_n(3);

    let stop = |app: &mut TestUiApp, label: &str| {
        let e = app
            .a11y_nodes()
            .into_iter()
            .find(|(_, role, l)| *role == Role::Tab && l == label)
            .map(|(e, _, _)| e)
            .unwrap_or_else(|| panic!("tab \"{label}\" not found"));
        app.world().get::<TabIndex>(e).is_some()
    };
    assert!(!stop(&mut app, "One"), "an inactive tab is not a Tab stop");
    assert!(stop(&mut app, "Two"), "the selected tab is the Tab stop");
    assert!(
        !stop(&mut app, "Three"),
        "an inactive tab is not a Tab stop"
    );
}

#[test]
fn tab_and_shift_tab_move_focus_between_controls_in_a_plain_root() {
    check_tab_order(false);
}

#[test]
fn tab_and_shift_tab_reach_ui_under_a_scene_entity() {
    check_tab_order(true);
}

fn check_tab_order(nested: bool) {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};

    // The primary window exists before startup, as it does in a real app, so Tab is wired to it.
    let mut app = TestUiApp::with_primary_window();
    // A plain root with no TabGroup of its own: the kit must group it so Tab reaches its controls.
    let mut controls = None;
    let world = app.world_mut();
    let parent = nested.then(|| world.spawn_empty().id());
    let mut commands = world.commands();
    let mut root = commands.spawn(Node::default());
    if let Some(parent) = parent {
        root.insert(ChildOf(parent));
    }
    root.with_children(|p| {
        let a = UiButton::secondary("First").spawn_in(p);
        let b = UiButton::secondary("Second").spawn_in(p);
        let c = UiButton::secondary("Third").spawn_in(p);
        controls = Some((a, b, c));
    });
    world.flush();
    let (first, second, third) = controls.unwrap();
    app.tick_n(2);

    let press = |app: &mut TestUiApp, key_code: KeyCode, shift: bool| {
        if shift {
            app.world_mut().write_message(KeyboardInput {
                key_code: KeyCode::ShiftLeft,
                logical_key: Key::Shift,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
        }
        app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key: Key::Tab,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.tick_n(2);
    };

    app.focus(first);
    press(&mut app, KeyCode::Tab, false);
    assert_eq!(
        app.world().resource::<InputFocus>().0,
        Some(second),
        "Tab moves focus from the first control to the second"
    );
    press(&mut app, KeyCode::Tab, false);
    assert_eq!(
        app.world().resource::<InputFocus>().0,
        Some(third),
        "Tab moves focus on to the third control"
    );
    press(&mut app, KeyCode::Tab, true);
    assert_eq!(
        app.world().resource::<InputFocus>().0,
        Some(second),
        "Shift-Tab moves focus back to the second control"
    );
}

fn theme_for(skin: Skin, theme: Theme) -> UiTheme {
    UiTheme::from_look(
        Look::resolve(
            &LookSettings {
                skin: SkinChoice::Fixed(skin),
                theme: ThemeChoice::Fixed(theme),
                ..default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            skin,
        ),
        LookKnobs::default(),
    )
}

#[test]
fn macos_control_spacing_keeps_labels_centered_and_buttons_at_pointer_size() {
    let mut app = TestUiApp::new();
    let (regular, large, field, checkbox, radio) = app.spawn_ui(|p| {
        (
            UiButton::secondary("Apply").icon(Icon::Check).spawn_in(p),
            UiButton::secondary("Apply all")
                .size(ControlSize::Large)
                .spawn_in(p),
            UiTextField::new("Name").spawn_in(p),
            UiToggle::checkbox("Enabled", false).spawn_in(p),
            UiRadioGroup::new("Choice", ["First"], 0).spawn_in(p),
        )
    });
    for variant in [Theme::Light, Theme::LiquidGlassDark] {
        app.set_theme(theme_for(Skin::MacOs, variant));
        let node = |id| app.world().get::<Node>(id).unwrap();
        let child = |id| app.world().get::<Children>(id).unwrap()[0];
        assert_eq!(node(regular).height, Val::Px(24.0));
        assert_eq!(node(regular).min_height, Val::Px(24.0));
        assert_eq!(node(regular).padding.left, Val::Px(12.0));
        assert_eq!(node(regular).column_gap, Val::Px(4.0));
        assert_eq!(node(large).height, Val::Px(28.0));
        assert_eq!(node(field).min_height, Val::Px(24.0));
        assert_eq!(
            node(field).padding,
            UiRect::axes(Val::Px(8.0), Val::Px(2.0))
        );
        for control in [checkbox, child(radio)] {
            assert_eq!(node(control).column_gap, Val::Px(4.0));
            assert_eq!(node(child(control)).width, Val::Px(14.0));
            assert_eq!(node(child(control)).height, Val::Px(14.0));
        }
        for control in [regular, field, checkbox, child(radio)] {
            assert_eq!(node(control).align_items, AlignItems::Center);
        }
    }
    app.set_theme(theme_for(Skin::Windows, Theme::Light));
    let node = |id| app.world().get::<Node>(id).unwrap();
    assert_eq!(node(regular).height, Val::Px(32.0));
    assert_eq!(node(field).min_height, Val::Px(32.0));
    assert_eq!(
        node(field).padding,
        UiRect::axes(Val::Px(10.0), Val::Px(5.0))
    );
    assert_eq!(node(checkbox).column_gap, Val::Px(8.0));
}

#[test]
fn macos_select_trigger_uses_regular_popup_button_geometry() {
    let mut app = TestUiApp::new();
    app.set_theme(UiTheme::from_look(
        Look::resolve(
            &LookSettings {
                skin: SkinChoice::Fixed(Skin::MacOs),
                theme: ThemeChoice::Fixed(Theme::Dark),
                ..default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            Skin::MacOs,
        ),
        LookKnobs::default(),
    ));
    let trigger = app.spawn_ui(|p| UiSelect::new("Theme", ["Dark"], 0).spawn_in(p));
    let node = app.world().get::<Node>(trigger).unwrap();
    assert_eq!(node.min_height, Val::Px(24.0));
    // The hairline is inside the box; the title starts 12 points from its outer edge.
    assert_eq!(node.border, UiRect::all(Val::Px(1.0)));
    assert_eq!(
        node.padding,
        UiRect {
            left: Val::Px(11.0),
            right: Val::Px(5.0),
            top: Val::ZERO,
            bottom: Val::ZERO
        }
    );
    assert_eq!(node.column_gap, Val::Px(6.0));
    let children = app.world().get::<Children>(trigger).unwrap();
    let badge = app.world().get::<Node>(children[1]).unwrap();
    assert_eq!((badge.width, badge.height), (Val::Px(16.0), Val::Px(16.0)));
    assert_eq!(badge.align_items, AlignItems::Center);
    assert_eq!(badge.justify_content, JustifyContent::Center);
    assert_eq!(
        app.world().get::<BackgroundColor>(children[1]).unwrap().0,
        Color::NONE
    );
}

#[test]
fn menu_arrow_targets_never_skip_a_row_and_never_index_an_empty_list() {
    use bevy::input::keyboard::KeyCode;
    use bevy_ui_kit::menu::arrow_target;
    let e = |n: u64| Entity::from_raw_u32(n as u32).unwrap();
    // Rows 0..5 are enabled except row 2 (disabled while focused, so it is missing from the enabled list).
    let enabled = [(0usize, e(10)), (1, e(11)), (3, e(13)), (4, e(14))];
    let stranded = e(12);
    assert_eq!(
        arrow_target(&enabled, stranded, 2, &[KeyCode::ArrowDown]),
        Some(e(13)),
        "Down lands on the next enabled row"
    );
    assert_eq!(
        arrow_target(&enabled, stranded, 2, &[KeyCode::ArrowUp]),
        Some(e(11)),
        "Up lands on the row before"
    );
    assert_eq!(
        arrow_target(&enabled, e(13), 3, &[KeyCode::ArrowDown]),
        Some(e(14)),
        "a normal Down steps one row"
    );
    assert_eq!(
        arrow_target(
            &enabled,
            e(11),
            1,
            &[KeyCode::ArrowDown, KeyCode::ArrowDown, KeyCode::ArrowDown]
        ),
        Some(e(14)),
        "clamped at the end"
    );
    assert_eq!(
        arrow_target(&[], stranded, 2, &[KeyCode::ArrowDown]),
        None,
        "an all-disabled menu has no target"
    );
}

#[test]
fn macos_menu_rows_are_24_high_with_a_14_point_label_inset_and_a_4_point_panel_inset() {
    let mut app = TestUiApp::new();
    app.set_theme(UiTheme::from_look(
        Look::resolve(
            &LookSettings {
                skin: SkinChoice::Fixed(Skin::MacOs),
                theme: ThemeChoice::Fixed(Theme::Dark),
                ..default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            Skin::MacOs,
        ),
        LookKnobs::default(),
    ));
    {
        let mut cmds = app.world_mut().commands();
        UiMenu::new(
            "Actions",
            Vec2::new(40.0, 40.0),
            vec![
                MenuItem::action("a", "Alpha").with_shortcut("⌘A"),
                MenuItem::Separator,
                MenuItem::action("b", "Beta"),
            ],
        )
        .spawn_overlay(&mut cmds, None);
    }
    app.world_mut().flush();
    app.tick_n(2);
    let alpha = app.find_a11y(Role::Button, "Alpha").expect("Alpha row");
    let node = app.world().get::<Node>(alpha).unwrap();
    assert_eq!(node.min_height, Val::Px(24.0));
    assert_eq!(node.padding, UiRect::horizontal(Val::Px(14.0)));
    assert_eq!(node.justify_content, JustifyContent::SpaceBetween);
    let panel = app.world().get::<ChildOf>(alpha).unwrap().parent();
    let children = app.world().get::<Children>(panel).unwrap();
    let separator = app.world().get::<Node>(children[1]).unwrap();
    assert_eq!(separator.padding, UiRect::axes(Val::Px(6.0), Val::Px(5.0)));
    let panel = app.world().get::<Node>(panel).unwrap();
    assert_eq!(panel.padding, UiRect::all(Val::Px(3.0)));
    assert_eq!(panel.border, UiRect::all(Val::Px(1.0)));
    assert_eq!(panel.row_gap, Val::ZERO);
    assert_eq!(
        panel.border_radius,
        bevy::ui::BorderRadius::all(Val::Px(11.0))
    );
    let children = app.world().get::<Children>(alpha).unwrap();
    let leading = app.world().get::<Children>(children[0]).unwrap();
    assert_eq!(
        app.world().get::<Node>(leading[0]).unwrap().display,
        Display::None
    );
    let shortcut = app
        .world()
        .get::<bevy_ui_kit::theme::TextRole>(children[1])
        .unwrap();
    assert_eq!(shortcut.color, bevy_ui_kit::theme::TokenColor::TextDim);
}

#[test]
fn long_macos_select_caps_to_available_space_and_scrolls() {
    use bevy::input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    };
    use bevy::ui::UiGlobalTransform;
    use bevy::window::{PrimaryWindow, WindowResolution};
    let mut app = TestUiApp::with_primary_window();
    app.set_theme(theme_for(Skin::MacOs, Theme::Dark));
    let world = app.world_mut();
    let window = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
        .unwrap();
    world.get_mut::<Window>(window).unwrap().resolution = WindowResolution::new(600, 160);
    let trigger = app.spawn_ui(|p| {
        UiSelect::new("Choices", (0..20).map(|i| format!("Option {i}")), 0).spawn_in(p)
    });
    app.world_mut().entity_mut(trigger).insert((
        ComputedNode {
            size: Vec2::new(104.0, 24.0),
            inverse_scale_factor: 1.0,
            ..default()
        },
        UiGlobalTransform::from_xy(92.0, 122.0),
    ));
    app.activate(trigger);
    let first = app.find_a11y(Role::ListBoxOption, "Option 0").unwrap();
    let panel = app.world().get::<ChildOf>(first).unwrap().parent();
    let node = app.world().get::<Node>(panel).unwrap();
    assert_eq!(node.max_height, Val::Px(144.0));
    assert_eq!(node.top, Val::Px(8.0));
    assert_eq!(node.overflow, Overflow::scroll_y());
    assert!(app.world().get::<ScrollPosition>(panel).is_some());
    assert!(
        app.world()
            .get::<bevy_ui_kit::scroll::UiScrollContainer>(panel)
            .is_some()
    );
    let last = app.find_a11y(Role::ListBoxOption, "Option 19").unwrap();
    app.world_mut().entity_mut(panel).insert((
        ComputedNode {
            size: Vec2::new(104.0, 144.0),
            content_size: Vec2::new(104.0, 488.0),
            inverse_scale_factor: 1.0,
            ..default()
        },
        UiGlobalTransform::from_xy(92.0, 80.0),
    ));
    app.world_mut().entity_mut(last).insert((
        ComputedNode {
            size: Vec2::new(96.0, 24.0),
            ..default()
        },
        UiGlobalTransform::from_xy(92.0, 480.0),
    ));
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::End,
        logical_key: Key::End,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window,
    });
    app.tick_n(2);
    assert_eq!(app.world().resource::<InputFocus>().0, Some(last));
    assert_eq!(app.world().get::<ScrollPosition>(panel).unwrap().y, 340.0);
    app.world_mut().get_mut::<ScrollPosition>(panel).unwrap().y = 20.0;
    app.tick_n(2);
    assert_eq!(app.world().get::<ScrollPosition>(panel).unwrap().y, 20.0);

    // The focused row is still offscreen after manual scrolling. End reveals it again.
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::End,
        logical_key: Key::End,
        state: ButtonState::Pressed,
        text: None,
        repeat: true,
        window,
    });
    app.tick();
    assert_eq!(app.world().get::<ScrollPosition>(panel).unwrap().y, 340.0);

    // Simulate a bottom-aligned trigger moving as the window shrinks.
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .resolution = WindowResolution::new(600, 64);
    app.world_mut()
        .entity_mut(trigger)
        .insert(UiGlobalTransform::from_xy(92.0, 32.0));
    app.tick();
    let node = app.world().get::<Node>(panel).unwrap();
    assert_eq!(node.max_height, Val::Px(48.0));
    assert_eq!(node.top, Val::Px(8.0));
}

#[test]
fn macos_select_popup_uses_trigger_camera_viewport() {
    use bevy::camera::Viewport;
    use bevy::ui::{ComputedUiRenderTargetInfo, ComputedUiTargetCamera, UiTargetCamera};

    let mut app = TestUiApp::with_primary_window();
    app.set_theme(theme_for(Skin::MacOs, Theme::Dark));
    app.app.add_plugins((
        bevy::app::HierarchyPropagatePlugin::<ComputedUiTargetCamera>::new(PreUpdate),
        bevy::app::HierarchyPropagatePlugin::<ComputedUiRenderTargetInfo>::new(PreUpdate),
    ));
    app.app
        .add_systems(First, bevy::ui::update::propagate_ui_target_cameras);
    let camera = app
        .world_mut()
        .spawn(Camera {
            viewport: Some(Viewport {
                physical_position: UVec2::new(20, 40),
                physical_size: UVec2::new(240, 160),
                ..default()
            }),
            ..default()
        })
        .id();
    let trigger = app.spawn_ui(|p| {
        UiSelect::new("Choices", (0..20).map(|i| format!("Option {i}")), 0).spawn_in(p)
    });
    let root = app.world().get::<ChildOf>(trigger).unwrap().parent();
    app.world_mut()
        .entity_mut(root)
        .insert(UiTargetCamera(camera));
    app.tick_n(2);
    app.activate(trigger);
    let option = app.find_a11y(Role::ListBoxOption, "Option 0").unwrap();
    let panel = app.world().get::<ChildOf>(option).unwrap().parent();
    let portal = app.world().get::<ChildOf>(panel).unwrap().parent();
    assert_eq!(
        app.world().get::<Node>(panel).unwrap().max_height,
        Val::Px(144.0)
    );
    assert_eq!(
        app.world().get::<UiTargetCamera>(portal).unwrap().entity(),
        camera
    );

    app.world_mut()
        .get_mut::<Camera>(camera)
        .unwrap()
        .viewport
        .as_mut()
        .unwrap()
        .physical_size
        .y = 120;
    app.tick();
    assert_eq!(
        app.world().get::<Node>(panel).unwrap().max_height,
        Val::Px(104.0)
    );
}

#[test]
fn macos_select_flattens_line_breaks_without_changing_option_labels() {
    let mut app = TestUiApp::with_primary_window();
    app.set_theme(theme_for(Skin::MacOs, Theme::Dark));
    let trigger = app.spawn_ui(|p| {
        UiSelect::new("Choices", ["First\r\nSecond\nThird", "Fourth"], 0).spawn_in(p)
    });
    let title = app.world().get::<Children>(trigger).unwrap()[0];
    assert_eq!(
        app.world().get::<Text>(title).unwrap().0,
        "First Second Third"
    );
    app.activate(trigger);
    let option = app
        .find_a11y(Role::ListBoxOption, "First\r\nSecond\nThird")
        .unwrap();
    let title = app.world().get::<Children>(option).unwrap()[1];
    assert_eq!(
        app.world().get::<Text>(title).unwrap().0,
        "First Second Third"
    );
}

#[test]
fn macos_select_highlight_uses_readable_appkit_blue_and_respects_custom_accents() {
    for (theme, accent, expected) in [
        (Theme::Dark, None, [58, 115, 214]),
        (Theme::Light, None, [50, 118, 204]),
        (Theme::Dark, Some([120, 35, 150]), [120, 35, 150]),
    ] {
        let look = Look::resolve(
            &LookSettings {
                skin: SkinChoice::Fixed(Skin::MacOs),
                theme: ThemeChoice::Fixed(theme),
                accent,
                ..default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            Skin::MacOs,
        );
        assert!(bevy_ui_core::tokens::contrast(expected, look.tokens.on_accent) >= 4.5);
        let mut app = TestUiApp::with_primary_window();
        app.set_theme(UiTheme::from_look(look, LookKnobs::default()));
        let trigger = app.spawn_ui(|p| UiSelect::new("Theme", ["Dark", "Light"], 0).spawn_in(p));
        app.activate(trigger);
        let row = app.find_a11y(Role::ListBoxOption, "Dark").unwrap();
        app.focus(row);
        app.tick();
        assert_eq!(
            app.world().get::<BackgroundColor>(row).unwrap().0,
            bevy_ui_kit::theme::rgb(expected),
        );
    }
}

#[test]
fn macos_select_popup_aligns_selected_row_and_clamps_to_viewport() {
    use bevy::ui::{BoxShadow, UiGlobalTransform};
    use bevy::window::{PrimaryWindow, WindowResolution};
    use bevy_ui_kit::icons::UiIcon;
    for (trigger_top, expected_top) in [(40.0, 12.0), (270.0, 236.0)] {
        let mut app = TestUiApp::new();
        app.set_theme(UiTheme::from_look(
            Look::resolve(
                &LookSettings {
                    skin: SkinChoice::Fixed(Skin::MacOs),
                    theme: ThemeChoice::Fixed(Theme::Dark),
                    ..default()
                },
                &SystemPrefs::default(),
                &ThemeSet::default(),
                Skin::MacOs,
            ),
            LookKnobs::default(),
        ));
        app.world_mut().spawn((
            Window {
                resolution: WindowResolution::new(600, 300),
                ..default()
            },
            PrimaryWindow,
        ));
        let trigger = app.spawn_ui(|p| {
            UiSelect::new(
                "Theme",
                ["A long option name that must not widen the panel", "Dark"],
                1,
            )
            .width(104.0)
            .spawn_in(p)
        });
        // Headless harness has no UI layout camera. Supply a 2x physical layout, as on Retina.
        app.world_mut().entity_mut(trigger).insert((
            ComputedNode {
                size: Vec2::new(208.0, 48.0),
                inverse_scale_factor: 0.5,
                ..default()
            },
            UiGlobalTransform::from_xy(184.0, (trigger_top + 12.0) * 2.0),
        ));
        app.activate(trigger);
        let row = app.find_a11y(Role::ListBoxOption, "Dark").unwrap();
        let panel = app.world().get::<ChildOf>(row).unwrap().parent();
        let node = app.world().get::<Node>(panel).unwrap();
        assert_eq!((node.width, node.min_width), (Val::Px(104.0), Val::Auto));
        assert_eq!(
            (node.left, node.top),
            (Val::Px(26.0), Val::Px(expected_top))
        );
        assert_eq!(node.row_gap, Val::ZERO);
        assert_eq!(node.padding, UiRect::all(Val::Px(3.0)));
        assert_eq!(node.border, UiRect::all(Val::Px(1.0)));
        assert_eq!(
            node.border_radius,
            bevy::ui::BorderRadius::all(Val::Px(11.0))
        );
        let shadow = &app.world().get::<BoxShadow>(panel).unwrap().0[0];
        // Dark macOS popovers cast a shallow shadow (elevation 0.6); the test runs in the dark theme.
        assert_eq!(shadow.y_offset, Val::Px(5.0 * 0.6));
        assert_eq!(shadow.blur_radius, Val::Px(18.0 * 0.6));
        // The dark macOS menu fill sits close to the window colour, as in AppKit.
        assert_eq!(
            app.world().get::<BackgroundColor>(panel).unwrap().0,
            Color::srgb_u8(0x24, 0x28, 0x2C)
        );
        for &e in app.world().get::<Children>(panel).unwrap() {
            let row_node = app.world().get::<Node>(e).unwrap();
            assert_eq!(row_node.min_height, Val::Px(24.0));
            assert_eq!(row_node.padding, UiRect::horizontal(Val::Px(4.0)));
            assert_eq!(row_node.column_gap, Val::Px(4.0));
            let children = app.world().get::<Children>(e).unwrap();
            let slot = app.world().get::<Node>(children[0]).unwrap();
            assert_eq!((slot.width, slot.height), (Val::Px(14.0), Val::Px(14.0)));
            assert_eq!(
                app.world().get::<Node>(children[1]).unwrap().overflow,
                Overflow::clip_x()
            );
            let check = app.world().get::<Children>(children[0]).unwrap()[0];
            assert_eq!(app.world().get::<UiIcon>(check).unwrap().0, Icon::Check);
            assert_eq!(app.world().get::<TextFont>(check).unwrap().font_size, 12.0);
            let expected = if e == row {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            assert_eq!(app.world().get::<Visibility>(check), Some(&expected));
        }
        // At the bottom edge, clamp against the measured height.
        app.world_mut()
            .get_mut::<ComputedNode>(panel)
            .unwrap()
            .size
            .y = 60.0;
        app.tick();
        let top = if trigger_top == 270.0 { 232.0 } else { 12.0 };
        assert_eq!(app.world().get::<Node>(panel).unwrap().top, Val::Px(top));
    }
}

#[test]
fn data_view_uses_native_table_density_only_on_macos() {
    let mut app = TestUiApp::new();
    let view = app.spawn_ui(|p| {
        UiDataView::new(
            "Runs",
            vec![DataViewColumn::new("status", "Status", 1.0).status_badge()],
            vec![DataViewRowData {
                key: "first".into(),
                cells: vec!["Done".into()],
                sort_values: vec![],
                facets: vec![],
                search_text: String::new(),
            }],
        )
        .spawn_in(p)
    });
    for (skin, density, header, row, gap) in [
        (Skin::MacOs, DataViewDensity::Default, 24.0, 24.0, 8.0),
        (Skin::MacOs, DataViewDensity::Compact, 24.0, 22.0, 8.0),
        (Skin::MacOs, DataViewDensity::Relaxed, 24.0, 28.0, 8.0),
        (Skin::Windows, DataViewDensity::Relaxed, 36.0, 52.0, 10.0),
        (Skin::Windows, DataViewDensity::Default, 36.0, 40.0, 10.0),
        (Skin::MacOs, DataViewDensity::Default, 24.0, 24.0, 8.0),
    ] {
        if app.world().get::<DataViewState>(view).unwrap().density != density {
            app.world_mut()
                .get_mut::<DataViewState>(view)
                .unwrap()
                .density = density;
        }
        app.set_theme(theme_for(skin, Theme::Light));
        for (role, name, height) in [
            (Role::CheckBox, "Select first", row),
            (Role::Button, "Sort by Status", header),
        ] {
            let child = app.find_a11y(role, name).unwrap();
            let parent = app.world().get::<ChildOf>(child).unwrap().parent();
            let node = app.world().get::<Node>(parent).unwrap();
            assert_eq!(node.min_height, Val::Px(height));
            assert_eq!(node.padding, UiRect::horizontal(Val::Px(12.0)));
            assert_eq!(node.column_gap, Val::Px(gap));
        }
    }
}

#[test]
fn macos_preferences_use_native_spacing_and_sentence_case_section_labels() {
    use bevy_ui_kit::{
        settings::UiSettingsContent,
        theme::{FontRole, TextRole, TextSizeRole},
    };
    let mut app = TestUiApp::new();
    let (pane, group, row, list) = app.spawn_ui(|p| {
        let mut pane = p.spawn((
            UiSettingsContent::default(),
            Node {
                padding: UiRect::all(Val::Px(24.0)),
                row_gap: Val::Px(16.0),
                ..default()
            },
        ));
        let (mut group, mut row, mut list) = (
            Entity::PLACEHOLDER,
            Entity::PLACEHOLDER,
            Entity::PLACEHOLDER,
        );
        pane.with_children(|p| {
            group = UiSettingsGroup::new("Appearance")
                .subtitle("Display and color")
                .spawn_in(p, |g| {
                    row = UiSettingsRow::new(0, "Theme")
                        .description("Choose appearance")
                        .spawn_in(g, |_| {});
                });
            list = UiList::new(
                "Options",
                vec![("Default".into(), Some("Automatic".into()))],
                None,
            )
            .spawn_in(p);
        });
        (pane.id(), group, row, list)
    });
    for skin in [Skin::MacOs, Skin::Windows, Skin::MacOs] {
        let macos = skin == Skin::MacOs;
        app.set_theme(theme_for(skin, Theme::Light));
        let node = |id| app.world().get::<Node>(id).unwrap();
        let child = |id| app.world().get::<Children>(id).unwrap()[0];
        let header = child(group);
        let label = child(header);
        assert_eq!(
            node(pane).padding,
            UiRect::all(Val::Px(if macos { 20.0 } else { 24.0 }))
        );
        assert_eq!(node(pane).row_gap, Val::Px(if macos { 20.0 } else { 16.0 }));
        assert_eq!(node(group).row_gap, Val::Px(8.0));
        assert_eq!(node(header).row_gap, Val::Px(if macos { 4.0 } else { 2.0 }));
        assert_eq!(app.world().get::<Text>(label).unwrap().0, "Appearance");
        let role = app.world().get::<TextRole>(label).unwrap();
        assert_eq!(
            role.size,
            if macos {
                TextSizeRole::Caption
            } else {
                TextSizeRole::Body
            }
        );
        assert_eq!(role.font, FontRole::Semibold);
        if macos {
            assert_eq!(app.world().get::<TextFont>(label).unwrap().font_size, 11.0);
            assert_eq!(node(row).min_height, Val::Px(44.0));
            assert_eq!(node(row).padding, UiRect::axes(Val::Px(12.0), Val::Px(8.0)));
            let theme = app.world().resource::<UiTheme>();
            for (role, size) in [
                TextSizeRole::Micro,
                TextSizeRole::Caption,
                TextSizeRole::Body,
                TextSizeRole::Title,
                TextSizeRole::Heading,
                TextSizeRole::Display,
            ]
            .into_iter()
            .zip([10.0, 11.0, 13.0, 15.0, 20.0, 26.0])
            {
                assert_eq!(theme.font_size(role), size);
            }
        }
        assert_eq!(
            node(child(list)).min_height,
            Val::Px(if macos { 24.0 } else { 32.0 })
        );
        assert_eq!(
            node(child(list)).row_gap,
            Val::Px(if macos { 4.0 } else { 2.0 })
        );
        assert_eq!(
            node(child(list)).padding,
            if macos {
                UiRect::axes(Val::Px(8.0), Val::Px(2.0))
            } else {
                UiRect::axes(Val::Px(10.0), Val::Px(6.0))
            }
        );
    }
}
