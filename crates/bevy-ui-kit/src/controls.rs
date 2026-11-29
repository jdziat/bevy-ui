//! The control design system: ONE table of metrics and ONE set of primitives that every control goes through.
//!
//! The owner's rule: a search field, a status pill, a "New agent" button and a data view's sort and refresh glyphs were drawn five different
//! ways, with their own heights, paddings, icon sizes, label weights and radii. They are now all read from here. The reference is the
//! Liquid Glass capsule cluster of the title bar (search, more, share, new: thin outline icons evenly spaced in one translucent capsule).
//!
//! The table (`metrics`), per look family and `Size`:
//!
//! * **Capsule family** (the macOS skin, glass and plain): Compact 22, Regular 28, Large 32 high; every control is a capsule (radius is half
//!   the height); the icon's INK is 12, 15 and 15 px (one size per `Size`); icon-to-label ink gap 7; padding to the ink 10, 16 and 16; labels
//!   are the body size in the regular weight (nothing in a control is bold); the gap between controls is 8.
//! * **Native family** (Windows, GNOME, KDE): the skin's own control height and radius, the same ink sizes and the same ink ramp.
//!
//! The primitives: `icon_button` (round in the capsule family), `text_button` and `prominent_button` (kit `Button`s at the table's size),
//! `cluster_bar` (a capsule holding N icon buttons, equally spaced, no dividers), `status_pill` metrics (`pill`), `chip_metrics`, the
//! search and text fields (`field.rs` reads `field_radius`, `field_h`) and the three-step ink ramp (`ink`). `button.rs`, `field.rs`, `chip.rs`
//! and the data view take their numbers from `metrics`; a test (`tests/controls_enforced.rs`) keeps new code from painting its own.

use crate::button::{self, Badge, ControlSize};
use crate::egui::{self, Color32, CornerRadius, Pos2, Rect, Response, Sense, Ui, Vec2};
use crate::icons::{self, Icon};
use bevy_ui_core::tokens::{Rgb, Tokens};

/// The three sizes of a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Size {
    /// Inside rows and dense toolbars.
    Compact,
    /// The standard control: footers, panels, data view toolbars.
    Regular,
    /// The title bar's capsules and the status pill.
    Large,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Compact, Size::Regular, Size::Large];

    pub const fn label(self) -> &'static str {
        match self {
            Size::Compact => "Compact",
            Size::Regular => "Regular",
            Size::Large => "Large",
        }
    }

    /// The `Button` size that draws this one (`Button` has two: Compact is its Regular, Regular is its Large; its heights are the
    /// table's). `Size::Large` (32) is drawn by `cluster_bar` and `pill`, not by `Button`.
    pub const fn button_size(self) -> ControlSize {
        match self {
            Size::Compact => ControlSize::Regular,
            Size::Regular | Size::Large => ControlSize::Large,
        }
    }
}

/// The heights of the capsule family at text scale 1.
pub const COMPACT_H: f32 = 22.0;
pub const REGULAR_H: f32 = 28.0;
pub const LARGE_H: f32 = 32.0;
/// The width of one cell of a cluster at each size (the title bar's cells are 36 wide at 32 high).
pub const COMPACT_CELL_W: f32 = 24.0;
pub const REGULAR_CELL_W: f32 = 28.0;
pub const LARGE_CELL_W: f32 = 36.0;
/// The ink of an icon in a control, in px at scale 1: one per size.
pub const COMPACT_INK: f32 = 12.0;
pub const REGULAR_INK: f32 = 15.0;
pub const LARGE_INK: f32 = 15.0;
/// The padding of a Large (and Regular) capsule control to its first ink.
pub const LARGE_PAD_X: f32 = 16.0;
/// The gap between the inks of an icon (or a status dot) and the label beside it.
pub const ICON_GAP: f32 = 7.0;
/// The gap between two controls in a row.
pub const CONTROL_GAP: f32 = 8.0;

/// How a control's corners are cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RadiusRule {
    /// Half the height.
    Capsule,
    /// A fixed radius in px (the skin's `control_radius`).
    Fixed(f32),
}

impl RadiusRule {
    pub fn of(self, height: f32) -> f32 {
        match self {
            RadiusRule::Capsule => (height / 2.0).round(),
            RadiusRule::Fixed(r) => r.min(height / 2.0),
        }
    }
}

/// One row of the table, at the text scale of the context.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlMetrics {
    pub size: Size,
    pub height: f32,
    /// Padding from the edge to the first or last ink.
    pub pad_x: f32,
    /// The ink of an icon (its longer side).
    pub ink: f32,
    /// The ink gap between an icon (or dot) and the label.
    pub icon_gap: f32,
    /// The label's font size in px.
    pub label_px: f32,
    /// Every label is the regular weight: no control is bold.
    pub label_semibold: bool,
    pub radius: RadiusRule,
    /// The width of one cell in a cluster.
    pub cell_w: f32,
    /// The gap between two controls in a row.
    pub gap: f32,
}

impl ControlMetrics {
    /// The corner radius at this control's height.
    pub fn corner(&self) -> f32 {
        self.radius.of(self.height)
    }

    pub fn corner_radius(&self) -> CornerRadius {
        CornerRadius::same(self.corner().round().clamp(0.0, 255.0) as u8)
    }
}

/// True for the capsule family: the macOS skin in every look (glass, plain Dark and Light, High contrast).
pub fn is_capsule(ctx: &egui::Context) -> bool {
    crate::theme::is_macos_skin(ctx)
}

/// The metrics of `size` on `ctx` at its text scale. In the capsule family they are the table above; in the native skins the heights,
/// padding and radius are the skin's own, and the ink, gap and label are the table's.
pub fn metrics(ctx: &egui::Context, size: Size) -> ControlMetrics {
    let k = crate::theme::text_scale(ctx);
    let body = crate::theme::sizes(ctx).body;
    let capsule = is_capsule(ctx);
    let (base_h, ink, cell_w, pad) = match size {
        Size::Compact => (COMPACT_H, COMPACT_INK, COMPACT_CELL_W, 10.0),
        Size::Regular => (REGULAR_H, REGULAR_INK, REGULAR_CELL_W, 16.0),
        Size::Large => (LARGE_H, LARGE_INK, LARGE_CELL_W, 16.0),
    };
    let height = if capsule {
        // Whole device pixels, at the text scale, never under the 24 px target for a hit (the drawn shape may be smaller).
        crate::icons::snap(ctx, base_h * k)
    } else {
        // The skin's own height: its control height for Compact and Regular, its Large for Large.
        let b = button::size_base(
            ctx,
            if size == Size::Compact {
                ControlSize::Regular
            } else {
                ControlSize::Large
            },
        );
        crate::icons::snap(ctx, b * k)
    };
    let pad_x = if capsule {
        pad
    } else {
        button::text_button_width_for(ctx, 0.0, false, size.button_size()) / 2.0
    };
    ControlMetrics {
        size,
        height,
        pad_x,
        ink: ink * k.max(1.0).min(k),
        icon_gap: ICON_GAP,
        label_px: body,
        label_semibold: false,
        radius: if capsule {
            RadiusRule::Capsule
        } else {
            RadiusRule::Fixed(crate::theme::control_radius(ctx))
        },
        cell_w: crate::icons::snap(ctx, cell_w * k),
        gap: CONTROL_GAP,
    }
}

/// The height of the row a toolbar or footer of controls of `size` sits in, with the 44 px touch target honoured when `touch`.
pub fn row_height(ctx: &egui::Context, size: Size, touch: bool) -> f32 {
    let h = metrics(ctx, size).height.max(button::MIN_TARGET);
    if touch {
        h.max(button::TOUCH_TARGET)
    } else {
        h
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The ink ramp
// ---------------------------------------------------------------------------------------------------------------------

/// The three inks of a control's content: icon and label share one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InkRole {
    /// A control the pointer is on, or a selected one: the theme's text.
    Primary,
    /// A control at rest: the secondary text (what the reference's cluster icons are).
    Secondary,
    /// A control that does nothing now.
    Disabled,
}

/// The ink of `role` on `ground`: from the tokens (text, the dim text raised to 4.5:1, the disabled mix at 3:1).
pub fn ink(t: &Tokens, role: InkRole, ground: Rgb) -> Rgb {
    match role {
        InkRole::Primary => t.text,
        InkRole::Secondary => {
            if bevy_ui_core::tokens::contrast(t.text_dim, ground) >= 4.5 {
                t.text_dim
            } else {
                t.text
            }
        }
        InkRole::Disabled => {
            let mut a = 0.40;
            while a < 1.0
                && bevy_ui_core::tokens::contrast(button::lerp(ground, t.text, a), ground) < 3.0
            {
                a += 0.05;
            }
            button::lerp(ground, t.text, a)
        }
    }
}

/// `ink` as a colour.
pub fn ink_color(t: &Tokens, role: InkRole, ground: Rgb) -> Color32 {
    let [r, g, b] = ink(t, role, ground);
    Color32::from_rgb(r, g, b)
}

// ---------------------------------------------------------------------------------------------------------------------
// Primitives
// ---------------------------------------------------------------------------------------------------------------------

/// What an icon button is: its glyph, its accessible name, its tooltip and its state.
#[derive(Clone, Copy)]
pub struct IconSpec<'a> {
    pub icon: Icon,
    pub name: &'a str,
    pub hint: Option<&'a str>,
    pub enabled: bool,
    pub busy: bool,
    pub badge: Option<Badge>,
}

impl<'a> IconSpec<'a> {
    pub fn new(icon: Icon, name: &'a str) -> Self {
        IconSpec {
            icon,
            name,
            hint: None,
            enabled: true,
            busy: false,
            badge: None,
        }
    }
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn busy(mut self, on: bool) -> Self {
        self.busy = on;
        self
    }
    pub fn badge(mut self, b: Badge) -> Self {
        self.badge = Some(b);
        self
    }
}

/// An icon button of `size` in `rect` (the hit rect): round in the capsule family, the skin's radius elsewhere; hover and pressed are
/// the ghost fills of the tokens; the kit's focus ring; the icon's ink is the table's. Named for AccessKit; a busy one shows the kit's
/// spinner in the icon's place.
pub fn icon_button(
    ui: &mut Ui,
    t: &Tokens,
    rect: Rect,
    id: egui::Id,
    size: Size,
    spec: IconSpec,
    motion: button::Motion,
) -> Response {
    let m = metrics(ui.ctx(), size);
    let resp = ui.interact(
        rect,
        id,
        if spec.enabled && !spec.busy {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let d = m.height.min(rect.width()).min(rect.height());
    let shape = Rect::from_center_size(rect.center(), Vec2::splat(d));
    let corner = if is_capsule(ui.ctx()) {
        CornerRadius::same(capsule_u8(d))
    } else {
        CornerRadius::same(
            RadiusRule::Fixed(crate::theme::control_radius(ui.ctx()))
                .of(d)
                .round() as u8,
        )
    };
    let state = if !spec.enabled {
        button::State::Disabled
    } else if resp.is_pointer_button_down_on() {
        button::State::Pressed
    } else if resp.hovered() {
        button::State::Hover
    } else {
        button::State::Rest
    };
    paint_ghost_fill(ui.painter(), t, shape, corner, state);
    let ground = t.panel_top;
    let role = match state {
        button::State::Disabled => InkRole::Disabled,
        button::State::Hover | button::State::Pressed => InkRole::Primary,
        _ => InkRole::Secondary,
    };
    let col = ink_color(t, role, ground);
    if spec.busy {
        button::paint_busy(
            ui,
            shape.center(),
            [col.r(), col.g(), col.b()],
            motion,
            m.ink * 0.36,
        );
    } else {
        icons::paint_fixed(
            ui.painter(),
            spec.icon,
            shape.center(),
            icons::em_for_ink(spec.icon, m.ink),
            col,
        );
    }
    if let Some(b) = spec.badge {
        button::paint_badge(ui, shape, b, t);
    }
    if resp.has_focus() {
        button::paint_ring_on(ui.painter(), shape, t, corner);
    }
    button::record_control_r(ui.ctx(), "icon-button", shape, f32::from(corner.nw));
    crate::a11y::control(
        ui.ctx(),
        id,
        rect,
        egui::accesskit::Role::Button,
        spec.name,
        spec.enabled,
        spec.busy,
        |n| {
            if let Some(h) = spec.hint {
                n.set_description(h);
            }
        },
    );
    match spec.hint {
        Some(h) => resp.on_hover_text(h),
        None => resp,
    }
}

/// The corner of a capsule `height` high, as the `u8` egui takes.
pub fn capsule_u8(height: f32) -> u8 {
    button::capsule_radius(height)
}

/// The ghost fill of a control that has no surface at rest: nothing at rest, the hover step, the pressed step (the tokens', one set for
/// every icon button, cluster cell and toolbar glyph).
pub fn paint_ghost_fill(
    p: &egui::Painter,
    t: &Tokens,
    shape: Rect,
    corner: CornerRadius,
    state: button::State,
) {
    match state {
        button::State::Hover => {
            if t.macos_glass || t.glass_material {
                p.rect_filled(
                    shape,
                    corner,
                    button::render_layer(button::glass_field_layer(t), t.panel_top),
                );
            } else {
                p.rect_filled(shape, corner, rgb(t.hover));
            }
        }
        button::State::Pressed => {
            let (c, a) = if t.macos_glass || t.glass_material {
                button::glass_field_layer(t)
            } else {
                (t.segment, 1.0)
            };
            p.rect_filled(
                shape,
                corner,
                button::render_layer((c, (a + 0.06).min(1.0)), t.panel_top),
            );
        }
        _ => {}
    }
}

fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// One cell of a cluster.
#[derive(Clone, Copy)]
pub struct ClusterCell<'a> {
    pub id: egui::Id,
    pub spec: IconSpec<'a>,
}

/// A cluster bar: ONE capsule (the glass Secondary layer, the 1 px light edge, the soft top rim; the raised solid fill and the hairline
/// in the plain looks) holding `cells` icon buttons side by side with equal spacing and no dividers, exactly the title bar's capsule of
/// search, more, share and new. The bar is `size` high and `cells.len() * cell_w` wide, placed with its top-left at `at`. Returns the bar's
/// rect and each cell's response.
pub fn cluster_bar(
    ui: &mut Ui,
    t: &Tokens,
    at: Pos2,
    size: Size,
    cells: &[ClusterCell],
    motion: button::Motion,
) -> (Rect, Vec<Response>) {
    let m = metrics(ui.ctx(), size);
    let bar = Rect::from_min_size(at, Vec2::new(m.cell_w * cells.len() as f32, m.height));
    button::paint_cluster(ui.painter(), bar, t);
    let mut out = Vec::new();
    for (i, c) in cells.iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(bar.min.x + i as f32 * m.cell_w, bar.min.y),
            Vec2::new(m.cell_w, m.height),
        );
        // The hover and pressed fill is a circle one px inside the capsule's height, centred on the cell (a cell is wider than tall).
        out.push(icon_button(ui, t, cell, c.id, size, c.spec, motion));
    }
    (bar, out)
}

/// The metrics of a status pill: the Large capsule height, padding to the dot of the table, the dot, the table's gap and the body label
/// in the regular weight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PillMetrics {
    pub height: f32,
    pub pad_x: f32,
    pub dot: f32,
    pub gap: f32,
    pub label_px: f32,
}

/// The status pill's metrics on `ctx`: the same height as the title bar's cluster, the same padding as a Large control.
pub fn pill(ctx: &egui::Context) -> PillMetrics {
    let m = metrics(ctx, Size::Large);
    PillMetrics {
        height: m.height,
        pad_x: m.pad_x,
        dot: 8.0,
        gap: m.icon_gap,
        label_px: m.label_px,
    }
}

/// The metrics of a removable chip (a filter chip in the data view): the Compact capsule, the table's padding and label.
pub fn chip_metrics(ctx: &egui::Context) -> ControlMetrics {
    metrics(ctx, Size::Compact)
}

/// The height of a search or text field of `size`: the control's own, so a field and the buttons beside it are one height.
pub fn field_h(ctx: &egui::Context, size: Size) -> f32 {
    metrics(ctx, size).height
}

/// The corner radius of a field: a capsule in the capsule family (so a search field matches the cluster beside it), the skin's own
/// elsewhere.
pub fn field_radius(ctx: &egui::Context, height: f32, search: bool) -> Option<CornerRadius> {
    // A search field is always a capsule here; a text field becomes one at the Large size (34 high), while the Regular 28 high field of a
    // form row keeps the 8 px radius the form rows are laid out for.
    (is_capsule(ctx) && (search || height >= crate::button::LARGE_H - 0.5))
        .then(|| CornerRadius::same(capsule_u8(height)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_core::skin::Skin;
    use bevy_ui_core::tokens::{Theme, Tokens};

    fn ctx_for(skin: Skin, theme: Theme) -> (egui::Context, Tokens) {
        let t = Tokens::for_look(theme, false, skin);
        let ctx = egui::Context::default();
        crate::theme::install_look_fonts(&ctx, skin, t.macos_glass);
        crate::theme::apply(&ctx, &t, &skin.metrics(), 1.0, true);
        (ctx, t)
    }

    #[test]
    fn the_capsule_family_is_one_table() {
        for theme in [
            Theme::LiquidGlassDark,
            Theme::LiquidGlassLight,
            Theme::Dark,
            Theme::Light,
        ] {
            let (ctx, _) = ctx_for(Skin::MacOs, theme);
            let [c, r, l] = Size::ALL.map(|s| metrics(&ctx, s));
            assert!(is_capsule(&ctx), "{theme:?}");
            assert_eq!(
                (c.height, r.height, l.height),
                (22.0, 28.0, 32.0),
                "{theme:?}"
            );
            assert_eq!((c.ink, r.ink, l.ink), (12.0, 15.0, 15.0));
            for m in [c, r, l] {
                assert_eq!(m.radius, RadiusRule::Capsule);
                assert!(!m.label_semibold, "no control label is bold");
                assert_eq!(m.icon_gap, 7.0);
                assert_eq!(m.gap, 8.0);
            }
            assert_eq!(
                pill(&ctx).height,
                l.height,
                "the status pill is as tall as the title bar's cluster"
            );
        }
    }

    #[test]
    fn a_native_skin_keeps_its_own_height_and_radius_but_the_same_ink() {
        for skin in [Skin::Gnome, Skin::Windows, Skin::Kde] {
            let (ctx, _) = ctx_for(skin, Theme::Dark);
            let r = metrics(&ctx, Size::Regular);
            assert!(matches!(r.radius, RadiusRule::Fixed(_)), "{skin:?}");
            assert_eq!(r.ink, REGULAR_INK);
            assert!(r.height >= 24.0, "{skin:?}: {}", r.height);
        }
    }

    #[test]
    fn the_ink_ramp_reads_on_every_ground() {
        for skin in [Skin::MacOs, Skin::Gnome, Skin::Windows, Skin::Kde] {
            for theme in [Theme::Dark, Theme::Light, Theme::LiquidGlassDark] {
                let (_, t) = ctx_for(skin, theme);
                for ground in [t.panel_top, t.card, t.dune] {
                    let c = |r| bevy_ui_core::tokens::contrast(ink(&t, r, ground), ground);
                    assert!(c(InkRole::Primary) >= 4.5, "{skin:?} {theme:?}");
                    assert!(c(InkRole::Secondary) >= 4.5, "{skin:?} {theme:?}");
                    assert!(c(InkRole::Disabled) >= 3.0, "{skin:?} {theme:?}");
                }
            }
        }
    }

    #[test]
    fn a_capsule_radius_is_half_the_height() {
        for h in [22.0f32, 28.0, 32.0, 36.0, 45.0] {
            assert_eq!(RadiusRule::Capsule.of(h), (h / 2.0).round());
        }
    }
}
