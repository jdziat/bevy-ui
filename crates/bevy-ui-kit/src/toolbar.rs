//! The window toolbar of a native app: a bar holding, left to right, round icon buttons, a title, a centred status pill, a picker,
//! and a group of actions that fits itself to the room it has.
//!
//! What makes it a toolbar and not a row of buttons:
//! - it is the title bar: an empty part of it drags the window and a double click maximises it (read `Output::drag_started` and
//!   `double_clicked`; the plugin's `chrome::toolbar` forwards them), and it keeps room for the skin's window controls;
//! - it fits itself: when the actions do not fit with their labels they lose the labels, and when they do not fit as icons the last
//!   ones move into an overflow menu (`plan`, pure and tested); the status pill is left out before anything collides;
//! - items have states: enabled, checked (a toggle), a badge, a tooltip;
//! - it has two styles: capsules (the macOS look: round buttons, a grouped action capsule, title and status pills) and flat (plain
//!   buttons and text on the bar, the look of Windows, GNOME and KDE title bars). `Style::for_look` picks the one that belongs.

use crate::button::{Badge, Button, Kind, Motion, State};
use crate::egui::{self, Align, Layout, Pos2, Rect, Sense, Ui, Vec2};
use crate::icons::Icon;
use crate::menu::{Item as MenuItem, Menu, Outcome as MenuOutcome};
use crate::pane::rgb;
use bevy_ui_core::tokens::{Rgb, Tokens};

/// The height of the toolbar row: a Large control (34) with 5 px above and below.
/// The corner of a flat toolbar item's hover and pressed fill.
pub const FLAT_RADIUS: f32 = 6.0;
/// The height of the bar.
pub const HEIGHT: f32 = 44.0;
/// The room kept at the left for the system traffic lights when the title bar is the toolbar (macOS, native frame).
pub const LIGHTS_W: f32 = 78.0;
/// Between the bar's edge and its first and last control.
pub const EDGE_PAD: f32 = 12.0;
/// Between two clusters of the bar.
pub const CLUSTER_GAP: f32 = 12.0;
/// The width of the overflow button.
pub const OVERFLOW_W: f32 = 34.0;

/// How the bar is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Style {
    /// Round icon buttons, a grouped action capsule, title and status pills (the macOS look).
    #[default]
    Capsules,
    /// Plain buttons and text on the bar (Windows, GNOME and KDE title bars).
    Flat,
}

impl Style {
    /// The style that belongs to a look: capsules in the macOS family, flat elsewhere.
    pub fn for_look(t: &Tokens) -> Style {
        if t.is_macos_family() {
            Style::Capsules
        } else {
            Style::Flat
        }
    }
}

/// When the action buttons show their labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Labels {
    /// Always; the actions that do not fit go to the overflow menu.
    Always,
    /// When they all fit; otherwise icons only, and the overflow menu after that.
    #[default]
    Auto,
    /// Icons only.
    Never,
}

/// One control of the toolbar.
pub struct Item<'a> {
    pub icon: Option<Icon>,
    pub label: &'a str,
    /// What a screen reader says (required: an icon alone has no text).
    pub name: &'a str,
    pub enabled: bool,
    /// A toggle that is on: drawn with a fill, and announced as selected.
    pub checked: bool,
    pub badge: Option<usize>,
    pub tooltip: Option<&'a str>,
}

impl<'a> Item<'a> {
    pub fn icon(icon: Icon, name: &'a str) -> Self {
        Self {
            icon: Some(icon),
            label: "",
            name,
            enabled: true,
            checked: false,
            badge: None,
            tooltip: Some(name),
        }
    }
    pub fn action(icon: Icon, label: &'a str) -> Self {
        Self {
            icon: Some(icon),
            label,
            name: label,
            enabled: true,
            checked: false,
            badge: None,
            tooltip: None,
        }
    }
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }
    pub fn badge(mut self, count: usize) -> Self {
        self.badge = (count > 0).then_some(count);
        self
    }
    pub fn tooltip(mut self, text: &'a str) -> Self {
        self.tooltip = Some(text);
        self
    }
}

// ---- the plan: what shows, what loses its label, what goes to the menu -----------------------------------------------------------

/// How a group of actions is shown in the room it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The visible actions carry their labels.
    pub labels: bool,
    /// How many actions are visible, from the first.
    pub visible: usize,
    /// The rest are in the overflow menu (and its button takes room).
    pub overflow: bool,
}

fn run(widths: &[f32], n: usize, gap: f32) -> f32 {
    widths[..n].iter().sum::<f32>() + gap * n.saturating_sub(1) as f32
}

/// Decide how `labeled` and `icon_only` (the width of each action with and without its label) fit in `room`, `gap` apart, with an
/// overflow button of `overflow_w` when some are left out.
///
/// - `Always`: labels stay; as many actions as fit are shown, the rest overflow.
/// - `Never`: icons only; same.
/// - `Auto`: everything with labels if it fits; else everything as icons if it fits; else icons for as many as fit, the rest overflow.
pub fn plan(
    labeled: &[f32],
    icon_only: &[f32],
    gap: f32,
    overflow_w: f32,
    room: f32,
    labels: Labels,
) -> Plan {
    let n = labeled.len().min(icon_only.len());
    let fit_count = |w: &[f32]| -> usize {
        // The most actions k such that they and, when k < n, the overflow button fit.
        (0..=n)
            .rev()
            .find(|k| {
                let extra = if *k < n {
                    overflow_w + if *k > 0 { gap } else { 0.0 }
                } else {
                    0.0
                };
                run(w, *k, gap) + extra <= room + 1e-3
            })
            .unwrap_or(0)
    };
    let all_fit = |w: &[f32]| run(w, n, gap) <= room + 1e-3;
    let make = |labels: bool, w: &[f32]| {
        let visible = fit_count(w);
        Plan {
            labels,
            visible,
            overflow: visible < n,
        }
    };
    match labels {
        Labels::Always => make(true, labeled),
        Labels::Never => make(false, icon_only),
        Labels::Auto => {
            if all_fit(labeled) {
                make(true, labeled)
            } else {
                make(false, icon_only)
            }
        }
    }
}

// ---- the widget ------------------------------------------------------------------------------------------------------------------

/// What happened this frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    /// The `name` of the control pressed (or chosen from the overflow menu), if any.
    pub pressed: Option<String>,
    /// A press on the bar itself (not on a control) has started to drag: the host should start moving the window.
    pub drag_started: bool,
    /// A double click on the bar itself: the host should maximise or restore the window.
    pub double_clicked: bool,
    /// The bar's rect.
    pub bar: Rect,
    /// How the actions were laid out.
    pub plan: Option<Plan>,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            pressed: None,
            drag_started: false,
            double_clicked: false,
            bar: Rect::NOTHING,
            plan: None,
        }
    }
}

/// The content of one toolbar.
pub struct Toolbar<'a> {
    pub id: &'a str,
    pub style: Style,
    pub labels: Labels,
    /// Round icon buttons at the left (after the traffic lights).
    pub leading: Vec<Item<'a>>,
    /// The title: a capsule of text in the capsule style, plain text in the flat one, with an optional action icon.
    pub title: Option<(&'a str, Option<Icon>)>,
    /// The status text, centred on the window; left out when it would not fit.
    pub status: Option<&'a str>,
    /// A picker left of the actions: a tinted mark, a label and a chevron ("Zed").
    pub picker: Option<(&'a str, Rgb)>,
    /// The actions at the right.
    pub trailing: Vec<Item<'a>>,
    /// Room kept at the left and at the right for the window's own controls (the skin's lights or caption buttons).
    pub reserve: (f32, f32),
}

impl<'a> Toolbar<'a> {
    pub fn new(id: &'a str) -> Self {
        Self {
            id,
            style: Style::Capsules,
            labels: Labels::Auto,
            leading: Vec::new(),
            title: None,
            status: None,
            picker: None,
            trailing: Vec::new(),
            reserve: (0.0, 0.0),
        }
    }
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
    pub fn labels(mut self, labels: Labels) -> Self {
        self.labels = labels;
        self
    }
    pub fn leading(mut self, items: Vec<Item<'a>>) -> Self {
        self.leading = items;
        self
    }
    pub fn title(mut self, text: &'a str, action: Option<Icon>) -> Self {
        self.title = Some((text, action));
        self
    }
    pub fn status(mut self, text: &'a str) -> Self {
        self.status = Some(text);
        self
    }
    pub fn picker(mut self, label: &'a str, tint: Rgb) -> Self {
        self.picker = Some((label, tint));
        self
    }
    pub fn trailing(mut self, items: Vec<Item<'a>>) -> Self {
        self.trailing = items;
        self
    }
    /// Keep `left` and `right` px free of controls (the window's own buttons are drawn there).
    pub fn reserve(mut self, left: f32, right: f32) -> Self {
        self.reserve = (left, right);
        self
    }
    /// Leave room at the left for the system traffic lights.
    pub fn lights_room(self, on: bool) -> Self {
        let r = self.reserve;
        self.reserve(if on { LIGHTS_W } else { 0.0 }, r.1)
    }

    fn capsules(&self) -> bool {
        self.style == Style::Capsules
    }

    /// Draw the toolbar into `ui` (its width is the window's).
    pub fn show(self, ui: &mut Ui, t: &Tokens, motion: Motion) -> Output {
        let ctx = ui.ctx().clone();
        let full = ui.available_rect_before_wrap();
        let bar = Rect::from_min_size(full.min, Vec2::new(full.width(), HEIGHT));
        ui.allocate_rect(bar, Sense::hover());
        let mut out = Output {
            bar,
            ..Output::default()
        };
        // The bar itself drags the window. It is added first, so every control drawn after it wins the pointer over it.
        let drag = ui.interact(
            bar,
            egui::Id::new(("bevy-ui-toolbar-drag", self.id)),
            Sense::click_and_drag(),
        );
        let bar_drag = drag.drag_started();
        crate::pane::set_node(
            &ctx,
            egui::Id::new(("bevy-ui-toolbar", self.id)),
            bar,
            false,
            egui::accesskit::Role::Toolbar,
            "Toolbar",
            |_| {},
        );

        // The rect of every control drawn: a press on one of them is the control's, not the bar's.
        let mut blocks: Vec<Rect> = Vec::new();
        // The left cluster.
        let left_x = bar.left() + EDGE_PAD + self.reserve.0;
        let mut inner = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    Pos2::new(left_x, bar.top()),
                    Pos2::new(bar.right(), bar.bottom()),
                ))
                .layout(Layout::left_to_right(Align::Center)),
        );
        inner.spacing_mut().item_spacing.x = 8.0;
        for it in &self.leading {
            if self.button(&mut inner, t, motion, it, Slot::Leading, true, &mut blocks) {
                out.pressed = Some(it.name.to_string());
            }
        }
        if let Some((text, action)) = self.title {
            if title(&mut inner, t, text, action, self.capsules(), &mut blocks) {
                out.pressed = Some(text.to_string());
            }
        }
        let left_end = inner.min_rect().right().max(left_x);

        // The right cluster: its room is what the left one leaves.
        let right_edge = bar.right() - EDGE_PAD - self.reserve.1;
        let mut avail = (right_edge - left_end - CLUSTER_GAP).max(0.0);
        let mut show_picker = false;
        if let Some((label, _)) = self.picker {
            let pw = picker_width(&ctx, label, self.capsules());
            if pw + CLUSTER_GAP <= avail {
                show_picker = true;
                avail -= pw + CLUSTER_GAP;
            }
        }
        let pad = if self.capsules() { 12.0 } else { 0.0 };
        let labeled: Vec<f32> = self
            .trailing
            .iter()
            .map(|i| item_width(&ctx, i, true))
            .collect();
        let icons: Vec<f32> = self
            .trailing
            .iter()
            .map(|i| item_width(&ctx, i, false))
            .collect();
        let gap = if self.capsules() { 2.0 } else { 4.0 };
        let plan = plan(
            &labeled,
            &icons,
            gap,
            OVERFLOW_W,
            (avail - pad).max(0.0),
            self.labels,
        );
        out.plan = Some(plan);

        let bg = ui.painter().add(egui::Shape::Noop);
        let mut right = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    Pos2::new(left_end, bar.top()),
                    Pos2::new(right_edge, bar.bottom()),
                ))
                .layout(Layout::right_to_left(Align::Center)),
        );
        right.spacing_mut().item_spacing.x = gap;
        let overflow_id = egui::Id::new(("bevy-ui-toolbar-overflow", self.id));
        let mut overflow_btn: Option<Rect> = None;
        if plan.overflow {
            let b = Button::icon_only_glyph(Kind::Ghost, Icon::Dots, "More actions")
                .large()
                .id_salt((self.id, "more"))
                .show(&mut right, t, motion)
                .on_hover_text("More actions");
            overflow_btn = Some(b.rect);
            blocks.push(b.rect);
            if b.clicked() {
                let open: bool = ctx.data(|d| d.get_temp(overflow_id)).unwrap_or(false);
                ctx.data_mut(|d| d.insert_temp(overflow_id, !open));
            }
        }
        for it in self.trailing[..plan.visible].iter().rev() {
            if self.button(
                &mut right,
                t,
                motion,
                it,
                Slot::Trailing,
                plan.labels,
                &mut blocks,
            ) {
                out.pressed = Some(it.name.to_string());
            }
        }
        if !self.trailing.is_empty() && self.capsules() {
            let used = right.min_rect();
            let cap = Rect::from_center_size(
                used.center(),
                Vec2::new(used.width() + 12.0, HEIGHT - 12.0),
            );
            ui.painter().set(
                bg,
                egui::Shape::rect_filled(cap, cap.height() / 2.0, rgb(capsule_fill(t))),
            );
            crate::glass::rim(ui.painter(), cap, cap.height() / 2.0, t);
        }
        if show_picker {
            if let Some((label, tint)) = self.picker {
                right.add_space(CLUSTER_GAP);
                if picker(&mut right, t, label, tint, self.capsules(), &mut blocks) {
                    out.pressed = Some(label.to_string());
                }
            }
        }

        // The overflow menu: the actions that did not fit, opened from the button.
        if let Some(btn) = overflow_btn {
            let open: bool = ctx.data(|d| d.get_temp(overflow_id)).unwrap_or(false);
            if open {
                let hidden = &self.trailing[plan.visible..];
                let items: Vec<MenuItem> = hidden
                    .iter()
                    .map(|i| {
                        let mut m =
                            MenuItem::new(if i.label.is_empty() { i.name } else { i.label });
                        if !i.enabled {
                            m = m.disabled();
                        }
                        if i.checked {
                            m = m.checked(true);
                        }
                        m
                    })
                    .collect();
                let now = ctx.input(|i| i.time);
                match Menu::new(
                    (self.id, "overflow-menu"),
                    "More actions",
                    btn.left_bottom() + Vec2::new(0.0, 4.0),
                    items,
                )
                .show(&ctx, t, now)
                {
                    MenuOutcome::Chosen(i) => {
                        out.pressed = hidden.get(i).map(|h| h.name.to_string());
                        ctx.data_mut(|d| d.insert_temp(overflow_id, false));
                    }
                    MenuOutcome::Closed => ctx.data_mut(|d| d.insert_temp(overflow_id, false)),
                    MenuOutcome::Open => {}
                }
            }
        } else {
            ctx.data_mut(|d| d.insert_temp(overflow_id, false));
        }

        // The status sits on the window's centre, whatever is either side of it, and is left out when it would not fit between the
        // two clusters.
        let right_start = right.min_rect().left();
        if let Some(text) = self.status {
            let g = ui.painter().layout_no_wrap(
                text.to_string(),
                crate::theme::font_px(&ctx, bevy_ui_core::tokens::type_scale::CAPTION),
                rgb(t.text_dim),
            );
            let w = g.size().x + if self.capsules() { 28.0 } else { 0.0 };
            let r = Rect::from_center_size(bar.center(), Vec2::new(w, 26.0));
            if r.left() > left_end + 16.0 && r.right() < right_start - 16.0 {
                let p = ui.painter();
                if self.capsules() {
                    p.rect_filled(r, r.height() / 2.0, rgb(capsule_fill(t)));
                    crate::glass::rim(p, r, r.height() / 2.0, t);
                }
                let x = if self.capsules() {
                    r.left() + 14.0
                } else {
                    r.left()
                };
                p.galley(
                    Pos2::new(x, r.center().y - g.size().y / 2.0),
                    g,
                    rgb(t.text_dim),
                );
            }
        }
        // The bar's own gestures. A press belongs to the bar when it began on the bar, with no other layer on top (a menu, a dialog, a
        // floating handle: `layer_id_at` is None over a plain panel), and on no control. egui lets a drag-sensing widget behind a
        // click-only button take a drag that began on the button, so the controls are excluded here and not left to egui.
        let on_bar = |p: Pos2| {
            bar.contains(p)
                && ctx.layer_id_at(p).is_none_or(|l| l == ui.layer_id())
                && !blocks.iter().any(|r| r.contains(p))
        };
        let origin = ctx.input(|i| i.pointer.press_origin());
        out.drag_started = bar_drag && origin.is_some_and(on_bar);
        out.double_clicked = ctx.input(|i| {
            i.pointer
                .button_double_clicked(egui::PointerButton::Primary)
        }) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(on_bar);
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn button(
        &self,
        ui: &mut Ui,
        t: &Tokens,
        motion: Motion,
        it: &Item,
        slot: Slot,
        labeled: bool,
        blocks: &mut Vec<Rect>,
    ) -> bool {
        let kind = if it.checked {
            Kind::Secondary
        } else if slot == Slot::Leading && self.capsules() {
            Kind::Secondary
        } else {
            Kind::Ghost
        };
        let round = slot == Slot::Leading || !labeled || it.label.is_empty();
        let mut b = if round {
            let mut b = Button::icon_only_glyph(kind, it.icon.unwrap_or(Icon::Dots), it.name);
            if let Some(n) = it.badge {
                b = b.badge(Badge::Count(n));
            }
            b
        } else {
            let mut b = Button::new(kind, it.label).name(it.name);
            if let Some(i) = it.icon {
                b = b.glyph(i);
            }
            b
        };
        if !it.enabled {
            b = b.state(State::Disabled);
        }
        let resp = b.large().id_salt((self.id, it.name)).show(ui, t, motion);
        blocks.push(resp.rect);
        let resp = match it.tooltip {
            Some(tip) if round => resp.on_hover_text(tip),
            _ => resp,
        };
        resp.clicked() && it.enabled
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Slot {
    Leading,
    Trailing,
}

/// The width of an action with its label (`labeled`) or as an icon.
fn item_width(ctx: &egui::Context, it: &Item, labeled: bool) -> f32 {
    let size = crate::button::ControlSize::Large;
    if !labeled || it.label.is_empty() {
        return crate::button::control_h_for(ctx, size);
    }
    let font = crate::button::capsule_font(ctx, size);
    let label_w = ctx.fonts_mut(|f| {
        f.layout_no_wrap(it.label.to_string(), font, egui::Color32::WHITE)
            .size()
            .x
    });
    crate::button::text_button_width_for(ctx, label_w, it.icon.is_some(), size)
}

fn picker_width(ctx: &egui::Context, label: &str, capsule: bool) -> f32 {
    let font = crate::theme::semibold_font(ctx, crate::theme::sizes(ctx).body);
    let w = ctx.fonts_mut(|f| {
        f.layout_no_wrap(label.to_string(), font, egui::Color32::WHITE)
            .size()
            .x
    });
    let pad = if capsule { 12.0 } else { 4.0 };
    pad + 20.0 + 8.0 + w + 10.0 + 14.0 + pad
}

/// A picker: a tinted rounded mark, a label, and a chevron, in a capsule (or bare in the flat style). True when pressed.
fn picker(
    ui: &mut Ui,
    t: &Tokens,
    label: &str,
    tint: Rgb,
    capsule: bool,
    blocks: &mut Vec<Rect>,
) -> bool {
    let font = crate::theme::semibold_font(ui.ctx(), crate::theme::sizes(ui.ctx()).body);
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, rgb(t.text));
    let pad = if capsule { 12.0 } else { 4.0 };
    let size = Vec2::new(picker_width(ui.ctx(), label, capsule), HEIGHT - 12.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    blocks.push(rect);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let p = ui.painter();
    if capsule {
        let fill = if resp.hovered() {
            crate::button::lerp(capsule_fill(t), t.text, 0.06)
        } else {
            capsule_fill(t)
        };
        p.rect_filled(rect, rect.height() / 2.0, rgb(fill));
        crate::glass::rim(p, rect, rect.height() / 2.0, t);
    } else if resp.hovered() {
        p.rect_filled(rect, FLAT_RADIUS, rgb(t.hover));
    }
    let mark = Rect::from_center_size(
        Pos2::new(rect.left() + pad + 10.0, rect.center().y),
        Vec2::splat(20.0),
    );
    p.rect_filled(mark, MARK_RADIUS, rgb(tint));
    crate::icons::paint(p, Icon::Terminal, mark.center(), 14.0, egui::Color32::WHITE);
    p.galley(
        Pos2::new(mark.right() + 8.0, rect.center().y - g.size().y / 2.0),
        g.clone(),
        rgb(t.text),
    );
    crate::icons::paint(
        p,
        Icon::CaretDown,
        Pos2::new(rect.right() - pad - 8.0, rect.center().y),
        crate::icons::EM_SMALL,
        rgb(t.text_dim),
    );
    resp.clicked()
}

/// The corner of the picker's mark.
pub const MARK_RADIUS: f32 = 5.0;

/// The fill of a toolbar capsule: the pane colour one step toward the text, so it reads as a recessed group on the ground.
pub fn capsule_fill(t: &Tokens) -> Rgb {
    crate::button::lerp(t.card, t.text, 0.05)
}

/// The title: a capsule of text with an optional action icon (capsule style), or the text alone (flat style).
fn title(
    ui: &mut Ui,
    t: &Tokens,
    text: &str,
    action: Option<Icon>,
    capsule: bool,
    blocks: &mut Vec<Rect>,
) -> bool {
    let font = crate::theme::semibold_font(ui.ctx(), crate::theme::sizes(ui.ctx()).body);
    let g = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, rgb(t.text));
    let icon_w = if action.is_some() { 26.0 } else { 0.0 };
    let pad = if capsule { 14.0 } else { 4.0 };
    let size = Vec2::new(g.size().x + 2.0 * pad + icon_w, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    blocks.push(rect);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    let p = ui.painter();
    if capsule {
        let fill = if resp.hovered() {
            crate::button::lerp(capsule_fill(t), t.text, 0.06)
        } else {
            capsule_fill(t)
        };
        p.rect_filled(rect, size.y / 2.0, rgb(fill));
        crate::glass::rim(p, rect, size.y / 2.0, t);
    } else if resp.hovered() {
        p.rect_filled(rect, FLAT_RADIUS, rgb(t.hover));
    }
    p.galley(
        Pos2::new(rect.left() + pad, rect.center().y - g.size().y / 2.0),
        g,
        rgb(t.text),
    );
    if let Some(i) = action {
        crate::icons::paint(
            p,
            i,
            Pos2::new(rect.right() - pad - 3.0, rect.center().y),
            crate::icons::EM_SMALL,
            rgb(t.text_dim),
        );
    }
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_core::skin::Skin;
    use bevy_ui_core::tokens::Theme;

    // ---- the plan ----

    const LAB: [f32; 4] = [80.0, 84.0, 88.0, 76.0];
    const ICO: [f32; 4] = [34.0; 4];

    #[test]
    fn everything_with_labels_when_it_all_fits() {
        // 80 + 84 + 88 + 76 = 328, plus 3 gaps of 2.
        let p = plan(&LAB, &ICO, 2.0, 34.0, 334.0, Labels::Auto);
        assert_eq!(
            p,
            Plan {
                labels: true,
                visible: 4,
                overflow: false
            }
        );
    }

    #[test]
    fn auto_drops_the_labels_before_it_drops_an_action() {
        // Icons: 4 * 34 + 3 * 2 = 142 fits in 200 where the labelled 334 does not.
        let p = plan(&LAB, &ICO, 2.0, 34.0, 200.0, Labels::Auto);
        assert_eq!(
            p,
            Plan {
                labels: false,
                visible: 4,
                overflow: false
            }
        );
    }

    #[test]
    fn then_the_last_actions_go_to_the_overflow_menu_and_the_button_takes_room() {
        // 100 of room: k icons + (overflow 34 + gap 2) fit for k = 1 (34 + 2 + 34 = 70) and k = 2 (34+2+34+2+34 = 106 > 100): one.
        let p = plan(&LAB, &ICO, 2.0, 34.0, 100.0, Labels::Auto);
        assert_eq!(
            p,
            Plan {
                labels: false,
                visible: 1,
                overflow: true
            }
        );
        // With no room for even one beside the button, all of them overflow.
        let p = plan(&LAB, &ICO, 2.0, 34.0, 40.0, Labels::Auto);
        assert_eq!(
            p,
            Plan {
                labels: false,
                visible: 0,
                overflow: true
            }
        );
    }

    #[test]
    fn always_keeps_labels_and_never_keeps_none() {
        let always = plan(&LAB, &ICO, 2.0, 34.0, 200.0, Labels::Always);
        assert!(
            always.labels && always.overflow && always.visible < 4,
            "{always:?}"
        );
        let used = run(&LAB, always.visible, 2.0) + 36.0;
        assert!(used <= 200.0, "{used}");
        let never = plan(&LAB, &ICO, 2.0, 34.0, 400.0, Labels::Never);
        assert_eq!(
            never,
            Plan {
                labels: false,
                visible: 4,
                overflow: false
            }
        );
    }

    #[test]
    fn whatever_the_room_the_visible_actions_and_the_overflow_button_fit() {
        for mode in [Labels::Always, Labels::Auto, Labels::Never] {
            for room in 0..=360 {
                let room = room as f32;
                let p = plan(&LAB, &ICO, 2.0, 34.0, room, mode);
                let w = if p.labels { &LAB } else { &ICO };
                let extra = if p.overflow {
                    34.0 + if p.visible > 0 { 2.0 } else { 0.0 }
                } else {
                    0.0
                };
                let used = run(w, p.visible, 2.0) + extra;
                assert!(
                    used <= room + 0.01 || (p.visible == 0 && p.overflow && room < 34.0),
                    "{mode:?} room {room}: {p:?} uses {used}"
                );
                assert_eq!(p.overflow, p.visible < 4, "{mode:?} {room}");
            }
        }
    }

    #[test]
    fn no_actions_is_no_plan_to_make() {
        assert_eq!(
            plan(&[], &[], 2.0, 34.0, 100.0, Labels::Auto),
            Plan {
                labels: true,
                visible: 0,
                overflow: false
            }
        );
    }

    // ---- the widget ----

    fn full() -> Toolbar<'static> {
        Toolbar::new("tb")
            .leading(vec![
                Item::icon(Icon::Sidebar, "Toggle sidebar"),
                Item::icon(Icon::Bell, "Notifications").badge(3),
            ])
            .title("Claude Code", Some(Icon::Play))
            .status("20:53 - Open Command Palette")
            .trailing(vec![
                Item::action(Icon::Play, "Run"),
                Item::action(Icon::Terminal, "Build"),
                Item::action(Icon::Check, "Check").checked(true),
                Item::action(Icon::Gear, "Test").enabled(false),
            ])
    }

    struct Run {
        names: Vec<String>,
        out: Output,
        text: String,
    }

    fn run_with(
        skin: Skin,
        width: f32,
        style: Style,
        events: Vec<egui::Event>,
        tb: Toolbar<'static>,
    ) -> Run {
        let ctx = egui::Context::default();
        let t = Tokens::for_look(Theme::Dark, false, skin);
        crate::theme::install_look_fonts(&ctx, skin, false);
        crate::theme::apply(&ctx, &t, &skin.metrics(), 1.0, true);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        ctx.enable_accesskit();
        let mut out = Output::default();
        let mut tb = Some(tb.style(style));
        let o = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 120.0))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        out = tb.take().unwrap().show(ui, &t, Motion::REDUCED);
                    });
            },
        );
        let names = o
            .platform_output
            .accesskit_update
            .map(|u| {
                u.nodes
                    .iter()
                    .filter_map(|(_, n)| n.label().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let text = o
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::epaint::Shape::Text(tx) => Some(tx.galley.text().to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("|");
        Run { names, out, text }
    }

    #[test]
    fn every_control_is_named_for_a_screen_reader_in_every_skin_and_style() {
        for skin in Skin::all() {
            for style in [Style::Capsules, Style::Flat] {
                let r = run_with(skin, 1400.0, style, vec![], full());
                for want in [
                    "Toggle sidebar",
                    "Notifications",
                    "Claude Code",
                    "Run",
                    "Build",
                    "Check",
                    "Toolbar",
                ] {
                    assert!(
                        r.names.iter().any(|n| n == want),
                        "{skin:?} {style:?}: {want} named; have {:?}",
                        r.names
                    );
                }
            }
        }
    }

    #[test]
    fn as_the_bar_narrows_it_goes_from_labels_to_icons_to_an_overflow_button_and_never_back() {
        let widths: Vec<f32> = (0..=40).map(|i| 1600.0 - i as f32 * 30.0).collect();
        let stage = |w: f32| {
            let r = run_with(Skin::MacOs, w, Style::Capsules, vec![], full());
            let p = r.out.plan.unwrap();
            let named_more = r.names.iter().any(|n| n == "More actions");
            assert_eq!(
                named_more, p.overflow,
                "width {w}: the overflow button is there exactly when something overflowed"
            );
            if p.overflow {
                2
            } else if p.labels {
                0
            } else {
                1
            }
        };
        let stages: Vec<u8> = widths.iter().map(|w| stage(*w)).collect();
        assert!(
            stages.windows(2).all(|p| p[0] <= p[1]),
            "a narrower bar never shows more: {stages:?}"
        );
        for want in [0u8, 1, 2] {
            assert!(
                stages.contains(&want),
                "stage {want} (0 labels, 1 icons, 2 overflow) never happens: {stages:?}"
            );
        }
        let wide = run_with(Skin::MacOs, 1600.0, Style::Capsules, vec![], full());
        assert_eq!(
            wide.out.plan,
            Some(Plan {
                labels: true,
                visible: 4,
                overflow: false
            })
        );
    }

    #[test]
    fn the_status_is_left_out_when_it_would_not_fit_and_kept_when_it_does() {
        let wide = run_with(Skin::MacOs, 1500.0, Style::Capsules, vec![], full());
        assert!(wide.text.contains("Open Command Palette"), "{}", wide.text);
        let narrow = run_with(Skin::MacOs, 760.0, Style::Capsules, vec![], full());
        assert!(
            !narrow.text.contains("Open Command Palette"),
            "{}",
            narrow.text
        );
    }

    fn pointer(pos: Pos2) -> egui::Event {
        egui::Event::PointerMoved(pos)
    }
    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Frames of a drag from `from` to `to` on a bar at the top of a 900 wide window.
    fn drag_frames(from: Pos2, to: Pos2) -> Vec<Output> {
        let ctx = egui::Context::default();
        let t = Tokens::for_look(Theme::Dark, false, Skin::MacOs);
        crate::theme::install_look_fonts(&ctx, Skin::MacOs, false);
        crate::theme::apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, true);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let steps: Vec<Vec<egui::Event>> = vec![
            vec![pointer(from)],
            vec![button(from, true)],
            vec![pointer(from + (to - from) * 0.5)],
            vec![pointer(to)],
            vec![button(to, false)],
        ];
        let mut outs = Vec::new();
        for (i, ev) in steps.into_iter().enumerate() {
            let mut out = Output::default();
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 120.0))),
                    time: Some(1.0 + i as f64 * 0.05),
                    events: ev,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            out = full().show(ui, &t, Motion::REDUCED);
                        });
                },
            );
            outs.push(out);
        }
        outs
    }

    #[test]
    fn dragging_an_empty_part_of_the_bar_starts_a_window_drag() {
        // x = 350 on the bar is between the title and the actions: nothing is there (x = 520 is the Run button).
        let outs = drag_frames(Pos2::new(350.0, 22.0), Pos2::new(390.0, 60.0));
        assert!(
            outs.iter().any(|o| o.drag_started),
            "{:?}",
            outs.iter().map(|o| o.drag_started).collect::<Vec<_>>()
        );
    }

    #[test]
    fn dragging_that_starts_on_a_button_does_not_move_the_window() {
        // The first leading button is at the left, about x = 34: a drag that starts on it is the button's.
        let outs = drag_frames(Pos2::new(30.0, 22.0), Pos2::new(70.0, 60.0));
        assert!(
            !outs.iter().any(|o| o.drag_started),
            "a drag that began on a control moved the window"
        );
    }

    #[test]
    fn dragging_that_starts_on_an_action_does_not_move_the_window() {
        let outs = drag_frames(Pos2::new(520.0, 22.0), Pos2::new(560.0, 60.0));
        assert!(
            !outs.iter().any(|o| o.drag_started),
            "a drag that began on the Run button moved the window"
        );
    }

    #[test]
    fn a_double_click_on_the_bar_is_reported() {
        let ctx = egui::Context::default();
        let t = Tokens::for_look(Theme::Dark, false, Skin::MacOs);
        crate::theme::install_look_fonts(&ctx, Skin::MacOs, false);
        crate::theme::apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, true);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let at = Pos2::new(350.0, 22.0);
        let mut doubled = false;
        for (i, ev) in [
            vec![pointer(at)],
            vec![button(at, true)],
            vec![button(at, false)],
            vec![button(at, true)],
            vec![button(at, false)],
        ]
        .into_iter()
        .enumerate()
        {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 120.0))),
                    time: Some(1.0 + i as f64 * 0.05),
                    events: ev,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            doubled |= full().show(ui, &t, Motion::REDUCED).double_clicked;
                        });
                },
            );
        }
        assert!(doubled);
    }

    #[test]
    fn the_bar_is_the_toolbar_height_and_nothing_is_drawn_below_it() {
        for skin in Skin::all() {
            let r = run_with(
                skin,
                1000.0,
                Style::for_look(&Tokens::for_look(Theme::Dark, false, skin)),
                vec![],
                full(),
            );
            assert_eq!(r.out.bar.height(), HEIGHT, "{skin:?}");
        }
    }

    #[test]
    fn the_style_follows_the_look() {
        assert_eq!(
            Style::for_look(&Tokens::for_look(Theme::Dark, false, Skin::MacOs)),
            Style::Capsules
        );
        for skin in [Skin::Windows, Skin::Gnome, Skin::Kde] {
            assert_eq!(
                Style::for_look(&Tokens::for_look(Theme::Dark, false, skin)),
                Style::Flat,
                "{skin:?}"
            );
        }
    }
}
