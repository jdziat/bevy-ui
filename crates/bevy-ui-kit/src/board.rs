//! The kit board (task K6): every kit widget in every state on one scrolling page, so the lead can capture one image per theme
//! and the tests can draw all of it headless. `board` paints its own ground (`app_bg`) and reads only tokens; give the context
//! `theme::apply` first so egui's own widgets agree.
//!
//! The dialog, the sheet, the menu and the toasts are overlays in the app (a modal layer, a trap, an anchored area). On the board
//! they are drawn inline, in flow, from the same tokens and pieces (`focus_trap::support`), with the same roles and names but
//! without the modal flag or the scrim, so one capture shows them next to everything else.

use crate::a11y;
use crate::button::{Button, Kind, Motion, State};
use crate::chip::{self, ChipKind};
use crate::dialog::{Action as DialogAction, Dialog, Tone as DialogTone};
use crate::diff::{self, DiffOptions};
use crate::egui::{self, Align2, Id, RichText, Ui, Vec2};
use crate::field::TextField;
use crate::highlight::Lang;
use crate::list::{ListState, list};
use crate::markdown;
use crate::menu::{Item as MenuItem, Menu};
use crate::pane::{Pane, PaneAction, PaneRole, rgb};
use crate::select::Select;
use crate::sheet::Sheet;
use crate::split::{self, SplitDir, SplitOptions};
use crate::tabs::{self, TabItem, TabStrip};
use crate::toast::{Spec as ToastSpec, Toasts};
use crate::toggle::{Segmented, Toggle, ToggleKind};
use crate::tree::{TreeNode, TreeState, tree};
use crate::virtual_list::{Kind as ListKind, RowInfo, VirtualOptions, virtual_list};
use bevy_ui_core::tokens::Tokens;

/// Rows in the list and the tree.
pub const ROWS: usize = 20;
/// Rows in the virtual list.
pub const VIRTUAL_ROWS: usize = 10_000;
const ROW_H: f32 = 24.0; // the fallback; the skin's own row height (`button::row_h`) is used when it has one
/// Under this viewport width the controls are drawn as stacked state groups instead of the wide grid (which would clip at the focus
/// column: the grid is about 900 px wide).
pub const GRID_MIN_W: f32 = 700.0;

/// Draw the whole board in `ui`, in flow: the ground (`app_bg`, behind everything, as tall as the content), then every section.
/// The page is taller than a phone screen and the controls grid wider; wrap it in a `ScrollArea` where it must scroll.
pub fn board(ui: &mut Ui, tokens: &Tokens, motion: Motion) {
    let outer = ui.available_rect_before_wrap();
    let ground = ui.painter().add(egui::Shape::Noop);
    let width = (outer.width() - 16.0).max(300.0);
    // The room the person can see: the clip (the scroll area's viewport) less the left margin. The page may be wider (the controls
    // grid is), but the dialog, sheet, menu, toasts and text seat size to this, so at 390 wide none of them clips.
    let view = (ui.clip_rect().right() - outer.left() - 8.0).clamp(280.0, width);
    ui.set_min_width(width);
    ui.add_space(8.0);
    section(ui, tokens, "Controls", |ui| {
        if view < GRID_MIN_W {
            controls_stacked(ui, tokens, motion, view)
        } else {
            controls(ui, tokens, motion)
        }
    });
    section(ui, tokens, "List and tree (20 rows each)", |ui| {
        lists(ui, tokens, motion, view)
    });
    section(ui, tokens, "Virtual list (10,000 rows)", |ui| {
        virtual_rows(ui, tokens, motion, view)
    });
    section(ui, tokens, "Tabs, split and pane", |ui| {
        shell(ui, tokens, view)
    });
    section(ui, tokens, "Dialog, sheet, menu and toasts", |ui| {
        overlays(ui, tokens, view)
    });
    section(ui, tokens, "Markdown, code and diff", |ui| {
        text_widgets(ui, tokens, view)
    });
    ui.add_space(16.0);
    let extent = outer.union(ui.min_rect());
    ui.painter().set(
        ground,
        egui::Shape::rect_filled(extent, 0.0, rgb(tokens.app_bg)),
    );
}

fn heading(ui: &mut Ui, t: &Tokens, text: &str) {
    let r = ui.add(egui::Label::new(
        RichText::new(text)
            .font(crate::theme::title_font(ui.ctx()))
            .color(rgb(t.text)),
    ));
    a11y::heading(ui.ctx(), r.id, 2, text);
}

fn section(ui: &mut Ui, t: &Tokens, title: &str, body: impl FnOnce(&mut Ui)) {
    ui.add_space(12.0);
    heading(ui, t, title);
    ui.add_space(8.0);
    body(ui);
}

/// A label in a token colour (never egui's default, which depends on whether `theme::apply` ran).
fn note(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.label(
        RichText::new(text)
            .size(crate::theme::sizes(ui.ctx()).caption)
            .color(rgb(t.text)),
    );
}

/// A fixed-size region (the widgets that fill what they are given need one).
fn boxed<R>(ui: &mut Ui, size: Vec2, body: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui(size, |ui| {
        ui.set_min_size(size);
        body(ui)
    })
    .inner
}

// ---------------------------------------------------------------- controls (the K1 board)

/// Every control in every state, in a grid: buttons, icon buttons, chips, fields, search, toggles, segmented, select.
pub fn controls(ui: &mut Ui, t: &Tokens, m: Motion) {
    egui::Grid::new("kit-board")
        .spacing([16.0, 12.0])
        .show(ui, |ui| {
            note(ui, t, "");
            for s in State::ALL {
                note(ui, t, s.label());
            }
            ui.end_row();
            for kind in Kind::ALL {
                note(ui, t, kind.label());
                for s in State::ALL {
                    Button::new(kind, kind.label())
                        .state(s)
                        .id_salt(("b", kind, s))
                        .show(ui, t, m);
                }
                ui.end_row();
            }
            note(ui, t, "Icon only");
            for s in State::ALL {
                Button::icon_only(Kind::Secondary, "+", "Add")
                    .state(s)
                    .id_salt(("ib", s))
                    .show(ui, t, m);
            }
            ui.end_row();
            note(ui, t, "Chip");
            for k in ChipKind::ALL {
                chip::chip(ui, t, k, k.caption());
            }
            ui.end_row();
            note(ui, t, "Field");
            for s in [State::Rest, State::Hover, State::Focus, State::Disabled] {
                let mut text = if s == State::Rest {
                    String::new()
                } else {
                    "Text".to_string()
                };
                TextField::new(&mut text, "Field")
                    .hint("Placeholder")
                    .width(120.0)
                    .state(s)
                    .id_salt(("f", s))
                    .show(ui, t);
            }
            ui.end_row();
            note(ui, t, "Search");
            for s in [State::Rest, State::Focus, State::Disabled] {
                let mut text = if s == State::Focus {
                    "query".to_string()
                } else {
                    String::new()
                };
                TextField::search(&mut text, "Search")
                    .hint("Search")
                    .width(140.0)
                    .state(s)
                    .id_salt(("s", s))
                    .show(ui, t);
            }
            ui.end_row();
            for kind in ToggleKind::ALL {
                note(ui, t, kind.label());
                for s in [
                    State::Rest,
                    State::Hover,
                    State::Focus,
                    State::Pressed,
                    State::Disabled,
                ] {
                    Toggle::new(kind, s != State::Rest, "On")
                        .state(s)
                        .id_salt(("t", kind, s))
                        .show(ui, t, m);
                }
                ui.end_row();
            }
            note(ui, t, "Segmented");
            for s in [State::Rest, State::Hover, State::Focus, State::Disabled] {
                let mut sel = 1usize;
                // A segmented control's id comes from its name, so each state of the same one needs its own scope.
                ui.push_id(("board-seg", s), |ui| {
                    Segmented::new("View", &["List", "Grid"])
                        .state(s)
                        .show(ui, t, &mut sel)
                });
            }
            ui.end_row();
            note(ui, t, "Select");
            for s in [
                State::Rest,
                State::Hover,
                State::Focus,
                State::Pressed,
                State::Disabled,
            ] {
                let mut sel = 0usize;
                Select::new("Theme", &["Dark", "Light"])
                    .width(110.0)
                    .state(s)
                    .id_salt(("sel", s))
                    .show(ui, t, m, &mut sel);
            }
            ui.end_row();
        });
}

/// The controls for a narrow viewport: one group per state (rest, hover, focus, pressed, disabled, busy), each a wrapped row of the
/// controls that have that state, so no state column is cut off at the edge. The group's heading is the state name. The chips have
/// no state and come first.
pub fn controls_stacked(ui: &mut Ui, t: &Tokens, m: Motion, view: f32) {
    ui.scope(|ui| {
        ui.set_max_width(view);
        note(ui, t, "Chip");
        ui.horizontal_wrapped(|ui| {
            for k in ChipKind::ALL {
                chip::chip(ui, t, k, k.caption());
            }
        });
        for s in State::ALL {
            ui.add_space(8.0);
            note(ui, t, s.label());
            ui.horizontal_wrapped(|ui| {
                for kind in Kind::ALL {
                    Button::new(kind, kind.label())
                        .state(s)
                        .id_salt(("sb", kind, s))
                        .show(ui, t, m);
                }
                Button::icon_only(Kind::Secondary, "+", "Add")
                    .state(s)
                    .id_salt(("sib", s))
                    .show(ui, t, m);
            });
            ui.horizontal_wrapped(|ui| {
                if matches!(
                    s,
                    State::Rest | State::Hover | State::Focus | State::Disabled
                ) {
                    let mut text = if s == State::Rest {
                        String::new()
                    } else {
                        "Text".to_string()
                    };
                    TextField::new(&mut text, "Field")
                        .hint("Placeholder")
                        .width(120.0)
                        .state(s)
                        .id_salt(("sf", s))
                        .show(ui, t);
                    let mut sel = 1usize;
                    ui.push_id(("board-seg", s), |ui| {
                        Segmented::new("View", &["List", "Grid"])
                            .state(s)
                            .show(ui, t, &mut sel)
                    });
                }
                if matches!(s, State::Rest | State::Focus | State::Disabled) {
                    let mut text = if s == State::Focus {
                        "query".to_string()
                    } else {
                        String::new()
                    };
                    TextField::search(&mut text, "Search")
                        .hint("Search")
                        .width(140.0)
                        .state(s)
                        .id_salt(("ss", s))
                        .show(ui, t);
                }
                if s != State::Busy {
                    let mut sel = 0usize;
                    Select::new("Theme", &["Dark", "Light"])
                        .width(110.0)
                        .state(s)
                        .id_salt(("ssel", s))
                        .show(ui, t, m, &mut sel);
                }
            });
            if s != State::Busy {
                ui.horizontal_wrapped(|ui| {
                    for kind in ToggleKind::ALL {
                        Toggle::new(kind, s != State::Rest, "On")
                            .state(s)
                            .id_salt(("st", kind, s))
                            .show(ui, t, m);
                    }
                });
            }
        }
    });
}

// ---------------------------------------------------------------- lists

fn row_label(ui: &Ui, t: &Tokens, rect: egui::Rect, x: f32, text: &str) {
    ui.painter().text(
        egui::pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        crate::theme::semibold_font(ui.ctx(), crate::theme::sizes(ui.ctx()).body),
        rgb(t.text),
    );
}

/// State a board widget keeps between frames, under `id`.
fn kept<T: Clone + Default + Send + Sync + 'static>(
    ui: &Ui,
    id: Id,
    init: impl FnOnce(&mut T),
) -> T {
    ui.data_mut(|d| {
        d.get_temp::<T>(id).unwrap_or_else(|| {
            let mut v = T::default();
            init(&mut v);
            v
        })
    })
}

fn keep<T: Clone + Send + Sync + 'static>(ui: &Ui, id: Id, v: T) {
    ui.data_mut(|d| d.insert_temp(id, v));
}

/// A 20 row list and a 20 row tree side by side (stacked when the page is narrow).
pub fn lists(ui: &mut Ui, t: &Tokens, m: Motion, width: f32) {
    let row_h = crate::button::row_h(ui.ctx(), ROW_H);
    let narrow = width < 700.0;
    let col = if narrow { width } else { (width - 16.0) / 2.0 };
    let body = |ui: &mut Ui| {
        let sid = Id::new("board-list-state");
        let mut st: ListState = kept(ui, sid, |s: &mut ListState| s.select(2, None));
        boxed(ui, Vec2::new(col, ROWS as f32 * row_h), |ui| {
            list(
                ui,
                "board-list",
                t,
                &mut st,
                "Agents",
                ROWS,
                row_h,
                |i| RowInfo::new(format!("Agent {}", i + 1)).copyable(),
                |ui, rc| {
                    row_label(
                        ui,
                        t,
                        rc.rect,
                        rc.rect.left() + bevy_ui_core::tokens::SPACING[3],
                        &format!("Agent {}", rc.index + 1),
                    )
                },
            );
        });
        keep(ui, sid, st);
    };
    let tree_body = |ui: &mut Ui| {
        let nodes: Vec<TreeNode> = (0..4u64)
            .flat_map(|r| {
                std::iter::once(TreeNode {
                    key: r * 10,
                    level: 0,
                    label: format!("repo-{}", r + 1),
                    has_children: true,
                })
                .chain((1..=4u64).map(move |c| TreeNode {
                    key: r * 10 + c,
                    level: 1,
                    label: format!("src/file_{}.rs", c),
                    has_children: false,
                }))
            })
            .collect();
        debug_assert_eq!(nodes.len(), ROWS);
        let sid = Id::new("board-tree-state");
        let mut st: TreeState = kept(ui, sid, |s: &mut TreeState| {
            for r in 0..4u64 {
                s.set_expanded(r * 10, true);
            }
            s.list.select(1, Some(1));
        });
        boxed(ui, Vec2::new(col, ROWS as f32 * row_h), |ui| {
            tree(
                ui,
                "board-tree",
                t,
                &mut st,
                "Files",
                &nodes,
                row_h,
                m.reduced_motion,
                |ui, rc, node, x| row_label(ui, t, rc.rect, x, &node.label),
            );
        });
        keep(ui, sid, st);
    };
    if narrow {
        body(ui);
        ui.add_space(12.0);
        tree_body(ui);
    } else {
        ui.horizontal_top(|ui| {
            ui.vertical(body);
            ui.add_space(16.0);
            ui.vertical(tree_body);
        });
    }
}

/// A virtualised list of 10,000 rows in a fixed viewport.
pub fn virtual_rows(ui: &mut Ui, t: &Tokens, m: Motion, width: f32) {
    let row_h = crate::button::row_h(ui.ctx(), ROW_H);
    let sid = Id::new("board-virtual-state");
    let mut st: ListState = kept(ui, sid, |s: &mut ListState| s.select(3, None));
    boxed(ui, Vec2::new(width, 6.0 * row_h), |ui| {
        let opts = VirtualOptions {
            name: "Events",
            row_height: row_h,
            count: VIRTUAL_ROWS,
            height: Some(6.0 * row_h),
            reduced_motion: m.reduced_motion,
            kind: ListKind::List,
            ..VirtualOptions::default()
        };
        virtual_list(
            ui,
            "board-virtual",
            t,
            &mut st,
            &opts,
            |i| RowInfo::new(format!("Event {}", i + 1)).copyable(),
            |ui, rc| {
                row_label(
                    ui,
                    t,
                    rc.rect,
                    rc.rect.left() + bevy_ui_core::tokens::SPACING[3],
                    &format!("Event {}", rc.index + 1),
                )
            },
        );
    });
    keep(ui, sid, st);
}

// ---------------------------------------------------------------- shell: tabs, split, pane

/// A tab strip with its panel, a split of two panes, and a pane with header actions.
pub fn shell(ui: &mut Ui, t: &Tokens, width: f32) {
    let items = [
        TabItem::new(1, "shell"),
        TabItem::new(2, "logs").dirty(),
        TabItem::new(3, "build").busy(),
        TabItem::new(4, "main").pinned(),
        TabItem::new(5, "done").exited(),
    ];
    boxed(ui, Vec2::new(width, 96.0), |ui| {
        let out = TabStrip::new("board-tabs", "Tabs for agent-1", &items, Some(1))
            .add_button("New tab")
            .show(ui, t);
        if let Some(id) = out.strip_id {
            tabs::panel(ui, id, 1, "Panel", |ui| {
                note(ui, t, "Tab panel body");
            });
        }
    });
    ui.add_space(12.0);
    boxed(ui, Vec2::new(width, 140.0), |ui| {
        let mut ratio = 0.4f32;
        let opts = SplitOptions::for_dir(SplitDir::Row);
        split::show(
            ui,
            "board-split",
            SplitDir::Row,
            &mut ratio,
            "Resize panes",
            t,
            &opts,
            |ui| note(ui, t, "Pane A"),
            |ui| note(ui, t, "Pane B"),
        );
    });
    ui.add_space(12.0);
    // Two panes: the focused one with Close at rest, and one with the Close hover state shown (the pointer is not here).
    let two = width >= GRID_MIN_W;
    let col = if two { (width - 12.0) / 2.0 } else { width };
    let pane = |ui: &mut Ui, id: &str, title: &str, hover: bool| {
        let close = PaneAction::new("close", "Close pane", "\u{d7}").danger();
        let actions = [
            PaneAction::new("split", "Split pane", "+"),
            if hover { close.hovered() } else { close },
        ];
        boxed(ui, Vec2::new(col, 120.0), |ui| {
            Pane::new(id, &format!("{title} terminal pane"), title)
                .subtitle(if hover {
                    "close hover"
                } else {
                    "working, main"
                })
                .actions(&actions)
                .focused(!hover)
                .padded()
                .role(PaneRole::Region)
                .show(ui, t, |ui| note(ui, t, "Pane body"));
        });
    };
    if two {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            pane(ui, "board-pane", "agent-1", false);
            pane(ui, "board-pane-hover", "agent-2", true);
        });
    } else {
        pane(ui, "board-pane", "agent-1", false);
        ui.add_space(12.0);
        pane(ui, "board-pane-hover", "agent-2", true);
    }
}

// ---------------------------------------------------------------- overlays, inline

/// The real dialog, sheet, menu and toasts, drawn in flow with their `show_inline` variants: the same cards and nodes as in the
/// app, without the scrim, the trap or the modal flag.
pub fn overlays(ui: &mut Ui, t: &Tokens, width: f32) {
    let w = width.min(440.0);
    ui.scope(|ui| {
        ui.set_max_width(w);
        Dialog::new("board-dialog", "Close all tabs?")
            .body("Running commands in them will stop.")
            .action(DialogAction::new("Cancel"))
            .action(DialogAction::new("Close all").primary())
            .tone(DialogTone::Destructive)
            .show_inline(ui, t);
        ui.add_space(12.0);
        Sheet::new("board-sheet", "Settings")
            .show_inline(ui, t, |ui, _| note(ui, t, "Sheet content"));
        ui.add_space(12.0);
        Menu::new(
            "board-menu",
            "Edit",
            egui::Pos2::ZERO,
            vec![
                MenuItem::new("Copy").shortcut("Ctrl+C"),
                MenuItem::new("Paste").shortcut("Ctrl+V").disabled(),
                MenuItem::separator(),
                MenuItem::new("Wrap lines").checked(true),
                MenuItem::new("Show timestamps").checked(false),
                MenuItem::separator(),
                MenuItem::submenu("Share", false),
                MenuItem::new("Close all tabs").destructive(),
            ],
        )
        .show_inline(ui, t);
        ui.add_space(12.0);
        // The toasts hold between frames; the clock is not advanced, so they stay on the page.
        let sid = Id::new("board-toasts");
        let mut toasts: Toasts = kept(ui, sid, |ts: &mut Toasts| {
            ts.push(ToastSpec::info("Command text copied"));
            ts.push(ToastSpec::error("Could not reach the hub").action("Retry"));
            ts.tick(0.0);
        });
        toasts.show_inline(ui, t);
        keep(ui, sid, toasts);
    });
}

// ---------------------------------------------------------------- text widgets

const MARKDOWN: &str = "# Release notes\n\nThe **hub** now keeps `agent` sessions after a restart. See [the guide](https://example.com/guide) for the steps.\n\n- Faster list scrolling\n- A new key sheet\n\n```rust\nfn main() {}\n```\n";

const CODE: &str = "fn fleet(agents: &[Agent]) -> usize {\n    // count the ones waiting on a person\n    agents.iter().filter(|a| a.blocked).count()\n}\n";

const DIFF: &str = "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,4 +1,4 @@\n fn a() {}\n-fn b() { 1 }\n+fn b() { 2 }\n fn c() {}\n@@ -20,3 +20,4 @@ fn z()\n e\n+f\n g\n h\n";

/// Markdown, highlighted code and a diff. The code block is the same frame the markdown fence uses (`markdown::code_block`).
pub fn text_widgets(ui: &mut Ui, t: &Tokens, width: f32) {
    let w = width.min(MAX_TEXT_W);
    // Markdown and the diff are seated on a `panel_top` surface, the ground they are used on (a pane or a sheet), so the code
    // surface and its outline are judged against the panel and not against the page backdrop.
    egui::Frame::new()
        .fill(rgb(t.panel_top))
        .stroke(egui::Stroke::new(1.0, rgb(t.line)))
        .corner_radius(t.r_card)
        .inner_margin(egui::Margin::same(SEAT_PAD as i8))
        .show(ui, |ui| {
            let inner = (w - 2.0 * SEAT_PAD - 2.0).max(200.0);
            ui.set_max_width(inner);
            markdown::show(ui, t, MARKDOWN, &mut |_| {});
            ui.add_space(12.0);
            markdown::code_block(ui, t, CODE, Some(Lang::Rust), "Rust");
            ui.add_space(12.0);
            let files = diff::parse_unified(DIFF);
            boxed(ui, Vec2::new(inner, 200.0), |ui| {
                diff::show(ui, "board-diff", &files, t, &DiffOptions::default());
            });
        });
}

/// The widest the board lets the markdown, code and diff seat be, and the pad inside it.
pub const MAX_TEXT_W: f32 = 720.0;
const SEAT_PAD: f32 = 12.0;
