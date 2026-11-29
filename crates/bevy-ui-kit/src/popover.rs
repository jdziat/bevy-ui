//! The one popup path of the kit: a surface anchored to the real rect of the control that opened it.
//!
//! Every kit menu and select, and the toolbar, sidebar, command bar and attention menus, open through `Popover`:
//!
//! - It is anchored to the control's own rect, aligned to its left or its right edge, below it, flipped above when there is no room
//!   below, and clamped to the window's content rect. The width is measured by egui's own sizing pass (`Area::pivot`), never guessed.
//! - It paints its own surface (fill, hairline, corner radius, shadow) from the tokens, so no stock popup frame and no theme's
//!   `popup_shadow` decides whether it has one.
//! - The grid cameras of the terminal draw over egui, so a popup over a pane is hidden by the terminal unless the host crops the
//!   camera: every open popover records its rect (`open_rects`) and the window crops the grids under it, as it does for a toast.
//! - It closes on an outside press that began after it was open, on Escape, on a choice and on a lost window focus, and never on the press
//!   that opened it or on a re-layout (its id is the caller's, stable).
//!
//! `place` is the pure geometry; `Popover::show` is the egui driver; `record_*` is what the layout dump reads.

use crate::egui::{self, Align2, Id, Pos2, Rect, Vec2};
use bevy_ui_core::tokens::Tokens;

/// Which edge of the anchor the popup lines up with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// Left edges equal: the popup grows to the right (a select, a left side menu).
    Left,
    /// Right edges equal: the popup grows to the left (a menu under a toolbar button at the window's right edge).
    Right,
    /// Left, unless the popup would run past the window's right edge: then right.
    Auto,
}

/// The side of the anchor the popup opened on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Below,
    Above,
}

/// The least height a popup keeps to when the room on its side is smaller.
pub const ROW_ROOM: f32 = 80.0;

/// The gap between the anchor and the popup, in points.
pub const GAP: f32 = 4.0;
/// How far a popup keeps from the window's edge when it can.
pub const EDGE: f32 = 4.0;

/// Where a popup of `size` goes for an anchor: aligned to the anchor's `align` edge, below it when it fits (else above when that has
/// more room), then moved inside `bounds`. A popup larger than `bounds` is placed at its top left corner. Pure.
pub fn place(anchor: Rect, size: Vec2, align: Align, gap: f32, bounds: Rect) -> (Rect, Side) {
    let below_room = bounds.max.y - anchor.max.y - gap;
    let above_room = anchor.min.y - gap - bounds.min.y;
    let side = if size.y <= below_room || below_room >= above_room {
        Side::Below
    } else {
        Side::Above
    };
    // A popup taller than the room on its side is cut to the room (it scrolls), so it never reaches back over the anchor.
    let room = match side {
        Side::Below => below_room,
        Side::Above => above_room,
    };
    let size = Vec2::new(size.x, size.y.min(room.max(ROW_ROOM)));
    let y = match side {
        Side::Below => anchor.max.y + gap,
        Side::Above => anchor.min.y - gap - size.y,
    };
    let x = match align {
        Align::Left => anchor.min.x,
        Align::Right => anchor.max.x - size.x,
        Align::Auto if anchor.min.x + size.x > bounds.max.x => anchor.max.x - size.x,
        Align::Auto => anchor.min.x,
    };
    let max_x = (bounds.max.x - size.x).max(bounds.min.x);
    let max_y = (bounds.max.y - size.y).max(bounds.min.y);
    let pos = Pos2::new(x.clamp(bounds.min.x, max_x), y.clamp(bounds.min.y, max_y));
    (Rect::from_min_size(pos, size), side)
}

/// The surface numbers of the look `t` is: corner radius, hairline width, shadow and the fill's alpha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub radius: u8,
    pub pad: i8,
    pub stroke: f32,
    pub shadow: egui::epaint::Shadow,
    /// 0 to 255.
    pub fill_alpha: u8,
    /// A row's least height.
    pub row_h: f32,
}

/// The numbers of the current look (`g7-menus.md` section 4 and the current-look specs `g8`, `g9`, `g10`). The glass pair keeps its own
/// popover: the card at 0.92, a top light and a shadow, no outline.
pub fn metrics(t: &Tokens) -> Metrics {
    let sh = |blur: u8, y: i8, a: f32| egui::epaint::Shadow {
        offset: [0, y],
        blur,
        spread: 0,
        color: egui::Color32::from_black_alpha((a * 255.0).round() as u8),
    };
    let dark = bevy_ui_core::tokens::luminance(t.card) < 0.4;
    if crate::menu::glass_surface(t) {
        Metrics {
            radius: crate::menu::POPOVER_RADIUS,
            pad: crate::menu::POPOVER_PAD as i8,
            stroke: 1.0,
            shadow: crate::menu::popover_shadow_for(t),
            fill_alpha: (crate::menu::POPOVER_FILL_ALPHA * 255.0).round() as u8,
            row_h: crate::menu::POPOVER_ROW_H,
        }
    } else if t.gnome_flat {
        Metrics {
            radius: 15,
            pad: 8,
            stroke: 1.0,
            shadow: sh(24, 8, if dark { 0.30 } else { 0.18 }),
            fill_alpha: 255,
            row_h: 34.0,
        }
    } else if t.windows_fluent {
        Metrics {
            radius: 8,
            pad: 4,
            stroke: 1.0,
            shadow: sh(32, 16, if dark { 0.37 } else { 0.14 }),
            fill_alpha: 255,
            row_h: 32.0,
        }
    } else if t.kde_flat {
        Metrics {
            radius: 5,
            pad: 3,
            stroke: 1.0,
            shadow: sh(8, 2, 0.20),
            fill_alpha: 255,
            row_h: 28.0,
        }
    } else {
        // The macOS flat look: solid, a hairline, radius 10.
        Metrics {
            radius: 10,
            pad: 6,
            stroke: 1.0,
            shadow: sh(24, 8, if dark { 0.30 } else { 0.16 }),
            fill_alpha: 255,
            row_h: 24.0,
        }
    }
}

/// The surface frame of a popover in the look `t`.
pub fn frame(t: &Tokens) -> egui::Frame {
    let m = metrics(t);
    if crate::menu::glass_surface(t) {
        return crate::menu::popover_frame(t);
    }
    let c = t.card;
    egui::Frame::new()
        .fill(egui::Color32::from_rgba_unmultiplied(
            c[0],
            c[1],
            c[2],
            m.fill_alpha,
        ))
        .stroke(egui::Stroke::new(
            m.stroke,
            egui::Color32::from_rgb(t.line[0], t.line[1], t.line[2]),
        ))
        .corner_radius(m.radius)
        .shadow(m.shadow)
        .inner_margin(egui::Margin::same(m.pad))
}

/// What the layout dump says about an open popup.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub id: String,
    pub rect: Rect,
    pub anchor: Option<Rect>,
    /// The fill's alpha (0 to 255) of the surface.
    pub fill_alpha: u8,
    pub stroke: f32,
    pub shadow_blur: u8,
    pub align: &'static str,
    pub side: &'static str,
    /// Frames the popup has been open, this one included.
    pub frames: u32,
}

type Log = (u64, Vec<Record>);

fn log_id() -> Id {
    Id::new("bevy_ui_kit::popover::log")
}

fn anchors_id() -> Id {
    Id::new("bevy_ui_kit::popover::anchors")
}

/// Note a popup drawn this pass (for the dump and the terminal crop).
pub fn record(ctx: &egui::Context, r: Record) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let log = d.get_temp_mut_or_default::<Log>(log_id());
        if log.0 != pass {
            *log = (pass, Vec::new());
        }
        log.1.push(r);
    });
}

/// The popups drawn this pass.
pub fn open_popups(ctx: &egui::Context) -> Vec<Record> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<Log>(log_id()))
        .filter(|l| l.0 == pass)
        .map(|l| l.1)
        .unwrap_or_default()
}

/// The rects of the popups drawn this pass: what hides the terminal grids under them.
pub fn open_rects(ctx: &egui::Context) -> Vec<Rect> {
    open_popups(ctx).into_iter().map(|r| r.rect).collect()
}

fn published_id() -> Id {
    Id::new("bevy_ui_kit::popover::published")
}

/// Publish the rects of the popups drawn this pass for what draws over egui (the terminal grid cameras, in another pass of the frame):
/// call it once at the end of the chrome pass. An empty pass clears them. The list lives in the context's own storage, so two
/// windows (or two contexts) never read each other's popups, and a window that stops publishing leaves nothing behind.
pub fn publish_rects(ctx: &egui::Context) {
    let rects = open_rects(ctx);
    ctx.data_mut(|d| d.insert_temp(published_id(), rects));
}

/// The rects `publish_rects` last published in this context, in points.
pub fn published_rects(ctx: &egui::Context) -> Vec<Rect> {
    ctx.data(|d| d.get_temp::<Vec<Rect>>(published_id()))
        .unwrap_or_default()
}

/// Note a control that opens a popup, by name, so the capture rig can click it (`pane_more`, `sort_select`, `status`, `go`).
pub fn note_anchor(ctx: &egui::Context, name: &str, rect: Rect) {
    if !crate::motion::is_capture(ctx) {
        return;
    }
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let log = d.get_temp_mut_or_default::<(u64, Vec<(String, Rect)>)>(anchors_id());
        if log.0 != pass {
            *log = (pass, Vec::new());
        }
        log.1.retain(|(n, _)| n != name);
        log.1.push((name.to_string(), rect));
    });
}

/// The anchors noted this pass.
pub fn noted_anchors(ctx: &egui::Context) -> Vec<(String, Rect)> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<(u64, Vec<(String, Rect)>)>(anchors_id()))
        .filter(|l| l.0 == pass)
        .map(|l| l.1)
        .unwrap_or_default()
}

/// How a popover ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Close {
    /// A press that began outside it, after it was open.
    Outside,
    Escape,
    /// The content asked (`ui.close()`), after a choice.
    Chosen,
    /// The window lost focus.
    Blurred,
}

/// What a `show` frame returns: the popup's rect and, when it ended this frame, how.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub rect: Rect,
    pub closed: Option<Close>,
}

/// An anchored popup surface. `id` is stable for the life of the popup; `anchor` is the control's own rect.
pub struct Popover {
    id: Id,
    anchor: Rect,
    align: Align,
    width: Option<f32>,
    min_width: f32,
    gap: f32,
    anchor_is_inside: bool,
    notch: bool,
}

/// The notch of an anchored glass popover: a 16 wide, 8 high bump on the edge facing the trigger, pointing at the middle of the anchor.
pub const NOTCH_W: f32 = 24.0;
pub const NOTCH_H: f32 = 10.0;

impl Popover {
    pub fn new(id: impl std::hash::Hash, anchor: Rect) -> Self {
        Self {
            id: Id::new(("bevy_ui_kit::popover", id)),
            anchor,
            align: Align::Left,
            width: None,
            min_width: 0.0,
            gap: GAP,
            anchor_is_inside: true,
            notch: false,
        }
    }
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }
    /// The popup's outer width (menus know theirs from their labels). It is held to the window less its edges.
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
    /// The popup is at least this wide (a select is as wide as its control).
    pub fn min_width(mut self, w: f32) -> Self {
        self.min_width = w;
        self
    }
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    /// Whether a press on the anchor is not an outside press (the default: the anchor's own click toggles the popup). A menu that holds
    /// the modal layer, which blocks the anchor's click, says false and closes on a press there.
    pub fn anchor_is_inside(mut self, yes: bool) -> Self {
        self.anchor_is_inside = yes;
        self
    }

    /// Draw a notch on the edge that faces the anchor, pointing at its middle (a Liquid Glass popover opened by a button, as the macOS
    /// agent actions popover). Glass looks only: in every other look it does nothing. The popup stands `NOTCH_H` further from the anchor.
    pub fn notch(mut self, yes: bool) -> Self {
        self.notch = yes;
        self
    }

    /// The layer the popup's area draws in.
    pub fn layer(&self) -> egui::LayerId {
        egui::LayerId::new(egui::Order::Foreground, self.id.with("area"))
    }

    /// The bounds a popup keeps to: the window's content rect less `EDGE`.
    pub fn bounds(ctx: &egui::Context) -> Rect {
        let c = ctx.content_rect();
        c.shrink(EDGE.min(c.width() / 4.0).min(c.height() / 4.0))
    }

    /// Draw the popup this frame and run `add` in its frame. Call it every frame the popup is open. The measured size of the last
    /// frame places it (the first frame is drawn off screen by egui's sizing pass and repeated at once).
    pub fn show<R>(
        self,
        ctx: &egui::Context,
        t: &Tokens,
        add: impl FnOnce(&mut egui::Ui) -> R,
    ) -> (Shown, Option<R>) {
        let area_id = self.id.with("area");
        let size_id = self.id.with("size");
        let born_id = self.id.with("born");
        let bounds = Self::bounds(ctx);
        let m = metrics(t);
        let known: Option<Vec2> = ctx.data(|d| d.get_temp(size_id));
        let frame_nr = ctx.cumulative_frame_nr();
        let born: u64 = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(born_id, || frame_nr));
        let age = (frame_nr.saturating_sub(born) + 1).min(u64::from(u32::MAX)) as u32;
        let outer_w = self
            .width
            .map(|w| w.max(self.min_width).min(bounds.width()));
        // The size of the last frame decides the side and the corner; the first frame guesses.
        let guess = known.unwrap_or(Vec2::new(
            outer_w.unwrap_or(self.min_width.max(140.0)),
            120.0,
        ));
        let align = match self.align {
            Align::Auto if self.anchor.min.x + guess.x > bounds.max.x => Align::Right,
            Align::Auto => Align::Left,
            a => a,
        };
        let notch = self.notch && crate::menu::glass_surface(t);
        let gap = if notch { self.gap + NOTCH_H } else { self.gap };
        let (want, side) = place(self.anchor, guess, align, gap, bounds);
        // A popup taller than the room on its side scrolls: its rows sit in a scroll area at most this high.
        let room = match side {
            Side::Below => bounds.max.y - (self.anchor.max.y + gap),
            Side::Above => self.anchor.min.y - gap - bounds.min.y,
        }
        .max(ROW_ROOM);
        let (pivot, at) = match (align, side) {
            (Align::Right, Side::Below) => (Align2::RIGHT_TOP, want.right_top()),
            (Align::Right, Side::Above) => (Align2::RIGHT_BOTTOM, want.right_bottom()),
            (_, Side::Below) => (Align2::LEFT_TOP, want.left_top()),
            (_, Side::Above) => (Align2::LEFT_BOTTOM, want.left_bottom()),
        };
        let glass = crate::menu::glass_surface(t);
        let pid = self.id.with("popover-in");
        if glass {
            // Scale 0.97 to 1 about the anchoring corner (off in a capture and under reduced motion).
            let k = crate::motion::popover_scale(crate::motion::enter(
                ctx,
                pid,
                crate::button::Motion::popover_140(),
            ));
            ctx.set_transform_layer(
                self.layer(),
                egui::emath::TSTransform::new(at.to_vec2() * (1.0 - k), k),
            );
        }
        let mut inner = None;
        let mut chosen = false;
        let mut natural_h = 0.0f32;
        let (min_w, pad) = (self.min_width, f32::from(m.pad));
        let stroke_w = m.stroke;
        let area = egui::Area::new(area_id)
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .pivot(pivot)
            .constrain_to(bounds)
            .interactable(true)
            .show(ctx, |ui| {
                if glass {
                    let p_in =
                        crate::motion::enter(ui.ctx(), pid, crate::button::Motion::popover_140());
                    ui.set_opacity(p_in);
                }
                let framed = frame(t).show(ui, |ui| {
                    let inner_w = |w: f32| (w - 2.0 * (pad + stroke_w)).max(1.0);
                    match outer_w {
                        Some(w) => ui.set_width(inner_w(w)),
                        None if min_w > 0.0 => ui.set_min_width(inner_w(min_w)),
                        None => {}
                    }
                    let chrome = 2.0 * (pad + stroke_w);
                    ui.scope_builder(egui::UiBuilder::new().closable(), |ui| {
                        let scrolled = egui::ScrollArea::vertical()
                            .id_salt("popover-rows")
                            .max_height((room - chrome).max(ROW_ROOM))
                            .auto_shrink([false, true])
                            .show(ui, add);
                        chosen = ui.should_close();
                        natural_h = scrolled.content_size.y + chrome;
                        scrolled.inner
                    })
                    .inner
                });
                if glass {
                    crate::menu::paint_popover_highlight(ui.painter(), framed.response.rect, t);
                    crate::button::record_control_r(
                        ui.ctx(),
                        "popover",
                        framed.response.rect,
                        f32::from(m.radius),
                    );
                    if notch {
                        paint_notch(ui.painter(), framed.response.rect, self.anchor, side, t);
                    }
                }
                inner = Some(framed.inner);
            });
        let rect = area.response.rect;
        // What the popup wants (its rows' height whole, not the part the room shows) places it next frame.
        ctx.data_mut(|d| {
            d.insert_temp(
                size_id,
                Vec2::new(rect.width(), natural_h.max(rect.height())),
            )
        });
        let real_side = side;
        record(
            ctx,
            Record {
                id: format!("{:x}", self.id.value()),
                rect,
                anchor: Some(self.anchor),
                fill_alpha: m.fill_alpha,
                stroke: m.stroke,
                shadow_blur: m.shadow.blur,
                align: match align {
                    Align::Right => "right",
                    _ => "left",
                },
                side: match real_side {
                    Side::Below => "below",
                    Side::Above => "above",
                },
                frames: age,
            },
        );
        let escape = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let inside_anchor = if self.anchor_is_inside {
            self.anchor
        } else {
            Rect::NOTHING
        };
        let closed = if escape {
            Some(Close::Escape)
        } else if chosen {
            Some(Close::Chosen)
        } else if !ctx.input(|i| i.focused) {
            Some(Close::Blurred)
        } else if age > 1 && pressed_outside(ctx, rect, inside_anchor) {
            Some(Close::Outside)
        } else {
            None
        };
        (Shown { rect, closed }, inner)
    }

    /// Forget the popup's memory: call when it closes.
    pub fn forget(ctx: &egui::Context, id: impl std::hash::Hash) {
        let id = Id::new(("bevy_ui_kit::popover", id));
        ctx.data_mut(|d| {
            d.remove_temp::<Vec2>(id.with("size"));
            d.remove_temp::<u64>(id.with("born"));
        });
        crate::motion::leave(ctx, id.with("popover-in"));
    }
}

fn open_flag(id: Id) -> Id {
    id.with("open-flag")
}

fn menu_id(id: impl std::hash::Hash) -> Id {
    Id::new(("bevy_ui_kit::popover::menu", id))
}

/// Open the menu `id` of `menu` (a capture opens one by name).
pub fn open(ctx: &egui::Context, id: impl std::hash::Hash) {
    ctx.data_mut(|d| d.insert_temp(open_flag(menu_id(id)), true));
}

/// Close the menu `id` of `menu`.
pub fn close(ctx: &egui::Context, id: impl std::hash::Hash) {
    let m = menu_id(id);
    ctx.data_mut(|d| {
        d.insert_temp(open_flag(m), false);
        d.remove_temp::<f32>(m.with("rows-width"));
    });
    Popover::forget(ctx, m);
}

/// The notch of a glass popover: a triangle with a softened tip on the edge of `rect` that faces `anchor`, pointing at the anchor's middle
/// (held clear of the corner arcs). It is outside `rect`, filled with the surface colour and edged on its two slanted sides.
pub fn paint_notch(painter: &egui::Painter, rect: Rect, anchor: Rect, side: Side, t: &Tokens) {
    let r = f32::from(crate::menu::POPOVER_RADIUS);
    let half = NOTCH_W / 2.0;
    let lo = rect.left() + r + half;
    let hi = rect.right() - r - half;
    if lo > hi {
        return;
    }
    let cx = anchor.center().x.clamp(lo, hi);
    let (base, tip) = match side {
        Side::Below => (rect.top(), rect.top() - NOTCH_H),
        Side::Above => (rect.bottom(), rect.bottom() + NOTCH_H),
    };
    let c = t.card;
    let fill = egui::Color32::from_rgba_unmultiplied(
        c[0],
        c[1],
        c[2],
        (crate::menu::POPOVER_FILL_ALPHA * 255.0).round() as u8,
    );
    let pts = vec![
        egui::pos2(cx - half, base),
        egui::pos2(cx - 1.5, tip + 1.0),
        egui::pos2(cx, tip),
        egui::pos2(cx + 1.5, tip + 1.0),
        egui::pos2(cx + half, base),
    ];
    // The shadow-free fill, then the two slanted edges; the base stays open so the panel's own edge does not double.
    painter.add(egui::Shape::convex_polygon(
        pts.clone(),
        fill,
        egui::Stroke::NONE,
    ));
    let edge = egui::Stroke::new(1.0, crate::menu::popover_edge(t));
    painter.add(egui::Shape::line(pts, edge));
    // Wipe the panel's edge under the base so the notch opens into the panel.
    painter.line_segment(
        [
            egui::pos2(cx - half + 1.0, base),
            egui::pos2(cx + half - 1.0, base),
        ],
        egui::Stroke::new(1.5, fill),
    );
}

/// Whether the menu `id` of `menu` is open.
pub fn is_open(ctx: &egui::Context, id: impl std::hash::Hash) -> bool {
    ctx.data(|d| d.get_temp::<bool>(open_flag(menu_id(id))))
        .unwrap_or(false)
}

/// The popup menu of a control, on the kit surface: what `egui::Popup::menu(&resp).id(id).show(add)` was. A click on `anchor` toggles it,
/// a click on a row, an outside press, Escape or a lost window focus closes it. `add` lays out stock egui rows (buttons, selectable
/// labels, separators) in the menu style, one per line, as wide as the anchor at the least.
pub fn menu<R>(
    ctx: &egui::Context,
    t: &Tokens,
    anchor: &egui::Response,
    id: impl std::hash::Hash,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let flag = open_flag(menu_id(&id));
    let mut is_up = ctx.data(|d| d.get_temp::<bool>(flag)).unwrap_or(false);
    if anchor.clicked() {
        if is_up {
            close(ctx, &id);
        } else {
            open(ctx, &id);
        }
        is_up = !is_up;
    }
    if !is_up {
        return None;
    }
    // The rows' own widest width is measured on the first frame (they sit at their natural width); every frame after it lays them out
    // justified at that width, so a hover fill spans the menu and the menu is no wider than its widest row.
    let width_id = menu_id(&id).with("rows-width");
    let known: Option<f32> = ctx.data(|d| d.get_temp(width_id));
    let mut pop = Popover::new(menu_id(&id), anchor.rect)
        .align(Align::Auto)
        .min_width(anchor.rect.width());
    if let Some(w) = known {
        pop = pop.width(w.max(anchor.rect.width()));
    }
    let (shown, inner) = pop.show(ctx, t, |ui| {
        egui::containers::menu::menu_style(ui.style_mut());
        let layout = if known.is_some() {
            egui::Layout::top_down_justified(egui::Align::Min)
        } else {
            egui::Layout::top_down(egui::Align::Min)
        };
        let out = ui.with_layout(layout, add);
        if known.is_none() {
            let m = metrics(t);
            let w = out.response.rect.width() + 2.0 * (f32::from(m.pad) + m.stroke);
            ui.ctx().data_mut(|d| d.insert_temp(width_id, w));
        }
        out.inner
    });
    let clicked_row = ctx.input(|i| {
        i.pointer.any_click()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| shown.rect.contains(p))
    });
    if shown.closed == Some(Close::Escape) {
        // Focus goes back to the control that opened the menu.
        anchor.request_focus();
    }
    if shown.closed.is_some() || clicked_row {
        close(ctx, &id);
    }
    inner
}

/// A press this frame that began outside both the popup and its anchor (a press on the anchor toggles through the anchor's own
/// click, so it is not an outside press here).
pub fn pressed_outside(ctx: &egui::Context, rect: Rect, anchor: Rect) -> bool {
    ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !rect.contains(p) && !anchor.contains(p))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: fn() -> Rect = || Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0));

    #[test]
    fn a_left_aligned_popup_lines_up_with_the_anchors_left_edge() {
        let a = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(80.0, 30.0));
        let (r, side) = place(a, Vec2::new(200.0, 120.0), Align::Left, 4.0, WIN());
        assert_eq!(side, Side::Below);
        assert_eq!(r.min, Pos2::new(100.0, 84.0));
    }

    #[test]
    fn a_right_aligned_popup_lines_up_with_the_anchors_right_edge() {
        let a = Rect::from_min_size(Pos2::new(1150.0, 10.0), Vec2::new(30.0, 30.0));
        let (r, _) = place(a, Vec2::new(200.0, 120.0), Align::Right, 4.0, WIN());
        assert_eq!(r.max.x, 1180.0);
        assert_eq!(r.width(), 200.0);
    }

    #[test]
    fn it_flips_above_when_there_is_no_room_below_and_more_above() {
        let a = Rect::from_min_size(Pos2::new(100.0, 700.0), Vec2::new(80.0, 30.0));
        let (r, side) = place(a, Vec2::new(200.0, 150.0), Align::Left, 4.0, WIN());
        assert_eq!(side, Side::Above);
        assert_eq!(r.max.y, 696.0);
    }

    #[test]
    fn it_stays_inside_the_bounds_at_every_edge() {
        let b = WIN();
        for x in [0.0, 600.0, 1250.0] {
            for al in [Align::Left, Align::Right] {
                let a = Rect::from_min_size(Pos2::new(x, 10.0), Vec2::new(30.0, 30.0));
                let (r, _) = place(a, Vec2::new(300.0, 200.0), al, 4.0, b);
                assert!(b.contains_rect(r), "{x} {al:?} {r:?}");
            }
        }
    }

    #[test]
    fn a_popup_wider_than_the_bounds_sits_at_the_corner() {
        let b = Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 400.0));
        let a = Rect::from_min_size(Pos2::new(150.0, 10.0), Vec2::new(30.0, 30.0));
        let (r, _) = place(a, Vec2::new(300.0, 100.0), Align::Right, 4.0, b);
        assert_eq!(r.min.x, 0.0);
    }
}
