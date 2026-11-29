//! The kit board in all five themes at 1280x900 and 390x844 (task K6): it draws without a panic, no interactive node is under the
//! 24 px target, the text it paints reads at 4.5:1 on the surface under it, and every interactive node has a name.
//!
//! Headless: an egui `Context` runs frames with AccessKit on and the test reads the shapes and the tree. Nothing opens a window.

use bevy_ui_kit::a11y::{self, NodeInfo, Tree};
use bevy_ui_kit::board::board;
use bevy_ui_kit::button::{MIN_TARGET, Motion};
use bevy_ui_kit::diff;
use bevy_ui_kit::egui::{self, Color32, Pos2, Rect, accesskit, epaint::Shape};
use bevy_ui_kit::theme;
use bevy_ui_core::tokens::{Rgb, Theme, Tokens, contrast};

/// Two screens, then the same two widths tall enough to hold the whole board: a label outside the screen is not painted, so the
/// short sizes alone never saw the code blocks, the diff and the lower half of the page.
const SIZES: [(f32, f32); 4] = [
    (1280.0, 900.0),
    (390.0, 844.0),
    (1280.0, 3400.0),
    (390.0, 6400.0),
];

struct Drawn {
    tree: Tree,
    shapes: Vec<Shape>,
}

fn draw(t: &Tokens, (w, h): (f32, f32)) -> Drawn {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    theme::install_fonts(&ctx);
    theme::apply(
        &ctx,
        t,
        &bevy_ui_core::skin::Skin::MacOs.metrics(),
        1.0,
        true,
    );
    let mut tree = Tree::default();
    let mut shapes = Vec::new();
    // Frame 0 loads the fonts, frames 1 and 2 settle layout; the last is read.
    for i in 0..3 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h))),
            time: Some(1.0 + i as f64 * 0.1),
            focused: true,
            ..Default::default()
        };
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| board(ui, t, Motion::REDUCED));
        });
        if let Some(u) = out.platform_output.accesskit_update {
            tree = Tree::from_update(&u);
        }
        shapes = out.shapes.into_iter().map(|c| c.shape).collect();
    }
    Drawn { tree, shapes }
}

fn all() -> Vec<Tokens> {
    Theme::all()
        .into_iter()
        .map(|t| Tokens::for_theme(t, false))
        .collect()
}

fn rgb_of(c: Color32) -> Rgb {
    [c.r(), c.g(), c.b()]
}

#[test]
fn the_board_draws_in_every_theme_and_size_without_a_panic() {
    for t in all() {
        for size in SIZES {
            let d = draw(&t, size);
            assert!(
                d.tree.nodes.len() > 200,
                "{} {size:?}: only {} nodes",
                t.theme.id(),
                d.tree.nodes.len()
            );
            // Every kit family is on the board.
            for role in [
                accesskit::Role::Button,
                accesskit::Role::TextInput,
                accesskit::Role::SearchInput,
                accesskit::Role::Switch,
                accesskit::Role::CheckBox,
                accesskit::Role::RadioButton,
                accesskit::Role::ComboBox,
                accesskit::Role::List,
                accesskit::Role::ListItem,
                accesskit::Role::Tree,
                accesskit::Role::TreeItem,
                accesskit::Role::Tab,
                accesskit::Role::TabPanel,
                accesskit::Role::Dialog,
                accesskit::Role::Menu,
                accesskit::Role::MenuItem,
                accesskit::Role::Heading,
                accesskit::Role::Pre,
                accesskit::Role::ContentInsertion,
            ] {
                assert!(
                    !d.tree.by_role(role).is_empty(),
                    "{} {size:?}: no {role:?} node",
                    t.theme.id()
                );
            }
        }
    }
}

/// Targets a person presses. A splitter's drag handle is narrower on purpose: it has keyboard steps and a reset, and its hit
/// area is `split::MIN_HIT`, so it is exempt from the 24 px floor (WCAG 2.5.8 allows an alternative way to do the same).
fn is_press_target(n: &NodeInfo) -> bool {
    n.interactive()
        && n.actions.contains(&accesskit::Action::Click)
        && n.size()
            .is_some_and(|(w, h)| w.is_finite() && h.is_finite())
        && !matches!(n.role, accesskit::Role::Splitter)
}

#[test]
fn no_interactive_node_is_under_the_24_px_target() {
    for t in all() {
        for size in SIZES {
            let d = draw(&t, size);
            let checked = d.tree.nodes.iter().filter(|n| is_press_target(n)).count();
            assert!(
                checked > 60,
                "{} {size:?}: only {checked} press targets measured",
                t.theme.id()
            );
            let small: Vec<String> = d
                .tree
                .nodes
                .iter()
                .filter(|n| is_press_target(n))
                .filter_map(|n| {
                    let (w, h) = n.size()?;
                    (w < MIN_TARGET as f64 - 0.01 || h < MIN_TARGET as f64 - 0.01).then(|| {
                        format!(
                            "{:?} {:?} is {w:.1}x{h:.1}",
                            n.role,
                            n.name.as_deref().unwrap_or("")
                        )
                    })
                })
                .collect();
            assert!(
                small.is_empty(),
                "{} {size:?}: {} targets under 24 px:\n{}",
                t.theme.id(),
                small.len(),
                small.join("\n")
            );
        }
    }
}

/// One painted piece of text: where, in what colour.
struct Sample {
    rect: Rect,
    color: Rgb,
    text: String,
}

fn flatten<'a>(s: &'a Shape, out: &mut Vec<&'a Shape>) {
    match s {
        Shape::Vec(v) => v.iter().for_each(|x| flatten(x, out)),
        other => out.push(other),
    }
}

/// The text painted, in paint order with the opaque fills, so the surface under each piece can be found.
type Texts = Vec<(usize, Sample)>;
type Fills = Vec<(usize, Rect, Rgb)>;

fn text_over_fills(shapes: &[Shape]) -> (Texts, Fills) {
    let mut flat = Vec::new();
    shapes.iter().for_each(|s| flatten(s, &mut flat));
    let (mut texts, mut fills) = (Vec::new(), Vec::new());
    for (i, s) in flat.iter().enumerate() {
        match s {
            Shape::Rect(r) if r.fill.a() == 255 && r.fill != Color32::TRANSPARENT => {
                fills.push((i, r.rect, rgb_of(r.fill)));
            }
            Shape::Text(ts) => {
                let rect = ts.galley.rect.translate(ts.pos.to_vec2());
                for sec in &ts.galley.job.sections {
                    let color = if let Some(o) = ts.override_text_color {
                        o
                    } else if sec.format.color == Color32::PLACEHOLDER {
                        ts.fallback_color
                    } else {
                        sec.format.color
                    };
                    let text = &ts.galley.job.text[sec.byte_range.clone()];
                    if text.trim().is_empty() || color.a() == 0 {
                        continue;
                    }
                    texts.push((
                        i,
                        Sample {
                            rect,
                            color: rgb_of(color),
                            text: text.chars().take(24).collect(),
                        },
                    ));
                }
            }
            _ => {}
        }
    }
    (texts, fills)
}

#[test]
fn text_on_the_board_reads_at_4_5_to_1_on_the_surface_under_it() {
    for t in all() {
        for size in SIZES {
            let d = draw(&t, size);
            let (texts, fills) = text_over_fills(&d.shapes);
            assert!(
                texts.len() > 100,
                "{} {size:?}: {} text samples",
                t.theme.id(),
                texts.len()
            );
            let mut bad = Vec::new();
            for (at, s) in &texts {
                // The surface: the last opaque fill painted before the text that contains its centre.
                let ground = fills
                    .iter()
                    .rev()
                    .find(|(i, r, _)| *i < *at && r.contains(s.rect.center()))
                    .map_or(t.app_bg, |f| f.2);
                let ratio = contrast(s.color, ground);
                // A disabled button's 40 percent text is held at 3:1 (`button::DISABLED_TEXT_FLOOR`), the one exemption; it is
                // recognised by being exactly the disabled colour for that ground.
                let floor = if s.color == bevy_ui_kit::button::disabled_text(&t, ground) {
                    bevy_ui_kit::button::DISABLED_TEXT_FLOOR
                } else {
                    4.5
                };
                if ratio < floor {
                    bad.push(format!(
                        "{:?} {:?} on {:?} at {:?}: {ratio:.2}:1",
                        s.text, s.color, ground, s.rect
                    ));
                }
            }
            bad.sort();
            bad.dedup();
            assert!(
                bad.is_empty(),
                "{} {size:?}: {} text colours under 4.5:1:\n{}",
                t.theme.id(),
                bad.len(),
                bad.join("\n")
            );
        }
    }
}

#[test]
fn every_interactive_node_on_the_board_has_a_name() {
    for t in all() {
        for size in SIZES {
            let d = draw(&t, size);
            let unnamed: Vec<_> = d
                .tree
                .unnamed_interactive()
                .iter()
                .map(|n| {
                    format!(
                        "{:?} #{} {:?} parent {:?}",
                        n.role,
                        n.id,
                        n.bounds,
                        n.parent
                            .and_then(|p| d.tree.node(p))
                            .map(|p| (p.role, p.name.clone()))
                    )
                })
                .collect();
            assert!(
                unnamed.is_empty(),
                "{} {size:?}: interactive nodes without a name: {unnamed:?}",
                t.theme.id()
            );
        }
    }
    let _ = a11y::bounds(Rect::NOTHING);
}

/// The surface under a node: the last opaque fill painted that holds the centre of its bounds.
fn surface_under(d: &Drawn, n: &NodeInfo, fallback: Rgb) -> Rgb {
    let b = n.bounds.expect("bounds");
    let centre = Pos2::new(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
    let (_, fills) = text_over_fills(&d.shapes);
    fills
        .iter()
        .rev()
        .find(|(_, r, _)| r.contains(centre))
        .map_or(fallback, |f| f.2)
}

/// Defect 1: every code block (the markdown fence and the board's own) is drawn on the code surface in every theme, and the
/// diff's file line and hunk headers are on the diff's own chrome surface, not the theme's light card. Before the fix the board's
/// block used the `input` well (pale in the light themes) under pale text.
#[test]
fn code_blocks_and_the_diff_chrome_sit_on_the_code_surface_family_in_every_theme() {
    for t in all() {
        let d = draw(&t, (1280.0, 3400.0));
        let pres = d.tree.by_role(accesskit::Role::Pre);
        assert!(
            pres.len() >= 2,
            "{}: {} code blocks",
            t.theme.id(),
            pres.len()
        );
        for n in pres {
            assert_eq!(
                surface_under(&d, n, t.app_bg),
                t.code_bg,
                "{}: code block {:?} is not on the code surface",
                t.theme.id(),
                n.name.as_deref().map(|s| &s[..s.len().min(14)])
            );
        }
        let cols = diff::colors(&t);
        let (texts, fills) = text_over_fills(&d.shapes);
        for (word, want) in [
            ("src/lib.rs", cols.file_fill),
            ("@@ -1,4 +1,4 @@", cols.note_fill),
        ] {
            let (at, s) = texts
                .iter()
                .find(|(_, s)| s.text.starts_with(word))
                .unwrap_or_else(|| panic!("{}: no {word:?} text", t.theme.id()));
            let ground = fills
                .iter()
                .rev()
                .find(|(i, r, _)| *i < *at && r.contains(s.rect.center()))
                .map(|f| f.2);
            assert_eq!(ground, Some(want), "{}: {word:?}", t.theme.id());
        }
    }
}

/// Defect 2: the fence in the markdown and the code block under it are one frame (one gap, one surface): the space between the
/// two blocks is the 12 px the board leaves plus the two paddings, not the 200 px box the markdown used to sit in.
#[test]
fn the_markdown_fence_does_not_float_above_a_blank_gap() {
    for t in all() {
        for size in [(1280.0, 3400.0), (390.0, 6400.0)] {
            let d = draw(&t, size);
            let pres = d.tree.by_role(accesskit::Role::Pre);
            let main = pres
                .iter()
                .find(|n| n.name.as_deref() == Some("fn main() {}"))
                .expect("fence");
            let fleet = pres
                .iter()
                .find(|n| n.name.as_deref().is_some_and(|s| s.starts_with("fn fleet")))
                .expect("board code");
            let gap = fleet.bounds.unwrap().y0 - main.bounds.unwrap().y1;
            // 12 px of board space, the two paddings, the two 1 px outlines and one item spacing (4 px).
            let want = 12.0 + 2.0 * bevy_ui_kit::markdown::CODE_PAD as f64 + 2.0 + 4.0;
            assert!(
                (gap - want).abs() < 2.0,
                "{} {size:?}: {gap:.1} px between the fence and the next block, want {want}",
                t.theme.id()
            );
        }
    }
}

/// Defect 9: the board draws the real overlay widgets. Only the real toast has a Dismiss button; the inline copies are not modal.
#[test]
fn the_board_shows_the_real_overlay_widgets_without_a_modal() {
    for t in all() {
        let d = draw(&t, (1280.0, 3400.0));
        assert!(
            d.tree.nodes.iter().all(|n| !n.modal),
            "{}: a modal node on the board",
            t.theme.id()
        );
        let dismiss = d.tree.named(accesskit::Role::Button, "Dismiss");
        assert_eq!(dismiss.len(), 2, "{}: one Dismiss per toast", t.theme.id());
        let dialog = d.tree.named(accesskit::Role::Dialog, "Close all tabs?");
        assert_eq!(dialog.len(), 1);
        assert_eq!(
            dialog[0].description.as_deref(),
            Some("Running commands in them will stop.")
        );
        for item in ["Copy", "Paste", "Wrap lines", "Show timestamps"] {
            assert!(
                d.tree.nodes.iter().any(|n| matches!(
                    n.role,
                    accesskit::Role::MenuItem | accesskit::Role::MenuItemCheckBox
                ) && n.name.as_deref() == Some(item)),
                "{}: menu item {item}",
                t.theme.id()
            );
        }
        let status: Vec<_> = d.tree.by_role(accesskit::Role::Status);
        assert!(
            status
                .iter()
                .any(|n| n.value.as_deref() == Some("Command text copied")),
            "{}: the toast live region",
            t.theme.id()
        );
    }
}

/// Defect 11: at 390 wide the overlays and the text widgets fit the screen: the dialog, the sheet, the menu, the toasts, the markdown
/// block, the code blocks and the diff all end inside the viewport (the controls grid is wider on purpose and scrolls).
#[test]
fn at_390_wide_no_overlay_or_text_widget_clips() {
    let (w, h) = (390.0f64, 6400.0f32);
    for t in all() {
        let d = draw_scrolling(&t, (w as f32, h));
        let id = t.theme.id();
        let mut checked = 0;
        // Every painted rect of the dialog, sheet, menu, toast and text seats stays inside too, and so does every button in them.
        for n in d.tree.nodes.iter().filter(|n| {
            n.role == accesskit::Role::Button
                && matches!(
                    n.name.as_deref(),
                    Some("Cancel" | "Close all" | "Close" | "Retry" | "Dismiss")
                )
        }) {
            let b = n.bounds.expect("bounds");
            assert!(
                b.x1 <= w + 0.5,
                "{id}: button {:?} ends at {:.1}",
                n.name,
                b.x1
            );
            checked += 1;
        }
        assert!(checked >= 6, "{id}: {checked} buttons checked");
        // Every painted rect below the controls grid (the dialog, sheet, menu, toasts, markdown, code blocks and diff) ends inside.
        let wide: Vec<String> = flat_all(&d.shapes)
            .into_iter()
            .filter_map(|s| match s {
                Shape::Rect(r) if r.rect.min.y > 700.0 && r.rect.width() < 5000.0 => Some(r.rect),
                _ => None,
            })
            .filter(|r| r.max.x > w as f32 + 0.5)
            .map(|r| format!("{r:?}"))
            .collect();
        assert!(wide.is_empty(), "{id}: rects past the edge: {wide:?}");
        // The code blocks and the diff text: no painted text run past the right edge in the lower half of the page.
        let (texts, _) = text_over_fills(&d.shapes);
        let over: Vec<_> = texts
            .iter()
            .filter(|(_, s)| {
                s.rect.max.x > w as f32 + 0.5
                    && s.rect.min.y > 700.0
                    && s.text != "done \u{b7} exited"
                    && s.text != "\u{d7}"
            })
            .map(|(_, s)| s.text.clone())
            .collect();
        assert!(over.is_empty(), "{id}: text past the edge: {over:?}");
    }
}

/// Item 15: at 390 wide the controls are stacked state groups, so all six state names (rest, hover, focus, pressed, disabled,
/// busy) are on screen and none is cut off at the right edge, as the wide grid's last columns were. The pane close hover state is
/// on the board as well, at every width.
#[test]
fn at_390_wide_every_state_group_is_on_screen_and_the_pane_close_hover_is_shown() {
    use bevy_ui_kit::button::State;
    for t in all() {
        let id = t.theme.id();
        for (w, h) in [(390.0f32, 6400.0f32), (1280.0, 3400.0)] {
            let d = draw_scrolling(&t, (w, h));
            for s in State::ALL {
                let node = d
                    .tree
                    .nodes
                    .iter()
                    .find(|n| {
                        n.role == accesskit::Role::Label
                            && (n.value.as_deref() == Some(s.label())
                                || n.name.as_deref() == Some(s.label()))
                    })
                    .unwrap_or_else(|| panic!("{id} {w}: no `{}` heading in the tree", s.label()));
                let b = node.bounds.expect("bounds");
                assert!(
                    b.x1 <= w as f64 + 0.5,
                    "{id} {w}: `{}` ends at {:.0}, past the viewport",
                    s.label(),
                    b.x1
                );
            }
            // The Close hover state: a danger glyph in the blocked colour on the hover fill, drawn with no pointer.
            let ink = bevy_ui_kit::pane::action_ink(&t, true, true);
            let glyphs = flat_all(&d.shapes)
                .into_iter()
                .filter(|s| matches!(s, Shape::Text(ts) if ts.galley.text() == "\u{d7}"))
                .count();
            assert!(glyphs >= 2, "{id} {w}: two panes' close glyphs");
            let hover_glyph = flat_all(&d.shapes).into_iter().any(|s| match s {
                Shape::Text(ts) if ts.galley.text() == "\u{d7}" => ts
                    .galley
                    .job
                    .sections
                    .first()
                    .is_some_and(|sec| rgb_of(sec.format.color) == ink),
                _ => false,
            });
            assert!(hover_glyph, "{id} {w}: no close glyph in the hover colour");
            let hover_fill = flat_all(&d.shapes).into_iter().any(|s| match s {
                Shape::Rect(r) => {
                    rgb_of(r.fill) == t.hover
                        && (r.rect.width() - bevy_ui_kit::pane::ACTION_W).abs() < 0.5
                }
                _ => false,
            });
            assert!(hover_fill, "{id} {w}: no hover fill behind the close glyph");
        }
    }
}

fn flat_all(shapes: &[Shape]) -> Vec<&Shape> {
    let mut v = Vec::new();
    for s in shapes {
        if let Shape::Vec(inner) = s {
            v.extend(flat_all(inner));
        } else {
            v.push(s);
        }
    }
    v
}

/// The board the way the window hosts it: in a `ScrollArea::both` over a page at least as wide as its controls grid, so the page
/// is wider than a 390 px viewport and the overlays must size to the viewport, not to the page.
fn draw_scrolling(t: &Tokens, (w, h): (f32, f32)) -> Drawn {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    theme::install_fonts(&ctx);
    theme::apply(
        &ctx,
        t,
        &bevy_ui_core::skin::Skin::MacOs.metrics(),
        1.0,
        true,
    );
    let mut tree = Tree::default();
    let mut shapes = Vec::new();
    for i in 0..3 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h))),
            time: Some(1.0 + i as f64 * 0.1),
            focused: true,
            ..Default::default()
        };
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                        let width = ui.available_width().max(860.0);
                        egui::Frame::NONE
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_width(width - 16.0);
                                board(ui, t, Motion::REDUCED);
                            });
                    });
                });
        });
        if let Some(u) = out.platform_output.accesskit_update {
            tree = Tree::from_update(&u);
        }
        shapes = out.shapes.into_iter().map(|c| c.shape).collect();
    }
    Drawn { tree, shapes }
}
