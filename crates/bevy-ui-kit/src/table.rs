//! G12 unit O2, the body of the data view: columns, width solving, cells, the header and the glyphs the toolbar and the pager share.
//!
//! The list model is `bevy_ui_core::datalist` (search, filter, sort, pages, selection by key). This file is the pure geometry and
//! painting the data view (`data_view`) draws rows with:
//!
//! - [`Column`] is what a page declares: id, title, width range, grow factor, priority (a higher number stays longest when the width
//!   shrinks), alignment, sortable and the [`CellKind`].
//! - [`solve_columns`] splits a width between the columns: every shown column gets its minimum, the rest goes by `grow` up to each
//!   maximum, and when the minimums do not fit the lowest priority column is hidden first (the first column, the row's title, is never
//!   hidden). Under [`NARROW_W`] the rows become two-line cards ([`card_layout`]).
//! - [`Cell`] is what a row gives for a column ([`TableRow::cell`]); [`paint_cell`] draws one, with the search highlight ranges, an
//!   ellipsis when it does not fit (a middle one for an id) and the status glyph next to a status label so colour is never the only cue.
//! - [`relative_time`] and [`absolute_time`] are pure: "3 min ago", "yesterday", "Nov 12", with the absolute time for the tooltip.
//! - [`Glyph`] and [`paint_glyph`] are stroke glyphs (chevrons, search, close, filter, refresh, more, check), drawn with lines so they
//!   never depend on a font having them.
//!
//! Colours come only from the tokens; text sizes only from the theme helpers (`theme::font_px`, `semibold_px`, `scaled_mono`).

use std::ops::Range;

use crate::egui::{self, Color32, FontId, Pos2, Rect, Stroke, Vec2};
use bevy_ui_core::datalist::{ColId, Dir, Row, fold};
use bevy_ui_core::status::{ColorRole, Status, StatusGlyph};
use bevy_ui_core::tokens::{Rgb, SPACING, Tokens, type_scale};

/// Under this width the rows are two-line cards (spec B2).
pub const NARROW_W: f32 = 640.0;
/// The leading selection column (the checkbox) and the trailing row actions column.
pub const CHECK_COL_W: f32 = SPACING[6];
pub const ACTION_COL_W: f32 = SPACING[6];
/// The horizontal padding inside a cell, each side.
pub const CELL_PAD: f32 = SPACING[2];
/// The checkbox's mark.
pub const CHECK_MARK: f32 = 16.0;

/// Row density (spec B1 names two; the brief asks for three).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Density {
    Compact,
    #[default]
    Comfortable,
    Spacious,
}

impl Density {
    pub const ALL: [Density; 3] = [Density::Compact, Density::Comfortable, Density::Spacious];

    /// The row height at text scale 1.
    pub const fn base_px(self) -> f32 {
        match self {
            Density::Compact => 28.0,
            Density::Comfortable => 36.0,
            Density::Spacious => 44.0,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Density::Compact => "Compact",
            Density::Comfortable => "Comfortable",
            Density::Spacious => "Spacious",
        }
    }
}

/// The height of a row in `density` on `ctx`: the density's height grown with the text scale, and never less than the body line plus
/// 8 px (a large skin font must not clip). Whole pixels.
pub fn row_height(ctx: &egui::Context, density: Density) -> f32 {
    let body = crate::theme::text_px(ctx, type_scale::BODY);
    crate::theme::scaled_len(ctx, density.base_px())
        .max((body * 1.35 + SPACING[1]).ceil())
        .round()
}

/// The height of a two-line card at `density`: the title line, the subtitle line, 8 px above and below and 4 between, at least the
/// 44 px touch target (cards are for narrow, touch-sized windows).
pub fn card_height(ctx: &egui::Context, density: Density) -> f32 {
    let body = crate::theme::text_px(ctx, type_scale::BODY) * 1.35;
    let cap = crate::theme::text_px(ctx, type_scale::CAPTION) * 1.35;
    let extra = match density {
        Density::Compact => 0.0,
        Density::Comfortable => SPACING[0],
        Density::Spacious => SPACING[1],
    };
    (body + cap + SPACING[0] + 2.0 * SPACING[1] + extra)
        .max(crate::button::TOUCH_TARGET)
        .ceil()
}

/// Where a cell's content sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

/// What a column holds. It chooses the default alignment and widths, the header's alignment and how a card shows the cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CellKind {
    Text,
    /// A monospace id: middle-truncated, a click copies it.
    MonoId,
    /// A `scene::status::Status`: glyph plus label in the status colour.
    Status,
    /// A time: "3 min ago", with the absolute time as a tooltip.
    RelativeTime,
    /// Initials in a disc, then the name.
    Avatar,
    /// A bar plus "2 of 4".
    Progress,
    /// Right aligned figures.
    Number,
    /// Painted by the page (`Cell::Custom`).
    Custom,
}

/// One column a page declares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    pub id: ColId,
    pub title: &'static str,
    pub min_w: f32,
    pub max_w: f32,
    /// How much of the spare width this column takes, relative to the others (0: none).
    pub grow: f32,
    /// A higher number stays longest when the width shrinks. The first column is never hidden.
    pub priority: u8,
    pub align: Align,
    pub sortable: bool,
    pub kind: CellKind,
}

impl Column {
    /// A column with the defaults of its kind.
    pub fn new(id: ColId, title: &'static str, kind: CellKind) -> Self {
        let (min_w, max_w, grow, align) = match kind {
            CellKind::Text => (120.0, 640.0, 2.0, Align::Start),
            CellKind::MonoId => (112.0, 200.0, 0.5, Align::Start),
            CellKind::Status => (128.0, 168.0, 0.0, Align::Start),
            CellKind::RelativeTime => (112.0, 144.0, 0.0, Align::Start),
            CellKind::Avatar => (136.0, 240.0, 1.0, Align::Start),
            CellKind::Progress => (120.0, 200.0, 0.5, Align::Start),
            CellKind::Number => (80.0, 120.0, 0.0, Align::End),
            CellKind::Custom => (96.0, 320.0, 1.0, Align::Start),
        };
        Column {
            id,
            title,
            min_w,
            max_w,
            grow,
            priority: 5,
            align,
            sortable: true,
            kind,
        }
    }
    pub fn min(mut self, w: f32) -> Self {
        self.min_w = w;
        self.max_w = self.max_w.max(w);
        self
    }
    pub fn max(mut self, w: f32) -> Self {
        self.max_w = w.max(self.min_w);
        self
    }
    pub fn grow(mut self, g: f32) -> Self {
        self.grow = g.max(0.0);
        self
    }
    pub fn priority(mut self, p: u8) -> Self {
        self.priority = p;
        self
    }
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    pub fn sortable(mut self, s: bool) -> Self {
        self.sortable = s;
        self
    }
}

/// A column the solver placed: its index in the page's list, and `x` and `w` from the left edge of the data area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub index: usize,
    pub id: ColId,
    pub x: f32,
    pub w: f32,
}

/// What `solve_columns` decided.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Solved {
    pub cols: Vec<Placed>,
    /// Columns left out, in the order they were dropped.
    pub hidden: Vec<ColId>,
    /// The width is under `NARROW_W`: draw cards.
    pub cards: bool,
    /// Even the first column alone is wider than the room (its minimum is cut to the width).
    pub squeezed: bool,
}

impl Solved {
    pub fn shown_ids(&self) -> Vec<ColId> {
        self.cols.iter().map(|c| c.id).collect()
    }
}

/// Split `width` between `cols` (see the module doc). Pure.
pub fn solve_columns(cols: &[Column], width: f32) -> Solved {
    let n = cols.len();
    let width = width.max(0.0);
    let mut out = Solved {
        cards: width < NARROW_W,
        ..Solved::default()
    };
    if n == 0 {
        return out;
    }
    let mut shown = vec![true; n];
    loop {
        let need: f32 = (0..n).filter(|i| shown[*i]).map(|i| cols[i].min_w).sum();
        let count = shown.iter().filter(|s| **s).count();
        if need <= width || count <= 1 {
            break;
        }
        // The lowest priority goes first; on a tie the rightmost. Column 0 (the title) is never a victim.
        let victim = (1..n)
            .filter(|i| shown[*i])
            .min_by(|a, b| cols[*a].priority.cmp(&cols[*b].priority).then(b.cmp(a)));
        match victim {
            Some(v) => {
                shown[v] = false;
                out.hidden.push(cols[v].id);
            }
            None => break,
        }
    }
    let idx: Vec<usize> = (0..n).filter(|i| shown[*i]).collect();
    let mut w: Vec<f32> = idx.iter().map(|i| cols[*i].min_w).collect();
    let need: f32 = w.iter().sum();
    if need > width {
        // One column left and it does not fit: it takes the width.
        out.squeezed = true;
        if let Some(first) = w.first_mut() {
            *first = width;
        }
    } else {
        let mut extra = width - need;
        // Grow by weight, capped at each maximum; what a capped column cannot take goes round again.
        for _ in 0..8 {
            let growers: Vec<usize> = (0..idx.len())
                .filter(|k| cols[idx[*k]].grow > 0.0 && w[*k] < cols[idx[*k]].max_w - 0.01)
                .collect();
            let total: f32 = growers.iter().map(|k| cols[idx[*k]].grow).sum();
            if extra <= 0.01 || total <= 0.0 {
                break;
            }
            let mut used = 0.0;
            for k in growers {
                let c = &cols[idx[k]];
                let add = (extra * c.grow / total).min(c.max_w - w[k]);
                w[k] += add;
                used += add;
            }
            extra -= used;
            if used <= 0.01 {
                break;
            }
        }
        // Every column is at its maximum and room is left: the widest grower takes it, so the header and the rows reach the edge.
        if extra > 0.01 {
            let k = (0..idx.len())
                .max_by(|a, b| {
                    cols[idx[*a]]
                        .grow
                        .total_cmp(&cols[idx[*b]].grow)
                        .then(b.cmp(a))
                })
                .unwrap_or(0);
            w[k] += extra;
        }
    }
    let mut x = 0.0;
    for (k, i) in idx.iter().enumerate() {
        out.cols.push(Placed {
            index: *i,
            id: cols[*i].id,
            x,
            w: w[k],
        });
        x += w[k];
    }
    out
}

/// The cells of a two-line card: the title (the first column), the status column when there is one, and the two other columns of
/// highest priority for the subtitle line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardLayout {
    pub title: usize,
    pub status: Option<usize>,
    pub subtitle: Vec<usize>,
}

pub fn card_layout(cols: &[Column]) -> CardLayout {
    let status = (1..cols.len()).find(|i| cols[*i].kind == CellKind::Status);
    let mut rest: Vec<usize> = (1..cols.len()).filter(|i| Some(*i) != status).collect();
    // Highest priority first; on a tie the leftmost.
    rest.sort_by(|a, b| cols[*b].priority.cmp(&cols[*a].priority).then(a.cmp(b)));
    rest.truncate(2);
    CardLayout {
        title: 0,
        status,
        subtitle: rest,
    }
}

/// What a row shows in one column.
pub enum Cell {
    Text(String),
    MonoId(String),
    Status(Status),
    /// Milliseconds since the epoch; `None` draws an en space of nothing (a dash is a value, a blank is "not known").
    Time(Option<i64>),
    /// A person's name; the initials are derived.
    Avatar(String),
    Progress {
        done: u32,
        total: u32,
    },
    /// Already formatted ("$1.20", "1,284").
    Number(String),
    /// A page's own painting. `text` is what a reader hears and what a card and the search highlight use.
    Custom {
        text: String,
        paint: Box<dyn Fn(&egui::Painter, Rect, &Tokens)>,
    },
    Empty,
}

impl std::fmt::Debug for Cell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cell({:?})", self.text(0))
    }
}

impl Cell {
    /// The cell as plain text (the accessible name of the cell, the card's subtitle part).
    pub fn text(&self, now_ms: i64) -> String {
        match self {
            Cell::Text(s) | Cell::MonoId(s) | Cell::Avatar(s) | Cell::Number(s) => s.clone(),
            Cell::Status(s) => s.label().to_string(),
            Cell::Time(Some(t)) => relative_time(now_ms, *t),
            Cell::Time(None) | Cell::Empty => String::new(),
            Cell::Progress { done, total } => format!("{done} of {total}"),
            Cell::Custom { text, .. } => text.clone(),
        }
    }
}

/// What a page's rows give the table: the list model's `Row`, plus a cell per column.
pub trait TableRow: Row {
    fn cell(&self, col: ColId) -> Cell;
}

// ---------------------------------------------------------------------------------------------------------------------
// Time
// ---------------------------------------------------------------------------------------------------------------------

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const DAY_MS: i64 = 86_400_000;

/// (year, month 1..=12, day 1..=31) of a day count since 1970-01-01 (the proleptic Gregorian calendar).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// "Nov 12" of `ms` (UTC), with the year when it is not `year_of_now`.
fn short_date(ms: i64, year_of_now: i64) -> String {
    let (y, m, d) = civil(ms.div_euclid(DAY_MS));
    if y == year_of_now {
        format!("{} {d}", MONTHS[(m - 1) as usize])
    } else {
        format!("{} {d}, {y}", MONTHS[(m - 1) as usize])
    }
}

/// How long ago `then_ms` was at `now_ms`, in the words a list shows: "just now", "3 min ago", "5 h ago" (the same day), "yesterday",
/// "Nov 12" (this year), "Nov 12, 2025". A time ahead of now reads "in 3 min", "in 5 h", then the date. Days are UTC days.
pub fn relative_time(now_ms: i64, then_ms: i64) -> String {
    let diff = now_ms - then_ms;
    let (now_day, then_day) = (now_ms.div_euclid(DAY_MS), then_ms.div_euclid(DAY_MS));
    let year = civil(now_day).0;
    let ahead = diff < 0;
    let a = diff.unsigned_abs();
    if a < 60_000 {
        return if ahead { "in a moment" } else { "just now" }.to_string();
    }
    if a < 3_600_000 {
        let m = a / 60_000;
        return if ahead {
            format!("in {m} min")
        } else {
            format!("{m} min ago")
        };
    }
    if now_day == then_day {
        let h = a / 3_600_000;
        return if ahead {
            format!("in {h} h")
        } else {
            format!("{h} h ago")
        };
    }
    if !ahead && now_day - then_day == 1 {
        return "yesterday".to_string();
    }
    if ahead && then_day - now_day == 1 {
        return "tomorrow".to_string();
    }
    short_date(then_ms, year)
}

/// "Nov 12, 2026, 14:03 UTC": the tooltip of a relative time.
pub fn absolute_time(ms: i64) -> String {
    let (y, m, d) = civil(ms.div_euclid(DAY_MS));
    let in_day = ms.rem_euclid(DAY_MS) / 60_000;
    format!(
        "{} {d}, {y}, {:02}:{:02} UTC",
        MONTHS[(m - 1) as usize],
        in_day / 60,
        in_day % 60
    )
}

// ---------------------------------------------------------------------------------------------------------------------
// Glyphs
// ---------------------------------------------------------------------------------------------------------------------

/// The stroke glyphs of the data view, drawn in a square box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glyph {
    ChevronUp,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    /// To the first page: a bar and a left chevron.
    First,
    /// To the last page.
    Last,
    Search,
    Close,
    Filter,
    Refresh,
    More,
    Check,
    /// The header checkbox when some of the page is selected.
    Minus,
    /// Three lines of different spacing.
    Density,
    Sort,
}

/// The icon of a data view glyph (`icons`: one font, one weight; the strokes this module used to draw are gone).
pub fn icon_of(g: Glyph) -> crate::icons::Icon {
    use crate::icons::Icon;
    match g {
        Glyph::ChevronUp => Icon::CaretUp,
        Glyph::ChevronDown => Icon::CaretDown,
        Glyph::ChevronLeft => Icon::CaretLeft,
        Glyph::ChevronRight => Icon::CaretRight,
        Glyph::First => Icon::First,
        Glyph::Last => Icon::Last,
        Glyph::Search => Icon::Search,
        Glyph::Close => Icon::Close,
        Glyph::Filter => Icon::Funnel,
        Glyph::Refresh => Icon::Refresh,
        Glyph::More => Icon::Dots,
        Glyph::Check => Icon::Check,
        Glyph::Minus => Icon::Minus,
        Glyph::Density => Icon::Rows,
        Glyph::Sort => Icon::Sort,
    }
}

/// Paint `g` centred on `c` in a box `size` points square: the glyph's ink is 15/16 of the box (the title bar's icon cells, 15 px of ink
/// in a 16 px box), as the controls table says; the carets, close and check marks are smaller marks and take half of the box.
pub fn paint_glyph(p: &egui::Painter, c: Pos2, size: f32, g: Glyph, color: Color32) {
    let ink = match g {
        Glyph::ChevronUp | Glyph::ChevronDown | Glyph::ChevronLeft | Glyph::ChevronRight => {
            size * 0.55
        }
        Glyph::Close | Glyph::Check | Glyph::Minus | Glyph::More => size * 0.6,
        _ => size * 15.0 / 16.0,
    };
    let icon = icon_of(g);
    crate::icons::paint_fixed(p, icon, c, crate::icons::em_for_ink(icon, ink), color);
}

/// The token of a status's colour role.
pub fn role_color(t: &Tokens, role: ColorRole) -> Rgb {
    match role {
        ColorRole::Done => t.done,
        ColorRole::Working => t.working,
        ColorRole::Blocked => t.blocked,
        ColorRole::Idle => t.idle,
    }
}

/// The ink of a status label on `ground`: the role's colour, darkened or lightened towards the text colour until it reads at 4.5:1
/// (the state tokens are tuned as graphics, 3:1, and small text needs more).
pub fn status_ink(t: &Tokens, status: Status, ground: Rgb) -> Rgb {
    let base = role_color(t, status.color_role());
    let mut c = base;
    for step in 0..=10 {
        if bevy_ui_core::tokens::contrast(c, ground) >= 4.5 {
            return c;
        }
        c = crate::button::lerp(base, t.text, step as f32 / 10.0);
    }
    t.text
}

/// Paint the glyph of a status (the shape that goes with its colour) centred on `c`, `size` points.
pub fn paint_status_glyph(p: &egui::Painter, c: Pos2, size: f32, g: StatusGlyph, color: Color32) {
    let k = size / 12.0;
    let s = Stroke::new((1.4 * k).max(1.0), color);
    let v = |x: f32, y: f32| c + Vec2::new(x * k, y * k);
    match g {
        StatusGlyph::Dot => {
            p.circle_filled(c, 3.5 * k, color);
        }
        StatusGlyph::Check => {
            p.circle_stroke(c, 5.5 * k, s);
            p.line_segment([v(-2.5, 0.2), v(-0.7, 2.2)], s);
            p.line_segment([v(-0.7, 2.2), v(2.8, -2.0)], s);
        }
        StatusGlyph::Cross => {
            p.circle_stroke(c, 5.5 * k, s);
            p.line_segment([v(-2.2, -2.2), v(2.2, 2.2)], s);
            p.line_segment([v(-2.2, 2.2), v(2.2, -2.2)], s);
        }
        StatusGlyph::Clock => {
            p.circle_stroke(c, 5.5 * k, s);
            p.line_segment([v(0.0, 0.0), v(0.0, -3.2)], s);
            p.line_segment([v(0.0, 0.0), v(2.4, 1.2)], s);
        }
        StatusGlyph::Pause => {
            p.circle_stroke(c, 5.5 * k, s);
            p.line_segment([v(-1.4, -2.4), v(-1.4, 2.4)], s);
            p.line_segment([v(1.4, -2.4), v(1.4, 2.4)], s);
        }
        StatusGlyph::Alert => {
            let tri = vec![v(0.0, -5.5), v(5.5, 4.5), v(-5.5, 4.5), v(0.0, -5.5)];
            p.add(egui::Shape::line(tri, s));
            p.line_segment([v(0.0, -1.8), v(0.0, 1.2)], s);
            p.circle_filled(v(0.0, 3.0), 0.8 * k, color);
        }
        StatusGlyph::Spinner => {
            // A still, three-quarter ring: a list row does not spin (it would move under every row of a long list).
            let r = 5.0 * k;
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = i as f32 / 16.0 * 1.5 * std::f32::consts::PI;
                    c + Vec2::new(a.cos() * r, a.sin() * r)
                })
                .collect();
            p.add(egui::Shape::line(pts, s));
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Text and cells
// ---------------------------------------------------------------------------------------------------------------------

/// The char ranges of `text` that match the free-text words of a search `query` (quoted phrases kept whole; `field:value` tokens and
/// `-negated` terms are not highlighted). Case and accent insensitive, through `datalist::fold`. Sorted and merged.
pub fn highlight_ranges(text: &str, query: &str) -> Vec<Range<usize>> {
    let words = free_terms(query);
    if words.is_empty() || text.is_empty() {
        return Vec::new();
    }
    let hay: Vec<char> = fold(text).chars().collect();
    let mut out: Vec<Range<usize>> = Vec::new();
    for w in words {
        let needle: Vec<char> = w.chars().collect();
        if needle.is_empty() || needle.len() > hay.len() {
            continue;
        }
        let mut i = 0;
        while i + needle.len() <= hay.len() {
            if hay[i..i + needle.len()] == needle[..] {
                out.push(i..i + needle.len());
                i += needle.len();
            } else {
                i += 1;
            }
        }
    }
    out.sort_by_key(|r| (r.start, r.end));
    let mut merged: Vec<Range<usize>> = Vec::new();
    for r in out {
        match merged.last_mut() {
            Some(l) if r.start <= l.end => l.end = l.end.max(r.end),
            _ => merged.push(r),
        }
    }
    merged
}

/// The free words and phrases of a query, folded.
fn free_terms(query: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = query.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        let neg = c == '-';
        if neg {
            chars.next();
        }
        let mut tok = String::new();
        if chars.peek() == Some(&'"') {
            chars.next();
            for ch in chars.by_ref() {
                if ch == '"' {
                    break;
                }
                tok.push(ch);
            }
        } else {
            while let Some(&ch) = chars.peek() {
                if ch.is_whitespace() {
                    break;
                }
                tok.push(ch);
                chars.next();
            }
        }
        if !neg && !tok.contains(':') && !tok.trim().is_empty() {
            out.push(fold(tok.trim()));
        }
    }
    out
}

/// `text` cut to fit `max_w` in `font`: an ellipsis at the end, or (`middle`) in the middle keeping the last four characters (an id
/// reads by its ends). Returns the text and whether it was cut.
pub fn fit_text(
    p: &egui::Painter,
    text: &str,
    font: &FontId,
    max_w: f32,
    middle: bool,
) -> (String, bool) {
    let width = |s: &str| {
        p.layout_no_wrap(s.to_string(), font.clone(), Color32::PLACEHOLDER)
            .size()
            .x
    };
    if width(text) <= max_w {
        return (text.to_string(), false);
    }
    let chars: Vec<char> = text.chars().collect();
    let make = |n: usize| -> String {
        if middle && n > 6 {
            let tail = 4.min(chars.len());
            let head = n.saturating_sub(tail);
            let mut s: String = chars[..head].iter().collect();
            s.push('\u{2026}');
            s.extend(&chars[chars.len() - tail..]);
            s
        } else {
            let mut s: String = chars[..n].iter().collect();
            s.push('\u{2026}');
            s
        }
    };
    // The longest prefix count whose cut text fits.
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if width(&make(mid)) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    (make(lo), true)
}

/// What painting a cell did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Painted {
    /// The rect the text took (an empty rect for a cell with no text).
    pub text_rect: Option<Rect>,
    /// The text was cut with an ellipsis.
    pub cut: bool,
    /// Highlight boxes drawn behind matched text.
    pub highlights: usize,
}

/// What a cell is drawn with.
pub struct CellStyle<'a> {
    pub align: Align,
    /// The row's ground (selected or not), for the status ink's contrast.
    pub ground: Rgb,
    pub ink: Rgb,
    pub dim: Rgb,
    pub now_ms: i64,
    pub query: &'a str,
    /// The row is the card's subtitle line (caption size, dim).
    pub small: bool,
}

fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Paint `text` in `rect` (vertically centred), cut to fit, with highlight boxes over the query's matches. Returns what it did.
#[allow(clippy::too_many_arguments)] // painter, rect, text, font, ink, align, tokens and the query are all one call
pub fn paint_text(
    p: &egui::Painter,
    rect: Rect,
    text: &str,
    font: &FontId,
    ink: Rgb,
    align: Align,
    t: &Tokens,
    query: &str,
    middle: bool,
) -> Painted {
    if text.is_empty() || rect.width() <= 1.0 {
        return Painted::default();
    }
    let (shown, cut) = fit_text(p, text, font, rect.width(), middle);
    let galley = p.layout_no_wrap(shown.clone(), font.clone(), rgb(ink));
    let size = galley.size();
    let x = match align {
        Align::Start => rect.left(),
        Align::Center => rect.center().x - size.x / 2.0,
        Align::End => rect.right() - size.x,
    };
    let pos = Pos2::new(x, rect.center().y - size.y / 2.0);
    let mut out = Painted {
        text_rect: Some(Rect::from_min_size(pos, size)),
        cut,
        highlights: 0,
    };
    if !query.trim().is_empty() {
        // Highlights index the shown text; a cut text keeps its prefix, so matches inside the prefix still line up.
        let ranges = highlight_ranges(&shown, query);
        let fill = crate::button::lerp(t.card, t.accent, 0.28);
        for r in ranges {
            let a = galley.pos_from_cursor(egui::text::CCursor::new(r.start));
            let b = galley.pos_from_cursor(egui::text::CCursor::new(r.end));
            let hl = Rect::from_min_max(
                Pos2::new(pos.x + a.min.x - 1.0, pos.y),
                Pos2::new(pos.x + b.min.x + 1.0, pos.y + size.y),
            );
            p.rect_filled(hl, 3.0, rgb(fill));
            out.highlights += 1;
        }
    }
    p.galley(pos, galley, rgb(ink));
    out
}

/// Initials of a name: the first letters of the first and last words ("Ada Lovelace" is "AL"; "ada" is "A").
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let first = |w: &str| {
        w.chars()
            .next()
            .map(|c| c.to_uppercase().collect::<String>())
    };
    match words.as_slice() {
        [] => String::new(),
        [one] => first(one).unwrap_or_default(),
        [a, .., b] => format!(
            "{}{}",
            first(a).unwrap_or_default(),
            first(b).unwrap_or_default()
        ),
    }
}

/// Paint one cell into `rect` (the cell's full rect; the padding is applied here).
pub fn paint_cell(
    p: &egui::Painter,
    rect: Rect,
    cell: &Cell,
    t: &Tokens,
    st: &CellStyle,
) -> Painted {
    let ctx = p.ctx().clone();
    let inner = rect.shrink2(Vec2::new(CELL_PAD, 0.0));
    let step = if st.small {
        type_scale::CAPTION
    } else {
        type_scale::BODY
    };
    let font = crate::theme::font_px(&ctx, step);
    let ink = if st.small { st.dim } else { st.ink };
    match cell {
        Cell::Empty | Cell::Time(None) => Painted::default(),
        Cell::Text(s) => paint_text(p, inner, s, &font, ink, st.align, t, st.query, false),
        Cell::Number(s) => paint_text(p, inner, s, &font, ink, st.align, t, st.query, false),
        Cell::MonoId(s) => {
            let mono = crate::theme::scaled_mono(&ctx, step - 1.0);
            paint_text(p, inner, s, &mono, st.dim, st.align, t, st.query, true)
        }
        Cell::Time(Some(ms)) => {
            let s = relative_time(st.now_ms, *ms);
            paint_text(p, inner, &s, &font, st.dim, st.align, t, "", false)
        }
        Cell::Status(s) => {
            let glyph = crate::theme::scaled_len(&ctx, 12.0);
            let col = status_ink(t, *s, st.ground);
            let gx = inner.left() + glyph / 2.0;
            paint_status_glyph(
                p,
                Pos2::new(gx, inner.center().y),
                glyph,
                s.glyph_hint(),
                rgb(col),
            );
            let text_rect = Rect::from_min_max(
                Pos2::new(inner.left() + glyph + SPACING[1] - 2.0, inner.top()),
                inner.max,
            );
            paint_text(
                p,
                text_rect,
                s.label(),
                &font,
                col,
                Align::Start,
                t,
                st.query,
                false,
            )
        }
        Cell::Avatar(name) => {
            let d = crate::theme::scaled_len(&ctx, 20.0).min(inner.height());
            let c = Pos2::new(inner.left() + d / 2.0, inner.center().y);
            let disc = crate::button::lerp(t.card, t.accent, 0.22);
            p.circle_filled(c, d / 2.0, rgb(disc));
            let ink_on_disc = if bevy_ui_core::tokens::contrast(t.text, disc) >= 4.5 {
                t.text
            } else {
                crate::button::ink_on(disc)
            };
            let small = crate::theme::semibold_px(&ctx, type_scale::MICRO);
            let g = p.layout_no_wrap(initials(name), small, rgb(ink_on_disc));
            p.galley(c - g.size() / 2.0, g, rgb(ink_on_disc));
            let text_rect = Rect::from_min_max(
                Pos2::new(inner.left() + d + SPACING[1], inner.top()),
                inner.max,
            );
            paint_text(
                p,
                text_rect,
                name,
                &font,
                ink,
                Align::Start,
                t,
                st.query,
                false,
            )
        }
        Cell::Progress { done, total } => {
            let label = format!("{done} of {total}");
            let lw = p
                .layout_no_wrap(label.clone(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x;
            let bar_w = (inner.width() - lw - SPACING[1]).max(0.0);
            if bar_w >= 24.0 {
                let bar = Rect::from_min_size(
                    Pos2::new(inner.left(), inner.center().y - 2.0),
                    Vec2::new(bar_w, 4.0),
                );
                p.rect_filled(bar, 2.0, rgb(t.segment));
                let k = if *total == 0 {
                    0.0
                } else {
                    (*done as f32 / *total as f32).clamp(0.0, 1.0)
                };
                if k > 0.0 {
                    let fill = Rect::from_min_size(bar.min, Vec2::new(bar_w * k, 4.0));
                    p.rect_filled(fill, 2.0, rgb(t.accent));
                }
                let text_rect =
                    Rect::from_min_max(Pos2::new(bar.right() + SPACING[1], inner.top()), inner.max);
                paint_text(
                    p,
                    text_rect,
                    &label,
                    &font,
                    st.dim,
                    Align::Start,
                    t,
                    "",
                    false,
                )
            } else {
                paint_text(p, inner, &label, &font, st.dim, st.align, t, "", false)
            }
        }
        Cell::Custom { paint, .. } => {
            paint(p, inner, t);
            Painted {
                text_rect: Some(inner),
                cut: false,
                highlights: 0,
            }
        }
    }
}

/// The direction glyph a header shows for a column, and its place in a multi-key sort (1 based; `None` when not sorted).
pub fn sort_state(sort: &[(ColId, Dir)], col: ColId) -> Option<(Dir, usize)> {
    sort.iter()
        .position(|(c, _)| *c == col)
        .map(|i| (sort[i].1, i + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jobs() -> Vec<Column> {
        vec![
            Column::new("title", "Title", CellKind::Text).priority(10),
            Column::new("status", "Status", CellKind::Status).priority(9),
            Column::new("id", "Id", CellKind::MonoId).priority(4),
            Column::new("owner", "Owner", CellKind::Avatar).priority(6),
            Column::new("host", "Host", CellKind::Text)
                .min(96.0)
                .max(200.0)
                .grow(0.5)
                .priority(3),
            Column::new("started", "Started", CellKind::RelativeTime).priority(7),
            Column::new("cost", "Cost", CellKind::Number).priority(2),
        ]
    }

    #[test]
    fn columns_fill_the_width_and_hide_by_priority() {
        let cols = jobs();
        let at = |w: f32| solve_columns(&cols, w);
        let wide = at(1280.0);
        assert!(wide.hidden.is_empty(), "{:?}", wide.hidden);
        assert!(!wide.cards);
        let sum: f32 = wide.cols.iter().map(|c| c.w).sum();
        assert!((sum - 1280.0).abs() < 0.5, "fills the row: {sum}");
        for c in &wide.cols {
            assert!(c.w + 0.01 >= cols[c.index].min_w);
        }
        // 800: the sum of minimums is 120+128+112+136+96+112+80 = 784, all fit.
        let mid = at(800.0);
        assert!(mid.hidden.is_empty(), "{:?}", mid.hidden);
        // 640: cost (2) then host (3) go.
        let small = at(640.0);
        assert_eq!(small.hidden, vec!["cost", "host"]);
        assert!(!small.cards, "640 is not narrow");
        // 390: cards, and only what fits: title and status (and the next by priority while it fits).
        let phone = at(390.0);
        assert!(phone.cards);
        assert_eq!(phone.shown_ids(), vec!["title", "status", "started"]);
        // The title is never hidden, even at 50 px.
        let tiny = at(50.0);
        assert_eq!(tiny.shown_ids(), vec!["title"]);
        assert!(tiny.squeezed);
        // Placed columns never overlap and run left to right.
        for s in [&wide, &mid, &small, &phone] {
            for pair in s.cols.windows(2) {
                assert!((pair[0].x + pair[0].w - pair[1].x).abs() < 0.01);
            }
        }
    }

    #[test]
    fn a_card_has_the_title_the_status_and_the_two_highest_others() {
        let c = card_layout(&jobs());
        assert_eq!(c.title, 0);
        assert_eq!(c.status, Some(1));
        assert_eq!(c.subtitle, vec![5, 3], "started (7) then owner (6)");
    }

    #[test]
    fn relative_time_reads_like_a_person() {
        // 2026-11-28 15:00 UTC.
        let now = 1_795_878_000_000i64;
        assert_eq!(absolute_time(now), "Nov 28, 2026, 15:00 UTC");
        let min = 60_000;
        let hour = 60 * min;
        let cases = [
            (now - 10_000, "just now"),
            (now - 3 * min, "3 min ago"),
            (now - 59 * min, "59 min ago"),
            (now - 5 * hour, "5 h ago"),
            (now - 15 * hour, "15 h ago"),
            (now - 16 * hour, "yesterday"),
            (now - 30 * hour, "yesterday"),
            (now - 50 * hour, "Nov 26"),
            (now - 16 * 86_400_000, "Nov 12"),
            (now - 400 * 86_400_000, "Oct 24, 2025"),
            (now + 3 * min, "in 3 min"),
            (now + 2 * hour, "in 2 h"),
            (now + 10 * hour, "tomorrow"),
        ];
        for (then, want) in cases {
            assert_eq!(relative_time(now, then), want, "{}", absolute_time(then));
        }
    }

    #[test]
    fn highlights_find_free_words_only() {
        assert_eq!(highlight_ranges("Build failed on box", "fail"), vec![6..10]);
        assert_eq!(highlight_ranges("Café cafe", "CAFE"), vec![0..4, 5..9]);
        assert!(highlight_ranges("status failed", "status:failed").is_empty());
        assert!(highlight_ranges("cancelled", "-cancelled").is_empty());
        assert_eq!(highlight_ranges("a b c", "\"b c\""), vec![2..5]);
        assert_eq!(highlight_ranges("aaaa", "aa"), vec![0..4]);
    }

    #[test]
    fn initials_of_names() {
        assert_eq!(initials("Ada Lovelace"), "AL");
        assert_eq!(initials("grace"), "G");
        assert_eq!(initials("Jean Paul Sartre"), "JS");
        assert_eq!(initials(""), "");
    }

    #[test]
    fn sort_state_names_the_key_and_its_place() {
        let s = [("a", Dir::Asc), ("b", Dir::Desc)];
        assert_eq!(sort_state(&s, "b"), Some((Dir::Desc, 2)));
        assert_eq!(sort_state(&s, "c"), None);
    }
}
