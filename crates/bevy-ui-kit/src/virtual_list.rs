//! A virtualised list (task K2). egui does not virtualise, so this builds only the rows inside the viewport: a list of
//! 10,000 fixed-height rows costs the same as one of 30. It carries the keyboard model (Up, Down, PageUp, PageDown, Home,
//! End, type-ahead, Enter, Ctrl+C), the wheel, a draggable scrollbar, scroll-to-index and the AccessKit nodes.
//! `list` and `tree` are built on `virtual_list`.
//!
//! AccessKit: the list is a `Role::List` (`Role::Tree` for the tree) that is one tab stop and names the selected row as
//! its active descendant. Each row that is built is a `ListItem` (`TreeItem`) with its label, the selected flag, and the
//! set size and position, so a screen reader says "item N of M" even though only the rows on screen exist.

use std::ops::Range;

use crate::egui::{self, accesskit};
use crate::list::{ListState, Nav, navigate};
use crate::scroll::{SCROLLBAR_W, ScrollModel, wheel_and_bar};
use bevy_ui_core::tokens::{Rgb, Tokens};

/// The rows `[first, last)` that intersect the viewport, for `count` rows of `row_h` points.
pub fn visible_range(scroll: &ScrollModel, row_h: f32, count: usize) -> Range<usize> {
    let h = row_h.max(1.0);
    if count == 0 || scroll.viewport <= 0.0 {
        return 0..0;
    }
    let first = ((scroll.offset / h).floor().max(0.0) as usize).min(count);
    let last = (((scroll.offset + scroll.viewport) / h).ceil().max(0.0) as usize).min(count);
    first..last.max(first)
}

/// How many whole rows a page holds (at least one).
pub fn page_rows(viewport: f32, row_h: f32) -> usize {
    ((viewport / row_h.max(1.0)).floor() as usize).max(1)
}

/// The vertical span `(top, bottom)` of row `i` in content coordinates.
pub fn row_span(i: usize, row_h: f32) -> (f32, f32) {
    let h = row_h.max(1.0);
    (i as f32 * h, (i + 1) as f32 * h)
}

/// What a list draws and says about one row. Called for built rows, and for every row only while matching type-ahead.
#[derive(Clone, Debug, Default)]
pub struct RowInfo {
    /// The accessible name, and the text type-ahead matches.
    pub label: String,
    /// Text Ctrl+C copies when this row has the selection; `None` marks the row not copyable.
    pub copy: Option<String>,
    /// Tree level (1 based) and expanded state; `None` for a flat list row.
    pub level: Option<usize>,
    pub expanded: Option<bool>,
    /// Set size and 1-based position when they differ from the row count and index (a tree counts siblings).
    pub set: Option<(usize, usize)>,
}

impl RowInfo {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    /// Mark the row text copyable with Ctrl+C: the label is what gets copied.
    pub fn copyable(mut self) -> Self {
        self.copy = Some(self.label.clone());
        self
    }

    pub fn copy_text(mut self, text: impl Into<String>) -> Self {
        self.copy = Some(text.into());
        self
    }
}

/// Handed to the row callback.
#[derive(Clone, Copy, Debug)]
pub struct RowCtx {
    pub index: usize,
    /// The full row rectangle (it may be partly outside the viewport; painting is clipped).
    pub rect: egui::Rect,
    pub selected: bool,
    /// The list has keyboard focus.
    pub focused: bool,
    pub hovered: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    List,
    Tree,
}

pub struct VirtualOptions<'a> {
    /// The accessible name of the list.
    pub name: &'a str,
    pub row_height: f32,
    pub count: usize,
    /// A fixed viewport height; the height the ui has left when `None`.
    pub height: Option<f32>,
    pub reduced_motion: bool,
    pub kind: Kind,
    /// Row left inset, for the row callback to use: tree levels add to it.
    pub pad: f32,
}

impl Default for VirtualOptions<'_> {
    fn default() -> Self {
        Self {
            name: "",
            row_height: 28.0,
            count: 0,
            height: None,
            reduced_motion: false,
            kind: Kind::List,
            pad: 8.0,
        }
    }
}

/// What happened in a frame.
#[derive(Clone, Debug)]
pub struct ListOutput {
    pub selection_changed: bool,
    pub clicked: Option<usize>,
    /// Enter or a double click.
    pub activated: Option<usize>,
    /// The text Ctrl+C put on the clipboard.
    pub copied: Option<String>,
    pub has_focus: bool,
    pub range: Range<usize>,
    pub rect: egui::Rect,
    /// The list's AccessKit id, for callers that attach more to it.
    pub id: egui::Id,
}

pub fn color(c: Rgb) -> egui::Color32 {
    egui::Color32::from_rgb(c[0], c[1], c[2])
}

/// Draw the list. `info` describes a row; `draw` paints it (the list has already drawn the hover and selection fill and
/// the focus ring). Scroll to a row with `state.scroll.reveal(top, bottom)` or `scroll_to_index`.
pub fn virtual_list(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    tokens: &Tokens,
    state: &mut ListState,
    opts: &VirtualOptions,
    info: impl Fn(usize) -> RowInfo,
    mut draw: impl FnMut(&mut egui::Ui, &RowCtx),
) -> ListOutput {
    let avail = ui.available_rect_before_wrap();
    let h = opts.row_height.max(1.0);
    let height = opts
        .height
        .map_or(avail.height(), |v| v.min(avail.height()))
        .max(0.0);
    let rect = egui::Rect::from_min_size(avail.min, egui::vec2(avail.width(), height));
    let count = opts.count;

    let mut lui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id_salt)
            .max_rect(rect)
            .sense(egui::Sense::click()),
    );
    lui.set_clip_rect(rect.intersect(ui.clip_rect()));
    lui.allocate_rect(rect, egui::Sense::hover());
    let list_id = lui.unique_id();
    let mut out = ListOutput {
        selection_changed: false,
        clicked: None,
        activated: None,
        copied: None,
        has_focus: false,
        range: 0..0,
        rect,
        id: list_id,
    };

    // Selection and scroll bounds first, so a shrunk list never indexes past its end.
    if let Some(s) = state.selected {
        if count == 0 {
            state.selected = None;
            state.selected_key = None;
        } else if s >= count {
            state.selected = Some(count - 1);
        }
    }
    state.scroll.model.resize(rect.height(), count as f32 * h);

    let has_focus = lui.ctx().memory(|m| m.has_focus(list_id));
    out.has_focus = has_focus;

    if has_focus {
        lui.ctx().memory_mut(|m| {
            m.set_focus_lock_filter(
                list_id,
                egui::EventFilter {
                    vertical_arrows: true,
                    horizontal_arrows: opts.kind == Kind::Tree,
                    ..Default::default()
                },
            )
        });
        handle_keys(&mut lui, state, opts, &info, &mut out);
    }
    if let Some((t, b)) = state.scroll.want_visible.take() {
        state.scroll.model.ensure_visible(t, b);
    }
    wheel_and_bar(
        &mut lui,
        rect,
        list_id,
        &mut state.scroll,
        opts.reduced_motion,
        color(tokens.border),
    );

    let range = visible_range(&state.scroll.model, h, count);
    state.rows_built = range.len();
    out.range = range.clone();
    let bar = if state.scroll.model.content > state.scroll.model.viewport {
        SCROLLBAR_W
    } else {
        0.0
    };
    let offset = state.scroll.model.offset;
    let mut active_descendant = None;
    let mut want_focus = false;
    for i in range {
        let top = rect.top() + i as f32 * h - offset;
        let row = egui::Rect::from_min_size(
            egui::pos2(rect.left(), top),
            egui::vec2(rect.width() - bar, h),
        );
        let row_id = list_id.with(("row", i));
        // Not focusable: the list is the one tab stop and the selected row is its active descendant.
        let resp = lui.interact(row, row_id, egui::Sense::CLICK);
        if resp.clicked() || resp.double_clicked() {
            want_focus = true;
            if state.selected != Some(i) {
                state.selected = Some(i);
                state.selected_key = None;
                out.selection_changed = true;
            }
            out.clicked = Some(i);
            if resp.double_clicked() {
                out.activated = Some(i);
            }
        }
        let selected = state.selected == Some(i);
        let rc = RowCtx {
            index: i,
            rect: row,
            selected,
            focused: has_focus,
            hovered: resp.hovered(),
        };
        paint_row_state(&lui, tokens, &rc, row, row_id);
        draw(&mut lui, &rc);
        let ri = info(i);
        publish_row(
            &lui, tokens, row_id, row, &ri, i, count, selected, opts.kind,
        );
        if selected {
            active_descendant = Some(row_id);
        }
    }

    let (role, orientation) = match opts.kind {
        Kind::List => (accesskit::Role::List, accesskit::Orientation::Vertical),
        Kind::Tree => (accesskit::Role::Tree, accesskit::Orientation::Vertical),
    };
    crate::a11y::publish(lui.ctx(), list_id, role, opts.name, |n| {
        n.set_orientation(orientation);
        n.set_size_of_set(count);
        if let Some(a) = active_descendant {
            n.set_active_descendant(a.value().into());
        }
    });
    // A focus ring on the list when it has focus but no row is on screen to carry it.
    if has_focus && active_descendant.is_none() {
        if tokens.macos_glass {
            // The glass pair's ring (3 px, `ring_spec_in`), concentric with the list's corner.
            crate::button::paint_ring_on(
                lui.painter(),
                rect.shrink(1.0),
                tokens,
                egui::CornerRadius::same(4),
            );
        } else {
            lui.painter().rect_stroke(
                rect.shrink(1.0),
                0.0,
                egui::Stroke::new(2.0, color(tokens.accent)),
                egui::StrokeKind::Inside,
            );
        }
    }
    // The click handed focus away from the list (a row sits on top of it, so the list is not the hovered widget when the
    // click lands). Take it back once the list ui is done, which is after its own last focus check.
    let ctx = lui.ctx().clone();
    drop(lui);
    if want_focus {
        ctx.memory_mut(|m| m.request_focus(list_id));
        out.has_focus = true;
    }
    ui.advance_cursor_after_rect(rect);
    out
}

/// Scroll so that row `index` is in view on the next frame.
pub fn scroll_to_index(state: &mut ListState, index: usize, row_height: f32) {
    let (t, b) = row_span(index, row_height);
    state.scroll.reveal(t, b);
}

pub fn paint_row_state(ui: &egui::Ui, tokens: &Tokens, rc: &RowCtx, row: egui::Rect, id: egui::Id) {
    let p = ui.painter();
    if tokens.windows_fluent {
        // The Windows list (spec `g3-windows.md` 7.3): the selected fill is the row fill (1.5), inset 4 px from the row with radius 4, so
        // it clears the rounded corner of the card that holds the list; the accent pill sits inside it.
        let inner = row.shrink2(egui::vec2(4.0, 2.0));
        let r = tokens.r_control;
        if rc.selected {
            p.rect_filled(inner, r, color(tokens.selection));
            crate::list::paint_selected_marks(p, inner, r, tokens, rc.focused);
        } else if rc.hovered {
            p.rect_filled(inner, r, color(tokens.hover));
        }
        return;
    }
    // The macOS family insets the selection 6 px from the list's edges and 2 px from its neighbours, as a native sidebar does, so a
    // selected row reads as a rounded chip inside the list and never touches its frame.
    let inner = if tokens.is_macos_family() {
        row.shrink2(egui::vec2(6.0, 2.0))
    } else {
        row.shrink2(egui::vec2(2.0, 1.0))
    };
    let r = crate::list::row_radius(tokens, inner.height());
    if tokens.macos_glass {
        // The glass pair: the selection fades in over 200 ms and the hover fill over 120 ms, both eased out (at once under reduced
        // motion and in a capture).
        let ctx = ui.ctx();
        let sel = crate::motion::animate(
            ctx,
            id.with("sel-fade"),
            f32::from(rc.selected),
            crate::button::Motion::ease_out_200(),
        );
        let hov = crate::motion::animate(
            ctx,
            id.with("hover-fade"),
            f32::from(rc.hovered && !rc.selected),
            crate::button::Motion::hover_120(),
        );
        if hov > 0.0 && !rc.selected {
            p.rect_filled(inner, r, color(tokens.hover).gamma_multiply(hov));
        }
        if rc.selected || sel > 0.0 {
            crate::list::paint_selected_marks_at(
                p,
                inner,
                r,
                tokens,
                rc.focused && rc.selected,
                sel,
            );
        }
        return;
    }
    let marks = crate::list::row_marks(tokens, rc.selected, rc.focused, rc.hovered);
    if let Some(f) = marks.fill {
        p.rect_filled(inner, r, color(f));
    }
    if rc.selected {
        crate::list::paint_selected_marks(p, inner, r, tokens, rc.focused);
    }
}

#[allow(clippy::too_many_arguments)] // widget entry point: ui, id, tokens, items, state and callbacks are all required
fn publish_row(
    ui: &egui::Ui,
    _tokens: &Tokens,
    id: egui::Id,
    rect: egui::Rect,
    ri: &RowInfo,
    index: usize,
    count: usize,
    selected: bool,
    kind: Kind,
) {
    let (size, pos) = ri.set.unwrap_or((count, index + 1));
    let role = match kind {
        Kind::List => accesskit::Role::ListItem,
        Kind::Tree => accesskit::Role::TreeItem,
    };
    crate::a11y::publish_at(ui.ctx(), id, rect, false, role, ri.label.as_str(), |n| {
        n.set_selected(selected);
        n.add_action(accesskit::Action::Click);
        n.set_size_of_set(size);
        n.set_position_in_set(pos);
        if let Some(l) = ri.level {
            n.set_level(l);
        }
        if let Some(e) = ri.expanded {
            n.set_expanded(e);
        }
    });
}

/// Keyboard: navigation, type-ahead, Enter, Ctrl+C. Every key it uses is consumed so egui's own focus movement and
/// scrolling do not also act on it.
fn handle_keys(
    ui: &mut egui::Ui,
    state: &mut ListState,
    opts: &VirtualOptions,
    info: &impl Fn(usize) -> RowInfo,
    out: &mut ListOutput,
) {
    let count = opts.count;
    let page = page_rows(state.scroll.model.viewport, opts.row_height);
    let none = egui::Modifiers::NONE;
    let (navs, enter, typed, copy, now) = ui.input_mut(|i| {
        let mut navs = Vec::new();
        for (k, n) in [
            (egui::Key::ArrowDown, Nav::Down),
            (egui::Key::ArrowUp, Nav::Up),
            (egui::Key::PageDown, Nav::PageDown),
            (egui::Key::PageUp, Nav::PageUp),
            (egui::Key::Home, Nav::Home),
            (egui::Key::End, Nav::End),
        ] {
            // Each press is one move: key repeat arrives as more presses.
            for _ in 0..i.count_and_consume_key(none, k) {
                navs.push(n);
            }
        }
        let enter = i.consume_key(none, egui::Key::Enter);
        let mut typed = Vec::new();
        if !i.modifiers.command && !i.modifiers.alt {
            for e in &i.events {
                if let egui::Event::Text(t) = e {
                    typed.extend(t.chars());
                }
            }
        }
        let copy = i.events.iter().any(|e| matches!(e, egui::Event::Copy))
            || i.consume_key(egui::Modifiers::COMMAND, egui::Key::C);
        (navs, enter, typed, copy, i.time)
    });

    let before = state.selected;
    for n in navs {
        state.selected = navigate(state.selected, count, n, page);
    }
    for ch in typed {
        if state.type_ahead.push(ch, now)
            && let Some(i) = state
                .type_ahead
                .find(count, state.selected, |i| info(i).label)
        {
            state.selected = Some(i);
        }
    }
    if state.selected != before {
        state.selected_key = None;
        out.selection_changed = true;
        if let Some(s) = state.selected {
            let (t, b) = row_span(s, opts.row_height);
            state.scroll.model.ensure_visible(t, b);
        }
    }
    if enter {
        out.activated = state.selected;
    }
    if copy && let Some(text) = state.selected.and_then(|s| info(s).copy) {
        ui.ctx().copy_text(text.clone());
        out.copied = Some(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(viewport: f32, content: f32, offset: f32) -> ScrollModel {
        let mut s = ScrollModel::new(viewport, content);
        s.scroll_by(offset);
        s
    }

    #[test]
    fn range_at_the_boundaries() {
        assert_eq!(visible_range(&m(100.0, 0.0, 0.0), 20.0, 0), 0..0);
        assert_eq!(visible_range(&m(100.0, 20.0, 0.0), 20.0, 1), 0..1);
        assert_eq!(visible_range(&m(100.0, 100.0, 0.0), 20.0, 5), 0..5);
        assert_eq!(visible_range(&m(100.0, 200_000.0, 0.0), 20.0, 10_000), 0..5);
        // A partly visible row on each edge is built.
        assert_eq!(
            visible_range(&m(100.0, 200_000.0, 30.0), 20.0, 10_000),
            1..7
        );
        // The end of the list.
        assert_eq!(
            visible_range(&m(100.0, 200_000.0, 1e9), 20.0, 10_000),
            9995..10_000
        );
        // No viewport, no rows.
        assert_eq!(visible_range(&m(0.0, 200.0, 0.0), 20.0, 10), 0..0);
    }

    #[test]
    fn range_follows_a_resize() {
        let mut s = m(100.0, 20_000.0, 19_900.0);
        assert_eq!(visible_range(&s, 20.0, 1000), 995..1000);
        s.resize(300.0, 20_000.0);
        assert_eq!(s.offset, 19_700.0);
        assert_eq!(visible_range(&s, 20.0, 1000), 985..1000);
        s.resize(300.0, 40.0);
        assert_eq!(visible_range(&s, 20.0, 2), 0..2);
    }

    #[test]
    fn range_never_exceeds_the_rows_that_fit() {
        for (vh, off) in [(100.0, 0.0), (100.0, 7.0), (333.0, 12_345.0), (19.0, 999.0)] {
            let r = visible_range(&m(vh, 200_000.0, off), 20.0, 10_000);
            assert!(
                r.len() <= (vh / 20.0).ceil() as usize + 1,
                "{vh} {off} {r:?}"
            );
        }
    }

    #[test]
    fn page_and_span() {
        assert_eq!(page_rows(100.0, 20.0), 5);
        assert_eq!(page_rows(5.0, 20.0), 1);
        assert_eq!(row_span(3, 20.0), (60.0, 80.0));
    }
}
