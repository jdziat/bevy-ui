//! Selectable lists with keyboard navigation and copyable text (task K2).
//!
//! The model half is pure: `Nav`, `navigate`, `TypeAhead` and `ListState` hold selection, roving focus and type-ahead and
//! are tested without a window. `list` draws a short list in full; `virtual_list::virtual_list` draws a long one.
//! The list is one tab stop (roving focus): Up and Down move the selected row, and AccessKit sees the selected row as
//! the list's active descendant, with `Role::List` and `Role::ListItem` rows that say "item N of M".

use crate::egui;
use crate::scroll::ScrollState;
use crate::virtual_list::{ListOutput, RowCtx, RowInfo, VirtualOptions, virtual_list};
use bevy_ui_core::layout::{SELECT_BAR_INSET, SELECT_BAR_PAD_Y, SELECT_BAR_W};
use bevy_ui_core::tokens::{Rgb, Theme, Tokens};

/// What marks a row beyond its text. Selected: the `segment` fill and the accent bar, no outline: the full outline is for focus. A
/// selected row that has the keyboard shows the focus ring (a 2 px accent outline) and nothing else around it, one ring. Only High
/// Contrast, where a fill alone is not enough, also draws the 1 px `selection_border` on a selected row without focus. Hovered: a
/// fill only, so hover never looks selected.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowMarks {
    pub fill: Option<Rgb>,
    pub border: Option<(f32, Rgb)>,
    pub bar: Option<Rgb>,
}

/// The marks of a row. Pure: `paint_row_marks` and the tests read the same function.
pub fn row_marks(t: &Tokens, selected: bool, focused: bool, hovered: bool) -> RowMarks {
    if t.macos_glass && selected {
        // The macOS skin in a Liquid Glass theme (spec 5.5): the translucent selection overlay (`glass_selection`, painted by
        // `paint_selected_marks` because it is not a solid colour), no bar and no stroke; the keyboard's ring is the 3 px one.
        return RowMarks {
            fill: None,
            border: None,
            bar: None,
        };
    }
    if selected && t.macos_flat {
        // The macOS flat look, as a polished AppKit app draws a custom list (Prowl: `accentColor.opacity(0.18)` in a radius 5 shape):
        // the accent at 18 percent over the pane while the list has the keyboard, the gray inactive fill when it does not. The text
        // stays the theme's text. No bar, and no ring on the row (the focus ring of a list surrounds the whole list).
        return RowMarks {
            fill: Some(if focused {
                crate::button::lerp(t.panel_top, t.accent, 0.18)
            } else {
                t.selection_inactive
            }),
            border: if t.theme == Theme::HighContrast {
                Some((1.0, t.selection_border))
            } else {
                None
            },
            bar: None,
        };
    }
    if selected {
        // The GNOME flat pair (spec `g2-gnome.md` 5.2, 9.1): the selection is the one selection tint, with no bar and no spine.
        RowMarks {
            fill: Some(if t.gnome_flat { t.selection } else { t.segment }),
            border: if focused {
                Some((2.0, t.accent))
            } else if t.theme == Theme::HighContrast {
                Some((1.0, t.selection_border))
            } else {
                None
            },
            bar: if t.gnome_flat { None } else { Some(t.accent) },
        }
    } else if hovered {
        RowMarks {
            fill: Some(t.hover),
            border: None,
            bar: None,
        }
    } else {
        RowMarks {
            fill: None,
            border: None,
            bar: None,
        }
    }
}

/// The corner radius of a selected row, a hovered row or a tab of height `h`: a rounded rectangle from `r_control`, never a capsule
/// (held to 35 percent of the height, so a 22 px row is 7.7 px, not a pill).
pub fn row_radius(t: &Tokens, h: f32) -> f32 {
    t.r_control.min(h * 0.35)
}

/// `row_radius` in the registered skin: a row sits two pixels inside the control corner (never under 2, never a capsule), so it
/// follows the curve of the popup or control that holds it.
pub fn row_radius_in(ctx: &egui::Context, h: f32) -> f32 {
    (crate::theme::control_radius(ctx) - 2.0)
        .max(2.0)
        .min(h * 0.35)
}

/// The accent bar inside a selected fill: the window sidebar's geometry (`bevy_ui_core::layout::select_bar`): 3 px wide,
/// 4 px in from the left edge, fully rounded ends. The sidebar's rows are tall and keep 10 px above and below; a 24 px kit row
/// would be left with a 2 px sliver, so the room is held to a quarter of the height (the same 10 px from 40 px up).
pub fn select_bar(fill: egui::Rect) -> egui::Rect {
    let pad = SELECT_BAR_PAD_Y.min(fill.height() * 0.25);
    egui::Rect::from_min_size(
        egui::pos2(fill.left() + SELECT_BAR_INSET, fill.top() + pad),
        egui::vec2(SELECT_BAR_W, (fill.height() - 2.0 * pad).max(0.0)),
    )
}

/// The selection fill of a row in the macOS glass pair (spec 1.6 and 1.7) as a layer over whatever the row sits on: the accent at 22
/// percent (dark) or 16 percent (light) in a key window, white 10 percent or black 8 percent in an inactive one.
pub fn glass_selection(t: &Tokens, key_window: bool) -> crate::button::Layer {
    let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
    match (key_window, dark) {
        (true, true) => (t.accent, 0.22),
        (true, false) => (t.accent, 0.16),
        (false, true) => ([255; 3], 0.10),
        (false, false) => ([0; 3], 0.08),
    }
}

/// Paint the border and the accent bar of a selected row or tab on top of its fill. `focused` is the list's own focus. In the macOS
/// glass pair the row has no bar and no stroke: it paints the `glass_selection` overlay (over the pane, solid) itself, and the keyboard's 3 px ring.
pub fn paint_selected_marks(
    p: &egui::Painter,
    fill: egui::Rect,
    radius: f32,
    t: &Tokens,
    focused: bool,
) {
    paint_selected_marks_at(p, fill, radius, t, focused, 1.0);
}

/// `paint_selected_marks` with the glass selection shown at `level` (0 to 1): a selection that is arriving or leaving fades over
/// 200 ms (`motion`). Other pairs ignore `level` (they have no fade).
pub fn paint_selected_marks_at(
    p: &egui::Painter,
    fill: egui::Rect,
    radius: f32,
    t: &Tokens,
    focused: bool,
    level: f32,
) {
    if t.macos_glass {
        let key = p.ctx().input(|i| i.viewport().focused) != Some(false);
        let corner = egui::CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8);
        // Solid, the overlay composited over the content pane: a translucent accent cannot be drawn faithfully (over a light ground the
        // window's linear-light blend has no translucent colour for it), and the spec's number is "over the pane".
        p.rect_filled(
            fill,
            corner,
            crate::button::rgb(crate::button::lerp(
                t.panel_top,
                crate::button::over(glass_selection(t, key), t.panel_top),
                level.clamp(0.0, 1.0),
            )),
        );
        crate::button::record_control(p.ctx(), "selected-row", fill);
        if focused && level >= 1.0 {
            crate::button::paint_ring_on(p, fill, t, corner);
        }
        return;
    }
    let m = row_marks(t, true, focused, false);
    let c = |c: Rgb| egui::Color32::from_rgb(c[0], c[1], c[2]);
    if let Some((w, col)) = m.border {
        p.rect_stroke(
            fill,
            radius,
            egui::Stroke::new(w, c(col)),
            egui::StrokeKind::Inside,
        );
    }
    if let Some(col) = m.bar {
        if let Some(pill) = windows_pill(p.ctx(), fill) {
            // The Windows skin: a 3 x 16 px pill in the system accent, not a bar the height of the row.
            p.rect_filled(
                pill,
                pill.width() / 2.0,
                c(crate::theme::selection_accent(p.ctx(), t)),
            );
        } else {
            let bar = select_bar(fill);
            p.rect_filled(bar, bar.width() / 2.0, c(col));
        }
    }
}

/// The selection pill of the Windows skin inside the selected `fill`, or `None` in any other skin (and before the first `apply`).
pub fn windows_pill(ctx: &egui::Context, fill: egui::Rect) -> Option<egui::Rect> {
    let m = crate::theme::skin_metrics(ctx)?;
    (m.selection_style == bevy_ui_core::skin::SelectionStyle::AccentBar).then(|| {
        let (dx, dy, w, h) = bevy_ui_core::skin::accent_pill(fill.height());
        egui::Rect::from_min_size(
            egui::pos2(fill.min.x + dx, fill.min.y + dy),
            egui::vec2(w, h),
        )
    })
}

/// A selection move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    To(usize),
}

/// The row selected after `nav`, given `count` rows, the current selection and the rows a page holds. No wrap. With
/// no selection, Down and PageDown pick the first row and Up and PageUp pick the last. `None` only when there are no rows.
pub fn navigate(selected: Option<usize>, count: usize, nav: Nav, page: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let last = count - 1;
    let page = page.max(1);
    let cur = selected.map(|s| s.min(last));
    Some(match (nav, cur) {
        (Nav::Home, _) => 0,
        (Nav::End, _) => last,
        (Nav::To(i), _) => i.min(last),
        (Nav::Down | Nav::PageDown, None) => 0,
        (Nav::Up | Nav::PageUp, None) => last,
        (Nav::Down, Some(c)) => (c + 1).min(last),
        (Nav::Up, Some(c)) => c.saturating_sub(1),
        (Nav::PageDown, Some(c)) => (c + page).min(last),
        (Nav::PageUp, Some(c)) => c.saturating_sub(page),
    })
}

/// Type-ahead buffer: characters typed within `TIMEOUT` seconds of each other form one prefix.
#[derive(Clone, Debug, Default)]
pub struct TypeAhead {
    buf: String,
    last: f64,
}

impl TypeAhead {
    pub const TIMEOUT: f64 = 1.0;

    /// A prefix is being built at `now`.
    pub fn active(&self, now: f64) -> bool {
        !self.buf.is_empty() && now - self.last <= Self::TIMEOUT
    }

    pub fn prefix(&self) -> &str {
        &self.buf
    }

    /// Add a typed character at time `now` (seconds). Control characters and whitespace-only starts are ignored.
    pub fn push(&mut self, ch: char, now: f64) -> bool {
        if ch.is_control() || (ch.is_whitespace() && self.buf.is_empty()) {
            return false;
        }
        if now - self.last > Self::TIMEOUT {
            self.buf.clear();
        }
        self.last = now;
        self.buf.extend(ch.to_lowercase());
        true
    }

    /// The row to select for the current prefix. Typing the same letter again cycles through rows starting with it;
    /// a longer prefix keeps the current row if it still matches. Case-insensitive, wraps once.
    pub fn find(
        &self,
        count: usize,
        selected: Option<usize>,
        label: impl Fn(usize) -> String,
    ) -> Option<usize> {
        if count == 0 || self.buf.is_empty() {
            return None;
        }
        let mut chars = self.buf.chars();
        let first = chars.next()?;
        let repeated = self.buf.chars().count() > 1 && self.buf.chars().all(|c| c == first);
        let (prefix, from) = if repeated {
            (first.to_string(), selected.map_or(0, |s| s + 1))
        } else if self.buf.chars().count() == 1 {
            (self.buf.clone(), selected.map_or(0, |s| s + 1))
        } else {
            (self.buf.clone(), selected.unwrap_or(0))
        };
        (0..count)
            .map(|k| (from + k) % count)
            .find(|&i| label(i).to_lowercase().starts_with(&prefix))
    }
}

/// What a list remembers between frames.
#[derive(Clone, Debug, Default)]
pub struct ListState {
    pub selected: Option<usize>,
    /// The key of the selected row. With `reconcile` it keeps the selection on the same item when rows move.
    pub selected_key: Option<u64>,
    pub scroll: ScrollState,
    pub type_ahead: TypeAhead,
    /// Rows drawn in the last frame (a bench and test hook).
    pub rows_built: usize,
}

impl ListState {
    /// Select a row and remember its key.
    pub fn select(&mut self, index: usize, key: Option<u64>) {
        self.selected = Some(index);
        self.selected_key = key;
    }

    /// Call after the rows changed: follow the selected key to its new index, or clamp the index when the key is gone or
    /// no key is kept. Costs one key lookup unless the row moved.
    pub fn reconcile(&mut self, count: usize, key_of: impl Fn(usize) -> u64) {
        let Some(sel) = self.selected else { return };
        if count == 0 {
            self.selected = None;
            self.selected_key = None;
            return;
        }
        if let Some(k) = self.selected_key {
            if sel < count && key_of(sel) == k {
                return;
            }
            if let Some(i) = (0..count).find(|&i| key_of(i) == k) {
                self.selected = Some(i);
                return;
            }
        }
        self.selected = Some(sel.min(count - 1));
        if let Some(i) = self.selected {
            self.selected_key = self.selected_key.map(|_| key_of(i));
        }
    }
}

/// A short selectable list drawn in full (no scrolling): the same keys, type-ahead, copy and AccessKit nodes as the
/// virtual list, sized to its rows. Use `virtual_list` for more than a screenful.
#[allow(clippy::too_many_arguments)] // widget entry point: ui, id, tokens, items, state and callbacks are all required
pub fn list(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    tokens: &Tokens,
    state: &mut ListState,
    name: &str,
    count: usize,
    row_height: f32,
    info: impl Fn(usize) -> RowInfo,
    draw: impl FnMut(&mut egui::Ui, &RowCtx),
) -> ListOutput {
    let opts = VirtualOptions {
        name,
        row_height,
        count,
        height: Some(count as f32 * row_height),
        ..VirtualOptions::default()
    };
    virtual_list(ui, id_salt, tokens, state, &opts, info, draw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_clamps_at_the_boundaries() {
        assert_eq!(navigate(None, 0, Nav::Down, 5), None);
        assert_eq!(navigate(Some(0), 0, Nav::Home, 5), None);
        assert_eq!(navigate(None, 1, Nav::Down, 5), Some(0));
        assert_eq!(navigate(Some(0), 1, Nav::Down, 5), Some(0));
        assert_eq!(navigate(Some(0), 1, Nav::Up, 5), Some(0));
        assert_eq!(navigate(None, 10, Nav::Up, 5), Some(9));
        assert_eq!(navigate(Some(9), 10, Nav::Down, 5), Some(9));
        assert_eq!(navigate(Some(0), 10, Nav::Up, 5), Some(0));
        assert_eq!(navigate(Some(3), 10, Nav::PageDown, 5), Some(8));
        assert_eq!(navigate(Some(8), 10, Nav::PageDown, 5), Some(9));
        assert_eq!(navigate(Some(3), 10, Nav::PageUp, 5), Some(0));
        assert_eq!(navigate(Some(3), 10, Nav::Home, 5), Some(0));
        assert_eq!(navigate(Some(3), 10, Nav::End, 5), Some(9));
        assert_eq!(navigate(Some(3), 10, Nav::To(99), 5), Some(9));
        // A stale selection past the end (rows shrank) is clamped before it moves.
        assert_eq!(navigate(Some(50), 10, Nav::Up, 5), Some(8));
        assert_eq!(navigate(Some(2), 10, Nav::PageDown, 0), Some(3));
    }

    fn labels(i: usize) -> String {
        ["Alpha", "apple", "Beta", "Bravo", "Charlie"][i].to_string()
    }

    #[test]
    fn type_ahead_matches_prefixes_and_cycles() {
        let mut t = TypeAhead::default();
        t.push('b', 10.0);
        assert_eq!(t.find(5, None, labels), Some(2));
        // The same letter again moves to the next row with that letter.
        t.push('b', 10.2);
        assert_eq!(t.find(5, Some(2), labels), Some(3));
        // A longer prefix keeps a row that still matches.
        let mut t = TypeAhead::default();
        t.push('b', 1.0);
        t.push('r', 1.1);
        assert_eq!(t.find(5, Some(2), labels), Some(3));
        // Nothing matches.
        t.push('z', 1.2);
        assert_eq!(t.find(5, Some(3), labels), None);
        // The buffer resets after the timeout and wraps.
        t.push('a', 9.0);
        assert_eq!(t.prefix(), "a");
        assert_eq!(t.find(5, Some(1), labels), Some(0));
        assert_eq!(t.find(0, None, labels), None);
    }

    #[test]
    fn type_ahead_ignores_controls_and_leading_space() {
        let mut t = TypeAhead::default();
        assert!(!t.push('\n', 0.0));
        assert!(!t.push(' ', 0.0));
        assert_eq!(t.prefix(), "");
        assert!(t.push('a', 0.1));
        assert!(t.push(' ', 0.2));
        assert_eq!(t.prefix(), "a ");
    }

    #[test]
    fn selection_follows_its_key_and_clamps() {
        let mut s = ListState::default();
        s.select(2, Some(30));
        // Rows 0..5 keyed 10,20,30,40,50 then a row inserted at the top.
        let keys = [5u64, 10, 20, 30, 40, 50];
        s.reconcile(6, |i| keys[i]);
        assert_eq!(s.selected, Some(3));
        // The keyed row is deleted: the index clamps and the key is retaken.
        let keys = [5u64, 10];
        s.reconcile(2, |i| keys[i]);
        assert_eq!(s.selected, Some(1));
        assert_eq!(s.selected_key, Some(10));
        // No rows left.
        s.reconcile(0, |_| 0);
        assert_eq!(s.selected, None);
        // Without a key the index just clamps.
        let mut s = ListState::default();
        s.select(9, None);
        s.reconcile(4, |i| i as u64);
        assert_eq!(s.selected, Some(3));
        assert_eq!(s.selected_key, None);
    }
}
