//! Pane and header chrome (task K4): a bordered surface with a header (title, subtitle, actions), a focus ring while the
//! pane has focus, and a body the caller fills. The pane is a named AccessKit `Group` or `Region`.
//!
//! Colours come from `bevy_ui_core::tokens`; the geometry (`header_layout`, `visible_actions`) is pure and tested.

use bevy_egui::egui::{
    self, Color32, CornerRadius, FontId, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, WidgetInfo, WidgetType, accesskit,
};
use bevy_ui_core::tokens::{SPACING, Tokens, contrast, type_scale};

/// The inner padding of a pane body or tab panel that holds text: the second step of the spacing scale. A body that fills its
/// space edge to edge (the terminal) does not ask for it, so the window's pane geometry stays the pane less header and border.
pub const BODY_PAD: f32 = SPACING[1];

/// The header's height, in logical pixels.
pub const HEADER_H: f32 = 32.0;
/// One header action's square hit target (at least 24 px, the kit's `button::MIN_TARGET`).
pub const ACTION_W: f32 = 28.0;
/// The size of a header action's glyph: a step of the type scale, large enough to sit beside the 28 px controls (the 15 px
/// title size made `x` and `+` look small).
pub const ACTION_GLYPH: f32 = type_scale::DISPLAY;
const ACTION_GAP: f32 = 2.0;

/// The header's height at a text scale: `HEADER_H` at 1 and below, and 4 px more than an action grown with the text above
/// (`max(32, 28 * scale + 4)`), so the actions are never cut off by the header. While the window draws the floating card of the
/// macOS glass pair (`set_glass_card`) there is no header row at all (G1 U11): it is 0.
pub fn header_h(text_scale: f32) -> f32 {
    if glass_card() {
        return 0.0;
    }
    let k = if text_scale.is_finite() {
        text_scale
    } else {
        1.0
    };
    // The GNOME flat pair (G2 U8): the header row is the tab bar, `gnome_bar_h` high.
    if gnome_tabs() {
        return gnome_bar_h(k);
    }
    // The Windows Fluent pair (G3 U8): the header row is the 32 high tab strip.
    if fluent_tabs() {
        return fluent_bar_h(k);
    }
    // The KDE Breeze pair (G4 U8): the header row is the 30 high tab bar.
    if kde_tabs() {
        return kde_bar_h(k);
    }
    HEADER_H.max(ACTION_W * k + 4.0)
}

// ------------------------------------------------------------------------------------------- the GNOME tab bar (G2 U8)
//
// The GNOME skin in Dark and Light (`Tokens::gnome_flat`, spec `g2-gnome.md` 9) has no header row in the pane: the row is the tab bar
// (AdwTabBar), 38 high (37 and the 1 px bottom border) on the header fill. The tab shows a status dot and the title; the pane's tools
// (search, restart, add pane, split, close) are flat 34 buttons at the right end of the bar. The terminal sits flush against the
// sidebar's border (no card, no inset) on its own ground, padded 12 left and right and 8 at the top.

/// The tab bar's height: 37 and the 1 px bottom border.
pub const GNOME_BAR_H: f32 = 38.0;
/// A flat tool button of the bar, and the "+" of the strip: 34 square.
pub const GNOME_BTN: f32 = 34.0;
/// The gap before the bar's right edge and between two tools.
pub const GNOME_BAR_PAD: f32 = 6.0;
pub const GNOME_TOOL_GAP: f32 = 2.0;
/// The room the tabs keep before a tool is dropped: one minimum tab, the "+" and a margin.
const GNOME_TABS_ROOM: f32 = 200.0;
/// The terminal's padding inside its ground: left and right, and at the top.
pub const GNOME_TERM_PAD_X: f32 = 12.0;
pub const GNOME_TERM_PAD_TOP: f32 = 8.0;

thread_local! {
    // As the glass card: the window's shell says here, every frame before the panes are read, whether this thread draws the GNOME tab
    // bar. A thread that never did reads `false`, so every other pair and every test thread is unchanged.
    static GNOME_TABS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Say whether this thread's shell draws the GNOME tab bar (`Tokens::gnome_flat`).
pub fn set_gnome_tabs(on: bool) {
    GNOME_TABS.with(|g| g.set(on));
}

/// True while this thread's shell draws the GNOME tab bar.
pub fn gnome_tabs() -> bool {
    GNOME_TABS.with(std::cell::Cell::get)
}

fn finite_scale(k: f32) -> f32 {
    if k.is_finite() { k } else { 1.0 }
}

/// The tab bar's height at a text scale: 38, grown only when the 34 buttons grown with the text need it.
pub fn gnome_bar_h(text_scale: f32) -> f32 {
    GNOME_BAR_H.max(gnome_btn(text_scale) + 4.0)
}

/// A flat tool button's side at a text scale: 34, grown with the text.
pub fn gnome_btn(text_scale: f32) -> f32 {
    (GNOME_BTN * finite_scale(text_scale)).max(GNOME_BTN)
}

/// The bar's fill (1.3): the header colour.
pub fn gnome_bar_fill(t: &Tokens) -> bevy_ui_core::tokens::Rgb {
    t.segment
}

fn gnome_dark(t: &Tokens) -> bool {
    t.scheme == bevy_ui_core::tokens::Scheme::Dark
}

/// Hover over the bar (1.7: fg 0.08 dark, 0.06 light, over the bar's own fill, so it is seen on it).
pub fn gnome_bar_hover(t: &Tokens) -> bevy_ui_core::tokens::Rgb {
    crate::button::lerp(
        gnome_bar_fill(t),
        t.text,
        if gnome_dark(t) { 0.08 } else { 0.06 },
    )
}

/// The selected tab's fill: fg 0.10 over the bar in the dark theme, 0.08 in the light one (9.1).
pub fn gnome_selected_fill(t: &Tokens) -> bevy_ui_core::tokens::Rgb {
    crate::button::lerp(
        gnome_bar_fill(t),
        t.text,
        if gnome_dark(t) { 0.10 } else { 0.08 },
    )
}

/// Where the parts of the bar's right end go for `n` tools in `bar`: flat `gnome_btn` squares, 6 from the right edge, 2 apart, the
/// first ones dropped when the tabs would be left under `GNOME_TABS_ROOM`.
pub fn gnome_tools(bar: Rect, n: usize, text_scale: f32) -> Vec<Rect> {
    let aw = gnome_btn(text_scale);
    let room = bar.width() - 2.0 * GNOME_BAR_PAD - GNOME_TABS_ROOM;
    let shown = if room <= 0.0 {
        0
    } else {
        (((room + GNOME_TOOL_GAP) / (aw + GNOME_TOOL_GAP)).floor() as usize).min(n)
    };
    let top = bar.min.y + (bar.height() - aw).max(0.0) / 2.0;
    let mut right = bar.max.x - GNOME_BAR_PAD;
    let mut out = vec![Rect::NOTHING; shown];
    for slot in out.iter_mut().rev() {
        *slot = Rect::from_min_size(egui::pos2(right - aw, top), egui::vec2(aw, aw));
        right -= aw + GNOME_TOOL_GAP;
    }
    out
}

/// The room the tools take at the right end of `bar` (0 for none): from the first shown tool's left edge, with the gap before it.
pub fn gnome_tools_w(bar: Rect, n: usize, text_scale: f32) -> f32 {
    gnome_tools(bar, n, text_scale)
        .first()
        .map_or(0.0, |r| bar.max.x - r.min.x + GNOME_TOOL_GAP)
}

/// The terminal's whole-cell grid in a GNOME body: padded `GNOME_TERM_PAD_X` left and right and `GNOME_TERM_PAD_TOP` at the top, down to
/// the body's bottom edge. `(cols, rows, grid rect)`.
pub fn gnome_grid(
    body: bevy_ui_core::layout::Rect,
    cell_w: f32,
    cell_h: f32,
) -> (u16, u16, bevy_ui_core::layout::Rect) {
    let cells = |room: f32, cell: f32| {
        if cell.is_finite() && cell > 0.0 {
            room.max(0.0).div_euclid(cell).min(f32::from(u16::MAX)) as u16
        } else {
            0
        }
    };
    let (cols, rows) = (
        cells(body.w - 2.0 * GNOME_TERM_PAD_X, cell_w),
        cells(body.h - GNOME_TERM_PAD_TOP, cell_h),
    );
    (
        cols,
        rows,
        bevy_ui_core::layout::Rect {
            x: body.x + GNOME_TERM_PAD_X,
            y: body.y + GNOME_TERM_PAD_TOP,
            w: f32::from(cols) * cell_w.max(0.0),
            h: f32::from(rows) * cell_h.max(0.0),
        },
    )
}

// ------------------------------------------------------------------------------------------- the Fluent tab strip (G3 U8)
//
// The Windows skin in Dark and Light (`Tokens::windows_fluent`, spec `g3-windows.md` 9) is a TabView: the pane has no header row, the
// row is the tab strip, 32 high on the base (1.1) with no line under it. The tabs are 32 high with the top corners rounded 8 and no
// underline; the pane's tools are 32 square subtle icon buttons at the right end of the strip. The terminal is a layer under the strip:
// 1.15 ground, a 1 px hairline (1.3) on its top and left edges, radius 8 on the top-left corner only, flush with the sidebar, and the
// grid padded 8.

/// The tab strip's height, a tab's and a tool's side: 32.
pub const FLUENT_BAR_H: f32 = 32.0;
/// The gap before the strip's right edge, and between two tools.
pub const FLUENT_BAR_PAD: f32 = 8.0;
pub const FLUENT_TOOL_GAP: f32 = 4.0;
/// The room the tabs keep before a tool is dropped.
const FLUENT_TABS_ROOM: f32 = 200.0;
/// The terminal's padding inside its layer.
pub const FLUENT_TERM_PAD: f32 = 8.0;
/// The layer's top-left radius, and its hairline.
pub const FLUENT_LAYER_RADIUS: f32 = 8.0;

thread_local! {
    // As the GNOME tab bar: the shell says here, every frame before the panes are read, whether this thread draws the Fluent tab strip.
    static FLUENT_TABS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Say whether this thread's shell draws the Fluent tab strip (`Tokens::windows_fluent`).
pub fn set_fluent_tabs(on: bool) {
    FLUENT_TABS.with(|g| g.set(on));
}

/// True while this thread's shell draws the Fluent tab strip.
pub fn fluent_tabs() -> bool {
    FLUENT_TABS.with(std::cell::Cell::get)
}

/// A tool's side and the strip's height at a text scale: 32, grown with the text.
pub fn fluent_btn(text_scale: f32) -> f32 {
    (FLUENT_BAR_H * finite_scale(text_scale)).max(FLUENT_BAR_H)
}

/// The strip's height at a text scale.
pub fn fluent_bar_h(text_scale: f32) -> f32 {
    fluent_btn(text_scale)
}

/// The selected tab's and a hovered tab's fill (1.4 on the base).
pub fn fluent_tab_fill(t: &Tokens) -> bevy_ui_core::tokens::Rgb {
    t.selection
}

/// A tool's hover fill (1.4 on the base).
pub fn fluent_hover(t: &Tokens) -> bevy_ui_core::tokens::Rgb {
    t.selection
}

/// Where the tools at the right end of `bar` go for `n` tools: 32 squares 8 from the right edge, 4 apart, the first ones dropped when the
/// tabs would be left under `FLUENT_TABS_ROOM`.
pub fn fluent_tools(bar: Rect, n: usize, text_scale: f32) -> Vec<Rect> {
    let aw = fluent_btn(text_scale);
    let room = bar.width() - 2.0 * FLUENT_BAR_PAD - FLUENT_TABS_ROOM;
    let shown = if room <= 0.0 {
        0
    } else {
        (((room + FLUENT_TOOL_GAP) / (aw + FLUENT_TOOL_GAP)).floor() as usize).min(n)
    };
    let top = bar.min.y + (bar.height() - aw).max(0.0) / 2.0;
    let mut right = bar.max.x - FLUENT_BAR_PAD;
    let mut out = vec![Rect::NOTHING; shown];
    for slot in out.iter_mut().rev() {
        *slot = Rect::from_min_size(egui::pos2(right - aw, top), egui::vec2(aw, aw));
        right -= aw + FLUENT_TOOL_GAP;
    }
    out
}

/// The room the tools take at the right end of `bar` (0 for none).
pub fn fluent_tools_w(bar: Rect, n: usize, text_scale: f32) -> f32 {
    fluent_tools(bar, n, text_scale)
        .first()
        .map_or(0.0, |r| bar.max.x - r.min.x + FLUENT_TOOL_GAP)
}

/// The terminal's whole-cell grid in a Fluent body (the layer): padded `FLUENT_TERM_PAD` on every side. `(cols, rows, grid rect)`.
pub fn fluent_grid(
    body: bevy_ui_core::layout::Rect,
    cell_w: f32,
    cell_h: f32,
) -> (u16, u16, bevy_ui_core::layout::Rect) {
    let cells = |room: f32, cell: f32| {
        if cell.is_finite() && cell > 0.0 {
            (room - 2.0 * FLUENT_TERM_PAD)
                .max(0.0)
                .div_euclid(cell)
                .min(f32::from(u16::MAX)) as u16
        } else {
            0
        }
    };
    let (cols, rows) = (cells(body.w, cell_w), cells(body.h, cell_h));
    (
        cols,
        rows,
        bevy_ui_core::layout::Rect {
            x: body.x + FLUENT_TERM_PAD,
            y: body.y + FLUENT_TERM_PAD,
            w: f32::from(cols) * cell_w.max(0.0),
            h: f32::from(rows) * cell_h.max(0.0),
        },
    )
}

/// `header_layout_at` for the Fluent strip: the tools are `fluent_tools` and the text room is what they leave.
pub fn fluent_header_layout(header: Rect, n: usize, text_scale: f32) -> HeaderLayout {
    let actions = fluent_tools(header, n, text_scale);
    let right = actions
        .first()
        .map_or(header.max.x - HEADER_PAD, |r| r.min.x - FLUENT_TOOL_GAP);
    HeaderLayout {
        text: Rect::from_min_max(
            egui::pos2(header.min.x + HEADER_PAD, header.min.y),
            egui::pos2(right.max(header.min.x + HEADER_PAD), header.max.y),
        ),
        hidden: n - actions.len(),
        actions,
    }
}

/// Paint the terminal layer in `rect`: the 1.15 ground with a 1 px hairline (1.3) on the top and left edges and the top-left corner
/// rounded 8 (the layer's inner fill follows the curve one pixel in).
pub fn paint_fluent_layer(painter: &egui::Painter, rect: Rect, tokens: &Tokens) {
    let outer = fluent_layer_radius(rect);
    painter.rect_filled(rect, outer, rgb(tokens.line));
    let inner = Rect::from_min_max(rect.min + egui::vec2(1.0, 1.0), rect.max);
    painter.rect_filled(
        inner,
        CornerRadius {
            nw: outer.nw.saturating_sub(1),
            ..outer
        },
        rgb(tokens.term_bg),
    );
}

fn fluent_layer_radius(rect: Rect) -> CornerRadius {
    CornerRadius {
        nw: FLUENT_LAYER_RADIUS
            .min(rect.width())
            .min(rect.height())
            .round() as u8,
        ne: 0,
        sw: 0,
        se: 0,
    }
}

/// The layer's edge over a body that has filled all of `rect` with the ground: the base in the corner outside the curve, and the hairline
/// along the top and left edges (the curve included). Paints nothing but the edge, so the grid and the text stay as they were.
pub fn paint_fluent_layer_edge(painter: &egui::Painter, rect: Rect, tokens: &Tokens) {
    let r = f32::from(fluent_layer_radius(rect).nw);
    if r <= 0.0 {
        return;
    }
    let corner = Rect::from_min_size(rect.min, egui::vec2(r, r));
    let p = painter.with_clip_rect(corner.intersect(painter.clip_rect()));
    // The square corner is the base, then the quarter disc of the layer on it: the hairline ring and the ground inside it.
    let full = Rect::from_min_size(rect.min, egui::vec2(2.0 * r + 2.0, 2.0 * r + 2.0));
    p.rect_filled(full, 0.0, rgb(tokens.app_bg));
    let round = CornerRadius::same(r as u8);
    p.rect_filled(full, round, rgb(tokens.line));
    let inner = Rect::from_min_max(full.min + egui::vec2(1.0, 1.0), full.max);
    p.rect_filled(
        inner,
        CornerRadius::same(r.max(1.0) as u8 - 1),
        rgb(tokens.term_bg),
    );
    // The straight edges: a 1 px line along the top and the left, from the curve to the end.
    let hair = rgb(tokens.line);
    painter.rect_filled(
        Rect::from_min_max(
            egui::pos2(rect.min.x + r, rect.min.y),
            egui::pos2(rect.max.x, rect.min.y + 1.0),
        ),
        0.0,
        hair,
    );
    painter.rect_filled(
        Rect::from_min_max(
            egui::pos2(rect.min.x, rect.min.y + r),
            egui::pos2(rect.min.x + 1.0, rect.max.y),
        ),
        0.0,
        hair,
    );
}

// ------------------------------------------------------------------------------------------------ the KDE tab bar (G4 U8)
//
// The KDE skin in Dark and Light (`Tokens::kde_flat`, spec `g4-kde.md` 9) has no header row in the pane: the row is the Breeze tab bar,
// 30 high on the toolbar colour (1.3) with the 1 px bottom border (1.5). The tab shows a status dot and the title, the selected one has a
// 2 px accent underline that sits on the border; the pane's tools (search, restart, add pane, split, close) are flat 30 buttons at the
// right end of the bar. The terminal is flush against the sidebar's 1 px separator on its own ground (1.14), padded 8 on every side.

/// The tab bar's height and a tool's side: 30.
pub const KDE_BAR_H: f32 = 30.0;
/// A flat tool button of the bar, and the "+" of the strip: 30 square.
pub const KDE_BTN: f32 = 30.0;
/// The gap before the bar's right edge and between two tools.
pub const KDE_BAR_PAD: f32 = 4.0;
pub const KDE_TOOL_GAP: f32 = 4.0;
/// The room the tabs keep before a tool is dropped: one minimum tab, the "+" and a margin.
const KDE_TABS_ROOM: f32 = 200.0;
/// The terminal's padding inside its ground, on every side.
pub const KDE_TERM_PAD: f32 = 8.0;
/// The accent over the bar under the pointer (spec 1.7).
pub const KDE_HOVER_TINT: f32 = 0.10;

thread_local! {
    // As the GNOME tab bar: the shell says here, every frame before the panes are read, whether this thread draws the KDE tab bar.
    static KDE_TABS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Say whether this thread's shell draws the KDE tab bar (`Tokens::kde_flat`).
pub fn set_kde_tabs(on: bool) {
    KDE_TABS.with(|g| g.set(on));
}

/// True while this thread's shell draws the KDE tab bar.
pub fn kde_tabs() -> bool {
    KDE_TABS.with(std::cell::Cell::get)
}

/// A tool's side and the bar's height at a text scale: 30, grown with the text.
pub fn kde_btn(text_scale: f32) -> f32 {
    (KDE_BTN * finite_scale(text_scale)).max(KDE_BTN)
}

/// The bar's height at a text scale.
pub fn kde_bar_h(text_scale: f32) -> f32 {
    kde_btn(text_scale)
}

/// The bar's fill (1.3): the toolbar colour.
pub fn kde_bar_fill(t: &Tokens) -> bevy_ui_core::tokens::Rgb {
    t.card
}

/// A tab's and a tool's hover fill: the accent at 0.10 over the bar (1.7), solid.
pub fn kde_bar_hover(t: &Tokens) -> bevy_ui_core::tokens::Rgb {
    crate::button::lerp(kde_bar_fill(t), t.accent, KDE_HOVER_TINT)
}

/// Where the tools at the right end of `bar` go for `n` tools: 30 squares, 4 from the right edge and 4 apart, the first ones dropped when
/// the tabs would be left under `KDE_TABS_ROOM`.
pub fn kde_tools(bar: Rect, n: usize, text_scale: f32) -> Vec<Rect> {
    let aw = kde_btn(text_scale);
    let room = bar.width() - 2.0 * KDE_BAR_PAD - KDE_TABS_ROOM;
    let shown = if room <= 0.0 {
        0
    } else {
        (((room + KDE_TOOL_GAP) / (aw + KDE_TOOL_GAP)).floor() as usize).min(n)
    };
    let top = bar.min.y + (bar.height() - aw).max(0.0) / 2.0;
    let mut right = bar.max.x - KDE_BAR_PAD;
    let mut out = vec![Rect::NOTHING; shown];
    for slot in out.iter_mut().rev() {
        *slot = Rect::from_min_size(egui::pos2(right - aw, top), egui::vec2(aw, aw));
        right -= aw + KDE_TOOL_GAP;
    }
    out
}

/// The room the tools take at the right end of `bar` (0 for none).
pub fn kde_tools_w(bar: Rect, n: usize, text_scale: f32) -> f32 {
    kde_tools(bar, n, text_scale)
        .first()
        .map_or(0.0, |r| bar.max.x - r.min.x + KDE_TOOL_GAP)
}

/// The terminal's whole-cell grid in a KDE body: padded `KDE_TERM_PAD` on every side. `(cols, rows, grid rect)`.
pub fn kde_grid(
    body: bevy_ui_core::layout::Rect,
    cell_w: f32,
    cell_h: f32,
) -> (u16, u16, bevy_ui_core::layout::Rect) {
    let cells = |room: f32, cell: f32| {
        if cell.is_finite() && cell > 0.0 {
            (room - 2.0 * KDE_TERM_PAD)
                .max(0.0)
                .div_euclid(cell)
                .min(f32::from(u16::MAX)) as u16
        } else {
            0
        }
    };
    let (cols, rows) = (cells(body.w, cell_w), cells(body.h, cell_h));
    (
        cols,
        rows,
        bevy_ui_core::layout::Rect {
            x: body.x + KDE_TERM_PAD,
            y: body.y + KDE_TERM_PAD,
            w: f32::from(cols) * cell_w.max(0.0),
            h: f32::from(rows) * cell_h.max(0.0),
        },
    )
}

/// `header_layout_at` for the KDE bar: the tools are `kde_tools` and the text room is what they leave.
pub fn kde_header_layout(header: Rect, n: usize, text_scale: f32) -> HeaderLayout {
    let actions = kde_tools(header, n, text_scale);
    let right = actions
        .first()
        .map_or(header.max.x - HEADER_PAD, |r| r.min.x - KDE_TOOL_GAP);
    HeaderLayout {
        text: Rect::from_min_max(
            egui::pos2(header.min.x + HEADER_PAD, header.min.y),
            egui::pos2(right.max(header.min.x + HEADER_PAD), header.max.y),
        ),
        hidden: n - actions.len(),
        actions,
    }
}

// ---------------------------------------------------------------------------------------------- the glass card (G1 U8, U11)
//
// The macOS skin in a Liquid Glass theme draws a pane as a floating card (spec `g1-macos-glass.md` 9 and 10.2): inset 8 from the
// toolbar and the window's right and bottom edges, radius 12 on the corners that touch the card's edge. It has no header row (U11:
// the title and state are the toolbar's subtitle, Find and the pane actions are the toolbar's right capsule): the card's top row is
// the tab strip, 32 high, on the pane's own ground, and under it the terminal sits as a second card inset 8 from the pane's left,
// right and bottom, radius 12, with the grid padded 8 inside it.

/// The gap between the card and the toolbar, the window's right and bottom edges (the sidebar's panel keeps its own 8 px on the left).
pub const GLASS_CARD_INSET: f32 = 8.0;
/// The radius of the card's free corners.
pub const GLASS_CARD_RADIUS: f32 = 12.0;
/// The tab strip, the card's top row: 32 high (the kit's `tabs::STRIP_H`).
pub const GLASS_STRIP_H: f32 = crate::tabs::STRIP_H;
/// How far the terminal card is inset from the pane's left, right and bottom edges.
pub const GLASS_TERM_INSET: f32 = 8.0;
/// The gap between the tab strip (or the find bar) and the terminal card: the selected tab ends 2 px above the strip's bottom, so 6 more
/// make the 8 px the card keeps from the tab on every side.
pub const GLASS_TERM_TOP_GAP: f32 = 6.0;
/// The radius of the terminal card over the pane's plate (the dark theme): concentric with the plate, so the plate's radius less the
/// card's inset (12 less 8, 4). Two equal radii read as a frame inside a frame (the design review of round 3).
pub const GLASS_TERM_RADIUS: f32 = GLASS_CARD_RADIUS - GLASS_TERM_INSET;
/// The radius of the terminal card in the light theme, which has no plate behind it (round 4: a black card in a white plate read as a
/// card inside a card): the card sits on the window ground and carries the pane's own radius, 12.
pub const GLASS_TERM_RADIUS_BARE: f32 = GLASS_CARD_RADIUS;
/// How far the tab strip's track is inset from the pane's left and right edge: the terminal card's own inset, so the track and the card
/// share their left and right edges.
pub const GLASS_STRIP_INSET: f32 = GLASS_TERM_INSET;
/// The radius of a tab (nested in the card's 12): the selected tab is the raised one.
pub const GLASS_TAB_RADIUS: f32 = 8.0;
/// The terminal's padding inside its card, on every side.
pub const GLASS_TERM_PAD: f32 = 8.0;
/// A ghost icon button in the glass strip: 28 px, radius 8.
pub const GLASS_ACTION_RADIUS: f32 = 8.0;

/// G1 U7: the material of the macOS glass pair (the ground tint, the card shadow, the panel top light), as pure functions the window's shell
/// and frame paint with.
pub mod material {
    use bevy_egui::egui;
    // The ground of the macOS glass pair carries a low frequency tint, so the sidebar and the toolbar read as a material and not a flat
    // colour (spec 1.1, 1.2: "a ground that carries a visible low frequency tint made of two or three large rounded rects at 6 percent
    // alpha"). The tint is three soft blobs (a blurred rounded rect each: an accent one over the upper sidebar and the toolbar, a lighter
    // one under the lower sidebar, a faint one at the toolbar's right). The sidebar's fill and the toolbar's bar are solid, so each of
    // them paints the same blobs over its own fill (`paint_material`); the ground between and behind them gets them first.
    //
    // The renderer blends a translucent colour in linear light, which shows a layer at about half the strength its alpha says
    // (`button::render_layer`), so the alphas below are the ones measured to paint the strength the acceptance rules read
    // (`scripts/gui/g1_u7.py`), not the spec's nominal 6 percent.

    /// The blur of the blobs: each fades over this many px at its edge, so there is no visible shape, only a drift of colour.
    pub const BLOB_BLUR: u8 = 120;
    /// The lower blob is the sidebar footer's plate (round 3: a band that faded in over the lower half read as a vertical wash): its top
    /// edge is the footer's rule, and it fades over only this much, so it is a step at the rule and flat on both sides, not a gradient.
    pub const LOWER_BLOB_BLUR: u8 = 12;
    /// How far the footer's rule is above the window's bottom edge (the footer: the Coordination row and the buttons, under the rule).
    pub const FOOTER_RULE_FROM_BOTTOM: f32 = 83.0;
    /// Where the accent blob over the sidebar's head ends, from the window's left edge, on a ground with no plate behind the pane.
    pub const BARE_UPPER_RIGHT: f32 = 60.0;
    /// How round a blob's rect is (the blur hides it).
    const BLOB_RADIUS: u8 = 120;

    /// One blob of the tint: its rect, its blur and its straight (not premultiplied) colour with alpha.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Blob {
        pub rect: egui::Rect,
        pub blur: u8,
        pub rgba: [u8; 4],
    }

    /// The blobs for a window of rect `screen`. `dark` is the scheme, `accent` the theme's accent. A band across the top (the toolbar's left
    /// and the head of the sidebar) is accent tinted, the sidebar's footer is a plate lighter in a dark theme and a cool grey in a light one (a
    /// light sidebar cannot get lighter), and the right of the toolbar has a faint accent drift of its own. The middle of the sidebar, where
    /// its list is, keeps the spec's fill exactly (`scripts/gui/g1_u5.py` reads it there).
    pub fn material_blobs(screen: egui::Rect, dark: bool, accent: [u8; 3]) -> [Blob; 3] {
        let (w, h) = (screen.width(), screen.height());
        let at = |x0: f32, y0: f32, x1: f32, y1: f32| {
            egui::Rect::from_min_max(
                egui::pos2(screen.min.x + x0, screen.min.y + y0),
                egui::pos2(screen.min.x + x1, screen.min.y + y1),
            )
        };
        let upper = at(-160.0, -160.0, 420.0, h * 0.18);
        // The plate starts at the footer's rule and runs past the window's bottom edge: flat on both sides of the rule.
        let lower = at(-160.0, h - FOOTER_RULE_FROM_BOTTOM, 400.0, h + 200.0);
        let corner = at(w - 540.0, -160.0, w + 160.0, 40.0);
        let rgba = |c: [u8; 3], a: u8| [c[0], c[1], c[2], a];
        let (alpha, ink) = if dark {
            (BLOB_ALPHA_DARK, [255, 255, 255])
        } else {
            (BLOB_ALPHA_LIGHT, [40, 48, 72])
        };
        // A theme's blob alphas apply on a glass base only (the flat rule, `LookKnobs::material_on`).
        let k = crate::motion::current_knobs();
        let alpha = match k.blob_alpha {
            Some(b) if k.material_on() => b.map(|v| (v * 255.0).round() as u8),
            _ => alpha,
        };
        let [a, b, c] = alpha;
        [
            Blob {
                rect: upper,
                blur: BLOB_BLUR,
                rgba: rgba(accent, a),
            },
            Blob {
                rect: lower,
                blur: LOWER_BLOB_BLUR,
                rgba: rgba(ink, b),
            },
            Blob {
                rect: corner,
                blur: BLOB_BLUR,
                rgba: rgba(accent, c),
            },
        ]
    }

    /// The alpha of the upper, lower and corner blob (of 255) in a dark and in a light theme, as measured on the pictures.
    pub const BLOB_ALPHA_DARK: [u8; 3] = [30, 22, 14];
    pub const BLOB_ALPHA_LIGHT: [u8; 3] = [36, 24, 16];

    /// Where the tint is painted, which sets its strength: over the sidebar's solid fill and over the toolbar's solid bar it is laid at a
    /// share of the ground's own, as a translucent panel shows a share of what is behind it. In a light theme the panel and the bar take
    /// less of it than the ground does (the ground takes 1.4 times the blobs' alpha), so the panel keeps its brightness and parts from the
    /// darker ground beside it by at least 6 in every channel (a light panel cannot get lighter than the ground's tint, only keep its
    /// distance from it).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Over {
        /// The ground between and behind the panels.
        Ground,
        /// The sidebar's panel.
        Panel,
        /// The toolbar's bar.
        Bar,
    }

    /// The share of the blobs' alpha `over` gets in a dark or a light theme.
    pub fn strength(dark: bool, over: Over) -> f32 {
        match (dark, over) {
            (true, _) => 1.0,
            (false, Over::Ground) => 1.4,
            (false, Over::Panel) => 0.55,
            (false, Over::Bar) => 0.5,
        }
    }

    /// Paint the tint of the ground, clipped to `clip`, for a window of rect `screen` in the look `t`.
    pub fn paint(
        p: &egui::Painter,
        screen: egui::Rect,
        clip: egui::Rect,
        t: &bevy_ui_core::tokens::Tokens,
        over: Over,
    ) {
        let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
        let p = p.with_clip_rect(clip);
        let shapes = if over == Over::Ground {
            ground_blob_shapes(
                screen,
                dark,
                t.accent,
                strength(dark, over),
                super::glass_plate(t),
            )
        } else {
            blob_shapes(screen, dark, t.accent, strength(dark, over))
        };
        for shape in shapes {
            p.add(shape);
        }
    }

    /// The blobs of the bare ground: the footer plate (`material_blobs`[1]) belongs to the sidebar's panel alone, so it is left out. On the
    /// ground it would lift the corner of the content pane's card at the bottom left to the card's own colour. Where the content pane paints
    /// no plate (`plate` false: the light theme) the ground behind it is bare, and the accent blob over the head of the sidebar would show
    /// as a smear across the tab strip and a step at the gap to the pane, so the bare ground keeps only the faint blob at the toolbar's right.
    pub fn ground_blob_shapes(
        screen: egui::Rect,
        dark: bool,
        accent: [u8; 3],
        strength: f32,
        plate: bool,
    ) -> Vec<egui::Shape> {
        // The ground's strength knob (a glass base only; 1 is today's).
        let k = crate::motion::current_knobs();
        let strength = if k.material_on() {
            strength * k.ground_strength
        } else {
            strength
        };
        let mut shapes = blob_shapes(screen, dark, accent, strength);
        let _plate = shapes.remove(1);
        if !plate {
            // The accent blob is drawn again, narrowed so it has faded out before the gap to the pane (the sidebar's left margin keeps its
            // tint, the gap and the pane's ground do not).
            let mut upper = material_blobs(screen, dark, accent)[0];
            upper.rect.max.x = screen.min.x + BARE_UPPER_RIGHT;
            let a = (f32::from(upper.rgba[3]) * strength).round() as u8;
            shapes[0] = egui::epaint::Shadow {
                offset: [0, 0],
                blur: upper.blur,
                spread: 0,
                color: egui::Color32::from_rgba_unmultiplied(
                    upper.rgba[0],
                    upper.rgba[1],
                    upper.rgba[2],
                    a,
                ),
            }
            .as_shape(upper.rect, BLOB_RADIUS)
            .into();
        }
        shapes
    }

    pub fn paint_blobs(
        p: &egui::Painter,
        screen: egui::Rect,
        clip: egui::Rect,
        dark: bool,
        accent: [u8; 3],
        strength: f32,
    ) {
        let p = p.with_clip_rect(clip);
        for shape in blob_shapes(screen, dark, accent, strength) {
            p.add(shape);
        }
    }

    /// The shapes of the blobs at `strength` (a share of their alpha), for a painter or for a shape list.
    pub fn blob_shapes(
        screen: egui::Rect,
        dark: bool,
        accent: [u8; 3],
        strength: f32,
    ) -> Vec<egui::Shape> {
        material_blobs(screen, dark, accent)
            .into_iter()
            .map(|b| {
                let a = (f32::from(b.rgba[3]) * strength).round() as u8;
                egui::epaint::Shadow {
                    offset: [0, 0],
                    blur: b.blur,
                    spread: 0,
                    color: egui::Color32::from_rgba_unmultiplied(
                        b.rgba[0], b.rgba[1], b.rgba[2], a,
                    ),
                }
                .as_shape(b.rect, BLOB_RADIUS)
                .into()
            })
            .collect()
    }

    /// The sidebar panel's alpha: the knob (0.5 to 1) on a glass base, else `today` (the sidebar's own number).
    pub fn sidebar_alpha(today: f32) -> f32 {
        let k = crate::motion::current_knobs();
        match k.sidebar_alpha {
            Some(a) if k.material_on() => a,
            _ => today,
        }
    }

    /// The toolbar capsule's alpha: the knob (0.5 to 1) on a glass base, else `today` (`LIGHT_CAPSULE_FILL` and its dark kin).
    pub fn capsule_alpha(today: f32) -> f32 {
        let k = crate::motion::current_knobs();
        match k.capsule_alpha {
            Some(a) if k.material_on() => a,
            _ => today,
        }
    }

    /// The soft shadow under the content pane's card (spec 2.7 for the pane, G1 U7: blur 16, y 4, alpha 0.20 in a dark theme and 0.10 in a
    /// light one).
    pub fn card_shadow(t: &bevy_ui_core::tokens::Tokens) -> egui::epaint::Shadow {
        let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
        let k = crate::motion::current_knobs();
        if let (true, true, Some(sh)) = (t.macos_glass, k.material_on(), k.card_shadow) {
            return sh.to_shadow();
        }
        egui::epaint::Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: egui::Color32::from_black_alpha(if dark { 51 } else { 26 }),
        }
    }

    /// The 1 px light along the sidebar panel's top edge, inside it (spec 2.2): white at 0.14 over a dark panel and 0.70 over a light one, as the
    /// window's renderer must paint it (`button::render_layer`). The sidebar paints its own at white 0.10 and 0.80 as written, and a white layer
    /// written like that renders as a grey line darker than the panel in the light theme (227 over 232), so the shell repaints it solved.
    pub fn panel_top_light(t: &bevy_ui_core::tokens::Tokens) -> egui::Color32 {
        let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
        crate::button::render_layer(([255, 255, 255], if dark { 0.14 } else { 0.70 }), t.dune)
    }
}

/// Whether the glass card paints its plate (the pane's own fill behind the tab strip and the terminal card). The dark theme does; the
/// light theme does not (round 4): the plate keeps its geometry for the layout and the terminal card sits on the window ground.
pub fn glass_plate(t: &Tokens) -> bool {
    !(t.macos_glass && t.scheme == bevy_ui_core::tokens::Scheme::Light)
}

/// The corner radius of a terminal body's fill: `GLASS_TERM_RADIUS` in the macOS glass pair (the terminal is a card on the plate),
/// `GLASS_TERM_RADIUS_BARE` where the plate is not painted (the light theme), else 0.
pub fn term_radius(t: &Tokens) -> f32 {
    if t.is_macos_family() {
        if glass_plate(t) {
            GLASS_TERM_RADIUS
        } else {
            GLASS_TERM_RADIUS_BARE
        }
    } else {
        0.0
    }
}

/// The header row of a glass card that keeps one (the chooser pane): 36 high.
pub const GLASS_CHOOSER_HEADER_H: f32 = 36.0;

/// The terminal card inside `rest` (the pane's body under its tab strip and find bar): inset `GLASS_TERM_INSET` on the left, right and
/// bottom and `GLASS_TERM_TOP_GAP` under the strip, never inverted.
pub fn glass_terminal(rest: Rect) -> Rect {
    let dx = GLASS_TERM_INSET.min(rest.width() / 2.0).max(0.0);
    let dy = GLASS_TERM_INSET.min(rest.height()).max(0.0);
    let top = GLASS_TERM_TOP_GAP.min((rest.height() - dy).max(0.0));
    Rect::from_min_max(
        egui::pos2(rest.min.x + dx, rest.min.y + top),
        egui::pos2(rest.max.x - dx, rest.max.y - dy),
    )
}

/// The room the pane tree tiles in the glass pair: `main` less `GLASS_CARD_INSET` on the top, right and bottom (the left edge is the
/// sidebar's gap already).
pub fn glass_card_area(main: bevy_ui_core::layout::Rect) -> bevy_ui_core::layout::Rect {
    let top = GLASS_CARD_INSET.min(main.h / 2.0).max(0.0);
    let side = GLASS_CARD_INSET.min(main.w / 2.0).max(0.0);
    bevy_ui_core::layout::Rect {
        x: main.x,
        y: main.y + top,
        w: (main.w - side).max(0.0),
        h: (main.h - 2.0 * top).max(0.0),
    }
}

/// The corners of the pane `pane` that lie on an edge of the card `area` are rounded to `GLASS_CARD_RADIUS`; a corner inside the
/// tiling (a split) stays square.
pub fn glass_corners(area: Rect, pane: Rect) -> CornerRadius {
    let near = |a: f32, b: f32| (a - b).abs() < 0.5;
    let r = GLASS_CARD_RADIUS as u8;
    let (left, right) = (near(pane.min.x, area.min.x), near(pane.max.x, area.max.x));
    let (top, bottom) = (near(pane.min.y, area.min.y), near(pane.max.y, area.max.y));
    CornerRadius {
        nw: if left && top { r } else { 0 },
        ne: if right && top { r } else { 0 },
        sw: if left && bottom { r } else { 0 },
        se: if right && bottom { r } else { 0 },
    }
}

/// The terminal grid in a glass body: padded `GLASS_TERM_PAD` on every side, in whole cells. `(cols, rows, grid rect)`.
pub fn glass_grid(
    body: bevy_ui_core::layout::Rect,
    cell_w: f32,
    cell_h: f32,
) -> (u16, u16, bevy_ui_core::layout::Rect) {
    let cells = |room: f32, cell: f32| {
        if cell.is_finite() && cell > 0.0 {
            ((room - 2.0 * GLASS_TERM_PAD).max(0.0) / cell)
                .floor()
                .min(f32::from(u16::MAX)) as u16
        } else {
            0
        }
    };
    let (cols, rows) = (cells(body.w, cell_w), cells(body.h, cell_h));
    (
        cols,
        rows,
        bevy_ui_core::layout::Rect {
            x: body.x + GLASS_TERM_PAD,
            y: body.y + GLASS_TERM_PAD,
            w: f32::from(cols) * cell_w.max(0.0),
            h: f32::from(rows) * cell_h.max(0.0),
        },
    )
}

#[derive(Default)]
struct GlassState {
    on: bool,
    /// (the pane's rect in the plain tiling of main, its rect in the card area), per pane.
    cards: Vec<(bevy_ui_core::layout::Rect, bevy_ui_core::layout::Rect)>,
}

thread_local! {
    // The window's chrome pass draws the shell and builds the layout dump on one thread, in one function: the shell says here which
    // look it drew, and what reads the pane geometry after it (the dump, the grid's cells) follows. A thread that never drew a glass
    // shell reads `off`, so every other pair and every test thread is unchanged.
    static GLASS: std::cell::RefCell<GlassState> = std::cell::RefCell::new(GlassState::default());
}

/// Say whether this thread's shell draws the glass card (every frame, before the panes are read), and where each pane went:
/// `cards` pairs each pane's rect in the plain tiling of main with its rect inside the card area.
pub fn set_glass_card(
    on: bool,
    cards: Vec<(bevy_ui_core::layout::Rect, bevy_ui_core::layout::Rect)>,
) {
    GLASS.with(|g| {
        *g.borrow_mut() = GlassState {
            on,
            cards: if on { cards } else { Vec::new() },
        }
    });
}

/// True while this thread's shell draws the glass card.
pub fn glass_card() -> bool {
    GLASS.with(|g| g.borrow().on)
}

/// The rect of the pane that the plain tiling of main puts at `plain`, in the glass card layout (`plain` itself when the card is off
/// or the pane is not known).
pub fn glass_pane_rect(plain: bevy_ui_core::layout::Rect) -> bevy_ui_core::layout::Rect {
    GLASS.with(|g| {
        let g = g.borrow();
        if !g.on {
            return plain;
        }
        g.cards
            .iter()
            .find(|(p, _)| *p == plain)
            .map_or(plain, |(_, c)| *c)
    })
}

/// One header action's square hit target at a text scale: `ACTION_W` grown with the text, never under the 24 px target floor.
pub fn action_w(text_scale: f32) -> f32 {
    let k = if text_scale.is_finite() {
        text_scale
    } else {
        1.0
    };
    (ACTION_W * k).max(crate::button::MIN_TARGET)
}

/// The glyph of a header action at a text scale: `ACTION_GLYPH` grown with the text (never smaller than at scale 1).
pub fn action_glyph(text_scale: f32) -> f32 {
    let k = if text_scale.is_finite() {
        text_scale
    } else {
        1.0
    };
    ACTION_GLYPH * k.max(1.0)
}
const HEADER_PAD: f32 = 12.0;
/// The title keeps at least this much room before an action is dropped.
const TITLE_MIN_W: f32 = 64.0;
/// The focused pane's ring width: thin, so it frames the pane without shouting. The accent marks the header (`HEADER_ACCENT_W`).
pub const RING_W: f32 = 1.5;
/// The accent bar at the left edge of a focused pane's header (not an underline: the rule under the header stays a quiet hairline).
pub const HEADER_ACCENT_W: f32 = 2.0;

/// The accent bar of a focused pane's header: `HEADER_ACCENT_W` wide, just inside the ring on the left edge, from below the pane's
/// rounded corner (the bar is straight, so it starts where the curve has moved out to the bar's outer edge) to the header's bottom.
pub fn header_accent_bar(header: Rect, r_panel: f32) -> Rect {
    let r = r_panel.max(0.0);
    let dx = (r - RING_W).max(0.0);
    let curve = r - (r * r - dx * dx).max(0.0).sqrt();
    Rect::from_min_max(
        egui::pos2(header.min.x + RING_W, header.min.y + curve.ceil() + 1.0),
        egui::pos2(header.min.x + RING_W + HEADER_ACCENT_W, header.max.y),
    )
}

/// A solid token colour as an egui colour.
pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// A token colour with alpha (0 clear, 255 solid).
pub fn rgba(c: [u8; 3], a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], a)
}

/// Fill in an AccessKit node: bounds, the focus action when `focusable`, a role and a name. Does nothing while AccessKit is
/// off. `extra` adds whatever else the role needs (value, selected, orientation).
pub fn set_node(
    ctx: &egui::Context,
    id: Id,
    rect: Rect,
    focusable: bool,
    role: accesskit::Role,
    name: &str,
    extra: impl FnOnce(&mut accesskit::Node),
) {
    crate::a11y::publish_at(ctx, id, rect, focusable, role, name, extra);
}

/// One line of text cut to `max_w` with an ellipsis, so a long title never pushes the header past its edge.
pub fn fit_text(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    max_w: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, max_w.max(1.0));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('\u{2026}');
    ui.painter().layout_job(job)
}

/// How a pane is named for assistive technology.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneRole {
    /// A grouped set of controls (`Role::Group`).
    Group,
    /// A landmark the person can jump to (`Role::Region`).
    Region,
}

/// One button in the pane header. `name` is what a screen reader says; `glyph` is the short text drawn on the button.
#[derive(Debug, Clone, PartialEq)]
pub struct PaneAction {
    pub id: String,
    pub name: String,
    pub glyph: String,
    pub enabled: bool,
    /// Drawn in the blocked colour (Close).
    pub danger: bool,
    /// Draw the hover look whatever the pointer does (the kit board shows the close hover state this way).
    pub show_hover: bool,
}

impl PaneAction {
    pub fn new(id: &str, name: &str, glyph: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            glyph: glyph.to_owned(),
            enabled: true,
            danger: false,
            show_hover: false,
        }
    }
    /// Draw the hover look whatever the pointer does (the kit board).
    pub fn hovered(mut self) -> Self {
        self.show_hover = true;
        self
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }
}

/// The colour of an enabled header action's glyph. A danger action (Close) is neutral at rest and takes the `blocked` token only
/// while `engaged` (hovered or focused), and then only where it reads at 3:1 on the header fill (`card`), else the plain text
/// colour.
pub fn action_ink(t: &Tokens, danger: bool, engaged: bool) -> [u8; 3] {
    if danger && engaged && contrast(t.blocked, t.card) >= 3.0 {
        t.blocked
    } else {
        t.text
    }
}

/// How many of `n` header actions fit in a header `width` wide beside a title of at least `TITLE_MIN_W`. The header never
/// grows past its width: the actions that do not fit are the first ones (the last, usually Close, stay).
pub fn visible_actions(width: f32, n: usize) -> usize {
    visible_actions_at(width, n, 1.0)
}

/// `visible_actions` for actions `action_w(text_scale)` wide.
pub fn visible_actions_at(width: f32, n: usize, text_scale: f32) -> usize {
    let room = width - 2.0 * HEADER_PAD - TITLE_MIN_W;
    if room <= 0.0 {
        return 0;
    }
    let a = action_w(text_scale);
    (((room + ACTION_GAP) / (a + ACTION_GAP)).floor() as usize).min(n)
}

/// Where the parts of a header go.
#[derive(Debug, Clone, PartialEq)]
pub struct HeaderLayout {
    /// The room for title and subtitle.
    pub text: Rect,
    /// One rect per shown action, in left to right order.
    pub actions: Vec<Rect>,
    /// How many actions did not fit.
    pub hidden: usize,
}

/// Lay the header out in `header` for `n` actions.
pub fn header_layout(header: Rect, n: usize) -> HeaderLayout {
    header_layout_at(header, n, 1.0)
}

/// `header_layout` with the actions at a text scale: each is `action_w(text_scale)` square, centred in the header.
pub fn header_layout_at(header: Rect, n: usize, text_scale: f32) -> HeaderLayout {
    if gnome_tabs() {
        return gnome_header_layout(header, n, text_scale);
    }
    if fluent_tabs() {
        return fluent_header_layout(header, n, text_scale);
    }
    if kde_tabs() {
        return kde_header_layout(header, n, text_scale);
    }
    let aw = action_w(text_scale);
    let shown = visible_actions_at(header.width(), n, text_scale);
    let top = header.min.y + (header.height() - aw).max(0.0) / 2.0;
    let mut right = header.max.x - HEADER_PAD;
    let mut actions = vec![Rect::NOTHING; shown];
    for slot in actions.iter_mut().rev() {
        let r = Rect::from_min_size(
            egui::pos2(right - aw, top),
            egui::vec2(aw, aw.min(header.height())),
        );
        *slot = r;
        right -= aw + ACTION_GAP;
    }
    let text_right = if shown == 0 {
        header.max.x - HEADER_PAD
    } else {
        right
    };
    HeaderLayout {
        text: Rect::from_min_max(
            egui::pos2(header.min.x + HEADER_PAD, header.min.y),
            egui::pos2(text_right.max(header.min.x + HEADER_PAD), header.max.y),
        ),
        actions,
        hidden: n - shown,
    }
}

/// `header_layout_at` for the GNOME tab bar: the tools are `gnome_tools` and the text room is what the tools leave.
pub fn gnome_header_layout(header: Rect, n: usize, text_scale: f32) -> HeaderLayout {
    let actions = gnome_tools(header, n, text_scale);
    let right = actions
        .first()
        .map_or(header.max.x - HEADER_PAD, |r| r.min.x - GNOME_TOOL_GAP);
    HeaderLayout {
        text: Rect::from_min_max(
            egui::pos2(header.min.x + HEADER_PAD, header.min.y),
            egui::pos2(right.max(header.min.x + HEADER_PAD), header.max.y),
        ),
        hidden: n - actions.len(),
        actions,
    }
}

/// `r` less `pad` on every side, never inverted.
pub fn pad_rect(r: Rect, pad: f32) -> Rect {
    let p = pad.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    r.shrink(p)
}

/// A pane: header and body in a bordered surface that fills the space it is given.
pub struct Pane<'a> {
    pub id_salt: Id,
    pub name: &'a str,
    pub title: &'a str,
    pub subtitle: Option<&'a str>,
    pub actions: &'a [PaneAction],
    pub focused: bool,
    pub role: PaneRole,
    /// Inner padding of the body (0 for a body that fills the pane).
    pub body_pad: f32,
    /// The macOS glass card (`glass_corners` of this pane): no header row and no title or actions (the toolbar has them), the body
    /// runs to the card's edges, and the corners that touch the card's edge are rounded. None for every other look.
    pub card: Option<CornerRadius>,
    /// A glass card that keeps a header row (title and actions) all the same: the chooser pane of an empty slot, which the toolbar's
    /// subtitle does not name and whose Cancel nothing else offers.
    pub card_header: bool,
    /// The GNOME tab bar (G2 U8, only with `Tokens::gnome_flat`): the header row is the tab bar the caller draws over the top of the body,
    /// so the pane paints no title, no subtitle and no outline, the body is the whole pane on the terminal's ground, and the actions are
    /// flat `GNOME_BTN` buttons at the right end of the bar.
    pub tab_bar: bool,
}

/// What a pane drew and what was pressed.
pub struct PaneOutput<R> {
    pub inner: R,
    /// The id of the header action pressed this frame.
    pub action: Option<String>,
    /// The header, for a click that should focus the pane.
    pub header: Response,
    /// The pane's id (the AccessKit node).
    pub id: Id,
    pub rect: Rect,
    /// The ids of the header action buttons that were drawn, in order.
    pub action_ids: Vec<Id>,
    /// How many actions did not fit the header.
    pub hidden_actions: usize,
}

impl<'a> Pane<'a> {
    pub fn new(id_salt: impl std::hash::Hash, name: &'a str, title: &'a str) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            name,
            title,
            subtitle: None,
            actions: &[],
            focused: false,
            role: PaneRole::Group,
            body_pad: 0.0,
            card: None,
            card_header: false,
            tab_bar: false,
        }
    }

    /// Draw the header row as the GNOME tab bar (see `Pane::tab_bar`). Ignored outside the GNOME flat pair.
    pub fn gnome_tab_bar(mut self, on: bool) -> Self {
        self.tab_bar = on;
        self
    }

    /// Keep a header row in the glass card (see `Pane::card_header`).
    pub fn glass_header(mut self, on: bool) -> Self {
        self.card_header = on;
        self
    }

    /// Draw the pane as the glass card with these corners (see `Pane::card`). Only for the macOS glass pair's tokens.
    pub fn glass_card(mut self, corners: CornerRadius) -> Self {
        self.card = Some(corners);
        self
    }

    /// Give the body the `BODY_PAD` inner padding, for a body that holds text.
    pub fn padded(mut self) -> Self {
        self.body_pad = BODY_PAD;
        self
    }

    pub fn subtitle(mut self, s: &'a str) -> Self {
        self.subtitle = Some(s);
        self
    }
    pub fn actions(mut self, a: &'a [PaneAction]) -> Self {
        self.actions = a;
        self
    }
    pub fn focused(mut self, f: bool) -> Self {
        self.focused = f;
        self
    }
    pub fn role(mut self, r: PaneRole) -> Self {
        self.role = r;
        self
    }

    /// Draw the pane into the space left in `ui` and run `body` in the area under the header.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        tokens: &Tokens,
        body: impl FnOnce(&mut Ui) -> R,
    ) -> PaneOutput<R> {
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::hover());
        let mut pane = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(self.id_salt));
        pane.set_clip_rect(rect.intersect(ui.clip_rect()));
        let id = pane.unique_id();
        let role = match self.role {
            PaneRole::Group => accesskit::Role::Group,
            PaneRole::Region => accesskit::Role::Region,
        };
        let name = if self.name.is_empty() {
            self.title
        } else {
            self.name
        };
        set_node(ui.ctx(), id, rect, false, role, name, |_| {});

        let radius = self
            .card
            .unwrap_or_else(|| CornerRadius::same(tokens.r_panel.round().clamp(0.0, 255.0) as u8));
        let card = self.card.is_some();
        // The Fluent tab strip (G3 U8) is the same flag with the Windows pair's tokens.
        let fbar = self.tab_bar && tokens.windows_fluent && !card;
        // The KDE Breeze tab bar (G4 U8) is the same flag with the KDE pair's tokens.
        let kbar = self.tab_bar && tokens.kde_flat && !card;
        let bar = (self.tab_bar && tokens.gnome_flat && !card) || fbar || kbar;
        let painter = pane.painter().clone();
        // The glass card in a light theme paints no plate (`glass_plate`): the terminal card sits on the window ground. A card that keeps
        // its header (the chooser) is painted.
        if fbar {
            // The base under the strip and the corner of the terminal layer (1.1): the layer is painted with the body.
            painter.rect_filled(rect, 0.0, rgb(tokens.app_bg));
        } else if bar {
            // The terminal's ground under the whole pane: the grid is padded 12 and 8 inside it and the tab bar is laid over its top.
            painter.rect_filled(rect, 0.0, rgb(tokens.term_bg));
        } else if !(card && !self.card_header && !glass_plate(tokens)) {
            painter.rect_filled(rect, radius, rgb(tokens.panel_top));
        }
        // The macOS glass pair has no outline round the content pane (spec 4.3, 6): it is a rounded fill on the window ground.
        if !tokens.macos_glass && !bar {
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, rgb(tokens.container_edge())),
                StrokeKind::Inside,
            );
        }

        // Header.
        let scale = crate::theme::text_scale(pane.ctx());
        // The glass card has no header row (G1 U11): its top is the tab strip the caller draws, so the header is empty and nothing
        // of the title or the actions is drawn.
        let bare = card && !self.card_header;
        let hh = if fbar {
            fluent_bar_h(scale)
        } else if kbar {
            kde_bar_h(scale)
        } else if bar {
            gnome_bar_h(scale)
        } else if bare {
            0.0
        } else if card {
            GLASS_CHOOSER_HEADER_H
        } else {
            header_h(scale)
        };
        let header_rect =
            Rect::from_min_size(rect.min, egui::vec2(rect.width(), hh.min(rect.height())));
        let actions: &[PaneAction] = if bare { &[] } else { self.actions };
        let layout = if fbar {
            fluent_header_layout(header_rect, actions.len(), scale)
        } else if kbar {
            kde_header_layout(header_rect, actions.len(), scale)
        } else if bar {
            gnome_header_layout(header_rect, actions.len(), scale)
        } else {
            header_layout_at(header_rect, actions.len(), scale)
        };
        if fbar {
            // The strip is the base itself: no fill, no line under it (the layer's hairline is the edge).
        } else if bar {
            // The bar: the header fill and the 1 px bottom border (1.5), nothing else (no title, no shadow).
            painter.rect_filled(
                header_rect,
                0.0,
                rgb(if kbar {
                    kde_bar_fill(tokens)
                } else {
                    gnome_bar_fill(tokens)
                }),
            );
            painter.hline(
                header_rect.x_range(),
                header_rect.max.y - 0.5,
                Stroke::new(1.0, rgb(tokens.line)),
            );
        } else {
            painter.rect_filled(
                if card {
                    header_rect
                } else {
                    header_rect.shrink(1.0)
                },
                CornerRadius {
                    nw: radius.nw,
                    ne: radius.ne,
                    sw: 0,
                    se: 0,
                },
                // The glass header is the content pane's own fill (no band of a second tone): 13 semibold title, 11 secondary state.
                rgb(if tokens.macos_glass {
                    tokens.panel_top
                } else {
                    tokens.card
                }),
            );
            // A quiet hairline under the header: the container edge, not the high-contrast rule. The glass card has none: its header
            // is one row of the card, and the tab strip under it is a row too.
            if !card {
                painter.hline(
                    header_rect.x_range(),
                    header_rect.max.y,
                    Stroke::new(1.0, rgb(tokens.container_edge())),
                );
            }
        }
        let header = pane.interact(header_rect, id.with("header"), Sense::CLICK);

        let title_font = crate::theme::title_font(pane.ctx());
        let title = fit_text(
            &pane,
            self.title,
            title_font.clone(),
            rgb(tokens.text),
            layout.text.width(),
        );
        let title_w = title.size().x;
        let ty = layout.text.center().y - title.size().y / 2.0;
        if !bare && !bar {
            painter.galley(egui::pos2(layout.text.min.x, ty), title, rgb(tokens.text));
        }
        if let Some(sub) = self.subtitle.filter(|_| !bare && !bar) {
            let x = layout.text.min.x + title_w + 8.0;
            let room = layout.text.max.x - x;
            // The subtitle is drawn whole or not at all: "Wo..." beside a title says nothing, and the state is still in the
            // pane's name for a reader and in the sidebar.
            let g = fit_text(
                &pane,
                sub,
                FontId::proportional(crate::theme::sizes(ui.ctx()).caption),
                rgb(tokens.text_dim),
                f32::INFINITY,
            );
            if room >= g.size().x {
                let y = layout.text.center().y - g.size().y / 2.0;
                painter.galley(egui::pos2(x, y), g, rgb(tokens.text_dim));
            }
        }

        // Actions: the last ones that fit.
        let first = actions.len() - layout.actions.len();
        let mut pressed = None;
        let mut action_ids = Vec::new();
        for (a, r) in actions[first..].iter().zip(&layout.actions) {
            let aid = id.with(("action", &a.id));
            action_ids.push(aid);
            let sense = if a.enabled {
                Sense::click()
            } else {
                Sense::hover()
            };
            let resp = pane.interact(*r, aid, sense);
            resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, a.enabled, &a.name));
            let hovered = a.enabled && (resp.hovered() || a.show_hover);
            let corner = CornerRadius::same(if card {
                GLASS_ACTION_RADIUS as u8
            } else {
                crate::theme::control_radius(pane.ctx()).round() as u8
            });
            if bar {
                crate::button::record_control_r(
                    pane.ctx(),
                    "button-ghost",
                    *r,
                    f32::from(corner.nw),
                );
            }
            if hovered {
                painter.rect_filled(
                    *r,
                    corner,
                    rgb(if fbar {
                        fluent_hover(tokens)
                    } else if kbar {
                        kde_bar_hover(tokens)
                    } else if bar {
                        gnome_bar_hover(tokens)
                    } else {
                        tokens.hover
                    }),
                );
                if kbar {
                    // A flat Breeze button gains its 1 px accent frame under the pointer (spec 4.2).
                    painter.rect_stroke(
                        *r,
                        corner,
                        Stroke::new(1.0, rgb(tokens.accent)),
                        StrokeKind::Inside,
                    );
                }
            }
            let fg = if a.enabled {
                rgb(action_ink(tokens, a.danger, hovered || resp.has_focus()))
            } else {
                rgb(crate::button::disabled_text(tokens, tokens.panel_top))
            };
            painter.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                &a.glyph,
                FontId::proportional(action_glyph(scale)),
                fg,
            );
            if resp.has_focus() {
                // The skin's ring, held inside the 28 px target (the header is 32 px tall, a ring outside would reach the
                // pane's edge and its neighbour): the width and opacity are the skin's, the gap and inner line are not used.
                let mut spec = crate::button::ring_spec_in(pane.ctx(), r.size());
                spec.gap = -spec.w;
                spec.inner = 0.0;
                for shape in crate::button::ring_shapes(*r, corner, spec, tokens) {
                    painter.add(shape);
                }
            }
            if a.enabled {
                resp.clone().on_hover_text(&a.name);
            }
            if a.enabled && resp.clicked() {
                pressed = Some(a.id.clone());
            }
        }

        // Body.
        let body_rect = if fbar {
            // The terminal layer runs from the strip to the pane's edges; the body is the whole pane, as the GNOME bar's is (the caller
            // draws the tab strip over its top).
            let layer = Rect::from_min_max(
                egui::pos2(rect.min.x, header_rect.max.y.min(rect.max.y)),
                rect.max,
            );
            paint_fluent_layer(&painter, layer, tokens);
            rect
        } else if bar {
            // The terminal runs to the pane's edges: the seam to the sidebar is the sidebar's own 1 px border, nothing of the pane's.
            rect
        } else if card {
            // The card's body (tab strip and terminal) runs to the card's edges: no 1 px border.
            Rect::from_min_max(
                egui::pos2(rect.min.x, header_rect.max.y.min(rect.max.y)),
                rect.max,
            )
        } else {
            Rect::from_min_max(
                egui::pos2(rect.min.x + 1.0, (header_rect.max.y + 1.0).min(rect.max.y)),
                egui::pos2(rect.max.x - 1.0, rect.max.y - 1.0),
            )
        };
        let body_rect = pad_rect(body_rect, self.body_pad);
        let mut body_ui = pane.new_child(UiBuilder::new().max_rect(body_rect).id_salt("body"));
        body_ui.set_clip_rect(body_rect.intersect(pane.clip_rect()));
        let inner = body(&mut body_ui);

        // The focus ring is drawn last so the body cannot paint over it.
        if self.focused {
            // A thin neutral ring around the pane (the control border), and the accent on the header only: a bar at its left edge.
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(RING_W, rgb(tokens.border)),
                StrokeKind::Inside,
            );
            painter.rect_filled(
                header_accent_bar(header_rect, tokens.r_panel),
                0.0,
                rgb(tokens.accent),
            );
        }

        PaneOutput {
            inner,
            action: pressed,
            header,
            id,
            rect,
            action_ids,
            hidden_actions: layout.hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_never_grows_past_its_width() {
        for w in [120.0, 252.0, 320.0, 390.0, 768.0, 1000.0] {
            let h = Rect::from_min_size(egui::pos2(5.0, 7.0), egui::vec2(w, HEADER_H));
            for n in 0..=10 {
                let l = header_layout(h, n);
                assert_eq!(l.actions.len() + l.hidden, n);
                for a in &l.actions {
                    assert!(a.min.x >= h.min.x && a.max.x <= h.max.x, "{w} {n}: {a:?}");
                    assert!(a.width() >= 24.0 && a.height() >= 24.0, "target size {a:?}");
                }
                for pair in l.actions.windows(2) {
                    assert!(pair[0].max.x <= pair[1].min.x, "{w} {n}: overlap");
                }
                assert!(l.text.width() >= 0.0);
                if let Some(first) = l.actions.first() {
                    assert!(
                        l.text.max.x <= first.min.x + 0.01,
                        "{w} {n}: text runs under an action"
                    );
                    assert!(
                        l.text.width() >= TITLE_MIN_W - 0.01,
                        "{w} {n}: title squeezed"
                    );
                }
            }
        }
    }

    #[test]
    fn the_header_inset_is_12_px_on_the_title_side_and_on_the_actions_side() {
        let h = Rect::from_min_size(egui::pos2(40.0, 7.0), egui::vec2(600.0, HEADER_H));
        let l = header_layout(h, 3);
        assert_eq!(HEADER_PAD, 12.0);
        assert_eq!(l.text.min.x - h.min.x, 12.0, "title inset");
        let last = l.actions.last().expect("three actions fit");
        assert_eq!(h.max.x - last.max.x, 12.0, "last action inset");
        // With no action the title still stops 12 px short of the right edge.
        let bare = header_layout(h, 0);
        assert_eq!(
            h.max.x - bare.text.max.x,
            12.0,
            "title inset with no action"
        );
    }

    #[test]
    fn the_header_and_its_actions_grow_with_the_text_scale_and_stay_inside_the_header() {
        let mut last = (0.0f32, 0.0f32);
        for k in [0.8f32, 1.0, 1.3, 1.6, 3.0] {
            let hh = header_h(k);
            let aw = action_w(k);
            assert!(hh >= HEADER_H && aw >= 24.0, "{k}");
            assert!(aw >= (ACTION_W * k).max(24.0) - 0.001, "{k}");
            assert!(
                hh >= last.0 && aw >= last.1,
                "{k}: grows, never shrinks, with the scale"
            );
            last = (hh, aw);
            for w in [390.0f32, 768.0, 1280.0] {
                let h = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, hh));
                let l = header_layout_at(h, 5, k);
                for a in &l.actions {
                    assert!(
                        a.width() >= aw - 0.001 && a.height() >= aw - 0.001,
                        "{k} {w}: {a:?}"
                    );
                    assert!(
                        a.min.y >= h.min.y && a.max.y <= h.max.y,
                        "{k} {w}: {a:?} leaves the header"
                    );
                    assert!(a.min.x >= h.min.x && a.max.x <= h.max.x, "{k} {w}");
                }
                assert_eq!(l.actions.len() + l.hidden, 5);
            }
        }
        assert_eq!(header_h(1.0), HEADER_H);
        assert!(header_h(1.6) > header_h(1.0) && action_w(1.6) > action_w(1.0));
        assert!(action_glyph(1.6) > action_glyph(1.0));
    }

    // G2 U8: the GNOME tab bar. The pane header row is the 38 high bar; the tools are flat 34 buttons at its right end.
    #[test]
    fn the_gnome_tab_bar_is_38_high_with_flat_34_tools_6_from_the_right_and_2_apart() {
        let bar = Rect::from_min_size(egui::pos2(280.0, 47.0), egui::vec2(1000.0, GNOME_BAR_H));
        let tools = gnome_tools(bar, 6, 1.0);
        assert_eq!(tools.len(), 6);
        for t in &tools {
            assert_eq!((t.width(), t.height()), (34.0, 34.0));
            assert_eq!(t.center().y, bar.center().y, "centred in the bar");
        }
        assert_eq!(bar.max.x - tools[5].max.x, GNOME_BAR_PAD);
        for pair in tools.windows(2) {
            assert_eq!(pair[1].min.x - pair[0].max.x, GNOME_TOOL_GAP);
        }
        // The tabs keep their room: a narrow bar drops the first tools and never overlaps.
        let narrow = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(322.0, GNOME_BAR_H));
        let few = gnome_tools(narrow, 6, 1.0);
        assert!(few.len() < 6 && few.len() >= 2);
        assert!(few[0].min.x >= GNOME_TABS_ROOM, "the tabs keep their room");
        assert_eq!(
            gnome_tools(narrow, 6, 1.0),
            gnome_header_layout(narrow, 6, 1.0).actions
        );
        assert_eq!(gnome_tools_w(bar, 0, 1.0), 0.0);
        assert_eq!(gnome_bar_h(1.0), 38.0);
        assert!(gnome_bar_h(1.6) > 38.0 && gnome_btn(1.6) > 34.0);
    }

    #[test]
    fn the_fluent_strip_is_32_high_with_32_tools_8_from_the_right_and_4_apart() {
        let bar = Rect::from_min_size(egui::pos2(280.0, 80.0), egui::vec2(1000.0, FLUENT_BAR_H));
        let tools = fluent_tools(bar, 5, 1.0);
        assert_eq!(tools.len(), 5);
        for t in &tools {
            assert_eq!((t.width(), t.height()), (32.0, 32.0));
            assert_eq!(t.center().y, bar.center().y);
        }
        assert_eq!(bar.max.x - tools[4].max.x, FLUENT_BAR_PAD);
        for pair in tools.windows(2) {
            assert_eq!(pair[1].min.x - pair[0].max.x, FLUENT_TOOL_GAP);
        }
        let narrow = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(322.0, FLUENT_BAR_H));
        let few = fluent_tools(narrow, 5, 1.0);
        assert!(few.len() < 5 && !few.is_empty());
        assert!(few[0].min.x >= FLUENT_TABS_ROOM, "the tabs keep their room");
        assert_eq!(
            fluent_tools(narrow, 5, 1.0),
            fluent_header_layout(narrow, 5, 1.0).actions
        );
        assert_eq!(fluent_tools_w(bar, 0, 1.0), 0.0);
        assert_eq!(fluent_bar_h(1.0), 32.0);
        assert!(fluent_bar_h(1.3) > 41.0 && fluent_btn(1.3) > 41.0);
    }

    #[test]
    fn the_fluent_grid_is_padded_8_on_every_side_in_whole_cells() {
        let body = bevy_ui_core::layout::Rect {
            x: 280.0,
            y: 112.0,
            w: 1000.0,
            h: 688.0,
        };
        let (cols, rows, grid) = fluent_grid(body, 8.0, 16.0);
        assert_eq!((cols, rows), (123, 42));
        assert_eq!((grid.x, grid.y), (288.0, 120.0));
        assert!(grid.x + grid.w <= body.x + body.w - FLUENT_TERM_PAD + 0.001);
        assert!(grid.y + grid.h <= body.y + body.h - FLUENT_TERM_PAD + 0.001);
        assert_eq!(fluent_grid(body, f32::NAN, 16.0).0, 0);
    }

    #[test]
    fn the_kde_bar_is_30_high_with_30_tools_4_from_the_right_and_4_apart() {
        let bar = Rect::from_min_size(egui::pos2(240.0, 98.0), egui::vec2(1040.0, KDE_BAR_H));
        let tools = kde_tools(bar, 5, 1.0);
        assert_eq!(tools.len(), 5);
        for t in &tools {
            assert_eq!((t.width(), t.height()), (30.0, 30.0));
            assert_eq!(t.center().y, bar.center().y);
        }
        assert_eq!(bar.max.x - tools[4].max.x, KDE_BAR_PAD);
        for pair in tools.windows(2) {
            assert_eq!(pair[1].min.x - pair[0].max.x, KDE_TOOL_GAP);
        }
        let narrow = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(322.0, KDE_BAR_H));
        let few = kde_tools(narrow, 5, 1.0);
        assert!(few.len() < 5 && !few.is_empty());
        assert!(few[0].min.x >= KDE_TABS_ROOM, "the tabs keep their room");
        assert_eq!(
            kde_tools(narrow, 5, 1.0),
            kde_header_layout(narrow, 5, 1.0).actions
        );
        assert_eq!(kde_tools_w(bar, 0, 1.0), 0.0);
        assert_eq!(kde_bar_h(1.0), 30.0);
        assert!(kde_bar_h(1.3) > 38.9 && kde_btn(1.3) > 38.9);
    }

    #[test]
    fn the_kde_grid_is_padded_8_on_every_side_in_whole_cells() {
        let body = bevy_ui_core::layout::Rect {
            x: 240.0,
            y: 128.0,
            w: 1040.0,
            h: 672.0,
        };
        let (cols, rows, grid) = kde_grid(body, 8.0, 16.0);
        assert_eq!((cols, rows), (128, 41));
        assert_eq!((grid.x, grid.y), (248.0, 136.0));
        assert!(grid.x + grid.w <= body.x + body.w - KDE_TERM_PAD + 0.001);
        assert!(grid.y + grid.h <= body.y + body.h - KDE_TERM_PAD + 0.001);
        assert_eq!(kde_grid(body, f32::NAN, 16.0).0, 0);
    }

    #[test]
    fn the_kde_hover_is_the_accent_at_0_10_over_the_bar() {
        use bevy_ui_core::tokens::{Theme, Tokens};
        let d = Tokens::kde_flat(Theme::Dark);
        assert_eq!(kde_bar_fill(&d), [0x31, 0x36, 0x3b]);
        assert_eq!(
            kde_bar_hover(&d),
            crate::button::lerp([0x31, 0x36, 0x3b], [0x3d, 0xae, 0xe9], 0.10)
        );
        let l = Tokens::kde_flat(Theme::Light);
        assert_eq!(kde_bar_fill(&l), [0xef, 0xf0, 0xf1]);
    }

    #[test]
    fn the_kde_header_row_follows_the_flag_of_the_thread_and_no_other_thread() {
        set_kde_tabs(true);
        assert_eq!(header_h(1.0), KDE_BAR_H);
        assert!(kde_tabs() && !gnome_tabs() && !fluent_tabs());
        let other = std::thread::spawn(|| (kde_tabs(), header_h(1.0)))
            .join()
            .unwrap();
        assert_eq!(other, (false, HEADER_H));
        set_kde_tabs(false);
        assert_eq!(header_h(1.0), HEADER_H);
    }

    #[test]
    fn the_fluent_header_row_follows_the_flag_of_the_thread_and_no_other_thread() {
        set_fluent_tabs(true);
        assert_eq!(header_h(1.0), FLUENT_BAR_H);
        assert!(fluent_tabs() && !gnome_tabs());
        let other = std::thread::spawn(|| (fluent_tabs(), header_h(1.0)))
            .join()
            .unwrap();
        assert_eq!(other, (false, HEADER_H));
        set_fluent_tabs(false);
        assert_eq!(header_h(1.0), HEADER_H);
    }

    #[test]
    fn the_gnome_header_row_follows_the_flag_of_the_thread_and_no_other_thread() {
        assert_eq!(header_h(1.0), HEADER_H);
        set_gnome_tabs(true);
        assert_eq!(header_h(1.0), GNOME_BAR_H, "the header row is the bar");
        std::thread::spawn(|| assert_eq!(header_h(1.0), HEADER_H))
            .join()
            .unwrap();
        set_gnome_tabs(false);
        assert_eq!(header_h(1.0), HEADER_H);
    }

    #[test]
    fn the_gnome_grid_is_padded_12_left_and_right_and_8_at_the_top_in_whole_cells() {
        use bevy_ui_core::layout::Rect as R;
        let body = R {
            x: 280.0,
            y: 85.0,
            w: 1000.0,
            h: 715.0,
        };
        let (cols, rows, grid) = gnome_grid(body, 8.0, 16.0);
        // (1000 - 24) / 8 = 122 columns, (715 - 8) / 16 = 44.2 rows.
        assert_eq!((cols, rows), (122, 44));
        assert_eq!((grid.x, grid.y), (292.0, 93.0));
        assert_eq!((grid.w, grid.h), (976.0, 704.0));
        assert!(grid.x + grid.w <= body.x + body.w - GNOME_TERM_PAD_X + 0.001);
        assert_eq!(gnome_grid(body, f32::NAN, 16.0).0, 0);
        assert_eq!(gnome_grid(body, 8.0, 0.0).1, 0);
    }

    #[test]
    fn the_gnome_selected_tab_is_fg_0_10_over_the_bar_in_dark_and_0_08_in_light() {
        use bevy_ui_core::tokens::{Theme, Tokens};
        let dark = Tokens::gnome_flat(Theme::Dark);
        let light = Tokens::gnome_flat(Theme::Light);
        assert_eq!(gnome_bar_fill(&dark), [0x30; 3]);
        assert_eq!(gnome_selected_fill(&dark), [69; 3]);
        assert_eq!(gnome_bar_fill(&light), [0xeb; 3]);
        assert_eq!(gnome_selected_fill(&light), [220; 3]);
        for t in [&dark, &light] {
            assert_ne!(
                gnome_bar_hover(t),
                gnome_bar_fill(t),
                "hover is seen on the bar"
            );
            assert_ne!(gnome_selected_fill(t), gnome_bar_fill(t));
        }
    }

    #[test]
    fn narrow_headers_keep_the_last_actions() {
        // 252 px (the main region at 320 wide) fits 6 actions beside the title; 10 asked, the first 4 are hidden.
        let h = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(252.0, HEADER_H));
        let l = header_layout(h, 10);
        assert!(l.hidden > 0 && l.hidden < 10, "{}", l.hidden);
        assert_eq!(visible_actions(40.0, 3), 0);
        assert_eq!(visible_actions(1000.0, 3), 3);
        assert_eq!(visible_actions(1000.0, 0), 0);
    }

    #[test]
    fn the_glass_card_is_inset_8_on_the_top_right_and_bottom_and_has_no_header_row() {
        use bevy_ui_core::layout::Rect as R;
        let main = R {
            x: 240.0,
            y: 52.0,
            w: 1040.0,
            h: 748.0,
        };
        let c = glass_card_area(main);
        assert_eq!((c.x, c.y, c.w, c.h), (240.0, 60.0, 1032.0, 732.0));
        assert_eq!(c.x + c.w, 1280.0 - 8.0);
        assert_eq!(c.y + c.h, 800.0 - 8.0);
        // The card's top row is the 32 px tab strip; the terminal card under it is inset 8 on the left, right and bottom and 6 under the strip.
        assert_eq!(GLASS_STRIP_H, 32.0);
        let rest = Rect::from_min_size(egui::pos2(240.0, 92.0), egui::vec2(1032.0, 700.0));
        let t = glass_terminal(rest);
        assert_eq!(
            (t.min.x, t.min.y, t.max.x, t.max.y),
            (248.0, 98.0, 1264.0, 784.0)
        );
        // A sliver of a body never inverts.
        let sliver = glass_terminal(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(5.0, 3.0),
        ));
        assert!(
            sliver.width() >= 0.0 && sliver.height() >= 0.0,
            "{sliver:?}"
        );
        // A tiny main never inverts.
        let tiny = glass_card_area(R {
            x: 0.0,
            y: 0.0,
            w: 5.0,
            h: 9.0,
        });
        assert!(tiny.w >= 0.0 && tiny.h >= 0.0);
    }

    // Round 3 (design review): the terminal card sits 8 px inside the pane's plate, whose radius is 12, so its radius is the concentric
    // 12 less 8: 4 (two radii of 12 read as a frame inside a frame). The tab strip's track shares the card's left and right edges.
    #[test]
    fn the_terminal_card_is_concentric_with_the_plate_and_the_strip_shares_its_edges() {
        assert_eq!(GLASS_TERM_RADIUS, 4.0);
        assert_eq!(GLASS_TERM_RADIUS, GLASS_CARD_RADIUS - GLASS_TERM_INSET);
        assert_eq!(GLASS_STRIP_INSET, GLASS_TERM_INSET);
        use bevy_ui_core::skin::Skin;
        use bevy_ui_core::tokens::{Theme, Tokens};
        let glass = Tokens::for_look(Theme::LiquidGlassDark, false, Skin::MacOs);
        assert_eq!(term_radius(&glass), 4.0);
        assert!(glass_plate(&glass), "the dark theme keeps its plate");
        let light = Tokens::for_look(Theme::LiquidGlassLight, false, Skin::MacOs);
        assert!(!glass_plate(&light), "the light theme paints no plate");
        assert_eq!(
            term_radius(&light),
            12.0,
            "with no plate behind it the card carries the pane's own radius"
        );
        assert!(glass_plate(&Tokens::for_theme(Theme::Light, false)));
        let plain = Tokens::for_theme(Theme::Dark, false);
        assert_eq!(
            term_radius(&plain),
            0.0,
            "other pairs keep a square terminal"
        );
        let rest = Rect::from_min_size(egui::pos2(240.0, 92.0), egui::vec2(1032.0, 700.0));
        let term = glass_terminal(rest);
        assert_eq!(
            term.min.x - rest.min.x,
            GLASS_STRIP_INSET,
            "the card and the strip start together"
        );
        assert_eq!(rest.max.x - term.max.x, GLASS_STRIP_INSET);
    }

    #[test]
    fn the_glass_grid_is_padded_8_on_every_side_in_whole_cells() {
        use bevy_ui_core::layout::Rect as R;
        let body = R {
            x: 240.0,
            y: 128.0,
            w: 1032.0,
            h: 664.0,
        };
        let (cols, rows, grid) = glass_grid(body, 8.0, 16.0);
        // (1032 - 16) / 8 = 127 columns, (664 - 16) / 16 = 40.5 rows.
        assert_eq!((cols, rows), (127, 40));
        assert_eq!((grid.x, grid.y), (248.0, 136.0));
        assert_eq!((grid.w, grid.h), (127.0 * 8.0, 40.0 * 16.0));
        // 8 px of body is left at the right and bottom at least: the grid never reaches the padding.
        assert!(grid.x + grid.w <= body.x + body.w - GLASS_TERM_PAD + 0.001);
        assert!(grid.y + grid.h <= body.y + body.h - GLASS_TERM_PAD + 0.001);
        assert_eq!(glass_grid(body, 0.0, 16.0).0, 0);
        assert_eq!(
            glass_grid(body, f32::NAN, 16.0).0,
            0,
            "a degenerate cell gives no columns"
        );
        assert_eq!(glass_grid(body, 8.0, 0.0).1, 0, "and no rows");
    }

    #[test]
    fn the_header_height_follows_the_glass_flag_of_the_thread_and_no_other_thread() {
        assert_eq!(header_h(1.0), HEADER_H);
        set_glass_card(true, Vec::new());
        assert_eq!(header_h(1.0), 0.0, "no header row in the glass card");
        std::thread::spawn(|| assert_eq!(header_h(1.0), HEADER_H))
            .join()
            .unwrap();
        set_glass_card(false, Vec::new());
        assert_eq!(header_h(1.0), HEADER_H);
    }

    // G1 U7: the material. Three blobs of tint (the accent at the head of the sidebar and the toolbar, white or a cool grey low in the
    // sidebar, a faint accent at the toolbar's right); the middle of the sidebar's list (25 to 75 percent of its height) and the ground
    // under its panel are out of reach of every blob, so the spec's fill is exact where `g1_u5.py` reads it.
    #[test]
    fn the_material_is_three_blobs_that_leave_the_middle_of_the_sidebar_and_the_ground_under_it_alone()
     {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let accent = [10, 132, 255];
        for dark in [true, false] {
            let blobs = material::material_blobs(screen, dark, accent);
            assert_eq!(blobs.len(), 3);
            assert_eq!(blobs[0].rgba[..3], accent, "the head is the accent");
            assert_eq!(
                blobs[2].rgba[..3],
                accent,
                "the toolbar's right is the accent"
            );
            assert_eq!(
                blobs[1].rgba[..3],
                if dark { [255, 255, 255] } else { [40, 48, 72] }
            );
            let (panel_top, panel_h) = (60.0, 732.0);
            let (q1, q3) = (panel_top + panel_h * 0.25, panel_top + panel_h * 0.75);
            // A blob's alpha is gone one half-blur past its rect.
            let reach = |b: &material::Blob| f32::from(b.blur) / 2.0;
            assert!(
                blobs[0].rect.max.y + reach(&blobs[0]) <= q1,
                "{dark}: the head ends above 25 percent: {:?}",
                blobs[0]
            );
            assert!(
                blobs[1].rect.min.y - reach(&blobs[1]) >= q3,
                "{dark}: the low blob starts under 75 percent: {:?}",
                blobs[1]
            );
            // The footer plate's edge is a step at the footer's rule (fading over a few px), not a gradient: a wash over the lower half
            // read as one in the round 3 review.
            assert!(
                blobs[1].blur <= 16
                    && (blobs[1].rect.min.y - (800.0 - material::FOOTER_RULE_FROM_BOTTOM)).abs()
                        < 0.01,
                "{dark}: the plate starts at the footer's rule and fades over a few px: {:?}",
                blobs[1]
            );
            assert!(
                blobs[2].rect.min.x > 400.0,
                "{dark}: the toolbar's right blob is far from the sidebar"
            );
            // The toolbar and the sidebar's head are inside the head blob.
            assert!(
                blobs[0].rect.contains(egui::pos2(120.0, 26.0))
                    && blobs[0].rect.contains(egui::pos2(120.0, 100.0))
            );
            assert!(blobs.iter().all(|b| b.rgba[3] > 0 && b.blur > 0));
        }
        // The size follows the window, not a constant: a 390 x 844 window keeps the same bands.
        let narrow = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(390.0, 844.0));
        let b = material::material_blobs(narrow, true, accent);
        assert!(b[0].rect.max.y < b[1].rect.min.y);
    }

    #[test]
    fn the_tint_is_laid_at_a_share_of_its_strength_over_the_panel_and_the_bar_in_light_and_in_full_in_dark()
     {
        for over in [
            material::Over::Ground,
            material::Over::Panel,
            material::Over::Bar,
        ] {
            assert_eq!(
                material::strength(true, over),
                1.0,
                "dark takes the blobs as they are"
            );
        }
        // Light: the ground darker than the panel and the bar, so the panel keeps its brightness and parts from the ground.
        let (g, p, b) = (
            material::strength(false, material::Over::Ground),
            material::strength(false, material::Over::Panel),
            material::strength(false, material::Over::Bar),
        );
        assert!(
            g > 1.0 && p < 1.0 && b < 1.0 && g > p && g > b,
            "{g} {p} {b}"
        );
        // The shapes carry that share of the alpha.
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let full = material::blob_shapes(screen, false, [0, 122, 255], 1.0);
        let half = material::blob_shapes(screen, false, [0, 122, 255], 0.5);
        assert_eq!(full.len(), 3);
        for (f, h) in full.iter().zip(&half) {
            let (egui::Shape::Rect(f), egui::Shape::Rect(h)) = (f, h) else {
                panic!("blobs are blurred rects")
            };
            assert!(f.blur_width > 0.0 && f.blur_width == h.blur_width);
            assert!(
                f.fill.a() > h.fill.a() && h.fill.a() > 0,
                "{} {}",
                f.fill.a(),
                h.fill.a()
            );
        }
    }

    #[test]
    fn the_card_shadow_is_blur_16_y_4_and_black_0_20_in_dark_and_0_10_in_light() {
        use bevy_ui_core::tokens::{Theme, Tokens};
        let dark = material::card_shadow(&Tokens::macos_glass(Theme::LiquidGlassDark, false));
        let light = material::card_shadow(&Tokens::macos_glass(Theme::LiquidGlassLight, false));
        for s in [dark, light] {
            assert_eq!((s.offset, s.blur, s.spread), ([0, 4], 16, 0));
        }
        assert_eq!(dark.color.a(), (0.20f32 * 255.0).round() as u8);
        assert_eq!(light.color.a(), (0.10f32 * 255.0).round() as u8);
    }

    #[test]
    fn the_material_knobs_apply_on_a_glass_base_and_are_ignored_on_any_other() {
        use crate::motion::{LookKnobs, ShadowKnob, set_look_knobs};
        use bevy_ui_core::skin::Skin;
        use bevy_ui_core::tokens::Theme;
        let ctx = egui::Context::default();
        let glass = Tokens::macos_glass(Theme::LiquidGlassDark, false);
        let flat = Tokens::for_look(Theme::Dark, false, Skin::MacOs);
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 800.0));
        let today_card = material::card_shadow(&glass);
        let today_blobs = material::material_blobs(screen, true, glass.accent);
        let knobs = LookKnobs {
            glass_base: true,
            ground_strength: 0.5,
            blob_alpha: Some([1.0, 0.5, 0.0]),
            sidebar_alpha: Some(0.7),
            capsule_alpha: Some(0.6),
            card_shadow: Some(ShadowKnob {
                blur: 99.0,
                y: 8.0,
                alpha: 0.5,
            }),
            ..LookKnobs::default()
        };
        set_look_knobs(&ctx, knobs);
        let sh = material::card_shadow(&glass);
        assert_eq!(
            (sh.blur, sh.offset, sh.color.a()),
            (64, [0, 8], 128),
            "bounds clamp"
        );
        assert_eq!(material::card_shadow(&flat), material::card_shadow(&flat));
        assert_ne!(
            material::card_shadow(&flat),
            sh,
            "a non glass look keeps its own shadow"
        );
        let b = material::material_blobs(screen, true, glass.accent);
        assert_eq!([b[0].rgba[3], b[1].rgba[3], b[2].rgba[3]], [255, 128, 0]);
        assert_eq!(material::sidebar_alpha(0.9), 0.7);
        assert_eq!(material::capsule_alpha(0.85), 0.6);
        let strong = material::ground_blob_shapes(screen, true, glass.accent, 1.0, true);
        set_look_knobs(
            &ctx,
            LookKnobs {
                glass_base: true,
                ..LookKnobs::default()
            },
        );
        let plain = material::ground_blob_shapes(screen, true, glass.accent, 1.0, true);
        assert_ne!(strong, plain, "ground strength 0.5 paints less");
        // The flat rule: the same knobs on a base that is not glass change nothing.
        set_look_knobs(
            &ctx,
            LookKnobs {
                glass_base: false,
                ..knobs
            },
        );
        assert_eq!(material::card_shadow(&glass), today_card);
        assert_eq!(
            material::material_blobs(screen, true, glass.accent),
            today_blobs
        );
        assert_eq!(material::sidebar_alpha(0.9), 0.9);
        assert_eq!(material::capsule_alpha(0.85), 0.85);
        assert_eq!(
            material::ground_blob_shapes(screen, true, glass.accent, 1.0, true),
            plain
        );
    }
}
