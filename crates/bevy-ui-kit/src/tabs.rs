//! Tab strips (task K4): `TabList`, `Tab` and `TabPanel` nodes, a roving tab stop, close buttons with names, scrolling when the
//! tabs do not fit, dirty and busy markers, and drag reorder.
//!
//! Keyboard (the selected tab is the only tab stop, and selection follows focus):
//! Left and Right move to the previous or next tab and wrap, Home and End go to the first and last, Enter or Space picks the
//! focused tab, Delete closes it, and Alt+Left or Alt+Right moves it one place (the keyboard form of drag reorder).
//!
//! The model is pure and tested without egui: `nav_target`, `selection_after_close`, `reorder`, `drop_index`, `reveal`, `layout`.

use crate::pane::{
    ACTION_GLYPH, ACTION_W, BODY_PAD, GLASS_ACTION_RADIUS, GLASS_TAB_RADIUS, fit_text, pad_rect,
    rgb, rgba, set_node,
};
use bevy_egui::egui::{
    self, CornerRadius, EventFilter, FontId, Id, Key, Modifiers, Rect, Sense, Stroke, StrokeKind,
    Ui, UiBuilder, accesskit,
};
use bevy_ui_core::status::Activity;
use bevy_ui_core::tokens::Tokens;

/// The strip's height. Every tab and button in it is at least 24 px high.
pub const STRIP_H: f32 = 32.0;
pub const TAB_H: f32 = 28.0;
pub const TAB_MIN_W: f32 = 72.0;
pub const TAB_MAX_W: f32 = 200.0;
pub const TAB_GAP: f32 = 2.0;
const PAD: f32 = 10.0;
/// The close button's square hit target.
pub const CLOSE_W: f32 = 24.0;
/// A scroll chevron's square hit target: 32 px, the strip's height.
pub const CHEVRON_W: f32 = 32.0;
/// The room the marker slot (dirty dot or busy ring) takes before the title. Every tab reserves it, marked or not, so the labels of
/// all tabs start at the same offset from their left edge.
const MARKER_W: f32 = 14.0;
/// The leading mark's size in a tab, and the room it takes before the title (the mark and 6 px).
pub const MARK_SIZE: f32 = 14.0;
pub const MARK_SLOT: f32 = MARK_SIZE + 6.0;
/// The room a tab keeps for its menu chevron.
pub const MENU_W: f32 = 20.0;
/// The group label chip: its height, padding, widest size and the gap after it.
pub const GROUP_CHIP_H: f32 = 20.0;
const GROUP_CHIP_PAD: f32 = 6.0;
const GROUP_CHIP_MAX_W: f32 = 76.0;
const GROUP_CHIP_GAP: f32 = 4.0;

// ------------------------------------------------------------------------------------------------ the GNOME tab bar (G2 U8)
/// A GNOME tab (AdwTabBar, spec `g2-gnome.md` 9.1): 30 high, radius 8, at least 120 wide, 12 of padding.
pub const GNOME_TAB_H: f32 = 30.0;
pub const GNOME_TAB_RADIUS: f32 = 8.0;
pub const GNOME_TAB_MIN_W: f32 = 120.0;
pub const GNOME_TAB_PAD: f32 = 12.0;
/// The status dot before the title: 8 px, and the gap after it.
pub const GNOME_DOT: f32 = 8.0;
const GNOME_DOT_GAP: f32 = 6.0;
/// The close disc: 16 px in a `CLOSE_W` hit target, 6 from the tab's right edge.
pub const GNOME_CLOSE_DISC: f32 = 16.0;
const GNOME_CLOSE_INSET: f32 = 6.0;

/// A GNOME tab's width for a title that measures `text_w`: padding, dot, title, and the close slot when it closes, held to 120 and the max.
pub fn gnome_tab_width(text_w: f32, closable: bool) -> f32 {
    let tail = if closable {
        4.0 + CLOSE_W + GNOME_CLOSE_INSET
    } else {
        GNOME_TAB_PAD
    };
    (GNOME_TAB_PAD + GNOME_DOT + GNOME_DOT_GAP + text_w + tail).clamp(GNOME_TAB_MIN_W, TAB_MAX_W)
}

// ------------------------------------------------------------------------------------------------ the Fluent tab strip (G3 U8)
/// A Fluent tab (TabView, spec `g3-windows.md` 9.2): as high as the strip (32), the top corners rounded 8, 100 to 240 wide.
pub const FLUENT_TAB_RADIUS: f32 = 8.0;
pub const FLUENT_TAB_MIN_W: f32 = 100.0;
pub const FLUENT_TAB_MAX_W: f32 = 240.0;
pub const FLUENT_TAB_PAD: f32 = 12.0;
/// The status dot before the title: 8 px, and the gap after it.
pub const FLUENT_DOT: f32 = 8.0;
const FLUENT_DOT_GAP: f32 = 8.0;
/// The close glyph: 12 px, in a `CLOSE_W` hit target, 4 from the tab's right edge.
pub const FLUENT_CLOSE_GLYPH: f32 = 12.0;
const FLUENT_CLOSE_INSET: f32 = 4.0;
/// The separator between two tabs that are neither selected nor hovered: 1 x 16.
pub const FLUENT_SEP_H: f32 = 16.0;

/// A Fluent tab's width for a title that measures `text_w`: padding, dot, title, and the close slot when it closes, held to 100 and 240.
pub fn fluent_tab_width(text_w: f32, closable: bool) -> f32 {
    let tail = if closable {
        4.0 + CLOSE_W + FLUENT_CLOSE_INSET
    } else {
        FLUENT_TAB_PAD
    };
    (FLUENT_TAB_PAD + FLUENT_DOT + FLUENT_DOT_GAP + text_w + tail)
        .clamp(FLUENT_TAB_MIN_W, FLUENT_TAB_MAX_W)
}

// ------------------------------------------------------------------------------------------------ the KDE tab bar (G4 U8)
/// A KDE tab (Breeze tab bar, spec `g4-kde.md` 9.1): as high as the bar (30), the top corners rounded 4, at least 120 wide, 10 of padding,
/// the selected one marked by a 2 px accent underline on the bar's border.
pub const KDE_TAB_RADIUS: f32 = 4.0;
pub const KDE_TAB_MIN_W: f32 = 120.0;
pub const KDE_TAB_PAD: f32 = 10.0;
/// The status dot before the title: 8 px, and the gap after it.
pub const KDE_DOT: f32 = 8.0;
const KDE_DOT_GAP: f32 = 6.0;
/// The close glyph: 16 px in a `CLOSE_W` hit target, 4 from the tab's right edge.
pub const KDE_CLOSE_GLYPH: f32 = 16.0;
const KDE_CLOSE_INSET: f32 = 4.0;

/// A KDE tab's width for a title that measures `text_w`: padding, dot, title, and the close slot when it closes, held to 120 and the max.
pub fn kde_tab_width(text_w: f32, closable: bool) -> f32 {
    let tail = if closable {
        4.0 + CLOSE_W + KDE_CLOSE_INSET
    } else {
        KDE_TAB_PAD
    };
    (KDE_TAB_PAD + KDE_DOT + KDE_DOT_GAP + text_w + tail).clamp(KDE_TAB_MIN_W, TAB_MAX_W)
}

/// One tab. `id` is stable while the tab lives (it is not the position).
#[derive(Debug, Clone, PartialEq)]
pub struct TabItem {
    pub id: u64,
    pub title: String,
    /// Unsaved changes: a filled dot before the title.
    pub dirty: bool,
    /// Work in progress: a ring before the title.
    pub busy: bool,
    pub closable: bool,
    /// The process behind the tab has exited: the name says so (web "title . exited").
    pub exited: bool,
    /// The agent's state, drawn as the status dot before the title in the GNOME tab bar (G2 U8). None draws no dot.
    pub status: Option<Activity>,
    /// A leading icon the tab draws before the title, with the name a screen reader reads for it. The status dot of `status` then
    /// sits on the icon's corner instead of before the title.
    pub mark: Option<(crate::icons::Icon, String)>,
    /// The tab has a context menu (right click, the chevron on hover, Menu or Shift+F10 or Alt+Enter on a focused tab).
    pub menu: bool,
    /// Double click and F2 rename the tab (the host answers `TabsOutput::renamed`).
    pub renamable: bool,
}

impl TabItem {
    pub fn new(id: u64, title: &str) -> Self {
        Self {
            id,
            title: title.to_owned(),
            dirty: false,
            busy: false,
            closable: true,
            exited: false,
            status: None,
            mark: None,
            menu: false,
            renamable: false,
        }
    }
    /// Draw `icon` before the title; `name` is what a screen reader says for it.
    pub fn with_mark(mut self, icon: crate::icons::Icon, name: &str) -> Self {
        self.mark = Some((icon, name.to_owned()));
        self
    }
    /// The tab has a context menu.
    pub fn with_menu(mut self) -> Self {
        self.menu = true;
        self
    }
    /// The tab can be renamed in place.
    pub fn renamable(mut self) -> Self {
        self.renamable = true;
        self
    }
    /// Closable again (a tab that `pinned` made fixed).
    pub fn closable(mut self) -> Self {
        self.closable = true;
        self
    }
    /// The status dot of the GNOME tab bar.
    pub fn with_status(mut self, s: Activity) -> Self {
        self.status = Some(s);
        self
    }
    pub fn dirty(mut self) -> Self {
        self.dirty = true;
        self
    }
    pub fn busy(mut self) -> Self {
        self.busy = true;
        self
    }
    pub fn pinned(mut self) -> Self {
        self.closable = false;
        self
    }
    pub fn exited(mut self) -> Self {
        self.exited = true;
        self
    }

    /// The words that follow the title for a screen reader, or empty.
    pub fn status(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some((_, name)) = &self.mark {
            parts.push(name.clone());
        }
        if let Some(s) = self.status.filter(|_| self.mark.is_some()) {
            parts.push(
                match s {
                    Activity::Blocked => "needs you",
                    Activity::Working => "working",
                    Activity::Done => "done",
                    Activity::Idle => "idle",
                }
                .to_string(),
            );
        }
        if self.dirty {
            parts.push("unsaved changes".into());
        }
        if self.busy {
            parts.push("busy".into());
        }
        if self.exited {
            parts.push("exited".into());
        }
        parts.join(", ")
    }
}

/// A request to open a tab's context menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuRequest {
    pub tab: u64,
    /// The control the menu belongs to: the tab's rect, the chevron's, or a point at the pointer for a right click.
    pub anchor: Rect,
    /// Opened from the keyboard (the host puts the menu's focus on its first item, and returns it to the tab on close).
    pub by_key: bool,
}

/// The keys a tab reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabKey {
    Left,
    Right,
    Home,
    End,
}

/// The tab that gets focus for `key` from `current`, in a strip of `len`. Left and Right wrap (web LayoutSwitch).
pub fn nav_target(len: usize, current: usize, key: TabKey) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let cur = current.min(len - 1);
    Some(match key {
        TabKey::Left => (cur + len - 1) % len,
        TabKey::Right => (cur + 1) % len,
        TabKey::Home => 0,
        TabKey::End => len - 1,
    })
}

/// Which tab is selected after `closed` goes: the same one when another tab closed, otherwise the next tab, else the one
/// before, else none.
pub fn selection_after_close(ids: &[u64], closed: u64, selected: Option<u64>) -> Option<u64> {
    if selected != Some(closed) {
        return selected.filter(|s| ids.contains(s));
    }
    let i = ids.iter().position(|id| *id == closed)?;
    ids.get(i + 1)
        .or_else(|| i.checked_sub(1).and_then(|p| ids.get(p)))
        .copied()
}

/// Move the item at `from` so it ends at `to`. False when nothing moved (same place or out of range).
pub fn reorder<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from == to || from >= items.len() || to >= items.len() {
        return false;
    }
    let item = items.remove(from);
    items.insert(to, item);
    true
}

/// Where a dragged tab lands: the number of other tabs whose centre is left of the pointer. `slots` are the tabs' left and
/// right edges in content coordinates; `from` is the dragged tab, which does not count against itself.
pub fn drop_index(slots: &[(f32, f32)], from: usize, pointer_x: f32) -> usize {
    slots
        .iter()
        .enumerate()
        .filter(|(i, (l, r))| *i != from && (l + r) / 2.0 < pointer_x)
        .count()
}

/// The scroll offset that shows `left..right`, from the current `offset`, in a viewport `viewport_w` wide over `content_w`
/// of tabs. Moves as little as it can. Never scrolls past either end.
pub fn reveal(offset: f32, viewport_w: f32, content_w: f32, left: f32, right: f32) -> f32 {
    let max = (content_w - viewport_w).max(0.0);
    let mut o = offset;
    if left < o {
        o = left;
    } else if right > o + viewport_w {
        o = right - viewport_w;
    }
    o.clamp(0.0, max)
}

/// Left and right edge of each tab in content coordinates for the given widths, and the content width.
pub fn layout(widths: &[f32]) -> (Vec<(f32, f32)>, f32) {
    let mut x = 0.0;
    let slots: Vec<(f32, f32)> = widths
        .iter()
        .map(|w| {
            let s = (x, x + w);
            x += w + TAB_GAP;
            s
        })
        .collect();
    let content = slots.last().map_or(0.0, |s| s.1);
    (slots, content)
}

/// A tab's width for a title that measures `text_w`: the marker slot (always reserved), text, close button and padding, held to
/// the min and max.
pub fn tab_width(text_w: f32, closable: bool) -> f32 {
    let w = 2.0 * PAD + text_w + MARKER_W + if closable { CLOSE_W } else { 0.0 };
    w.clamp(TAB_MIN_W, TAB_MAX_W)
}

/// A glass tab's width: 12 px of padding on each side of the title, the marker slot only on a marked tab, the close button, held to the
/// min and max. The label is centred in what is left of the capsule, as a native tab's is.
pub fn glass_tab_width(text_w: f32, closable: bool, marked: bool) -> f32 {
    let w = 2.0 * GLASS_TAB_PAD
        + text_w
        + if marked { MARKER_W } else { 0.0 }
        + if closable { CLOSE_W } else { 0.0 };
    w.clamp(TAB_MIN_W, TAB_MAX_W)
}
const GLASS_TAB_PAD: f32 = 12.0;
/// The gap between the glass strip's ends and the first (or last) tab: the tab keeps the 2 px above and below it as well. The strip
/// itself has no fill (round 4: on macOS 26 the tab bar is not a second filled slab); only the selected tab is raised.
pub const GLASS_STRIP_LEAD: f32 = (STRIP_H - TAB_H) / 2.0;

/// The id of a tab's widget in a strip whose id is `strip`.
/// The strip's baseline hairline: 1 px, in `baseline_color`.
pub const BASELINE_W: f32 = 1.0;
/// The active tab's underline: 2 px of accent along the bottom of the strip.
pub const UNDERLINE_W: f32 = 2.0;

/// How far the baseline moves from `line` towards the panel: the rule is quieter than the 2 px accent underline in every theme.
pub const BASELINE_FADE: f32 = 0.4;

/// The baseline's colour: `line` moved towards the panel, in every theme (High Contrast too: the rule is decoration, the accent
/// underline and the text carry the state). A test holds its luminance gap against the accent.
pub fn baseline_color(t: &Tokens) -> bevy_ui_core::tokens::Rgb {
    crate::button::lerp(t.line, t.panel_top, BASELINE_FADE)
}

/// The underline under a tab whose box is `tab`, on the strip `strip`: along the strip's bottom edge, `UNDERLINE_W` thick.
pub fn underline_rect(tab: Rect, strip: Rect) -> Rect {
    Rect::from_min_max(
        egui::pos2(tab.min.x, strip.max.y - UNDERLINE_W),
        egui::pos2(tab.max.x, strip.max.y),
    )
}

/// Where the two scroll buttons sit: side by side, ending at `right` (the strip's room before the add button), centred on `cy`.
/// Empty when the tabs fit.
pub fn scroll_button_rects(right: f32, cy: f32, overflowing: bool) -> Vec<Rect> {
    if !overflowing {
        return Vec::new();
    }
    (0..2)
        .map(|i| {
            Rect::from_center_size(
                egui::pos2(right - 2.0 * CHEVRON_W + CHEVRON_W * (i as f32 + 0.5), cy),
                egui::vec2(CHEVRON_W, CHEVRON_W),
            )
        })
        .collect()
}

pub fn tab_id(strip: Id, tab: u64) -> Id {
    strip.with(("tab", tab))
}

/// The id of a tab's close button.
pub fn close_id(strip: Id, tab: u64) -> Id {
    tab_id(strip, tab).with("close")
}

/// What the strip should show.
pub struct TabStrip<'a> {
    pub id_salt: Id,
    /// The name of the tab list ("Tabs for agent-1").
    pub name: &'a str,
    pub items: &'a [TabItem],
    pub selected: Option<u64>,
    /// The name of the add button, or None for a strip without one.
    pub add_label: Option<&'a str>,
    /// A pane's tab bar (G2 U8): in the GNOME flat pair the strip is the 38 high bar's tabs (the bar's fill and border are the pane's).
    pub bar: bool,
    /// The tab being renamed in place: it shows a text field holding `rename_from` until Enter (`TabsOutput::renamed`) or Escape.
    pub renaming: Option<u64>,
    pub rename_from: String,
    /// The group label chip drawn before the first tab: its name and colour.
    pub group: Option<(String, [u8; 3])>,
}

/// What happened in the strip this frame. The caller applies it to its own list.
#[derive(Debug, Clone, PartialEq)]
pub struct TabsOutput {
    /// A tab was picked (click, Enter, Space or an arrow key).
    pub selected: Option<u64>,
    /// A tab's close button, or Delete on a focused tab.
    pub closed: Option<u64>,
    /// The add button.
    pub add: bool,
    /// A drag or Alt+arrow asked to move the tab at `.0` so it ends at `.1`. Apply with `reorder`.
    pub moved: Option<(usize, usize)>,
    /// The strip's own id (`tab_id` and `close_id` take it).
    pub strip_id: Option<Id>,
    /// The tab list's rect.
    pub rect: Rect,
    /// The tabs do not all fit and the strip scrolls.
    pub overflowing: bool,
    /// The scroll offset now.
    pub scroll: f32,
    /// A tab's context menu was asked for.
    pub menu: Option<MenuRequest>,
    /// A rename was committed (Enter, or the field lost focus): the tab and its new text.
    pub renamed: Option<(u64, String)>,
    /// A rename was cancelled (Escape).
    pub rename_cancelled: bool,
    /// A double click or F2 asks to rename this tab (the host sets `TabStrip::renaming`).
    pub begin_rename: Option<u64>,
    /// The group chip's rect, when it was drawn.
    pub group_chip: Option<Rect>,
}

#[derive(Clone, Copy, Default)]
struct StripMemory {
    scroll: f32,
    last_selected: Option<u64>,
    dragging: Option<usize>,
}

impl<'a> TabStrip<'a> {
    pub fn new(
        id_salt: impl std::hash::Hash,
        name: &'a str,
        items: &'a [TabItem],
        selected: Option<u64>,
    ) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            name,
            items,
            selected,
            add_label: None,
            bar: false,
            renaming: None,
            rename_from: String::new(),
            group: None,
        }
    }

    /// Show a text field on tab `id` that starts with `from`.
    pub fn renaming(mut self, id: Option<u64>, from: &str) -> Self {
        self.renaming = id;
        self.rename_from = from.to_owned();
        self
    }

    /// Draw a group label chip before the first tab.
    pub fn group(mut self, group: Option<(&str, [u8; 3])>) -> Self {
        self.group = group.map(|(n, c)| (n.to_owned(), c));
        self
    }

    /// Draw the strip as the GNOME tab bar when the tokens are `gnome_flat` (see `TabStrip::bar`).
    pub fn bar(mut self, on: bool) -> Self {
        self.bar = on;
        self
    }

    pub fn add_button(mut self, label: &'a str) -> Self {
        self.add_label = Some(label);
        self
    }

    /// Draw the strip across the width left in `ui`.
    pub fn show(self, ui: &mut Ui, tokens: &Tokens) -> TabsOutput {
        let width = ui.available_width();
        let gnome = self.bar && tokens.gnome_flat;
        // The Windows pair's TabView (G3 U8): the strip is the tab's height, the top corners are rounded and nothing is underlined.
        let fluent = self.bar && tokens.windows_fluent;
        // The KDE pair's Breeze tab bar (G4 U8): the strip is the tab's height, the top corners are rounded 4 and the selection is underlined.
        let kde = self.bar && tokens.kde_flat;
        let scale = crate::theme::text_scale(ui.ctx());
        let (strip_h, tab_h) = if kde {
            (crate::pane::kde_bar_h(scale), crate::pane::kde_bar_h(scale))
        } else if fluent {
            (
                crate::pane::fluent_bar_h(scale),
                crate::pane::fluent_bar_h(scale),
            )
        } else if gnome {
            (
                crate::pane::gnome_bar_h(scale),
                GNOME_TAB_H * scale.max(1.0),
            )
        } else {
            (STRIP_H, TAB_H)
        };
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, strip_h), Sense::hover());
        let mut strip = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(self.id_salt));
        strip.set_clip_rect(rect.intersect(ui.clip_rect()));
        let strip_id = strip.id();
        set_node(
            ui.ctx(),
            strip.unique_id(),
            rect,
            false,
            accesskit::Role::TabList,
            self.name,
            |n| {
                n.set_orientation(accesskit::Orientation::Horizontal);
            },
        );

        let mut out = TabsOutput {
            selected: None,
            closed: None,
            add: false,
            moved: None,
            strip_id: Some(strip_id),
            rect,
            overflowing: false,
            scroll: 0.0,
            menu: None,
            renamed: None,
            rename_cancelled: false,
            begin_rename: None,
            group_chip: None,
        };
        let mut mem: StripMemory = ui.data(|d| d.get_temp(strip_id)).unwrap_or_default();
        let ids: Vec<u64> = self.items.iter().map(|i| i.id).collect();
        let n = ids.len();
        let mut selected = self.selected.filter(|s| ids.contains(s));
        let mut reveal_selected = mem.last_selected != selected;

        // Keyboard first, so this frame already draws the new selection and focus.
        let ctx = ui.ctx().clone();
        let mut key_menu: Option<u64> = None;
        if let Some(cur) = ids
            .iter()
            .position(|id| ctx.memory(|m| m.has_focus(tab_id(strip_id, *id))))
        {
            ctx.memory_mut(|m| {
                m.set_focus_lock_filter(
                    tab_id(strip_id, ids[cur]),
                    EventFilter {
                        horizontal_arrows: true,
                        ..Default::default()
                    },
                )
            });
            // The Alt chords first: a plain key press would otherwise also match an Alt press.
            let key_hit =
                |ui: &Ui, mods: Modifiers, key: Key| ui.input_mut(|i| i.consume_key(mods, key));
            if key_hit(ui, Modifiers::ALT, Key::ArrowLeft) {
                if cur > 0 {
                    out.moved = Some((cur, cur - 1));
                }
            } else if key_hit(ui, Modifiers::ALT, Key::ArrowRight) {
                if cur + 1 < n {
                    out.moved = Some((cur, cur + 1));
                }
            } else if let Some(t) = [
                (Key::ArrowLeft, TabKey::Left),
                (Key::ArrowRight, TabKey::Right),
                (Key::Home, TabKey::Home),
                (Key::End, TabKey::End),
            ]
            .into_iter()
            .find_map(|(k, t)| key_hit(ui, Modifiers::NONE, k).then_some(t))
            .and_then(|t| nav_target(n, cur, t))
            {
                selected = Some(ids[t]);
                out.selected = selected;
                ctx.memory_mut(|m| m.request_focus(tab_id(strip_id, ids[t])));
                reveal_selected = true;
            } else if self.items[cur].closable
                && self.renaming.is_none()
                && key_hit(ui, Modifiers::NONE, Key::Delete)
            {
                out.closed = Some(ids[cur]);
            } else if self.renaming.is_none()
                && self.items[cur].menu
                && (key_hit(ui, Modifiers::SHIFT, Key::F10)
                    || key_hit(ui, Modifiers::ALT, Key::Enter))
            {
                // Shift+F10 and Alt+Enter open the focused tab's menu; the host places it under the tab (`anchor` is the tab,
                // known below), so the request is made once the tab's rect is.
                key_menu = Some(ids[cur]);
            } else if self.renaming.is_none()
                && self.items[cur].renamable
                && key_hit(ui, Modifiers::NONE, Key::F2)
            {
                out.begin_rename = Some(ids[cur]);
            }
        }

        // Measure.
        let font = FontId::proportional(crate::theme::sizes(ui.ctx()).body);
        // The macOS glass pair: native style tabs (a raised selected tab, no underline, no baseline) and a 28 px ghost "+".
        let glass = tokens.macos_glass;
        let add_side = if kde {
            crate::pane::kde_btn(scale)
        } else if fluent {
            crate::pane::fluent_btn(scale)
        } else if gnome {
            crate::pane::gnome_btn(scale)
        } else if glass {
            ACTION_W
        } else {
            CLOSE_W
        };
        let add_w = if self.add_label.is_some() {
            add_side + 6.0
        } else {
            0.0
        };
        // The tabs' room, before the scroll buttons: the strip less the add button, which always stays.
        // The tabs sit `GLASS_STRIP_LEAD` inside the strip's ends.
        let lead = if glass { GLASS_STRIP_LEAD } else { 0.0 };
        let strip_right = (rect.max.x - add_w).max(rect.min.x);
        let mut room = Rect::from_min_max(
            egui::pos2((rect.min.x + lead).min(strip_right), rect.min.y),
            egui::pos2((strip_right - lead).max(rect.min.x + lead), rect.max.y),
        );
        // The group label chip stands before the first tab; the tabs take what is left.
        let chip_galley = self.group.as_ref().map(|(name, _)| {
            fit_text(
                &strip,
                name,
                FontId::proportional(crate::theme::sizes(ui.ctx()).body - 1.0),
                rgb(tokens.text),
                GROUP_CHIP_MAX_W - 2.0 * GROUP_CHIP_PAD,
            )
        });
        let chip_rect = chip_galley.as_ref().map(|g| {
            let w = g.size().x + 2.0 * GROUP_CHIP_PAD;
            let r = Rect::from_min_size(
                egui::pos2(room.min.x, rect.center().y - GROUP_CHIP_H / 2.0),
                egui::vec2(w, GROUP_CHIP_H),
            );
            room.min.x = (room.min.x + w + GROUP_CHIP_GAP).min(room.max.x);
            r
        });
        out.group_chip = chip_rect;
        // A tab with a leading mark swaps its leading dot or marker slot for the mark's (`MARK_SLOT`); a tab with a menu keeps
        // `MENU_W` for its chevron whether or not the pointer is over it, so the strip does not move under the pointer.
        let lead_slot = |it: &TabItem, marked: bool| -> f32 {
            if kde {
                KDE_DOT + KDE_DOT_GAP
            } else if fluent {
                FLUENT_DOT + FLUENT_DOT_GAP
            } else if gnome {
                GNOME_DOT + GNOME_DOT_GAP
            } else if !glass || marked {
                MARKER_W
            } else {
                let _ = it;
                0.0
            }
        };
        let extra_of = |it: &TabItem| -> f32 {
            let mark = if it.mark.is_some() {
                MARK_SLOT - lead_slot(it, it.dirty || it.busy)
            } else {
                0.0
            };
            mark + if it.menu { MENU_W } else { 0.0 }
        };
        let mut galleys: Vec<_> = self
            .items
            .iter()
            .map(|it| {
                let room = if kde {
                    TAB_MAX_W
                        - (KDE_TAB_PAD + KDE_DOT + KDE_DOT_GAP)
                        - if it.closable {
                            4.0 + CLOSE_W + KDE_CLOSE_INSET
                        } else {
                            KDE_TAB_PAD
                        }
                } else if fluent {
                    FLUENT_TAB_MAX_W
                        - (FLUENT_TAB_PAD + FLUENT_DOT + FLUENT_DOT_GAP)
                        - if it.closable {
                            4.0 + CLOSE_W + FLUENT_CLOSE_INSET
                        } else {
                            FLUENT_TAB_PAD
                        }
                } else if gnome {
                    TAB_MAX_W
                        - (GNOME_TAB_PAD + GNOME_DOT + GNOME_DOT_GAP)
                        - if it.closable {
                            4.0 + CLOSE_W + GNOME_CLOSE_INSET
                        } else {
                            GNOME_TAB_PAD
                        }
                } else {
                    TAB_MAX_W - 2.0 * PAD - MARKER_W - if it.closable { CLOSE_W } else { 0.0 }
                };
                let label = if it.exited {
                    format!("{} \u{b7} exited", it.title)
                } else {
                    it.title.clone()
                };
                fit_text(&strip, &label, font.clone(), rgb(tokens.text), room)
            })
            .collect();
        let mut widths: Vec<f32> = self
            .items
            .iter()
            .zip(&galleys)
            .map(|(it, g)| {
                let w = if kde {
                    kde_tab_width(g.size().x, it.closable)
                } else if fluent {
                    fluent_tab_width(g.size().x, it.closable)
                } else if gnome {
                    gnome_tab_width(g.size().x, it.closable)
                } else if glass {
                    glass_tab_width(g.size().x, it.closable, it.dirty || it.busy)
                } else {
                    tab_width(g.size().x, it.closable)
                };
                // The mark and the chevron are added after the clamp: a tab with them is as much wider as they take.
                w + extra_of(it)
            })
            .collect();
        // A strip of one tab in a pane too narrow for it: the tab takes the room there is, its title elided to fit, so the one tab
        // is never scrolled half out of its strip.
        if n == 1 && widths[0] > room.width().max(TAB_MIN_W) {
            let cap = room.width().max(TAB_MIN_W);
            let over = widths[0] - cap;
            let it = &self.items[0];
            let label = if it.exited {
                format!("{} \u{b7} exited", it.title)
            } else {
                it.title.clone()
            };
            galleys[0] = fit_text(
                &strip,
                &label,
                font.clone(),
                rgb(tokens.text),
                (galleys[0].size().x - over).max(24.0),
            );
            widths[0] = cap;
        }
        let (slots, content_w) = layout(&widths);
        // Tabs that do not fit scroll, with two chevron buttons beside the add button, which stays in view.
        out.overflowing = content_w > room.width() + 0.01;
        let chev_w = if out.overflowing {
            2.0 * CHEVRON_W
        } else {
            0.0
        };
        let viewport = Rect::from_min_max(
            room.min,
            egui::pos2((room.max.x - chev_w).max(room.min.x), rect.max.y),
        );
        let max_scroll = (content_w - viewport.width()).max(0.0);
        let chevrons = scroll_button_rects(room.max.x, rect.center().y, out.overflowing);

        // Scroll: the wheel over the strip, then keep the selected tab in view.
        let mut scroll = mem.scroll.clamp(0.0, max_scroll);
        // The chevrons first, so this frame already draws the scrolled strip.
        let step = (viewport.width() * 0.6).max(TAB_MIN_W);
        let mut chevron_resp = Vec::new();
        for (i, crect) in chevrons.iter().enumerate() {
            let can = if i == 0 {
                scroll > 0.5
            } else {
                scroll < max_scroll - 0.5
            };
            let c = strip.interact(
                *crect,
                strip_id.with(("scroll", i)),
                if can { Sense::click() } else { Sense::hover() },
            );
            if c.clicked() {
                scroll = (scroll + if i == 0 { -step } else { step }).clamp(0.0, max_scroll);
                ctx.request_repaint();
            }
            chevron_resp.push((c, can));
        }
        if out.overflowing && crate::scroll::pointer_over(ui, viewport) {
            let d = ui.input(|i| i.smooth_scroll_delta);
            let delta = if d.x.abs() > d.y.abs() { d.x } else { d.y };
            if delta != 0.0 {
                scroll = (scroll - delta).clamp(0.0, max_scroll);
                ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
            }
        }
        if reveal_selected
            && let Some(i) = selected.and_then(|s| ids.iter().position(|id| *id == s))
        {
            scroll = reveal(scroll, viewport.width(), content_w, slots[i].0, slots[i].1);
        }
        out.scroll = scroll;

        if let (Some(r), Some(g), Some((_, col))) =
            (chip_rect, chip_galley.as_ref(), self.group.as_ref())
        {
            let fill = rgba(*col, 255);
            let ink = if bevy_ui_core::tokens::luminance(*col) > 0.45 {
                egui::Color32::BLACK
            } else {
                egui::Color32::WHITE
            };
            ui.painter()
                .rect_filled(r, CornerRadius::same((GROUP_CHIP_H / 2.0) as u8), fill);
            ui.painter().galley(
                egui::pos2(r.min.x + GROUP_CHIP_PAD, r.center().y - g.size().y / 2.0),
                g.clone(),
                ink,
            );
            crate::button::record_control(ui.ctx(), "group-chip", r);
        }
        // The glass strip paints nothing behind the tabs: the raised selected capsule and the ghost "+" are all that mark it.
        // Draw the tabs. The tab stop is the selected tab, or the first when nothing is selected.
        let stop = selected.or(ids.first().copied());
        let painter = ui
            .painter()
            .with_clip_rect(viewport.intersect(ui.clip_rect()));
        let pointer_x = ui
            .input(|i| i.pointer.hover_pos())
            .map(|p| p.x - viewport.min.x + scroll);
        let mut drag_to: Option<(usize, usize)> = None;
        for (i, item) in self.items.iter().enumerate() {
            let (l, r) = slots[i];
            let trect = Rect::from_min_max(
                egui::pos2(
                    viewport.min.x + l - scroll,
                    rect.min.y + (strip_h - tab_h) / 2.0,
                ),
                egui::pos2(
                    viewport.min.x + r - scroll,
                    rect.min.y + (strip_h + tab_h) / 2.0,
                ),
            );
            let visible = trect.intersect(viewport);
            let is_sel = selected == Some(item.id);
            let tid = tab_id(strip_id, item.id);
            let sense = if stop == Some(item.id) {
                Sense::click_and_drag()
            } else {
                Sense::CLICK | Sense::DRAG
            };
            let hit = if visible.is_positive() {
                visible
            } else {
                Rect::from_min_size(trect.min, egui::Vec2::ZERO)
            };
            let resp = strip.interact(hit, tid, sense);

            if resp.drag_started() {
                mem.dragging = Some(i);
            }
            if mem.dragging == Some(i)
                && resp.dragged()
                && let Some(px) = pointer_x
            {
                drag_to = Some((i, drop_index(&slots, i, px)));
            }
            if resp.drag_stopped() && mem.dragging == Some(i) {
                mem.dragging = None;
                if let Some(px) = pointer_x {
                    let to = drop_index(&slots, i, px).min(n - 1);
                    if to != i {
                        out.moved = Some((i, to));
                    }
                }
            }
            if resp.clicked() && out.selected.is_none() {
                out.selected = Some(item.id);
                selected = Some(item.id);
                ctx.memory_mut(|m| m.request_focus(tid));
            }
            if self.renaming != Some(item.id) {
                if item.menu && resp.secondary_clicked() {
                    // A right click opens the menu at the pointer; the tab is picked too, as a press on it is.
                    let at = resp.interact_pointer_pos().unwrap_or(trect.center());
                    out.menu = Some(MenuRequest {
                        tab: item.id,
                        anchor: Rect::from_min_size(at, egui::Vec2::ZERO),
                        by_key: false,
                    });
                    if out.selected.is_none() && selected != Some(item.id) {
                        out.selected = Some(item.id);
                        selected = Some(item.id);
                    }
                }
                if item.closable && resp.middle_clicked() {
                    out.closed = Some(item.id);
                }
                if item.renamable && resp.double_clicked() {
                    out.begin_rename = Some(item.id);
                }
                if key_menu == Some(item.id) {
                    out.menu = Some(MenuRequest {
                        tab: item.id,
                        anchor: trect.intersect(viewport),
                        by_key: true,
                    });
                }
            }

            let radius = if kde {
                CornerRadius {
                    nw: KDE_TAB_RADIUS as u8,
                    ne: KDE_TAB_RADIUS as u8,
                    sw: 0,
                    se: 0,
                }
            } else if fluent {
                CornerRadius {
                    nw: FLUENT_TAB_RADIUS as u8,
                    ne: FLUENT_TAB_RADIUS as u8,
                    sw: 0,
                    se: 0,
                }
            } else {
                CornerRadius::same(if gnome {
                    GNOME_TAB_RADIUS as u8
                } else if glass {
                    GLASS_TAB_RADIUS as u8
                } else {
                    crate::list::row_radius(tokens, trect.height())
                        .round()
                        .clamp(0.0, 255.0) as u8
                })
            };
            // The active tab has one mark: the underline on the strip's baseline (drawn after it, below), no fill and no tick. A
            // hovered tab that is not active gets the hover fill. In the glass pair the active tab is a raised capsule instead.
            if kde {
                crate::button::record_control_r(
                    ui.ctx(),
                    if is_sel { "tab-selected" } else { "tab" },
                    trect,
                    KDE_TAB_RADIUS,
                );
                // Flat: a tab has no fill at rest, the selected one included (its mark is the underline below); the pointer lays the
                // accent at 0.10 over the bar (1.7) on any tab, the fill stopping a pixel short of the bar's border.
                if resp.hovered() {
                    let body =
                        Rect::from_min_max(trect.min, egui::pos2(trect.max.x, trect.max.y - 1.0));
                    painter.rect_filled(body, radius, rgb(crate::pane::kde_bar_hover(tokens)));
                }
            } else if fluent {
                crate::button::record_control_r(
                    ui.ctx(),
                    if is_sel { "tab-selected" } else { "tab" },
                    trect,
                    FLUENT_TAB_RADIUS,
                );
                // Flat: the selected tab and a hovered one are the fill 1.4, nothing else (no underline). A separator 1 x 16 stands
                // between two tabs that are neither selected nor hovered.
                if is_sel || resp.hovered() {
                    painter.rect_filled(trect, radius, rgb(crate::pane::fluent_tab_fill(tokens)));
                } else if i + 1 < n && selected != Some(self.items[i + 1].id) {
                    let next_hot = ui.input(|inp| inp.pointer.hover_pos()).is_some_and(|p| {
                        let nx = viewport.min.x + slots[i + 1].0 - scroll;
                        let ny = rect.min.y;
                        Rect::from_min_max(
                            egui::pos2(nx, ny),
                            egui::pos2(viewport.min.x + slots[i + 1].1 - scroll, rect.max.y),
                        )
                        .contains(p)
                    });
                    if !next_hot {
                        let gx = trect.max.x + TAB_GAP / 2.0;
                        painter.vline(
                            gx,
                            egui::Rangef::new(
                                rect.center().y - FLUENT_SEP_H / 2.0,
                                rect.center().y + FLUENT_SEP_H / 2.0,
                            ),
                            Stroke::new(
                                1.0,
                                rgb(crate::button::lerp(
                                    tokens.app_bg,
                                    tokens.text_tertiary,
                                    0.6,
                                )),
                            ),
                        );
                    }
                }
            } else if gnome {
                crate::button::record_control_r(
                    ui.ctx(),
                    if is_sel { "tab-selected" } else { "tab" },
                    trect,
                    GNOME_TAB_RADIUS,
                );
                // Flat: the selected tab is fg over the bar (0.10 dark, 0.08 light), a hovered one the hover step, nothing else.
                if is_sel {
                    painter.rect_filled(
                        trect,
                        radius,
                        rgb(crate::pane::gnome_selected_fill(tokens)),
                    );
                } else if resp.hovered() {
                    painter.rect_filled(trect, radius, rgb(crate::pane::gnome_bar_hover(tokens)));
                }
            } else if glass && is_sel {
                raised_tab(
                    &painter,
                    ui.ctx(),
                    tokens,
                    trect.intersect(viewport),
                    radius,
                );
            } else if tokens.windows_fluent && is_sel {
                // The Windows pair outside the pane's tab strip (a board, a list of tabs): the selection is a tint, never an underline.
                painter.rect_filled(trect, radius, rgb(crate::pane::fluent_tab_fill(tokens)));
            } else if tokens.gnome_flat && is_sel {
                // The GNOME flat pair outside the pane's tab bar (a board, a list of tabs): the selection is a tint, never an underline.
                painter.rect_filled(trect, radius, rgb(crate::pane::gnome_selected_fill(tokens)));
            } else if !is_sel && resp.hovered() {
                painter.rect_filled(trect, radius, rgb(tokens.hover));
            }
            let fg = if is_sel {
                rgb(tokens.text)
            } else {
                rgb(tokens.text_dim)
            };
            let marked = item.dirty || item.busy;
            let mut x = if kde {
                trect.min.x + KDE_TAB_PAD
            } else if fluent {
                trect.min.x + FLUENT_TAB_PAD
            } else if gnome {
                trect.min.x + GNOME_TAB_PAD
            } else if glass {
                // Centred in the capsule less the close button, the marker (when there is one) and the title as one group.
                let lead = if item.mark.is_some() {
                    MARK_SLOT
                } else if marked {
                    MARKER_W
                } else {
                    0.0
                };
                let group = galleys[i].size().x + lead;
                let room = trect.width()
                    - if item.closable { CLOSE_W } else { 0.0 }
                    - if item.menu { MENU_W } else { 0.0 };
                trect.min.x + ((room - group) / 2.0).max(GLASS_TAB_PAD.min(room / 2.0))
            } else {
                trect.min.x + PAD
            };
            let cy = trect.center().y;
            let mark_ink = |item: &TabItem| match (item.exited, item.status) {
                (true, _) | (_, Some(Activity::Idle) | None) => None,
                (_, Some(Activity::Blocked)) => Some(tokens.blocked),
                (_, Some(Activity::Done)) => Some(tokens.done),
                (_, Some(Activity::Working)) => Some(tokens.working),
            };
            if let Some((icon, _)) = &item.mark {
                // The leading icon with the item's state as a dot on its corner, then the title.
                let glyph = Rect::from_min_size(
                    egui::pos2(x, cy - MARK_SIZE / 2.0),
                    egui::vec2(MARK_SIZE, MARK_SIZE),
                );
                let ink = if item.exited || !is_sel {
                    rgb(tokens.text_dim)
                } else {
                    rgb(tokens.text)
                };
                crate::icons::paint(&painter, *icon, glyph.center(), crate::icons::EM_SMALL, ink);
                if let Some(c) = mark_ink(item) {
                    let ground = if is_sel {
                        rgb(tokens.panel_top)
                    } else {
                        rgb(tokens.app_bg)
                    };
                    crate::badge::status_dot(&painter, glyph, rgb(c), ground);
                }
                crate::button::record_control(ui.ctx(), "tab-mark", glyph);
                x += MARK_SLOT;
            } else if gnome || fluent || kde {
                // The status dot (the agent's state, exited reads idle) and the title after it.
                let ink = match (item.exited, item.status) {
                    (true, _) | (_, Some(Activity::Idle)) => Some(tokens.idle),
                    (_, Some(Activity::Blocked)) => Some(tokens.blocked),
                    (_, Some(Activity::Done)) => Some(tokens.done),
                    (_, Some(Activity::Working)) => Some(tokens.working),
                    (_, None) => None,
                };
                if let Some(c) = ink {
                    painter.circle_filled(
                        egui::pos2(x + GNOME_DOT / 2.0, cy),
                        GNOME_DOT / 2.0,
                        rgb(c),
                    );
                }
                x += if kde {
                    KDE_DOT + KDE_DOT_GAP
                } else if fluent {
                    FLUENT_DOT + FLUENT_DOT_GAP
                } else {
                    GNOME_DOT + GNOME_DOT_GAP
                };
            } else if item.dirty {
                painter.circle_filled(egui::pos2(x + 4.0, cy), 3.0, rgb(tokens.working));
            } else if item.busy {
                painter.circle_stroke(
                    egui::pos2(x + 4.0, cy),
                    3.5,
                    Stroke::new(1.5, rgb(tokens.working)),
                );
            }
            // The slot is reserved whether or not there is a marker, so every label starts at the same offset (a glass tab reserves
            // it only when it has a marker).
            if item.mark.is_none() && !gnome && !fluent && !kde && (!glass || marked) {
                x += MARKER_W;
            }
            if self.renaming == Some(item.id) {
                let edit = Rect::from_min_max(
                    egui::pos2(x - 2.0, trect.min.y + 3.0),
                    egui::pos2(
                        (trect.max.x
                            - if item.closable { CLOSE_W } else { 4.0 }
                            - if item.menu { MENU_W } else { 0.0 })
                        .max(x + 40.0),
                        trect.max.y - 3.0,
                    ),
                );
                rename_field(
                    &mut strip,
                    strip_id,
                    item,
                    &self.rename_from,
                    edit,
                    tokens,
                    &font,
                    &mut out,
                );
            } else {
                painter.galley(
                    egui::pos2(x, cy - galleys[i].size().y / 2.0),
                    galleys[i].clone(),
                    fg,
                );
            }
            if resp.has_focus() {
                painter.rect_stroke(
                    trect.shrink(1.0),
                    radius,
                    Stroke::new(2.0, rgb(tokens.accent)),
                    StrokeKind::Inside,
                );
            }

            // The close button sits on top of its tab; it is a button inside the tab, not a tab.
            if item.closable {
                let crect = Rect::from_center_size(
                    egui::pos2(
                        trect.max.x
                            - if kde {
                                KDE_CLOSE_INSET
                            } else if fluent {
                                FLUENT_CLOSE_INSET
                            } else if gnome {
                                GNOME_CLOSE_INSET
                            } else {
                                PAD / 2.0
                            }
                            - CLOSE_W / 2.0,
                        cy,
                    ),
                    egui::vec2(CLOSE_W, CLOSE_W),
                );
                let cvis = crect.intersect(viewport);
                let mut cui = strip.new_child(
                    UiBuilder::new()
                        .max_rect(crect)
                        .id_salt(("close-host", item.id))
                        .accessibility_parent(tid),
                );
                cui.set_clip_rect(viewport.intersect(strip.clip_rect()));
                let chit = if cvis.is_positive() {
                    cvis
                } else {
                    Rect::from_min_size(crect.min, egui::Vec2::ZERO)
                };
                let c = cui.interact(chit, close_id(strip_id, item.id), Sense::click());
                let cname = format!("Close {}", item.title);
                set_node(
                    &ctx,
                    c.id,
                    crect,
                    true,
                    accesskit::Role::Button,
                    &cname,
                    |_| {},
                );
                if kde {
                    // A 16 px glyph in the 24 px hit target, on the selected tab and on a hovered one; a hovered glyph has a radius 3 plate
                    // (the text at 0.12 over the bar).
                    if is_sel || resp.hovered() || c.hovered() || c.has_focus() {
                        let plate = Rect::from_center_size(
                            crect.center(),
                            egui::vec2(KDE_CLOSE_GLYPH, KDE_CLOSE_GLYPH),
                        );
                        if c.hovered() {
                            painter.rect_filled(
                                plate,
                                CornerRadius::same(3),
                                rgb(crate::button::lerp(
                                    crate::pane::kde_bar_fill(tokens),
                                    tokens.text,
                                    0.12,
                                )),
                            );
                        }
                        crate::button::record_control_r(ui.ctx(), "tab-close", plate, 3.0);
                        let h = 4.0;
                        // One icon, one weight: the icon font's close mark, 2h of ink.
                        crate::icons::paint_fixed(
                            &painter,
                            crate::icons::Icon::Close,
                            plate.center(),
                            crate::icons::em_for_ink(crate::icons::Icon::Close, 2.0 * h),
                            rgb(tokens.text),
                        );
                    }
                } else if fluent {
                    // A 12 px cross in the 24 px hit target, on the selected tab and on a hovered one; a hovered cross has a 4 px plate.
                    if is_sel || resp.hovered() || c.hovered() || c.has_focus() {
                        if c.hovered() {
                            painter.rect_filled(
                                crect.shrink(2.0),
                                CornerRadius::same(
                                    crate::theme::control_radius(ui.ctx()).round() as u8
                                ),
                                rgb(crate::button::lerp(
                                    crate::pane::fluent_tab_fill(tokens),
                                    tokens.text,
                                    0.08,
                                )),
                            );
                        }
                        let h = FLUENT_CLOSE_GLYPH / 2.0 - 1.0;
                        // One icon, one weight: the icon font's close mark, 2h of ink.
                        crate::icons::paint_fixed(
                            &painter,
                            crate::icons::Icon::Close,
                            crect.center(),
                            crate::icons::em_for_ink(crate::icons::Icon::Close, 2.0 * h),
                            rgb(tokens.text),
                        );
                    }
                } else if gnome {
                    // A 16 px disc in the 24 px hit target, on the selected tab and on a hovered one (fg over the tab's own fill).
                    if is_sel || resp.hovered() || c.hovered() || c.has_focus() {
                        let under = if is_sel {
                            crate::pane::gnome_selected_fill(tokens)
                        } else {
                            crate::pane::gnome_bar_hover(tokens)
                        };
                        let disc = Rect::from_center_size(
                            crect.center(),
                            egui::vec2(GNOME_CLOSE_DISC, GNOME_CLOSE_DISC),
                        );
                        let mix = if c.hovered() { 0.18 } else { 0.10 };
                        painter.circle_filled(
                            disc.center(),
                            GNOME_CLOSE_DISC / 2.0,
                            rgb(crate::button::lerp(under, tokens.text, mix)),
                        );
                        crate::button::record_control_r(
                            ui.ctx(),
                            "tab-close",
                            disc,
                            GNOME_CLOSE_DISC / 2.0,
                        );
                        let h = 3.5;
                        // One icon, one weight: the icon font's close mark, 2h of ink.
                        crate::icons::paint_fixed(
                            &painter,
                            crate::icons::Icon::Close,
                            disc.center(),
                            crate::icons::em_for_ink(crate::icons::Icon::Close, 2.0 * h),
                            rgb(tokens.text),
                        );
                    }
                } else {
                    if c.hovered() || c.has_focus() {
                        painter.rect_filled(crect.shrink(2.0), radius, rgb(tokens.hover));
                    }
                    // A tab with a leading mark shows its cross on the selected tab and on hover only, as the flat looks do.
                    if item.mark.is_none()
                        || is_sel
                        || resp.hovered()
                        || c.hovered()
                        || c.has_focus()
                    {
                        painter.text(
                            crect.center(),
                            egui::Align2::CENTER_CENTER,
                            "\u{d7}",
                            FontId::proportional(ACTION_GLYPH),
                            if c.hovered() { rgb(tokens.text) } else { fg },
                        );
                    }
                }
                if c.has_focus() {
                    painter.rect_stroke(
                        crect.shrink(1.0),
                        radius,
                        Stroke::new(2.0, rgb(tokens.accent)),
                        StrokeKind::Inside,
                    );
                }
                if c.clicked() {
                    out.closed = Some(item.id);
                }
            }

            if item.menu {
                // The menu chevron sits left of the close button; it shows on the selected tab and on hover.
                let right_inset = if !item.closable {
                    PAD / 2.0
                } else if kde {
                    KDE_CLOSE_INSET + CLOSE_W
                } else if fluent {
                    FLUENT_CLOSE_INSET + CLOSE_W
                } else if gnome {
                    GNOME_CLOSE_INSET + CLOSE_W
                } else {
                    PAD / 2.0 + CLOSE_W
                };
                let mrect = Rect::from_center_size(
                    egui::pos2(trect.max.x - right_inset - MENU_W / 2.0, cy),
                    egui::vec2(MENU_W, CLOSE_W),
                );
                let mvis = mrect.intersect(viewport);
                let mhit = if mvis.is_positive() {
                    mvis
                } else {
                    Rect::from_min_size(mrect.min, egui::Vec2::ZERO)
                };
                let mid = tid.with("menu");
                let m = strip.interact(mhit, mid, Sense::click());
                let mname = format!("Actions for {}", item.title);
                set_node(
                    &ctx,
                    m.id,
                    mrect,
                    true,
                    accesskit::Role::Button,
                    &mname,
                    |_| {},
                );
                if is_sel || resp.hovered() || m.hovered() || m.has_focus() {
                    if m.hovered() || m.has_focus() {
                        painter.rect_filled(
                            mrect.shrink2(egui::vec2(1.0, 3.0)),
                            radius,
                            rgb(tokens.hover),
                        );
                    }
                    let c0 = mrect.center();
                    // The tab menu's caret is the icon font's, at the Compact ink.
                    crate::icons::paint_fixed(
                        &painter,
                        crate::icons::Icon::CaretDown,
                        c0,
                        crate::icons::em_for_ink(crate::icons::Icon::CaretDown, 8.0),
                        if m.hovered() { rgb(tokens.text) } else { fg },
                    );
                }
                if m.has_focus() {
                    painter.rect_stroke(
                        mrect.shrink(1.0),
                        radius,
                        Stroke::new(2.0, rgb(tokens.accent)),
                        StrokeKind::Inside,
                    );
                }
                if m.clicked() {
                    out.menu = Some(MenuRequest {
                        tab: item.id,
                        anchor: mrect,
                        by_key: false,
                    });
                }
            }

            let status = item.status();
            let (pos, size) = (i + 1, n);
            set_node(
                &ctx,
                tid,
                trect,
                stop == Some(item.id),
                accesskit::Role::Tab,
                &item.title,
                |node| {
                    node.set_selected(is_sel);
                    node.set_position_in_set(pos);
                    node.set_size_of_set(size);
                    if !status.is_empty() {
                        node.set_description(status.clone());
                    }
                    if item.busy {
                        node.set_busy();
                    }
                    node.add_action(accesskit::Action::Click);
                },
            );
        }

        // A drag in progress: where it would land.
        if let Some((from, to)) = drag_to {
            let from_slot = slots[from];
            let edge = if to == 0 {
                slots
                    .iter()
                    .enumerate()
                    .find(|(i, _)| *i != from)
                    .map_or(from_slot.0, |(_, s)| s.0 - TAB_GAP / 2.0)
            } else {
                let others: Vec<&(f32, f32)> = slots
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != from)
                    .map(|(_, s)| s)
                    .collect();
                others
                    .get(to - 1)
                    .map_or(from_slot.1, |s| s.1 + TAB_GAP / 2.0)
            };
            let x = viewport.min.x + edge - scroll;
            painter.vline(x, rect.y_range(), Stroke::new(2.0, rgb(tokens.accent)));
        }
        if !ui.input(|i| i.pointer.any_down()) {
            mem.dragging = None;
        }

        // The scroll buttons: a chevron each, dim when there is nothing to scroll to.
        for (i, (c, can)) in chevron_resp.iter().enumerate() {
            let crect = chevrons[i];
            let name = if i == 0 {
                "Scroll tabs left"
            } else {
                "Scroll tabs right"
            };
            let can = *can;
            set_node(&ctx, c.id, crect, can, accesskit::Role::Button, name, |n| {
                if !can {
                    n.set_disabled();
                }
            });
            let r = CornerRadius::same(
                crate::list::row_radius(tokens, crect.height())
                    .round()
                    .clamp(0.0, 255.0) as u8,
            );
            if can && c.hovered() {
                ui.painter().rect_filled(crect, r, rgb(tokens.hover));
            }
            ui.painter().text(
                crect.center(),
                egui::Align2::CENTER_CENTER,
                if i == 0 { "\u{2039}" } else { "\u{203a}" },
                FontId::proportional(ACTION_GLYPH),
                rgb(if can { tokens.text } else { tokens.text_dim }),
            );
            if c.has_focus() {
                ui.painter().rect_stroke(
                    crect.shrink(1.0),
                    r,
                    Stroke::new(2.0, rgb(tokens.accent)),
                    StrokeKind::Inside,
                );
            }
            if can {
                c.clone().on_hover_text(name);
            }
        }

        // The add button.
        if let Some(label) = self.add_label {
            let arect = if kde {
                // Right after the last tab, a 30 square, held inside the strip.
                let x =
                    (viewport.min.x + content_w - scroll + chev_w + 4.0).min(rect.max.x - add_side);
                Rect::from_min_size(
                    egui::pos2(x.max(viewport.min.x), rect.center().y - add_side / 2.0),
                    egui::vec2(add_side, add_side),
                )
            } else if fluent {
                // Right after the last tab, a 32 square, held inside the strip.
                let x =
                    (viewport.min.x + content_w - scroll + chev_w + 4.0).min(rect.max.x - add_side);
                Rect::from_min_size(
                    egui::pos2(x.max(viewport.min.x), rect.center().y - add_side / 2.0),
                    egui::vec2(add_side, add_side),
                )
            } else if gnome {
                // Right after the last tab (AdwTabBar), held inside the strip.
                let x =
                    (viewport.min.x + content_w - scroll + chev_w + 4.0).min(rect.max.x - add_side);
                Rect::from_min_size(
                    egui::pos2(x.max(viewport.min.x), rect.center().y - add_side / 2.0),
                    egui::vec2(add_side, add_side),
                )
            } else {
                Rect::from_center_size(
                    egui::pos2(
                        rect.max.x - if glass { add_side / 2.0 } else { add_w / 2.0 },
                        rect.center().y,
                    ),
                    egui::vec2(add_side, add_side),
                )
            };
            let a = strip.interact(arect, strip_id.with("add"), Sense::click());
            set_node(
                &ctx,
                a.id,
                arect,
                true,
                accesskit::Role::Button,
                label,
                |_| {},
            );
            let radius = CornerRadius::same(if gnome || fluent || kde {
                crate::theme::control_radius(ui.ctx()).round() as u8
            } else if glass {
                GLASS_ACTION_RADIUS as u8
            } else {
                crate::list::row_radius(tokens, arect.height())
                    .round()
                    .clamp(0.0, 255.0) as u8
            });
            if a.hovered() {
                ui.painter().rect_filled(
                    arect,
                    radius,
                    rgb(if kde {
                        crate::pane::kde_bar_hover(tokens)
                    } else if fluent {
                        crate::pane::fluent_hover(tokens)
                    } else if gnome {
                        crate::pane::gnome_bar_hover(tokens)
                    } else {
                        tokens.hover
                    }),
                );
                if kde {
                    // The 1 px accent frame of a flat Breeze button under the pointer (spec 4.2).
                    ui.painter().rect_stroke(
                        arect,
                        radius,
                        Stroke::new(1.0, rgb(tokens.accent)),
                        StrokeKind::Inside,
                    );
                }
            }
            if kde {
                // A flat 30 button with the plus drawn as two strokes (14 px).
                crate::button::record_control_r(
                    ui.ctx(),
                    "button-ghost",
                    arect,
                    crate::theme::control_radius(ui.ctx()),
                );
                let (c, h) = (arect.center(), 7.0);
                crate::icons::paint_fixed(
                    ui.painter(),
                    crate::icons::Icon::Plus,
                    c,
                    crate::icons::em_for_ink(crate::icons::Icon::Plus, 2.0 * h),
                    rgb(tokens.text),
                );
            } else if fluent {
                // A subtle 32 button with the plus drawn as two strokes (12 px).
                crate::button::record_control_r(
                    ui.ctx(),
                    "button-ghost",
                    arect,
                    crate::theme::control_radius(ui.ctx()),
                );
                let (c, h) = (arect.center(), 6.0);
                crate::icons::paint_fixed(
                    ui.painter(),
                    crate::icons::Icon::Plus,
                    c,
                    crate::icons::em_for_ink(crate::icons::Icon::Plus, 2.0 * h),
                    rgb(tokens.text),
                );
            } else if gnome {
                // A flat 34 button with the plus drawn as two strokes (16 px).
                crate::button::record_control_r(
                    ui.ctx(),
                    "button-ghost",
                    arect,
                    crate::theme::control_radius(ui.ctx()),
                );
                let (c, h) = (arect.center(), 7.0);
                crate::icons::paint_fixed(
                    ui.painter(),
                    crate::icons::Icon::Plus,
                    c,
                    crate::icons::em_for_ink(crate::icons::Icon::Plus, 2.0 * h),
                    rgb(tokens.text),
                );
            } else if glass {
                // A ghost icon button: a plus drawn as two strokes, the dump lists it as a ghost button 28 px square.
                crate::button::record_control(ui.ctx(), "button-ghost", arect);
                let (c, h) = (arect.center(), 5.0);
                crate::icons::paint_fixed(
                    ui.painter(),
                    crate::icons::Icon::Plus,
                    c,
                    crate::icons::em_for_ink(crate::icons::Icon::Plus, 2.0 * h),
                    rgb(tokens.text),
                );
            } else {
                ui.painter().text(
                    arect.center(),
                    egui::Align2::CENTER_CENTER,
                    "+",
                    FontId::proportional(ACTION_GLYPH),
                    rgb(tokens.text),
                );
            }
            if a.has_focus() {
                ui.painter().rect_stroke(
                    arect.shrink(1.0),
                    radius,
                    Stroke::new(2.0, rgb(tokens.accent)),
                    StrokeKind::Inside,
                );
            }
            if a.clicked() {
                out.add = true;
            }
            a.on_hover_text(label);
        }

        // The strip's baseline: the `line` hairline across the whole width, in every theme (High Contrast too). The active tab's
        // underline sits on it.
        if !glass && !gnome && !fluent && !kde && !tokens.windows_fluent {
            ui.painter().hline(
                rect.x_range(),
                rect.max.y - BASELINE_W / 2.0,
                Stroke::new(BASELINE_W, rgba(baseline_color(tokens), 255)),
            );
        }
        if let Some(i) = selected
            .and_then(|s| ids.iter().position(|id| *id == s))
            .filter(|_| !glass && !gnome && !tokens.gnome_flat && !tokens.windows_fluent)
        {
            let l = viewport.min.x + slots[i].0 - scroll;
            let r = viewport.min.x + slots[i].1 - scroll;
            let trect = Rect::from_min_max(
                egui::pos2(l.max(viewport.min.x), rect.min.y),
                egui::pos2(r.min(viewport.max.x), rect.max.y),
            );
            if trect.width() > 1.0 {
                ui.painter()
                    .rect_filled(underline_rect(trect, rect), 0.0, rgb(tokens.accent));
            }
        }

        mem.scroll = scroll;
        mem.last_selected = selected;
        ui.data_mut(|d| d.insert_temp(strip_id, mem));
        out
    }
}

/// The text field that stands in for a title while a tab is renamed. Enter commits, Escape cancels, a press elsewhere commits.
#[allow(clippy::too_many_arguments)]
fn rename_field(
    strip: &mut Ui,
    strip_id: Id,
    item: &TabItem,
    from: &str,
    rect: Rect,
    tokens: &Tokens,
    font: &FontId,
    out: &mut TabsOutput,
) {
    let buf_id = strip_id.with(("rename-buf", item.id));
    let mut text: String = strip
        .data(|d| d.get_temp::<String>(buf_id))
        .unwrap_or_else(|| from.to_owned());
    let first = strip.data(|d| d.get_temp::<String>(buf_id)).is_none();
    let mut child = strip.new_child(UiBuilder::new().max_rect(rect).id_salt(("rename", item.id)));
    child.visuals_mut().widgets.inactive.bg_fill = rgb(tokens.card);
    let edit = egui::TextEdit::singleline(&mut text)
        .font(font.clone())
        .text_color(rgb(tokens.text))
        .desired_width(rect.width())
        .margin(egui::Margin::symmetric(4, 2));
    let r = child.put(rect, edit);
    set_node(
        strip.ctx(),
        r.id,
        rect,
        true,
        accesskit::Role::TextInput,
        &format!("Rename {}", item.title),
        |_| {},
    );
    if first {
        r.request_focus();
        if let Some(mut st) = egui::TextEdit::load_state(strip.ctx(), r.id) {
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(text.chars().count()),
            )));
            st.store(strip.ctx(), r.id);
        }
    }
    let (enter, esc) = strip.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::Enter),
            i.consume_key(Modifiers::NONE, Key::Escape),
        )
    });
    if esc {
        strip.data_mut(|d| d.remove::<String>(buf_id));
        out.rename_cancelled = true;
    } else if enter || (r.lost_focus() && !first) {
        strip.data_mut(|d| d.remove::<String>(buf_id));
        out.renamed = Some((item.id, text));
    } else {
        strip.data_mut(|d| d.insert_temp(buf_id, text));
    }
}

/// The shadow of the raised tab: blur 4, alpha 0.2 (spec 4.4), one px down.
pub const RAISED_SHADOW_BLUR: u8 = 4;
pub const RAISED_SHADOW_ALPHA: f32 = 0.2;

/// The raised fill of the selected tab in the glass pair: white 0.10 over the dark pane (round 4: the strip has no fill, so the capsule
/// is the only mark), and the overlay's card (white) in the light theme, where it stands on the window ground on a soft shadow.
pub fn raised_fill(t: &Tokens) -> bevy_ui_core::tokens::Rgb {
    if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
        let m = |c: u8| (f32::from(c) + (255.0 - f32::from(c)) * 0.10).round() as u8;
        [m(t.panel_top[0]), m(t.panel_top[1]), m(t.panel_top[2])]
    } else {
        t.card
    }
}

/// Paint the raised tab on `rect`: a soft shadow, the fill, and a 1 px light along its top edge (inside it, not on its outline). The
/// layout dump lists it as a `segmented` control, which has no stroke.
fn raised_tab(
    painter: &egui::Painter,
    ctx: &egui::Context,
    t: &Tokens,
    rect: Rect,
    radius: CornerRadius,
) {
    if !rect.is_positive() {
        return;
    }
    painter.add(
        egui::epaint::Shadow {
            offset: [0, 1],
            blur: RAISED_SHADOW_BLUR,
            spread: 0,
            color: egui::Color32::from_black_alpha((RAISED_SHADOW_ALPHA * 255.0).round() as u8),
        }
        .as_shape(rect, radius),
    );
    painter.rect_filled(rect, radius, rgb(raised_fill(t)));
    crate::button::record_control(ctx, "segmented", rect);
    let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
    let light = egui::Color32::from_white_alpha(if dark { 31 } else { 204 });
    let band = Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.min.y + 3.0));
    painter.with_clip_rect(band).rect_stroke(
        rect.shrink(0.5),
        radius,
        Stroke::new(1.0, light),
        StrokeKind::Inside,
    );
}

/// The body that goes with the selected tab: a `TabPanel` named for it and labelled by the tab, with `BODY_PAD` inside it.
pub fn panel<R>(
    ui: &mut Ui,
    strip: Id,
    tab: u64,
    name: &str,
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    let rect = ui.available_rect_before_wrap();
    let inner = pad_rect(rect, BODY_PAD);
    let mut child = ui.new_child(UiBuilder::new().max_rect(inner).id_salt(("tab-panel", tab)));
    let labelled_by = accesskit::NodeId(tab_id(strip, tab).value());
    set_node(
        ui.ctx(),
        child.unique_id(),
        rect,
        false,
        accesskit::Role::TabPanel,
        name,
        |n| {
            n.push_labelled_by(labelled_by);
        },
    );
    let r = body(&mut child);
    // The panel takes what the body used plus the padding on every side, so what follows starts below the padding.
    let used = child.min_rect();
    ui.allocate_rect(
        Rect::from_min_max(rect.min, egui::pos2(rect.max.x, used.max.y + BODY_PAD)),
        Sense::hover(),
    );
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    // G3 U8: the Fluent tab (spec `g3-windows.md` 9.2).
    #[test]
    fn a_fluent_tab_is_100_to_240_wide_and_holds_the_dot_title_and_close_slot() {
        assert_eq!(FLUENT_TAB_RADIUS, 8.0);
        assert_eq!(fluent_tab_width(10.0, true), 100.0);
        assert_eq!(fluent_tab_width(1000.0, true), 240.0);
        assert_eq!(
            fluent_tab_width(120.0, true),
            12.0 + 8.0 + 8.0 + 120.0 + 4.0 + CLOSE_W + 4.0
        );
        assert_eq!(
            fluent_tab_width(120.0, false),
            12.0 + 8.0 + 8.0 + 120.0 + 12.0
        );
    }

    // G4 U8: the KDE tab (spec `g4-kde.md` 9.1).
    #[test]
    fn a_kde_tab_is_at_least_120_wide_and_holds_the_dot_title_and_close_slot() {
        assert_eq!(KDE_TAB_RADIUS, 4.0);
        assert_eq!(kde_tab_width(10.0, true), 120.0);
        assert_eq!(kde_tab_width(10.0, false), 120.0);
        assert_eq!(kde_tab_width(1000.0, true), TAB_MAX_W);
        assert_eq!(
            kde_tab_width(100.0, true),
            10.0 + 8.0 + 6.0 + 100.0 + 4.0 + CLOSE_W + 4.0
        );
        assert_eq!(kde_tab_width(100.0, false), 10.0 + 8.0 + 6.0 + 100.0 + 10.0);
    }

    // G2 U8: the GNOME tab (spec `g2-gnome.md` 9.1).
    #[test]
    fn a_gnome_tab_is_at_least_120_wide_and_holds_the_dot_title_and_close_slot() {
        assert_eq!(GNOME_TAB_H, 30.0);
        assert_eq!(GNOME_TAB_RADIUS, 8.0);
        assert_eq!(
            gnome_tab_width(10.0, true),
            120.0,
            "a short title is held to 120"
        );
        assert_eq!(gnome_tab_width(10.0, false), 120.0);
        let long = gnome_tab_width(1000.0, true);
        assert_eq!(long, TAB_MAX_W);
        // 12 pad, 8 dot, 6 gap, title, 4 gap, 24 close, 6 pad.
        assert_eq!(
            gnome_tab_width(100.0, true),
            12.0 + 8.0 + 6.0 + 100.0 + 4.0 + 24.0 + 6.0
        );
        assert_eq!(
            gnome_tab_width(100.0, false),
            12.0 + 8.0 + 6.0 + 100.0 + 12.0
        );
    }

    #[test]
    fn arrows_wrap_and_home_end_jump() {
        assert_eq!(nav_target(3, 0, TabKey::Left), Some(2));
        assert_eq!(nav_target(3, 2, TabKey::Right), Some(0));
        assert_eq!(nav_target(3, 1, TabKey::Right), Some(2));
        assert_eq!(nav_target(3, 1, TabKey::Home), Some(0));
        assert_eq!(nav_target(3, 1, TabKey::End), Some(2));
        assert_eq!(nav_target(1, 0, TabKey::Right), Some(0));
        assert_eq!(nav_target(0, 0, TabKey::Right), None);
        assert_eq!(
            nav_target(3, 99, TabKey::Left),
            Some(1),
            "a stale index is held in range"
        );
    }

    #[test]
    fn closing_picks_the_next_tab_then_the_previous() {
        let ids = [10, 20, 30];
        assert_eq!(selection_after_close(&ids, 20, Some(20)), Some(30));
        assert_eq!(selection_after_close(&ids, 30, Some(30)), Some(20));
        assert_eq!(selection_after_close(&ids, 10, Some(10)), Some(20));
        assert_eq!(
            selection_after_close(&ids, 20, Some(10)),
            Some(10),
            "another tab closed"
        );
        assert_eq!(selection_after_close(&[10], 10, Some(10)), None);
        assert_eq!(selection_after_close(&ids, 20, None), None);
    }

    #[test]
    fn reorder_moves_one_tab_to_its_final_place() {
        let mut v = vec!['a', 'b', 'c', 'd'];
        assert!(reorder(&mut v, 0, 2));
        assert_eq!(v, ['b', 'c', 'a', 'd']);
        assert!(reorder(&mut v, 3, 0));
        assert_eq!(v, ['d', 'b', 'c', 'a']);
        assert!(!reorder(&mut v, 1, 1));
        assert!(!reorder(&mut v, 9, 0));
        assert!(!reorder(&mut v, 0, 9));
        assert_eq!(v, ['d', 'b', 'c', 'a']);
    }

    #[test]
    fn a_drag_lands_after_the_tabs_whose_centres_it_passed() {
        let (slots, _) = layout(&[100.0, 100.0, 100.0]);
        // Centres: 50, 152, 254.
        assert_eq!(drop_index(&slots, 0, 10.0), 0);
        assert_eq!(drop_index(&slots, 0, 160.0), 1, "past tab 1's centre");
        assert_eq!(drop_index(&slots, 0, 1000.0), 2);
        assert_eq!(drop_index(&slots, 2, 0.0), 0);
        assert_eq!(drop_index(&slots, 2, 100.0), 1);
        // Dropping where it started is no move.
        assert_eq!(drop_index(&slots, 1, 152.0), 1);
    }

    #[test]
    fn reveal_moves_as_little_as_it_can_and_stays_inside() {
        // 5 tabs of 100 in a viewport of 250: content 508.
        let (slots, content) = layout(&[100.0; 5]);
        assert_eq!(content, 508.0);
        assert_eq!(reveal(0.0, 250.0, content, slots[0].0, slots[0].1), 0.0);
        assert_eq!(
            reveal(0.0, 250.0, content, slots[2].0, slots[2].1),
            54.0,
            "the right edge of tab 2 lines up with the viewport"
        );
        assert_eq!(reveal(300.0, 250.0, content, slots[0].0, slots[0].1), 0.0);
        assert_eq!(
            reveal(0.0, 250.0, content, slots[4].0, slots[4].1),
            258.0,
            "never past the end"
        );
        assert_eq!(
            reveal(100.0, 250.0, content, slots[1].0, slots[1].1),
            100.0,
            "already visible: no move"
        );
        assert_eq!(
            reveal(40.0, 600.0, 508.0, 0.0, 100.0),
            0.0,
            "no overflow, no offset"
        );
    }

    #[test]
    fn tab_widths_are_held_between_the_min_and_the_max() {
        assert_eq!(tab_width(0.0, false), TAB_MIN_W);
        assert_eq!(tab_width(1000.0, true), TAB_MAX_W);
        assert!(tab_width(60.0, true) > tab_width(60.0, false));
        // The marker slot is in every width: a short unmarked title is as wide as the slot and the padding make it.
        assert_eq!(
            tab_width(60.0, false),
            2.0 * PAD + 60.0 + MARKER_W,
            "the dot slot is reserved on every tab"
        );
        const _: () = assert!(CLOSE_W >= 24.0 && TAB_H >= 24.0);
    }

    #[test]
    fn status_words_name_the_markers() {
        assert_eq!(TabItem::new(1, "a").status(), "");
        assert_eq!(TabItem::new(1, "a").dirty().status(), "unsaved changes");
        assert_eq!(
            TabItem::new(1, "a").dirty().busy().exited().status(),
            "unsaved changes, busy, exited"
        );
    }

    /// Run one frame of a two tab strip in `tokens` and return the shapes it painted.
    fn strip_shapes(tokens: &Tokens) -> Vec<egui::epaint::Shape> {
        let ctx = egui::Context::default();
        let items = [
            TabItem::new(1, "Shell 1").pinned(),
            TabItem::new(2, "Build"),
        ];
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(600.0, 200.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        TabStrip::new("s", "Tabs", &items, Some(1))
                            .add_button("New tab")
                            .show(ui, tokens);
                    });
            },
        );
        out.shapes.into_iter().map(|c| c.shape).collect()
    }

    fn rects(shapes: &[egui::epaint::Shape]) -> Vec<egui::epaint::RectShape> {
        fn walk(s: &egui::epaint::Shape, out: &mut Vec<egui::epaint::RectShape>) {
            match s {
                egui::epaint::Shape::Rect(r) => out.push(r.clone()),
                egui::epaint::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        shapes.iter().for_each(|s| walk(s, &mut out));
        out
    }

    // G1 U8, spec 9.2: native style tabs. The selected tab is a raised capsule (the overlay card fill, a 1 px top highlight, a soft
    // shadow of blur 4 and alpha 0.2), 28 high with radius 8; there is no accent underline and no baseline; the unselected tab paints
    // nothing at rest; the "+" is a 28 px ghost button.
    #[test]
    fn the_glass_selected_tab_is_a_raised_28_high_capsule_with_no_accent_underline() {
        use bevy_ui_core::skin::Skin;
        for theme in [
            bevy_ui_core::tokens::Theme::LiquidGlassDark,
            bevy_ui_core::tokens::Theme::LiquidGlassLight,
        ] {
            let t = Tokens::for_look(theme, false, Skin::MacOs);
            let shapes = strip_shapes(&t);
            let all = rects(&shapes);
            let accent = rgb(t.accent);
            assert!(
                !all.iter().any(|r| r.fill == accent),
                "{theme:?}: an accent fill (an underline) is painted"
            );
            let fill = rgb(raised_fill(&t));
            let raised: Vec<_> = all.iter().filter(|r| r.fill == fill).collect();
            assert_eq!(raised.len(), 1, "{theme:?}: one raised tab: {raised:?}");
            assert_eq!(raised[0].rect.height(), TAB_H, "{theme:?}");
            assert_eq!(raised[0].corner_radius.nw, GLASS_TAB_RADIUS as u8);
            // The shadow: blur 4, alpha 0.2, painted before the fill.
            let shadow = shapes.iter().find_map(|s| match s {
                egui::epaint::Shape::Rect(r) if r.blur_width > 0.0 && r.fill.a() == 51 => {
                    Some(r.blur_width)
                }
                _ => None,
            });
            assert!(
                shadow.is_some(),
                "{theme:?}: no soft shadow (blur 4, alpha 0.2)"
            );
            // No baseline: no rect or line as wide as the strip.
            let wide = all
                .iter()
                .any(|r| r.rect.width() >= 590.0 && r.rect.height() <= 2.0);
            assert!(!wide, "{theme:?}: a full width rule is painted");
            // At rest the unselected tab paints no fill of its own.
            assert!(all.iter().all(|r| r.fill != rgb(t.hover)), "{theme:?}");
        }
    }

    // Round 4 (design review): on macOS 26 the tab bar is not a second filled slab. The glass strip paints no fill; the selected tab
    // is a raised capsule (white 0.10 over the dark pane, white on a soft shadow in the light theme) and the tabs keep their lead.
    #[test]
    fn the_glass_strip_has_no_fill_and_only_the_selected_tab_is_raised() {
        use bevy_ui_core::skin::Skin;
        use bevy_ui_core::tokens::Theme;
        assert_eq!(GLASS_STRIP_LEAD, 2.0);
        for theme in [Theme::LiquidGlassDark, Theme::LiquidGlassLight] {
            let t = Tokens::for_look(theme, false, Skin::MacOs);
            let shapes = strip_shapes(&t);
            let all = rects(&shapes);
            // No rect as tall as the strip (a track or a slab) and none wider than the tab: the only fill is the raised capsule.
            assert!(
                all.iter()
                    .all(|r| r.fill.a() == 0 || r.rect.height() < STRIP_H),
                "{theme:?}: a strip-high fill is painted: {all:?}"
            );
            let opaque: Vec<_> = all
                .iter()
                .filter(|r| r.fill.a() > 0 && r.blur_width == 0.0)
                .collect();
            assert_eq!(
                opaque.len(),
                1,
                "{theme:?}: only the raised tab fills: {opaque:?}"
            );
            let fill = rgb(raised_fill(&t));
            assert_eq!(opaque[0].fill, fill, "{theme:?}");
            assert_eq!(
                opaque[0].rect.min.x, GLASS_STRIP_LEAD,
                "{theme:?}: the tab keeps its lead"
            );
            assert_eq!(opaque[0].rect.height(), TAB_H);
            if theme == Theme::LiquidGlassDark {
                // White 0.10 over the pane, as a solid colour.
                let p = t.panel_top;
                let want = |c: u8| (f32::from(c) + (255.0 - f32::from(c)) * 0.10).round() as u8;
                assert_eq!(raised_fill(&t), [want(p[0]), want(p[1]), want(p[2])]);
            } else {
                assert_eq!(raised_fill(&t), t.card, "white in the light theme");
            }
            // It has its soft shadow, painted before the fill.
            let at_shadow = shapes.iter().position(|s| {
                matches!(s, egui::epaint::Shape::Rect(r) if r.blur_width > 0.0 && r.fill.a() == 51)
            });
            let at_fill = shapes
                .iter()
                .position(|s| matches!(s, egui::epaint::Shape::Rect(r) if r.fill == fill))
                .unwrap();
            assert!(
                at_shadow.is_some_and(|i| i < at_fill),
                "{theme:?}: shadow first"
            );
        }
    }

    #[test]
    fn the_plain_pair_keeps_one_underline_and_no_raised_capsule() {
        let t = Tokens::for_theme(bevy_ui_core::tokens::Theme::Dark, false);
        let all = rects(&strip_shapes(&t));
        assert!(
            all.iter().all(|r| r.fill != rgb(raised_fill(&t))),
            "no raised capsule outside the glass pair"
        );
    }

    #[test]
    fn a_glass_tab_has_no_idle_marker_slot_and_is_held_between_the_min_and_the_max() {
        assert_eq!(glass_tab_width(0.0, false, false), TAB_MIN_W);
        assert_eq!(glass_tab_width(1000.0, true, true), TAB_MAX_W);
        assert_eq!(glass_tab_width(60.0, false, false), 2.0 * 12.0 + 60.0);
        assert_eq!(
            glass_tab_width(60.0, false, true) - glass_tab_width(60.0, false, false),
            MARKER_W
        );
        assert_eq!(
            glass_tab_width(60.0, true, false) - glass_tab_width(60.0, false, false),
            CLOSE_W
        );
    }

    #[test]
    fn the_plain_pair_keeps_its_accent_underline_and_baseline() {
        let t = Tokens::for_theme(bevy_ui_core::tokens::Theme::Dark, false);
        assert_eq!(tab_width(60.0, false), 2.0 * PAD + 60.0 + MARKER_W);
        let all = rects(&strip_shapes(&t));
        assert!(
            all.iter()
                .any(|r| r.fill == rgb(t.accent) && r.rect.width() > 40.0),
            "the underline is gone from the plain pair"
        );
    }
}
