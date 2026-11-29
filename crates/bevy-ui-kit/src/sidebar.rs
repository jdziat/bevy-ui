//! The pieces of a Prowl-style sidebar: a pill icon switcher, quiet section headers, repository rows with a status dot, two-line
//! worktree rows with count badges, and a card of active agents with their state at the right.
//!
//! Each piece is one drawn row or one small widget. They take `&Tokens`, read their sizes from the type scale and the skin, name
//! themselves for a screen reader, and use the macOS list selection (`list::row_marks`) so a selected row is the same tint here as in
//! any list.

use crate::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use crate::icons::{self, Icon};
use crate::pane::rgb;
use bevy_ui_core::status::Activity;
use bevy_ui_core::tokens::{Rgb, Tokens, contrast};

/// Height of the icon switcher's pill and of a section header.
pub const SWITCHER_H: f32 = 30.0;
pub const HEADER_H: f32 = 24.0;
/// Height of a repository row and of a two-line worktree row.
pub const REPO_ROW_H: f32 = 28.0;
pub const WORKTREE_ROW_H: f32 = 40.0;
/// The corner of a selected row (a polished AppKit list uses 5).
pub const ROW_RADIUS: f32 = 6.0;

/// A count or diff badge is a capsule: half its height.
pub const BADGE_RADIUS: f32 = 9.0;

fn caption(ui: &Ui) -> f32 {
    crate::theme::sizes(ui.ctx()).caption
}
fn body(ui: &Ui) -> f32 {
    crate::theme::sizes(ui.ctx()).body
}

/// A pill of icons, one selected: the sidebar's view switcher. The pill is the recessed `input` fill; the chosen segment is the
/// accent with a white glyph. `choices` is `(icon, accessible name)`. Returns true when the choice changed.
pub fn icon_switcher(
    ui: &mut Ui,
    t: &Tokens,
    id: &str,
    choices: &[(Icon, &str)],
    selected: &mut usize,
) -> bool {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, SWITCHER_H), Sense::hover());
    ui.painter()
        .rect_filled(rect, SWITCHER_H / 2.0, rgb(t.input));
    let seg_w = (rect.width() - 4.0) / choices.len().max(1) as f32;
    let mut changed = false;
    for (i, (icon, name)) in choices.iter().enumerate() {
        let seg = Rect::from_min_size(
            Pos2::new(rect.left() + 2.0 + seg_w * i as f32, rect.top() + 2.0),
            Vec2::new(seg_w, SWITCHER_H - 4.0),
        );
        let resp = ui.interact(seg, egui::Id::new((id, i)), Sense::click());
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, *selected == i, *name)
        });
        if resp.clicked() && *selected != i {
            *selected = i;
            changed = true;
        }
        let on = *selected == i;
        if on {
            ui.painter()
                .rect_filled(seg, seg.height() / 2.0, rgb(t.accent));
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(seg, seg.height() / 2.0, rgb(t.hover));
        }
        let ink = if on {
            rgb(t.on_accent)
        } else {
            rgb(t.text_dim)
        };
        icons::paint(ui.painter(), *icon, seg.center(), icons::EM, ink);
    }
    changed
}

/// A section header: small, dim text with an optional disclosure chevron at the right. Returns true when it was pressed.
pub fn section_header(ui: &mut Ui, t: &Tokens, text: &str, expanded: Option<bool>) -> bool {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), HEADER_H), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    let p = ui.painter();
    p.text(
        Pos2::new(rect.left() + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(caption(ui)),
        rgb(t.text_dim),
    );
    if let Some(open) = expanded {
        icons::paint(
            p,
            if open {
                Icon::CaretDown
            } else {
                Icon::CaretRight
            },
            Pos2::new(rect.right() - 12.0, rect.center().y),
            icons::EM_SMALL,
            rgb(t.text_dim),
        );
    }
    resp.clicked()
}

/// A repository: an icon, its name in the body weight, and a status dot at the right. `dot` is `None` for no dot.
pub fn repo_row(
    ui: &mut Ui,
    t: &Tokens,
    name: &str,
    tint: Rgb,
    dot: Option<Rgb>,
) -> egui::Response {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), REPO_ROW_H), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect.shrink2(Vec2::new(4.0, 1.0)), ROW_RADIUS, rgb(t.hover));
    }
    p.text(
        Pos2::new(rect.left() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        crate::theme::semibold_font(ui.ctx(), body(ui)),
        rgb(t.text),
    );
    if let Some(c) = dot {
        p.circle_filled(Pos2::new(rect.right() - 14.0, rect.center().y), 3.5, rgb(c));
    }
    resp
}

/// `text` shortened with an ellipsis so it is at most `room` wide in `font`.
pub fn fit(p: &egui::Painter, text: &str, font: &egui::FontId, room: f32) -> String {
    let width = |s: &str| {
        p.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    if width(text) <= room {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let s: String = chars.iter().collect::<String>() + "\u{2026}";
        if width(&s) <= room {
            return s;
        }
    }
    String::new()
}

/// What a worktree row says besides its name.
pub struct Worktree<'a> {
    pub name: &'a str,
    pub detail: &'a str,
    pub icon: Icon,
    /// A count at the right (open agents), and an optional diff stat `(added, removed)`.
    pub count: Option<u32>,
    pub diff: Option<(u32, u32)>,
    /// The icon's colour, for a worktree that needs attention.
    pub icon_tint: Option<Rgb>,
}

/// A two-line worktree row: an icon, the branch name, a dim detail line, and badges at the right.
pub fn worktree_row(
    ui: &mut Ui,
    t: &Tokens,
    w: &Worktree,
    selected: bool,
    has_focus: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), WORKTREE_ROW_H),
        Sense::click(),
    );
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, w.name)
    });
    let p = ui.painter();
    let row = rect.shrink2(Vec2::new(4.0, 1.0));
    if selected || resp.hovered() {
        let m = crate::list::row_marks(t, selected, has_focus, resp.hovered());
        if let Some(f) = m.fill {
            p.rect_filled(row, ROW_RADIUS, rgb(f));
        }
    }
    let ink = rgb(w.icon_tint.unwrap_or(t.text_dim));
    icons::paint(
        p,
        w.icon,
        Pos2::new(rect.left() + 18.0, rect.center().y - 6.0),
        icons::EM_SMALL,
        ink,
    );
    // Badges first, from the right edge in, so the name can take what is left of them.
    let cap = egui::FontId::proportional(caption(ui));
    let mut x = rect.right() - 12.0;
    let mut badges: Vec<(Rect, std::sync::Arc<egui::Galley>, Color32, Color32)> = Vec::new();
    if let Some((a, r)) = w.diff {
        let g = p.layout_no_wrap(format!("+{a} \u{2212}{r}"), cap.clone(), rgb(t.text));
        let pill = Rect::from_min_max(
            Pos2::new(x - g.size().x - 10.0, rect.center().y - 9.0),
            Pos2::new(x, rect.center().y + 9.0),
        );
        badges.push((
            pill,
            g,
            rgb(crate::button::lerp(t.card, t.done, 0.28)),
            rgb(t.text),
        ));
        x = pill.left() - 6.0;
    }
    if let Some(n) = w.count {
        let g = p.layout_no_wrap(n.to_string(), cap.clone(), rgb(t.text_dim));
        let pill = Rect::from_min_max(
            Pos2::new(x - g.size().x.max(8.0) - 10.0, rect.center().y - 9.0),
            Pos2::new(x, rect.center().y + 9.0),
        );
        badges.push((pill, g, rgb(t.hover), rgb(t.text_dim)));
        x = pill.left() - 6.0;
    }
    let text_right = x;
    let clipped = p.with_clip_rect(Rect::from_min_max(
        Pos2::new(rect.left() + 34.0, rect.top()),
        Pos2::new(text_right, rect.bottom()),
    ));
    let name_font = crate::theme::semibold_font(ui.ctx(), body(ui));
    let name = fit(
        &clipped,
        w.name,
        &name_font,
        (text_right - (rect.left() + 34.0)).max(0.0),
    );
    clipped.text(
        Pos2::new(rect.left() + 34.0, rect.center().y - 7.0),
        egui::Align2::LEFT_CENTER,
        name,
        name_font,
        rgb(t.text),
    );
    clipped.text(
        Pos2::new(rect.left() + 34.0, rect.center().y + 9.0),
        egui::Align2::LEFT_CENTER,
        w.detail,
        cap,
        rgb(t.text_dim),
    );
    for (pill, g, fill, ink) in badges {
        p.rect_filled(pill, BADGE_RADIUS, fill);
        p.galley(
            Pos2::new(
                pill.center().x - g.size().x / 2.0,
                pill.center().y - g.size().y / 2.0,
            ),
            g,
            ink,
        );
    }
    resp
}

/// One active agent.
pub struct Agent<'a> {
    pub harness: &'a str,
    pub project: &'a str,
    pub project_tint: Rgb,
    pub branch: &'a str,
    pub state: Activity,
}

/// The colour a state is drawn in. A finished agent is the accent blue (Prowl), moved toward the text colour only as far as it takes
/// to read at 4.5:1 on both the sidebar and a card, as small text needs.
pub fn state_ink(t: &Tokens, s: Activity) -> Rgb {
    match s {
        Activity::Blocked => t.blocked,
        Activity::Done => (0..=100)
            .map(|i| crate::button::lerp(t.accent, t.text, i as f32 * 0.01))
            .find(|c| {
                contrast(*c, t.panel_top) >= 4.5
                    && contrast(*c, t.card) >= 4.5
                    && contrast(*c, t.dune) >= 4.5
            })
            .unwrap_or(t.text),
        Activity::Working => t.working,
        Activity::Idle => t.text_dim,
    }
}

/// The card of active agents: a title row, then one two-line row each with the state at the right ("Blocked" in red, "Done" in green,
/// "Idle" dim). Returns the index of the row pressed.
pub fn active_agents(ui: &mut Ui, t: &Tokens, agents: &[Agent]) -> Option<usize> {
    let mut pressed = None;
    // Bare rows on the sidebar, as Prowl draws them: no card behind them.
    let card = egui::Frame::NONE.inner_margin(egui::Margin::symmetric(6, 6));
    card.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.label(
                RichText::new("Active Agents")
                    .size(caption(ui))
                    .color(rgb(t.text_dim)),
            );
        });
        for (i, a) in agents.iter().enumerate() {
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, a.harness)
            });
            let p = ui.painter();
            if resp.hovered() {
                p.rect_filled(rect, ROW_RADIUS, rgb(t.hover));
            }
            let mark = Rect::from_center_size(
                Pos2::new(rect.left() + 16.0, rect.center().y),
                Vec2::splat(18.0),
            );
            p.circle_filled(
                mark.center(),
                9.0,
                rgb(crate::button::lerp(t.card, t.text, 0.14)),
            );
            icons::paint(p, Icon::Terminal, mark.center(), 14.0, rgb(t.text));
            let title = crate::theme::semibold_font(ui.ctx(), body(ui));
            let g = p.layout_no_wrap(a.harness.to_string(), title, rgb(t.text));
            let tw = g.size().x;
            p.galley(
                Pos2::new(rect.left() + 32.0, rect.center().y - 12.0),
                g,
                rgb(t.text),
            );
            p.text(
                Pos2::new(rect.left() + 32.0 + tw + 8.0, rect.center().y - 5.0),
                egui::Align2::LEFT_CENTER,
                a.project,
                crate::theme::semibold_font(ui.ctx(), caption(ui)),
                rgb(a.project_tint),
            );
            p.text(
                Pos2::new(rect.left() + 32.0, rect.center().y + 8.0),
                egui::Align2::LEFT_CENTER,
                a.branch,
                egui::FontId::proportional(caption(ui)),
                rgb(t.text_dim),
            );
            p.text(
                Pos2::new(rect.right() - 8.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                a.state.label().replace("Needs you", "Blocked"),
                egui::FontId::proportional(caption(ui)),
                rgb(state_ink(t, a.state)),
            );
            if resp.clicked() {
                pressed = Some(i);
            }
        }
    });
    pressed
}

#[allow(dead_code)]
fn _stroke_kind_is_used(_: StrokeKind) {}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_core::skin::Skin;
    use bevy_ui_core::tokens::Theme;

    fn frame(skin: Skin, th: Theme, add: impl Fn(&mut Ui, &Tokens)) -> Vec<String> {
        let ctx = egui::Context::default();
        let t = Tokens::for_look(th, false, skin);
        crate::theme::install_look_fonts(&ctx, skin, false);
        crate::theme::apply(&ctx, &t, &skin.metrics(), 1.0, true);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        ctx.enable_accesskit();
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(300.0, 600.0))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| add(ui, &t));
            },
        );
        out.platform_output
            .accesskit_update
            .map(|u| {
                u.nodes
                    .iter()
                    .filter_map(|(_, n)| n.label().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn every_piece_is_named_for_a_screen_reader_in_every_skin() {
        for skin in Skin::all() {
            let names = frame(skin, Theme::Dark, |ui, t| {
                let mut sel = 1;
                icon_switcher(
                    ui,
                    t,
                    "sw",
                    &[(Icon::List, "List"), (Icon::Columns, "Canvas")],
                    &mut sel,
                );
                section_header(ui, t, "Repositories", Some(true));
                repo_row(
                    ui,
                    t,
                    "Kingfisher",
                    [0x3b, 0x82, 0xf6],
                    Some([0x3b, 0x82, 0xf6]),
                );
                worktree_row(
                    ui,
                    t,
                    &Worktree {
                        name: "feature/agent-roster",
                        detail: "agent-island-roster",
                        icon: Icon::Branch,
                        count: Some(1),
                        diff: Some((26, 0)),
                        icon_tint: None,
                    },
                    true,
                    true,
                );
                active_agents(
                    ui,
                    t,
                    &[Agent {
                        harness: "Claude Code",
                        project: "Kingfisher",
                        project_tint: [0x3b, 0x82, 0xf6],
                        branch: "feature/retry",
                        state: Activity::Blocked,
                    }],
                );
            });
            for want in [
                "List",
                "Canvas",
                "Repositories",
                "Kingfisher",
                "feature/agent-roster",
                "Claude Code",
            ] {
                assert!(
                    names.iter().any(|n| n == want),
                    "{skin:?}: {want} named; have {names:?}"
                );
            }
        }
    }

    #[test]
    fn a_long_name_is_cut_with_an_ellipsis_to_fit_and_a_short_one_is_left_alone() {
        let ctx = egui::Context::default();
        crate::theme::install_look_fonts(&ctx, Skin::MacOs, false);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            let f = egui::FontId::proportional(13.0);
            assert_eq!(fit(&p, "main", &f, 200.0), "main");
            let cut = fit(&p, "feature/retry-downloader", &f, 80.0);
            assert!(
                cut.ends_with('\u{2026}') && cut.len() < "feature/retry-downloader".len(),
                "{cut}"
            );
            let w = p.layout_no_wrap(cut, f.clone(), Color32::WHITE).size().x;
            assert!(w <= 80.0, "{w}");
            assert_eq!(fit(&p, "anything", &f, 0.0), "");
        });
    }

    #[test]
    fn state_colours_read_on_the_card_in_both_themes() {
        for th in [Theme::Dark, Theme::Light] {
            let t = Tokens::for_look(th, false, Skin::MacOs);
            for s in [
                Activity::Blocked,
                Activity::Done,
                Activity::Working,
                Activity::Idle,
            ] {
                for ground in [t.panel_top, t.card, t.dune] {
                    assert!(
                        contrast(state_ink(&t, s), ground) >= 3.0,
                        "{th:?} {s:?}: {:.2}",
                        contrast(state_ink(&t, s), ground)
                    );
                }
            }
        }
    }
}
