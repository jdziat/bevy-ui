//! Reserved-space layout: regions have sizes that never depend on live data. A state change, a streamed line or a
//! count that comes and goes must not move or resize any region (web probe:workspaces steps 10c and 10d, which
//! `LayoutStability` rewrites as a check over `Regions` snapshots).
//!
//! Rules ported from the web build:
//! - The sidebar is `sidebar_w` wide, clamped to 220 up to the smaller of 400 and 40 percent of the width
//!   (`probe-sidebar-width`, `clampSidebar`). A non-number falls back to 280.
//! - Below `NARROW_PX` (1000, the web `NARROW_PX` in store.ts) the sidebar is a 68 px rail, and the full sidebar
//!   opens over the work as a drawer (`min(340, width - 2 * gap)` wide), never beside it.
//! - The terminal region is sized in whole cells, so a layout change that does not cross a cell boundary sends the
//!   process no new size.
//! - The grid is inset from the terminal region by `TERMINAL_PAD_X` on the left and `TERMINAL_PAD_Y` on top, so no glyph
//!   touches the sidebar divider or the title bar. The inset comes off the cell count, and the region keeps its full
//!   background fill (the padding is the terminal's own colour, not a gap).

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn area(&self) -> f32 {
        self.w.max(0.0) * self.h.max(0.0)
    }
    /// The area two rects share; 0 when they only touch.
    pub fn overlap_area(&self, o: &Rect) -> f32 {
        let w = (self.right().min(o.right()) - self.x.max(o.x)).max(0.0);
        let h = (self.bottom().min(o.bottom()) - self.y.max(o.y)).max(0.0);
        w * h
    }
    /// True when the rect lies inside `outer` (a half pixel of float slack).
    pub fn inside(&self, outer: &Rect) -> bool {
        const EPS: f32 = 0.5;
        self.x >= outer.x - EPS
            && self.y >= outer.y - EPS
            && self.right() <= outer.right() + EPS
            && self.bottom() <= outer.bottom() + EPS
    }
}

/// How the sidebar is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarMode {
    /// Full sidebar beside the work (width 1000 and up).
    #[default]
    Full,
    /// A 68 px rail of tiles beside the work (narrower windows).
    Rail,
}

/// Every named region of the window, in logical pixels.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Regions {
    pub titlebar: Rect,
    /// The sidebar column: the full sidebar or the rail, per `mode`.
    pub sidebar: Rect,
    pub main: Rect,
    /// The part of `main` the terminal grid is drawn into.
    pub terminal: Rect,
    pub mode: SidebarMode,
    /// The full sidebar opened over the work when the window is narrow. An overlay: it is not part of the tiling.
    pub drawer: Option<Rect>,
}

/// The names of the regions, for reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionName {
    Titlebar,
    Sidebar,
    Main,
    Terminal,
    Drawer,
}

impl Regions {
    /// Every region that exists, named.
    pub fn named(&self) -> Vec<(RegionName, Rect)> {
        let mut v = vec![
            (RegionName::Titlebar, self.titlebar),
            (RegionName::Sidebar, self.sidebar),
            (RegionName::Main, self.main),
            (RegionName::Terminal, self.terminal),
        ];
        if let Some(d) = self.drawer {
            v.push((RegionName::Drawer, d));
        }
        v
    }
}

pub const TITLEBAR_H: f32 = 36.0;

/// The title bar's height at a text scale: `TITLEBAR_H` at 1 and below, and 8 px more than a 28 px control grown with the text above
/// (`max(36, 28 * scale + 8)`), so the window controls and the toolbar items are never cut off by the bar.
pub fn titlebar_h(text_scale: f32) -> f32 {
    let k = if text_scale.is_finite() {
        text_scale
    } else {
        1.0
    };
    TITLEBAR_H.max(28.0 * k + 8.0)
}

/// The unified toolbar of the macOS skin in a Liquid Glass theme (spec `g1-macos-glass.md` 4.1): 52 px high.
pub const TITLEBAR_H_GLASS: f32 = 52.0;

/// `titlebar_h` for a look: `glass` is true for the macOS skin in a Liquid Glass theme (`Tokens::macos_glass`), whose bar is
/// `max(52, 28 * scale + 8)`; every other pair keeps `titlebar_h`. The shell regions, the sidebar top and the pane top follow it.
pub fn titlebar_h_for(glass: bool, text_scale: f32) -> f32 {
    let bar = titlebar_h(text_scale);
    if glass {
        bar.max(TITLEBAR_H_GLASS)
    } else {
        bar
    }
}
/// The header bar of the GNOME skin in the Dark and Light themes (`Tokens::gnome_flat`, spec `g2-gnome.md` 2.4 and 4.1): an AdwHeaderBar
/// is 46 px and its 1 px bottom border makes 47.
pub const TITLEBAR_H_GNOME: f32 = 47.0;

/// `titlebar_h_for` for a look: `gnome_flat` is true for the GNOME skin in Dark or Light (`theme::is_gnome_flat`), whose bar is
/// `max(47, 28 * scale + 8)`; the others are `titlebar_h_for(glass, text_scale)` unchanged.
pub fn titlebar_h_look(glass: bool, gnome_flat: bool, text_scale: f32) -> f32 {
    if gnome_flat && !glass {
        titlebar_h(text_scale).max(TITLEBAR_H_GNOME)
    } else {
        titlebar_h_for(glass, text_scale)
    }
}
/// The caption row of the Windows skin in the Dark and Light themes (`Tokens::windows_fluent`, spec `g3-windows.md` 4.1): 32 px, the app
/// icon, the title and the three 46 x 32 caption buttons.
pub const TITLEBAR_CAPTION_H: f32 = 32.0;
/// The command bar under that row (spec 4.2, Plan A): 48 px, the commands, the view switcher, the counts and the status.
pub const TITLEBAR_COMMAND_H: f32 = 48.0;

fn scale_or_one(text_scale: f32) -> f32 {
    if text_scale.is_finite() {
        text_scale.max(1.0)
    } else {
        1.0
    }
}

/// The caption row's height at a text scale: 32 at 1 and below, growing with the text above.
pub fn titlebar_caption_h(text_scale: f32) -> f32 {
    TITLEBAR_CAPTION_H * scale_or_one(text_scale)
}

/// The command bar's height at a text scale: 48 at 1 and below, growing with the text above.
pub fn titlebar_command_h(text_scale: f32) -> f32 {
    TITLEBAR_COMMAND_H * scale_or_one(text_scale)
}

/// The whole title bar of the Windows skin in Dark or Light: the caption row and the command bar, 80 at scale 1.
pub fn titlebar_h_fluent(text_scale: f32) -> f32 {
    titlebar_caption_h(text_scale) + titlebar_command_h(text_scale)
}

/// `titlebar_h_look` for the Windows Fluent pair too: `fluent` is true for the Windows skin in Dark or Light
/// (`theme::is_windows_fluent`), whose bar is `titlebar_h_fluent`; every other look is `titlebar_h_look` unchanged.
pub fn titlebar_h_look_w(glass: bool, gnome_flat: bool, fluent: bool, text_scale: f32) -> f32 {
    if fluent && !glass && !gnome_flat {
        titlebar_h_fluent(text_scale)
    } else {
        titlebar_h_look(glass, gnome_flat, text_scale)
    }
}
/// The KDE Breeze pair's title bar (`Tokens::kde_flat`, spec `g4-kde.md` 2.4 and 4): three stacked rows, the 30 px title bar (icon, title,
/// caption glyphs), the 38 px toolbar (30 px flat buttons and the status button) and the 30 px view tab row (Term, Deck, Canvas, Command).
pub const TITLEBAR_KDE_TITLE_H: f32 = 30.0;
pub const TITLEBAR_KDE_TOOLBAR_H: f32 = 38.0;
pub const TITLEBAR_KDE_TABS_H: f32 = 30.0;

/// The KDE title bar row's height at a text scale: 30 at 1 and below, growing with the text above.
pub fn titlebar_kde_title_h(text_scale: f32) -> f32 {
    TITLEBAR_KDE_TITLE_H * scale_or_one(text_scale)
}

/// The KDE toolbar row's height at a text scale: 38 at 1 and below.
pub fn titlebar_kde_toolbar_h(text_scale: f32) -> f32 {
    TITLEBAR_KDE_TOOLBAR_H * scale_or_one(text_scale)
}

/// The KDE view tab row's height at a text scale: 30 at 1 and below.
pub fn titlebar_kde_tabs_h(text_scale: f32) -> f32 {
    TITLEBAR_KDE_TABS_H * scale_or_one(text_scale)
}

/// The whole KDE bar: the title bar, the toolbar and the tab row, 98 at scale 1.
pub fn titlebar_h_kde(text_scale: f32) -> f32 {
    titlebar_kde_title_h(text_scale)
        + titlebar_kde_toolbar_h(text_scale)
        + titlebar_kde_tabs_h(text_scale)
}

/// `titlebar_h_look_w` for the KDE Breeze pair too: `kde` is true for the KDE skin in Dark or Light (`theme::is_kde_flat`), whose bar is
/// `titlebar_h_kde`; the pairs are exclusive, so a glass, GNOME or Fluent flag wins over a stray one and every other look is unchanged.
pub fn titlebar_h_look_k(
    glass: bool,
    gnome_flat: bool,
    fluent: bool,
    kde: bool,
    text_scale: f32,
) -> f32 {
    if kde && !glass && !gnome_flat && !fluent {
        titlebar_h_kde(text_scale)
    } else {
        titlebar_h_look_w(glass, gnome_flat, fluent, text_scale)
    }
}
pub const SIDEBAR_MIN: f32 = 220.0;
pub const SIDEBAR_MAX: f32 = 400.0;
/// The width used when a stored value is not a number.
pub const SIDEBAR_DEFAULT: f32 = 280.0;
/// The sidebar width a skin starts with when no width was saved: 240 on macOS (a Mail or Notes source list), `SIDEBAR_DEFAULT`
/// elsewhere. A saved width still wins; a saved width equal to `SIDEBAR_DEFAULT` reads as "none saved", so macOS opens it at 240.
pub fn sidebar_default(skin: crate::skin::Skin) -> f32 {
    match skin {
        crate::skin::Skin::MacOs => SIDEBAR_DEFAULT_MACOS,
        _ => SIDEBAR_DEFAULT,
    }
}
/// The KDE Places width (g4-kde.md 2.2).
pub const SIDEBAR_DEFAULT_KDE: f32 = 240.0;
/// `sidebar_default` for the applied look: the KDE Breeze pair (`kde_flat`, the KDE skin in Dark or Light) starts at 240; the KDE skin in
/// High contrast or Liquid Glass keeps the 280 every other skin has (the G4 guards pin it).
pub fn sidebar_default_look(skin: crate::skin::Skin, kde_flat: bool) -> f32 {
    if kde_flat && skin == crate::skin::Skin::Kde {
        SIDEBAR_DEFAULT_KDE
    } else {
        sidebar_default(skin)
    }
}
/// The macOS sidebar default.
pub const SIDEBAR_DEFAULT_MACOS: f32 = 240.0;
/// What one Left or Right arrow on the resize handle moves.
pub const SIDEBAR_STEP: f32 = 24.0;
/// Below this width the sidebar is a rail and the full sidebar is a drawer (web `NARROW_PX`).
pub const NARROW_PX: f32 = 1000.0;
/// The rail's width (web `--side-w: 68px` under `data-rail`).
pub const RAIL_W: f32 = 68.0;
/// The rail's width in the macOS glass pair: its floating panel is 56 wide and inset 8 from the window's edge, so a 72 px region leaves
/// the 8 px gap to the pane that the column has (G1 U5/U11; spec 2.2).
pub const RAIL_W_GLASS: f32 = 72.0;
/// The inset of the terminal grid from the terminal region's left edge and top edge, in logical pixels.
/// The top inset of 11 puts the first terminal baseline on the "Agents" title baseline beside it (measured in a capture).
pub const TERMINAL_PAD_X: f32 = 8.0;
pub const TERMINAL_PAD_Y: f32 = 11.0;
/// The drawer's widest width and its inset from the window (web `.sidebar-drawer`).
pub const DRAWER_W: f32 = 340.0;
pub const DRAWER_INSET: f32 = 12.0;
/// The drawer of the macOS skin in a Liquid Glass theme is the sidebar's own floating panel: inset 8 from the window's left and bottom and
/// from the toolbar, 260 wide and at most 70 percent of the window (`sidebar::glass_drawer_geometry` draws the panel at the same rect), so
/// the region is the panel and a press anywhere outside it closes the drawer.
pub const GLASS_DRAWER_INSET: f32 = 8.0;
pub const GLASS_DRAWER_W: f32 = 260.0;
pub const GLASS_DRAWER_MAX_SHARE: f32 = 0.7;

/// The sidebar width range for a window this wide: 220 up to the smaller of 400 and 40 percent, floored to whole pixels.
/// A window too narrow for the minimum gets a range of exactly the width it has (never wider than the window).
pub fn sidebar_range(width: f32) -> (f32, f32) {
    let max = SIDEBAR_MAX
        .min((width * 0.4).floor())
        .max(SIDEBAR_MIN.min(width));
    (SIDEBAR_MIN.min(max), max)
}

/// Bring a width inside the range for this window.
pub fn clamp_sidebar(width: f32, sidebar_w: f32) -> f32 {
    let (lo, hi) = sidebar_range(width);
    let w = if sidebar_w.is_finite() {
        sidebar_w.round()
    } else {
        SIDEBAR_DEFAULT
    };
    w.clamp(lo, hi)
}

/// Read a stored sidebar width the way the web build did: empty, missing or not a number gives the default, anything
/// else is rounded and held to 220..=400.
pub fn parse_stored_sidebar(stored: Option<&str>) -> f32 {
    let n = stored
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|n| n.is_finite());
    match n {
        Some(n) => (n.round() as f32).clamp(SIDEBAR_MIN, SIDEBAR_MAX),
        None => SIDEBAR_DEFAULT,
    }
}

/// Is the sidebar a rail at this width?
pub fn is_narrow(width: f32) -> bool {
    width < NARROW_PX
}

/// The regions for a window of this size with the drawer closed. See `compute_with`.
pub fn compute(width: f32, height: f32, sidebar_w: f32) -> Regions {
    compute_with(width, height, sidebar_w, false)
}

/// The regions for a window of this size. The sidebar column is `sidebar_w` clamped to the range for the width, or the
/// rail below `NARROW_PX`. `drawer_open` only matters in a narrow window, where it adds the drawer overlay. The
/// titlebar, sidebar and main always tile the window exactly, with no gap and no overlap.
pub fn compute_with(width: f32, height: f32, sidebar_w: f32, drawer_open: bool) -> Regions {
    compute_with_bar(width, height, sidebar_w, drawer_open, TITLEBAR_H)
}

/// `compute_with` for a title bar `bar_h` high (`titlebar_h` at the text scale). Still tiles the window exactly.
pub fn compute_with_bar(
    width: f32,
    height: f32,
    sidebar_w: f32,
    drawer_open: bool,
    bar_h: f32,
) -> Regions {
    compute_with_look(width, height, sidebar_w, drawer_open, bar_h, false)
}

/// `compute_with_bar` for a look: `glass` is the macOS skin in a Liquid Glass theme, whose rail region is `RAIL_W_GLASS` wide.
pub fn compute_with_look(
    width: f32,
    height: f32,
    sidebar_w: f32,
    drawer_open: bool,
    bar_h: f32,
    glass: bool,
) -> Regions {
    compute_with_collapse(width, height, sidebar_w, drawer_open, bar_h, glass, false)
}

/// The sidebar is a rail in this window: a narrow window always, and a wide one the person collapsed (`collapsed`).
pub fn is_rail(width: f32, collapsed: bool) -> bool {
    is_narrow(width) || collapsed
}

/// `compute_with_look` with the sidebar collapsed by hand: in a wide window `collapsed` draws the rail (the same region a narrow
/// window has) and gives the width back to main; the drawer is still a narrow window's alone.
pub fn compute_with_collapse(
    width: f32,
    height: f32,
    sidebar_w: f32,
    drawer_open: bool,
    bar_h: f32,
    glass: bool,
    collapsed: bool,
) -> Regions {
    let width = width.max(0.0);
    let height = height.max(0.0);
    let narrow = is_narrow(width);
    let rail = is_rail(width, collapsed);
    let sw = if rail {
        (if glass { RAIL_W_GLASS } else { RAIL_W }).min(width)
    } else {
        clamp_sidebar(width, sidebar_w)
    };
    let titlebar_h = bar_h.max(0.0).min(height);
    let body_h = (height - titlebar_h).max(0.0);
    let main = Rect {
        x: sw,
        y: titlebar_h,
        w: (width - sw).max(0.0),
        h: body_h,
    };
    let drawer = (narrow && drawer_open).then(|| {
        if glass {
            let inset = GLASS_DRAWER_INSET;
            Rect {
                x: inset.min(width),
                y: titlebar_h + inset.min(body_h),
                w: GLASS_DRAWER_W.min(width * GLASS_DRAWER_MAX_SHARE),
                h: (body_h - 2.0 * inset).max(0.0),
            }
        } else {
            Rect {
                x: DRAWER_INSET.min(width),
                y: titlebar_h + DRAWER_INSET.min(body_h),
                w: DRAWER_W.min((width - 2.0 * DRAWER_INSET).max(0.0)),
                h: (body_h - 2.0 * DRAWER_INSET).max(0.0),
            }
        }
    });
    Regions {
        titlebar: Rect {
            x: 0.0,
            y: 0.0,
            w: width,
            h: titlebar_h,
        },
        sidebar: Rect {
            x: 0.0,
            y: titlebar_h,
            w: sw,
            h: body_h,
        },
        main,
        terminal: main,
        mode: if rail {
            SidebarMode::Rail
        } else {
            SidebarMode::Full
        },
        drawer,
    }
}

/// The terminal region less the grid inset, in whole cells, given the cell size in logical pixels. Never zero while the
/// region has room for one cell; a degenerate cell size gives (0, 0).
pub fn terminal_cells(regions: &Regions, cell_w: f32, cell_h: f32) -> (u16, u16) {
    if !(cell_w > 0.0 && cell_h > 0.0) {
        return (0, 0);
    }
    let cols = ((regions.terminal.w - TERMINAL_PAD_X) / cell_w)
        .floor()
        .clamp(0.0, u16::MAX as f32) as u16;
    let rows = ((regions.terminal.h - TERMINAL_PAD_Y) / cell_h)
        .floor()
        .clamp(0.0, u16::MAX as f32) as u16;
    (cols, rows)
}

/// The rect the terminal grid covers exactly: whole cells, from the terminal region's top-left corner moved in by the inset.
pub fn terminal_grid_rect(regions: &Regions, cell_w: f32, cell_h: f32) -> Rect {
    let (c, r) = terminal_cells(regions, cell_w, cell_h);
    Rect {
        x: regions.terminal.x + TERMINAL_PAD_X,
        y: regions.terminal.y + TERMINAL_PAD_Y,
        w: c as f32 * cell_w,
        h: r as f32 * cell_h,
    }
}

/// How a region differs between two snapshots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The origin moved.
    Moved,
    /// The width or height changed.
    Resized,
    /// The region exists in one snapshot and not the other.
    Appeared,
}

/// One region that did not hold still.
#[derive(Debug, Clone, PartialEq)]
pub struct Violation {
    /// The snapshot index in the sequences.
    pub index: usize,
    pub region: RegionName,
    pub change: Change,
    pub before: Option<Rect>,
    pub after: Option<Rect>,
}

/// Checks that regions hold still while live data changes: the Rust form of web probe:workspaces steps 10c ("nothing
/// moves when agents change state") and 10d ("nothing moves while a harness streams output and changes state").
/// Positions and sizes are compared to within half a pixel, as the web probe compared whole rounded pixels.
pub struct LayoutStability;

impl LayoutStability {
    const EPS: f32 = 0.5;

    fn differs(a: &Rect, b: &Rect) -> Option<Change> {
        let close = |x: f32, y: f32| (x - y).abs() <= Self::EPS;
        if !close(a.w, b.w) || !close(a.h, b.h) {
            Some(Change::Resized)
        } else if !close(a.x, b.x) || !close(a.y, b.y) {
            Some(Change::Moved)
        } else {
            None
        }
    }

    /// Compare two snapshots, region by region.
    fn diff_one(index: usize, before: &Regions, after: &Regions, out: &mut Vec<Violation>) {
        let (b, a) = (before.named(), after.named());
        for (name, rb) in &b {
            match a.iter().find(|(n, _)| n == name) {
                Some((_, ra)) => {
                    if let Some(change) = Self::differs(rb, ra) {
                        out.push(Violation {
                            index,
                            region: *name,
                            change,
                            before: Some(*rb),
                            after: Some(*ra),
                        });
                    }
                }
                None => out.push(Violation {
                    index,
                    region: *name,
                    change: Change::Appeared,
                    before: Some(*rb),
                    after: None,
                }),
            }
        }
        for (name, ra) in &a {
            if !b.iter().any(|(n, _)| n == name) {
                out.push(Violation {
                    index,
                    region: *name,
                    change: Change::Appeared,
                    before: None,
                    after: Some(*ra),
                });
            }
        }
    }

    /// Compare two sequences snapshot by snapshot (`before[i]` against `after[i]`) and report every region that moved,
    /// changed size or appeared or vanished. A sequence of a different length reports nothing for the missing tail;
    /// callers pair equal-length sequences.
    pub fn compare(before: &[Regions], after: &[Regions]) -> Vec<Violation> {
        let mut out = Vec::new();
        for (i, (b, a)) in before.iter().zip(after.iter()).enumerate() {
            Self::diff_one(i, b, a, &mut out);
        }
        out
    }

    /// The probe's own question: do all snapshots in one sequence equal the first? (The web probe collected the
    /// geometry after each state flip and asserted the set of distinct values had size one.)
    pub fn all_equal(seq: &[Regions]) -> Vec<Violation> {
        let mut out = Vec::new();
        if let Some(first) = seq.first() {
            for (i, r) in seq.iter().enumerate().skip(1) {
                Self::diff_one(i, first, r, &mut out);
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The pane tree: how Focus view tiles agents. Ported from the web build's `logic.ts` "pane layout" section and the
// store.ts pane actions (tag `web-ui-final`). Pure data: no egui, no Bevy, no IO.
// ---------------------------------------------------------------------------------------------------------------------

/// An agent id in a leaf, or a negative id for an empty chooser pane (so the two never collide in one tree).
pub type PaneId = i64;

/// How a split arranges its two children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitDir {
    /// Side by side: `a` on the left, `b` on the right, with a vertical divider (web `row`).
    Row,
    /// Stacked: `a` on top, `b` below, with a horizontal divider (web `col`).
    Col,
}

/// One side of a split.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    A,
    B,
}

/// The four arrow directions, for moving focus between panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir4 {
    Left,
    Right,
    Up,
    Down,
}

/// A tiling of the work area. Leaves are agents; splits arrange two children. `ratio` is the fraction of the split
/// given to `a`, so a divider drag is one number to change.
#[derive(Debug, Clone, PartialEq)]
pub enum PaneNode {
    Leaf(PaneId),
    /// A chooser pane that has no agent yet.
    Empty(PaneId),
    Split {
        id: PaneId,
        dir: SplitDir,
        ratio: f32,
        a: Box<PaneNode>,
        b: Box<PaneNode>,
        /// One side shrunk to a spine. Presentation only: the leaves stay in the tree.
        collapsed: Option<Side>,
    },
}

/// The ratio range a divider keeps (web `setRatio`).
pub const RATIO_MIN: f32 = 0.15;
pub const RATIO_MAX: f32 = 0.85;
/// A new split is even.
pub const RATIO_DEFAULT: f32 = 0.5;
/// What one arrow key press on a divider moves, as a fraction of the split (web Divider onKeyDown).
pub const RATIO_STEP: f32 = 0.03;
/// The divider's width or height. It is the whole gap between two panes, so it is also the hit target (at least 8 px).
pub const DIVIDER_W: f32 = 8.0;
/// A collapsed side's spine width or height.
pub const SPINE_W: f32 = 28.0;
/// The smallest a pane may be along the split axis while the window has room for both panes.
pub const PANE_MIN_W: f32 = 96.0;
pub const PANE_MIN_H: f32 = 64.0;

impl PaneNode {
    /// The pane id this node carries.
    pub fn id(&self) -> PaneId {
        match self {
            PaneNode::Leaf(id) | PaneNode::Empty(id) => *id,
            PaneNode::Split { id, .. } => *id,
        }
    }

    /// Every agent in the layout, left to right and top to bottom. Empty chooser panes are omitted.
    pub fn leaves(&self) -> Vec<PaneId> {
        match self {
            PaneNode::Leaf(id) => vec![*id],
            PaneNode::Empty(_) => vec![],
            PaneNode::Split { a, b, .. } => {
                let mut v = a.leaves();
                v.extend(b.leaves());
                v
            }
        }
    }

    /// Every pane slot, including empty chooser panes, in reading order.
    pub fn slots(&self) -> Vec<PaneId> {
        match self {
            PaneNode::Split { a, b, .. } => {
                let mut v = a.slots();
                v.extend(b.slots());
                v
            }
            n => vec![n.id()],
        }
    }

    pub fn has_leaf(&self, id: PaneId) -> bool {
        match self {
            PaneNode::Leaf(l) => *l == id,
            PaneNode::Empty(_) => false,
            PaneNode::Split { a, b, .. } => a.has_leaf(id) || b.has_leaf(id),
        }
    }

    /// Replace an empty pane with a real agent leaf.
    pub fn fill_empty(&self, pane: PaneId, agent: PaneId) -> PaneNode {
        match self {
            PaneNode::Empty(id) if *id == pane => PaneNode::Leaf(agent),
            PaneNode::Split {
                id,
                dir,
                ratio,
                a,
                b,
                collapsed,
            } => PaneNode::Split {
                id: *id,
                dir: *dir,
                ratio: *ratio,
                a: Box::new(a.fill_empty(pane, agent)),
                b: Box::new(b.fill_empty(pane, agent)),
                collapsed: *collapsed,
            },
            n => n.clone(),
        }
    }

    /// Swap one agent for another everywhere it appears.
    pub fn replace_leaf(&self, from: PaneId, to: PaneId) -> PaneNode {
        match self {
            PaneNode::Leaf(id) if *id == from => PaneNode::Leaf(to),
            PaneNode::Split {
                id,
                dir,
                ratio,
                a,
                b,
                collapsed,
            } => PaneNode::Split {
                id: *id,
                dir: *dir,
                ratio: *ratio,
                a: Box::new(a.replace_leaf(from, to)),
                b: Box::new(b.replace_leaf(from, to)),
                collapsed: *collapsed,
            },
            n => n.clone(),
        }
    }

    /// Replace the leaf showing `target` with a split of `target` and `other`, `other` going second.
    pub fn split_leaf(&self, target: PaneId, other: PaneId, dir: SplitDir, id: PaneId) -> PaneNode {
        self.split_about(target, &PaneNode::Leaf(other), dir, id)
    }

    /// Like `split_leaf` with any node as the second child (the chooser uses an empty pane).
    pub fn split_about(
        &self,
        target: PaneId,
        other: &PaneNode,
        dir: SplitDir,
        id: PaneId,
    ) -> PaneNode {
        match self {
            PaneNode::Leaf(l) if *l == target => PaneNode::Split {
                id,
                dir,
                ratio: RATIO_DEFAULT,
                a: Box::new(self.clone()),
                b: Box::new(other.clone()),
                collapsed: None,
            },
            PaneNode::Split {
                id: sid,
                dir: sdir,
                ratio,
                a,
                b,
                collapsed,
            } => PaneNode::Split {
                id: *sid,
                dir: *sdir,
                ratio: *ratio,
                a: Box::new(a.split_about(target, other, dir, id)),
                b: Box::new(b.split_about(target, other, dir, id)),
                collapsed: *collapsed,
            },
            n => n.clone(),
        }
    }

    /// The id of the split that directly contains the leaf `id` as one of its two children, if any.
    pub fn parent_of(&self, id: PaneId) -> Option<PaneId> {
        match self {
            PaneNode::Split { id: sid, a, b, .. } => {
                let child = |c: &PaneNode| matches!(c, PaneNode::Leaf(l) if *l == id);
                if child(a) || child(b) {
                    Some(*sid)
                } else {
                    a.parent_of(id).or_else(|| b.parent_of(id))
                }
            }
            _ => None,
        }
    }

    /// Drop a pane (leaf or empty), collapsing splits left with one child. None when nothing is left.
    pub fn remove_leaf(&self, id: PaneId) -> Option<PaneNode> {
        match self {
            PaneNode::Leaf(l) | PaneNode::Empty(l) => (*l != id).then(|| self.clone()),
            PaneNode::Split {
                id: sid,
                dir,
                ratio,
                a,
                b,
                collapsed,
            } => match (a.remove_leaf(id), b.remove_leaf(id)) {
                (None, b) => b,
                (a, None) => a,
                (Some(a), Some(b)) => Some(PaneNode::Split {
                    id: *sid,
                    dir: *dir,
                    ratio: *ratio,
                    a: Box::new(a),
                    b: Box::new(b),
                    collapsed: *collapsed,
                }),
            },
        }
    }

    /// Replace a split with just one of its sides, dropping the other.
    pub fn unsplit(&self, split_id: PaneId, keep: Side) -> PaneNode {
        match self {
            PaneNode::Split {
                id,
                dir,
                ratio,
                a,
                b,
                collapsed,
            } => {
                if *id == split_id {
                    return match keep {
                        Side::A => (**a).clone(),
                        Side::B => (**b).clone(),
                    };
                }
                PaneNode::Split {
                    id: *id,
                    dir: *dir,
                    ratio: *ratio,
                    a: Box::new(a.unsplit(split_id, keep)),
                    b: Box::new(b.unsplit(split_id, keep)),
                    collapsed: *collapsed,
                }
            }
            n => n.clone(),
        }
    }

    /// The subtree kept when a split collapses onto one side, found anywhere in the tree.
    pub fn kept_side(&self, split_id: PaneId, keep: Side) -> Option<PaneNode> {
        match self {
            PaneNode::Split { id, a, b, .. } => {
                if *id == split_id {
                    Some(match keep {
                        Side::A => (**a).clone(),
                        Side::B => (**b).clone(),
                    })
                } else {
                    a.kept_side(split_id, keep)
                        .or_else(|| b.kept_side(split_id, keep))
                }
            }
            _ => None,
        }
    }

    /// Set a split's ratio, held to `RATIO_MIN..=RATIO_MAX`. A non-number changes nothing.
    pub fn set_ratio(&self, split_id: PaneId, ratio: f32) -> PaneNode {
        if !ratio.is_finite() {
            return self.clone();
        }
        self.map_split(split_id, &|n| {
            if let PaneNode::Split { ratio: r, .. } = n {
                *r = ratio.clamp(RATIO_MIN, RATIO_MAX);
            }
        })
    }

    /// Drop leaves whose agents are gone. None when the layout empties out.
    pub fn prune(&self, valid: &std::collections::HashSet<PaneId>) -> Option<PaneNode> {
        match self {
            PaneNode::Empty(_) => Some(self.clone()),
            PaneNode::Leaf(id) => valid.contains(id).then(|| self.clone()),
            PaneNode::Split {
                id,
                dir,
                ratio,
                a,
                b,
                collapsed,
            } => match (a.prune(valid), b.prune(valid)) {
                (None, b) => b,
                (a, None) => a,
                (Some(a), Some(b)) => Some(PaneNode::Split {
                    id: *id,
                    dir: *dir,
                    ratio: *ratio,
                    a: Box::new(a),
                    b: Box::new(b),
                    collapsed: *collapsed,
                }),
            },
        }
    }

    /// Split ids in the tree, so a caller can hand out a fresh one without colliding.
    pub fn split_ids(&self) -> Vec<PaneId> {
        match self {
            PaneNode::Split { id, a, b, .. } => {
                let mut v = vec![*id];
                v.extend(a.split_ids());
                v.extend(b.split_ids());
                v
            }
            _ => vec![],
        }
    }

    /// Collapse one side of a split to a spine. Leaves stay in the tree, so the agent, tabs and process are untouched.
    pub fn collapse_split(&self, split_id: PaneId, side: Side) -> PaneNode {
        self.map_split(split_id, &|n| {
            if let PaneNode::Split { collapsed, .. } = n {
                *collapsed = Some(side);
            }
        })
    }

    /// Restore a collapsed side to its remembered ratio.
    pub fn expand_split(&self, split_id: PaneId) -> PaneNode {
        self.map_split(split_id, &|n| {
            if let PaneNode::Split { collapsed, .. } = n {
                *collapsed = None;
            }
        })
    }

    /// The split whose spine holds `id`, that is the one collapsed to show it, if any.
    pub fn collapsed_parent(&self, id: PaneId) -> Option<PaneId> {
        match self {
            PaneNode::Split {
                id: sid,
                a,
                b,
                collapsed,
                ..
            } => {
                let side = match collapsed {
                    Some(Side::A) => Some(a),
                    Some(Side::B) => Some(b),
                    None => None,
                };
                if side.is_some_and(|s| s.slots().contains(&id)) {
                    Some(*sid)
                } else {
                    a.collapsed_parent(id).or_else(|| b.collapsed_parent(id))
                }
            }
            _ => None,
        }
    }

    /// Move a pane: delete its leaf and insert it after `target` (on `dir`'s side), in one edit. The agent keeps its id,
    /// so nothing is duplicated. Returns the tree unchanged when the move is a no-op (same pane or an unknown target).
    pub fn move_leaf(
        &self,
        id: PaneId,
        target: PaneId,
        dir: SplitDir,
        new_split_id: PaneId,
    ) -> PaneNode {
        if id == target || !self.has_leaf(id) || !self.has_leaf(target) {
            return self.clone();
        }
        match self.remove_leaf(id) {
            None => self.clone(),
            Some(removed) => removed.split_leaf(target, id, dir, new_split_id),
        }
    }

    fn map_split(&self, split_id: PaneId, f: &dyn Fn(&mut PaneNode)) -> PaneNode {
        match self {
            PaneNode::Split {
                id,
                dir,
                ratio,
                a,
                b,
                collapsed,
            } => {
                let mut me = PaneNode::Split {
                    id: *id,
                    dir: *dir,
                    ratio: *ratio,
                    a: Box::new(a.map_split(split_id, f)),
                    b: Box::new(b.map_split(split_id, f)),
                    collapsed: *collapsed,
                };
                if *id == split_id {
                    f(&mut me);
                }
                me
            }
            n => n.clone(),
        }
    }

    fn split_ratio(&self, split_id: PaneId) -> Option<f32> {
        match self {
            PaneNode::Split {
                id, ratio, a, b, ..
            } => {
                if *id == split_id {
                    Some(*ratio)
                } else {
                    a.split_ratio(split_id).or_else(|| b.split_ratio(split_id))
                }
            }
            _ => None,
        }
    }
}

/// The chooser pane id a tree gets next: negative, so it never collides with an agent id.
pub fn fresh_pane_id(used: &std::collections::HashSet<PaneId>) -> PaneId {
    let mut id = -1;
    while used.contains(&id) {
        id -= 1;
    }
    id
}

/// What a pane rect holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneKind {
    Leaf,
    Empty,
}

/// One pane's place in the work area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneRect {
    pub id: PaneId,
    pub kind: PaneKind,
    pub rect: Rect,
}

/// The divider between two panes. `rect` is the whole gap and the hit target (`DIVIDER_W` across).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DividerRect {
    pub split: PaneId,
    pub dir: SplitDir,
    pub rect: Rect,
    /// The whole area the split fills, so a drag can turn a pointer position into a ratio.
    pub bounds: Rect,
    pub ratio: f32,
}

/// A collapsed side, drawn as a thin spine that expands it again.
#[derive(Debug, Clone, PartialEq)]
pub struct SpineRect {
    pub split: PaneId,
    pub side: Side,
    pub rect: Rect,
    /// The agents folded into the spine, for its label.
    pub agents: Vec<PaneId>,
}

/// Where every pane, divider and spine goes. Together they tile the area exactly.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PaneGeometry {
    pub panes: Vec<PaneRect>,
    pub dividers: Vec<DividerRect>,
    pub spines: Vec<SpineRect>,
}

impl PaneGeometry {
    pub fn pane(&self, id: PaneId) -> Option<&PaneRect> {
        self.panes.iter().find(|p| p.id == id)
    }
}

/// The two child sizes of a split `total` long: the divider takes `DIVIDER_W`, `a` gets `ratio` of the rest, and both
/// children keep their minimum while the area has room for both. Whole pixels, and `a + DIVIDER_W + b == total` (an area
/// shorter than a divider gives all of it to `a`).
pub fn split_sizes(total: f32, ratio: f32, min_a: f32, min_b: f32) -> (f32, f32) {
    let total = if total.is_finite() {
        total.max(0.0)
    } else {
        0.0
    };
    let avail = (total - DIVIDER_W).max(0.0);
    let r = if ratio.is_finite() {
        ratio.clamp(RATIO_MIN, RATIO_MAX)
    } else {
        RATIO_DEFAULT
    };
    let a = if avail >= min_a + min_b {
        (avail * r).round().clamp(min_a, avail - min_b)
    } else {
        (avail * r).round().clamp(0.0, avail)
    };
    (a, avail - a)
}

fn min_along(dir: SplitDir) -> f32 {
    match dir {
        SplitDir::Row => PANE_MIN_W,
        SplitDir::Col => PANE_MIN_H,
    }
}

impl PaneNode {
    /// Lay the tree out inside `area`.
    pub fn geometry(&self, area: Rect) -> PaneGeometry {
        let mut g = PaneGeometry::default();
        self.lay(area, &mut g);
        g
    }

    fn lay(&self, area: Rect, g: &mut PaneGeometry) {
        match self {
            PaneNode::Leaf(id) => g.panes.push(PaneRect {
                id: *id,
                kind: PaneKind::Leaf,
                rect: area,
            }),
            PaneNode::Empty(id) => g.panes.push(PaneRect {
                id: *id,
                kind: PaneKind::Empty,
                rect: area,
            }),
            PaneNode::Split {
                id,
                dir,
                ratio,
                a,
                b,
                collapsed,
            } => {
                let total = match dir {
                    SplitDir::Row => area.w,
                    SplitDir::Col => area.h,
                };
                if let Some(side) = collapsed {
                    let spine = SPINE_W.min(total.max(0.0));
                    let (spine_rect, full_rect, kept, full_node) = match side {
                        Side::A => {
                            let (s, f) = cut_at(area, *dir, spine);
                            (s, f, a, b)
                        }
                        Side::B => {
                            let (f, s) = cut_at(area, *dir, total - spine);
                            (s, f, b, a)
                        }
                    };
                    g.spines.push(SpineRect {
                        split: *id,
                        side: *side,
                        rect: spine_rect,
                        agents: kept.leaves(),
                    });
                    full_node.lay(full_rect, g);
                    return;
                }
                let min = min_along(*dir);
                let (size_a, _) = split_sizes(total, *ratio, min, min);
                let (rect_a, rest) = cut_at(area, *dir, size_a);
                let (handle, rect_b) = cut_at(rest, *dir, DIVIDER_W);
                g.dividers.push(DividerRect {
                    split: *id,
                    dir: *dir,
                    rect: handle,
                    bounds: area,
                    ratio: *ratio,
                });
                a.lay(rect_a, g);
                b.lay(rect_b, g);
            }
        }
    }
}

/// Cut `area` `at` pixels along the split axis (held to the area): the first part and the rest.
fn cut_at(area: Rect, dir: SplitDir, at: f32) -> (Rect, Rect) {
    match dir {
        SplitDir::Row => {
            let at = at.clamp(0.0, area.w.max(0.0));
            (
                Rect { w: at, ..area },
                Rect {
                    x: area.x + at,
                    w: area.w - at,
                    ..area
                },
            )
        }
        SplitDir::Col => {
            let at = at.clamp(0.0, area.h.max(0.0));
            (
                Rect { h: at, ..area },
                Rect {
                    y: area.y + at,
                    h: area.h - at,
                    ..area
                },
            )
        }
    }
}

/// Which edge of a pane a drag is over: the nearest side of `pane` to `pointer` (web `dragOver`). `dir` is the split the drop
/// makes (a left or right edge makes a row, a top or bottom edge a column) and `before` is `Side::A` for the left and top
/// edges, where the dragged pane goes first. None when the pointer is outside the pane.
pub fn drop_edge(pane: Rect, pointer: (f32, f32)) -> Option<(SplitDir, Side)> {
    if pane.w <= 0.0 || pane.h <= 0.0 {
        return None;
    }
    let inside = pointer.0 >= pane.x
        && pointer.0 < pane.right()
        && pointer.1 >= pane.y
        && pointer.1 < pane.bottom();
    if !inside {
        return None;
    }
    let dx = (pointer.0 - pane.x) / pane.w - 0.5;
    let dy = (pointer.1 - pane.y) / pane.h - 0.5;
    Some(if dx.abs() > dy.abs() {
        (SplitDir::Row, if dx < 0.0 { Side::A } else { Side::B })
    } else {
        (SplitDir::Col, if dy < 0.0 { Side::A } else { Side::B })
    })
}

/// The part of `pane` a drop on `edge` would take: the half on that side.
pub fn drop_zone(pane: Rect, edge: (SplitDir, Side)) -> Rect {
    match edge {
        (SplitDir::Row, Side::A) => Rect {
            w: pane.w / 2.0,
            ..pane
        },
        (SplitDir::Row, Side::B) => Rect {
            x: pane.x + pane.w / 2.0,
            w: pane.w / 2.0,
            ..pane
        },
        (SplitDir::Col, Side::A) => Rect {
            h: pane.h / 2.0,
            ..pane
        },
        (SplitDir::Col, Side::B) => Rect {
            y: pane.y + pane.h / 2.0,
            h: pane.h / 2.0,
            ..pane
        },
    }
}

/// The ratio a pointer at `pointer` (along the split axis, in the same space as `bounds`) asks for.
pub fn ratio_at(bounds: Rect, dir: SplitDir, pointer: f32) -> f32 {
    let (start, total) = match dir {
        SplitDir::Row => (bounds.x, bounds.w),
        SplitDir::Col => (bounds.y, bounds.h),
    };
    let avail = total - DIVIDER_W;
    if avail <= 0.0 || !pointer.is_finite() {
        return RATIO_DEFAULT;
    }
    ((pointer - start - DIVIDER_W / 2.0) / avail).clamp(RATIO_MIN, RATIO_MAX)
}

/// The stateful pane tree of Focus view: the tiling, which pane has focus and which chooser is open. Every action is a
/// store.ts function (`splitPane`, `addPane`, `choosePaneAgent`, `cancelChooser`, `closeSplit`, `setPaneRatio`,
/// `collapsePane`, `expandPane`, `movePane`, `focusPane`, `closePane`) with its focus rules kept.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PaneTree {
    root: Option<PaneNode>,
    focused: Option<PaneId>,
    chooser: Option<PaneId>,
}

impl PaneTree {
    pub fn new() -> Self {
        Self::default()
    }

    /// One agent filling the area.
    pub fn single(agent: PaneId) -> Self {
        Self {
            root: Some(PaneNode::Leaf(agent)),
            focused: Some(agent),
            chooser: None,
        }
    }

    pub fn root(&self) -> Option<&PaneNode> {
        self.root.as_ref()
    }
    pub fn focused(&self) -> Option<PaneId> {
        self.focused
    }
    pub fn chooser(&self) -> Option<PaneId> {
        self.chooser
    }
    pub fn leaves(&self) -> Vec<PaneId> {
        self.root.as_ref().map(PaneNode::leaves).unwrap_or_default()
    }
    pub fn slots(&self) -> Vec<PaneId> {
        self.root.as_ref().map(PaneNode::slots).unwrap_or_default()
    }

    /// The geometry of the tree in `area`. An empty tree has none.
    pub fn geometry(&self, area: Rect) -> PaneGeometry {
        self.root
            .as_ref()
            .map(|r| r.geometry(area))
            .unwrap_or_default()
    }

    fn fresh_split_id(&self) -> PaneId {
        self.root
            .as_ref()
            .map(|r| r.split_ids().into_iter().max().map_or(1, |m| m.max(0) + 1))
            .unwrap_or(1)
    }

    /// Focus a pane that is in the tree (a leaf or the open chooser). Anything else changes nothing.
    pub fn focus(&mut self, id: PaneId) -> bool {
        if self.slots().contains(&id) {
            self.focused = Some(id);
            true
        } else {
            false
        }
    }

    /// Split the focused agent's pane with `other`, which goes second (web `splitPane`). Refused when nothing is focused,
    /// when `other` is already on screen, or when the focused pane is a chooser.
    pub fn split(&mut self, dir: SplitDir, other: PaneId) -> bool {
        let Some(sel) = self.focused else {
            return false;
        };
        let base = self.root.clone().unwrap_or(PaneNode::Leaf(sel));
        if !base.has_leaf(sel) || base.has_leaf(other) {
            return false;
        }
        let id = {
            let tmp = Self {
                root: Some(base.clone()),
                ..Self::default()
            };
            tmp.fresh_split_id()
        };
        self.root = Some(base.split_leaf(sel, other, dir, id));
        self.focused = Some(sel);
        true
    }

    /// Open a chooser in a new empty pane beside the focused one (web `addPane`). A chooser already open is just focused.
    pub fn add_pane(&mut self) -> Option<PaneId> {
        if let (Some(open), Some(root)) = (self.chooser, &self.root)
            && root.slots().contains(&open)
        {
            self.focused = Some(open);
            return Some(open);
        }
        self.chooser = None;
        let sel = self.focused.filter(|f| *f >= 0)?;
        let cur = self.root.clone();
        let anchor = match &cur {
            Some(c) if c.has_leaf(sel) => sel,
            Some(c) => c.leaves().first().copied().unwrap_or(sel),
            None => sel,
        };
        let base = match cur {
            Some(c) if c.has_leaf(anchor) => c,
            _ => PaneNode::Leaf(sel),
        };
        let mut used: std::collections::HashSet<PaneId> = base.leaves().into_iter().collect();
        used.extend(base.slots());
        used.extend(base.split_ids());
        let pane = fresh_pane_id(&used);
        let split_id = Self {
            root: Some(base.clone()),
            ..Self::default()
        }
        .fresh_split_id();
        let target = if base.has_leaf(anchor) { anchor } else { sel };
        self.root = Some(base.split_about(target, &PaneNode::Empty(pane), SplitDir::Row, split_id));
        self.focused = Some(pane);
        self.chooser = Some(pane);
        Some(pane)
    }

    /// Put an existing agent into the pane whose chooser is open. Refused when the agent is already shown.
    pub fn choose(&mut self, agent: PaneId) -> bool {
        let (Some(pane), Some(cur)) = (self.chooser, &self.root) else {
            return false;
        };
        if cur.has_leaf(agent) {
            return false;
        }
        self.root = Some(cur.fill_empty(pane, agent));
        self.chooser = None;
        self.focused = Some(agent);
        true
    }

    /// Close an empty chooser pane without touching any agent (web `cancelChooser`).
    pub fn cancel_chooser(&mut self) {
        let pane = self.chooser.take();
        let (Some(pane), Some(cur)) = (pane, self.root.clone()) else {
            return;
        };
        self.root = cur.remove_leaf(pane);
        self.focused = self.root.as_ref().and_then(|r| r.leaves().first().copied());
    }

    /// Drop a pane entirely; its divider goes with it. Focus moves to the first remaining agent when the closed pane had
    /// it, or stays on an open chooser. Returns the agent now first in reading order.
    pub fn close(&mut self, id: PaneId) -> Option<PaneId> {
        let cur = self.root.clone()?;
        let next = cur.remove_leaf(id);
        if let Some(ch) = self.chooser
            && !next.as_ref().is_some_and(|n| n.slots().contains(&ch))
        {
            self.chooser = None;
        }
        let survivor = next.as_ref().and_then(|n| n.leaves().first().copied());
        let fallback = survivor.or_else(|| {
            self.chooser
                .filter(|c| next.as_ref().is_some_and(|n| n.slots().contains(c)))
        });
        if self.focused == Some(id) {
            self.focused = fallback;
        }
        self.root = next;
        survivor
    }

    /// Drop the divider of `split`, giving its space to the side kept; focus goes to the first agent of that side.
    pub fn close_split(&mut self, split: PaneId, keep: Side) {
        let Some(cur) = self.root.clone() else {
            return;
        };
        let next = cur.unsplit(split, keep);
        if let Some(ch) = self.chooser
            && !next.slots().contains(&ch)
        {
            self.chooser = None;
        }
        let kept = cur.kept_side(split, keep);
        let survivor = kept
            .and_then(|k| k.leaves().first().copied())
            .or_else(|| next.leaves().first().copied());
        self.root = Some(next);
        if survivor.is_some() {
            self.focused = survivor;
        }
    }

    /// Set a split's ratio (held to 15 to 85 percent).
    pub fn resize(&mut self, split: PaneId, ratio: f32) {
        if let Some(r) = &self.root {
            self.root = Some(r.set_ratio(split, ratio));
        }
    }

    /// Move a split's ratio by `delta` (an arrow key is `RATIO_STEP`).
    pub fn nudge(&mut self, split: PaneId, delta: f32) {
        if let Some(cur) = self.root.as_ref().and_then(|r| r.split_ratio(split)) {
            self.resize(split, cur + delta);
        }
    }

    /// Back to an even split.
    pub fn reset_ratio(&mut self, split: PaneId) {
        self.resize(split, RATIO_DEFAULT);
    }

    pub fn collapse(&mut self, split: PaneId, side: Side) {
        if let Some(r) = &self.root {
            self.root = Some(r.collapse_split(split, side));
        }
    }

    pub fn expand(&mut self, split: PaneId) {
        if let Some(r) = &self.root {
            self.root = Some(r.expand_split(split));
        }
    }

    /// Move `id` next to `target` on `dir`'s side; `Side::A` puts it before the target (left or top). Focus follows it.
    pub fn move_pane(&mut self, id: PaneId, target: PaneId, dir: SplitDir, before: Side) -> bool {
        let Some(cur) = self.root.clone() else {
            return false;
        };
        let split_id = self.fresh_split_id();
        let moved = cur.move_leaf(id, target, dir, split_id);
        if moved == cur {
            return false;
        }
        let placed = if before == Side::A {
            swap_leaves_order(&moved, id, target)
        } else {
            moved
        };
        self.root = Some(placed);
        self.focused = Some(id);
        true
    }

    /// Show `agent` in the focused pane, in the same slot, and keep the focus on it (the Focus view's "open this agent here").
    /// A chooser that is focused is filled instead. Refused (false) when nothing is focused or `agent` is already on screen.
    pub fn replace_focused(&mut self, agent: PaneId) -> bool {
        let (Some(focused), Some(root)) = (self.focused, self.root.as_ref()) else {
            return false;
        };
        if agent < 0 || root.has_leaf(agent) {
            return false;
        }
        if self.chooser == Some(focused) {
            return self.choose(agent);
        }
        if !root.has_leaf(focused) {
            return false;
        }
        self.root = Some(root.replace_leaf(focused, agent));
        self.focused = Some(agent);
        true
    }

    /// Drop leaves whose agents are gone, and move focus off a pane that vanished.
    pub fn prune(&mut self, valid: &std::collections::HashSet<PaneId>) {
        self.root = self.root.as_ref().and_then(|r| r.prune(valid));
        if let Some(ch) = self.chooser
            && !self.slots().contains(&ch)
        {
            self.chooser = None;
        }
        if self.focused.is_some_and(|f| !self.slots().contains(&f)) {
            self.focused = self.leaves().first().copied();
        }
    }

    /// The pane that gets focus when the arrow `dir` is pressed, by where the panes sit in `area`: the nearest pane
    /// beyond the focused one that shares part of its edge, else the nearest in that direction. None when there is
    /// nothing that way. Does not change focus; call `focus` with the answer.
    pub fn focus_target(&self, dir: Dir4, area: Rect) -> Option<PaneId> {
        let g = self.geometry(area);
        let cur = g.pane(self.focused?)?.rect;
        let mut best: Option<(f32, f32, PaneId)> = None;
        for p in &g.panes {
            if Some(p.id) == self.focused {
                continue;
            }
            let r = p.rect;
            // `gap`: the distance past the focused pane's edge in `dir`. `overlap`: how much of that edge the pane shares.
            let (gap, overlap) = match dir {
                Dir4::Left => (
                    cur.x - r.right(),
                    span(cur.y, cur.bottom(), r.y, r.bottom()),
                ),
                Dir4::Right => (
                    r.x - cur.right(),
                    span(cur.y, cur.bottom(), r.y, r.bottom()),
                ),
                Dir4::Up => (cur.y - r.bottom(), span(cur.x, cur.right(), r.x, r.right())),
                Dir4::Down => (r.y - cur.bottom(), span(cur.x, cur.right(), r.x, r.right())),
            };
            // Only panes wholly beyond the edge count; panes sharing part of the edge rank before the rest.
            if gap < -0.5 {
                continue;
            }
            let key = (if overlap > 0.0 { 0.0 } else { 1.0 }, gap.max(0.0));
            if best.is_none_or(|(t, d, _)| key.0 < t || (key.0 == t && key.1 < d)) {
                best = Some((key.0, key.1, p.id));
            }
        }
        best.map(|(_, _, id)| id)
    }

    /// Move focus one pane in `dir`. True when focus moved.
    pub fn focus_move(&mut self, dir: Dir4, area: Rect) -> bool {
        match self.focus_target(dir, area) {
            Some(id) => {
                self.focused = Some(id);
                true
            }
            None => false,
        }
    }

    /// Every split's ratio as plain data, to save with the window state.
    pub fn ratios(&self) -> Vec<(PaneId, f32)> {
        fn walk(n: &PaneNode, out: &mut Vec<(PaneId, f32)>) {
            if let PaneNode::Split {
                id, ratio, a, b, ..
            } = n
            {
                out.push((*id, *ratio));
                walk(a, out);
                walk(b, out);
            }
        }
        let mut out = Vec::new();
        if let Some(r) = &self.root {
            walk(r, &mut out);
        }
        out
    }

    /// Put saved ratios back on the splits that still exist; unknown ids are ignored.
    pub fn apply_ratios(&mut self, saved: &[(PaneId, f32)]) {
        for (id, r) in saved {
            self.resize(*id, *r);
        }
    }
}

/// A pane tree's ratios as plain text, `split:ratio` pairs joined by commas ("10:0.5,11:0.7"), to keep in the window state.
pub fn encode_ratios(ratios: &[(PaneId, f32)]) -> String {
    ratios
        .iter()
        .map(|(id, r)| format!("{id}:{r}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Read ratios saved by `encode_ratios`. A piece that is not `id:number` is skipped, and a ratio is held to 15 to 85 percent,
/// so a damaged value can never break a layout.
pub fn decode_ratios(text: &str) -> Vec<(PaneId, f32)> {
    text.split(',')
        .filter_map(|piece| {
            let (id, r) = piece.trim().split_once(':')?;
            let r: f32 = r.trim().parse().ok().filter(|r: &f32| r.is_finite())?;
            Some((id.trim().parse().ok()?, r.clamp(RATIO_MIN, RATIO_MAX)))
        })
        .collect()
}

/// How far two spans `a0..a1` and `b0..b1` overlap.
fn span(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    (a1.min(b1) - a0.max(b0)).max(0.0)
}

/// moveLeaf inserts after the target; a drop on the left or top edge swaps the pair (web `swapLeavesOrder`).
fn swap_leaves_order(n: &PaneNode, moved: PaneId, target: PaneId) -> PaneNode {
    let PaneNode::Split {
        id,
        dir,
        ratio,
        a,
        b,
        collapsed,
    } = n
    else {
        return n.clone();
    };
    let (la, lb) = (a.leaves(), b.leaves());
    let (a_target, b_target) = (la.contains(&target), lb.contains(&target));
    let (a_moved, b_moved) = (la.contains(&moved), lb.contains(&moved));
    let (na, nb) = if a_moved && b_target {
        (a.replace_leaf(moved, target), b.replace_leaf(target, moved))
    } else if b_moved && a_target {
        (a.replace_leaf(target, moved), b.replace_leaf(moved, target))
    } else {
        (
            swap_leaves_order(a, moved, target),
            swap_leaves_order(b, moved, target),
        )
    };
    PaneNode::Split {
        id: *id,
        dir: *dir,
        ratio: *ratio,
        a: Box::new(na),
        b: Box::new(nb),
        collapsed: *collapsed,
    }
}

/// The window laid out for the shell: the tiled regions plus the Focus view panes inside `main`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShellLayout {
    pub regions: Regions,
    /// The area the pane tree tiles: the main region.
    pub pane_area: Rect,
    pub panes: PaneGeometry,
}

impl ShellLayout {
    /// Every rect that tiles the window, named, for tests and reports: titlebar, sidebar, then each pane, divider and spine
    /// in `main`. The drawer is an overlay and is not among them.
    pub fn tiles(&self) -> Vec<Rect> {
        let mut v = vec![self.regions.titlebar, self.regions.sidebar];
        if self.panes.panes.is_empty() {
            v.push(self.regions.main);
        }
        v.extend(self.panes.panes.iter().map(|p| p.rect));
        v.extend(self.panes.dividers.iter().map(|d| d.rect));
        v.extend(self.panes.spines.iter().map(|s| s.rect));
        v
    }
}

/// The shell for a window this size: `compute_with` for the regions, then the pane tree tiled across `main`.
pub fn shell(
    width: f32,
    height: f32,
    sidebar_w: f32,
    drawer_open: bool,
    tree: &PaneTree,
) -> ShellLayout {
    shell_with_bar(width, height, sidebar_w, drawer_open, tree, TITLEBAR_H)
}

/// `shell` for a title bar `bar_h` high (`titlebar_h` at the text scale).
pub fn shell_with_bar(
    width: f32,
    height: f32,
    sidebar_w: f32,
    drawer_open: bool,
    tree: &PaneTree,
    bar_h: f32,
) -> ShellLayout {
    shell_with_look(width, height, sidebar_w, drawer_open, tree, bar_h, false)
}

/// `shell_with_bar` for a look (`compute_with_look`).
pub fn shell_with_look(
    width: f32,
    height: f32,
    sidebar_w: f32,
    drawer_open: bool,
    tree: &PaneTree,
    bar_h: f32,
    glass: bool,
) -> ShellLayout {
    shell_with_collapse(
        width,
        height,
        sidebar_w,
        drawer_open,
        tree,
        bar_h,
        glass,
        false,
    )
}

/// `shell_with_look` with the sidebar collapsed by hand (`compute_with_collapse`).
#[allow(clippy::too_many_arguments)]
pub fn shell_with_collapse(
    width: f32,
    height: f32,
    sidebar_w: f32,
    drawer_open: bool,
    tree: &PaneTree,
    bar_h: f32,
    glass: bool,
    collapsed: bool,
) -> ShellLayout {
    let regions = compute_with_collapse(
        width,
        height,
        sidebar_w,
        drawer_open,
        bar_h,
        glass,
        collapsed,
    );
    let pane_area = regions.main;
    let panes = tree.geometry(pane_area);
    ShellLayout {
        regions,
        pane_area,
        panes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTHS: [f32; 4] = [320.0, 390.0, 768.0, 1280.0];
    const HEIGHT: f32 = 800.0;

    fn tiles(r: &Regions, w: f32, h: f32) {
        let win = Rect {
            x: 0.0,
            y: 0.0,
            w,
            h,
        };
        for (name, rect) in r.named() {
            if name == RegionName::Drawer {
                continue;
            }
            assert!(rect.w >= 0.0 && rect.h >= 0.0, "{name:?} negative at {w}");
            assert!(rect.inside(&win), "{name:?} {rect:?} overflows {w}x{h}");
        }
        // Titlebar, sidebar and main are disjoint and cover the window exactly.
        let parts = [r.titlebar, r.sidebar, r.main];
        for i in 0..3 {
            for j in (i + 1)..3 {
                assert!(
                    parts[i].overlap_area(&parts[j]) < 0.01,
                    "regions {i} and {j} overlap at {w}"
                );
            }
        }
        let sum: f32 = parts.iter().map(Rect::area).sum();
        assert!(
            (sum - win.area()).abs() < 0.5,
            "tiling covers {sum} of {} at {w}",
            win.area()
        );
        // The terminal sits inside main.
        assert!(r.terminal.inside(&r.main), "terminal outside main at {w}");
    }

    #[test]
    fn no_overflow_and_the_regions_tile_the_window_at_four_widths() {
        for w in WIDTHS {
            for stored in [114.0, 280.0, 9999.0] {
                tiles(&compute(w, HEIGHT, stored), w, HEIGHT);
                tiles(&compute_with(w, HEIGHT, stored, true), w, HEIGHT);
            }
        }
    }

    #[test]
    fn narrow_windows_get_a_rail_and_wide_ones_the_full_sidebar() {
        for w in [320.0, 390.0, 768.0, 999.0] {
            let r = compute(w, HEIGHT, 280.0);
            assert_eq!(r.mode, SidebarMode::Rail, "{w}");
            assert_eq!(r.sidebar.w, RAIL_W, "{w}");
            assert_eq!(r.drawer, None);
            assert!(r.main.w >= w - RAIL_W - 0.01);
        }
        for w in [1000.0, 1280.0, 1440.0] {
            let r = compute(w, HEIGHT, 280.0);
            assert_eq!(r.mode, SidebarMode::Full, "{w}");
            assert_eq!(r.sidebar.w, 280.0);
            assert_eq!(r.drawer, None, "the drawer is a narrow-window thing");
            assert!(compute_with(w, HEIGHT, 280.0, true).drawer.is_none());
        }
    }

    #[test]
    fn the_title_bar_grows_with_the_text_scale_and_the_regions_still_tile_the_window() {
        assert_eq!(titlebar_h(1.0), TITLEBAR_H);
        assert_eq!(titlebar_h(0.8), TITLEBAR_H);
        assert_eq!(titlebar_h(f32::NAN), TITLEBAR_H);
        assert!((titlebar_h(1.6) - (28.0 * 1.6 + 8.0)).abs() < 0.001);
        let mut last = 0.0;
        for k in [0.8, 1.0, 1.3, 1.6, 3.0] {
            let bar = titlebar_h(k);
            assert!(bar >= last && bar >= 28.0 * k + 8.0 - 0.001, "{k}");
            last = bar;
            for w in WIDTHS {
                let r = compute_with_bar(w, HEIGHT, 280.0, false, bar);
                assert_eq!(r.titlebar.h, bar, "{k} {w}");
                tiles(&r, w, HEIGHT);
            }
        }
        // The default bar is the 1.0 bar.
        assert_eq!(
            compute_with(390.0, 800.0, 280.0, false),
            compute_with_bar(390.0, 800.0, 280.0, false, TITLEBAR_H)
        );
    }

    #[test]
    fn the_glass_rail_region_is_72_wide_so_its_56_px_panel_keeps_an_8_px_gap_and_other_looks_keep_68()
     {
        for w in [320.0, 390.0, 768.0] {
            let glass = compute_with_look(w, HEIGHT, 280.0, false, TITLEBAR_H_GLASS, true);
            assert_eq!(glass.sidebar.w, RAIL_W_GLASS, "{w}");
            assert_eq!(glass.main.x, RAIL_W_GLASS, "{w}");
            // The panel is inset 8 from the window's edge and 56 wide: it ends at 64, so the gap to main is 8.
            assert_eq!(glass.main.x - (8.0 + 56.0), 8.0, "{w}");
            tiles(&glass, w, HEIGHT);
            let plain = compute_with_look(w, HEIGHT, 280.0, false, TITLEBAR_H, false);
            assert_eq!(plain, compute_with_bar(w, HEIGHT, 280.0, false, TITLEBAR_H));
            assert_eq!(plain.sidebar.w, RAIL_W, "{w}");
        }
        // The full column is the same in both looks.
        let col = compute_with_look(1280.0, HEIGHT, 280.0, false, TITLEBAR_H_GLASS, true);
        assert_eq!(
            col.sidebar.w,
            compute_with_bar(1280.0, HEIGHT, 280.0, false, TITLEBAR_H_GLASS)
                .sidebar
                .w
        );
        // A window narrower than the rail never overflows.
        assert_eq!(
            compute_with_look(50.0, HEIGHT, 280.0, false, TITLEBAR_H_GLASS, true)
                .sidebar
                .w,
            50.0
        );
    }

    #[test]
    fn the_gnome_flat_bar_is_47_high_and_grows_with_the_text_and_no_other_look_moves() {
        assert_eq!(titlebar_h_look(false, true, 1.0), 47.0);
        assert_eq!(titlebar_h_look(false, true, 0.8), 47.0);
        assert_eq!(titlebar_h_look(false, true, f32::NAN), 47.0);
        assert!((titlebar_h_look(false, true, 3.0) - (28.0 * 3.0 + 8.0)).abs() < 0.001);
        for k in [1.0, 1.3, 2.0] {
            assert_eq!(titlebar_h_look(false, false, k), titlebar_h_for(false, k));
            assert_eq!(titlebar_h_look(true, false, k), titlebar_h_for(true, k));
            assert_eq!(titlebar_h_look(true, true, k), titlebar_h_for(true, k));
        }
    }

    #[test]
    fn the_windows_fluent_bar_is_a_32_px_caption_row_and_a_48_px_command_bar_and_no_other_look_moves()
     {
        assert_eq!(titlebar_h_fluent(1.0), 80.0);
        assert_eq!(titlebar_h_fluent(0.8), 80.0);
        assert_eq!(titlebar_h_fluent(f32::NAN), 80.0);
        assert_eq!(titlebar_caption_h(1.0), 32.0);
        assert_eq!(titlebar_command_h(1.0), 48.0);
        assert!((titlebar_h_fluent(1.5) - 120.0).abs() < 0.001);
        assert_eq!(titlebar_h_look_w(false, false, true, 1.0), 80.0);
        for k in [1.0, 1.3, 2.0] {
            for (glass, gnome) in [(false, false), (true, false), (false, true), (true, true)] {
                assert_eq!(
                    titlebar_h_look_w(glass, gnome, false, k),
                    titlebar_h_look(glass, gnome, k)
                );
                // The pairs are exclusive; a glass or GNOME flag wins over a stray fluent one.
                assert_eq!(
                    titlebar_h_look_w(glass, gnome, true, k),
                    if glass || gnome {
                        titlebar_h_look(glass, gnome, k)
                    } else {
                        titlebar_h_fluent(k)
                    }
                );
            }
        }
    }

    #[test]
    fn the_kde_bar_is_a_30_px_title_bar_a_38_px_toolbar_and_a_30_px_tab_row_and_no_other_look_moves()
     {
        assert_eq!(titlebar_h_kde(1.0), 98.0);
        assert_eq!(titlebar_h_kde(0.8), 98.0);
        assert_eq!(titlebar_h_kde(f32::NAN), 98.0);
        assert_eq!(titlebar_kde_title_h(1.0), 30.0);
        assert_eq!(titlebar_kde_toolbar_h(1.0), 38.0);
        assert_eq!(titlebar_kde_tabs_h(1.0), 30.0);
        assert!((titlebar_h_kde(1.5) - 147.0).abs() < 0.001);
        assert_eq!(titlebar_h_look_k(false, false, false, true, 1.0), 98.0);
        for k in [1.0, 1.3, 2.0] {
            for (glass, gnome, fluent) in [
                (false, false, false),
                (true, false, false),
                (false, true, false),
                (false, false, true),
                (true, true, true),
            ] {
                assert_eq!(
                    titlebar_h_look_k(glass, gnome, fluent, false, k),
                    titlebar_h_look_w(glass, gnome, fluent, k)
                );
                // The pairs are exclusive; a glass, GNOME or Fluent flag wins over a stray KDE one.
                assert_eq!(
                    titlebar_h_look_k(glass, gnome, fluent, true, k),
                    if glass || gnome || fluent {
                        titlebar_h_look_w(glass, gnome, fluent, k)
                    } else {
                        titlebar_h_kde(k)
                    }
                );
            }
        }
    }

    #[test]
    fn the_glass_bar_is_52_high_grows_with_the_text_and_the_regions_still_tile_the_window() {
        assert_eq!(titlebar_h_for(false, 1.0), TITLEBAR_H);
        assert_eq!(titlebar_h_for(false, 1.6), titlebar_h(1.6));
        assert_eq!(titlebar_h_for(true, 1.0), 52.0);
        assert_eq!(titlebar_h_for(true, 0.8), 52.0);
        assert_eq!(titlebar_h_for(true, f32::NAN), 52.0);
        assert!((titlebar_h_for(true, 3.0) - (28.0 * 3.0 + 8.0)).abs() < 0.001);
        for k in [0.8, 1.0, 1.3, 1.6, 3.0] {
            let bar = titlebar_h_for(true, k);
            assert!(bar >= 52.0 && bar >= titlebar_h(k), "{k}");
            for w in WIDTHS {
                let r = compute_with_bar(w, HEIGHT, 280.0, false, bar);
                assert_eq!(r.titlebar.h, bar, "{k} {w}");
                assert_eq!(r.sidebar.y, bar, "the sidebar starts under the bar");
                assert_eq!(r.main.y, bar, "the pane starts under the bar");
                tiles(&r, w, HEIGHT);
            }
        }
    }

    #[test]
    fn the_glass_drawer_region_is_the_panel_inset_8_and_260_wide_and_other_looks_keep_12_and_340() {
        for w in [320.0, 390.0, 768.0] {
            let glass = compute_with_look(w, 640.0, 280.0, true, titlebar_h_for(true, 1.0), true)
                .drawer
                .expect("drawer");
            assert_eq!(glass.x, 8.0);
            assert_eq!(glass.y, 52.0 + 8.0);
            assert_eq!(glass.h, 640.0 - 52.0 - 16.0);
            assert_eq!(glass.w, GLASS_DRAWER_W.min(w * 0.7), "{w}");
            let plain = compute_with_look(w, 640.0, 280.0, true, TITLEBAR_H, false)
                .drawer
                .expect("drawer");
            assert_eq!(plain.x, 12.0);
            assert_eq!(plain.w, 340.0f32.min(w - 24.0));
        }
    }

    #[test]
    fn the_drawer_floats_inside_the_window_over_the_work() {
        for w in [320.0, 390.0, 768.0] {
            let r = compute_with(w, 640.0, 280.0, true);
            let d = r.drawer.expect("drawer open in a narrow window");
            assert!(
                d.inside(&Rect {
                    x: 0.0,
                    y: 0.0,
                    w,
                    h: 640.0
                }),
                "{d:?} at {w}"
            );
            assert!(
                d.w <= DRAWER_W && (d.w - DRAWER_W.min(w - 2.0 * DRAWER_INSET)).abs() < 0.01,
                "{}",
                d.w
            );
            // It opens below the titlebar and leaves the tiling untouched.
            assert!(d.y >= TITLEBAR_H);
            let closed = compute_with(w, 640.0, 280.0, false);
            assert_eq!(
                (r.titlebar, r.sidebar, r.main, r.terminal),
                (
                    closed.titlebar,
                    closed.sidebar,
                    closed.main,
                    closed.terminal
                )
            );
        }
    }

    // probe-sidebar-width: stored in {114, 0, -50, abc, 9999} at 1440, 114 at 1000, 280 at 1100.
    #[test]
    fn the_sidebar_default_is_240_in_the_kde_pair_only() {
        use crate::skin::Skin;
        assert_eq!(sidebar_default_look(Skin::Kde, true), 240.0);
        assert_eq!(sidebar_default_look(Skin::Kde, false), 280.0);
        assert_eq!(sidebar_default_look(Skin::Gnome, false), 280.0);
        assert_eq!(sidebar_default_look(Skin::MacOs, false), 240.0);
        assert_eq!(sidebar_default(Skin::Kde), 280.0);
    }

    #[test]
    fn the_sidebar_default_is_240_on_macos_and_280_elsewhere() {
        use crate::skin::Skin;
        assert_eq!(sidebar_default(Skin::MacOs), 240.0);
        assert_eq!(sidebar_default(Skin::Windows), 280.0);
        assert_eq!(sidebar_default(Skin::Gnome), 280.0);
        for skin in Skin::all() {
            let w = sidebar_default(skin);
            assert_eq!(clamp_sidebar(1280.0, w), w, "{}", skin.id());
        }
    }

    #[test]
    fn sidebar_width_stays_in_the_220_to_max_range() {
        for (stored, vw) in [
            ("114", 1440.0),
            ("0", 1440.0),
            ("-50", 1440.0),
            ("abc", 1440.0),
            ("9999", 1440.0),
            ("114", 1000.0),
            ("280", 1100.0),
        ] {
            let w = compute(vw, 900.0, parse_stored_sidebar(Some(stored)))
                .sidebar
                .w;
            let max = 400.0_f32.min((vw * 0.4).floor());
            assert!(
                w >= 220.0 && w <= max,
                "stored={stored} viewport={vw} sidebar={w}"
            );
        }
    }

    // probe-sidebar-width: dragging far left stops at the minimum.
    #[test]
    fn dragging_far_left_stops_at_the_minimum_and_far_right_at_the_maximum() {
        assert_eq!(compute(1440.0, 900.0, 280.0 - 400.0).sidebar.w, 220.0);
        assert_eq!(compute(1440.0, 900.0, 280.0 + 4000.0).sidebar.w, 400.0);
        // Arrow keys move by SIDEBAR_STEP.
        assert_eq!(
            compute(1440.0, 900.0, 280.0 + SIDEBAR_STEP).sidebar.w,
            304.0
        );
    }

    // logic.test.ts clampSidebar, both tests.
    #[test]
    fn clamp_sidebar_keeps_widths_inside_the_usable_range() {
        assert_eq!(parse_stored_sidebar(Some("114")), 220.0);
        assert_eq!(parse_stored_sidebar(Some("0")), 220.0);
        assert_eq!(parse_stored_sidebar(Some("-50")), 220.0);
        assert_eq!(parse_stored_sidebar(Some("9999")), 400.0);
        assert_eq!(parse_stored_sidebar(Some("300.4")), 300.0);
    }

    #[test]
    fn clamp_sidebar_falls_back_to_the_default_for_non_numbers() {
        assert_eq!(parse_stored_sidebar(None), 280.0);
        assert_eq!(parse_stored_sidebar(Some("")), 280.0);
        assert_eq!(parse_stored_sidebar(Some("abc")), 280.0);
        assert_eq!(parse_stored_sidebar(Some("NaN")), 280.0);
        assert_eq!(clamp_sidebar(1440.0, f32::NAN), 280.0);
    }

    #[test]
    fn range_is_forty_percent_floored_and_never_wider_than_the_window() {
        assert_eq!(sidebar_range(1000.0), (220.0, 400.0));
        assert_eq!(sidebar_range(1440.0), (220.0, 400.0));
        assert_eq!(sidebar_range(1001.0), (220.0, 400.0));
        // Under 550 px 40 percent drops below the minimum; the range then collapses on the minimum or the window.
        let (lo, hi) = sidebar_range(320.0);
        assert!(lo <= hi && hi <= 320.0);
        // The rail rule keeps the sidebar out of that range in practice.
        assert_eq!(compute(320.0, 640.0, 280.0).sidebar.w, RAIL_W);
    }

    #[test]
    fn degenerate_windows_do_not_overflow() {
        for (w, h) in [(0.0, 0.0), (10.0, 10.0), (320.0, 20.0), (1280.0, 0.0)] {
            let r = compute(w, h, 280.0);
            tiles(&r, w, h);
        }
    }

    #[test]
    fn terminal_size_in_whole_cells() {
        let r = compute(1280.0, 800.0, 280.0);
        // main is 1000 x 764; less the 8 x 4 inset it is 992 x 760: cell 8 x 16 gives 124 x 47 whole cells.
        assert_eq!(terminal_cells(&r, 8.0, 16.0), (124, 47));
        // A fractional cell size floors.
        assert_eq!(terminal_cells(&r, 9.5, 17.0), (104, 44));
        let g = terminal_grid_rect(&r, 9.5, 17.0);
        assert!(g.inside(&r.terminal));
        assert_eq!((g.w, g.h), (104.0 * 9.5, 44.0 * 17.0));
        // The grid starts inside the region by the inset, so a glyph never touches the divider or the title bar.
        assert_eq!(
            (g.x - r.terminal.x, g.y - r.terminal.y),
            (TERMINAL_PAD_X, TERMINAL_PAD_Y)
        );
        assert_eq!(terminal_cells(&r, 0.0, 16.0), (0, 0));
        assert_eq!(terminal_cells(&r, f32::NAN, 16.0), (0, 0));
    }

    #[test]
    fn terminal_has_cells_at_every_test_width() {
        for w in WIDTHS {
            let r = compute(w, HEIGHT, 280.0);
            let (c, rows) = terminal_cells(&r, 8.0, 16.0);
            assert!(c >= 1 && rows >= 1, "{w}: {c}x{rows}");
            let g = terminal_grid_rect(&r, 8.0, 16.0);
            assert!(g.right() <= w + 0.01 && g.bottom() <= HEIGHT + 0.01);
        }
    }

    #[test]
    fn a_change_under_one_cell_sends_no_new_size() {
        // Main is 1000 x 764, 992 x 760 after the inset: exactly 124 columns of 8 px, and 47 rows of 16 px with 8 px to spare.
        let a = compute(1280.0, 800.0, 280.0);
        assert_eq!(terminal_cells(&a, 8.0, 16.0), (124, 47));
        let mut d = a.clone();
        d.terminal.h += 3.0;
        assert_eq!(
            terminal_cells(&a, 8.0, 16.0),
            terminal_cells(&d, 8.0, 16.0),
            "3 px of height stays 47 rows"
        );
        // A 4 px wider sidebar costs a column: the size does change, and the process must hear it.
        let b = compute(1280.0, 800.0, 284.0);
        assert_eq!(terminal_cells(&b, 8.0, 16.0), (123, 47));
    }

    // ---- LayoutStability (probe-workspaces 10c and 10d) ----

    /// The same window many times: what the layout looks like across seven state flips or ten streamed bursts.
    fn steady(n: usize, w: f32) -> Vec<Regions> {
        (0..n).map(|_| compute(w, HEIGHT, 280.0)).collect()
    }

    #[test]
    fn steady_layout_reports_nothing() {
        for w in WIDTHS {
            let s = steady(7, w);
            assert!(LayoutStability::all_equal(&s).is_empty(), "{w}");
            assert!(
                LayoutStability::compare(&s, &steady(7, w)).is_empty(),
                "{w}"
            );
        }
    }

    #[test]
    fn the_stability_check_sees_a_region_that_moved() {
        let before = steady(3, 1280.0);
        let mut after = steady(3, 1280.0);
        after[1].sidebar.x += 3.0;
        let v = LayoutStability::compare(&before, &after);
        assert_eq!(v.len(), 1);
        assert_eq!(
            (v[0].index, v[0].region, v[0].change),
            (1, RegionName::Sidebar, Change::Moved)
        );
        let v2 = LayoutStability::all_equal(&after);
        assert_eq!(v2.len(), 1);
        assert_eq!((v2[0].index, v2[0].region), (1, RegionName::Sidebar));
    }

    #[test]
    fn the_stability_check_sees_a_region_that_changed_size() {
        let before = steady(2, 1280.0);
        let mut after = steady(2, 1280.0);
        // A status chip that grew its row and shoved the terminal: the very thing 10c guards.
        after[1].terminal.h -= 18.0;
        let v = LayoutStability::compare(&before, &after);
        assert_eq!(v.len(), 1);
        assert_eq!(
            (v[0].region, v[0].change),
            (RegionName::Terminal, Change::Resized)
        );
    }

    #[test]
    fn the_stability_check_sees_a_region_that_appears_or_vanishes() {
        let before = vec![compute(390.0, 640.0, 280.0)];
        let after = vec![compute_with(390.0, 640.0, 280.0, true)];
        let v = LayoutStability::compare(&before, &after);
        assert_eq!(v.len(), 1);
        assert_eq!(
            (v[0].region, v[0].change),
            (RegionName::Drawer, Change::Appeared)
        );
        let back = LayoutStability::compare(&after, &before);
        assert_eq!(
            (back[0].region, back[0].change),
            (RegionName::Drawer, Change::Appeared)
        );
    }

    #[test]
    fn sub_pixel_noise_is_not_movement() {
        let before = steady(1, 1280.0);
        let mut after = steady(1, 1280.0);
        after[0].main.x += 0.3;
        assert!(LayoutStability::compare(&before, &after).is_empty());
        after[0].main.x += 0.4;
        assert!(!LayoutStability::compare(&before, &after).is_empty());
    }

    #[test]
    fn a_real_resize_is_reported_as_changed() {
        // Not live data: the person dragged the window. The check must still see it, so a gate can tell the two apart.
        let a = vec![compute(1280.0, 800.0, 280.0)];
        let b = vec![compute(1100.0, 800.0, 280.0)];
        assert!(!LayoutStability::compare(&a, &b).is_empty());
    }
}

#[cfg(test)]
mod pane_tests {
    use super::*;
    use std::collections::HashSet;

    const WIDTHS: [f32; 4] = [320.0, 390.0, 768.0, 1280.0];
    const HEIGHT: f32 = 800.0;

    fn leaf(id: PaneId) -> PaneNode {
        PaneNode::Leaf(id)
    }

    // ---- logic.test.ts "pane layout", the six tests one for one ----

    #[test]
    fn splits_a_leaf_and_lists_panes_in_reading_order() {
        let t = leaf(1).split_leaf(1, 2, SplitDir::Row, 10);
        assert_eq!(t.leaves(), vec![1, 2]);
        assert!(matches!(
            &t,
            PaneNode::Split {
                dir: SplitDir::Row,
                ..
            }
        ));
        let t2 = leaf(1)
            .split_leaf(1, 2, SplitDir::Row, 10)
            .split_leaf(2, 3, SplitDir::Col, 11);
        assert_eq!(t2.leaves(), vec![1, 2, 3]);
        assert!(t2.has_leaf(3));
        assert!(!t2.has_leaf(9));
    }

    #[test]
    fn replaces_removes_and_collapses_panes_without_disturbing_the_rest() {
        let t = leaf(1)
            .split_leaf(1, 2, SplitDir::Row, 10)
            .split_leaf(2, 3, SplitDir::Col, 11);
        assert_eq!(t.replace_leaf(2, 7).leaves(), vec![1, 7, 3]);
        let two = t.remove_leaf(3).expect("two left");
        assert_eq!(two.leaves(), vec![1, 2]);
        // Removing the last leaf of a split leaves its sibling in place.
        let one = two.remove_leaf(2);
        assert_eq!(one, Some(leaf(1)));
    }

    #[test]
    fn finds_the_kept_side_of_a_nested_split_so_focus_follows_it() {
        let inner = PaneNode::Split {
            id: 11,
            dir: SplitDir::Row,
            ratio: 0.5,
            a: Box::new(leaf(2)),
            b: Box::new(leaf(3)),
            collapsed: None,
        };
        let outer = PaneNode::Split {
            id: 10,
            dir: SplitDir::Col,
            ratio: 0.5,
            a: Box::new(leaf(1)),
            b: Box::new(inner),
            collapsed: None,
        };
        assert_eq!(outer.kept_side(11, Side::B).unwrap().leaves(), vec![3]);
        assert_eq!(outer.kept_side(10, Side::B).unwrap().leaves(), vec![2, 3]);
        assert_eq!(outer.kept_side(99, Side::A), None);
    }

    #[test]
    fn unsplits_onto_either_side_and_prunes_agents_that_are_gone() {
        let t = leaf(1).split_leaf(1, 2, SplitDir::Row, 10);
        assert_eq!(t.unsplit(10, Side::A).leaves(), vec![1]);
        assert_eq!(t.unsplit(10, Side::B).leaves(), vec![2]);
        assert_eq!(t.prune(&HashSet::from([1, 2])), Some(t.clone()));
        assert_eq!(t.prune(&HashSet::from([2])), Some(leaf(2)));
        assert_eq!(t.prune(&HashSet::new()), None);
    }

    #[test]
    fn collapses_a_side_to_a_spine_and_restores_it_without_touching_the_leaves() {
        let t = leaf(1).split_leaf(1, 2, SplitDir::Row, 10);
        let c = t.collapse_split(10, Side::B);
        assert!(matches!(
            &c,
            PaneNode::Split {
                collapsed: Some(Side::B),
                ..
            }
        ));
        assert_eq!(c.leaves(), vec![1, 2]);
        assert_eq!(c.collapsed_parent(2), Some(10));
        assert_eq!(c.collapsed_parent(1), None);
        // A collapsed side that is itself a split still expands when any pane inside it is focused.
        let three = leaf(1)
            .split_leaf(1, 2, SplitDir::Row, 10)
            .split_leaf(2, 3, SplitDir::Col, 11)
            .collapse_split(10, Side::B);
        assert_eq!(three.collapsed_parent(3), Some(10));
        assert_eq!(three.collapsed_parent(1), None);
        let restored = c.expand_split(10);
        assert!(matches!(
            &restored,
            PaneNode::Split {
                collapsed: None,
                ..
            }
        ));
        assert_eq!(restored, t);
    }

    #[test]
    fn moves_a_pane_instead_of_duplicating_it() {
        let t = leaf(1)
            .split_leaf(1, 2, SplitDir::Row, 10)
            .split_leaf(2, 3, SplitDir::Col, 11);
        // Move pane 1 to the bottom of pane 3: it leaves its old slot and appears once, under 3.
        let moved = t.move_leaf(1, 3, SplitDir::Col, 12);
        assert_eq!(moved.leaves(), vec![2, 3, 1]);
        assert_eq!(moved.leaves().iter().filter(|i| **i == 1).count(), 1);
        // A no-op move returns the tree untouched.
        assert_eq!(t.move_leaf(1, 1, SplitDir::Row, 12), t);
        assert_eq!(t.move_leaf(1, 9, SplitDir::Row, 12), t);
    }

    // ---- setRatio, freshPaneId, parentOf ----

    #[test]
    fn a_ratio_stays_between_15_and_85_percent_and_a_non_number_changes_nothing() {
        let t = leaf(1).split_leaf(1, 2, SplitDir::Row, 10);
        let ratio = |n: &PaneNode| match n {
            PaneNode::Split { ratio, .. } => *ratio,
            _ => panic!("not a split"),
        };
        assert_eq!(ratio(&t.set_ratio(10, 0.0)), RATIO_MIN);
        assert_eq!(ratio(&t.set_ratio(10, 5.0)), RATIO_MAX);
        assert_eq!(ratio(&t.set_ratio(10, 0.4)), 0.4);
        assert_eq!(ratio(&t.set_ratio(10, f32::NAN)), 0.5);
        assert_eq!(t.set_ratio(99, 0.2), t);
    }

    #[test]
    fn chooser_ids_are_negative_and_never_collide() {
        assert_eq!(fresh_pane_id(&HashSet::new()), -1);
        assert_eq!(fresh_pane_id(&HashSet::from([-1, -2, 5])), -3);
        let t = leaf(1)
            .split_leaf(1, 2, SplitDir::Row, 10)
            .split_leaf(2, 3, SplitDir::Col, 11);
        assert_eq!(t.parent_of(3), Some(11));
        assert_eq!(t.parent_of(1), Some(10));
        assert_eq!(t.parent_of(9), None);
    }

    // ---- the PaneTree actions (store.ts) ----

    fn tree3() -> PaneTree {
        let mut t = PaneTree::single(1);
        assert!(t.split(SplitDir::Row, 2));
        assert!(t.focus(2));
        assert!(t.split(SplitDir::Col, 3));
        t
    }

    #[test]
    fn split_keeps_focus_on_the_pane_that_was_split_and_refuses_an_agent_already_shown() {
        let mut t = PaneTree::single(1);
        assert!(t.split(SplitDir::Row, 2));
        assert_eq!((t.leaves(), t.focused()), (vec![1, 2], Some(1)));
        assert!(!t.split(SplitDir::Col, 2), "2 is already on screen");
        assert!(!PaneTree::new().split(SplitDir::Row, 2), "nothing focused");
        // Each split gets its own id.
        let t3 = tree3();
        let ids = t3.root().unwrap().split_ids();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
    }

    #[test]
    fn closing_a_pane_hands_focus_to_the_first_agent_and_keeps_the_rest() {
        let mut t = tree3();
        assert!(t.focus(3));
        assert_eq!(t.close(3), Some(1));
        assert_eq!(t.leaves(), vec![1, 2]);
        assert_eq!(t.focused(), Some(1), "focus left the closed pane");
        // Closing another pane leaves focus alone.
        assert!(t.focus(2));
        assert_eq!(t.close(1), Some(2));
        assert_eq!(t.focused(), Some(2));
        assert_eq!(t.root(), Some(&leaf(2)));
        // Closing the last pane empties the tree.
        assert_eq!(t.close(2), None);
        assert_eq!((t.root(), t.focused()), (None, None));
    }

    #[test]
    fn the_chooser_opens_beside_the_focused_pane_fills_and_cancels() {
        let mut t = PaneTree::single(1);
        let pane = t.add_pane().expect("chooser");
        assert!(pane < 0);
        assert_eq!((t.focused(), t.chooser()), (Some(pane), Some(pane)));
        assert_eq!(t.leaves(), vec![1]);
        assert_eq!(t.slots(), vec![1, pane]);
        // A second add_pane only focuses the chooser already open.
        assert_eq!(t.add_pane(), Some(pane));
        assert_eq!(t.slots().len(), 2);
        // An agent already on screen is refused; another fills the pane.
        assert!(!t.choose(1));
        assert!(t.choose(5));
        assert_eq!(
            (t.leaves(), t.focused(), t.chooser()),
            (vec![1, 5], Some(5), None)
        );

        let mut u = PaneTree::single(1);
        let p = u.add_pane().unwrap();
        u.cancel_chooser();
        assert_eq!(
            (u.leaves(), u.focused(), u.chooser()),
            (vec![1], Some(1), None)
        );
        assert_eq!(u.root(), Some(&leaf(1)));
        assert!(!u.slots().contains(&p));
    }

    #[test]
    fn closing_the_chooser_pane_with_close_clears_it() {
        let mut t = PaneTree::single(1);
        let p = t.add_pane().unwrap();
        t.close(p);
        assert_eq!((t.chooser(), t.focused()), (None, Some(1)));
    }

    #[test]
    fn resizing_nudging_and_resetting_a_split() {
        let mut t = PaneTree::single(1);
        t.split(SplitDir::Row, 2);
        let sid = t.root().unwrap().split_ids()[0];
        t.resize(sid, 0.7);
        assert_eq!(t.ratios(), vec![(sid, 0.7)]);
        t.nudge(sid, RATIO_STEP);
        assert!((t.ratios()[0].1 - 0.73).abs() < 1e-6);
        t.nudge(sid, 1.0);
        assert_eq!(t.ratios()[0].1, RATIO_MAX);
        t.reset_ratio(sid);
        assert_eq!(t.ratios()[0].1, RATIO_DEFAULT);
        // Saved ratios come back onto the same splits; unknown ids are ignored.
        let saved = vec![(sid, 0.3), (999, 0.9)];
        t.apply_ratios(&saved);
        assert_eq!(t.ratios(), vec![(sid, 0.3)]);
    }

    #[test]
    fn ratios_survive_a_round_trip_as_text_and_damaged_text_is_held_in_range() {
        let saved = vec![(10, 0.5), (11, 0.7)];
        assert_eq!(decode_ratios(&encode_ratios(&saved)), saved);
        assert_eq!(encode_ratios(&[]), "");
        assert_eq!(decode_ratios(""), vec![]);
        assert_eq!(
            decode_ratios("10:9, x:0.4, 12:abc, 13:NaN, 14:-3, nonsense, 15:0.4"),
            vec![(10, RATIO_MAX), (14, RATIO_MIN), (15, 0.4)]
        );
    }

    #[test]
    fn closing_a_split_keeps_one_side_and_focuses_it() {
        let mut t = tree3();
        let outer = t.root().unwrap().split_ids()[0];
        t.close_split(outer, Side::B);
        assert_eq!(t.leaves(), vec![2, 3]);
        assert_eq!(t.focused(), Some(2));
    }

    #[test]
    fn moving_a_pane_to_the_left_edge_swaps_the_pair_and_follows_with_focus() {
        let mut t = PaneTree::single(1);
        t.split(SplitDir::Row, 2);
        assert!(t.move_pane(2, 1, SplitDir::Row, Side::A));
        assert_eq!(t.leaves(), vec![2, 1]);
        assert_eq!(t.focused(), Some(2));
        assert!(
            !t.move_pane(2, 2, SplitDir::Row, Side::B),
            "same pane is a no-op"
        );
    }

    #[test]
    fn replace_focused_shows_an_agent_in_the_focused_slot_and_keeps_the_rest() {
        let mut t = tree3();
        t.focus(2);
        let before = t.slots();
        assert!(t.replace_focused(9));
        assert_eq!(t.focused(), Some(9));
        assert_eq!(
            t.leaves().len(),
            3,
            "a replace never adds or removes a pane"
        );
        assert_eq!(
            t.slots().iter().position(|p| *p == 9),
            before.iter().position(|p| *p == 2),
            "the new agent takes the old one's place in reading order"
        );
        assert!(!t.leaves().contains(&2));
        // An agent already on screen, a chooser id and an empty tree are refused and change nothing.
        let snap = t.clone();
        assert!(!t.replace_focused(1));
        assert!(!t.replace_focused(-3));
        assert_eq!(t, snap);
        assert!(!PaneTree::new().replace_focused(1));
    }

    #[test]
    fn replace_focused_fills_a_focused_chooser() {
        let mut t = PaneTree::single(1);
        let chooser = t.add_pane().unwrap();
        assert_eq!(t.focused(), Some(chooser));
        assert!(t.replace_focused(2));
        assert_eq!(t.leaves(), vec![1, 2]);
        assert_eq!(t.chooser(), None);
        assert_eq!(t.focused(), Some(2));
    }

    #[test]
    fn a_drop_edge_is_the_nearest_side_of_the_pane_and_none_outside_it() {
        let p = Rect {
            x: 100.0,
            y: 50.0,
            w: 400.0,
            h: 300.0,
        };
        assert_eq!(drop_edge(p, (110.0, 200.0)), Some((SplitDir::Row, Side::A)));
        assert_eq!(drop_edge(p, (490.0, 200.0)), Some((SplitDir::Row, Side::B)));
        assert_eq!(drop_edge(p, (300.0, 55.0)), Some((SplitDir::Col, Side::A)));
        assert_eq!(drop_edge(p, (300.0, 345.0)), Some((SplitDir::Col, Side::B)));
        assert_eq!(drop_edge(p, (99.0, 200.0)), None);
        assert_eq!(
            drop_edge(p, (500.0, 200.0)),
            None,
            "the right edge is outside"
        );
        assert_eq!(drop_edge(Rect::default(), (0.0, 0.0)), None);
        // The zone is the half on that side and stays inside the pane.
        for edge in [
            (SplitDir::Row, Side::A),
            (SplitDir::Row, Side::B),
            (SplitDir::Col, Side::A),
            (SplitDir::Col, Side::B),
        ] {
            let z = drop_zone(p, edge);
            assert!(z.inside(&p), "{edge:?}");
            assert!((z.area() - p.area() / 2.0).abs() < 0.01, "{edge:?}");
        }
    }

    #[test]
    fn a_drop_edge_feeds_move_pane_so_a_pane_moves_once() {
        let mut t = PaneTree::single(1);
        t.split(SplitDir::Row, 2);
        t.focus(2);
        t.split(SplitDir::Row, 3);
        assert_eq!(t.leaves(), vec![1, 2, 3]);
        let target = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        let (dir, before) = drop_edge(target, (95.0, 50.0)).unwrap();
        assert!(t.move_pane(1, 3, dir, before));
        assert_eq!(t.leaves().iter().filter(|p| **p == 1).count(), 1);
        assert_eq!(t.leaves(), vec![2, 3, 1], "dropped on the right edge of 3");
    }

    #[test]
    fn prune_drops_gone_agents_and_moves_focus_off_a_vanished_pane() {
        let mut t = tree3();
        t.focus(3);
        t.prune(&HashSet::from([1, 2]));
        assert_eq!(t.leaves(), vec![1, 2]);
        assert_eq!(t.focused(), Some(1));
    }

    // ---- focus move ----

    #[test]
    fn arrows_move_focus_to_the_neighbour_in_that_direction() {
        let area = Rect {
            x: 0.0,
            y: 0.0,
            w: 1000.0,
            h: 800.0,
        };
        // 1 on the left; 2 over 3 on the right.
        let mut t = tree3();
        assert!(t.focus(1));
        assert_eq!(
            t.focus_target(Dir4::Right, area),
            Some(2),
            "the top right pane shares the edge first"
        );
        assert_eq!(t.focus_target(Dir4::Left, area), None);
        assert_eq!(t.focus_target(Dir4::Up, area), None);
        assert!(t.focus_move(Dir4::Right, area));
        assert_eq!(t.focused(), Some(2));
        assert_eq!(t.focus_target(Dir4::Down, area), Some(3));
        assert_eq!(t.focus_target(Dir4::Left, area), Some(1));
        assert!(t.focus_move(Dir4::Down, area));
        assert_eq!(t.focus_target(Dir4::Up, area), Some(2));
        assert_eq!(t.focus_target(Dir4::Down, area), None);
        assert!(!t.focus_move(Dir4::Right, area));
        assert_eq!(
            t.focused(),
            Some(3),
            "no pane that way leaves focus where it was"
        );
    }

    // ---- geometry ----

    fn area(w: f32, h: f32) -> Rect {
        Rect {
            x: 10.0,
            y: 20.0,
            w,
            h,
        }
    }

    fn assert_tiles(g: &PaneGeometry, a: Rect, what: &str) {
        let all: Vec<Rect> = g
            .panes
            .iter()
            .map(|p| p.rect)
            .chain(g.dividers.iter().map(|d| d.rect))
            .chain(g.spines.iter().map(|s| s.rect))
            .collect();
        for r in &all {
            assert!(r.w >= 0.0 && r.h >= 0.0, "{what}: negative {r:?}");
            assert!(r.inside(&a), "{what}: {r:?} overflows {a:?}");
        }
        for i in 0..all.len() {
            for j in (i + 1)..all.len() {
                assert!(
                    all[i].overlap_area(&all[j]) < 0.01,
                    "{what}: {:?} overlaps {:?}",
                    all[i],
                    all[j]
                );
            }
        }
        let sum: f32 = all.iter().map(Rect::area).sum();
        assert!(
            (sum - a.area()).abs() < 0.5,
            "{what}: tiles cover {sum} of {}",
            a.area()
        );
    }

    #[test]
    fn split_sizes_keep_minimums_and_sum_to_the_total() {
        for total in [0.0, 5.0, 8.0, 100.0, 200.0, 252.0, 1000.0] {
            for ratio in [0.0, 0.15, 0.5, 0.85, 1.0, f32::NAN] {
                let (a, b) = split_sizes(total, ratio, PANE_MIN_W, PANE_MIN_W);
                assert!(a >= 0.0 && b >= 0.0, "{total} {ratio}");
                assert!(
                    (a + b + DIVIDER_W.min(total) - total).abs() < 0.01,
                    "{total} {ratio}: {a} {b}"
                );
                if total - DIVIDER_W >= 2.0 * PANE_MIN_W {
                    assert!(
                        a >= PANE_MIN_W && b >= PANE_MIN_W,
                        "{total} {ratio}: {a} {b}"
                    );
                }
            }
        }
    }

    #[test]
    fn dividers_are_at_least_8_px_across() {
        let g = tree3().geometry(area(1000.0, 800.0));
        assert_eq!(g.dividers.len(), 2);
        for d in &g.dividers {
            let across = match d.dir {
                SplitDir::Row => d.rect.w,
                SplitDir::Col => d.rect.h,
            };
            assert!(across >= 8.0, "{across}");
        }
    }

    #[test]
    fn a_collapsed_side_is_a_spine_and_the_rest_fills() {
        let mut t = PaneTree::single(1);
        t.split(SplitDir::Row, 2);
        let sid = t.root().unwrap().split_ids()[0];
        t.collapse(sid, Side::B);
        let a = area(500.0, 300.0);
        let g = t.geometry(a);
        assert_eq!((g.panes.len(), g.dividers.len(), g.spines.len()), (1, 0, 1));
        assert_eq!(g.panes[0].id, 1);
        assert_eq!(g.panes[0].rect.w, 500.0 - SPINE_W);
        assert_eq!(
            (g.spines[0].agents.clone(), g.spines[0].side),
            (vec![2], Side::B)
        );
        assert_eq!(g.spines[0].rect.right(), a.right());
        assert_tiles(&g, a, "collapsed B");
        t.expand(sid);
        t.collapse(sid, Side::A);
        let g = t.geometry(a);
        assert_eq!(g.spines[0].rect.x, a.x);
        assert_eq!(g.panes[0].id, 2);
        assert_tiles(&g, a, "collapsed A");
    }

    #[test]
    fn ratio_at_turns_a_pointer_into_a_ratio_and_holds_it_in_range() {
        let b = Rect {
            x: 100.0,
            y: 0.0,
            w: 508.0,
            h: 200.0,
        };
        // The divider centre at the middle of the free space: (508 - 8) / 2 = 250 from the left edge, plus half a divider.
        assert!((ratio_at(b, SplitDir::Row, 100.0 + 250.0 + 4.0) - 0.5).abs() < 1e-6);
        assert_eq!(ratio_at(b, SplitDir::Row, -1000.0), RATIO_MIN);
        assert_eq!(ratio_at(b, SplitDir::Row, 9000.0), RATIO_MAX);
        assert_eq!(ratio_at(b, SplitDir::Row, f32::NAN), RATIO_DEFAULT);
        assert_eq!(
            ratio_at(Rect { w: 4.0, ..b }, SplitDir::Row, 50.0),
            RATIO_DEFAULT
        );
    }

    // ---- the shell at four widths ----

    fn trees() -> Vec<(&'static str, PaneTree)> {
        let mut collapsed = tree3();
        let first = collapsed.root().unwrap().split_ids()[0];
        collapsed.collapse(first, Side::B);
        let mut chooser = PaneTree::single(1);
        chooser.add_pane();
        let mut skewed = tree3();
        for id in skewed.root().unwrap().split_ids() {
            skewed.resize(id, 0.9);
        }
        vec![
            ("empty", PaneTree::new()),
            ("single", PaneTree::single(1)),
            ("three", tree3()),
            ("collapsed", collapsed),
            ("chooser", chooser),
            ("skewed", skewed),
        ]
    }

    #[test]
    fn the_shell_tiles_the_window_at_four_widths_with_every_pane_tree() {
        for w in WIDTHS {
            for (name, tree) in trees() {
                for drawer in [false, true] {
                    let s = shell(w, HEIGHT, 280.0, drawer, &tree);
                    let win = Rect {
                        x: 0.0,
                        y: 0.0,
                        w,
                        h: HEIGHT,
                    };
                    let tiles = s.tiles();
                    for r in &tiles {
                        assert!(
                            r.w >= 0.0 && r.h >= 0.0 && r.inside(&win),
                            "{name} {w}: {r:?}"
                        );
                    }
                    for i in 0..tiles.len() {
                        for j in (i + 1)..tiles.len() {
                            assert!(
                                tiles[i].overlap_area(&tiles[j]) < 0.01,
                                "{name} {w}: {:?} {:?}",
                                tiles[i],
                                tiles[j]
                            );
                        }
                    }
                    let sum: f32 = tiles.iter().map(Rect::area).sum();
                    assert!((sum - win.area()).abs() < 0.5, "{name} {w}: {sum}");
                    assert_eq!(s.pane_area, s.regions.main);
                    assert_eq!(
                        s.regions.drawer.is_some(),
                        drawer && w < NARROW_PX,
                        "{name} {w}"
                    );
                    // Every pane keeps room to draw something.
                    for p in &s.panes.panes {
                        assert!(p.rect.w >= 1.0 && p.rect.h >= 1.0, "{name} {w}: {p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn panes_keep_their_minimum_size_wherever_the_window_has_room() {
        for w in WIDTHS {
            let s = shell(w, HEIGHT, 280.0, false, &tree3());
            let main_w = s.regions.main.w;
            let left = s.panes.pane(1).unwrap().rect;
            // Two panes side by side need 2 * 96 + 8 = 200 px; main is at least 252 at the narrowest.
            assert!(main_w >= 2.0 * PANE_MIN_W + DIVIDER_W, "{w}");
            assert!(left.w >= PANE_MIN_W - 0.01, "{w}: {left:?}");
            assert!(s.panes.pane(2).unwrap().rect.w >= PANE_MIN_W - 0.01, "{w}");
        }
    }

    #[test]
    fn the_shell_regions_equal_compute_with() {
        for w in WIDTHS {
            let s = shell(w, HEIGHT, 280.0, true, &PaneTree::single(1));
            assert_eq!(s.regions, compute_with(w, HEIGHT, 280.0, true));
            assert_eq!(s.panes.panes.len(), 1);
            assert_eq!(s.panes.panes[0].rect, s.regions.main);
        }
    }

    #[test]
    fn a_collapsed_wide_window_is_the_rail_and_main_takes_the_width() {
        for glass in [false, true] {
            let rail_w = if glass { RAIL_W_GLASS } else { RAIL_W };
            let bar = if glass { TITLEBAR_H_GLASS } else { TITLEBAR_H };
            let full = compute_with_collapse(1280.0, HEIGHT, 280.0, false, bar, glass, false);
            let rail = compute_with_collapse(1280.0, HEIGHT, 280.0, false, bar, glass, true);
            assert_eq!(full.mode, SidebarMode::Full);
            assert_eq!(full.sidebar.w, 280.0);
            assert_eq!(rail.mode, SidebarMode::Rail);
            assert_eq!(rail.sidebar.w, rail_w);
            assert_eq!(rail.main.x, rail_w);
            assert_eq!(rail.main.w, 1280.0 - rail_w);
            assert!(rail.main.w > full.main.w);
            assert_eq!(rail.titlebar.h + rail.sidebar.h, HEIGHT);
            assert_eq!(rail.sidebar.w + rail.main.w, 1280.0);
            // The drawer stays a narrow window's alone.
            let open = compute_with_collapse(1280.0, HEIGHT, 280.0, true, bar, glass, true);
            assert!(open.drawer.is_none());
        }
    }

    #[test]
    fn collapsing_a_narrow_window_changes_nothing_and_the_old_functions_do_not_collapse() {
        let a = compute_with_collapse(390.0, HEIGHT, 280.0, true, TITLEBAR_H, false, false);
        let b = compute_with_collapse(390.0, HEIGHT, 280.0, true, TITLEBAR_H, false, true);
        assert_eq!(a, b);
        assert_eq!(
            compute_with_look(1280.0, HEIGHT, 280.0, false, TITLEBAR_H, false),
            compute_with_collapse(1280.0, HEIGHT, 280.0, false, TITLEBAR_H, false, false)
        );
        assert!(is_rail(1280.0, true) && !is_rail(1280.0, false) && is_rail(390.0, false));
    }

    #[test]
    fn a_collapsed_shell_re_tiles_the_panes_across_the_wider_main() {
        let tree = tree3();
        let full = shell_with_collapse(
            1280.0, HEIGHT, 280.0, false, &tree, TITLEBAR_H, false, false,
        );
        let rail =
            shell_with_collapse(1280.0, HEIGHT, 280.0, false, &tree, TITLEBAR_H, false, true);
        assert_eq!(rail.pane_area, rail.regions.main);
        assert!(rail.pane_area.w > full.pane_area.w);
        let right = |s: &ShellLayout| {
            s.panes
                .panes
                .iter()
                .map(|p| p.rect.x + p.rect.w)
                .fold(0.0_f32, f32::max)
        };
        assert!((right(&rail) - 1280.0).abs() < 0.5 && (right(&full) - 1280.0).abs() < 0.5);
    }

    #[test]
    fn a_degenerate_window_still_tiles() {
        for (w, h) in [(0.0, 0.0), (10.0, 10.0), (320.0, 20.0), (60.0, 600.0)] {
            let s = shell(w, h, 280.0, false, &tree3());
            let win = Rect {
                x: 0.0,
                y: 0.0,
                w,
                h,
            };
            for r in s.tiles() {
                assert!(r.w >= 0.0 && r.h >= 0.0 && r.inside(&win), "{w}x{h}: {r:?}");
            }
        }
    }
}

// ---- selection bar and glass panel geometry shared by the list widgets ----

/// The accent bar inside a selected fill: 3 px wide, inset 4 px from the left, with `SELECT_BAR_PAD_Y` of room above and below,
/// so it sits clear of the rounded corners.
pub const SELECT_BAR_W: f32 = 3.0;
pub const SELECT_BAR_INSET: f32 = 4.0;
pub const SELECT_BAR_PAD_Y: f32 = 10.0;

/// The accent bar's rect for a selected `fill`.
pub fn select_bar(fill: Rect) -> Rect {
    Rect {
        x: fill.x + SELECT_BAR_INSET,
        y: fill.y + SELECT_BAR_PAD_Y,
        w: SELECT_BAR_W,
        h: (fill.h - 2.0 * SELECT_BAR_PAD_Y).max(0.0),
    }
}

/// A glass panel floats this far from the window edge, with this corner radius.
pub const GLASS_INSET: f32 = 8.0;
pub const GLASS_PANEL_RADIUS: f32 = 12.0;
