//! The AccessKit foundation gate (task K9): every kit widget draws a frame in a headless harness and publishes a node with the
//! right role, a non-empty name and the right flags. A widget that publishes no node, or a node with an empty name, fails.
//!
//! Nothing opens a window: `a11y::tree_of` runs egui on a bare `Context` with AccessKit on and reads the tree update.

use bevy_ui_kit::a11y::{self, NodeInfo, Politeness, Tree};
use bevy_ui_kit::button::{Button, Kind, Motion, State};
use bevy_ui_kit::chip::{self, ChipKind};
use bevy_ui_kit::dialog::{self, Dialog};
use bevy_ui_kit::diff::{self, DiffOptions};
use bevy_ui_kit::egui::{self, Id, Ui, accesskit};
use bevy_ui_kit::field::TextField;
use bevy_ui_kit::list::{ListState, list};
use bevy_ui_kit::markdown;
use bevy_ui_kit::menu::{self, Item, Menu};
use bevy_ui_kit::pane::{Pane, PaneAction, PaneRole};
use bevy_ui_kit::select::Select;
use bevy_ui_kit::sheet::Sheet;
use bevy_ui_kit::split::{self, SplitDir, SplitOptions};
use bevy_ui_kit::tabs::{self, TabItem, TabStrip};
use bevy_ui_kit::toast::{Spec, Toasts};
use bevy_ui_kit::toggle::{Segmented, Toggle, ToggleKind};
use bevy_ui_kit::tree::{TreeNode, TreeState, tree};
use bevy_ui_kit::virtual_list::{RowInfo, VirtualOptions, virtual_list};
use bevy_ui_core::tokens::{Theme, Tokens};

use accesskit::{Role, Toggled};

const M: Motion = Motion::REDUCED;

fn tokens() -> Tokens {
    Tokens::for_theme(Theme::Dark, false)
}

/// Two frames, so anything that needs a frame of state (focus, layout) has it.
fn tree_of(run: impl FnMut(&mut Ui)) -> Tree {
    Tree {
        nodes: a11y::tree_after(2, egui::vec2(1280.0, 900.0), run),
    }
}

fn of_ctx(run: impl FnMut(&egui::Context)) -> Tree {
    Tree {
        nodes: a11y::tree_of_ctx(3, egui::vec2(1280.0, 900.0), run),
    }
}

/// The gate itself: the node exists, has the role, and its name is not blank.
fn gate<'a>(tree: &'a Tree, role: Role, name: &str) -> &'a NodeInfo {
    let n = tree.one(role, name);
    assert!(n.named(), "{role:?} {name:?} has a blank name");
    n
}

// ---------------------------------------------------------------- controls

#[test]
fn buttons_publish_a_named_button_with_their_flags() {
    let t = tokens();
    let tree = tree_of(|ui| {
        Button::new(Kind::Primary, "Save").show(ui, &t, M);
        Button::new(Kind::Secondary, "Later")
            .enabled(false)
            .show(ui, &t, M);
        Button::new(Kind::Ghost, "Working")
            .busy(true)
            .show(ui, &t, M);
        Button::icon_only(Kind::Secondary, "+", "Add agent").show(ui, &t, M);
    });
    let save = gate(&tree, Role::Button, "Save");
    assert!(!save.disabled && !save.busy && save.interactive());
    assert!(gate(&tree, Role::Button, "Later").disabled);
    assert!(gate(&tree, Role::Button, "Working").busy);
    gate(&tree, Role::Button, "Add agent");
}

#[test]
fn chips_publish_a_labelled_node_with_their_words() {
    let t = tokens();
    let tree = tree_of(|ui| {
        for k in ChipKind::ALL {
            chip::chip(ui, &t, k, k.caption());
        }
    });
    for k in ChipKind::ALL {
        gate(&tree, Role::Label, k.caption());
    }
}

#[test]
fn fields_publish_text_and_search_inputs_with_disabled() {
    let t = tokens();
    let tree = tree_of(|ui| {
        let (mut a, mut b, mut c) = (String::new(), String::new(), String::new());
        TextField::new(&mut a, "Branch name")
            .id_salt("a")
            .show(ui, &t);
        TextField::search(&mut b, "Search agents")
            .id_salt("b")
            .show(ui, &t);
        TextField::new(&mut c, "Locked")
            .enabled(false)
            .id_salt("c")
            .show(ui, &t);
    });
    gate(&tree, Role::TextInput, "Branch name");
    gate(&tree, Role::SearchInput, "Search agents");
    assert!(gate(&tree, Role::TextInput, "Locked").disabled);
}

#[test]
fn toggles_publish_their_kind_and_checked_state() {
    let t = tokens();
    let tree = tree_of(|ui| {
        Toggle::new(ToggleKind::Switch, true, "Notifications")
            .id_salt("s")
            .show(ui, &t, M);
        Toggle::new(ToggleKind::Checkbox, false, "Wrap lines")
            .id_salt("c")
            .show(ui, &t, M);
        Toggle::new(ToggleKind::Radio, true, "Dark")
            .id_salt("r")
            .show(ui, &t, M);
        Toggle::new(ToggleKind::Checkbox, false, "Frozen")
            .enabled(false)
            .id_salt("d")
            .show(ui, &t, M);
    });
    assert_eq!(
        gate(&tree, Role::Switch, "Notifications").toggled,
        Some(Toggled::True)
    );
    assert_eq!(
        gate(&tree, Role::CheckBox, "Wrap lines").toggled,
        Some(Toggled::False)
    );
    assert_eq!(
        gate(&tree, Role::RadioButton, "Dark").toggled,
        Some(Toggled::True)
    );
    assert!(gate(&tree, Role::CheckBox, "Frozen").disabled);
}

#[test]
fn a_segmented_control_is_a_named_radio_group_of_named_radios() {
    let t = tokens();
    let tree = tree_of(|ui| {
        let mut sel = 1usize;
        Segmented::new("View", &["List", "Grid"]).show(ui, &t, &mut sel);
    });
    gate(&tree, Role::RadioGroup, "View");
    assert_eq!(
        gate(&tree, Role::RadioButton, "Grid").toggled,
        Some(Toggled::True)
    );
    assert_eq!(
        gate(&tree, Role::RadioButton, "List").toggled,
        Some(Toggled::False)
    );
}

#[test]
fn a_select_is_a_named_combo_box() {
    let t = tokens();
    let tree = tree_of(|ui| {
        let mut sel = 0usize;
        Select::new("Theme", &["Dark", "Light"]).show(ui, &t, M, &mut sel);
    });
    let combo = tree.by_role(Role::ComboBox);
    assert_eq!(combo.len(), 1);
    assert!(combo[0].named(), "the combo box has a name");
    assert!(combo[0].name.as_deref().unwrap().contains("Theme"));
}

// ---------------------------------------------------------------- lists

#[test]
fn a_list_is_a_named_list_of_rows_with_set_size_position_and_selection() {
    let t = tokens();
    let tree = tree_of(|ui| {
        let mut st = ListState::default();
        st.select(1, None);
        ui.allocate_ui(egui::vec2(300.0, 100.0), |ui| {
            list(
                ui,
                "l",
                &t,
                &mut st,
                "Agents",
                3,
                24.0,
                |i| RowInfo::new(format!("Agent {}", i + 1)),
                |_, _| {},
            );
        });
    });
    let l = gate(&tree, Role::List, "Agents");
    assert_eq!(l.size_of_set, Some(3));
    let row = gate(&tree, Role::ListItem, "Agent 2");
    assert_eq!(
        (row.selected, row.size_of_set, row.position_in_set),
        (Some(true), Some(3), Some(2))
    );
    assert_eq!(gate(&tree, Role::ListItem, "Agent 1").selected, Some(false));
}

#[test]
fn a_tree_publishes_levels_and_expanded_state() {
    let t = tokens();
    let nodes = vec![
        TreeNode {
            key: 1,
            level: 0,
            label: "repo".into(),
            has_children: true,
        },
        TreeNode {
            key: 2,
            level: 1,
            label: "src".into(),
            has_children: false,
        },
    ];
    let tree_nodes = tree_of(|ui| {
        let mut st = TreeState::default();
        st.set_expanded(1, true);
        ui.allocate_ui(egui::vec2(300.0, 100.0), |ui| {
            tree(
                ui,
                "t",
                &t,
                &mut st,
                "Files",
                &nodes,
                24.0,
                true,
                |_, _, _, _| {},
            );
        });
    });
    gate(&tree_nodes, Role::Tree, "Files");
    let repo = gate(&tree_nodes, Role::TreeItem, "repo");
    assert_eq!((repo.level, repo.expanded), (Some(1), Some(true)));
    assert_eq!(gate(&tree_nodes, Role::TreeItem, "src").level, Some(2));
}

#[test]
fn a_virtual_list_names_only_the_rows_it_draws() {
    let t = tokens();
    let tree = tree_of(|ui| {
        let mut st = ListState::default();
        let opts = VirtualOptions {
            name: "Events",
            row_height: 24.0,
            count: 10_000,
            height: Some(96.0),
            reduced_motion: true,
            ..VirtualOptions::default()
        };
        ui.allocate_ui(egui::vec2(300.0, 96.0), |ui| {
            virtual_list(
                ui,
                "v",
                &t,
                &mut st,
                &opts,
                |i| RowInfo::new(format!("Event {i}")),
                |_, _| {},
            );
        });
    });
    let l = gate(&tree, Role::List, "Events");
    assert_eq!(l.size_of_set, Some(10_000));
    let rows = tree.by_role(Role::ListItem);
    assert!(
        !rows.is_empty() && rows.len() < 20,
        "{} rows built",
        rows.len()
    );
    assert!(rows.iter().all(|r| r.named()));
}

// ---------------------------------------------------------------- shell

#[test]
fn tabs_publish_a_tab_list_tabs_close_buttons_and_a_labelled_panel() {
    let t = tokens();
    let items = [TabItem::new(1, "shell"), TabItem::new(2, "logs").dirty()];
    let tree = tree_of(|ui| {
        let out = TabStrip::new("s", "Tabs for agent-1", &items, Some(1))
            .add_button("New tab")
            .show(ui, &t);
        if let Some(id) = out.strip_id {
            tabs::panel(ui, id, 1, "Panel", |_| {});
        }
    });
    gate(&tree, Role::TabList, "Tabs for agent-1");
    assert_eq!(gate(&tree, Role::Tab, "shell").size_of_set, Some(2));
    gate(&tree, Role::Tab, "logs");
    gate(&tree, Role::Button, "Close shell");
    gate(&tree, Role::Button, "New tab");
    gate(&tree, Role::TabPanel, "Panel");
}

#[test]
fn a_pane_is_a_named_group_or_region_and_its_actions_are_named_buttons() {
    let t = tokens();
    let actions = [PaneAction::new("close", "Close pane", "x").danger()];
    for (role, want) in [
        (PaneRole::Group, Role::Group),
        (PaneRole::Region, Role::Region),
    ] {
        let tree = tree_of(|ui| {
            Pane::new("p", "agent-1 terminal pane", "agent-1")
                .actions(&actions)
                .role(role)
                .show(ui, &t, |_| {});
        });
        gate(&tree, want, "agent-1 terminal pane");
        gate(&tree, Role::Button, "Close pane");
    }
}

#[test]
fn a_split_publishes_a_named_splitter() {
    let t = tokens();
    let tree = tree_of(|ui| {
        let mut ratio = 0.5;
        ui.allocate_ui(egui::vec2(600.0, 200.0), |ui| {
            split::show(
                ui,
                "sp",
                SplitDir::Row,
                &mut ratio,
                "Resize panes",
                &t,
                &SplitOptions::for_dir(SplitDir::Row),
                |_| {},
                |_| {},
            );
        });
    });
    let found = tree.by_name("Resize panes");
    assert_eq!(
        found.len(),
        1,
        "one named handle: {:?}",
        tree.nodes
            .iter()
            .map(|n| (n.role, &n.name))
            .collect::<Vec<_>>()
    );
    assert!(found[0].named());
}

// ---------------------------------------------------------------- overlays

#[test]
fn a_dialog_is_a_modal_named_dialog_with_a_description_and_named_buttons() {
    let t = tokens();
    let tree = of_ctx(|ctx| {
        Dialog::new("d", "Close all tabs?")
            .body("Running commands in them will stop.")
            .action(dialog::Action::new("Cancel"))
            .action(dialog::Action::new("Close all").primary())
            .show(ctx, &t);
    });
    let d = gate(&tree, Role::Dialog, "Close all tabs?");
    assert!(d.modal);
    assert_eq!(
        d.description.as_deref(),
        Some("Running commands in them will stop.")
    );
    gate(&tree, Role::Button, "Cancel");
    gate(&tree, Role::Button, "Close all");
}

#[test]
fn a_sheet_is_a_modal_named_dialog_with_a_close_button() {
    let t = tokens();
    let tree = of_ctx(|ctx| {
        Sheet::new("s", "Approvals")
            .reduced_motion(true)
            .show(ctx, &t, |_, _| {});
    });
    assert!(gate(&tree, Role::Dialog, "Approvals").modal);
    gate(&tree, Role::Button, "Close");
}

#[test]
fn a_menu_is_a_named_menu_of_items_with_checked_and_disabled_flags() {
    let t = tokens();
    let items = vec![
        Item::new("Copy"),
        Item::new("Cut").disabled(),
        Item::new("Sort by name").checked(true),
    ];
    let tree = of_ctx(|ctx| {
        let _ = Menu::new("m", "View", egui::pos2(20.0, 50.0), items.clone()).show(ctx, &t, 1.0);
    });
    gate(&tree, Role::Menu, "View");
    gate(&tree, Role::MenuItem, "Copy");
    assert!(gate(&tree, Role::MenuItem, "Cut").disabled);
    assert_eq!(
        gate(&tree, Role::MenuItemCheckBox, "Sort by name").toggled,
        Some(Toggled::True)
    );
    let _ = menu::item_id(Id::new("x"), 0);
}

#[test]
fn toasts_keep_one_polite_live_region_and_name_each_toast() {
    let t = tokens();
    let mut toasts = Toasts::new();
    toasts.push(Spec::info("Command text copied"));
    toasts.push(Spec::error("Could not reach the hub").action("Retry"));
    let tree = of_ctx(|ctx| {
        toasts.show(ctx, &t, 1.0);
    });
    let live = tree.live_nodes();
    assert_eq!(live.len(), 1, "one live region");
    assert_eq!(live[0].live, Some(accesskit::Live::Polite));
    gate(&tree, Role::Group, "Command text copied");
    gate(&tree, Role::Button, "Retry");
}

// ---------------------------------------------------------------- text

#[test]
fn markdown_reads_as_headings_paragraphs_and_code_blocks() {
    let t = tokens();
    let src = "# Notes\n\nA paragraph with [a link](https://example.com/x).\n\n```rust\nfn main() {}\n```\n";
    let tree = tree_of(|ui| {
        markdown::show(ui, &t, src, &mut |_| {});
    });
    let h = gate(&tree, Role::Heading, "Notes");
    assert_eq!(h.level, Some(1));
    assert!(tree.by_role(Role::Pre).iter().all(|n| n.named()));
    assert_eq!(tree.by_role(Role::Pre).len(), 1);
    assert!(
        tree.nodes
            .iter()
            .any(|n| n.description.as_deref() == Some("https://example.com/x"))
    );
}

#[test]
fn a_diff_announces_added_and_removed_lines_and_headings() {
    let t = tokens();
    let files = diff::parse_unified(
        "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n x\n-old\n+new\n",
    );
    let tree = tree_of(|ui| {
        diff::show(ui, "d", &files, &t, &DiffOptions::default());
    });
    let added = tree.by_role(Role::ContentInsertion);
    let removed = tree.by_role(Role::ContentDeletion);
    assert_eq!((added.len(), removed.len()), (1, 1));
    assert!(added[0].named() && removed[0].named());
    assert!(added[0].name.as_deref().unwrap().starts_with("added"));
    assert!(!tree.by_role(Role::Heading).is_empty());
    assert!(tree.by_role(Role::Heading).iter().all(|h| h.named()));
}

// ---------------------------------------------------------------- the shared helpers

#[test]
fn rich_text_read_as_one_node_has_run_children_with_utf8_character_lengths() {
    let lines = vec!["naïve café".to_string(), "日本語".to_string()];
    let tree = tree_of(|ui| {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(200.0, 40.0));
        ui.allocate_rect(rect, egui::Sense::hover());
        a11y::text_runs(
            ui,
            Id::new("rt"),
            rect,
            Role::Paragraph,
            "Doc",
            false,
            &lines,
        );
    });
    let doc = gate(&tree, Role::Paragraph, "Doc");
    assert_eq!(doc.children.len(), 2);
    assert_eq!(tree.text_of(doc), "naïve café\n日本語");
}

#[test]
fn live_helpers_publish_polite_and_assertive_status_nodes() {
    let tree = tree_of(|ui| {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(10.0, 10.0));
        ui.allocate_rect(rect, egui::Sense::hover());
        a11y::live(ui, "p", rect, 1, "Saved", Politeness::Polite);
        a11y::live(ui, "a", rect, 1, "Failed", Politeness::Assertive);
    });
    assert_eq!(
        gate(&tree, Role::Status, "Saved").live,
        Some(accesskit::Live::Polite)
    );
    assert_eq!(
        gate(&tree, Role::Status, "Failed").live,
        Some(accesskit::Live::Assertive)
    );
}

// ---------------------------------------------------------------- the gate over a whole page

/// Every kit widget on one page: no interactive node without a name. This is the check the board test runs per theme.
#[test]
fn every_interactive_node_of_the_kit_board_has_a_name() {
    let t = tokens();
    let tree = tree_of(|ui| bevy_ui_kit::board::board(ui, &t, M));
    assert!(
        tree.interactive().len() > 50,
        "{} interactive nodes",
        tree.interactive().len()
    );
    let bad: Vec<_> = tree
        .unnamed_interactive()
        .iter()
        .map(|n| (n.role, n.id))
        .collect();
    assert!(bad.is_empty(), "interactive nodes without a name: {bad:?}");
    let _ = State::Rest;
}
