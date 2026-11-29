//! G12 unit O2: the data view, the one list widget of every Orgs page (spec `docs/design/bevy/g12-orgs.md` section B).
//!
//! A page declares its [`Column`]s (and optionally filter [`Facet`]s, bulk and row [`Action`]s, an [`EmptyState`]), keeps one
//! [`ViewState`] per list, and calls [`DataView::show`] every frame with its rows (anything that implements [`TableRow`]: the list
//! model's `datalist::Row` plus a cell per column), the [`Source`] they came from and the [`LoadState`]. The widget draws, top to
//! bottom:
//!
//! 1. the toolbar: search (debounced 150 ms, `/` focuses it, Esc clears it, the field's own clear button), a "Filter" button that opens
//!    a popover of facet checkboxes, a "Sort" menu, a removable chip per active filter, the result label ("Showing 51 to 100 of 1,284",
//!    `Source::label`) or, while rows are selected, the selection bar ("3 selected", the page's bulk actions, "Select all 1,284
//!    matching", Clear), the density menu and the refresh button (a spinner while loading);
//! 2. the sticky header (click sorts: ascending, descending, off; shift-click adds a key) with a direction glyph;
//! 3. the body: only the rows inside the viewport are laid out (`virtual_list::visible_range`), with hover, selection (the list's own
//!    row look, `virtual_list::paint_row_state`), the keyboard focus ring, a leading checkbox column, cells by kind (`table`), and a
//!    trailing "..." row actions button plus a right-click context menu; under 640 px the rows are two-line cards;
//! 4. the pager: first, previous, page buttons with an ellipsis, next, last, rows per page (25, 50, 100, 200) and a jump field; in
//!    [`Paging::Infinite`] there is no pager and the widget asks for the next hub page through `Output::need_more`.
//!
//! States: loading (skeleton rows with a calm shimmer, still under reduced motion), error (message, Retry, a details line), empty (the
//! page's `EmptyState`) and "no matches" (with "Clear filters").
//!
//! Live updates: selection, focus and scroll are by key (`datalist::reconcile`), and the scroll offset is anchored to the first row
//! on screen, so rows inserted above never move what the person is looking at.
//!
//! The widget reads only tokens and the kit's theme helpers (control height, radii, the type scale); it reads no skin flag (a test
//! greps this file and `table.rs`). The kit widgets it hosts (button, field, toggle, popover, menu, the list's row look) are the
//! ones that know the skin.

use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use crate::button::{Button, Kind, Motion};
use crate::egui::{
    self, Color32, Event, Id, Key, Modifiers, Pos2, Rect, Sense, Ui, Vec2, accesskit,
};
use crate::menu::{Item, Menu, Outcome};
use crate::popover::{Align as PopAlign, Popover};
use crate::scroll::{SCROLLBAR_W, ScrollState, wheel_and_bar};
use crate::table::{
    self, ACTION_COL_W, Align, CELL_PAD, CHECK_COL_W, CHECK_MARK, Cell, CellKind, CellStyle,
    Column, Density, Glyph, Solved, TableRow,
};
use crate::virtual_list::{RowCtx, visible_range};
use bevy_ui_core::datalist::{
    self, ColId, Dir, FacetId, FilterOp, ListState, Nav, PageSlice, Selection, Source, View,
};
use bevy_ui_core::tokens::{Rgb, SPACING, Tokens, type_scale};

pub use bevy_ui_core::datalist::PAGE_SIZES;

/// How long the search waits after the last key before it filters.
pub const DEBOUNCE_SECS: f64 = 0.15;
/// Skeleton rows while the first answer is out (spec B6).
pub const SKELETON_ROWS: usize = 8;
/// The most page buttons the pager draws (with the first, the last and the ellipses).
pub const PAGE_SLOTS: usize = 7;

/// The id of a bulk or row action: the page owns the strings.
pub type ActionId = &'static str;

/// A bulk action (the selection bar) or a row action (the "..." menu and the context menu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Action {
    pub id: ActionId,
    pub label: &'static str,
    pub danger: bool,
}

impl Action {
    pub const fn new(id: ActionId, label: &'static str) -> Self {
        Action {
            id,
            label,
            danger: false,
        }
    }
    pub const fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

/// A filter the Filter popover offers: the facet (`Row::facet`) and its values with their labels.
#[derive(Clone, Debug, PartialEq)]
pub struct Facet {
    pub id: FacetId,
    pub title: &'static str,
    /// (value as `Row::facet` returns it, label shown).
    pub options: Vec<(String, String)>,
}

/// Where the rows are.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum LoadState {
    #[default]
    Ready,
    /// The first answer is out: skeleton rows (when there are rows already, they stay and the refresh button spins).
    Loading,
    /// A refresh while rows are shown.
    Refreshing,
    Error {
        message: String,
        details: String,
    },
}

/// What the body says when the list has no rows at all (not a filter that excludes them all).
#[derive(Clone, Copy, Debug)]
pub struct EmptyState<'a> {
    pub title: &'a str,
    pub body: &'a str,
    /// The primary action's label; a press comes back as `Output::empty_action`.
    pub action: Option<&'a str>,
}

impl Default for EmptyState<'_> {
    fn default() -> Self {
        EmptyState {
            title: "Nothing here yet",
            body: "Rows appear here as soon as there are any.",
            action: None,
        }
    }
}

/// Pages (the default, spec B4) or one long list that loads the next hub page as the person nears its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Paging {
    #[default]
    Pages,
    Infinite,
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Open {
    #[default]
    None,
    Filter,
    Sort,
    Density,
    Rows,
    Legend,
    /// The row menu of `key`: anchored to its "..." button, or at the pointer (a right click).
    Row {
        key: String,
        anchor: Rect,
    },
}

/// What the page keeps for one list between frames.
#[derive(Clone, Debug, Default)]
pub struct ViewState {
    /// Search, filters, sort, page, selection, focus, anchors (`datalist`).
    pub list: ListState,
    pub density: Density,
    pub scroll: ScrollState,
    /// What the search field holds; it reaches `list.query` 150 ms after the last change.
    pub search_buffer: String,
    /// Multi-select mode: the checkbox column is always shown (otherwise it shows on hover and while anything is selected).
    pub multi: bool,
    pub paging: Paging,
    edited_at: Option<f64>,
    data_key: Option<u64>,
    known: HashSet<String>,
    view_key: Option<u64>,
    view: View,
    open: Open,
    jump: String,
    /// The offset inside the first row on screen (`list.scroll_anchor`), kept across a refresh.
    anchor_delta: f32,
    last_page: usize,
    search_id: Option<Id>,
    want_search_focus: bool,
    /// The keyboard moved the focus row: draw its ring.
    keyboard: bool,
}

impl ViewState {
    pub fn new() -> Self {
        Self::default()
    }
    /// The view the last frame drew (positions, keys, highlights): for a page that acts on what is shown.
    pub fn view(&self) -> &View {
        &self.view
    }
    /// The keys of the selected rows in view order.
    pub fn selected_keys(&self) -> Vec<String> {
        self.list.selection.keys_in(&self.view)
    }
}

/// What the widget drew, for the layout dump and the tests.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// "rows", "loading", "error", "empty" or "no-matches".
    pub state: &'static str,
    /// Rows built this frame (bounded by the viewport, not the list).
    pub rows_laid_out: usize,
    /// The rows wholly inside the viewport: key and rect.
    pub rows: Vec<(String, Rect)>,
    /// The text of the first cell of each of those rows (where the contrast rule reads).
    pub text_zones: Vec<Rect>,
    pub table: Rect,
    pub toolbar: Rect,
    pub header: Option<Rect>,
    pub viewport: Rect,
    pub pager: Option<Rect>,
    pub label: String,
    pub selection_label: Option<String>,
    pub page: usize,
    pub pages: usize,
    pub total: usize,
    pub matching: usize,
    pub selected: usize,
    pub query: String,
    pub sort: Vec<(String, &'static str)>,
    pub columns: Vec<&'static str>,
    pub cards: bool,
    pub row_h: f32,
    pub highlights: usize,
    pub cut_cells: usize,
    /// Something was drawn wider than the table (only when even the title column does not fit).
    pub overflow: bool,
    pub first_key: Option<String>,
    pub focus_key: Option<String>,
    /// The skeleton's shimmer phase (0 to 1), `None` when it stands still (reduced motion, a capture).
    pub shimmer: Option<f32>,
    /// The words of an empty, error or no-matches state as drawn.
    pub texts: Vec<String>,
    /// The list holds something Escape would clear (a search, a selection, a popup): the page leaves its own Escape alone.
    pub holds_escape: bool,
    /// The popup open over the list: "filter", "sort", "density", "rows", "legend" or "row".
    pub popup: Option<&'static str>,
    /// The controls drawn, by accessible name ("Sort by Cost", "Next page", "Row job-7f3a"): where a script or a test clicks.
    pub controls: Vec<(String, Rect)>,
}

impl Default for Frame {
    fn default() -> Self {
        Frame {
            state: "rows",
            rows_laid_out: 0,
            rows: Vec::new(),
            text_zones: Vec::new(),
            table: Rect::NOTHING,
            toolbar: Rect::NOTHING,
            header: None,
            viewport: Rect::NOTHING,
            pager: None,
            label: String::new(),
            selection_label: None,
            page: 0,
            pages: 1,
            total: 0,
            matching: 0,
            selected: 0,
            query: String::new(),
            sort: Vec::new(),
            columns: Vec::new(),
            cards: false,
            row_h: 0.0,
            highlights: 0,
            cut_cells: 0,
            overflow: false,
            first_key: None,
            focus_key: None,
            shimmer: None,
            texts: Vec::new(),
            holds_escape: false,
            popup: None,
            controls: Vec::new(),
        }
    }
}

/// What the person did this frame. The page acts on it.
#[derive(Clone, Debug, Default)]
pub struct Output {
    /// Enter or a double click on a row: open its detail.
    pub opened: Option<String>,
    pub selection_changed: bool,
    /// Ask the hub for the next page (`datalist::needs_more`, or the end of an infinite list is near).
    pub need_more: bool,
    /// A copyable id was clicked and is on the clipboard: the page shows its "Copied" toast (`toast::Spec::info("Copied")`).
    pub copy: Option<String>,
    pub refresh: bool,
    /// Retry in the error state.
    pub retry: bool,
    pub bulk: Option<ActionId>,
    /// A row action: (action, row key).
    pub row_action: Option<(ActionId, String)>,
    /// The empty state's action.
    pub empty_action: bool,
    /// The query reached the list (after the debounce) or the filters changed.
    pub query_changed: bool,
    pub sort_changed: bool,
    pub page_changed: bool,
    /// From the last reconcile: rows not seen before, and selected rows that left.
    pub new_rows: usize,
    pub vanished: usize,
    pub frame: Frame,
}

/// The keyboard map (spec B5), as the `?` legend shows it.
pub const KEYS: &[(&str, &str)] = &[
    ("j or Down", "Next row"),
    ("k or Up", "Previous row"),
    ("Shift+j, Shift+k", "Extend the selection"),
    ("Enter", "Open"),
    ("Space", "Select or clear the row"),
    ("x", "Select and move on"),
    ("/", "Search"),
    ("f", "Filters"),
    ("s", "Sort"),
    ("Home, End", "First, last row"),
    ("PageUp, PageDown", "Previous, next page"),
    ("[ and ]", "Previous, next page"),
    ("a", "Select the page"),
    ("Esc", "Clear the search, then the selection"),
];

/// The data view of one list: build it every frame and `show` it.
pub struct DataView<'a> {
    salt: &'a str,
    name: &'a str,
    columns: &'a [Column],
    facets: &'a [Facet],
    bulk: &'a [Action],
    row_actions: &'a [Action],
    empty: EmptyState<'a>,
    placeholder: &'a str,
    revision: Option<u64>,
    now_ms: Option<i64>,
    striped: bool,
    motion: Motion,
    keyboard: bool,
}

impl<'a> DataView<'a> {
    /// `name` is the table's accessible name ("Jobs") and its id salt.
    pub fn new(name: &'a str, columns: &'a [Column]) -> Self {
        DataView {
            salt: name,
            name,
            columns,
            facets: &[],
            bulk: &[],
            row_actions: &[],
            empty: EmptyState::default(),
            placeholder: "Search",
            revision: None,
            now_ms: None,
            striped: false,
            motion: Motion::default(),
            keyboard: true,
        }
    }
    pub fn id_salt(mut self, salt: &'a str) -> Self {
        self.salt = salt;
        self
    }
    pub fn facets(mut self, f: &'a [Facet]) -> Self {
        self.facets = f;
        self
    }
    pub fn bulk_actions(mut self, a: &'a [Action]) -> Self {
        self.bulk = a;
        self
    }
    pub fn row_actions(mut self, a: &'a [Action]) -> Self {
        self.row_actions = a;
        self
    }
    pub fn empty(mut self, e: EmptyState<'a>) -> Self {
        self.empty = e;
        self
    }
    pub fn placeholder(mut self, p: &'a str) -> Self {
        self.placeholder = p;
        self
    }
    /// A number the page changes whenever its rows change. With it the widget searches, filters and sorts only when the rows or the
    /// list state changed (needed for large lists); without it, it does so every frame and finds changes by the keys.
    pub fn revision(mut self, rev: u64) -> Self {
        self.revision = Some(rev);
        self
    }
    /// The clock relative times are read against (milliseconds since the epoch); the system clock when not given.
    pub fn now_ms(mut self, ms: i64) -> Self {
        self.now_ms = Some(ms);
        self
    }
    /// Alternate row fills (off by default).
    pub fn striped(mut self, on: bool) -> Self {
        self.striped = on;
        self
    }
    pub fn motion(mut self, m: Motion) -> Self {
        self.motion = m;
        self
    }
    /// Whether the widget reads the keyboard map while it has focus or nothing has (on by default).
    pub fn keyboard(mut self, on: bool) -> Self {
        self.keyboard = on;
        self
    }

    /// Draw the list into the rest of `ui` and say what the person did.
    pub fn show<T: TableRow>(
        self,
        ui: &mut Ui,
        t: &Tokens,
        st: &mut ViewState,
        items: &[T],
        source: &Source,
        load: &LoadState,
    ) -> Output {
        let ctx = ui.ctx().clone();
        let avail = ui.available_rect_before_wrap();
        let h = if avail.height().is_finite() {
            avail.height()
        } else {
            600.0
        };
        let full = Rect::from_min_size(avail.min, Vec2::new(avail.width(), h.max(0.0)));
        ui.allocate_rect(full, Sense::hover());
        let base = Id::new(("bevy_ui_kit::data_view", self.salt));
        let now = ctx.input(|i| i.time);
        let reduced = self.motion.reduced_motion || crate::motion::is_off(&ctx);
        let now_ms = self.now_ms.unwrap_or_else(system_ms);
        let mut out = Output::default();

        // ---- the search reaches the list 150 ms after the last change (at once when it was cleared)
        if st.search_buffer != st.list.query {
            // A capture commits at once: the picture and the dump must not depend on the pace of the frames.
            let due = match st.edited_at {
                None => true,
                Some(at) => {
                    st.search_buffer.trim().is_empty()
                        || now - at >= DEBOUNCE_SECS
                        || crate::motion::is_capture(&ctx)
                }
            };
            if due {
                let q = st.search_buffer.clone();
                st.list.set_query(&q);
                st.edited_at = None;
                out.query_changed = true;
            } else {
                let wait = (DEBOUNCE_SECS - (now - st.edited_at.unwrap_or(now))).max(0.0);
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait + 0.005));
            }
        }

        // ---- the rows changed: keep selection, focus and scroll by key
        let data_key = self.revision.unwrap_or_else(|| fingerprint(items));
        let mut restore_anchor: Option<(String, f32)> = None;
        if st.data_key != Some(data_key) {
            let first = st.data_key.is_none();
            let anchor = st.list.scroll_anchor.clone();
            let known = std::mem::take(&mut st.known);
            let r = datalist::reconcile(&mut st.list, items, (!first).then_some(&known));
            out.new_rows = r.new_rows;
            out.vanished = r.vanished;
            st.known = items.iter().map(|i| i.key()).collect();
            st.data_key = Some(data_key);
            if !first && !r.scroll_anchor_lost {
                restore_anchor = anchor.map(|a| (a, st.anchor_delta));
            }
        }
        // ---- search, filter and sort, only when something they read changed
        let vkey = view_key(data_key, &st.list);
        if st.view_key != Some(vkey) {
            st.view = datalist::apply(items, &st.list);
            st.view_key = Some(vkey);
        }
        let view = std::mem::take(&mut st.view);
        let infinite = st.paging == Paging::Infinite;
        let mut slice = slice_of(&view, &st.list, infinite);
        if !infinite {
            st.list.page = slice.page;
        }

        let narrow = full.width() < table::NARROW_W;
        let pad = if narrow { SPACING[2] } else { SPACING[3] };
        let inner = full.shrink(pad);
        let row_h = table::row_height(&ctx, st.density);
        let cards = narrow;
        let rh = if cards {
            table::card_height(&ctx, st.density)
        } else {
            row_h
        };
        let body_id = base.with("body");

        // ---- the keyboard, before anything draws so the frame shows its result
        let focused = ctx.memory(|m| m.focused());
        let search_has = st.search_id.is_some_and(|id| focused == Some(id));
        if search_has && ctx.input(|i| i.key_pressed(Key::Escape)) {
            // Esc in the search clears it at once and gives the keyboard back to the list.
            st.search_buffer.clear();
            st.list.set_query("");
            st.edited_at = None;
            out.query_changed = true;
            ctx.memory_mut(|m| m.request_focus(body_id));
        }
        let mine = self.keyboard
            && st.open == Open::None
            && (focused.is_none() || focused == Some(body_id));
        if mine {
            let page_rows = crate::virtual_list::page_rows(st.scroll.model.viewport, rh);
            let esc = !st.list.query.is_empty()
                || !st.search_buffer.is_empty()
                || !st.list.selection.is_empty(&view);
            let acts = read_keys(&ctx, esc);
            for a in acts {
                self.key_act(a, st, &view, &mut slice, infinite, page_rows, &mut out);
            }
            if st.keyboard
                && let Some(f) = st.list.focus.clone()
                && let Some(pos) = view.position_of(&f)
                && pos >= slice.range.start
                && pos < slice.range.end
            {
                let i = (pos - slice.range.start) as f32;
                st.scroll.reveal(i * rh, (i + 1.0) * rh);
            }
        }
        if !infinite && st.list.page != st.last_page {
            out.page_changed = true;
            // A new page starts at its top unless the keyboard is following the focus there.
            if !st.keyboard {
                st.scroll.model.offset = 0.0;
                st.scroll.velocity = 0.0;
            }
            st.last_page = st.list.page;
        }

        let mut pass = Pass {
            ctx: ctx.clone(),
            t,
            base,
            now,
            reduced,
            motion: self.motion,
            touch: narrow,
            out,
            frame: Frame::default(),
            anchors: Vec::new(),
        };

        // ---- toolbar
        let toolbar_h = self.toolbar(
            ui,
            &mut pass,
            st,
            &view,
            &slice,
            source,
            items.len(),
            load,
            inner,
            narrow,
        );
        let gap = SPACING[1];
        let mut top = inner.top() + toolbar_h + gap;
        // A banner when a refresh failed while rows are shown (the rows stay: spec B6, stale data stays visible).
        let has_rows = !items.is_empty();
        if let LoadState::Error { message, .. } = load
            && has_rows
        {
            let ch = control_slot(&ctx, narrow);
            let band =
                Rect::from_min_size(Pos2::new(inner.left(), top), Vec2::new(inner.width(), ch));
            self.error_banner(ui, &mut pass, band, message);
            top += ch + gap;
        }

        // ---- which state the body is in
        let state = if matches!(load, LoadState::Error { .. }) && !has_rows {
            "error"
        } else if matches!(load, LoadState::Loading) && !has_rows {
            "loading"
        } else if !has_rows {
            "empty"
        } else if view.matching() == 0 {
            "no-matches"
        } else {
            "rows"
        };
        pass.frame.state = state;
        let show_pager = state == "rows" && !infinite;
        let pager_h = if show_pager {
            control_slot(&ctx, narrow)
        } else {
            0.0
        };
        let table_rect = Rect::from_min_max(
            Pos2::new(inner.left(), top),
            Pos2::new(
                inner.right(),
                (inner.bottom() - if show_pager { pager_h + gap } else { 0.0 }).max(top),
            ),
        );
        pass.frame.table = table_rect;
        // The table's surface: the card fill with the hairline, at the skin's card radius.
        let radius = t.r_card.min(SPACING[2]);
        ui.painter().rect_filled(table_rect, radius, rgb(t.card));
        ui.painter().rect_stroke(
            table_rect,
            radius,
            egui::Stroke::new(1.0, rgb(t.line)),
            egui::StrokeKind::Inside,
        );

        // A card has no checkbox column until something is selected (a touch selects by tapping the card).
        let lead = lead_width(cards, !st.list.selection.is_empty(&view), st.multi);
        let trail = if self.row_actions.is_empty() {
            0.0
        } else {
            ACTION_COL_W
        };
        let data_w = (table_rect.width() - lead - trail - SCROLLBAR_W).max(0.0);
        let mut solved = table::solve_columns(self.columns, data_w);
        solved.cards = cards;
        pass.frame.cards = cards;
        pass.frame.columns = if cards {
            let c = table::card_layout(self.columns);
            std::iter::once(c.title)
                .chain(c.status)
                .chain(c.subtitle.iter().copied())
                .map(|i| self.columns[i].id)
                .collect()
        } else {
            solved.shown_ids()
        };
        pass.frame.overflow = solved.squeezed && !cards;
        pass.frame.row_h = rh;

        match state {
            "rows" => {
                self.body(
                    ui,
                    &mut pass,
                    st,
                    &view,
                    &slice,
                    items,
                    table_rect,
                    &solved,
                    rh,
                    now_ms,
                    restore_anchor,
                    body_id,
                );
            }
            "loading" => self.skeleton(ui, &mut pass, table_rect, &solved, row_h, cards),
            "error" => {
                let (message, details) = match load {
                    LoadState::Error { message, details } => (message.as_str(), details.as_str()),
                    _ => ("", ""),
                };
                if self.centred(
                    ui,
                    &mut pass,
                    table_rect,
                    message,
                    details,
                    Some("Retry"),
                    "error",
                ) {
                    pass.out.retry = true;
                }
            }
            "empty" => {
                let e = self.empty;
                if self.centred(
                    ui, &mut pass, table_rect, e.title, e.body, e.action, "empty",
                ) {
                    pass.out.empty_action = true;
                }
            }
            _ => {
                let q = st.list.query.trim().to_string();
                let title = if q.is_empty() {
                    "No rows match the filters".to_string()
                } else {
                    format!("No rows match \u{201c}{q}\u{201d}")
                };
                if self.centred(
                    ui,
                    &mut pass,
                    table_rect,
                    &title,
                    "Change the search or clear the filters to see rows again.",
                    Some("Clear filters"),
                    "no-matches",
                ) {
                    clear_all(st);
                    pass.out.query_changed = true;
                }
            }
        }

        // ---- pager
        if show_pager {
            let r = Rect::from_min_size(
                Pos2::new(inner.left(), table_rect.bottom() + gap),
                Vec2::new(inner.width(), pager_h),
            );
            pass.frame.pager = Some(r);
            self.pager(ui, &mut pass, st, &slice, r, narrow);
        }

        // ---- popups, drawn last so they are on top
        self.popups(&mut pass, st, &view);
        pass.frame.popup = match st.open {
            Open::None => None,
            Open::Filter => Some("filter"),
            Open::Sort => Some("sort"),
            Open::Density => Some("density"),
            Open::Rows => Some("rows"),
            Open::Legend => Some("legend"),
            Open::Row { .. } => Some("row"),
        };

        // ---- what the page needs to know
        pass.out.need_more = if infinite {
            source.has_more()
                && st.scroll.model.offset + 2.0 * st.scroll.model.viewport
                    >= st.scroll.model.content
        } else {
            datalist::needs_more(&st.list, source, items.len(), &view)
        };
        let slice = slice_of(&view, &st.list, infinite);
        let f = &mut pass.frame;
        f.page = slice.page;
        f.pages = slice.pages;
        f.total = view.total;
        f.matching = view.matching();
        f.selected = st.list.selected_count(&view);
        f.query = st.list.query.clone();
        f.sort = st
            .list
            .sort
            .iter()
            .map(|(c, d)| {
                (
                    (*c).to_string(),
                    match d {
                        Dir::Asc => "asc",
                        Dir::Desc => "desc",
                    },
                )
            })
            .collect();
        f.first_key = view.keys.get(slice.range.start).cloned();
        f.focus_key = st.list.focus.clone();
        if f.label.is_empty() && f.state == "rows" {
            f.label = source.label(&slice, items.len());
        }
        pass.frame.holds_escape = st.open != Open::None
            || !st.list.query.is_empty()
            || !st.search_buffer.is_empty()
            || !st.list.selection.is_empty(&view)
            || st
                .search_id
                .is_some_and(|id| ctx.memory(|m| m.focused()) == Some(id));
        pass.frame.controls = take_controls(&ctx);
        let out_frame = pass.frame;
        let mut out = pass.out;
        record_frame(&ctx, &out_frame);
        out.frame = out_frame;
        st.view = view;
        out
    }

    // ------------------------------------------------------------------------------------------------------------- keys

    #[allow(clippy::too_many_arguments)] // one key's effect on the state, the view, the slice and the output
    fn key_act(
        &self,
        a: KeyAct,
        st: &mut ViewState,
        view: &View,
        slice: &mut PageSlice,
        infinite: bool,
        page_rows: usize,
        out: &mut Output,
    ) {
        let before_page = st.list.page;
        match a {
            KeyAct::Nav(n) | KeyAct::Extend(n) => {
                let extend = matches!(a, KeyAct::Extend(_));
                if infinite {
                    nav_infinite(&mut st.list, view, n, page_rows, extend);
                } else if extend {
                    st.list.navigate_extend(view, n);
                    out.selection_changed = true;
                } else {
                    st.list.navigate(view, n);
                }
                if extend {
                    out.selection_changed = true;
                }
                st.keyboard = true;
            }
            KeyAct::Page(next) => {
                if !infinite {
                    if next && slice.has_next() {
                        st.list.page += 1;
                    } else if !next && slice.has_prev() {
                        st.list.page -= 1;
                    }
                    st.keyboard = false;
                }
            }
            KeyAct::Open => {
                if let Some(f) = st
                    .list
                    .focus
                    .clone()
                    .filter(|f| view.position_of(f).is_some())
                {
                    out.opened = Some(f);
                }
            }
            KeyAct::Toggle | KeyAct::ToggleNext => {
                if st.list.focus.is_none() {
                    st.list.navigate(view, Nav::Next);
                }
                if let Some(f) = st.list.focus.clone() {
                    st.list.toggle(&f);
                    out.selection_changed = true;
                    if a == KeyAct::ToggleNext {
                        if infinite {
                            nav_infinite(&mut st.list, view, Nav::Next, page_rows, false);
                        } else {
                            st.list.navigate(view, Nav::Next);
                        }
                    }
                }
                st.keyboard = true;
            }
            KeyAct::SelectPage => {
                st.list.select_page(view);
                out.selection_changed = true;
            }
            KeyAct::Search => st.want_search_focus = true,
            KeyAct::Filter => {
                if !self.facets.is_empty() {
                    st.open = Open::Filter;
                }
            }
            KeyAct::Sort => {
                if self.columns.iter().any(|c| c.sortable) {
                    st.open = Open::Sort;
                }
            }
            KeyAct::Legend => st.open = Open::Legend,
            KeyAct::Escape => {
                if !st.list.query.is_empty() || !st.search_buffer.is_empty() {
                    st.search_buffer.clear();
                    st.list.set_query("");
                    st.edited_at = None;
                    out.query_changed = true;
                } else if !st.list.selection.is_empty(view) {
                    st.list.clear_selection();
                    out.selection_changed = true;
                }
            }
        }
        if !infinite {
            *slice = datalist::paginate(view, st.list.page, st.list.page_size);
            st.list.page = slice.page;
            if st.list.page != before_page {
                out.page_changed = true;
            }
        }
    }

    // ------------------------------------------------------------------------------------------------------------- toolbar

    #[allow(clippy::too_many_arguments)] // the toolbar reads the state, the view, the page and the source
    fn toolbar(
        &self,
        ui: &mut Ui,
        pass: &mut Pass,
        st: &mut ViewState,
        view: &View,
        slice: &PageSlice,
        source: &Source,
        loaded: usize,
        load: &LoadState,
        inner: Rect,
        narrow: bool,
    ) -> f32 {
        let ctx = pass.ctx.clone();
        let t = pass.t;
        let ch = control_slot(&ctx, pass.touch);
        let gap = SPACING[1];
        let p = ui.painter().clone();
        let w = inner.width();
        let selected = st.list.selected_count(view);

        // The pieces and their widths.
        let filter_label = match st.list.filters.len() {
            0 => "Filter".to_string(),
            n => format!("Filter ({n})"),
        };
        let has_filter = !self.facets.is_empty();
        let has_sort = self.columns.iter().any(|c| c.sortable);
        let sort_label = match st.list.sort.first() {
            Some((c, d)) => {
                let title = self
                    .columns
                    .iter()
                    .find(|x| x.id == *c)
                    .map_or(*c, |x| x.title);
                format!(
                    "Sort: {title} {}",
                    match d {
                        Dir::Asc => "ascending",
                        Dir::Desc => "descending",
                    }
                )
            }
            None => "Sort".to_string(),
        };
        let icon_w = ch;
        let filter_w = if !has_filter {
            0.0
        } else if narrow {
            icon_w
        } else {
            button_w(&p, &filter_label)
        };
        let sort_w = if !has_sort {
            0.0
        } else if narrow {
            icon_w
        } else {
            button_w(&p, &sort_label)
        };
        let right_w = 2.0 * icon_w + gap;
        let lead_w = filter_w
            + sort_w
            + if has_filter { gap } else { 0.0 }
            + if has_sort { gap } else { 0.0 };
        // A phone-sized window has the search field alone on the first row and the buttons on a second (spec B1.2).
        let search_w = if narrow {
            w
        } else {
            (w - lead_w - right_w - gap).clamp(160.0, 320.0)
        };

        // Line 1 (narrow: the search alone, then the buttons on `y1`'s second row).
        let y0 = inner.top();
        let y1 = if narrow { y0 + ch + gap } else { y0 };
        let mut x = inner.left();
        let search_rect = Rect::from_min_size(Pos2::new(x, y0), Vec2::new(search_w, ch));
        self.search_field(ui, pass, st, search_rect);
        x = if narrow {
            inner.left()
        } else {
            x + search_w + gap
        };
        let mut filter_rect = Rect::NOTHING;
        if has_filter {
            filter_rect = Rect::from_min_size(Pos2::new(x, y1), Vec2::new(filter_w, ch));
            let r = if narrow {
                icon_button(
                    ui,
                    pass,
                    filter_rect,
                    pass.base.with("filter-btn"),
                    Glyph::Filter,
                    "Filter",
                    false,
                )
            } else {
                text_button(
                    ui,
                    pass,
                    filter_rect,
                    Kind::Secondary,
                    &filter_label,
                    "Filter",
                    "filter-btn",
                )
            };
            if r.clicked() {
                st.open = if st.open == Open::Filter {
                    Open::None
                } else {
                    Open::Filter
                };
            }
            x += filter_w + gap;
        }
        let mut sort_rect = Rect::NOTHING;
        if has_sort {
            sort_rect = Rect::from_min_size(Pos2::new(x, y1), Vec2::new(sort_w, ch));
            let r = if narrow {
                icon_button(
                    ui,
                    pass,
                    sort_rect,
                    pass.base.with("sort-btn"),
                    Glyph::Sort,
                    "Sort",
                    false,
                )
            } else {
                text_button(
                    ui,
                    pass,
                    sort_rect,
                    Kind::Secondary,
                    &sort_label,
                    "Sort",
                    "sort-btn",
                )
            };
            if r.clicked() {
                st.open = if st.open == Open::Sort {
                    Open::None
                } else {
                    Open::Sort
                };
            }
            x += sort_w + gap;
        }
        let refresh_rect =
            Rect::from_min_size(Pos2::new(inner.right() - icon_w, y1), Vec2::splat(icon_w));
        let density_rect = Rect::from_min_size(
            Pos2::new(refresh_rect.left() - gap - icon_w, y1),
            Vec2::splat(icon_w),
        );
        let density_name = format!("Density: {}", st.density.label());
        if icon_button(
            ui,
            pass,
            density_rect,
            pass.base.with("density-btn"),
            Glyph::Density,
            &density_name,
            false,
        )
        .clicked()
        {
            st.open = if st.open == Open::Density {
                Open::None
            } else {
                Open::Density
            };
        }
        let busy = matches!(load, LoadState::Loading | LoadState::Refreshing);
        if icon_button(
            ui,
            pass,
            refresh_rect,
            pass.base.with("refresh-btn"),
            Glyph::Refresh,
            "Refresh",
            busy,
        )
        .clicked()
        {
            pass.out.refresh = true;
        }
        pass.anchors.push(("filter", filter_rect));
        pass.anchors.push(("sort", sort_rect));
        pass.anchors.push(("density", density_rect));
        let line1_free = Rect::from_min_max(
            Pos2::new(x, y1),
            Pos2::new(density_rect.left() - gap, y1 + ch),
        );

        // The tail: chips, then the label or the selection bar.
        let chips: Vec<(usize, String)> = st
            .list
            .filters
            .iter()
            .enumerate()
            .map(|(i, (facet, _, vals))| {
                let f = self.facets.iter().find(|f| f.id == *facet);
                let title = f.map_or(*facet, |f| f.title);
                let names: Vec<String> = vals
                    .iter()
                    .map(|v| {
                        f.and_then(|f| f.options.iter().find(|o| o.0 == *v).map(|o| o.1.clone()))
                            .unwrap_or_else(|| v.clone())
                    })
                    .collect();
                (i, format!("{title}: {}", names.join(", ")))
            })
            .collect();
        let chip_ws: Vec<f32> = chips.iter().map(|(_, s)| chip_w(&p, s, ch)).collect();
        // No rows at all (empty, loading, error) say nothing here; a search or filter that matched nothing says so.
        let label = if view.matching() > 0 {
            source.label(slice, loaded)
        } else if view.total > 0 {
            format!("0 of {} match", datalist::thousands(view.total))
        } else {
            String::new()
        };
        let sel_items = self.selection_items(&p, st, view, slice, selected);
        let tail_w: f32 = chip_ws.iter().map(|w| w + gap).sum::<f32>()
            + sel_items.iter().map(|(_, w)| w + gap).sum::<f32>();
        let label_w = if selected > 0 {
            0.0
        } else {
            text_w(
                &p,
                &label,
                &crate::theme::font_px(&ctx, type_scale::CAPTION),
            )
        };
        let fits_line1 = !narrow && tail_w + label_w <= line1_free.width();
        let (mut cx, mut cy, line_left, line_right) = if fits_line1 {
            (line1_free.left(), y1, line1_free.left(), line1_free.right())
        } else {
            (inner.left(), y1 + ch + gap, inner.left(), inner.right())
        };
        let mut bottom = y1 + ch;
        let mut removed: Option<usize> = None;
        for ((i, text), cw) in chips.iter().zip(&chip_ws) {
            if cx + cw > line_right && cx > line_left {
                cx = line_left;
                cy += ch + gap;
            }
            let r = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(*cw, ch));
            if self.chip(ui, pass, r, text, *i) {
                removed = Some(*i);
            }
            bottom = bottom.max(r.bottom());
            cx += cw + gap;
        }
        if let Some(i) = removed {
            let facet = st.list.filters[i].0;
            st.list.set_filter(facet, FilterOp::AnyOf, Vec::new());
            pass.out.query_changed = true;
        }
        if selected > 0 {
            // The selection bar replaces the label.
            let total: f32 = sel_items.iter().map(|(_, w)| w + gap).sum::<f32>() - gap;
            if cx + total > line_right && cx > line_left {
                cx = line_left;
                cy += ch + gap;
            }
            let mut sx = if fits_line1 {
                (line_right - total).max(cx)
            } else {
                cx
            };
            for (item, iw) in &sel_items {
                if sx + iw > line_right && sx > line_left {
                    sx = line_left;
                    cy += ch + gap;
                }
                let r = Rect::from_min_size(Pos2::new(sx, cy), Vec2::new(*iw, ch));
                self.selection_item(ui, pass, st, view, item, r);
                bottom = bottom.max(r.bottom());
                sx += iw + gap;
            }
            pass.frame.selection_label = Some(sel_text(st, view, selected));
        } else if !label.is_empty() {
            let font = crate::theme::font_px(&ctx, type_scale::CAPTION);
            let lw = text_w(&p, &label, &font);
            // Beside the buttons the label sits at the right; on a line of its own it starts at the left, like the chips above it.
            let lx = if fits_line1 {
                (line_right - lw).max(line_left)
            } else if cx > line_left {
                // Chips came first on this line: the label follows them, or takes the next line (never over a chip).
                if cx + lw > line_right { line_left } else { cx }
            } else {
                line_left
            };
            let ly = if !fits_line1 && cx + lw > line_right && cx > line_left {
                cy + ch + gap
            } else {
                cy
            };
            let r = Rect::from_min_size(Pos2::new(lx, ly), Vec2::new(lw, ch));
            let lid = pass.base.with("label");
            ui.painter().text(
                Pos2::new(r.left(), r.center().y),
                egui::Align2::LEFT_CENTER,
                &label,
                font,
                rgb(t.text_dim),
            );
            crate::a11y::publish_at(&ctx, lid, r, false, accesskit::Role::Status, &label, |n| {
                n.set_live(accesskit::Live::Polite);
            });
            if !fits_line1 && (!chips.is_empty() || narrow) {
                bottom = bottom.max(r.bottom());
            }
            pass.frame.label = label;
        }
        pass.anchors.retain(|(_, r)| r.is_positive());
        let used = bottom - inner.top();
        pass.frame.toolbar = Rect::from_min_size(inner.min, Vec2::new(inner.width(), used));
        let _ = (filter_rect, sort_rect);
        used
    }

    fn search_field(&self, ui: &mut Ui, pass: &mut Pass, st: &mut ViewState, rect: Rect) {
        let mut c = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .id_salt(pass.base.with("search-ui"))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let resp = crate::field::TextField::search(&mut st.search_buffer, "Search")
            .size(crate::controls::Size::Regular.button_size())
            .hint(self.placeholder)
            .width(rect.width())
            .id_salt(pass.base.with("search"))
            .show(&mut c, pass.t);
        st.search_id = Some(resp.id);
        if resp.changed() {
            st.edited_at = Some(pass.now);
        }
        if st.want_search_focus {
            resp.request_focus();
            st.want_search_focus = false;
        }
        note(&pass.ctx, "Search", rect);
    }

    /// The width a chip of `text` takes.
    fn chip(&self, ui: &mut Ui, pass: &mut Pass, rect: Rect, text: &str, i: usize) -> bool {
        let ctx = pass.ctx.clone();
        let t = pass.t;
        let p = ui.painter();
        let cm = crate::controls::chip_metrics(&ctx);
        let drawn = Rect::from_center_size(
            rect.center(),
            Vec2::new(rect.width(), cm.height.min(rect.height())),
        );
        // A removable chip is a Compact control: the table's radius rule (a capsule in the macOS looks), padding and label.
        let r = cm.radius.of(drawn.height());
        p.rect_filled(drawn, r, rgb(t.segment));
        let font = crate::theme::font_px(&ctx, type_scale::CAPTION);
        let close = drawn.height();
        let text_rect = Rect::from_min_max(
            Pos2::new(drawn.left() + SPACING[2], drawn.top()),
            Pos2::new(drawn.right() - close, drawn.bottom()),
        );
        table::paint_text(
            p,
            text_rect,
            text,
            &font,
            t.text,
            Align::Start,
            t,
            "",
            false,
        );
        let x_rect = Rect::from_min_size(
            Pos2::new(rect.right() - close, rect.top()),
            Vec2::new(close, rect.height()),
        );
        let name = format!("Remove filter {text}");
        let id = pass.base.with(("chip-x", i));
        let resp = ui.interact(x_rect, id, Sense::click());
        if resp.hovered() {
            p.circle_filled(x_rect.center(), drawn.height() * 0.32, rgb(t.hover));
        }
        table::paint_glyph(
            p,
            x_rect.center(),
            crate::theme::scaled_len(&ctx, 12.0),
            Glyph::Close,
            rgb(if resp.hovered() { t.text } else { t.text_dim }),
        );
        crate::a11y::control(
            &ctx,
            id,
            x_rect,
            accesskit::Role::Button,
            &name,
            true,
            false,
            |_| {},
        );
        note(&ctx, &name, x_rect);
        resp.clicked()
    }

    /// The pieces of the selection bar and their widths.
    fn selection_items(
        &self,
        p: &egui::Painter,
        st: &ViewState,
        view: &View,
        slice: &PageSlice,
        selected: usize,
    ) -> Vec<(SelItem, f32)> {
        if selected == 0 {
            return Vec::new();
        }
        let ctx = p.ctx().clone();
        let mut v = Vec::new();
        let text = sel_text(st, view, selected);
        let font = crate::theme::semibold_px(&ctx, type_scale::BODY);
        v.push((
            SelItem::Count(text.clone()),
            text_w(p, &text, &font) + SPACING[1],
        ));
        for a in self.bulk {
            v.push((SelItem::Bulk(*a), button_w(p, a.label)));
        }
        let page_all = view.keys[slice.range.clone()]
            .iter()
            .all(|k| st.list.selection.is_selected(k));
        let all_matching = matches!(st.list.selection, Selection::AllMatching { .. });
        if page_all && !all_matching && view.matching() > slice.len() {
            let l = format!(
                "Select all {} matching",
                datalist::thousands(view.matching())
            );
            v.push((SelItem::SelectAll(l.clone()), button_w(p, &l)));
        }
        v.push((SelItem::Clear, button_w(p, "Clear")));
        v
    }

    fn selection_item(
        &self,
        ui: &mut Ui,
        pass: &mut Pass,
        st: &mut ViewState,
        view: &View,
        item: &SelItem,
        r: Rect,
    ) {
        let ctx = pass.ctx.clone();
        match item {
            SelItem::Count(text) => {
                let font = crate::theme::semibold_px(&ctx, type_scale::BODY);
                ui.painter().text(
                    Pos2::new(r.left(), r.center().y),
                    egui::Align2::LEFT_CENTER,
                    text,
                    font,
                    rgb(pass.t.text),
                );
                let id = pass.base.with("sel-count");
                crate::a11y::publish_at(&ctx, id, r, false, accesskit::Role::Status, text, |n| {
                    n.set_live(accesskit::Live::Polite);
                });
                note(&ctx, "Selection count", r);
            }
            SelItem::Bulk(a) => {
                let kind = if a.danger {
                    Kind::Danger
                } else {
                    Kind::Secondary
                };
                if text_button(ui, pass, r, kind, a.label, a.label, a.id).clicked() {
                    pass.out.bulk = Some(a.id);
                }
            }
            SelItem::SelectAll(label) => {
                let resp = {
                    let mut c = child_at(ui, r, pass.base.with("sel-all"));
                    Button::new(Kind::Ghost, label)
                        .link()
                        .width(r.width())
                        .id_salt(pass.base.with("sel-all-btn"))
                        .show(&mut c, pass.t, pass.motion)
                };
                note(&ctx, "Select all matching", r);
                if resp.clicked() {
                    st.list.select_all_matching();
                    pass.out.selection_changed = true;
                }
            }
            SelItem::Clear => {
                if text_button(
                    ui,
                    pass,
                    r,
                    Kind::Ghost,
                    "Clear",
                    "Clear selection",
                    "sel-clear",
                )
                .clicked()
                {
                    st.list.clear_selection();
                    pass.out.selection_changed = true;
                }
            }
        }
        let _ = view;
    }

    fn error_banner(&self, ui: &mut Ui, pass: &mut Pass, band: Rect, message: &str) {
        let t = pass.t;
        let ctx = pass.ctx.clone();
        let p = ui.painter();
        let fill = crate::button::lerp(t.card, t.blocked, 0.12);
        p.rect_filled(band, crate::theme::control_radius(&ctx), rgb(fill));
        let ink = table::status_ink(t, bevy_ui_core::status::Status::Failed, fill);
        let retry_w = button_w(p, "Retry");
        let text_rect = Rect::from_min_max(
            Pos2::new(band.left() + SPACING[2], band.top()),
            Pos2::new(band.right() - retry_w - SPACING[2], band.bottom()),
        );
        let font = crate::theme::font_px(&ctx, type_scale::BODY);
        table::paint_text(
            p,
            text_rect,
            message,
            &font,
            ink,
            Align::Start,
            t,
            "",
            false,
        );
        let r = Rect::from_min_size(
            Pos2::new(band.right() - retry_w, band.top()),
            Vec2::new(retry_w, band.height()),
        );
        if text_button(ui, pass, r, Kind::Ghost, "Retry", "Retry", "banner-retry").clicked() {
            pass.out.retry = true;
        }
        pass.frame.texts.push(message.to_string());
    }

    // ------------------------------------------------------------------------------------------------------------- body

    #[allow(clippy::too_many_arguments)] // the body draws from the state, the view, the page, the rows and the geometry
    fn body<T: TableRow>(
        &self,
        ui: &mut Ui,
        pass: &mut Pass,
        st: &mut ViewState,
        view: &View,
        slice: &PageSlice,
        items: &[T],
        table_rect: Rect,
        solved: &Solved,
        rh: f32,
        now_ms: i64,
        restore_anchor: Option<(String, f32)>,
        body_id: Id,
    ) {
        let ctx = pass.ctx.clone();
        let t = pass.t;
        let cards = solved.cards;
        let header_h = if cards {
            0.0
        } else {
            table::row_height(&ctx, Density::Compact).max(crate::button::MIN_TARGET + SPACING[0])
        };
        let header = Rect::from_min_size(table_rect.min, Vec2::new(table_rect.width(), header_h));
        let viewport = Rect::from_min_max(
            Pos2::new(table_rect.left(), table_rect.top() + header_h),
            Pos2::new(table_rect.right(), table_rect.bottom() - 1.0),
        )
        .shrink2(Vec2::new(1.0, 0.0));
        pass.frame.viewport = viewport;
        let count = slice.len();
        let content = count as f32 * rh;

        // The body is one tab stop and holds the keyboard; rows are its active descendant.
        let body_resp = ui.interact(viewport, body_id, Sense::click());
        let body_focus = ctx.memory(|m| m.has_focus(body_id));
        if body_focus {
            ctx.memory_mut(|m| {
                m.set_focus_lock_filter(
                    body_id,
                    egui::EventFilter {
                        vertical_arrows: true,
                        horizontal_arrows: false,
                        tab: false,
                        escape: true,
                    },
                )
            });
        }
        crate::a11y::publish_at(
            &ctx,
            body_id,
            viewport,
            true,
            accesskit::Role::ScrollView,
            &format!("{} rows", self.name),
            |_| {},
        );
        let _ = body_resp;

        st.scroll.model.resize(viewport.height(), content);
        if let Some((key, delta)) = restore_anchor
            && let Some(pos) = view.position_of(&key)
            && pos >= slice.range.start
            && pos < slice.range.end
        {
            st.scroll.model.offset = (pos - slice.range.start) as f32 * rh + delta;
            st.scroll.model.clamp();
        }
        if let Some((top, bottom)) = st.scroll.want_visible.take() {
            st.scroll.model.ensure_visible(top, bottom);
        }
        let mut lui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(viewport)
                .id_salt(pass.base.with("rows-ui")),
        );
        lui.set_clip_rect(viewport.intersect(ui.clip_rect()));
        wheel_and_bar(
            &mut lui,
            viewport,
            body_id.with("scroll"),
            &mut st.scroll,
            pass.reduced,
            rgb(t.border),
        );
        let offset = st.scroll.model.offset;
        let bar = if content > viewport.height() {
            SCROLLBAR_W
        } else {
            0.0
        };
        let range = visible_range(&st.scroll.model, rh, count);
        pass.frame.rows_laid_out = range.len();

        // The modifiers of a press this frame (a scripted press carries them on its event).
        let mods = ctx.input(|i| {
            let mut m = i.modifiers;
            for e in &i.events {
                if let Event::PointerButton { modifiers, .. } = e {
                    m = m | *modifiers;
                }
            }
            m
        });
        let any_selected = !st.list.selection.is_empty(view);
        let lead_w = lead_width(cards, any_selected, st.multi);
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let row_w = viewport.width() - bar;
        let card_l = table::card_layout(self.columns);
        let table_id = pass.base.with("table");
        let mut first_visible: Option<(String, f32)> = None;
        let mut hovered_key: Option<String> = None;

        for i in range.clone() {
            let pos = slice.range.start + i;
            let key = &view.keys[pos];
            let item = &items[view.order[pos]];
            let top = viewport.top() + i as f32 * rh - offset;
            let row = Rect::from_min_size(Pos2::new(viewport.left(), top), Vec2::new(row_w, rh));
            if first_visible.is_none() && row.bottom() > viewport.top() + 0.5 {
                first_visible = Some((key.clone(), offset - i as f32 * rh));
            }
            let row_id = body_id.with(("row", key.as_str()));
            let resp = lui.interact(row, row_id, Sense::click());
            let selected = st.list.selection.is_selected(key);
            // The pointer is over the row, whichever control on it is the hovered widget.
            let hovered = pointer.is_some_and(|p| row.contains(p) && viewport.contains(p));
            if hovered {
                hovered_key = Some(key.clone());
            }
            if self.striped && pos % 2 == 1 && !selected && !hovered {
                lui.painter().rect_filled(
                    row.shrink2(Vec2::new(2.0, 1.0)),
                    0.0,
                    rgb(crate::button::lerp(t.card, t.segment, 0.45)),
                );
            }
            let rc = RowCtx {
                index: i,
                rect: row,
                selected,
                focused: false,
                hovered,
            };
            crate::virtual_list::paint_row_state(&lui, t, &rc, row, row_id);
            let is_focus = st.list.focus.as_deref() == Some(key.as_str());
            if is_focus && (body_focus || st.keyboard) {
                let r = row.shrink2(Vec2::new(2.0, 1.0));
                let corner = crate::list::row_radius(t, r.height()).round() as u8;
                crate::button::paint_ring_on(lui.painter(), r, t, egui::CornerRadius::same(corner));
            }
            // Divider under the row (a hairline at half strength), except under a selected one.
            if !selected && i + 1 < count {
                let y = row.bottom() - 0.5;
                lui.painter().line_segment(
                    [
                        Pos2::new(row.left() + SPACING[2], y),
                        Pos2::new(row.right() - SPACING[2], y),
                    ],
                    egui::Stroke::new(1.0, rgb(crate::button::lerp(t.card, t.line, 0.6))),
                );
            }
            let ground = crate::list::row_marks(t, selected, false, hovered)
                .fill
                .unwrap_or(t.card);
            let style = CellStyle {
                align: Align::Start,
                ground,
                ink: t.text,
                dim: dim_on(t, ground),
                now_ms,
                query: &st.list.query,
                small: false,
            };
            // The checkbox column.
            let check_rect = Rect::from_min_size(row.min, Vec2::new(lead_w, rh));
            let show_check = lead_w > 0.0 && (st.multi || any_selected || hovered || selected);
            let check_resp = lui.interact(check_rect, row_id.with("check"), Sense::click());
            if lead_w > 0.0 && (show_check || check_resp.hovered()) {
                paint_check(
                    &lui,
                    t,
                    check_rect.center(),
                    if selected { Mark::On } else { Mark::Off },
                    check_resp.hovered(),
                );
            }
            let check_name = format!("Select {}", row_title(self.columns, item, now_ms));
            crate::a11y::publish_at(
                &ctx,
                check_resp.id,
                check_rect,
                false,
                accesskit::Role::CheckBox,
                &check_name,
                |n| {
                    n.set_toggled(crate::a11y::toggled(selected));
                    n.add_action(accesskit::Action::Click);
                },
            );
            // Cells.
            let data_left = row.left() + lead_w;
            let mut row_text = String::new();
            let mut zone: Option<Rect> = None;
            if cards {
                let (z, cut, hl, title) =
                    self.card(&lui, pass, item, row, data_left, &card_l, &style, now_ms);
                zone = z;
                row_text = title;
                pass.frame.cut_cells += cut;
                pass.frame.highlights += hl;
            } else {
                for (ci, pl) in solved.cols.iter().enumerate() {
                    let col = &self.columns[pl.index];
                    let cell = item.cell(col.id);
                    let cell_rect = Rect::from_min_size(
                        Pos2::new(data_left + pl.x, row.top()),
                        Vec2::new(pl.w, rh),
                    );
                    let painted = table::paint_cell(
                        lui.painter(),
                        cell_rect,
                        &cell,
                        t,
                        &CellStyle {
                            align: col.align,
                            ..style
                        },
                    );
                    pass.frame.cut_cells += usize::from(painted.cut);
                    pass.frame.highlights += painted.highlights;
                    let text = cell.text(now_ms);
                    if ci == 0 {
                        row_text = text.clone();
                        zone = painted.text_rect;
                    }
                    let cell_id = row_id.with(("cell", col.id));
                    crate::a11y::publish_at(
                        &ctx,
                        cell_id,
                        cell_rect,
                        false,
                        accesskit::Role::Cell,
                        &text,
                        |n| {
                            n.set_column_index(ci);
                            n.set_row_index(pos);
                        },
                    );
                    match (&cell, col.kind) {
                        (Cell::MonoId(id), _) => {
                            if let Some(tr) = painted.text_rect {
                                // The hit target is at least 24 px tall, centred on the id (the text alone is about 14).
                                let grow =
                                    ((crate::button::MIN_TARGET - tr.height()) / 2.0).max(4.0);
                                let r = lui
                                    .interact(
                                        tr.expand2(Vec2::new(2.0, grow)),
                                        cell_id.with("copy"),
                                        Sense::click(),
                                    )
                                    .on_hover_text(format!("Copy {id}"));
                                if r.hovered() {
                                    lui.painter().line_segment(
                                        [
                                            Pos2::new(tr.left(), tr.bottom() + 1.0),
                                            Pos2::new(tr.right(), tr.bottom() + 1.0),
                                        ],
                                        egui::Stroke::new(1.0, rgb(style.dim)),
                                    );
                                }
                                crate::a11y::control(
                                    &ctx,
                                    r.id,
                                    r.rect,
                                    accesskit::Role::Button,
                                    &format!("Copy {id}"),
                                    true,
                                    false,
                                    |_| {},
                                );
                                if r.clicked() {
                                    ctx.copy_text(id.clone());
                                    pass.out.copy = Some(id.clone());
                                }
                            }
                        }
                        (Cell::Time(Some(ms)), _) => {
                            if let Some(tr) = painted.text_rect {
                                let _ = lui
                                    .interact(tr, cell_id.with("tip"), Sense::hover())
                                    .on_hover_text(table::absolute_time(*ms));
                            }
                        }
                        _ => {}
                    }
                }
            }
            if let Some(z) = zone
                && row.top() >= viewport.top() - 0.5
                && row.bottom() <= viewport.bottom() + 0.5
            {
                pass.frame.rows.push((key.clone(), row));
                pass.frame.text_zones.push(z);
            }
            // The row actions button.
            if !self.row_actions.is_empty() {
                let r = Rect::from_min_size(
                    Pos2::new(
                        row.right() - ACTION_COL_W,
                        row.top() + (rh - ACTION_COL_W.min(rh)) / 2.0,
                    ),
                    Vec2::splat(ACTION_COL_W.min(rh)),
                );
                let menu_here = matches!(&st.open, Open::Row { key: k, .. } if k == key);
                if hovered || selected || menu_here || st.multi {
                    let name = format!("Actions for {row_text}");
                    if icon_button(
                        &mut lui,
                        pass,
                        r,
                        row_id.with("more"),
                        Glyph::More,
                        &name,
                        false,
                    )
                    .clicked()
                    {
                        st.open = Open::Row {
                            key: key.clone(),
                            anchor: r,
                        };
                    }
                }
            }
            // Presses on the row (after the controls on it, so theirs win).
            if check_resp.clicked() {
                if mods.shift {
                    st.list.select_range(view, key);
                } else {
                    st.list.toggle(key);
                }
                pass.out.selection_changed = true;
                ctx.memory_mut(|m| m.request_focus(body_id));
            } else if resp.double_clicked() {
                pass.out.opened = Some(key.clone());
            } else if resp.clicked() {
                if mods.shift {
                    st.list.select_range(view, key);
                } else if mods.command || mods.ctrl || mods.mac_cmd {
                    st.list.toggle(key);
                } else {
                    st.list.select_only(key);
                }
                st.keyboard = false;
                pass.out.selection_changed = true;
                ctx.memory_mut(|m| m.request_focus(body_id));
            }
            if resp.secondary_clicked() && !self.row_actions.is_empty() {
                let at = resp.interact_pointer_pos().unwrap_or(row.center());
                st.open = Open::Row {
                    key: key.clone(),
                    anchor: Rect::from_min_size(at, Vec2::ZERO),
                };
            }
            crate::a11y::publish_at(
                &ctx,
                row_id,
                row,
                false,
                accesskit::Role::Row,
                &row_text,
                |n| {
                    n.set_selected(selected);
                    n.set_row_index(pos);
                    n.add_action(accesskit::Action::Click);
                },
            );
            note(&ctx, &format!("Row {key}"), row);
        }
        let _ = hovered_key;
        match first_visible {
            Some((k, d)) => {
                st.list.scroll_anchor = Some(k);
                st.anchor_delta = d;
            }
            None => st.list.scroll_anchor = None,
        }

        // The header, over the rows' top edge (it does not scroll: sticky by construction).
        if !cards {
            self.header(ui, pass, st, view, slice, header, solved);
        }
        crate::a11y::publish_at(
            &ctx,
            table_id,
            pass.frame.table,
            false,
            accesskit::Role::Table,
            self.name,
            |n| {
                n.set_row_count(view.matching());
                n.set_column_count(if cards { 1 } else { solved.cols.len() });
                n.set_multiselectable();
            },
        );
    }

    #[allow(clippy::too_many_arguments)] // one card: the painter, the row, the item and its geometry
    fn card<T: TableRow>(
        &self,
        ui: &Ui,
        pass: &mut Pass,
        item: &T,
        row: Rect,
        left: f32,
        cl: &table::CardLayout,
        style: &CellStyle,
        now_ms: i64,
    ) -> (Option<Rect>, usize, usize, String) {
        let ctx = pass.ctx.clone();
        let t = pass.t;
        let p = ui.painter();
        let right = row.right()
            - if self.row_actions.is_empty() {
                SPACING[1]
            } else {
                ACTION_COL_W
            };
        let half = (row.height() - 2.0 * SPACING[1]) / 2.0;
        let line1 = Rect::from_min_max(
            Pos2::new(left, row.top() + SPACING[1]),
            Pos2::new(right, row.top() + SPACING[1] + half),
        );
        let line2 = Rect::from_min_max(
            Pos2::new(left, line1.bottom()),
            Pos2::new(right, row.bottom() - SPACING[1]),
        );
        let mut cut = 0;
        let mut hl = 0;
        // Line 1 is the title, whole width. Line 2 starts with the status (its glyph and its words), then the other cells.
        let title_cell = item.cell(self.columns[cl.title].id);
        let title_font = crate::theme::semibold_px(&ctx, type_scale::BODY);
        let title = title_cell.text(now_ms);
        let tr = Rect::from_min_max(
            Pos2::new(line1.left() + CELL_PAD, line1.top()),
            Pos2::new(line1.right() - CELL_PAD, line1.bottom()),
        );
        let painted = table::paint_text(
            p,
            tr,
            &title,
            &title_font,
            t.text,
            Align::Start,
            t,
            style.query,
            false,
        );
        cut += usize::from(painted.cut);
        hl += painted.highlights;
        let font = crate::theme::font_px(&ctx, type_scale::CAPTION);
        let mut sub_left = line2.left() + CELL_PAD;
        let mut lead_sep = false;
        if let Some(si) = cl.status {
            let cell = item.cell(self.columns[si].id);
            if let Cell::Status(s) = &cell {
                let w =
                    text_w(p, s.label(), &font) + crate::theme::scaled_len(&ctx, 12.0) + SPACING[1]
                        - 2.0;
                let r = Rect::from_min_max(
                    Pos2::new(line2.left(), line2.top()),
                    Pos2::new(line2.left() + w + 2.0 * CELL_PAD, line2.bottom()),
                );
                let painted = table::paint_cell(
                    p,
                    r,
                    &cell,
                    t,
                    &CellStyle {
                        small: true,
                        ..*style
                    },
                );
                cut += usize::from(painted.cut);
                hl += painted.highlights;
                sub_left = r.right() - CELL_PAD + SPACING[0];
                lead_sep = true;
            }
        }
        let sub: Vec<String> = cl
            .subtitle
            .iter()
            .map(|i| item.cell(self.columns[*i].id).text(now_ms))
            .filter(|s| !s.is_empty())
            .collect();
        let mut sub = sub.join(" \u{b7} ");
        if lead_sep && !sub.is_empty() {
            sub.insert_str(0, "\u{b7} ");
        }
        let sr = Rect::from_min_max(
            Pos2::new(sub_left, line2.top()),
            Pos2::new(line2.right() - CELL_PAD, line2.bottom()),
        );
        let p2 = table::paint_text(
            p,
            sr,
            &sub,
            &font,
            style.dim,
            Align::Start,
            t,
            style.query,
            false,
        );
        cut += usize::from(p2.cut);
        hl += p2.highlights;
        (painted.text_rect, cut, hl, title)
    }

    #[allow(clippy::too_many_arguments)] // the header reads the state, the view, the page and the solved columns
    fn header(
        &self,
        ui: &mut Ui,
        pass: &mut Pass,
        st: &mut ViewState,
        view: &View,
        slice: &PageSlice,
        rect: Rect,
        solved: &Solved,
    ) {
        let ctx = pass.ctx.clone();
        let t = pass.t;
        pass.frame.header = Some(rect);
        let p = ui.painter().clone();
        // The header is a faintly tinted band across the top of the table, with a hairline under it.
        let top_r = (t.r_card.min(SPACING[2]).round() as u8).saturating_sub(1);
        p.rect_filled(
            rect.shrink(1.0),
            egui::CornerRadius {
                nw: top_r,
                ne: top_r,
                sw: 0,
                se: 0,
            },
            rgb(crate::button::lerp(t.card, t.segment, 0.55)),
        );
        // The header sits on the card with a hairline under it.
        p.line_segment(
            [
                Pos2::new(rect.left(), rect.bottom() - 0.5),
                Pos2::new(rect.right(), rect.bottom() - 0.5),
            ],
            egui::Stroke::new(1.0, rgb(t.line)),
        );
        let header_id = pass.base.with("header");
        crate::a11y::publish_at(
            &ctx,
            header_id,
            rect,
            false,
            accesskit::Role::Row,
            "Column headers",
            |_| {},
        );
        // The header checkbox: the page.
        let page_keys = &view.keys[slice.range.clone()];
        let on = page_keys
            .iter()
            .filter(|k| st.list.selection.is_selected(k))
            .count();
        let mark = if on == 0 {
            Mark::Off
        } else if on == page_keys.len() {
            Mark::On
        } else {
            Mark::Some
        };
        let cr = Rect::from_min_size(rect.min, Vec2::new(CHECK_COL_W, rect.height()));
        let id = pass.base.with("check-page");
        let resp = ui.interact(cr, id, Sense::click());
        paint_check(ui, t, cr.center(), mark, resp.hovered());
        crate::a11y::publish_at(
            &ctx,
            id,
            cr,
            false,
            accesskit::Role::CheckBox,
            "Select the page",
            |n| {
                n.set_toggled(match mark {
                    Mark::On => accesskit::Toggled::True,
                    Mark::Off => accesskit::Toggled::False,
                    Mark::Some => accesskit::Toggled::Mixed,
                });
                n.add_action(accesskit::Action::Click);
            },
        );
        note(&ctx, "Select the page", cr);
        if resp.clicked() {
            if mark == Mark::On {
                let (focus, anchor) = (st.list.focus.clone(), st.list.anchor.clone());
                for k in page_keys {
                    if st.list.selection.is_selected(k) {
                        st.list.toggle(k);
                    }
                }
                st.list.focus = focus;
                st.list.anchor = anchor;
            } else {
                st.list.select_page(view);
            }
            pass.out.selection_changed = true;
        }
        let font = crate::theme::semibold_px(&ctx, type_scale::CAPTION);
        let left = rect.left() + CHECK_COL_W;
        let shift = ctx.input(|i| {
            i.modifiers.shift
                || i.events
                    .iter()
                    .any(|e| matches!(e, Event::PointerButton { modifiers, .. } if modifiers.shift))
        });
        for (ci, pl) in solved.cols.iter().enumerate() {
            let col = &self.columns[pl.index];
            let r = Rect::from_min_size(
                Pos2::new(left + pl.x, rect.top()),
                Vec2::new(pl.w, rect.height()),
            );
            let id = header_id.with(col.id);
            let resp = if col.sortable {
                ui.interact(r, id, Sense::click())
            } else {
                ui.interact(r, id, Sense::hover())
            };
            if col.sortable && resp.hovered() {
                p.rect_filled(
                    r.shrink2(Vec2::new(2.0, 3.0)),
                    crate::theme::control_radius(&ctx),
                    rgb(t.hover),
                );
            }
            let sorted = table::sort_state(&st.list.sort, col.id);
            let glyph = crate::theme::scaled_len(&ctx, 12.0);
            let ink = if sorted.is_some() { t.text } else { t.text_dim };
            let inner = r.shrink2(Vec2::new(CELL_PAD, 0.0));
            let room = (inner.width()
                - if sorted.is_some() {
                    glyph + SPACING[0]
                } else {
                    0.0
                })
            .max(0.0);
            let (shown, _) = table::fit_text(&p, col.title, &font, room, false);
            let g = p.layout_no_wrap(shown, font.clone(), rgb(ink));
            let gw = g.size().x
                + if sorted.is_some() {
                    glyph + SPACING[0]
                } else {
                    0.0
                };
            let x = match col.align {
                Align::Start => inner.left(),
                Align::Center => inner.center().x - gw / 2.0,
                Align::End => inner.right() - gw,
            };
            let ty = r.center().y - g.size().y / 2.0;
            let tw = g.size().x;
            p.galley(Pos2::new(x, ty), g, rgb(ink));
            if let Some((d, n)) = sorted {
                let c = Pos2::new(x + tw + SPACING[0] + glyph / 2.0, r.center().y);
                table::paint_glyph(
                    &p,
                    c,
                    glyph,
                    if d == Dir::Asc {
                        Glyph::ChevronUp
                    } else {
                        Glyph::ChevronDown
                    },
                    rgb(t.text),
                );
                if st.list.sort.len() > 1 {
                    let small = crate::theme::font_px(&ctx, type_scale::MICRO);
                    p.text(
                        Pos2::new(c.x + glyph / 2.0, r.center().y - glyph / 2.0),
                        egui::Align2::LEFT_TOP,
                        n.to_string(),
                        small,
                        rgb(t.text_dim),
                    );
                }
            }
            crate::a11y::publish_at(
                &ctx,
                id,
                r,
                false,
                accesskit::Role::ColumnHeader,
                col.title,
                |n| {
                    n.set_column_index(ci);
                    match sorted {
                        Some((Dir::Asc, _)) => {
                            n.set_sort_direction(accesskit::SortDirection::Ascending)
                        }
                        Some((Dir::Desc, _)) => {
                            n.set_sort_direction(accesskit::SortDirection::Descending)
                        }
                        None => {}
                    }
                    if col.sortable {
                        n.add_action(accesskit::Action::Click);
                    }
                },
            );
            if col.sortable {
                note(&ctx, &format!("Sort by {}", col.title), r);
            }
            if col.sortable && resp.clicked() {
                if shift {
                    st.list.add_sort(col.id);
                } else {
                    st.list.cycle_sort(col.id);
                }
                pass.out.sort_changed = true;
            }
        }
    }

    // ------------------------------------------------------------------------------------------------------------- states

    fn skeleton(
        &self,
        ui: &mut Ui,
        pass: &mut Pass,
        rect: Rect,
        solved: &Solved,
        row_h: f32,
        cards: bool,
    ) {
        let t = pass.t;
        let ctx = pass.ctx.clone();
        let p = ui.painter_at(rect);
        let rh = if cards {
            table::card_height(&ctx, Density::Comfortable)
        } else {
            row_h
        };
        let base = crate::button::lerp(t.card, t.text_dim, 0.16);
        let lit = crate::button::lerp(t.card, t.text_dim, 0.30);
        let phase = if pass.reduced {
            None
        } else {
            let ph = ((pass.now % 1.6) / 1.6) as f32;
            ctx.request_repaint();
            Some(ph)
        };
        pass.frame.shimmer = phase;
        pass.frame.rows_laid_out = SKELETON_ROWS;
        let band_x = phase.map(|ph| rect.left() - 160.0 + ph * (rect.width() + 320.0));
        let top = rect.top()
            + if cards {
                0.0
            } else {
                row_h.max(crate::button::MIN_TARGET + SPACING[0])
            };
        let bar_h = (crate::theme::text_px(&ctx, type_scale::BODY) * 0.8).round();
        let color_at = |x: f32| -> Color32 {
            match band_x {
                Some(b) => {
                    let k = (1.0 - ((x - b).abs() / 160.0)).clamp(0.0, 1.0);
                    rgb(crate::button::lerp(base, lit, k * k))
                }
                None => rgb(base),
            }
        };
        for i in 0..SKELETON_ROWS {
            let y = top + i as f32 * rh;
            if y + rh > rect.bottom() {
                break;
            }
            let lens = [0.62f32, 0.48, 0.7, 0.4, 0.55];
            if cards {
                let l = rect.left() + CHECK_COL_W + CELL_PAD;
                let w1 = (rect.width() - CHECK_COL_W - 2.0 * CELL_PAD) * lens[i % 5];
                let r1 = Rect::from_min_size(Pos2::new(l, y + SPACING[2]), Vec2::new(w1, bar_h));
                let r2 = Rect::from_min_size(
                    Pos2::new(l, r1.bottom() + SPACING[1]),
                    Vec2::new(w1 * 0.6, bar_h * 0.8),
                );
                p.rect_filled(r1, bar_h / 2.0, color_at(r1.center().x));
                p.rect_filled(r2, bar_h / 2.0, color_at(r2.center().x));
            } else {
                for (k, pl) in solved.cols.iter().enumerate() {
                    let w = (pl.w - 2.0 * CELL_PAD) * lens[(i + k) % 5];
                    let r = Rect::from_min_size(
                        Pos2::new(
                            rect.left() + CHECK_COL_W + pl.x + CELL_PAD,
                            y + (rh - bar_h) / 2.0,
                        ),
                        Vec2::new(w.max(8.0), bar_h),
                    );
                    p.rect_filled(r, bar_h / 2.0, color_at(r.center().x));
                }
            }
        }
        let id = pass.base.with("loading");
        crate::a11y::publish_at(
            &ctx,
            id,
            rect,
            false,
            accesskit::Role::ProgressIndicator,
            "Loading rows",
            |n| {
                n.set_busy();
            },
        );
        pass.frame.texts.push("Loading rows".to_string());
    }

    /// An empty, error or no-matches state centred in `rect`: a title, a line of text, an optional button. Returns the button press.
    #[allow(clippy::too_many_arguments)] // a state's words, its button and where it goes
    fn centred(
        &self,
        ui: &mut Ui,
        pass: &mut Pass,
        rect: Rect,
        title: &str,
        body: &str,
        action: Option<&str>,
        which: &'static str,
    ) -> bool {
        let t = pass.t;
        let ctx = pass.ctx.clone();
        let p = ui.painter_at(rect);
        let wrap = (rect.width() - 2.0 * SPACING[5]).clamp(120.0, 440.0);
        let tf = crate::theme::semibold_px(&ctx, type_scale::TITLE);
        let bf = crate::theme::font_px(&ctx, type_scale::BODY);
        let tg = p.layout(title.to_string(), tf, rgb(t.text), wrap);
        let bg = p.layout(body.to_string(), bf, rgb(t.text_dim), wrap);
        let ch = control_slot(&ctx, pass.touch);
        let bw = action.map_or(0.0, |a| button_w(&p, a));
        let total = tg.size().y
            + SPACING[1]
            + bg.size().y
            + if action.is_some() {
                SPACING[3] + ch
            } else {
                0.0
            };
        let mut y = rect.center().y - total / 2.0;
        let tsize = tg.size();
        p.galley(
            Pos2::new(rect.center().x - tsize.x / 2.0, y),
            tg,
            rgb(t.text),
        );
        let title_rect = Rect::from_min_size(Pos2::new(rect.center().x - tsize.x / 2.0, y), tsize);
        y += tsize.y + SPACING[1];
        let bsize = bg.size();
        p.galley(
            Pos2::new(rect.center().x - bsize.x / 2.0, y),
            bg,
            rgb(t.text_dim),
        );
        y += bsize.y + SPACING[3];
        let id = pass.base.with(("state", which));
        crate::a11y::publish_at(
            &ctx,
            id,
            title_rect,
            false,
            accesskit::Role::Heading,
            title,
            |n| {
                n.set_description(body);
                n.set_level(2);
            },
        );
        pass.frame.texts.push(title.to_string());
        pass.frame.texts.push(body.to_string());
        pass.frame.text_zones.push(title_rect);
        let mut pressed = false;
        if let Some(a) = action {
            let r =
                Rect::from_min_size(Pos2::new(rect.center().x - bw / 2.0, y), Vec2::new(bw, ch));
            let kind = if which == "empty" {
                Kind::Primary
            } else {
                Kind::Secondary
            };
            pressed = text_button(ui, pass, r, kind, a, a, which).clicked();
            pass.frame.texts.push(a.to_string());
        }
        pressed
    }

    // ------------------------------------------------------------------------------------------------------------- pager

    fn pager(
        &self,
        ui: &mut Ui,
        pass: &mut Pass,
        st: &mut ViewState,
        slice: &PageSlice,
        rect: Rect,
        narrow: bool,
    ) {
        let ctx = pass.ctx.clone();
        let t = pass.t;
        let p = ui.painter().clone();
        let ch = rect.height();
        let gap = SPACING[0];
        let mut go: Option<usize> = None;
        let pages = slice.pages;
        let page = slice.page;
        // Left: rows per page.
        let per = format!("{} per page", st.list.page_size);
        let per_w = button_w(&p, &per);
        let per_rect = Rect::from_min_size(rect.min, Vec2::new(per_w, ch));
        if text_button(
            ui,
            pass,
            per_rect,
            Kind::Ghost,
            &per,
            "Rows per page",
            "rows-per-page",
        )
        .clicked()
        {
            st.open = if st.open == Open::Rows {
                Open::None
            } else {
                Open::Rows
            };
        }
        pass.anchors.push(("rows", per_rect));
        // Right: the page buttons.
        let mut items: Vec<PagerItem> = Vec::new();
        if !narrow {
            items.push(PagerItem::Icon(Glyph::First, "First page", 0, page > 0));
        }
        items.push(PagerItem::Icon(
            Glyph::ChevronLeft,
            "Previous page",
            page.saturating_sub(1),
            page > 0,
        ));
        if narrow {
            items.push(PagerItem::Text(slice.page_label()));
        } else {
            for it in page_items(page, pages, PAGE_SLOTS) {
                items.push(match it {
                    PageItem::Page(n) => PagerItem::Page(n, n == page),
                    PageItem::Gap => PagerItem::Gap,
                });
            }
        }
        items.push(PagerItem::Icon(
            Glyph::ChevronRight,
            "Next page",
            (page + 1).min(pages - 1),
            page + 1 < pages,
        ));
        if !narrow {
            items.push(PagerItem::Icon(
                Glyph::Last,
                "Last page",
                pages - 1,
                page + 1 < pages,
            ));
        }
        let font = crate::theme::font_px(&ctx, type_scale::BODY);
        let widths: Vec<f32> = items
            .iter()
            .map(|it| match it {
                PagerItem::Icon(..) => ch,
                PagerItem::Page(n, _) => button_w(&p, &(n + 1).to_string()).max(ch),
                PagerItem::Gap => text_w(&p, "\u{2026}", &font) + SPACING[1],
                PagerItem::Text(s) => text_w(&p, s, &font) + SPACING[2],
            })
            .collect();
        let jump_w = if narrow { 0.0 } else { 64.0 };
        let total: f32 = widths.iter().map(|w| w + gap).sum::<f32>()
            + if narrow { 0.0 } else { jump_w + SPACING[1] };
        let mut x = (rect.right() - total + gap).max(per_rect.right() + SPACING[1]);
        for (it, w) in items.iter().zip(&widths) {
            let r = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(*w, ch));
            match it {
                PagerItem::Icon(g, name, target, enabled) => {
                    let id = pass.base.with(("pager", *name));
                    let resp = if *enabled {
                        icon_button(ui, pass, r, id, *g, name, false)
                    } else {
                        // Disabled: drawn dim, takes no click, said disabled.
                        table::paint_glyph(
                            &p,
                            r.center(),
                            crate::theme::scaled_len(&ctx, 16.0),
                            *g,
                            rgb(crate::button::lerp(t.card, t.text_dim, 0.45)),
                        );
                        crate::a11y::control(
                            &ctx,
                            id,
                            r,
                            accesskit::Role::Button,
                            name,
                            false,
                            false,
                            |_| {},
                        );
                        ui.interact(r, id, Sense::hover())
                    };
                    if *enabled && resp.clicked() {
                        go = Some(*target);
                    }
                }
                PagerItem::Page(n, current) => {
                    let label = (n + 1).to_string();
                    let name = format!("Page {}", n + 1);
                    let kind = if *current {
                        Kind::Secondary
                    } else {
                        Kind::Ghost
                    };
                    let resp = text_button(ui, pass, r, kind, &label, &name, ("page", *n));
                    if *current {
                        crate::a11y::selected(&ctx, resp.id, true);
                    }
                    if resp.clicked() {
                        go = Some(*n);
                    }
                }
                PagerItem::Gap => {
                    p.text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        "\u{2026}",
                        font.clone(),
                        rgb(t.text_dim),
                    );
                }
                PagerItem::Text(s) => {
                    p.text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        s,
                        font.clone(),
                        rgb(t.text),
                    );
                    let id = pass.base.with("page-label");
                    crate::a11y::publish_at(&ctx, id, r, false, accesskit::Role::Label, s, |_| {});
                }
            }
            x += w + gap;
        }
        if !narrow {
            let jr = Rect::from_min_size(
                Pos2::new(x + SPACING[1] - gap, rect.top()),
                Vec2::new(jump_w, ch),
            );
            let mut c = child_at(ui, jr, pass.base.with("jump-ui"));
            let resp = crate::field::TextField::new(&mut st.jump, "Go to page")
                .size(crate::controls::Size::Regular.button_size())
                .hint("Page")
                .width(jump_w)
                .id_salt(pass.base.with("jump"))
                .show(&mut c, t);
            note(&ctx, "Go to page", jr);
            if resp.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                if let Ok(n) = st.jump.trim().parse::<usize>()
                    && n >= 1
                {
                    go = Some((n - 1).min(pages - 1));
                }
                st.jump.clear();
            }
        }
        if let Some(n) = go
            && n != st.list.page
        {
            st.list.page = n;
            st.keyboard = false;
            pass.out.page_changed = true;
        }
    }

    // ------------------------------------------------------------------------------------------------------------- popups

    fn popups(&self, pass: &mut Pass, st: &mut ViewState, view: &View) {
        let ctx = pass.ctx.clone();
        let t = pass.t;
        let anchors = pass.anchors.clone();
        let anchor = |name: &str| anchors.iter().find(|(n, _)| *n == name).map(|(_, r)| *r);
        match st.open.clone() {
            Open::None => {}
            Open::Filter => {
                let Some(a) = anchor("filter") else {
                    st.open = Open::None;
                    return;
                };
                let id = pass.base.with("filter-pop");
                let motion = pass.motion;
                let facets = self.facets;
                let mut changed = false;
                let mut clear = false;
                let list = &mut st.list;
                let (shown, _) =
                    Popover::new(id, a)
                        .align(PopAlign::Auto)
                        .width(280.0)
                        .show(&ctx, t, |ui| {
                            for f in facets {
                                ui.label(
                                    egui::RichText::new(f.title)
                                        .font(crate::theme::semibold_px(
                                            ui.ctx(),
                                            type_scale::CAPTION,
                                        ))
                                        .color(rgb(t.text_dim)),
                                );
                                let current: Vec<String> = list
                                    .filters
                                    .iter()
                                    .find(|x| x.0 == f.id)
                                    .map(|x| x.2.clone())
                                    .unwrap_or_default();
                                for (value, label) in &f.options {
                                    let on = current.iter().any(|v| v == value);
                                    let r = crate::toggle::Toggle::checkbox(on, label)
                                        .id_salt(("dv-facet", f.id, value.as_str()))
                                        .show(ui, t, motion);
                                    note(
                                        ui.ctx(),
                                        &format!("Filter {} {}", f.title, label),
                                        r.rect,
                                    );
                                    if r.clicked() {
                                        let mut next = current.clone();
                                        if on {
                                            next.retain(|v| v != value);
                                        } else {
                                            next.push(value.clone());
                                        }
                                        list.set_filter(f.id, FilterOp::AnyOf, next);
                                        changed = true;
                                    }
                                }
                                ui.add_space(SPACING[1]);
                            }
                            if Button::new(Kind::Ghost, "Clear filters")
                                .id_salt("dv-clear-filters")
                                .show(ui, t, motion)
                                .clicked()
                            {
                                clear = true;
                            }
                        });
                if clear {
                    st.list.clear_filters();
                    changed = true;
                }
                if changed {
                    pass.out.query_changed = true;
                }
                if shown.closed.is_some() {
                    st.open = Open::None;
                    Popover::forget(&ctx, id);
                }
            }
            Open::Sort => {
                let Some(a) = anchor("sort") else {
                    st.open = Open::None;
                    return;
                };
                let mut choices: Vec<Option<(ColId, Dir)>> = Vec::new();
                let mut items = Vec::new();
                let cur = st.list.sort.first().copied();
                for c in self.columns.iter().filter(|c| c.sortable) {
                    for d in [Dir::Asc, Dir::Desc] {
                        let words = match (c.kind, d) {
                            (CellKind::RelativeTime, Dir::Asc) => "oldest first",
                            (CellKind::RelativeTime, Dir::Desc) => "newest first",
                            (CellKind::Number | CellKind::Progress, Dir::Asc) => "lowest first",
                            (CellKind::Number | CellKind::Progress, Dir::Desc) => "highest first",
                            (_, Dir::Asc) => "A to Z",
                            (_, Dir::Desc) => "Z to A",
                        };
                        items.push(
                            Item::new(format!("{}, {words}", c.title))
                                .checked(cur == Some((c.id, d))),
                        );
                        choices.push(Some((c.id, d)));
                    }
                }
                items.push(Item::separator());
                choices.push(None);
                items.push(Item::new("No sort").checked(cur.is_none()));
                choices.push(None);
                match Menu::new(pass.base.with("sort-menu"), "Sort", a.left_bottom(), items)
                    .anchor(a, PopAlign::Auto)
                    .show(&ctx, t, pass.now)
                {
                    Outcome::Open => {}
                    Outcome::Chosen(i) => {
                        st.list.sort = choices.get(i).copied().flatten().into_iter().collect();
                        st.list.page = 0;
                        pass.out.sort_changed = true;
                        st.open = Open::None;
                    }
                    Outcome::Closed => st.open = Open::None,
                }
            }
            Open::Density => {
                let Some(a) = anchor("density") else {
                    st.open = Open::None;
                    return;
                };
                let items: Vec<Item> = Density::ALL
                    .iter()
                    .map(|d| Item::new(d.label()).checked(*d == st.density))
                    .collect();
                match Menu::new(
                    pass.base.with("density-menu"),
                    "Density",
                    a.left_bottom(),
                    items,
                )
                .anchor(a, PopAlign::Right)
                .show(&ctx, t, pass.now)
                {
                    Outcome::Open => {}
                    Outcome::Chosen(i) => {
                        st.density = Density::ALL[i.min(2)];
                        st.open = Open::None;
                    }
                    Outcome::Closed => st.open = Open::None,
                }
            }
            Open::Rows => {
                let Some(a) = anchor("rows") else {
                    st.open = Open::None;
                    return;
                };
                let items: Vec<Item> = PAGE_SIZES
                    .iter()
                    .map(|n| Item::new(n.to_string()).checked(*n == st.list.page_size))
                    .collect();
                match Menu::new(
                    pass.base.with("rows-menu"),
                    "Rows per page",
                    a.left_top(),
                    items,
                )
                .anchor(a, PopAlign::Left)
                .show(&ctx, t, pass.now)
                {
                    Outcome::Open => {}
                    Outcome::Chosen(i) => {
                        // Keep the first row on screen on the page it lands on.
                        let first = st.list.scroll_anchor.clone();
                        st.list
                            .set_page_size(PAGE_SIZES[i.min(PAGE_SIZES.len() - 1)]);
                        if let Some(p) =
                            first.and_then(|k| datalist::page_of_key(view, &k, st.list.page_size))
                        {
                            st.list.page = p;
                        }
                        pass.out.page_changed = true;
                        st.open = Open::None;
                    }
                    Outcome::Closed => st.open = Open::None,
                }
            }
            Open::Legend => {
                let a = pass.frame.table;
                let a =
                    Rect::from_min_size(Pos2::new(a.right() - 1.0, a.top()), Vec2::new(1.0, 1.0));
                let id = pass.base.with("legend");
                let (shown, _) = Popover::new(id, a)
                    .align(PopAlign::Right)
                    .width(340.0)
                    .show(&ctx, t, |ui| {
                        ui.label(
                            egui::RichText::new("Keyboard")
                                .font(crate::theme::semibold_px(ui.ctx(), type_scale::BODY))
                                .color(rgb(t.text)),
                        );
                        egui::Grid::new("dv-keys")
                            .num_columns(2)
                            .spacing(Vec2::new(SPACING[2], SPACING[0]))
                            .show(ui, |ui| {
                                for (k, what) in KEYS {
                                    ui.label(
                                        egui::RichText::new(*k)
                                            .font(crate::theme::scaled_mono(
                                                ui.ctx(),
                                                type_scale::CAPTION,
                                            ))
                                            .color(rgb(t.text)),
                                    );
                                    ui.label(
                                        egui::RichText::new(*what)
                                            .font(crate::theme::font_px(
                                                ui.ctx(),
                                                type_scale::CAPTION,
                                            ))
                                            .color(rgb(t.text_dim)),
                                    );
                                    ui.end_row();
                                }
                            });
                    });
                if shown.closed.is_some() {
                    st.open = Open::None;
                    Popover::forget(&ctx, id);
                }
            }
            Open::Row { key, anchor: a } => {
                let items: Vec<Item> = self
                    .row_actions
                    .iter()
                    .map(|r| {
                        let it = Item::new(r.label);
                        if r.danger { it.destructive() } else { it }
                    })
                    .collect();
                match Menu::new(
                    pass.base.with(("row-menu", key.as_str())),
                    "Row actions",
                    a.left_bottom(),
                    items,
                )
                .anchor(a, PopAlign::Auto)
                .show(&ctx, t, pass.now)
                {
                    Outcome::Open => {}
                    Outcome::Chosen(i) => {
                        if let Some(r) = self.row_actions.get(i) {
                            pass.out.row_action = Some((r.id, key.clone()));
                        }
                        st.open = Open::None;
                    }
                    Outcome::Closed => st.open = Open::None,
                }
            }
        }
    }
}

// ----------------------------------------------------------------------------------------------------------------- helpers

struct Pass<'p> {
    ctx: egui::Context,
    t: &'p Tokens,
    base: Id,
    now: f64,
    reduced: bool,
    motion: Motion,
    /// A phone-sized window: controls take the touch size.
    touch: bool,
    out: Output,
    frame: Frame,
    anchors: Vec<(&'static str, Rect)>,
}

#[derive(Clone, Debug, PartialEq)]
enum SelItem {
    Count(String),
    Bulk(Action),
    SelectAll(String),
    Clear,
}

#[derive(Clone, Debug, PartialEq)]
enum PagerItem {
    Icon(Glyph, &'static str, usize, bool),
    Page(usize, bool),
    Gap,
    Text(String),
}

/// One slot of the pager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageItem {
    /// A zero based page.
    Page(usize),
    Gap,
}

/// The page buttons for `page` of `pages` in at most `slots` slots (at least 5): the first, the last, the pages round the current one,
/// and a gap where pages are left out. Pure.
pub fn page_items(page: usize, pages: usize, slots: usize) -> Vec<PageItem> {
    let pages = pages.max(1);
    let slots = slots.max(5);
    if pages <= slots {
        return (0..pages).map(PageItem::Page).collect();
    }
    let page = page.min(pages - 1);
    // The middle run's length: the slots less the first, the last and the two gaps.
    let run = slots - 4;
    let mut lo = page.saturating_sub(run / 2).max(1);
    let mut hi = (lo + run).min(pages - 1);
    if hi - lo < run {
        lo = hi.saturating_sub(run).max(1);
    }
    // Near an end a gap is not needed: give its slot to a page.
    if lo <= 2 {
        lo = 1;
        hi = (slots - 2).min(pages - 1);
    } else if hi >= pages - 2 {
        hi = pages - 1;
        lo = pages - (slots - 2);
    }
    let mut v = vec![PageItem::Page(0)];
    if lo > 1 {
        v.push(PageItem::Gap);
    }
    for p in lo..hi {
        v.push(PageItem::Page(p));
    }
    if hi < pages - 1 {
        v.push(PageItem::Gap);
    }
    v.push(PageItem::Page(pages - 1));
    v
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyAct {
    Nav(Nav),
    Extend(Nav),
    Page(bool),
    Open,
    Toggle,
    ToggleNext,
    SelectPage,
    Search,
    Filter,
    Sort,
    Legend,
    Escape,
}

/// The keys of the map pressed this frame, consumed so nothing else acts on them. Escape is taken only while there is a search or a
/// selection to clear (`esc`): otherwise it stays for the page (closing a detail).
fn read_keys(ctx: &egui::Context, esc: bool) -> Vec<KeyAct> {
    let mut out = Vec::new();
    ctx.input_mut(|i| {
        let sh = Modifiers::SHIFT;
        let none = Modifiers::NONE;
        let mut take = |i: &mut egui::InputState, m: Modifiers, k: Key, a: KeyAct| {
            for _ in 0..i.count_and_consume_key(m, k) {
                out.push(a);
            }
        };
        // Shift variants first: a plain pattern matches a shifted key too.
        take(i, sh, Key::J, KeyAct::Extend(Nav::Next));
        take(i, sh, Key::ArrowDown, KeyAct::Extend(Nav::Next));
        take(i, sh, Key::K, KeyAct::Extend(Nav::Prev));
        take(i, sh, Key::ArrowUp, KeyAct::Extend(Nav::Prev));
        take(i, sh, Key::Slash, KeyAct::Legend);
        take(i, none, Key::Questionmark, KeyAct::Legend);
        take(i, none, Key::J, KeyAct::Nav(Nav::Next));
        take(i, none, Key::ArrowDown, KeyAct::Nav(Nav::Next));
        take(i, none, Key::K, KeyAct::Nav(Nav::Prev));
        take(i, none, Key::ArrowUp, KeyAct::Nav(Nav::Prev));
        take(i, none, Key::Home, KeyAct::Nav(Nav::First));
        take(i, none, Key::End, KeyAct::Nav(Nav::Last));
        take(i, none, Key::PageDown, KeyAct::Nav(Nav::PageDown));
        take(i, none, Key::PageUp, KeyAct::Nav(Nav::PageUp));
        take(i, none, Key::CloseBracket, KeyAct::Page(true));
        take(i, none, Key::OpenBracket, KeyAct::Page(false));
        take(i, none, Key::Enter, KeyAct::Open);
        take(i, none, Key::Space, KeyAct::Toggle);
        take(i, none, Key::X, KeyAct::ToggleNext);
        take(i, none, Key::A, KeyAct::SelectPage);
        take(i, none, Key::Slash, KeyAct::Search);
        take(i, none, Key::F, KeyAct::Filter);
        take(i, none, Key::S, KeyAct::Sort);
        if esc {
            take(i, none, Key::Escape, KeyAct::Escape);
        }
        if out.contains(&KeyAct::Search) || out.contains(&KeyAct::Legend) {
            // The `/` or `?` that opened the field or the legend is not typed into anything.
            i.events.retain(|e| !matches!(e, Event::Text(s) if s == "/" || s == "?"));
        }
        // Letters the map took are not text for anything else either.
        if !out.is_empty() {
            i.events.retain(|e| !matches!(e, Event::Text(s) if s.chars().count() == 1 && "jkxasf ".contains(s.as_str())));
        }
    });
    out
}

/// Keyboard moves over one long list (infinite paging): `PageDown` moves by the rows on screen.
fn nav_infinite(list: &mut ListState, view: &View, n: Nav, page_rows: usize, extend: bool) {
    let count = view.matching();
    if count == 0 {
        list.focus = None;
        return;
    }
    let cur = list.focus.as_deref().and_then(|k| view.position_of(k));
    let next = match (cur, n) {
        (_, Nav::First) => 0,
        (_, Nav::Last) => count - 1,
        (None, _) => 0,
        (Some(c), Nav::Next) => (c + 1).min(count - 1),
        (Some(c), Nav::Prev) => c.saturating_sub(1),
        (Some(c), Nav::PageDown) => (c + page_rows).min(count - 1),
        (Some(c), Nav::PageUp) => c.saturating_sub(page_rows),
    };
    if extend && list.anchor.is_none() {
        list.anchor = list.focus.clone();
    }
    let key = view.keys[next].clone();
    list.focus = Some(key.clone());
    list.page = 0;
    if extend {
        list.select_range(view, &key);
    }
}

fn slice_of(view: &View, list: &ListState, infinite: bool) -> PageSlice {
    if infinite {
        datalist::paginate(view, 0, view.matching().max(1))
    } else {
        datalist::paginate(view, list.page, list.page_size)
    }
}

fn clear_all(st: &mut ViewState) {
    st.search_buffer.clear();
    st.list.set_query("");
    st.list.clear_filters();
    st.edited_at = None;
}

fn sel_text(st: &ViewState, view: &View, n: usize) -> String {
    match st.list.selection {
        Selection::AllMatching { .. } if n == view.matching() => {
            format!("All {} selected", datalist::thousands(n))
        }
        _ => format!("{} selected", datalist::thousands(n)),
    }
}

fn row_title<T: TableRow>(cols: &[Column], item: &T, now_ms: i64) -> String {
    cols.first()
        .map(|c| item.cell(c.id).text(now_ms))
        .unwrap_or_else(|| item.key())
}

/// A key that changes when the rows change: their keys, in order (or, for a very long list, its length and address).
fn fingerprint<T: TableRow>(items: &[T]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    items.len().hash(&mut h);
    if items.len() <= 20_000 {
        for i in items {
            i.key().hash(&mut h);
            i.search_text().hash(&mut h);
        }
    } else {
        (items.as_ptr() as usize).hash(&mut h);
    }
    h.finish()
}

fn view_key(data: u64, list: &ListState) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut h);
    list.query.hash(&mut h);
    format!("{:?}", list.filters).hash(&mut h);
    format!("{:?}", list.sort).hash(&mut h);
    h.finish()
}

fn frame_log_id() -> Id {
    Id::new("bevy_ui_kit::data_view::frame")
}

fn record_frame(ctx: &egui::Context, f: &Frame) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(frame_log_id(), (pass, f.clone())));
}

/// The frame the data view drew this pass, for the layout dump (`dataview`): rows, page, label, sort, selection, rects.
pub fn last_frame(ctx: &egui::Context) -> Option<Frame> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<(u64, Frame)>(frame_log_id()))
        .filter(|(p, _)| *p == pass)
        .map(|(_, f)| f)
}

/// The newest frame the data view drew, whenever that was: what a script verb reads before the next pass draws.
pub fn latest_frame(ctx: &egui::Context) -> Option<Frame> {
    ctx.data(|d| d.get_temp::<(u64, Frame)>(frame_log_id()))
        .map(|(_, f)| f)
}

/// Does the data view of the last frame want Escape (see `Frame::holds_escape`)? A page that hosts one asks this before it takes
/// Escape for itself (closing a detail, leaving the page).
pub fn wants_escape(ctx: &egui::Context) -> bool {
    latest_frame(ctx).is_some_and(|f| f.holds_escape)
}

/// Run `f` on the `ViewState` a page keeps in the context under `id` (a screen that is a unit struct has nowhere else to keep it).
/// The state is moved out for the call and back after, so nothing is cloned.
pub fn with_state<R>(ctx: &egui::Context, id: Id, f: impl FnOnce(&mut ViewState) -> R) -> R {
    let mut st = ctx
        .data_mut(|d| d.remove_temp::<ViewState>(id))
        .unwrap_or_default();
    let r = f(&mut st);
    ctx.data_mut(|d| d.insert_temp(id, st));
    r
}

/// The rect of the control a page of the last frame called `name` (the capture rig's `click-name:` verb). The data view's own controls
/// come first, then the ones the page named with [`note_control`].
pub fn control_rect(ctx: &egui::Context, name: &str) -> Option<Rect> {
    let own = latest_frame(ctx).and_then(|f| {
        f.controls
            .into_iter()
            .find(|(n, _)| n == name)
            .map(|(_, r)| r)
    });
    own.or_else(|| {
        ctx.data(|d| d.get_temp::<(u64, Vec<(String, Rect)>)>(page_controls_id()))
            .and_then(|(_, v)| v.into_iter().find(|(n, _)| n == name).map(|(_, r)| r))
    })
}

fn page_controls_id() -> Id {
    Id::new("bevy_ui_kit::data_view::page_controls")
}

/// A page names a control of its own (a lane button, a tab, a New run button) so `click-name:` can find it. The list is the controls of
/// the newest pass that named any; a page calls this for every control each frame.
pub fn note_control(ctx: &egui::Context, name: &str, rect: Rect) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let id = page_controls_id();
        let mut cur = d
            .get_temp::<(u64, Vec<(String, Rect)>)>(id)
            .filter(|(p, _)| *p == pass)
            .unwrap_or((pass, Vec::new()));
        if let Some(slot) = cur.1.iter_mut().find(|(n, _)| n == name) {
            slot.1 = rect;
        } else {
            cur.1.push((name.to_string(), rect));
        }
        d.insert_temp(id, cur);
    });
}

fn system_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The dim text colour on `ground`, raised towards the text colour until it reads at 4.5:1.
fn dim_on(t: &Tokens, ground: Rgb) -> Rgb {
    let mut c = t.text_dim;
    for step in 1..=10 {
        if bevy_ui_core::tokens::contrast(c, ground) >= 4.5 {
            break;
        }
        c = crate::button::lerp(t.text_dim, t.text, step as f32 / 10.0);
    }
    c
}

/// The height of a toolbar or pager row: the skin's control slot, or the 44 px touch target in a phone-sized window.
fn control_slot(ctx: &egui::Context, touch: bool) -> f32 {
    // The controls table: the toolbar and the pager are Regular controls (28 high capsules in the macOS looks, the skin's own height
    // elsewhere), so the search field, the buttons and the chips are one height.
    crate::controls::row_height(ctx, crate::controls::Size::Regular, touch)
}

/// The width of the leading checkbox column.
fn lead_width(cards: bool, any_selected: bool, multi: bool) -> f32 {
    if cards && !any_selected && !multi {
        0.0
    } else {
        CHECK_COL_W
    }
}

fn text_w(p: &egui::Painter, s: &str, font: &egui::FontId) -> f32 {
    p.layout_no_wrap(s.to_string(), font.clone(), Color32::PLACEHOLDER)
        .size()
        .x
}

fn button_w(p: &egui::Painter, label: &str) -> f32 {
    let ctx = p.ctx().clone();
    let lw = text_w(p, label, &crate::theme::font_px(&ctx, type_scale::BODY));
    crate::button::text_button_width_for(
        &ctx,
        lw,
        false,
        crate::controls::Size::Regular.button_size(),
    )
    .ceil()
}

fn chip_w(p: &egui::Painter, s: &str, h: f32) -> f32 {
    let ctx = p.ctx().clone();
    (text_w(p, s, &crate::theme::font_px(&ctx, type_scale::CAPTION)) + SPACING[2] + h).ceil()
}

fn child_at(ui: &mut Ui, r: Rect, salt: Id) -> Ui {
    ui.new_child(
        egui::UiBuilder::new()
            .max_rect(r)
            .id_salt(salt)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    )
}

/// A kit button at `r`, named `name` (its label when that is enough), noted for the rig by that name.
fn text_button(
    ui: &mut Ui,
    pass: &Pass,
    r: Rect,
    kind: Kind,
    label: &str,
    name: &str,
    salt: impl Hash,
) -> egui::Response {
    let mut c = child_at(ui, r, pass.base.with(("btn-ui", &salt)));
    // The controls table: a data view button is a Regular control (a 28 high capsule in the macOS looks, the skin's own elsewhere), the
    // height of the search field beside it.
    let b = Button::new(kind, label)
        .size(crate::controls::Size::Regular.button_size())
        .width(r.width())
        .touch(pass.touch)
        .id_salt(pass.base.with(("btn", &salt)));
    let b = if name != label { b.name(name) } else { b };
    let resp = b.show(&mut c, pass.t, pass.motion);
    note(&pass.ctx, name, r);
    resp
}

/// A glyph button of the data view: the controls table's icon button (round in the capsule family), named, noted for the rig.
fn icon_button(
    ui: &mut Ui,
    pass: &Pass,
    r: Rect,
    id: Id,
    g: Glyph,
    name: &str,
    busy: bool,
) -> egui::Response {
    let mut c = child_at(ui, r, id.with("icon-ui"));
    let resp = crate::controls::icon_button(
        &mut c,
        pass.t,
        r,
        id,
        crate::controls::Size::Regular,
        crate::controls::IconSpec::new(table::icon_of(g), name).busy(busy),
        pass.motion,
    );
    note(&pass.ctx, name, r);
    resp
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Off,
    On,
    Some,
}

/// A checkbox mark at `c`: the toggle's own look (`toggle::look_in`) for the box, with a check or a dash.
fn paint_check(ui: &Ui, t: &Tokens, c: Pos2, mark: Mark, hovered: bool) {
    let ctx = ui.ctx();
    let size = crate::theme::scaled_len(ctx, CHECK_MARK);
    let mut ink = t.text;
    let r = Rect::from_center_size(c, Vec2::splat(size));
    let radius = (crate::theme::control_radius(ctx) * 0.6).clamp(2.0, 4.0);
    if mark == Mark::Off {
        // An empty box is the field's well with a 3:1 outline, so it reads as a box on the row and on its hover and selected fills.
        ui.painter()
            .rect_filled(r, radius, rgb(crate::button::input_fill(t)));
        let edge = crate::button::lerp(t.card, t.text_dim, 0.75);
        ui.painter().rect_stroke(
            r,
            radius,
            egui::Stroke::new(1.25, rgb(edge)),
            egui::StrokeKind::Inside,
        );
    } else {
        // A ticked box is the selection accent, whatever colour the skin gives its own check boxes: it is the same blue as the row.
        let fill = if hovered {
            crate::button::lerp(crate::theme::selection_accent(ctx, t), t.text, 0.12)
        } else {
            crate::theme::selection_accent(ctx, t)
        };
        ui.painter().rect_filled(r, radius, rgb(fill));
        ink = crate::button::ink_on(fill);
    }
    match mark {
        Mark::On => table::paint_glyph(ui.painter(), c, size * 0.85, Glyph::Check, rgb(ink)),
        Mark::Some => table::paint_glyph(ui.painter(), c, size * 0.85, Glyph::Minus, rgb(ink)),
        Mark::Off => {}
    }
}

/// Note a control's rect by name: the capture rig's `click-name:` verb finds it there (`latest_frame(ctx).controls`), and a test.
fn note(ctx: &egui::Context, name: &str, r: Rect) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let log = d.get_temp_mut_or_default::<(u64, Vec<(String, Rect)>)>(controls_id());
        if log.0 != pass {
            *log = (pass, Vec::new());
        }
        log.1.retain(|(n, _)| n != name);
        log.1.push((name.to_string(), r));
    });
}

fn controls_id() -> Id {
    Id::new("bevy_ui_kit::data_view::controls")
}

fn take_controls(ctx: &egui::Context) -> Vec<(String, Rect)> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let log = d.get_temp_mut_or_default::<(u64, Vec<(String, Rect)>)>(controls_id());
        if log.0 == pass {
            std::mem::take(&mut log.1)
        } else {
            Vec::new()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_items_keep_the_ends_and_the_neighbours() {
        use PageItem::{Gap, Page};
        assert_eq!(page_items(0, 1, 7), vec![Page(0)]);
        assert_eq!(page_items(2, 5, 7), (0..5).map(Page).collect::<Vec<_>>());
        assert_eq!(
            page_items(0, 20, 7),
            vec![Page(0), Page(1), Page(2), Page(3), Page(4), Gap, Page(19)]
        );
        assert_eq!(
            page_items(10, 20, 7),
            vec![Page(0), Gap, Page(9), Page(10), Page(11), Gap, Page(19)]
        );
        assert_eq!(
            page_items(19, 20, 7),
            vec![
                Page(0),
                Gap,
                Page(15),
                Page(16),
                Page(17),
                Page(18),
                Page(19)
            ]
        );
        for pages in 1..40 {
            for page in 0..pages {
                let v = page_items(page, pages, 7);
                assert!(v.len() <= 7, "{page}/{pages}: {v:?}");
                assert!(v.contains(&Page(page)), "{page}/{pages}: {v:?}");
                assert_eq!(v.first(), Some(&Page(0)));
                assert_eq!(v.last(), Some(&Page(pages - 1)));
            }
        }
    }
}
