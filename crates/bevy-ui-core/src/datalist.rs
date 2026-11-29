//! G12 unit O1: the pure list model behind every Orgs page (the "data view"). No egui, no IO, no clock.
//!
//! A page gives the model its items (anything that implements [`Row`]) and a [`ListState`]; [`apply`] searches, filters and sorts
//! them into a [`View`], [`paginate`] cuts one page out of the view, and the selection, keyboard and live-update rules are plain
//! functions of the state. The window draws what these say.
//!
//! Vocabulary reused from `fleet.rs` (filter, sort, group, "Save view"): a saved view is the query plus the sort, stored as JSON
//! and read back leniently ([`SavedView`]). `sidebar::natural_cmp` ("a2" before "a10") is the text order, extended here with
//! accent folding. Nothing in `fleet.rs` or `hosts.rs` is migrated by this unit.
//!
//! Search syntax, one box:
//! * several words are ANDed: `build failed`;
//! * `"exact phrase"` matches the words in that order;
//! * `field:value` matches the facet `field` (`status:failed owner:me`); a field the rows do not know matches nothing;
//! * a leading `-` negates a term (`-cancelled`, `-status:failed`);
//! * case and ASCII accents are ignored (`Cafe` finds `Café`).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------------------------------------------------

/// The name of a sortable column. A page owns the strings (`"created"`, `"status"`).
pub type ColId = &'static str;
/// The name of a filter facet or a `field:` search token.
pub type FacetId = &'static str;

/// What a row gives the list model.
pub trait Row {
    /// A key that is the same for the same thing across refreshes (a job id, never an index).
    fn key(&self) -> String;
    /// The text the search box looks through: id, title, owner, whatever a person would type.
    fn search_text(&self) -> String;
    /// The value this row has in a column.
    fn sort_value(&self, col: ColId) -> Value;
    /// The value this row has for a facet, or `None` when it has none.
    /// `f` is a `&str` because a `field:` search token names a facet at run time; ids a page defines are `FacetId`s.
    fn facet(&self, f: &str) -> Option<String>;
}

/// A sortable value. Kinds do not mix within a column in practice; if they do, the order is Text, Num, Time, Bool, then None.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Text(String),
    Num(f64),
    /// Milliseconds (or any monotone integer) since the epoch.
    Time(i64),
    Bool(bool),
    None,
}

impl Value {
    fn kind_rank(&self) -> u8 {
        match self {
            Value::Text(_) => 0,
            Value::Num(_) => 1,
            Value::Time(_) => 2,
            Value::Bool(_) => 3,
            Value::None => 4,
        }
    }

    fn cmp_present(&self, other: &Value) -> Ordering {
        match (self, other) {
            (Value::Text(a), Value::Text(b)) => natural_cmp_folded(a, b),
            (Value::Num(a), Value::Num(b)) => a.total_cmp(b),
            (Value::Time(a), Value::Time(b)) => a.cmp(b),
            (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
            (a, b) => a.kind_rank().cmp(&b.kind_rank()),
        }
    }
}

/// Fold one char: lower case, and the common Latin accents to their base letter.
fn fold_char(c: char) -> char {
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ğ' => 'g',
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => 'i',
        'ł' | 'ĺ' | 'ľ' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ŕ' | 'ř' => 'r',
        'ś' | 'š' | 'ş' => 's',
        'ť' | 'ţ' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        c => c,
    }
}

/// Lower case and accent folded. Every fold maps one char to one char, so byte offsets differ but char counts do not.
pub fn fold(s: &str) -> String {
    s.chars().map(fold_char).collect()
}

/// Case and accent insensitive text order with digit runs compared by value ("job-2" before "job-10"). Ties fall back to the
/// raw strings so the order is total.
pub fn natural_cmp_folded(a: &str, b: &str) -> Ordering {
    let (fa, fb) = (fold(a), fold(b));
    let (mut ia, mut ib) = (fa.chars().peekable(), fb.chars().peekable());
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(&c) = ia.peek().filter(|c| c.is_ascii_digit()) {
                    na.push(c);
                    ia.next();
                }
                let mut nb = String::new();
                while let Some(&c) = ib.peek().filter(|c| c.is_ascii_digit()) {
                    nb.push(c);
                    ib.next();
                }
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let o = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                let o = x.cmp(&y);
                if o != Ordering::Equal {
                    return o;
                }
                ia.next();
                ib.next();
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    Asc,
    Desc,
}

impl Dir {
    pub fn flip(self) -> Dir {
        match self {
            Dir::Asc => Dir::Desc,
            Dir::Desc => Dir::Asc,
        }
    }
}

/// How a filter compares a facet with its operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterOp {
    /// The facet equals the first operand (case and accent insensitive).
    Equals,
    /// The facet equals any operand.
    AnyOf,
    /// The facet equals none of the operands (a row with no facet passes).
    Not,
    /// The facet is a number inside `[lo, hi]`; operands are `lo` and `hi`, either may be empty for open ended.
    Range,
    /// Like `Range` but the operands and the facet are integers (times); kept apart so a time never goes through f64.
    TimeRange,
}

/// One filter: the facet, the operation and its operands.
pub type Filter = (FacetId, FilterOp, Vec<String>);

/// The page sizes the pager offers.
pub const PAGE_SIZES: [usize; 4] = [25, 50, 100, 200];
pub const DEFAULT_PAGE_SIZE: usize = 50;

/// The nearest allowed page size at or above `n` (the largest when `n` is bigger than all).
pub fn clamp_page_size(n: usize) -> usize {
    PAGE_SIZES
        .iter()
        .copied()
        .find(|s| *s >= n)
        .unwrap_or(PAGE_SIZES[PAGE_SIZES.len() - 1])
}

/// Everything a person set on a list. The rows are not in it.
#[derive(Debug, Clone, PartialEq)]
pub struct ListState {
    pub query: String,
    pub filters: Vec<Filter>,
    /// Multi key sort, first key first. Empty means source order.
    pub sort: Vec<(ColId, Dir)>,
    /// Zero based page index.
    pub page: usize,
    pub page_size: usize,
    pub selection: Selection,
    /// The row the keyboard is on, by key.
    pub focus: Option<String>,
    /// Where shift-range selection starts, by key.
    pub anchor: Option<String>,
    /// The key of the first row the window shows, so a refresh can keep the scroll position.
    pub scroll_anchor: Option<String>,
}

impl Default for ListState {
    fn default() -> Self {
        ListState {
            query: String::new(),
            filters: Vec::new(),
            sort: Vec::new(),
            page: 0,
            page_size: DEFAULT_PAGE_SIZE,
            selection: Selection::default(),
            focus: None,
            anchor: None,
            scroll_anchor: None,
        }
    }
}

impl ListState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the page size to an allowed value and go back to the first page.
    pub fn set_page_size(&mut self, n: usize) {
        self.page_size = clamp_page_size(n);
        self.page = 0;
    }

    /// Header click cycle: ascending, then descending, then off. Replaces the sort with this one column.
    pub fn cycle_sort(&mut self, col: ColId) {
        let next = match self.sort.first() {
            Some((c, Dir::Asc)) if *c == col => Some((col, Dir::Desc)),
            Some((c, Dir::Desc)) if *c == col => None,
            _ => Some((col, Dir::Asc)),
        };
        self.sort = next.into_iter().collect();
        self.page = 0;
    }

    /// Shift-click on a header: add the column as a further key, or flip it when it is already a key.
    pub fn add_sort(&mut self, col: ColId) {
        if let Some(k) = self.sort.iter_mut().find(|k| k.0 == col) {
            k.1 = k.1.flip();
        } else {
            self.sort.push((col, Dir::Asc));
        }
        self.page = 0;
    }

    /// The search text changed: back to page one.
    pub fn set_query(&mut self, q: &str) {
        if self.query != q {
            self.query = q.to_string();
            self.page = 0;
        }
    }

    /// Add or replace the filter on a facet.
    pub fn set_filter(&mut self, facet: FacetId, op: FilterOp, operands: Vec<String>) {
        self.filters.retain(|f| f.0 != facet);
        if !operands.is_empty() {
            self.filters.push((facet, op, operands));
        }
        self.page = 0;
    }

    pub fn clear_filters(&mut self) {
        self.filters.clear();
        self.page = 0;
    }

    /// No search, no filter, no sort, the first page at the default size: what "Clear" restores.
    pub fn is_default(&self) -> bool {
        self.query.is_empty()
            && self.filters.is_empty()
            && self.sort.is_empty()
            && self.page_size == DEFAULT_PAGE_SIZE
    }

    /// True when search or filters narrow the list.
    pub fn is_narrowed(&self) -> bool {
        !self.query.trim().is_empty() || !self.filters.is_empty()
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum Term {
    /// Free word or phrase, folded.
    Text(String),
    /// `field:value`, both folded.
    Field(String, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    negated: bool,
    term: Term,
}

/// Split a query into tokens. Quotes group words (`"a b"`), `-` negates, `field:value` addresses a facet (the value may be quoted).
fn parse_query(q: &str) -> Vec<Token> {
    let chars: Vec<char> = q.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        let negated = chars[i] == '-' && chars.get(i + 1).is_some_and(|c| !c.is_whitespace());
        if negated {
            i += 1;
        }
        // Read a word, honouring quotes anywhere in it (`owner:"Ann Lee"`).
        let mut word = String::new();
        let mut quoted_any = false;
        let mut in_quote = false;
        while i < chars.len() {
            let c = chars[i];
            if c == '"' {
                in_quote = !in_quote;
                quoted_any = true;
                i += 1;
                continue;
            }
            if c.is_whitespace() && !in_quote {
                break;
            }
            word.push(c);
            i += 1;
        }
        if word.is_empty() && !quoted_any {
            continue;
        }
        let term = match word.split_once(':') {
            Some((f, v)) if !f.is_empty() && !v.is_empty() && !f.contains(' ') => {
                Term::Field(fold(f), fold(v))
            }
            _ => Term::Text(fold(&word)),
        };
        if matches!(&term, Term::Text(t) if t.is_empty()) {
            continue;
        }
        out.push(Token { negated, term });
    }
    out
}

/// The char ranges (not byte ranges) of every match of `needle` in `hay`, both already folded. Non overlapping, left to right.
fn find_ranges(hay: &[char], needle: &[char]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    if needle.is_empty() || needle.len() > hay.len() {
        return out;
    }
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        if hay[i..i + needle.len()] == *needle {
            out.push(i..i + needle.len());
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

/// Does the row match the tokens? Also collects the char ranges to highlight in the folded search text.
fn match_row<T: Row>(
    row: &T,
    tokens: &[Token],
    text_chars: &[char],
    ranges: &mut Vec<Range<usize>>,
) -> bool {
    for t in tokens {
        let hit = match &t.term {
            Term::Text(w) => {
                let needle: Vec<char> = w.chars().collect();
                let found = find_ranges(text_chars, &needle);
                if !found.is_empty() && !t.negated {
                    ranges.extend(found.iter().cloned());
                }
                !found.is_empty()
            }
            Term::Field(f, v) => match row.facet(f) {
                Some(val) => fold(&val).contains(v.as_str()),
                None => false,
            },
        };
        if hit == t.negated {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// Filters
// ---------------------------------------------------------------------------------------------------------------------

fn filter_passes<T: Row>(row: &T, f: &Filter) -> bool {
    let (facet, op, operands) = f;
    let val = row.facet(facet);
    match op {
        FilterOp::Equals => match (&val, operands.first()) {
            (Some(v), Some(o)) => fold(v) == fold(o),
            _ => false,
        },
        FilterOp::AnyOf => match &val {
            Some(v) => {
                let fv = fold(v);
                operands.iter().any(|o| fold(o) == fv)
            }
            None => false,
        },
        FilterOp::Not => match &val {
            Some(v) => {
                let fv = fold(v);
                !operands.iter().any(|o| fold(o) == fv)
            }
            None => true,
        },
        FilterOp::Range => {
            let Some(n) = val.as_deref().and_then(|v| v.trim().parse::<f64>().ok()) else {
                return false;
            };
            let lo = operands.first().and_then(|s| s.trim().parse::<f64>().ok());
            let hi = operands.get(1).and_then(|s| s.trim().parse::<f64>().ok());
            lo.is_none_or(|l| n >= l) && hi.is_none_or(|h| n <= h)
        }
        FilterOp::TimeRange => {
            let Some(n) = val.as_deref().and_then(|v| v.trim().parse::<i64>().ok()) else {
                return false;
            };
            let lo = operands.first().and_then(|s| s.trim().parse::<i64>().ok());
            let hi = operands.get(1).and_then(|s| s.trim().parse::<i64>().ok());
            lo.is_none_or(|l| n >= l) && hi.is_none_or(|h| n <= h)
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------------------------------------------------

/// What `apply` produced: the matching rows as indexes into the item slice, in display order, plus highlight ranges.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    /// Indexes into the `items` slice given to `apply`, in display order.
    pub order: Vec<usize>,
    /// Stable keys in the same order (selection, focus and ranges work on these).
    pub keys: Vec<String>,
    /// Per matching row (same order): char ranges inside `fold(search_text)` to highlight. Empty when there is no free text term.
    /// Ranges are merged and sorted. Folding keeps the char count, so they index the row's own `search_text` chars.
    pub highlights: Vec<Vec<Range<usize>>>,
    /// How many items there were before search and filters.
    pub total: usize,
}

impl View {
    /// Rows that match.
    pub fn matching(&self) -> usize {
        self.order.len()
    }

    pub fn position_of(&self, key: &str) -> Option<usize> {
        self.keys.iter().position(|k| k == key)
    }
}

fn merge_ranges(mut r: Vec<Range<usize>>) -> Vec<Range<usize>> {
    r.sort_by_key(|x| (x.start, x.end));
    let mut out: Vec<Range<usize>> = Vec::new();
    for x in r {
        match out.last_mut() {
            Some(l) if x.start <= l.end => l.end = l.end.max(x.end),
            _ => out.push(x),
        }
    }
    out
}

/// Compare two rows by a multi key sort. `None` goes last whichever the direction. Equal rows keep source order because the
/// caller sorts a vector of indexes with a stable sort and this returns `Equal` only for true ties.
fn cmp_rows<T: Row>(a: &T, b: &T, sort: &[(ColId, Dir)]) -> Ordering {
    for (col, dir) in sort {
        let (va, vb) = (a.sort_value(col), b.sort_value(col));
        let o = match (&va, &vb) {
            (Value::None, Value::None) => Ordering::Equal,
            (Value::None, _) => return Ordering::Greater,
            (_, Value::None) => return Ordering::Less,
            _ => {
                let o = va.cmp_present(&vb);
                match dir {
                    Dir::Asc => o,
                    Dir::Desc => o.reverse(),
                }
            }
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    Ordering::Equal
}

/// Search, filter and sort. Pure and repeatable. Sort is stable and total: ties on every key keep source order.
pub fn apply<T: Row>(items: &[T], state: &ListState) -> View {
    let tokens = parse_query(&state.query);
    let mut kept: Vec<(usize, Vec<Range<usize>>)> = Vec::with_capacity(items.len());
    for (i, it) in items.iter().enumerate() {
        if !state.filters.iter().all(|f| filter_passes(it, f)) {
            continue;
        }
        if tokens.is_empty() {
            kept.push((i, Vec::new()));
            continue;
        }
        let folded: Vec<char> = fold(&it.search_text()).chars().collect();
        let mut ranges = Vec::new();
        if match_row(it, &tokens, &folded, &mut ranges) {
            kept.push((i, merge_ranges(ranges)));
        }
    }
    if !state.sort.is_empty() {
        // `sort_by` is stable.
        kept.sort_by(|a, b| cmp_rows(&items[a.0], &items[b.0], &state.sort));
    }
    let mut v = View {
        total: items.len(),
        ..View::default()
    };
    v.order.reserve(kept.len());
    for (i, h) in kept {
        v.keys.push(items[i].key());
        v.order.push(i);
        v.highlights.push(h);
    }
    v
}

// ---------------------------------------------------------------------------------------------------------------------
// Pagination
// ---------------------------------------------------------------------------------------------------------------------

/// One page of a view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSlice {
    /// Positions inside the view (not item indexes).
    pub range: Range<usize>,
    /// Zero based, clamped.
    pub page: usize,
    /// At least 1, even for an empty view.
    pub pages: usize,
    /// Rows in the list before search and filters.
    pub total: usize,
    /// Rows that match.
    pub matching: usize,
}

impl PageSlice {
    pub fn len(&self) -> usize {
        self.range.len()
    }
    pub fn is_empty(&self) -> bool {
        self.range.is_empty()
    }
    pub fn has_prev(&self) -> bool {
        self.page > 0
    }
    pub fn has_next(&self) -> bool {
        self.page + 1 < self.pages
    }
    /// "Showing 51 to 100 of 1,284", or "Showing 0 of 0" for an empty view.
    pub fn label(&self) -> String {
        showing_label(&self.range, self.matching)
    }
    /// "Page 3 of 26".
    pub fn page_label(&self) -> String {
        format!("Page {} of {}", self.page + 1, self.pages)
    }
}

/// Cut a page out of a view. A page past the end clamps to the last page, so a list that shrinks never shows nothing.
pub fn paginate(view: &View, page: usize, page_size: usize) -> PageSlice {
    let size = page_size.max(1);
    let matching = view.matching();
    let pages = matching.div_ceil(size).max(1);
    let page = page.min(pages - 1);
    let start = (page * size).min(matching);
    let end = (start + size).min(matching);
    PageSlice {
        range: start..end,
        page,
        pages,
        total: view.total,
        matching,
    }
}

/// 1284 becomes "1,284".
pub fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "Showing 51 to 100 of 1,284". `range` is zero based and half open; the label is one based and inclusive.
pub fn showing_label(range: &Range<usize>, matching: usize) -> String {
    if matching == 0 || range.is_empty() {
        return "Showing 0 of 0".to_string();
    }
    format!(
        "Showing {} to {} of {}",
        thousands(range.start + 1),
        thousands(range.end),
        thousands(matching)
    )
}

// ---------------------------------------------------------------------------------------------------------------------
// Selection
// ---------------------------------------------------------------------------------------------------------------------

/// Which rows are selected, by key. `AllMatching` is "every row the filter matches, except these": it stays right as the filter
/// result grows and shrinks, and it costs nothing at 50,000 rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    Set(HashSet<String>),
    AllMatching { except: HashSet<String> },
}

impl Default for Selection {
    fn default() -> Self {
        Selection::Set(HashSet::new())
    }
}

impl Selection {
    pub fn is_selected(&self, key: &str) -> bool {
        match self {
            Selection::Set(s) => s.contains(key),
            Selection::AllMatching { except } => !except.contains(key),
        }
    }

    pub fn is_empty(&self, view: &View) -> bool {
        self.count(view) == 0
    }

    /// How many rows of the view are selected. Keys outside the view do not count.
    pub fn count(&self, view: &View) -> usize {
        match self {
            Selection::Set(s) => view.keys.iter().filter(|k| s.contains(*k)).count(),
            Selection::AllMatching { except } => {
                let ex = view.keys.iter().filter(|k| except.contains(*k)).count();
                view.matching().saturating_sub(ex)
            }
        }
    }

    /// The selected keys in view order.
    pub fn keys_in(&self, view: &View) -> Vec<String> {
        view.keys
            .iter()
            .filter(|k| self.is_selected(k))
            .cloned()
            .collect()
    }

    fn set(&mut self, key: &str, on: bool) {
        match self {
            Selection::Set(s) => {
                if on {
                    s.insert(key.to_string());
                } else {
                    s.remove(key);
                }
            }
            Selection::AllMatching { except } => {
                if on {
                    except.remove(key);
                } else {
                    except.insert(key.to_string());
                }
            }
        }
    }
}

impl ListState {
    /// Ctrl or Cmd click, or `x`: flip one row. It becomes the anchor and the focus.
    pub fn toggle(&mut self, key: &str) {
        let on = !self.selection.is_selected(key);
        self.selection.set(key, on);
        self.anchor = Some(key.to_string());
        self.focus = Some(key.to_string());
    }

    /// Plain click on a checkbox-less selection: only this row is selected.
    pub fn select_only(&mut self, key: &str) {
        let mut s = HashSet::new();
        s.insert(key.to_string());
        self.selection = Selection::Set(s);
        self.anchor = Some(key.to_string());
        self.focus = Some(key.to_string());
    }

    /// Shift click: select every row between the anchor and `key` in the current view order, adding to the selection. Without
    /// an anchor (or when the anchor is not in the view) it selects just `key`.
    pub fn select_range(&mut self, view: &View, key: &str) {
        let to = view.position_of(key);
        let from = self.anchor.as_deref().and_then(|a| view.position_of(a));
        match (from, to) {
            (Some(a), Some(b)) => {
                let (lo, hi) = (a.min(b), a.max(b));
                for k in &view.keys[lo..=hi] {
                    self.selection.set(k, true);
                }
            }
            (_, Some(_)) => {
                self.selection.set(key, true);
                self.anchor = Some(key.to_string());
            }
            _ => {}
        }
        self.focus = Some(key.to_string());
    }

    /// Header checkbox: select every row of the current page (added to what is selected).
    pub fn select_page(&mut self, view: &View) {
        let slice = paginate(view, self.page, self.page_size);
        for k in &view.keys[slice.range] {
            self.selection.set(k, true);
        }
    }

    /// "Select all 1,284 matching".
    pub fn select_all_matching(&mut self) {
        self.selection = Selection::AllMatching {
            except: HashSet::new(),
        };
    }

    pub fn clear_selection(&mut self) {
        self.selection = Selection::default();
        self.anchor = None;
    }

    /// Invert over the whole view: selected become unselected and the other way round.
    pub fn invert_selection(&mut self, view: &View) {
        let next = match &self.selection {
            Selection::Set(s) => {
                // Everything matching except what was selected (selected keys outside the view are dropped).
                let except: HashSet<String> = view
                    .keys
                    .iter()
                    .filter(|k| s.contains(*k))
                    .cloned()
                    .collect();
                Selection::AllMatching { except }
            }
            Selection::AllMatching { except } => {
                let keep: HashSet<String> = view
                    .keys
                    .iter()
                    .filter(|k| except.contains(*k))
                    .cloned()
                    .collect();
                Selection::Set(keep)
            }
        };
        self.selection = next;
    }

    /// How many rows are selected in this view.
    pub fn selected_count(&self, view: &View) -> usize {
        self.selection.count(view)
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Keyboard
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Next,
    Prev,
    PageDown,
    PageUp,
    First,
    Last,
}

impl ListState {
    /// Move the focus across pages and follow it with the page. With no focus (or a focus outside the view) `Next` and
    /// `PageDown` land on the first row of the page and `Prev` and `PageUp` on the last row of the page. `PageDown` moves one
    /// page size, so the focus keeps its place on the next page. Returns the new focus key.
    pub fn navigate(&mut self, view: &View, nav: Nav) -> Option<String> {
        let n = view.matching();
        if n == 0 {
            self.focus = None;
            return None;
        }
        let size = self.page_size.max(1);
        let cur = self.focus.as_deref().and_then(|k| view.position_of(k));
        let slice = paginate(view, self.page, size);
        let next = match (cur, nav) {
            (_, Nav::First) => 0,
            (_, Nav::Last) => n - 1,
            (None, Nav::Next | Nav::PageDown) => slice.range.start,
            (None, Nav::Prev | Nav::PageUp) => slice.range.end.saturating_sub(1),
            (Some(c), Nav::Next) => (c + 1).min(n - 1),
            (Some(c), Nav::Prev) => c.saturating_sub(1),
            (Some(c), Nav::PageDown) => (c + size).min(n - 1),
            (Some(c), Nav::PageUp) => c.saturating_sub(size),
        };
        self.focus = Some(view.keys[next].clone());
        self.page = next / size;
        self.focus.clone()
    }

    /// Like `navigate` but also extends the selection from the anchor (shift+j / shift+k).
    pub fn navigate_extend(&mut self, view: &View, nav: Nav) {
        if self.anchor.is_none() {
            self.anchor = self.focus.clone();
        }
        if let Some(k) = self.navigate(view, nav) {
            self.select_range(view, &k);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Live updates
// ---------------------------------------------------------------------------------------------------------------------

/// What a refresh did to what the person had selected and where they were.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reconciled {
    /// Selected keys that are no longer in the list ("2 selected (1 no longer in the list)").
    pub vanished: usize,
    /// The focus key was dropped because its row is gone.
    pub focus_lost: bool,
    /// The scroll anchor row is gone; the window should fall back to the page start.
    pub scroll_anchor_lost: bool,
    /// Rows in `items` that were not in `known`: the "3 new" pill. Zero when `known` was not given.
    pub new_rows: usize,
}

/// Call after the items changed (a live update, a refresh). Selection, focus, anchor and scroll anchor are by key, so they
/// survive reordering; keys that no longer exist are dropped and counted. The page is clamped to the new size.
///
/// `known` is the keys the last refresh had, to count genuinely new rows; pass `None` to skip that.
pub fn reconcile<T: Row>(
    state: &mut ListState,
    items: &[T],
    known: Option<&HashSet<String>>,
) -> Reconciled {
    let live: HashSet<String> = items.iter().map(|i| i.key()).collect();
    let mut r = Reconciled::default();
    match &mut state.selection {
        Selection::Set(s) => {
            let before = s.len();
            s.retain(|k| live.contains(k));
            r.vanished = before - s.len();
        }
        Selection::AllMatching { except } => {
            // An excepted row that vanished is no longer an exception; nothing selected vanished.
            except.retain(|k| live.contains(k));
        }
    }
    if state.focus.as_ref().is_some_and(|k| !live.contains(k)) {
        state.focus = None;
        r.focus_lost = true;
    }
    if state.anchor.as_ref().is_some_and(|k| !live.contains(k)) {
        state.anchor = None;
    }
    if state
        .scroll_anchor
        .as_ref()
        .is_some_and(|k| !live.contains(k))
    {
        state.scroll_anchor = None;
        r.scroll_anchor_lost = true;
    }
    if let Some(known) = known {
        r.new_rows = live.iter().filter(|k| !known.contains(*k)).count();
    }
    let view = apply(items, state);
    state.page = paginate(&view, state.page, state.page_size).page;
    r
}

/// The page the scroll anchor sits on in the current view, so a re-sort or a refresh can keep the person where they were.
pub fn page_of_key(view: &View, key: &str, page_size: usize) -> Option<usize> {
    view.position_of(key).map(|p| p / page_size.max(1))
}

// ---------------------------------------------------------------------------------------------------------------------
// Summary
// ---------------------------------------------------------------------------------------------------------------------

impl ListState {
    /// "3 selected, 12 of 1,284 match "failed"". Pieces that do not apply are left out:
    /// nothing selected and nothing narrowed gives "1,284 rows"; one row gives "1 row".
    pub fn summary(&self, view: &View) -> String {
        let sel = self.selection.count(view);
        let mut parts: Vec<String> = Vec::new();
        if sel > 0 {
            parts.push(format!("{} selected", thousands(sel)));
        }
        let q = self.query.trim();
        if !q.is_empty() || !self.filters.is_empty() {
            let mut s = format!(
                "{} of {} match",
                thousands(view.matching()),
                thousands(view.total)
            );
            if !q.is_empty() {
                s.push_str(&format!(" \"{q}\""));
            }
            parts.push(s);
        } else if sel == 0 {
            let n = view.matching();
            parts.push(format!(
                "{} row{}",
                thousands(n),
                if n == 1 { "" } else { "s" }
            ));
        }
        parts.join(", ")
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Saved views
// ---------------------------------------------------------------------------------------------------------------------

/// The version `SavedView` writes. A reader accepts any version up to this one and ignores fields it does not know.
pub const SAVED_VIEW_VERSION: u32 = 1;

/// What "Save view" stores: the query, filters, sort and page size. Not the page, the selection or the focus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedView {
    #[serde(default = "one")]
    pub version: u32,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub filters: Vec<SavedFilter>,
    #[serde(default)]
    pub sort: Vec<SavedSort>,
    #[serde(default = "default_size")]
    pub page_size: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedFilter {
    pub facet: String,
    pub op: FilterOp,
    #[serde(default)]
    pub operands: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedSort {
    pub col: String,
    pub dir: Dir,
}

fn one() -> u32 {
    1
}
fn default_size() -> usize {
    DEFAULT_PAGE_SIZE
}

impl SavedView {
    /// Capture a state.
    pub fn of(state: &ListState) -> SavedView {
        SavedView {
            version: SAVED_VIEW_VERSION,
            query: state.query.clone(),
            filters: state
                .filters
                .iter()
                .map(|(f, op, v)| SavedFilter {
                    facet: (*f).to_string(),
                    op: *op,
                    operands: v.clone(),
                })
                .collect(),
            sort: state
                .sort
                .iter()
                .map(|(c, d)| SavedSort {
                    col: (*c).to_string(),
                    dir: *d,
                })
                .collect(),
            page_size: state.page_size,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Read a saved view leniently: unknown fields are ignored and missing ones take defaults. `None` for text that is not a
    /// JSON object or that names a newer version than this build writes.
    pub fn from_json(text: &str) -> Option<SavedView> {
        // Only a JSON object is a saved view: serde would also read a struct from an array, which nobody writes.
        let raw: serde_json::Value = serde_json::from_str(text).ok()?;
        if !raw.is_object() {
            return None;
        }
        let v: SavedView = serde_json::from_value(raw).ok()?;
        if v.version > SAVED_VIEW_VERSION {
            return None;
        }
        Some(v)
    }

    /// Apply to a state. Facets and columns are matched against what the page offers (`facets`, `cols`); an id the page no longer
    /// has is dropped rather than failing the whole view. Resets to the first page and keeps the selection.
    pub fn restore(&self, state: &mut ListState, facets: &[FacetId], cols: &[ColId]) {
        state.query = self.query.clone();
        state.filters = self
            .filters
            .iter()
            .filter_map(|f| {
                facets
                    .iter()
                    .find(|x| **x == f.facet)
                    .map(|id| (*id, f.op, f.operands.clone()))
            })
            .collect();
        state.sort = self
            .sort
            .iter()
            .filter_map(|s| cols.iter().find(|x| **x == s.col).map(|id| (*id, s.dir)))
            .collect();
        state.page_size = clamp_page_size(self.page_size);
        state.page = 0;
    }

    /// True when the view is what a fresh list shows.
    pub fn is_default(&self) -> bool {
        self.query.is_empty()
            && self.filters.is_empty()
            && self.sort.is_empty()
            && self.page_size == DEFAULT_PAGE_SIZE
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Sources that page on the hub
// ---------------------------------------------------------------------------------------------------------------------

/// Where the rows come from. `Client` has them all. `Cursor` is a hub endpoint that pages (`JobHistory{limit,offset}`,
/// `MarketplaceQueue`, `OverseerPlans`): search, filter and sort stay on the client over what has been loaded, because none
/// of those calls takes a query, filter or sort (spec claim B4a).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Client,
    /// `next` is the offset or cursor the next fetch starts at; `total` is the hub's count when it gives one.
    Cursor {
        next: Option<u64>,
        total: Option<u64>,
    },
}

impl Source {
    /// The hub has more rows than were loaded.
    pub fn has_more(&self) -> bool {
        matches!(self, Source::Cursor { next: Some(_), .. })
    }

    /// The "Showing ..." line for a source that may be only partly loaded. A client source reads like `showing_label`; a cursor
    /// source says how many are loaded and that the rest is on the hub (spec B4a).
    pub fn label(&self, slice: &PageSlice, loaded: usize) -> String {
        match self {
            Source::Client => slice.label(),
            Source::Cursor { total, .. } => {
                let base = slice.label();
                if self.has_more() {
                    match total {
                        Some(t) => format!(
                            "{base}, {} of {} loaded, more on the hub",
                            thousands(loaded),
                            thousands(*t as usize)
                        ),
                        None => format!("{base}, {} loaded, more on the hub", thousands(loaded)),
                    }
                } else {
                    base
                }
            }
        }
    }
}

/// How close to the end of the loaded rows the person may get before the next fetch starts.
pub const PREFETCH_PAGES: usize = 1;

/// Should the window ask the hub for the next page now? True for a cursor source with more rows when the page on screen is the
/// last loaded page or within `PREFETCH_PAGES` of it, or when the narrowed view is empty or short and more could fill it.
/// Never for a client source, and never while the hub says there is nothing after.
pub fn needs_more(state: &ListState, source: &Source, loaded: usize, view: &View) -> bool {
    if !source.has_more() {
        return false;
    }
    let size = state.page_size.max(1);
    let shown_pages = view.matching().div_ceil(size).max(1);
    // A narrowed list that matches fewer rows than one page may be hiding matches on the hub.
    if state.is_narrowed() && view.matching() < size {
        return true;
    }
    // The page on screen runs past the rows loaded so far: part of it is missing on this side of the hub.
    if loaded < (state.page + 1) * size {
        return true;
    }
    state.page + 1 + PREFETCH_PAGES >= shown_pages
}

/// Items count helper for pages that keep a map of loaded rows by key.
pub fn index_by_key<T: Row>(items: &[T]) -> HashMap<String, usize> {
    items
        .iter()
        .enumerate()
        .map(|(i, it)| (it.key(), i))
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    struct Job {
        id: String,
        title: String,
        owner: Option<String>,
        status: String,
        created: Option<i64>,
        cost: Option<f64>,
    }

    impl Row for Job {
        fn key(&self) -> String {
            self.id.clone()
        }
        fn search_text(&self) -> String {
            format!(
                "{} {} {}",
                self.id,
                self.title,
                self.owner.as_deref().unwrap_or("")
            )
        }
        fn sort_value(&self, col: ColId) -> Value {
            match col {
                "id" => Value::Text(self.id.clone()),
                "title" => Value::Text(self.title.clone()),
                "owner" => self.owner.clone().map_or(Value::None, Value::Text),
                "created" => self.created.map_or(Value::None, Value::Time),
                "cost" => self.cost.map_or(Value::None, Value::Num),
                "failed" => Value::Bool(self.status == "failed"),
                _ => Value::None,
            }
        }
        fn facet(&self, f: &str) -> Option<String> {
            match f {
                "status" => Some(self.status.clone()),
                "owner" => self.owner.clone(),
                "created" => self.created.map(|c| c.to_string()),
                "cost" => self.cost.map(|c| c.to_string()),
                _ => None,
            }
        }
    }

    fn job(id: &str, title: &str, owner: Option<&str>, status: &str) -> Job {
        Job {
            id: id.into(),
            title: title.into(),
            owner: owner.map(String::from),
            status: status.into(),
            created: None,
            cost: None,
        }
    }

    /// Fixed seed xorshift: no dependency, same numbers every run.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    fn many(n: usize, seed: u64) -> Vec<Job> {
        let mut r = Rng(seed);
        let owners = ["ann", "bob", "Zoë", "me", "cy"];
        let statuses = ["queued", "running", "succeeded", "failed", "cancelled"];
        let words = ["build", "deploy", "review", "lint", "test", "café", "index"];
        (0..n)
            .map(|i| Job {
                id: format!("job-{i}"),
                title: format!(
                    "{} {}",
                    words[r.below(words.len() as u64) as usize],
                    words[r.below(words.len() as u64) as usize]
                ),
                owner: if r.below(10) == 0 {
                    None
                } else {
                    Some(owners[r.below(owners.len() as u64) as usize].to_string())
                },
                status: statuses[r.below(statuses.len() as u64) as usize].to_string(),
                created: if r.below(8) == 0 {
                    None
                } else {
                    Some(r.below(1000) as i64)
                },
                cost: if r.below(8) == 0 {
                    None
                } else {
                    Some(r.below(500) as f64 / 10.0)
                },
            })
            .collect()
    }

    fn st() -> ListState {
        ListState::new()
    }

    // ----- search -----

    #[test]
    fn empty_query_is_identity() {
        let items = many(300, 7);
        let v = apply(&items, &st());
        assert_eq!(v.order, (0..300).collect::<Vec<_>>());
        assert_eq!(v.matching(), 300);
        assert!(v.highlights.iter().all(|h| h.is_empty()));
        let mut s = st();
        s.set_query("   ");
        assert_eq!(apply(&items, &s).order, v.order);
    }

    #[test]
    fn search_is_case_and_accent_insensitive_over_id_title_owner() {
        let items = vec![
            job("job-1", "Index the Café menu", Some("Zoë"), "queued"),
            job("job-2", "lint", Some("bob"), "queued"),
        ];
        for q in ["CAFE", "café", "cafe", "zoe", "ZOË", "job-1"] {
            let mut s = st();
            s.set_query(q);
            assert_eq!(apply(&items, &s).order, vec![0], "{q}");
        }
    }

    #[test]
    fn several_words_are_anded_and_phrases_keep_order() {
        let items = vec![
            job("a", "fix the build", None, "x"),
            job("b", "build the fix", None, "x"),
            job("c", "fix", None, "x"),
        ];
        let mut s = st();
        s.set_query("fix build");
        assert_eq!(apply(&items, &s).order, vec![0, 1]);
        s.set_query("\"fix the build\"");
        assert_eq!(apply(&items, &s).order, vec![0]);
        s.set_query("\"build the\" fix");
        assert_eq!(apply(&items, &s).order, vec![1]);
    }

    #[test]
    fn field_tokens_match_a_facet() {
        let items = vec![
            job("a", "x", Some("me"), "failed"),
            job("b", "x", Some("ann"), "failed"),
            job("c", "x", Some("me"), "running"),
        ];
        let mut s = st();
        s.set_query("status:failed owner:me");
        assert_eq!(apply(&items, &s).order, vec![0]);
        s.set_query("status:fail");
        assert_eq!(apply(&items, &s).order, vec![0, 1]);
        s.set_query("nosuchfield:x");
        assert!(apply(&items, &s).order.is_empty());
        s.set_query("owner:\"me\"");
        assert_eq!(apply(&items, &s).order, vec![0, 2]);
    }

    #[test]
    fn negation_removes_rows() {
        let items = vec![
            job("a", "build", Some("me"), "failed"),
            job("b", "build", Some("ann"), "running"),
        ];
        let mut s = st();
        s.set_query("build -ann");
        assert_eq!(apply(&items, &s).order, vec![0]);
        s.set_query("-status:failed");
        assert_eq!(apply(&items, &s).order, vec![1]);
        s.set_query("-");
        // A lone dash is a plain term, matching text with a dash in it.
        assert!(apply(&items, &s).order.is_empty());
    }

    #[test]
    fn highlight_ranges_are_char_ranges_in_the_search_text() {
        let items = vec![job("job-7", "Café build", None, "x")];
        let mut s = st();
        s.set_query("build caf");
        let v = apply(&items, &s);
        let text: Vec<char> = items[0].search_text().chars().collect();
        let marked: Vec<String> = v.highlights[0]
            .iter()
            .map(|r| text[r.clone()].iter().collect())
            .collect();
        assert_eq!(marked, vec!["Caf".to_string(), "build".to_string()]);
        // A negated term highlights nothing.
        s.set_query("-zzz job");
        let v = apply(&items, &s);
        assert_eq!(v.highlights[0].len(), 1);
    }

    #[test]
    fn overlapping_highlights_merge() {
        let items = vec![job("abcdef", "", None, "x")];
        let mut s = st();
        s.set_query("abcd cdef");
        let v = apply(&items, &s);
        assert_eq!(v.highlights[0], vec![0..6]);
    }

    // ----- filters -----

    #[test]
    fn filters_and_across_facets_and_or_within_one() {
        let items = vec![
            job("a", "x", Some("me"), "failed"),
            job("b", "x", Some("ann"), "failed"),
            job("c", "x", Some("me"), "running"),
            job("d", "x", None, "queued"),
        ];
        let mut s = st();
        s.set_filter(
            "status",
            FilterOp::AnyOf,
            vec!["failed".into(), "running".into()],
        );
        assert_eq!(apply(&items, &s).order, vec![0, 1, 2]);
        s.set_filter("owner", FilterOp::Equals, vec!["ME".into()]);
        assert_eq!(apply(&items, &s).order, vec![0, 2]);
        s.set_filter("status", FilterOp::Not, vec!["failed".into()]);
        assert_eq!(apply(&items, &s).order, vec![2]);
        // `Not` lets a row with no facet through; `Equals` does not.
        let mut s = st();
        s.set_filter("owner", FilterOp::Not, vec!["me".into()]);
        assert_eq!(apply(&items, &s).order, vec![1, 3]);
        s.set_filter("owner", FilterOp::Equals, vec!["me".into()]);
        assert_eq!(apply(&items, &s).order, vec![0, 2]);
    }

    #[test]
    fn numeric_and_time_ranges() {
        let mut items = many(200, 3);
        for (i, it) in items.iter_mut().enumerate() {
            it.cost = if i % 10 == 0 { None } else { Some(i as f64) };
            it.created = if i % 7 == 0 {
                None
            } else {
                Some(i as i64 * 1000)
            };
        }
        let mut s = st();
        s.set_filter("cost", FilterOp::Range, vec!["10".into(), "20".into()]);
        let v = apply(&items, &s);
        // 10 (None) and 20 (None) are out; 11..=19 stay.
        assert_eq!(v.matching(), 9);
        s.set_filter("cost", FilterOp::Range, vec!["190".into(), "".into()]);
        assert_eq!(apply(&items, &s).matching(), 9); // 191..=199 minus 190 (None)
        s.set_filter("cost", FilterOp::Range, vec!["".into(), "5".into()]);
        assert_eq!(apply(&items, &s).matching(), 5); // 0 is None (i % 10 == 0), so 1..=5 all pass
        let mut s = st();
        s.set_filter(
            "created",
            FilterOp::TimeRange,
            vec!["50000".into(), "60000".into()],
        );
        let n = apply(&items, &s).matching();
        assert_eq!(n, (50..=60).filter(|i| i % 7 != 0).count());
        // A row with no value never passes a range.
        s.set_filter("created", FilterOp::TimeRange, vec!["".into(), "".into()]);
        assert_eq!(
            apply(&items, &s).matching(),
            items.iter().filter(|i| i.created.is_some()).count()
        );
    }

    // ----- sort -----

    #[test]
    fn natural_order_puts_job_2_before_job_10() {
        let items = vec![
            job("job-10", "", None, ""),
            job("job-2", "", None, ""),
            job("job-1", "", None, ""),
            job("Job-3", "", None, ""),
        ];
        let mut s = st();
        s.sort = vec![("id", Dir::Asc)];
        let v = apply(&items, &s);
        assert_eq!(v.keys, vec!["job-1", "job-2", "Job-3", "job-10"]);
        s.sort = vec![("id", Dir::Desc)];
        assert_eq!(
            apply(&items, &s).keys,
            vec!["job-10", "Job-3", "job-2", "job-1"]
        );
    }

    #[test]
    fn accents_sort_with_their_base_letter() {
        let items = vec![
            job("1", "Zed", None, ""),
            job("2", "Éclair", None, ""),
            job("3", "apple", None, ""),
            job("4", "eagle", None, ""),
        ];
        let mut s = st();
        s.sort = vec![("title", Dir::Asc)];
        assert_eq!(apply(&items, &s).keys, vec!["3", "4", "2", "1"]);
    }

    #[test]
    fn none_sorts_last_in_both_directions() {
        let mut items = many(100, 11);
        items[3].created = None;
        for dir in [Dir::Asc, Dir::Desc] {
            let mut s = st();
            s.sort = vec![("created", dir)];
            let v = apply(&items, &s);
            let vals: Vec<Option<i64>> = v.order.iter().map(|i| items[*i].created).collect();
            let first_none = vals.iter().position(|v| v.is_none()).unwrap();
            assert!(vals[first_none..].iter().all(|v| v.is_none()), "{dir:?}");
            let present: Vec<i64> = vals[..first_none].iter().map(|v| v.unwrap()).collect();
            let mut want = present.clone();
            want.sort();
            if dir == Dir::Desc {
                want.reverse();
            }
            assert_eq!(present, want, "{dir:?}");
        }
    }

    #[test]
    fn sort_is_stable_total_and_multi_key() {
        let items = many(500, 99);
        let mut s = st();
        s.sort = vec![("owner", Dir::Asc), ("cost", Dir::Desc)];
        let v = apply(&items, &s);
        // A permutation of the input.
        let mut seen = v.order.clone();
        seen.sort();
        assert_eq!(seen, (0..500).collect::<Vec<_>>());
        // Adjacent rows are in order under the comparator, and ties keep source order.
        for w in v.order.windows(2) {
            let o = cmp_rows(&items[w[0]], &items[w[1]], &s.sort);
            assert_ne!(o, Ordering::Greater);
            if o == Ordering::Equal {
                assert!(w[0] < w[1], "stable on ties");
            }
        }
        // Re-sorting a sorted view's own order changes nothing (idempotent).
        let again: Vec<Job> = v.order.iter().map(|i| items[*i].clone()).collect();
        assert_eq!(apply(&again, &s).keys, v.keys);
    }

    #[test]
    fn cycle_sort_goes_asc_desc_off() {
        let mut s = st();
        s.page = 4;
        s.cycle_sort("title");
        assert_eq!(s.sort, vec![("title", Dir::Asc)]);
        assert_eq!(s.page, 0);
        s.cycle_sort("title");
        assert_eq!(s.sort, vec![("title", Dir::Desc)]);
        s.cycle_sort("title");
        assert!(s.sort.is_empty());
        s.cycle_sort("title");
        s.cycle_sort("owner");
        assert_eq!(s.sort, vec![("owner", Dir::Asc)]);
        s.add_sort("cost");
        s.add_sort("cost");
        assert_eq!(s.sort, vec![("owner", Dir::Asc), ("cost", Dir::Desc)]);
    }

    #[test]
    fn bool_values_sort_false_first() {
        let items = vec![job("a", "", None, "failed"), job("b", "", None, "ok")];
        let mut s = st();
        s.sort = vec![("failed", Dir::Asc)];
        assert_eq!(apply(&items, &s).keys, vec!["b", "a"]);
    }

    // ----- pagination -----

    #[test]
    fn page_math_for_1284_rows() {
        let items = many(1284, 5);
        let v = apply(&items, &st());
        let p = paginate(&v, 50, 50);
        assert_eq!(p.pages, 26);
        assert_eq!(p.page, 25, "clamped to the last page");
        assert_eq!(p.range, 1250..1284);
        assert_eq!(p.len(), 34);
        let p = paginate(&v, 1, 50);
        assert_eq!(p.range, 50..100);
        assert_eq!(p.label(), "Showing 51 to 100 of 1,284");
        assert_eq!(p.page_label(), "Page 2 of 26");
        assert!(p.has_prev() && p.has_next());
        assert_eq!(paginate(&v, 2, 50).page_label(), "Page 3 of 26");
    }

    #[test]
    fn empty_view_has_one_empty_page() {
        let v = apply::<Job>(&[], &st());
        let p = paginate(&v, 7, 50);
        assert_eq!((p.page, p.pages, p.len()), (0, 1, 0));
        assert_eq!(p.label(), "Showing 0 of 0");
        assert!(!p.has_next() && !p.has_prev());
    }

    #[test]
    fn thousands_separators() {
        for (n, s) in [
            (0, "0"),
            (7, "7"),
            (999, "999"),
            (1000, "1,000"),
            (1284, "1,284"),
            (12345, "12,345"),
            (1234567, "1,234,567"),
        ] {
            assert_eq!(thousands(n), s);
        }
    }

    #[test]
    fn a_shrinking_list_clamps_the_page() {
        let mut items = many(300, 2);
        let mut s = st();
        s.page = 5; // rows 250..300
        items.truncate(120);
        let r = reconcile(&mut s, &items, None);
        assert_eq!(s.page, 2);
        assert_eq!(r.vanished, 0);
        items.clear();
        reconcile(&mut s, &items, None);
        assert_eq!(s.page, 0);
    }

    #[test]
    fn pagination_partitions_the_view_for_every_page_size() {
        for seed in [1u64, 2, 3] {
            for n in [0usize, 1, 24, 25, 26, 49, 50, 51, 199, 200, 201, 777] {
                let items = many(n, seed + n as u64);
                let mut s = st();
                s.set_query("e");
                let v = apply(&items, &s);
                for size in PAGE_SIZES {
                    let pages = paginate(&v, 0, size).pages;
                    let mut covered = Vec::new();
                    for p in 0..pages {
                        let sl = paginate(&v, p, size);
                        assert_eq!(sl.page, p);
                        assert!(sl.len() <= size);
                        if p + 1 < pages {
                            assert_eq!(sl.len(), size, "only the last page is partial");
                        }
                        covered.extend(sl.range.clone());
                    }
                    assert_eq!(
                        covered,
                        (0..v.matching()).collect::<Vec<_>>(),
                        "n={n} size={size}: no gap, no duplicate"
                    );
                }
            }
        }
    }

    #[test]
    fn page_sizes_clamp_to_the_allowed_set() {
        assert_eq!(clamp_page_size(0), 25);
        assert_eq!(clamp_page_size(25), 25);
        assert_eq!(clamp_page_size(26), 50);
        assert_eq!(clamp_page_size(100), 100);
        assert_eq!(clamp_page_size(150), 200);
        assert_eq!(clamp_page_size(10_000), 200);
        let mut s = st();
        s.page = 3;
        s.set_page_size(60);
        assert_eq!((s.page_size, s.page), (100, 0));
    }

    // ----- selection -----

    fn keys_of(v: &View, ks: &[usize]) -> Vec<String> {
        ks.iter().map(|i| v.keys[*i].clone()).collect()
    }

    #[test]
    fn toggle_range_page_all_clear_invert() {
        let items = many(120, 4);
        let v = apply(&items, &st());
        let mut s = st();
        s.page_size = 25;
        s.toggle("job-3");
        assert_eq!(s.selected_count(&v), 1);
        s.select_range(&v, "job-7");
        assert_eq!(s.selected_count(&v), 5); // 3..=7
        assert_eq!(s.focus.as_deref(), Some("job-7"));
        // Range backwards from the anchor (still job-3).
        s.select_range(&v, "job-1");
        assert!(s.selection.is_selected("job-2"));
        s.toggle("job-2");
        assert!(!s.selection.is_selected("job-2"));
        s.clear_selection();
        assert_eq!(s.selected_count(&v), 0);
        s.page = 1;
        s.select_page(&v);
        assert_eq!(
            s.selection.keys_in(&v),
            keys_of(&v, &(25..50).collect::<Vec<_>>())
        );
        s.invert_selection(&v);
        assert_eq!(s.selected_count(&v), 95);
        assert!(!s.selection.is_selected("job-30"));
        assert!(s.selection.is_selected("job-0"));
        s.invert_selection(&v);
        assert_eq!(s.selected_count(&v), 25);
        s.select_all_matching();
        assert_eq!(s.selected_count(&v), 120);
        s.toggle("job-9");
        assert_eq!(s.selected_count(&v), 119);
        s.clear_selection();
        assert_eq!(s.selected_count(&v), 0);
    }

    #[test]
    fn select_only_replaces_and_range_without_anchor_selects_one() {
        let items = many(10, 4);
        let v = apply(&items, &st());
        let mut s = st();
        s.select_range(&v, "job-4");
        assert_eq!(s.selection.keys_in(&v), vec!["job-4"]);
        s.select_only("job-8");
        assert_eq!(s.selection.keys_in(&v), vec!["job-8"]);
        // An unknown key changes nothing.
        s.select_range(&v, "nope");
        assert_eq!(s.selected_count(&v), 1);
    }

    #[test]
    fn all_matching_count_is_matching_minus_excepts_for_any_narrowing() {
        let items = many(400, 8);
        let mut r = Rng(42);
        for q in ["", "build", "status:failed", "-cafe owner:ann"] {
            let mut s = st();
            s.set_query(q);
            let v = apply(&items, &s);
            s.select_all_matching();
            let mut excepts = HashSet::new();
            for _ in 0..20 {
                if v.matching() == 0 {
                    break;
                }
                let k = v.keys[r.below(v.matching() as u64) as usize].clone();
                s.toggle(&k);
                excepts.insert(k);
            }
            // Toggling an excepted key again re-selects it, so count against the live set.
            let live_excepts = match &s.selection {
                Selection::AllMatching { except } => except.len(),
                _ => unreachable!(),
            };
            assert_eq!(s.selected_count(&v), v.matching() - live_excepts, "{q}");
            // Narrowing the query further keeps only keys still in view; excepts outside the view do not count.
            s.set_query("build");
            let v2 = apply(&items, &s);
            let inside = match &s.selection {
                Selection::AllMatching { except } => {
                    v2.keys.iter().filter(|k| except.contains(*k)).count()
                }
                _ => unreachable!(),
            };
            assert_eq!(s.selected_count(&v2), v2.matching() - inside, "{q}");
        }
    }

    #[test]
    fn selection_survives_a_re_sort() {
        let items = many(60, 6);
        let mut s = st();
        s.toggle("job-5");
        s.toggle("job-40");
        s.sort = vec![("title", Dir::Desc)];
        let v = apply(&items, &s);
        assert_eq!(s.selected_count(&v), 2);
        let mut got = s.selection.keys_in(&v);
        got.sort();
        assert_eq!(got, vec!["job-40", "job-5"]);
    }

    // ----- reconcile -----

    #[test]
    fn reconcile_keeps_surviving_keys_and_counts_the_vanished() {
        let mut items = many(100, 12);
        let mut s = st();
        for k in ["job-1", "job-2", "job-3", "job-50"] {
            s.toggle(k);
        }
        s.focus = Some("job-50".into());
        s.anchor = Some("job-2".into());
        s.scroll_anchor = Some("job-3".into());
        let known: HashSet<String> = items.iter().map(|i| i.key()).collect();
        // Remove two selected rows, reverse the order, add three new ones.
        items.retain(|i| i.id != "job-2" && i.id != "job-3");
        items.reverse();
        for i in 0..3 {
            items.push(job(&format!("new-{i}"), "n", None, "queued"));
        }
        let r = reconcile(&mut s, &items, Some(&known));
        assert_eq!(r.vanished, 2);
        assert_eq!(r.new_rows, 3);
        assert!(!r.focus_lost);
        assert!(r.scroll_anchor_lost);
        let v = apply(&items, &s);
        let mut left = s.selection.keys_in(&v);
        left.sort();
        assert_eq!(left, vec!["job-1", "job-50"]);
        assert_eq!(s.focus.as_deref(), Some("job-50"));
        assert_eq!(s.anchor.as_deref(), Some("job-2").filter(|_| false));
        assert_eq!(s.scroll_anchor, None);
    }

    #[test]
    fn reconcile_drops_a_vanished_focus_and_keeps_all_matching() {
        let mut items = many(30, 12);
        let mut s = st();
        s.select_all_matching();
        s.toggle("job-4");
        s.focus = Some("job-9".into());
        items.retain(|i| i.id != "job-9" && i.id != "job-4");
        let r = reconcile(&mut s, &items, None);
        assert!(r.focus_lost);
        assert_eq!(r.vanished, 0);
        let v = apply(&items, &s);
        assert_eq!(s.selected_count(&v), 28);
    }

    #[test]
    fn reconcile_keeps_surviving_keys_in_random_updates() {
        let mut r = Rng(1234);
        for round in 0..30 {
            let mut items = many(150, round);
            let mut s = st();
            let mut chosen = Vec::new();
            for _ in 0..25 {
                let k = format!("job-{}", r.below(150));
                if !s.selection.is_selected(&k) {
                    s.toggle(&k);
                    chosen.push(k);
                }
            }
            let drop: HashSet<String> = (0..40).map(|_| format!("job-{}", r.below(150))).collect();
            items.retain(|i| !drop.contains(&i.id));
            let survivors: HashSet<&String> =
                chosen.iter().filter(|k| !drop.contains(*k)).collect();
            let rec = reconcile(&mut s, &items, None);
            assert_eq!(rec.vanished, chosen.len() - survivors.len());
            let v = apply(&items, &s);
            assert_eq!(s.selected_count(&v), survivors.len());
        }
    }

    #[test]
    fn page_of_key_finds_the_scroll_anchor() {
        let items = many(120, 1);
        let v = apply(&items, &st());
        assert_eq!(page_of_key(&v, "job-0", 50), Some(0));
        assert_eq!(page_of_key(&v, "job-60", 50), Some(1));
        assert_eq!(page_of_key(&v, "job-119", 50), Some(2));
        assert_eq!(page_of_key(&v, "zzz", 50), None);
    }

    // ----- navigation -----

    #[test]
    fn navigation_crosses_pages_and_stops_at_the_ends() {
        let items = many(60, 1);
        let mut s = st();
        s.page_size = 25;
        let v = apply(&items, &s);
        assert_eq!(s.navigate(&v, Nav::Next).as_deref(), Some("job-0"));
        for _ in 0..24 {
            s.navigate(&v, Nav::Next);
        }
        assert_eq!((s.focus.as_deref(), s.page), (Some("job-24"), 0));
        s.navigate(&v, Nav::Next);
        assert_eq!((s.focus.as_deref(), s.page), (Some("job-25"), 1));
        s.navigate(&v, Nav::Prev);
        assert_eq!((s.focus.as_deref(), s.page), (Some("job-24"), 0));
        s.navigate(&v, Nav::PageDown);
        assert_eq!((s.focus.as_deref(), s.page), (Some("job-49"), 1));
        s.navigate(&v, Nav::PageDown);
        assert_eq!((s.focus.as_deref(), s.page), (Some("job-59"), 2));
        s.navigate(&v, Nav::Next);
        assert_eq!(s.focus.as_deref(), Some("job-59"));
        s.navigate(&v, Nav::PageUp);
        assert_eq!(s.focus.as_deref(), Some("job-34"));
        s.navigate(&v, Nav::First);
        assert_eq!((s.focus.as_deref(), s.page), (Some("job-0"), 0));
        s.navigate(&v, Nav::Prev);
        assert_eq!(s.focus.as_deref(), Some("job-0"));
        s.navigate(&v, Nav::Last);
        assert_eq!((s.focus.as_deref(), s.page), (Some("job-59"), 2));
    }

    #[test]
    fn navigation_without_a_focus_lands_on_the_page_edge_and_empty_view_clears() {
        let items = many(60, 1);
        let mut s = st();
        s.page_size = 25;
        s.page = 1;
        let v = apply(&items, &s);
        assert_eq!(s.navigate(&v, Nav::Prev).as_deref(), Some("job-49"));
        s.focus = None;
        assert_eq!(s.navigate(&v, Nav::Next).as_deref(), Some("job-25"));
        let empty = apply::<Job>(&[], &s);
        s.focus = Some("x".into());
        assert_eq!(s.navigate(&empty, Nav::Next), None);
        assert_eq!(s.focus, None);
    }

    #[test]
    fn shift_navigation_extends_the_selection() {
        let items = many(30, 1);
        let mut s = st();
        let v = apply(&items, &s);
        s.toggle("job-2");
        s.navigate_extend(&v, Nav::Next);
        s.navigate_extend(&v, Nav::Next);
        assert_eq!(s.selection.keys_in(&v), vec!["job-2", "job-3", "job-4"]);
    }

    // ----- summary -----

    #[test]
    fn summary_reads_like_the_spec() {
        let mut items = many(1284, 3);
        for it in items.iter_mut().take(12) {
            it.title = "failed thing".into();
        }
        for it in items.iter_mut().skip(12) {
            it.title = "fine".into();
            it.owner = None;
        }
        let mut s = st();
        s.set_query("failed");
        let v = apply(&items, &s);
        assert_eq!(v.matching(), 12);
        for k in ["job-0", "job-1", "job-2"] {
            s.toggle(k);
        }
        assert_eq!(s.summary(&v), "3 selected, 12 of 1,284 match \"failed\"");
        s.clear_selection();
        assert_eq!(s.summary(&v), "12 of 1,284 match \"failed\"");
        let all = apply(&items, &st());
        assert_eq!(st().summary(&all), "1,284 rows");
        let one = apply(&items[..1], &st());
        assert_eq!(st().summary(&one), "1 row");
        let mut f = st();
        f.set_filter("status", FilterOp::Equals, vec!["failed".into()]);
        let v = apply(&items, &f);
        assert!(
            f.summary(&v).contains("of 1,284 match"),
            "{}",
            f.summary(&v)
        );
    }

    // ----- saved views -----

    #[test]
    fn saved_view_round_trips_and_restores() {
        let mut s = st();
        s.set_query("status:failed");
        s.set_filter("owner", FilterOp::AnyOf, vec!["me".into(), "ann".into()]);
        s.sort = vec![("created", Dir::Desc), ("title", Dir::Asc)];
        s.set_page_size(100);
        let sv = SavedView::of(&s);
        assert!(!sv.is_default());
        let json = sv.to_json();
        assert!(json.contains("\"version\":1"), "{json}");
        let back = SavedView::from_json(&json).unwrap();
        assert_eq!(back, sv);
        let mut t = st();
        t.page = 9;
        back.restore(&mut t, &["owner", "status"], &["created", "title"]);
        assert_eq!(t.query, s.query);
        assert_eq!(t.filters, s.filters);
        assert_eq!(t.sort, s.sort);
        assert_eq!((t.page_size, t.page), (100, 0));
        // An id the page no longer offers is dropped, not fatal.
        let mut u = st();
        back.restore(&mut u, &["status"], &["title"]);
        assert!(u.filters.is_empty());
        assert_eq!(u.sort, vec![("title", Dir::Asc)]);
    }

    #[test]
    fn saved_view_is_tolerant_and_versioned() {
        let v = SavedView::from_json(
            r#"{"version":1,"query":"x","colour":"red","filters":[{"facet":"a","op":"any_of","operands":["1"],"extra":1}],"unknown":{"a":1}}"#,
        )
        .unwrap();
        assert_eq!(v.query, "x");
        assert_eq!(v.filters.len(), 1);
        assert_eq!(v.page_size, DEFAULT_PAGE_SIZE);
        assert!(v.sort.is_empty());
        // Missing everything is the default view.
        let d = SavedView::from_json("{}").unwrap();
        assert!(d.is_default());
        assert_eq!(SavedView::from_json("not json"), None);
        assert_eq!(SavedView::from_json("[1]"), None);
        assert_eq!(SavedView::from_json(r#"{"version":99}"#), None);
        assert!(SavedView::of(&st()).is_default());
        assert!(st().is_default());
        let mut s = st();
        s.page = 3;
        assert!(s.is_default(), "the page is not part of a view");
        s.set_page_size(25);
        assert!(!s.is_default());
    }

    // ----- sources -----

    #[test]
    fn a_client_source_never_asks_for_more() {
        let items = many(100, 1);
        let s = st();
        let v = apply(&items, &s);
        assert!(!needs_more(&s, &Source::Client, 100, &v));
        let done = Source::Cursor {
            next: None,
            total: Some(100),
        };
        assert!(!needs_more(&s, &done, 100, &v));
        assert!(!done.has_more());
    }

    #[test]
    fn a_cursor_source_asks_when_the_person_nears_the_end() {
        let items = many(150, 1); // 3 pages of 50
        let mut s = st();
        let src = Source::Cursor {
            next: Some(150),
            total: Some(1284),
        };
        let v = apply(&items, &s);
        assert!(
            !needs_more(&s, &src, 150, &v),
            "page 1 of 3 is far from the end"
        );
        s.page = 1;
        assert!(
            needs_more(&s, &src, 150, &v),
            "page 2 of 3 is within one page of the end"
        );
        s.page = 2;
        assert!(needs_more(&s, &src, 150, &v));
        // 1,000 loaded rows: page one does not ask.
        let big = many(1000, 1);
        let vb = apply(&big, &st());
        assert!(!needs_more(&st(), &src, 1000, &vb));
    }

    /// A page that runs past the loaded rows asks for the next page even when the loaded rows look like more pages
    /// (the filter hides rows on the hub, so the local count cannot be trusted).
    #[test]
    fn a_page_that_is_not_fully_loaded_asks_for_more() {
        let items = many(200, 1); // four local pages, far from the end
        let mut s = st();
        let v = apply(&items, &s);
        let src = Source::Cursor {
            next: Some(50),
            total: Some(1000),
        };
        // Page 1 is fully loaded: nothing is missing on this side of the hub.
        assert!(!needs_more(&s, &src, 50, &v));
        // Page 2 is not: the next page is asked for even though a filter hides rows on the hub and the local count looks complete.
        s.page = 1;
        assert!(needs_more(&s, &src, 50, &v), "page 2 is not loaded");
        assert!(!needs_more(&s, &src, 100, &v), "page 2 is loaded now");
        // The last local page while the third is not loaded: the page on screen runs past the loaded rows.
        s.page = 3;
        assert!(
            needs_more(&s, &src, 150, &v),
            "page 4 is past the 150 loaded"
        );
    }

    #[test]
    fn a_narrowed_short_list_with_more_on_the_hub_asks_for_more() {
        let items = many(500, 1);
        let mut s = st();
        s.set_query("zzzznotfound");
        let v = apply(&items, &s);
        let src = Source::Cursor {
            next: Some(500),
            total: None,
        };
        assert!(needs_more(&s, &src, 500, &v));
        let none = Source::Cursor {
            next: None,
            total: None,
        };
        assert!(!needs_more(&s, &none, 500, &v));
    }

    #[test]
    fn the_cursor_label_says_how_much_is_loaded() {
        let items = many(50, 1);
        let v = apply(&items, &st());
        let p = paginate(&v, 0, 50);
        assert_eq!(Source::Client.label(&p, 50), "Showing 1 to 50 of 50");
        let src = Source::Cursor {
            next: Some(50),
            total: Some(1284),
        };
        assert_eq!(
            src.label(&p, 50),
            "Showing 1 to 50 of 50, 50 of 1,284 loaded, more on the hub"
        );
        let src = Source::Cursor {
            next: Some(50),
            total: None,
        };
        assert_eq!(
            src.label(&p, 50),
            "Showing 1 to 50 of 50, 50 loaded, more on the hub"
        );
        let end = Source::Cursor {
            next: None,
            total: Some(50),
        };
        assert_eq!(end.label(&p, 50), "Showing 1 to 50 of 50");
    }

    #[test]
    fn index_by_key_maps_keys_to_positions() {
        let items = many(5, 1);
        let m = index_by_key(&items);
        assert_eq!(m["job-3"], 3);
        assert_eq!(m.len(), 5);
    }

    // ----- query parsing -----

    #[test]
    fn parse_query_handles_quotes_dashes_and_fields() {
        let t = parse_query(r#"-a "b c" owner:"Ann Lee" d:e -"x y""#);
        assert_eq!(t.len(), 5);
        assert!(t[0].negated && t[0].term == Term::Text("a".into()));
        assert_eq!(t[1].term, Term::Text("b c".into()));
        assert_eq!(t[2].term, Term::Field("owner".into(), "ann lee".into()));
        assert_eq!(t[3].term, Term::Field("d".into(), "e".into()));
        assert!(t[4].negated && t[4].term == Term::Text("x y".into()));
        assert!(parse_query("   ").is_empty());
        assert!(parse_query("\"\"").is_empty());
        // An unterminated quote runs to the end.
        assert_eq!(
            parse_query("\"abc def")[0].term,
            Term::Text("abc def".into())
        );
        // `a:` and `:b` are plain text.
        assert_eq!(parse_query("a:")[0].term, Term::Text("a:".into()));
        assert_eq!(parse_query(":b")[0].term, Term::Text(":b".into()));
    }

    #[test]
    fn fold_keeps_the_char_count() {
        for s in ["Café", "ÀÉÎÕÜ", "ß straße", "İstanbul", "plain"] {
            assert_eq!(fold(s).chars().count(), s.chars().count(), "{s}");
        }
    }

    // ----- performance -----

    #[test]
    fn fifty_thousand_rows_search_sort_paginate_fast() {
        #[cfg(debug_assertions)]
        let n = 5_000;
        #[cfg(not(debug_assertions))]
        let n = 50_000;
        let items = many(n, 77);
        let mut s = st();
        s.set_query("build -cafe status:run");
        s.sort = vec![("owner", Dir::Asc), ("created", Dir::Desc)];
        s.set_filter("status", FilterOp::Not, vec!["cancelled".into()]);
        let t = std::time::Instant::now();
        let v = apply(&items, &s);
        let p = paginate(&v, 3, 100);
        let took = t.elapsed();
        assert!(v.matching() > 0 && v.matching() < n);
        assert!(p.pages >= 1);
        #[cfg(not(debug_assertions))]
        assert!(took.as_millis() < 150, "took {took:?}");
        #[cfg(debug_assertions)]
        let _ = took;
    }
}
