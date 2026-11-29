//! The popup menu: roving Up, Down, Home and End (wrapping, skipping disabled items), type-ahead, Enter or Space to choose,
//! Escape or Tab to close with focus back on the opener. Items with a `checked` state are checkable menu items.
//! The navigation is a pure model (`Nav`) the egui widget drives.

use crate::egui::{self, Id, Key, Modifiers, Pos2, accesskit};
use crate::focus_trap::{EguiTrap, support};
use crate::popover::{Align, Popover};
use bevy_ui_core::tokens::Tokens;

/// How long a pause ends a type-ahead word, in seconds.
pub const TYPEAHEAD_RESET: f64 = 0.8;

/// What an item is. `Submenu` carries its open state: the row shows a chevron and is announced as expanded or collapsed (the
/// submenu's own popup is the host's to draw; choosing the row returns `Chosen`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Action,
    Check(bool),
    Submenu { open: bool },
    Separator,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub label: String,
    pub disabled: bool,
    /// `Some` makes the item checkable and says whether it is checked.
    pub checked: Option<bool>,
    /// The key chord, drawn dim in a column on the right.
    pub shortcut: Option<String>,
    /// Drawn in the danger colour (Delete, Close all).
    pub destructive: bool,
    /// `Some` makes the item open a submenu and says whether it is open.
    pub submenu: Option<bool>,
    /// A rule between groups. It is never active or chosen (it is disabled for navigation).
    pub separator: bool,
    /// A second line under the label in the muted ink (Liquid Glass menus: "Save the current task and context ...").
    pub description: Option<String>,
    /// Muted text at the row's trailing edge (the name of what the row starts, a count).
    pub hint: Option<String>,
    /// A round more button at the row's trailing edge. Its press does not choose the row: read it with `take_more`.
    pub more: bool,
    /// A star after the label: the default item of its group.
    pub star: bool,
    /// An icon of the icon font before the label.
    pub icon: Option<crate::icons::Icon>,
    /// A section label ("Run a workflow"): muted text, never active or chosen.
    pub section: bool,
}

impl Item {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            disabled: false,
            checked: None,
            shortcut: None,
            destructive: false,
            submenu: None,
            separator: false,
            description: None,
            hint: None,
            more: false,
            star: false,
            icon: None,
            section: false,
        }
    }
    /// A section label over a group of rows.
    pub fn section(label: impl Into<String>) -> Self {
        Self {
            disabled: true,
            section: true,
            ..Item::new(label)
        }
    }
    /// A second line under the label, in the muted ink.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }
    /// Muted text at the trailing edge.
    pub fn hint(mut self, text: impl Into<String>) -> Self {
        self.hint = Some(text.into());
        self
    }
    /// A round more button at the trailing edge (see `take_more`).
    pub fn more(mut self) -> Self {
        self.more = true;
        self
    }
    /// Mark the item as the default of its group with a star after its label.
    pub fn star(mut self) -> Self {
        self.star = true;
        self
    }
    /// An icon before the label.
    pub fn icon(mut self, icon: crate::icons::Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// A rule between two groups of items.
    pub fn separator() -> Self {
        Self {
            disabled: true,
            separator: true,
            ..Item::new("")
        }
    }
    /// An item that opens a submenu; `open` is whether it is open now.
    pub fn submenu(label: impl Into<String>, open: bool) -> Self {
        Self {
            submenu: Some(open),
            ..Item::new(label)
        }
    }
    pub fn shortcut(mut self, keys: impl Into<String>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }
    pub fn kind(&self) -> ItemKind {
        if self.separator || self.section {
            // A section label, like a rule, is never active or chosen: navigation and counting treat both as non-rows.
            ItemKind::Separator
        } else if let Some(open) = self.submenu {
            ItemKind::Submenu { open }
        } else if let Some(c) = self.checked {
            ItemKind::Check(c)
        } else {
            ItemKind::Action
        }
    }
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }
}

/// Roving selection over a list of items, with type-ahead. `now` is seconds from any steady clock (a fake one in tests).
#[derive(Clone, Debug, Default)]
pub struct Nav {
    pub active: Option<usize>,
    buffer: String,
    last_key_at: f64,
}

impl Nav {
    /// A menu opens on its first enabled item.
    pub fn open(items: &[Item]) -> Self {
        Self {
            active: Self::first(items),
            ..Default::default()
        }
    }
    fn first(items: &[Item]) -> Option<usize> {
        items.iter().position(|i| !i.disabled)
    }
    fn last(items: &[Item]) -> Option<usize> {
        items.iter().rposition(|i| !i.disabled)
    }
    pub fn home(&mut self, items: &[Item]) {
        self.active = Self::first(items);
    }
    pub fn end(&mut self, items: &[Item]) {
        self.active = Self::last(items);
    }
    pub fn down(&mut self, items: &[Item]) {
        self.step(items, 1);
    }
    pub fn up(&mut self, items: &[Item]) {
        self.step(items, items.len().saturating_sub(1));
    }
    fn step(&mut self, items: &[Item], by: usize) {
        let n = items.len();
        if n == 0 {
            return;
        }
        let from = self.active.unwrap_or(if by == 1 { n - 1 } else { 0 });
        self.active = (1..=n)
            .map(|k| (from + by * k) % n)
            .find(|&i| !items[i].disabled)
            .or(self.active);
    }
    /// A hover moves the active item without type-ahead state.
    pub fn point(&mut self, items: &[Item], i: usize) {
        if items.get(i).is_some_and(|it| !it.disabled) {
            self.active = Some(i);
        }
    }
    /// A typed character. A quick run of characters is a prefix searched from the active item; the same character repeated
    /// cycles through the items that start with it. Returns whether an item was found.
    pub fn type_ahead(&mut self, items: &[Item], ch: char, now: f64) -> bool {
        if ch.is_control() || (ch == ' ' && self.buffer.is_empty()) {
            return false;
        }
        if now - self.last_key_at > TYPEAHEAD_RESET {
            self.buffer.clear();
        }
        self.last_key_at = now;
        self.buffer.extend(ch.to_lowercase());
        let n = items.len();
        let from = self.active.unwrap_or(n.saturating_sub(1));
        let cycling = self.buffer.chars().all(|c| self.buffer.starts_with(c));
        let needle: String = if cycling {
            self.buffer.chars().take(1).collect()
        } else {
            self.buffer.clone()
        };
        // A single repeated key starts after the active item; a longer word may keep the active item.
        let start = if cycling { 1 } else { 0 };
        let hit = (start..n + start)
            .map(|k| (from + k) % n.max(1))
            .find(|&i| !items[i].disabled && items[i].label.to_lowercase().starts_with(&needle));
        if let Some(i) = hit {
            self.active = Some(i);
        }
        hit.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Open,
    /// The item at this index was chosen. The menu has closed.
    Chosen(usize),
    /// Escape, Tab, or a press outside. The menu has closed.
    Closed,
}

pub fn item_id(menu: Id, i: usize) -> Id {
    menu.with(("item", i))
}

/// The padding between the popup's border and its rows: the highlight never touches the rounded border.
pub const POPUP_PAD: f32 = 4.0;
/// A row's height, and a separator's.
pub const ROW_H: f32 = 28.0;
pub const SEPARATOR_H: f32 = 9.0;

/// The popup's corner radius: concentric with the rows' highlight (`list::row_radius`) and `POPUP_PAD` outside it, so the
/// highlight follows the border's curve.
pub fn popup_radius(t: &Tokens) -> f32 {
    crate::list::row_radius(t, ROW_H) + POPUP_PAD
}

/// The popup's corner radius in the registered skin: the skin's control radius (4 Windows, 6 macOS, 8 GNOME).
pub fn popup_radius_in(ctx: &egui::Context) -> f32 {
    crate::theme::control_radius(ctx)
}

/// The popover of the Liquid Glass looks (the menu and the select's list; spec `g1-macos-glass.md` 11.7): a radius 22 panel, the card
/// colour at 0.92, a 1 px light edge, a soft shadow (blur 24, y 8, alpha 0.30). Rows are 28 high with a radius 14 highlight (concentric
/// with the panel: 22 less the 8 px padding).
pub const POPOVER_RADIUS: u8 = 22;
pub const POPOVER_FILL_ALPHA: f32 = 0.92;
pub const POPOVER_ROW_H: f32 = 28.0;
pub const POPOVER_ROW_RADIUS: u8 = 14;
pub const POPOVER_PAD: f32 = 8.0;
pub const POPOVER_SHADOW_BLUR: u8 = 24;
pub const POPOVER_SHADOW_Y: i8 = 8;
pub const POPOVER_SHADOW_ALPHA: f32 = 0.30;

/// True for the looks whose popups are glass: the macOS skin in a Liquid Glass theme, and every other skin in a Liquid Glass theme.
pub fn glass_surface(t: &Tokens) -> bool {
    t.macos_glass || t.glass_material
}

/// The shadow of a popover.
pub fn popover_shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: [0, POPOVER_SHADOW_Y],
        blur: POPOVER_SHADOW_BLUR,
        spread: 0,
        color: egui::Color32::from_black_alpha((POPOVER_SHADOW_ALPHA * 255.0).round() as u8),
    }
}

/// The shadow of a popover in the look `t`: the knob's on a glass base, else `popover_shadow`.
pub fn popover_shadow_for(t: &Tokens) -> egui::epaint::Shadow {
    let k = crate::motion::current_knobs();
    match k.popover_shadow {
        Some(sh) if glass_surface(t) && k.material_on() => sh.to_shadow(),
        _ => popover_shadow(),
    }
}

/// The frame of a popover: the card at 0.92 (straight alpha, so the page shows through), the shadow and a 1 px light edge (white 14
/// percent in a dark theme, black 12 in a light one).
pub fn popover_frame(t: &Tokens) -> egui::Frame {
    let c = t.card;
    egui::Frame::new()
        .fill(egui::Color32::from_rgba_unmultiplied(
            c[0],
            c[1],
            c[2],
            (POPOVER_FILL_ALPHA * 255.0).round() as u8,
        ))
        .stroke(egui::Stroke::new(1.0, popover_edge(t)))
        .corner_radius(POPOVER_RADIUS)
        .shadow(popover_shadow_for(t))
        .inner_margin(egui::Margin::same(POPOVER_PAD as i8))
}

/// The light edge of a glass popover and of its notch.
pub fn popover_edge(t: &Tokens) -> egui::Color32 {
    let dark = bevy_ui_core::tokens::luminance(t.card) < 0.4;
    if dark {
        egui::Color32::from_white_alpha(36)
    } else {
        egui::Color32::from_black_alpha(31)
    }
}

/// The 1 px top highlight along a popover's top edge: white at 18 percent over the card, between the corner arcs.
pub fn paint_popover_highlight(painter: &egui::Painter, rect: egui::Rect, t: &Tokens) {
    // The soft top light of a glass surface: a second 1 px rim inside the edge, on the upper half only, following the arcs.
    let (ink, a) = crate::button::capsule_edge_layer(t);
    let top = egui::Rect::from_min_max(
        rect.min,
        Pos2::new(rect.max.x, rect.min.y + f32::from(POPOVER_RADIUS)),
    );
    painter.with_clip_rect(top).rect_stroke(
        rect.shrink(1.0),
        egui::CornerRadius::same(POPOVER_RADIUS - 1),
        egui::Stroke::new(1.0, crate::button::layer_color((ink, a * 0.45))),
        egui::StrokeKind::Inside,
    );
    let _ = t;
}

/// The fill a popover row wears under the pointer or the keyboard: the neutral glass step (the theme's ink at 12 percent), as a Mac
/// menu of the Liquid Glass era highlights its row, not an accent block.
pub fn popover_row_fill(t: &Tokens) -> egui::Color32 {
    let dark = bevy_ui_core::tokens::luminance(t.card) < 0.4;
    if dark {
        egui::Color32::from_white_alpha(31)
    } else {
        egui::Color32::from_black_alpha(22)
    }
}

/// The text of a highlighted popover row: the theme's own text colour (the highlight is a neutral step, so the ink does not change).
pub fn popover_row_ink(t: &Tokens) -> bevy_ui_core::tokens::Rgb {
    t.text
}

/// The width a menu wants: the widest label plus the widest shortcut, the check and chevron columns, and padding. The caller clamps it to
/// the viewport less 32.
pub fn wanted_width(items: &[Item]) -> f32 {
    let label = items
        .iter()
        .map(|i| i.label.chars().count())
        .max()
        .unwrap_or(8) as f32;
    let key = items
        .iter()
        .filter_map(|i| i.shortcut.as_ref().or(i.hint.as_ref()))
        .map(|k| k.chars().count())
        .max()
        .map_or(0.0, |n| n as f32 * 7.5 + 24.0);
    let base = label * 7.5 + 56.0 + key;
    // A row with a description wraps it in a column about 280 px wide (more when a label is longer).
    if items.iter().any(|i| i.description.is_some()) {
        base.max(300.0)
    } else {
        base
    }
}

/// The press of a row's round more button this frame, if any: the item index. Read it after `Menu::show`; a press on the button does
/// not choose the row.
pub fn take_more(ctx: &egui::Context, menu: impl std::hash::Hash) -> Option<usize> {
    let id = Id::new(("bevy_ui_kit::menu", menu)).with("more");
    ctx.data_mut(|d| d.remove_temp::<usize>(id))
}

/// The room a row gives its icon at the left, and the height of a muted description line's block (two lines at most).
const ICON_ROOM: f32 = 28.0;
const MORE_SIZE: f32 = 20.0;

/// The height of a row of `it` in a glass popover `inner` wide: the row height, grown to hold a description.
fn glass_row_h(ui: &egui::Ui, it: &Item, inner: f32, row_h: f32, items_have_lead: bool) -> f32 {
    if it.section {
        return (crate::theme::scaled_px(ui.ctx(), 11.0) + 14.0).max(22.0);
    }
    let Some(d) = &it.description else {
        return row_h;
    };
    // The same wrap the row paints with: from the label's x to 12 px short of the trailing edge (less the more button).
    let wrap =
        (inner - desc_x(it, items_have_lead) - 12.0 - if it.more { MORE_SIZE + 8.0 } else { 0.0 })
            .max(60.0);
    let g = ui.painter().layout(
        d.clone(),
        egui::FontId::proportional(crate::theme::sizes(ui.ctx()).caption),
        egui::Color32::PLACEHOLDER,
        wrap,
    );
    let body = crate::theme::sizes(ui.ctx()).body;
    // 8 above the title line, the title (1.25 body), the muted lines, 8 below.
    (8.0 + body * 1.25 + g.size().y + 8.0).max(row_h)
}

/// The x of a row's label from the row's left edge: after the check or icon column when the menu has one.
fn desc_x(it: &Item, lead: bool) -> f32 {
    if it.icon.is_some() {
        10.0 + ICON_ROOM + 4.0
    } else if lead {
        ICON_ROOM + 4.0
    } else {
        10.0
    }
}

/// The rows of a menu, in the frame the caller drew: `inner` is the rows' width. `active` is the row with the fill (the keyboard's
/// row). Returns the row the pointer moved onto and the row pressed this frame.
fn rows(
    ui: &mut egui::Ui,
    t: &Tokens,
    menu: Id,
    items: &[Item],
    active: Option<usize>,
    inner: f32,
    row_h: f32,
) -> (Option<usize>, Option<usize>) {
    let mut pointed = None;
    let mut chosen = None;
    let glass = glass_surface(t);
    // Whether any row has a check or an icon: then every label starts after that column.
    let lead = items
        .iter()
        .any(|o| o.checked.is_some() || o.icon.is_some());
    ui.set_min_width(inner);
    ui.set_max_width(inner);
    ui.spacing_mut().item_spacing.y = 0.0;
    for (i, it) in items.iter().enumerate() {
        let id = item_id(menu, i);
        if it.separator {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), SEPARATOR_H),
                egui::Sense::hover(),
            );
            let inset = if glass { 6.0 } else { POPUP_PAD };
            ui.painter().hline(
                rect.x_range().shrink(inset),
                rect.center().y,
                egui::Stroke::new(
                    1.0,
                    if glass {
                        popover_edge(t)
                    } else {
                        support::rgb(t.line)
                    },
                ),
            );
            continue;
        }
        if it.section {
            let h = glass_row_h(ui, it, inner, row_h, lead);
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
            ui.painter().text(
                Pos2::new(rect.left() + 10.0, rect.bottom() - 4.0),
                egui::Align2::LEFT_BOTTOM,
                &it.label,
                crate::theme::semibold_px(ui.ctx(), bevy_ui_core::tokens::type_scale::CAPTION),
                support::rgb(t.text_dim),
            );
            support::publish(ui.ctx(), id, accesskit::Role::Heading, &it.label, |_| {});
            continue;
        }
        let h = if glass {
            glass_row_h(ui, it, inner, row_h, lead)
        } else {
            row_h
        };
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
        let sense = if it.disabled {
            egui::Sense::hover()
        } else {
            egui::Sense::click()
        };
        let r = ui.interact(rect, id, sense);
        // The round more button sits over the row at its trailing edge and takes its own press.
        let more_rect = (it.more && glass).then(|| {
            egui::Rect::from_center_size(
                Pos2::new(rect.right() - 10.0 - MORE_SIZE / 2.0, rect.center().y),
                egui::vec2(MORE_SIZE, MORE_SIZE),
            )
        });
        let more_resp = more_rect.map(|m| ui.interact(m, id.with("more"), egui::Sense::click()));
        let more_hit = more_resp.as_ref().is_some_and(|m| m.clicked());
        if more_hit {
            ui.ctx().data_mut(|d| d.insert_temp(menu.with("more"), i));
        }
        if r.hovered()
            && !it.disabled
            && r.hover_pos().is_some()
            && ui.input(|inp| inp.pointer.delta() != egui::Vec2::ZERO)
        {
            pointed = Some(i);
        }
        if r.clicked() && !more_hit {
            chosen = Some(i);
        }
        let on = active == Some(i);
        let p = ui.painter();
        if on && glass {
            // The neutral glass step under the pointer or the keyboard; the radius follows the panel's curve.
            p.rect_filled(
                rect,
                egui::CornerRadius::same(POPOVER_ROW_RADIUS.min((rect.height() / 2.0) as u8)),
                popover_row_fill(t),
            );
            crate::button::record_control(ui.ctx(), "popover-row", rect);
        } else if on {
            // The keyboard's row wears the selection treatment: the segment fill, the edge and the shared accent bar.
            let rr = crate::list::row_radius_in(ui.ctx(), rect.height());
            p.rect_filled(rect, rr, support::rgb(t.segment));
            crate::list::paint_selected_marks(p, rect, rr, t, r.has_focus());
        }
        let lit = on && glass && !it.disabled;
        let ink = if it.disabled {
            support::rgb(t.text_dim)
        } else if it.destructive {
            support::rgb(t.blocked)
        } else if lit {
            support::rgb(popover_row_ink(t))
        } else {
            support::rgb(t.text)
        };
        let dim = support::rgb(t.text_dim);
        let body = crate::theme::sizes(ui.ctx()).body;
        // The label's own x: after the check column (a plain menu) or the icon column (a glass menu with icons).
        let x = rect.left() + if glass { desc_x(it, lead) } else { 32.0 };
        let top_row = it.description.is_some();
        let cy = if top_row {
            rect.top() + 8.0 + body * 0.62
        } else {
            rect.center().y
        };
        if it.checked == Some(true) {
            crate::icons::paint_fixed(
                p,
                crate::icons::Icon::Check,
                Pos2::new(rect.left() + if glass { 16.0 } else { 18.0 }, cy),
                crate::icons::EM_SMALL,
                ink,
            );
        } else if let Some(ic) = it.icon {
            crate::icons::paint_fixed(
                p,
                ic,
                Pos2::new(rect.left() + 10.0 + ICON_ROOM / 2.0 - 4.0, cy),
                crate::icons::EM_CAPSULE,
                if it.disabled { dim } else { ink },
            );
        }
        let title = p.text(
            Pos2::new(x, cy),
            egui::Align2::LEFT_CENTER,
            &it.label,
            egui::FontId::proportional(body),
            ink,
        );
        if it.star {
            crate::icons::paint_fixed(
                p,
                crate::icons::Icon::Star,
                Pos2::new(title.right() + 14.0, cy),
                crate::icons::EM_SMALL,
                ink,
            );
        }
        if let Some(d) = &it.description {
            let wrap =
                (rect.right() - x - 12.0 - if it.more { MORE_SIZE + 8.0 } else { 0.0 }).max(60.0);
            let g = p.layout(
                d.clone(),
                egui::FontId::proportional(crate::theme::sizes(ui.ctx()).caption),
                dim,
                wrap,
            );
            p.galley(Pos2::new(x, rect.top() + 8.0 + body * 1.25), g, dim);
        }
        let mut right = rect.right() - 12.0;
        if let Some(m) = more_rect {
            let hot = more_resp.as_ref().is_some_and(|r| r.hovered());
            crate::icons::paint_fixed(
                p,
                crate::icons::Icon::DotsCircle,
                m.center(),
                crate::icons::EM_CAPSULE,
                if hot { support::rgb(t.text) } else { dim },
            );
            right = m.left() - 8.0;
            support::publish(
                ui.ctx(),
                id.with("more"),
                accesskit::Role::Button,
                &format!("More about {}", it.label),
                |_| {},
            );
        }
        if let Some(open) = it.submenu {
            crate::icons::paint_fixed(
                p,
                if open {
                    crate::icons::Icon::CaretLeft
                } else {
                    crate::icons::Icon::CaretRight
                },
                Pos2::new(right - 4.0, rect.center().y),
                crate::icons::EM_SMALL,
                ink,
            );
        } else if let Some(h) = &it.hint {
            p.text(
                Pos2::new(right, cy),
                egui::Align2::RIGHT_CENTER,
                h,
                egui::FontId::proportional(crate::theme::sizes(ui.ctx()).caption),
                dim,
            );
        } else if let Some(k) = &it.shortcut {
            let dim = if lit { ink } else { dim };
            p.text(
                Pos2::new(right, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                k,
                egui::FontId::proportional(crate::theme::sizes(ui.ctx()).caption),
                dim,
            );
        }
        let role = if it.checked.is_some() {
            accesskit::Role::MenuItemCheckBox
        } else {
            accesskit::Role::MenuItem
        };
        support::publish(ui.ctx(), id, role, &it.label, |n| {
            if let Some(c) = it.checked {
                n.set_toggled(if c {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                });
            }
            if let Some(open) = it.submenu {
                n.set_expanded(open);
                n.set_has_popup(accesskit::HasPopup::Menu);
            }
            if let Some(k) = &it.shortcut {
                n.set_keyboard_shortcut(k.as_str());
            }
            if let Some(d) = &it.description {
                n.set_description(d.as_str());
            }
            if it.disabled {
                n.set_disabled();
            }
        });
    }
    (pointed, chosen)
}

/// The popup frame and its rows in flow: what `show_inline` draws (the board's menu). The anchored popup is `popover::Popover`.
fn popup(
    ui: &mut egui::Ui,
    t: &Tokens,
    menu: Id,
    items: &[Item],
    active: Option<usize>,
    width: f32,
) -> (Option<usize>, Option<usize>) {
    let width = width.max(140.0);
    let glass = glass_surface(t);
    // The popover fades and grows in over 140 ms (glass pair only; the first frame is 0, a capture and reduced motion are 1).
    let pid = menu.with("popover-in");
    let p_in = if glass {
        crate::motion::enter(ui.ctx(), pid, crate::button::Motion::popover_140())
    } else {
        1.0
    };
    if glass {
        ui.set_opacity(p_in);
    }
    let frame = if glass {
        popover_frame(t)
    } else {
        egui::Frame::new()
            .fill(support::rgb(t.panel_top))
            .stroke(egui::Stroke::new(1.0, support::rgb(t.container_edge())))
            .corner_radius(popup_radius_in(ui.ctx()))
            .inner_margin(egui::Margin::same(POPUP_PAD as i8))
    };
    let row_h = if glass { POPOVER_ROW_H } else { ROW_H };
    let framed = frame.show(ui, |ui| {
        rows(
            ui,
            t,
            menu,
            items,
            active,
            width - 2.0 * if glass { POPOVER_PAD } else { POPUP_PAD } - 2.0,
            row_h,
        )
    });
    if glass {
        paint_popover_highlight(ui.painter(), framed.response.rect, t);
        crate::button::record_control_r(
            ui.ctx(),
            "popover",
            framed.response.rect,
            f32::from(POPOVER_RADIUS),
        );
    }
    framed.inner
}

pub struct Menu {
    id: Id,
    label: String,
    items: Vec<Item>,
    opener: Option<Id>,
    at: Pos2,
    anchor: Option<(egui::Rect, Align)>,
    notch: bool,
}

impl Menu {
    /// `at` is the top-left corner of the popup (under the trigger). `label` names the menu for a screen reader.
    pub fn new(
        id: impl std::hash::Hash,
        label: impl Into<String>,
        at: Pos2,
        items: Vec<Item>,
    ) -> Self {
        Self {
            id: Id::new(("bevy_ui_kit::menu", id)),
            label: label.into(),
            items,
            opener: None,
            at,
            anchor: None,
            notch: false,
        }
    }
    pub fn opener(mut self, id: Id) -> Self {
        self.opener = Some(id);
        self
    }
    /// Anchor the popup to the control's own rect, aligned to its `align` edge (below it, above when there is no room): `at` is then
    /// only the fallback for a menu with no control (a context menu at the pointer).
    pub fn anchor(mut self, rect: egui::Rect, align: Align) -> Self {
        self.anchor = Some((rect, align));
        self
    }

    /// A notch on the popup's edge, pointing at the anchor (Liquid Glass looks; a no-op in every other look). Needs `anchor`.
    pub fn notch(mut self, yes: bool) -> Self {
        self.notch = yes;
        self
    }

    /// Draw the menu in flow in `ui` (at `at`'s place in the layout, not anchored): the same popup as `show`, with no trap, no
    /// area, no outside-press close and no keyboard handling. The first enabled row has the fill, as when a menu opens. A press
    /// on an enabled row returns `Chosen(i)`. For the kit board.
    pub fn show_inline(self, ui: &mut egui::Ui, t: &Tokens) -> Outcome {
        let width = wanted_width(&self.items);
        let active = Nav::open(&self.items).active;
        let mut out = Outcome::Open;
        ui.scope_builder(egui::UiBuilder::new().id_salt(self.id), |ui| {
            let (_, chosen) = popup(ui, t, self.id, &self.items, active, width);
            if let Some(i) = chosen.filter(|&i| self.items.get(i).is_some_and(|it| !it.disabled)) {
                out = Outcome::Chosen(i);
            }
            let me = ui.id();
            support::publish(ui.ctx(), me, accesskit::Role::Menu, &self.label, |_| {});
        });
        out
    }

    /// Draw every frame the menu is open; `now` is a monotonic clock in seconds, used for the type-ahead pause.
    pub fn show(self, ctx: &egui::Context, t: &Tokens, now: f64) -> Outcome {
        let key = self.id.value();
        let layer = Popover::new(self.id, egui::Rect::NOTHING).layer();
        let nav_id = self.id.with("nav");
        let first = Nav::open(&self.items)
            .active
            .map_or(self.id, |i| item_id(self.id, i));
        let frame = EguiTrap::begin(ctx, key, first, self.opener, None);
        let mut nav: Nav = if frame.opened {
            Nav::open(&self.items)
        } else {
            ctx.data(|d| d.get_temp(nav_id))
                .unwrap_or_else(|| Nav::open(&self.items))
        };
        let mut outcome = if frame.escape || frame.tab_out {
            Outcome::Closed
        } else {
            Outcome::Open
        };
        let mut chosen = None;
        if outcome == Outcome::Open {
            let (down, up, home, end, enter, space, typed) = ctx.input_mut(|i| {
                let typed: Vec<char> = i
                    .events
                    .iter()
                    .filter_map(|e| {
                        if let egui::Event::Text(s) = e {
                            Some(s.chars().collect::<Vec<_>>())
                        } else {
                            None
                        }
                    })
                    .flatten()
                    .collect();
                (
                    i.consume_key(Modifiers::NONE, Key::ArrowDown),
                    i.consume_key(Modifiers::NONE, Key::ArrowUp),
                    i.consume_key(Modifiers::NONE, Key::Home),
                    i.consume_key(Modifiers::NONE, Key::End),
                    i.consume_key(Modifiers::NONE, Key::Enter),
                    i.consume_key(Modifiers::NONE, Key::Space),
                    typed,
                )
            });
            if down {
                nav.down(&self.items)
            }
            if up {
                nav.up(&self.items)
            }
            if home {
                nav.home(&self.items)
            }
            if end {
                nav.end(&self.items)
            }
            for ch in typed {
                nav.type_ahead(&self.items, ch, now);
            }
            if enter || space {
                chosen = nav.active;
            }
        }
        // Roving focus: egui focus follows the active item, so the AccessKit focus and the focus ring are on it.
        if let Some(a) = nav.active {
            let want = item_id(self.id, a);
            if ctx.memory(|m| m.focused()) != Some(want) {
                ctx.memory_mut(|m| m.request_focus(want));
            }
        }

        // At most the viewport less 32 px, so the popup never clips at a narrow width.
        let width = wanted_width(&self.items).min((ctx.content_rect().width() - 32.0).max(140.0));
        let mut pointed = None;
        let (anchor, align, gap) = match self.anchor {
            Some((rect, align)) => (rect, align, crate::popover::GAP),
            // A menu at a point (a context menu): a zero rect there, no gap, left edge at the point.
            None => (
                egui::Rect::from_min_size(self.at, egui::Vec2::ZERO),
                Align::Left,
                0.0,
            ),
        };
        let metrics = crate::popover::metrics(t);
        let row_h = metrics.row_h;
        let inner = width - 2.0 * (f32::from(metrics.pad) + metrics.stroke);
        let popover = Popover::new(self.id, anchor)
            .align(align)
            .gap(gap)
            .width(width)
            .notch(self.notch && self.anchor.is_some())
            .anchor_is_inside(false);
        debug_assert_eq!(popover.layer(), layer);
        let (shown, _) = popover.show(ctx, t, |ui| {
            let (p, c) = rows(ui, t, self.id, &self.items, nav.active, inner, row_h);
            pointed = p;
            if c.is_some() {
                chosen = c;
            }
            let me = ui.id();
            support::publish(ui.ctx(), me, accesskit::Role::Menu, &self.label, |_| {});
        });
        if let Some(i) = pointed {
            nav.point(&self.items, i);
        }
        if outcome == Outcome::Open {
            if let Some(i) = chosen.filter(|&i| self.items.get(i).is_some_and(|it| !it.disabled)) {
                outcome = Outcome::Chosen(i);
            } else if !frame.opened && shown.closed.is_some() {
                outcome = Outcome::Closed;
            }
        }
        if outcome == Outcome::Open {
            ctx.data_mut(|d| d.insert_temp(nav_id, nav));
            // The roving items are not in a Tab ring: Tab closes the menu.
            EguiTrap::end(ctx, key, layer, &[]);
        } else {
            EguiTrap::close(ctx, key);
            Popover::forget(ctx, self.id);
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(labels: &[&str]) -> Vec<Item> {
        labels.iter().map(|l| Item::new(*l)).collect()
    }

    #[test]
    fn opens_on_the_first_enabled_item() {
        let mut v = items(&["a", "b"]);
        v[0].disabled = true;
        assert_eq!(Nav::open(&v).active, Some(1));
        assert_eq!(Nav::open(&[]).active, None);
    }

    #[test]
    fn up_and_down_wrap_and_skip_disabled() {
        let mut v = items(&["a", "b", "c", "d"]);
        v[1].disabled = true;
        let mut n = Nav::open(&v);
        n.down(&v);
        assert_eq!(n.active, Some(2), "b is skipped");
        n.down(&v);
        n.down(&v);
        assert_eq!(n.active, Some(0), "wraps from the last to the first");
        n.up(&v);
        assert_eq!(n.active, Some(3), "wraps from the first to the last");
        n.up(&v);
        n.up(&v);
        assert_eq!(n.active, Some(0), "c then a, b skipped");
    }

    #[test]
    fn home_and_end_go_to_the_ends_of_the_enabled_items() {
        let mut v = items(&["a", "b", "c"]);
        v[0].disabled = true;
        v[2].disabled = true;
        let mut n = Nav::open(&v);
        n.end(&v);
        assert_eq!(n.active, Some(1));
        v[2].disabled = false;
        n.end(&v);
        assert_eq!(n.active, Some(2));
        n.home(&v);
        assert_eq!(n.active, Some(1));
    }

    #[test]
    fn all_disabled_has_no_active_item_and_does_not_panic() {
        let mut v = items(&["a", "b"]);
        v.iter_mut().for_each(|i| i.disabled = true);
        let mut n = Nav::open(&v);
        n.down(&v);
        n.up(&v);
        n.home(&v);
        n.end(&v);
        assert_eq!(n.active, None);
        assert!(!n.type_ahead(&v, 'a', 0.0));
    }

    #[test]
    fn type_ahead_builds_a_prefix_and_resets_after_a_pause() {
        let v = items(&["Copy", "Cut", "Paste", "Close"]);
        let mut n = Nav::open(&v);
        assert!(n.type_ahead(&v, 'c', 0.0));
        assert_eq!(
            n.active,
            Some(1),
            "a lone c goes to the next c item after the active one"
        );
        assert!(n.type_ahead(&v, 'l', 0.2));
        assert_eq!(n.active, Some(3), "cl is Close");
        assert!(n.type_ahead(&v, 'p', 5.0));
        assert_eq!(n.active, Some(2), "after a pause p starts a new word");
    }

    #[test]
    fn the_same_key_repeated_cycles_through_its_items() {
        let v = items(&["Copy", "Cut", "Paste", "Close"]);
        let mut n = Nav::open(&v);
        n.type_ahead(&v, 'c', 0.0);
        n.type_ahead(&v, 'c', 0.1);
        assert_eq!(n.active, Some(3));
        n.type_ahead(&v, 'c', 0.2);
        assert_eq!(n.active, Some(0), "wraps");
    }

    #[test]
    fn type_ahead_skips_disabled_items_and_ignores_misses_and_controls() {
        let mut v = items(&["Open", "Save", "Save as"]);
        v[1].disabled = true;
        let mut n = Nav::open(&v);
        assert!(n.type_ahead(&v, 's', 0.0));
        assert_eq!(n.active, Some(2));
        assert!(!n.type_ahead(&v, 'z', 0.1), "no item starts with sz");
        assert_eq!(n.active, Some(2), "a miss keeps the active item");
        assert!(!n.type_ahead(&v, '\n', 9.0));
    }

    #[test]
    fn point_ignores_a_disabled_item() {
        let mut v = items(&["a", "b"]);
        v[1].disabled = true;
        let mut n = Nav::open(&v);
        n.point(&v, 1);
        assert_eq!(n.active, Some(0));
    }

    #[test]
    fn the_popover_shadow_knob_needs_a_glass_base_and_clamps() {
        use crate::motion::{LookKnobs, ShadowKnob, set_look_knobs};
        use bevy_ui_core::skin::Skin;
        use bevy_ui_core::tokens::Theme;
        let ctx = egui::Context::default();
        let glass = Tokens::macos_glass(Theme::LiquidGlassDark, false);
        let flat = Tokens::for_look(Theme::Dark, false, Skin::MacOs);
        let today = popover_shadow();
        assert_eq!(popover_shadow_for(&glass), today, "default knobs");
        let knobs = LookKnobs {
            glass_base: true,
            popover_shadow: Some(ShadowKnob {
                blur: 200.0,
                y: 6.0,
                alpha: 0.4,
            }),
            ..LookKnobs::default()
        };
        set_look_knobs(&ctx, knobs);
        let sh = popover_shadow_for(&glass);
        assert_eq!((sh.blur, sh.offset, sh.color.a()), (64, [0, 6], 102));
        assert_eq!(
            popover_shadow_for(&flat),
            today,
            "no shadow knob on a flat look"
        );
        set_look_knobs(
            &ctx,
            LookKnobs {
                glass_base: false,
                ..knobs
            },
        );
        assert_eq!(popover_shadow_for(&glass), today);
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn take_more_reads_the_key_rows_writes() {
        let ctx = egui::Context::default();
        let menu_id = Id::new(("bevy_ui_kit::menu", "m"));
        ctx.data_mut(|d| d.insert_temp(menu_id.with("more"), 2usize));
        assert_eq!(take_more(&ctx, "m"), Some(2));
        assert_eq!(take_more(&ctx, "m"), None, "taken once");
    }
}
