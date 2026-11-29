//! The pieces of a Prowl-style sidebar: a pill icon switcher, quiet section headers, repository rows with a status dot, two-line
//! worktree rows with count badges, and a card of active agents with their state at the right.
//!
//! Each piece is one drawn row or one small widget. They take `&Tokens`, read their sizes from the type scale and the skin, name
//! themselves for a screen reader, and use the macOS list selection (`list::row_marks`) so a selected row is the same tint here as in
//! any list.

use crate::egui::{self, Color32, Pos2, Rect, RichText, Sense, Ui, Vec2};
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
    crate::glass::rim(ui.painter(), rect, SWITCHER_H / 2.0, t);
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

/// A repository: its name in the body weight, and a status dot at the right. `dot` is `None` for no dot.
pub fn repo_row(ui: &mut Ui, t: &Tokens, name: &str, dot: Option<Rgb>) -> egui::Response {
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
    let room = (text_right - (rect.left() + 34.0)).max(0.0);
    let name = crate::text_fit::fit(
        &clipped,
        w.name,
        &name_font,
        room,
        crate::text_fit::Trunc::Middle,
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

// ---- the resizable sidebar ------------------------------------------------------------------------------------------------------

/// How wide the draggable strip at the sidebar's edge is (it straddles the edge, half in the gap).
pub const HANDLE_W: f32 = 10.0;
/// Dragging the edge under this many px collapses the sidebar (the person is pushing it away).
pub const COLLAPSE_BELOW: f32 = 140.0;

/// A sidebar's width and whether it is collapsed. The app owns it (and may save it: it is two plain values).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarState {
    pub width: f32,
    pub collapsed: bool,
}

impl SidebarState {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            collapsed: false,
        }
    }
    /// The width to lay out in a window `window_w` wide: 0 when collapsed, else the width held to the window's rules
    /// (`layout::sidebar_range`: at least 220, at most 400 and 40 percent of the window).
    pub fn shown_width(&self, window_w: f32) -> f32 {
        if self.collapsed {
            0.0
        } else {
            bevy_ui_core::layout::clamp_sidebar(window_w, self.width)
        }
    }
    pub fn toggle(&mut self) {
        self.collapsed = !self.collapsed;
    }
}

/// The state after the edge is dragged to `x` px from the sidebar's left. Under [`COLLAPSE_BELOW`] it collapses (and remembers the width
/// it had, so expanding returns to it); otherwise it expands if it was collapsed and takes the width.
pub fn dragged(state: SidebarState, x: f32, window_w: f32) -> SidebarState {
    if !x.is_finite() {
        return state;
    }
    if x < COLLAPSE_BELOW {
        return SidebarState {
            collapsed: true,
            ..state
        };
    }
    SidebarState {
        width: bevy_ui_core::layout::clamp_sidebar(window_w, x),
        collapsed: false,
    }
}

/// The state after one arrow key: `dir` is -1 (Left, narrower) or 1 (Right, wider), by `layout::SIDEBAR_STEP`.
pub fn stepped(state: SidebarState, dir: i32, window_w: f32) -> SidebarState {
    let now = state.shown_width(window_w);
    let to = if state.collapsed {
        if dir > 0 { state.width } else { 0.0 }
    } else {
        now + dir as f32 * bevy_ui_core::layout::SIDEBAR_STEP
    };
    if state.collapsed && dir <= 0 {
        return state;
    }
    // Stepping narrower past the minimum collapses it.
    let (lo, _) = bevy_ui_core::layout::sidebar_range(window_w);
    if !state.collapsed && to < lo - 1.0 {
        return SidebarState {
            collapsed: true,
            ..state
        };
    }
    SidebarState {
        width: bevy_ui_core::layout::clamp_sidebar(window_w, to),
        collapsed: false,
    }
}

/// The draggable edge of a sidebar whose panel is `panel` (its rect this frame). Drag moves the edge; a double click goes back to
/// `default_w`; with the keyboard focus Left and Right step it and Enter toggles the collapse. Returns true when `state` changed.
/// Drawn in a foreground area, so it sits over both the sidebar and the content beside it.
pub fn resize_handle(
    ctx: &egui::Context,
    t: &Tokens,
    id: &str,
    panel: Rect,
    state: &mut SidebarState,
    window_w: f32,
    default_w: f32,
) -> bool {
    let before = *state;
    let hid = egui::Id::new(("bevy-ui-sidebar-handle", id));
    let rect = Rect::from_min_max(
        Pos2::new(panel.right() - HANDLE_W / 2.0, panel.top()),
        Pos2::new(panel.right() + HANDLE_W / 2.0, panel.bottom()),
    );
    egui::Area::new(hid.with("area"))
        .order(egui::Order::Middle)
        .fixed_pos(rect.min)
        .constrain(false)
        .show(ctx, |ui| {
            let resp = ui.allocate_rect(rect, Sense::click_and_drag());
            if resp.hovered() || resp.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if resp.dragged() {
                if let Some(p) = resp.interact_pointer_pos() {
                    // The edge follows the pointer: x measured from the panel's left edge.
                    *state = dragged(*state, p.x - panel.left(), window_w);
                }
            }
            if resp.double_clicked() {
                *state = SidebarState::new(default_w);
            }
            if resp.has_focus() {
                ctx.memory_mut(|m| {
                    m.set_focus_lock_filter(
                        resp.id,
                        egui::EventFilter {
                            horizontal_arrows: true,
                            ..Default::default()
                        },
                    )
                });
                for (key, dir) in [(egui::Key::ArrowLeft, -1), (egui::Key::ArrowRight, 1)] {
                    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                        *state = stepped(*state, dir, window_w);
                    }
                }
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                    state.toggle();
                }
            }
            // A hairline in the middle of the strip: the accent while pointed at or dragged, nothing at rest (the panels' own edges
            // are the divider).
            if resp.hovered() || resp.dragged() || resp.has_focus() {
                let x = rect.center().x;
                ui.painter().vline(
                    x,
                    rect.y_range().shrink(10.0),
                    egui::Stroke::new(2.0, rgb(t.text_dim)),
                );
            }
            let w = state.shown_width(window_w);
            crate::pane::set_node(
                ctx,
                resp.id,
                rect,
                true,
                egui::accesskit::Role::Splitter,
                "Resize sidebar",
                |n| {
                    n.set_numeric_value(w as f64);
                    n.set_min_numeric_value(bevy_ui_core::layout::sidebar_range(window_w).0 as f64);
                    n.set_max_numeric_value(bevy_ui_core::layout::sidebar_range(window_w).1 as f64);
                    n.set_numeric_value_step(bevy_ui_core::layout::SIDEBAR_STEP as f64);
                    n.set_value(if state.collapsed {
                        "collapsed".to_string()
                    } else {
                        format!("{w} pixels")
                    });
                    n.set_orientation(egui::accesskit::Orientation::Vertical);
                },
            );
        });
    *state != before
}

/// What one active-agent row draws, and where: the strings are already cut to fit, so painting them cannot overlap.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentRowGeom {
    /// The harness name (the title), the project beside it, the state at the right of the first line, and the branch on the second.
    pub title: (String, Rect),
    pub project: Option<(String, Rect)>,
    pub state: (String, Rect),
    pub branch: Option<(String, Rect)>,
}

/// The height of an agent row for lines of `line1` and `line2` px: both lines, 2 px between them and 7 px above and below, never under 44.
pub fn agent_row_height(line1: f32, line2: f32) -> f32 {
    (line1 + line2 + 2.0 + 14.0).max(44.0)
}

/// Lay out one agent row inside `rect`. `measure_title` and `measure_small` give the width of a string in the title and the small face;
/// `h1` and `h2` are the heights of the two lines. The state keeps its width and sits at the right of the first line; the title and the
/// project share what is left of that line (the project shrinks first, and is left out before it would touch another piece); the branch
/// has the whole second line and is cut in the middle.
#[allow(clippy::too_many_arguments)]
pub fn layout_agent_row(
    measure_title: &dyn Fn(&str) -> f32,
    measure_small: &dyn Fn(&str) -> f32,
    rect: Rect,
    left: f32,
    h1: f32,
    h2: f32,
    harness: &str,
    project: &str,
    branch: &str,
    state: &str,
) -> AgentRowGeom {
    let pad_r = 8.0;
    let gap = 8.0;
    let total = h1 + 2.0 + h2;
    let top = rect.center().y - total / 2.0;
    let line1 = (top, top + h1);
    let line2 = (top + h1 + 2.0, top + h1 + 2.0 + h2);
    let x0 = rect.left() + left;
    let right = rect.right() - pad_r;
    let state_w = measure_small(state);
    let state_rect = Rect::from_min_max(
        Pos2::new(right - state_w, line1.0),
        Pos2::new(right, line1.1),
    );
    let room1 = (state_rect.left() - gap - x0).max(0.0);
    let ell = crate::text_fit::ELLIPSIS.to_string();
    let min_of = |m: &dyn Fn(&str) -> f32, s: &str, chars: usize| {
        m(&(s.chars().take(chars).collect::<String>() + &ell))
    };
    let parts = [
        crate::text_fit::Part {
            natural: measure_title(harness),
            min: min_of(measure_title, harness, 4).min(measure_title(harness)),
            priority: 3,
        },
        crate::text_fit::Part {
            natural: measure_small(project),
            min: min_of(measure_small, project, 3).min(measure_small(project)),
            priority: 1,
        },
    ];
    let w = crate::text_fit::allot(&parts, room1, gap);
    let title_text =
        crate::text_fit::ellipsize(measure_title, harness, w[0], crate::text_fit::Trunc::End);
    let title_w = measure_title(&title_text);
    let title = (
        title_text,
        Rect::from_min_size(Pos2::new(x0, line1.0), Vec2::new(title_w, h1)),
    );
    let project = (w[1] > 0.0)
        .then(|| {
            let text = crate::text_fit::ellipsize(
                measure_small,
                project,
                w[1],
                crate::text_fit::Trunc::End,
            );
            let pw = measure_small(&text);
            let px = x0 + title_w + gap;
            (
                text,
                Rect::from_min_size(Pos2::new(px, line1.0), Vec2::new(pw, h1)),
            )
        })
        .filter(|(t, _)| !t.is_empty());
    let room2 = (right - x0).max(0.0);
    let branch = {
        let text = crate::text_fit::ellipsize(
            measure_small,
            branch,
            room2,
            crate::text_fit::Trunc::Middle,
        );
        let bw = measure_small(&text);
        (!text.is_empty()).then(|| {
            (
                text,
                Rect::from_min_size(Pos2::new(x0, line2.0), Vec2::new(bw, h2)),
            )
        })
    };
    AgentRowGeom {
        title,
        project,
        state: (state.to_string(), state_rect),
        branch,
    }
}

/// The card of active agents: a title row, then one two-line row each with the state at the right ("Blocked" in red, "Done" in blue,
/// "Idle" dim). Text is cut to fit by [`layout_agent_row`]; the row grows with the text size. Returns the index of the row pressed.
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
        let title_font = crate::theme::semibold_font(ui.ctx(), body(ui));
        let small = egui::FontId::proportional(caption(ui));
        let small_semibold = crate::theme::semibold_font(ui.ctx(), caption(ui));
        let (h1, h2) = (
            ui.fonts_mut(|f| f.row_height(&title_font)),
            ui.fonts_mut(|f| f.row_height(&small)),
        );
        for (i, a) in agents.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), agent_row_height(h1, h2)),
                Sense::click(),
            );
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, a.harness)
            });
            let p = ui.painter().clone();
            if resp.hovered() {
                p.rect_filled(rect, ROW_RADIUS, rgb(t.hover));
            }
            let mt = |s: &str| {
                p.layout_no_wrap(s.to_string(), title_font.clone(), Color32::WHITE)
                    .size()
                    .x
            };
            let ms = |s: &str| {
                p.layout_no_wrap(s.to_string(), small.clone(), Color32::WHITE)
                    .size()
                    .x
            };
            let state = a.state.label().replace("Needs you", "Blocked");
            let g = layout_agent_row(
                &mt, &ms, rect, 32.0, h1, h2, a.harness, a.project, a.branch, &state,
            );
            icons::paint(
                &p,
                Icon::Terminal,
                Pos2::new(rect.left() + 14.0, rect.center().y),
                14.0,
                rgb(t.text_dim),
            );
            let at = |r: Rect| Pos2::new(r.left(), r.top());
            p.text(
                at(g.title.1),
                egui::Align2::LEFT_TOP,
                &g.title.0,
                title_font.clone(),
                rgb(t.text),
            );
            if let Some((text, r)) = &g.project {
                // The project is a smaller line in the same row: align its baseline with the title's.
                p.text(
                    Pos2::new(r.left(), g.title.1.bottom() - 1.0),
                    egui::Align2::LEFT_BOTTOM,
                    text,
                    small_semibold.clone(),
                    rgb(a.project_tint),
                );
            }
            p.text(
                at(g.state.1),
                egui::Align2::LEFT_TOP,
                &g.state.0,
                small.clone(),
                rgb(state_ink(t, a.state)),
            );
            if let Some((text, r)) = &g.branch {
                p.text(
                    at(*r),
                    egui::Align2::LEFT_TOP,
                    text,
                    small.clone(),
                    rgb(t.text_dim),
                );
            }
            if resp.clicked() {
                pressed = Some(i);
            }
        }
    });
    pressed
}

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
                repo_row(ui, t, "Kingfisher", Some([0x3b, 0x82, 0xf6]));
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
    fn dragging_the_edge_sets_the_width_inside_the_windows_rules_and_far_left_collapses() {
        let s = SidebarState::new(268.0);
        let win = 1200.0;
        assert_eq!(dragged(s, 300.0, win).width, 300.0);
        assert_eq!(dragged(s, 900.0, win).width, 400.0, "never wider than 400");
        assert_eq!(
            dragged(s, 200.0, win).width,
            220.0,
            "never narrower than 220 while it is open"
        );
        assert!(!dragged(s, 200.0, win).collapsed);
        let gone = dragged(s, 100.0, win);
        assert!(
            gone.collapsed && gone.width == 268.0,
            "collapsed, and it remembers its width: {gone:?}"
        );
        // Dragging it back out expands it at the dragged width.
        let back = dragged(gone, 310.0, win);
        assert!(!back.collapsed && back.width == 310.0);
        // A small window caps the sidebar at 40 percent of it.
        assert_eq!(dragged(s, 390.0, 700.0).width, 280.0);
        assert_eq!(dragged(s, f32::NAN, win), s);
    }

    #[test]
    fn arrows_step_by_24_and_stepping_narrower_than_the_minimum_collapses() {
        let win = 1200.0;
        let s = SidebarState::new(268.0);
        assert_eq!(stepped(s, 1, win).width, 292.0);
        assert_eq!(stepped(s, -1, win).width, 244.0);
        let near = SidebarState::new(230.0);
        assert!(
            stepped(near, -1, win).collapsed,
            "230 - 24 is under the 220 minimum"
        );
        let c = SidebarState {
            width: 268.0,
            collapsed: true,
        };
        assert!(
            stepped(c, -1, win).collapsed,
            "already collapsed: narrower stays collapsed"
        );
        let out = stepped(c, 1, win);
        assert!(
            !out.collapsed && out.width == 268.0,
            "wider expands to the remembered width: {out:?}"
        );
    }

    #[test]
    fn the_shown_width_is_zero_when_collapsed_and_held_to_the_window_otherwise() {
        let mut s = SidebarState::new(268.0);
        assert_eq!(s.shown_width(1200.0), 268.0);
        assert_eq!(
            s.shown_width(500.0),
            220.0,
            "40 percent of 500 is 200, but the minimum wins"
        );
        s.toggle();
        assert_eq!(s.shown_width(1200.0), 0.0);
        s.toggle();
        assert_eq!(s.shown_width(1200.0), 268.0);
    }

    fn px7(s: &str) -> f32 {
        s.chars().count() as f32 * 7.0
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.shrink(0.01).intersects(b.shrink(0.01))
    }

    #[test]
    fn no_two_pieces_of_an_agent_row_overlap_at_any_width_or_text_size() {
        for (h1, h2) in [(15.0, 13.0), (19.0, 16.0), (26.0, 22.0)] {
            let height = agent_row_height(h1, h2);
            for width in (90..=420).step_by(6) {
                let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(width as f32, height));
                let g = layout_agent_row(
                    &px7,
                    &px7,
                    rect,
                    32.0,
                    h1,
                    h2,
                    "Claude Code",
                    "Kingfisher",
                    "feature/retry-downloader",
                    "Blocked",
                );
                let mut pieces = vec![("title", g.title.1), ("state", g.state.1)];
                if let Some((_, r)) = &g.project {
                    pieces.push(("project", *r));
                }
                if let Some((_, r)) = &g.branch {
                    pieces.push(("branch", *r));
                }
                for (name, r) in &pieces {
                    assert!(
                        r.min.x >= rect.min.x - 0.01
                            && r.max.y <= rect.max.y + 0.01
                            && r.min.y >= rect.min.y - 0.01,
                        "{name} leaves the row at width {width}, size {h1}: {r:?} in {rect:?}"
                    );
                    if *name != "state" || g.state.1.right() <= rect.right() {
                        assert!(
                            r.max.x <= rect.max.x + 0.01 || *name == "title",
                            "{name} passes the right edge at {width}: {r:?}"
                        );
                    }
                }
                for i in 0..pieces.len() {
                    for j in i + 1..pieces.len() {
                        assert!(
                            !overlap(pieces[i].1, pieces[j].1),
                            "{} and {} overlap at width {width}, size {h1}: {:?} {:?}",
                            pieces[i].0,
                            pieces[j].0,
                            pieces[i].1,
                            pieces[j].1
                        );
                    }
                }
                assert_eq!(g.state.0, "Blocked", "the state is never cut");
            }
        }
    }

    #[test]
    fn a_narrow_row_drops_the_project_before_it_cuts_the_state_or_the_title_too_far() {
        let h = agent_row_height(15.0, 13.0);
        let wide = layout_agent_row(
            &px7,
            &px7,
            Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, h)),
            32.0,
            15.0,
            13.0,
            "Codex",
            "MeetCat",
            "feature/auth",
            "Done",
        );
        assert!(
            wide.project.is_some()
                && wide.title.0 == "Codex"
                && wide.branch.as_ref().unwrap().0 == "feature/auth"
        );
        let narrow = layout_agent_row(
            &px7,
            &px7,
            Rect::from_min_size(Pos2::ZERO, egui::vec2(120.0, h)),
            32.0,
            15.0,
            13.0,
            "Codex",
            "MeetCat",
            "feature/auth",
            "Done",
        );
        assert!(narrow.project.is_none(), "{narrow:?}");
        assert_eq!(narrow.state.0, "Done");
        // The branch is cut in the middle so both its ends show.
        let long = layout_agent_row(
            &px7,
            &px7,
            Rect::from_min_size(Pos2::ZERO, egui::vec2(150.0, h)),
            32.0,
            15.0,
            13.0,
            "Claude Code",
            "Prowl",
            "feature/agent-island-roster",
            "Idle",
        );
        let b = long.branch.unwrap().0;
        assert!(
            b.starts_with("feature") && b.ends_with("roster") && b.contains('\u{2026}'),
            "{b}"
        );
    }

    #[test]
    fn the_row_grows_with_the_text_so_its_lines_never_touch() {
        assert_eq!(agent_row_height(15.0, 13.0), 44.0);
        assert!(agent_row_height(26.0, 22.0) >= 26.0 + 22.0 + 2.0 + 14.0);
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
