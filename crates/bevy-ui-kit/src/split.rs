//! Resizable split panes (task K4): two children and a drag handle between them.
//!
//! The handle is `DIVIDER_W` (8 px) across, which is also its hit area. A press and drag moves it 1:1 from where the drag
//! started, Left and Right (or Up and Down in a stacked split) move it by 3 percent while it has focus, Home and End go to the
//! ends of the range, and a double click puts it back to the default. Both children keep their minimum size while the area has
//! room for both. The handle is an AccessKit `Splitter` (the focusable separator) with its percentage as the value.
//!
//! The ratio is one plain `f32` the caller owns, so persisting it is saving a number (`bevy_ui_core::layout::encode_ratios`).

use crate::pane::{rgb, set_node};
use bevy_egui::egui::{
    self, CornerRadius, CursorIcon, EventFilter, Id, Key, Modifiers, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, accesskit,
};
pub use bevy_ui_core::layout::SplitDir;
use bevy_ui_core::layout::{
    DIVIDER_W, PANE_MIN_H, PANE_MIN_W, RATIO_DEFAULT, RATIO_MAX, RATIO_MIN, RATIO_STEP, split_sizes,
};
use bevy_ui_core::tokens::Tokens;

/// The least a drag handle may be across, in logical pixels.
pub const MIN_HIT: f32 = 8.0;
/// The solid band that shows while the divider is pointed at, and the gap between the three dots of its grip.
pub const HOVER_ZONE: f32 = 4.0;
pub const GRIP_STEP: f32 = 6.0;

/// What a split keeps: minimum sizes, the reset ratio and the keyboard step.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitOptions {
    pub min_a: f32,
    pub min_b: f32,
    pub default_ratio: f32,
    pub step: f32,
}

impl SplitOptions {
    pub fn for_dir(dir: SplitDir) -> Self {
        let min = match dir {
            SplitDir::Row => PANE_MIN_W,
            SplitDir::Col => PANE_MIN_H,
        };
        Self {
            min_a: min,
            min_b: min,
            default_ratio: RATIO_DEFAULT,
            step: RATIO_STEP,
        }
    }
}

/// Where the two children and the handle go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplitRects {
    pub a: Rect,
    pub handle: Rect,
    pub b: Rect,
    /// The ratio actually shown (the asked ratio after the range and the minimum sizes).
    pub ratio: f32,
}

/// Lay a split out in `area`. `a`, the handle and `b` tile `area` exactly.
pub fn split_rects(area: Rect, dir: SplitDir, ratio: f32, o: &SplitOptions) -> SplitRects {
    let total = match dir {
        SplitDir::Row => area.width(),
        SplitDir::Col => area.height(),
    };
    let (sa, sb) = split_sizes(total, ratio, o.min_a, o.min_b);
    let handle = DIVIDER_W.min((total - sa - sb).max(0.0));
    let (a, handle_r, b) = match dir {
        SplitDir::Row => (
            Rect::from_min_size(area.min, egui::vec2(sa, area.height())),
            Rect::from_min_size(
                egui::pos2(area.min.x + sa, area.min.y),
                egui::vec2(handle, area.height()),
            ),
            Rect::from_min_size(
                egui::pos2(area.min.x + sa + handle, area.min.y),
                egui::vec2(sb, area.height()),
            ),
        ),
        SplitDir::Col => (
            Rect::from_min_size(area.min, egui::vec2(area.width(), sa)),
            Rect::from_min_size(
                egui::pos2(area.min.x, area.min.y + sa),
                egui::vec2(area.width(), handle),
            ),
            Rect::from_min_size(
                egui::pos2(area.min.x, area.min.y + sa + handle),
                egui::vec2(area.width(), sb),
            ),
        ),
    };
    let free = sa + sb;
    SplitRects {
        a,
        handle: handle_r,
        b,
        ratio: if free > 0.0 { sa / free } else { ratio },
    }
}

/// The ratio a key asks for on a handle that currently shows `ratio`, or None for a key the handle does not use.
pub fn key_ratio(dir: SplitDir, key: Key, ratio: f32, step: f32) -> Option<f32> {
    let next = match (dir, key) {
        (SplitDir::Row, Key::ArrowLeft) | (SplitDir::Col, Key::ArrowUp) => ratio - step,
        (SplitDir::Row, Key::ArrowRight) | (SplitDir::Col, Key::ArrowDown) => ratio + step,
        (_, Key::Home) => RATIO_MIN,
        (_, Key::End) => RATIO_MAX,
        _ => return None,
    };
    Some(next.clamp(RATIO_MIN, RATIO_MAX))
}

/// The keys a handle reads.
const KEYS: [Key; 6] = [
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::ArrowUp,
    Key::ArrowDown,
    Key::Home,
    Key::End,
];

/// What a split did this frame.
pub struct SplitResponse {
    /// The ratio now (the caller's value, updated).
    pub ratio: f32,
    pub changed: bool,
    /// The drag handle.
    pub handle: Response,
    pub rects: SplitRects,
}

/// Draw a split filling the space left in `ui`. `name` names the handle for assistive technology ("Resize panes").
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    dir: SplitDir,
    ratio: &mut f32,
    name: &str,
    tokens: &Tokens,
    opts: &SplitOptions,
    add_a: impl FnOnce(&mut Ui),
    add_b: impl FnOnce(&mut Ui),
) -> SplitResponse {
    let area = ui.available_rect_before_wrap();
    ui.allocate_rect(area, Sense::hover());
    let id = ui.id().with(id_salt);
    let hid = id.with("handle");
    let start = if ratio.is_finite() {
        *ratio
    } else {
        opts.default_ratio
    };
    let mut rects = split_rects(area, dir, start, opts);

    let resp = ui.interact(rects.handle, hid, Sense::click_and_drag());
    let mut next = rects.ratio;
    let avail = match dir {
        SplitDir::Row => area.width(),
        SplitDir::Col => area.height(),
    } - DIVIDER_W;
    let axis = |p: egui::Pos2| match dir {
        SplitDir::Row => p.x,
        SplitDir::Col => p.y,
    };
    // Every move is measured against where the press landed and the ratio it started from, so the handle tracks the pointer
    // 1:1 and the drag threshold costs nothing.
    if resp.drag_started() {
        ui.data_mut(|d| d.insert_temp(hid, rects.ratio));
    }
    if resp.dragged() && avail > 0.0 {
        let origin = ui.input(|i| i.pointer.press_origin());
        if let (Some(p), Some(p0), Some(r0)) = (
            resp.interact_pointer_pos(),
            origin,
            ui.data(|d| d.get_temp::<f32>(hid)),
        ) {
            next = r0 + (axis(p) - axis(p0)) / avail;
        }
    }
    if resp.double_clicked() {
        next = opts.default_ratio;
    }
    if resp.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                hid,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            )
        });
        for key in KEYS {
            if let Some(r) = key_ratio(dir, key, next, opts.step)
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, key))
            {
                next = r;
            }
        }
    }
    next = next.clamp(RATIO_MIN, RATIO_MAX);
    let changed = (next - rects.ratio).abs() > f32::EPSILON;
    if changed {
        *ratio = next;
        rects = split_rects(area, dir, next, opts);
    } else if !ratio.is_finite() {
        *ratio = rects.ratio;
    }
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(match dir {
            SplitDir::Row => CursorIcon::ResizeHorizontal,
            SplitDir::Col => CursorIcon::ResizeVertical,
        });
    }

    // The handle: a hairline, an accent line while pointed at or dragged, and a ring while it has keyboard focus.
    let painter = ui.painter_at(rects.handle);
    let c = rects.handle.center();
    // The macOS divider is a plain hairline (an NSSplitView thin divider): no hover band, no accent line, no grip. The cursor still
    // changes over it.
    let native_hairline = tokens.is_macos_family();
    let live = (resp.dragged() || resp.hovered()) && !native_hairline;
    let (line, w) = if live {
        (rgb(tokens.accent), 2.0)
    } else {
        (rgb(tokens.line), 1.0)
    };
    // A 4 px hover zone: a solid band centred on the divider while it is pointed at or dragged, so the wide hit area is visible.
    if live {
        let band = match dir {
            SplitDir::Row => {
                Rect::from_center_size(c, egui::vec2(HOVER_ZONE, rects.handle.height()))
            }
            SplitDir::Col => {
                Rect::from_center_size(c, egui::vec2(rects.handle.width(), HOVER_ZONE))
            }
        };
        painter.rect_filled(band, 0.0, rgb(tokens.hover));
    }
    match dir {
        SplitDir::Row => {
            painter.vline(c.x, rects.handle.y_range(), Stroke::new(w, line));
        }
        SplitDir::Col => {
            painter.hline(rects.handle.x_range(), c.y, Stroke::new(w, line));
        }
    }
    // The grip: three dots along the divider's middle, in the control border, so the handle reads as one at rest.
    for k in -1..=1 {
        if native_hairline {
            break;
        }
        let d = k as f32 * GRIP_STEP;
        let at = match dir {
            SplitDir::Row => egui::pos2(c.x, c.y + d),
            SplitDir::Col => egui::pos2(c.x + d, c.y),
        };
        painter.circle_filled(at, 1.5, rgb(tokens.border));
    }
    if resp.has_focus() {
        if tokens.macos_glass {
            crate::button::paint_ring_on(
                &painter,
                rects.handle.shrink(1.0),
                tokens,
                CornerRadius::same(2),
            );
        } else {
            painter.rect_stroke(
                rects.handle.shrink(1.0),
                CornerRadius::same(2),
                Stroke::new(2.0, rgb(tokens.accent)),
                StrokeKind::Inside,
            );
        }
    }

    let percent = (rects.ratio * 100.0).round();
    set_node(
        ui.ctx(),
        hid,
        rects.handle,
        true,
        accesskit::Role::Splitter,
        name,
        |n| {
            n.set_numeric_value(percent as f64);
            n.set_min_numeric_value((RATIO_MIN * 100.0).round() as f64);
            n.set_max_numeric_value((RATIO_MAX * 100.0).round() as f64);
            n.set_numeric_value_step(opts.step as f64 * 100.0);
            n.set_value(format!("{percent} percent"));
            // A side by side split has a vertical bar.
            n.set_orientation(match dir {
                SplitDir::Row => accesskit::Orientation::Vertical,
                SplitDir::Col => accesskit::Orientation::Horizontal,
            });
        },
    );

    for (rect, salt, add) in [
        (rects.a, "a", Box::new(add_a) as Box<dyn FnOnce(&mut Ui)>),
        (rects.b, "b", Box::new(add_b)),
    ] {
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt((id, salt)));
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        add(&mut child);
    }

    SplitResponse {
        ratio: *ratio,
        changed,
        handle: resp,
        rects,
    }
}

/// The id of a split's handle for a given salt, for a caller that wants to focus it.
pub fn handle_id(ui: &Ui, id_salt: impl std::hash::Hash) -> Id {
    ui.id().with(id_salt).with("handle")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(w: f32, h: f32) -> Rect {
        Rect::from_min_size(egui::pos2(3.0, 5.0), egui::vec2(w, h))
    }

    #[test]
    fn the_handle_is_at_least_8_px_and_the_three_parts_tile_the_area() {
        const { assert!(DIVIDER_W >= MIN_HIT) };
        for dir in [SplitDir::Row, SplitDir::Col] {
            let o = SplitOptions::for_dir(dir);
            for (w, h) in [
                (252.0, 400.0),
                (322.0, 700.0),
                (1000.0, 764.0),
                (40.0, 40.0),
                (0.0, 0.0),
            ] {
                for ratio in [0.0, 0.15, 0.5, 0.85, 1.0, 7.0] {
                    let a = area(w, h);
                    let r = split_rects(a, dir, ratio, &o);
                    let sum = r.a.area() + r.handle.area() + r.b.area();
                    assert!(
                        (sum - a.area()).abs() < 0.5,
                        "{dir:?} {w}x{h} {ratio}: {sum}"
                    );
                    for p in [r.a, r.handle, r.b] {
                        assert!(a.expand(0.5).contains_rect(p), "{p:?} outside {a:?}");
                    }
                    if w >= 220.0 && h >= 160.0 {
                        let across = if dir == SplitDir::Row {
                            r.handle.width()
                        } else {
                            r.handle.height()
                        };
                        assert!(across >= MIN_HIT, "{across}");
                    }
                }
            }
        }
    }

    #[test]
    fn minimum_sizes_hold_while_there_is_room() {
        let o = SplitOptions::for_dir(SplitDir::Row);
        let r = split_rects(area(400.0, 100.0), SplitDir::Row, 0.0, &o);
        assert_eq!(r.a.width(), PANE_MIN_W);
        let r = split_rects(area(400.0, 100.0), SplitDir::Row, 1.0, &o);
        assert_eq!(r.b.width(), PANE_MIN_W);
        assert!(r.ratio < RATIO_MAX);
    }

    #[test]
    fn arrows_move_the_handle_on_its_own_axis_only() {
        assert!(
            (key_ratio(SplitDir::Row, Key::ArrowRight, 0.5, 0.03).unwrap() - 0.53).abs() < 1e-6
        );
        assert!((key_ratio(SplitDir::Row, Key::ArrowLeft, 0.5, 0.03).unwrap() - 0.47).abs() < 1e-6);
        assert_eq!(key_ratio(SplitDir::Row, Key::ArrowUp, 0.5, 0.03), None);
        assert!((key_ratio(SplitDir::Col, Key::ArrowDown, 0.5, 0.03).unwrap() - 0.53).abs() < 1e-6);
        assert_eq!(key_ratio(SplitDir::Col, Key::ArrowLeft, 0.5, 0.03), None);
        assert_eq!(
            key_ratio(SplitDir::Row, Key::ArrowRight, 0.84, 0.03),
            Some(RATIO_MAX)
        );
        assert_eq!(
            key_ratio(SplitDir::Col, Key::Home, 0.5, 0.03),
            Some(RATIO_MIN)
        );
        assert_eq!(
            key_ratio(SplitDir::Col, Key::End, 0.5, 0.03),
            Some(RATIO_MAX)
        );
        assert_eq!(key_ratio(SplitDir::Row, Key::Enter, 0.5, 0.03), None);
    }
}
