//! The slide-over sheet: a modal panel on the right edge with a title, a close button and caller content. The same trap as the
//! dialog (page inert, Tab turns round, Escape and a press outside close, focus returns to the opener). It slides in over
//! `SLIDE_SECS`; under `reduced_motion` it appears in place on the first frame.

use crate::egui::{self, Id, Pos2, Rect, Sense, Vec2, accesskit};
use crate::focus_trap::{EguiTrap, support};
use bevy_ui_core::tokens::Tokens;

pub const SLIDE_SECS: f32 = 0.18;
pub const MAX_WIDTH: f32 = 420.0;

/// The sheet's width in `room` px: at most `MAX_WIDTH`, never wider than the room (the viewport less 32 px), at least 120.
pub fn overlay_width(room: f32) -> f32 {
    room.clamp(120.0, MAX_WIDTH)
}

/// The slide in of the glass panel (spec 11): 240 ms, eased out, from its edge. The scrim fades in over 200 ms.
pub const GLASS_SLIDE: crate::motion::Tween = crate::motion::Tween {
    secs: 0.24,
    ease: crate::motion::Ease::OutCubic,
};
/// The padding inside the glass panel, and the height of its header (spec 11: panel padding 16, section header 24).
pub const GLASS_PAD: f32 = 16.0;
pub const GLASS_HEADER_H: f32 = 24.0;
/// The gap between the header and the body, and between the body and the footer (the 8 px grid).
pub const GLASS_GAP: f32 = 8.0;
/// The widest the glass panel is.
pub const GLASS_MAX_WIDTH: f32 = 420.0;

/// The glass panel in a window `screen`, with the toolbar `bar` high: inset `inset` from the window's right and bottom edges and from
/// the toolbar, `width` wide (at most `GLASS_MAX_WIDTH` and the room between the insets). The same inset as the sidebar's panel.
/// The panel keeps its left edge at `keep_left` or to the right of it (the narrow window's rail), so it never covers what sits there.
pub fn glass_panel_rect(screen: Rect, bar: f32, inset: f32, keep_left: f32) -> Rect {
    let top = (screen.top() + bar + inset).min(screen.bottom());
    let room = (screen.width() - inset - keep_left.max(inset)).max(120.0);
    let width = room.min(GLASS_MAX_WIDTH);
    Rect::from_min_max(
        Pos2::new(screen.right() - inset - width, top),
        Pos2::new(screen.right() - inset, (screen.bottom() - inset).max(top)),
    )
}

/// What the glass panel drew this pass, for the capture's layout dump (`last_glass`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassFacts {
    /// The panel at rest (where the slide ends).
    pub panel: Rect,
    /// Where the panel is this frame (the slide moves it).
    pub shown: Rect,
    pub radius: f32,
    /// The padded interior, and the header row.
    pub inner: Rect,
    pub header: Rect,
    /// The scrim's rect and its alpha (0 to 255).
    pub scrim: Rect,
    pub scrim_alpha: u8,
    /// The shadow: blur, y offset and alpha.
    pub shadow: (u8, i8, u8),
    /// The hairline's alpha and the 1 px light's alpha along the top.
    pub hairline_alpha: u8,
    pub top_light_alpha: u8,
}

fn facts_id() -> Id {
    Id::new("bevy_ui_kit::sheet::glass_facts")
}

/// What the glass panel drew in the last pass (`None` when it did not draw).
pub fn last_glass(ctx: &egui::Context) -> Option<GlassFacts> {
    ctx.data(|d| d.get_temp::<(u64, GlassFacts)>(facts_id()))
        .filter(|(pass, _)| *pass == ctx.cumulative_pass_nr())
        .map(|(_, f)| f)
}

/// The shadow under the glass panel (spec 2.7, as the sidebar's): blur 24, y 8, black at 0.28 in a dark theme and 0.12 in a light one.
pub fn glass_shadow(t: &Tokens) -> egui::epaint::Shadow {
    let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
    egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: egui::Color32::from_black_alpha(if dark { 71 } else { 31 }),
    }
}

/// The scrim over the work behind the panel (as the drawer's): black at 0.18 in a dark theme and 0.10 in a light one, solved for the
/// window's renderer. `fade` (0 to 1) scales it while it comes in.
pub fn glass_scrim(t: &Tokens, fade: f32) -> egui::Color32 {
    let a = if t.scheme == bevy_ui_core::tokens::Scheme::Light {
        0.10
    } else {
        0.18
    };
    crate::button::render_layer(([0, 0, 0], a), t.app_bg).gamma_multiply(fade)
}

/// The GNOME flat pair's sheet (spec `g2-gnome.md` 2.6, 7.1): a card of radius 12 in the dialog fill, 12 px in from the window's right
/// and bottom edges and from the header bar (which stays uncovered), padding 24, over a scrim of black 0.32 (dark) or 0.20 (light)
/// from the bar down, with the dialog shadow (blur 24, y 4, black 0.35 dark and 0.18 light).
pub const GNOME_PAD: f32 = 24.0;
pub const GNOME_INSET: f32 = 12.0;
pub const GNOME_RADIUS: f32 = 12.0;
pub const GNOME_HEADER_H: f32 = 34.0;
/// The flat Close icon of a GNOME dialog's header (spec `g2-gnome.md` 7.5, as the Settings dialog's 7.2): a 34 px slot, 6 px in from the
/// card's right edge.
pub const GNOME_CLOSE_SLOT: f32 = 34.0;
pub const GNOME_CLOSE_INSET: f32 = 6.0;
pub const GNOME_SCRIM_DARK: u8 = 82;
pub const GNOME_SCRIM_LIGHT: u8 = 51;
pub const GNOME_SHADOW_DARK: u8 = 89;
pub const GNOME_SHADOW_LIGHT: u8 = 46;
/// egui's blur is a ramp centred on the shadow's edge; growing the shadow by this much puts the full alpha at the card's edge.
pub const GNOME_SHADOW_SPREAD: u8 = 12;

/// The shadow of a GNOME dialog or sheet: blur 24, y 4, black 0.35 in the dark theme and 0.18 in the light one.
pub fn gnome_shadow(t: &Tokens) -> egui::epaint::Shadow {
    let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
    egui::epaint::Shadow {
        offset: [0, 4],
        blur: 24,
        spread: GNOME_SHADOW_SPREAD,
        color: egui::Color32::from_black_alpha(if dark {
            GNOME_SHADOW_DARK
        } else {
            GNOME_SHADOW_LIGHT
        }),
    }
}

/// The GNOME scrim: black 0.32 (dark) or 0.20 (light), scaled by `fade` (0 to 1) while it comes in.
pub fn gnome_scrim(t: &Tokens, fade: f32) -> egui::Color32 {
    let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
    egui::Color32::from_black_alpha(if dark {
        GNOME_SCRIM_DARK
    } else {
        GNOME_SCRIM_LIGHT
    })
    .gamma_multiply(fade)
}

/// The Windows Fluent pair's overlays (spec `g3-windows.md` 7.4 and 1.14): a card of radius 8 in the dialog fill (1.2) with its 1.3 hairline,
/// padding 24, over a scrim of black 0.30 in both themes, with the dialog shadow (blur 32, y 16, black 0.37 dark and 0.14 light). The launch
/// sheet is a card 12 px in from the window's right and bottom edges, under the 32 px caption row (which stays bare).
pub const FLUENT_RADIUS: f32 = 8.0;
pub const FLUENT_SCRIM: u8 = 77;
pub const FLUENT_SHADOW_DARK: u8 = 94;
pub const FLUENT_SHADOW_LIGHT: u8 = 36;
/// As `GNOME_SHADOW_SPREAD`: half the blur, so the full alpha lies at the card's edge.
pub const FLUENT_SHADOW_SPREAD: u8 = 16;

/// The shadow of a Windows dialog, sheet or palette: blur 32, y 16, black 0.37 in the dark theme and 0.14 in the light one.
pub fn fluent_shadow(t: &Tokens) -> egui::epaint::Shadow {
    let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
    egui::epaint::Shadow {
        offset: [0, 16],
        blur: 32,
        spread: FLUENT_SHADOW_SPREAD,
        color: egui::Color32::from_black_alpha(if dark {
            FLUENT_SHADOW_DARK
        } else {
            FLUENT_SHADOW_LIGHT
        }),
    }
}

/// The Windows dialog (spec `g3-windows.md` 7.4, the WinUI ContentDialog): centred under the caption row, at most `FLUENT_DIALOG_W` wide and
/// `FLUENT_DIALOG_H` high, padding `FLUENT_DIALOG_PAD`, and a footer of `FLUENT_FOOTER_H` on the base (1.1) holding the buttons.
pub const FLUENT_DIALOG_W: f32 = 480.0;
pub const FLUENT_DIALOG_H: f32 = 640.0;
pub const FLUENT_DIALOG_PAD: f32 = 24.0;
pub const FLUENT_FOOTER_H: f32 = 72.0;
/// The title of a Windows dialog: the Subtitle, 20 semibold (spec 3.1, 7.4).
pub const FLUENT_TITLE_PX: f32 = 20.0;

/// The rect of the Windows dialog in a window `screen` with the caption row `bar` high: centred in what is under the row, 24 px
/// short of its edges at the most (16 at the sides in a narrow window).
pub fn fluent_dialog_rect(screen: Rect, bar: f32) -> Rect {
    let w = (screen.width() - 32.0).clamp(120.0, FLUENT_DIALOG_W);
    let room = (screen.height() - bar - 48.0).max(120.0);
    let h = room.min(FLUENT_DIALOG_H);
    let top = screen.top() + bar + ((screen.height() - bar - h) / 2.0).max(0.0);
    Rect::from_min_size(Pos2::new(screen.center().x - w / 2.0, top), Vec2::new(w, h))
}

/// The footer of the Windows dialog given the dialog's content rect (the card less the padding at its left, top and right, and none at
/// the bottom): the bottom `FLUENT_FOOTER_H` of the card, edge to edge.
pub fn fluent_footer(content: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(
            content.left() - FLUENT_DIALOG_PAD,
            content.bottom() - FLUENT_FOOTER_H,
        ),
        Pos2::new(content.right() + FLUENT_DIALOG_PAD, content.bottom()),
    )
}

/// The id of the Close button the Windows dialog expects its content to draw in the footer (`Button::fixed_id`) for the sheet `id`.
pub fn fluent_close_id(id: impl std::hash::Hash) -> Id {
    close_id(Id::new(("bevy_ui_kit::sheet", id)))
}

/// The Windows scrim: black 0.30, scaled by `fade` (0 to 1) while it comes in.
pub fn fluent_scrim(fade: f32) -> egui::Color32 {
    egui::Color32::from_black_alpha(FLUENT_SCRIM).gamma_multiply(fade)
}

/// The KDE Breeze pair's overlays (spec `g4-kde.md` 7.1, 2.6, 2.3): a dialog of radius 6 in the dialog fill (1.2) with a 1 px frame (1.5),
/// padding 16, centred under the 30 px title bar (which stays bare), over a scrim of black 0.35 in the dark theme and 0.25 in the light
/// one, with the dialog shadow (blur 16, y 4, black 0.30 dark and 0.20 light). It comes in as a fade (no scale, no slide).
pub const KDE_RADIUS: f32 = 6.0;
pub const KDE_PAD: f32 = 16.0;
pub const KDE_HEADER_H: f32 = 30.0;
/// The header of a KDE dialog (spec `g4-kde.md` 7.5, as the Settings dialog's 7.2): 38 high from the card's top edge, the title at 18 bold,
/// a flat Close icon in a 30 px slot 4 px from the right, and a 1 px separator (1.5) along its bottom edge. The body starts 24 under it.
pub const KDE_DIALOG_HEAD_H: f32 = 38.0;
pub const KDE_DIALOG_TITLE_PX: f32 = 18.0;
pub const KDE_CLOSE_SLOT: f32 = 30.0;
pub const KDE_CLOSE_INSET: f32 = 4.0;
pub const KDE_HEAD_GAP: f32 = 24.0;
pub const KDE_DIALOG_W: f32 = 480.0;
pub const KDE_DIALOG_H: f32 = 640.0;
pub const KDE_SCRIM_DARK: u8 = 89;
pub const KDE_SCRIM_LIGHT: u8 = 64;
pub const KDE_SHADOW_DARK: u8 = 77;
pub const KDE_SHADOW_LIGHT: u8 = 51;
/// As `GNOME_SHADOW_SPREAD`: half the blur, so the full alpha lies at the card's edge.
pub const KDE_SHADOW_SPREAD: u8 = 8;

/// The shadow of a KDE dialog, sheet or palette: blur 16, y 4, black 0.30 in the dark theme and 0.20 in the light one.
pub fn kde_shadow(t: &Tokens) -> egui::epaint::Shadow {
    let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
    egui::epaint::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: KDE_SHADOW_SPREAD,
        color: egui::Color32::from_black_alpha(if dark {
            KDE_SHADOW_DARK
        } else {
            KDE_SHADOW_LIGHT
        }),
    }
}

/// The KDE scrim: black 0.35 (dark) or 0.25 (light), scaled by `fade` (0 to 1) while it comes in.
pub fn kde_scrim(t: &Tokens, fade: f32) -> egui::Color32 {
    let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
    egui::Color32::from_black_alpha(if dark {
        KDE_SCRIM_DARK
    } else {
        KDE_SCRIM_LIGHT
    })
    .gamma_multiply(fade)
}

/// The rect of the KDE dialog in a window `screen` with the title bar `bar` high: centred in what is under it, at most 480 wide and 640
/// high, 24 px short of its edges at the most (16 at the sides in a narrow window).
pub fn kde_dialog_rect(screen: Rect, bar: f32) -> Rect {
    let w = (screen.width() - 32.0).clamp(120.0, KDE_DIALOG_W);
    let room = (screen.height() - bar - 48.0).max(120.0);
    let h = room.min(KDE_DIALOG_H);
    let top = screen.top() + bar + ((screen.height() - bar - h) / 2.0).max(0.0);
    Rect::from_min_size(Pos2::new(screen.center().x - w / 2.0, top), Vec2::new(w, h))
}

/// The hairline round the panel: white at 0.10 in a dark theme, black at 0.10 in a light one (spec 1.8).
pub fn glass_hairline(t: &Tokens) -> egui::Color32 {
    if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
        egui::Color32::from_white_alpha(26)
    } else {
        egui::Color32::from_black_alpha(26)
    }
}

/// The 1 px light along the panel's top edge, inside it and following the top corners (as the sidebar's: white 0.10 dark, 0.8 light).
fn glass_top_light(p: &egui::Painter, panel: Rect, radius: f32, t: &Tokens) -> u8 {
    let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
    let alpha = if dark { 26 } else { 204 };
    let color = egui::Color32::from_white_alpha(alpha);
    let r = radius - 0.5;
    let mut pts = Vec::new();
    let arc = |cx: f32, from: f32, to: f32, pts: &mut Vec<Pos2>| {
        for i in 0..=6 {
            let a = (from + (to - from) * i as f32 / 6.0).to_radians();
            pts.push(Pos2::new(
                cx + r * a.cos(),
                panel.top() + radius + r * a.sin(),
            ));
        }
    };
    arc(panel.left() + radius, 225.0, 270.0, &mut pts);
    arc(panel.right() - radius, 270.0, 315.0, &mut pts);
    p.add(egui::Shape::line(pts, egui::Stroke::new(1.0, color)));
    alpha
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Open,
    /// The close button, Escape, or a press outside.
    Closed,
}

/// The controls the caller's content wants in the Tab ring, in order. Add each focusable response the content draws.
#[derive(Default)]
pub struct Ring(Vec<Id>);

impl Ring {
    pub fn add(&mut self, r: &egui::Response) {
        self.0.push(r.id);
    }
}

/// The sheet's panel: frame, title row with the close button, then the caller's content. Shared by `show` (a modal area on the
/// right edge) and `show_inline` (in flow). Returns whether Close was pressed.
#[allow(clippy::too_many_arguments)] // one shared drawing path: ui, tokens, geometry, title, close id, ring and content
fn panel(
    ui: &mut egui::Ui,
    t: &Tokens,
    width: f32,
    min_height: Option<f32>,
    title: &str,
    close: Id,
    ring: &mut Ring,
    content: impl FnOnce(&mut egui::Ui, &mut Ring),
) -> bool {
    let mut close_pressed = false;
    egui::Frame::new()
        .fill(support::rgb(t.panel_top))
        .stroke(egui::Stroke::new(1.0, support::rgb(t.container_edge())))
        // The dialog's corners: the sheet is the same kind of surface.
        .corner_radius(crate::theme::dialog_radius(ui.ctx()))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(width - 32.0);
            if let Some(h) = min_height {
                ui.set_min_height(h);
            }
            let font = crate::theme::title_font(ui.ctx());
            let title_w = ui
                .painter()
                .layout_no_wrap(title.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
                .size()
                .x;
            let title_label = |ui: &mut egui::Ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(title)
                            .font(font.clone())
                            .color(support::rgb(t.text)),
                    )
                    .wrap(),
                );
            };
            if title_w + 64.0 + ui.spacing().item_spacing.x <= ui.available_width() {
                ui.horizontal(|ui| {
                    title_label(ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close_pressed = support::button(ui, close, "Close", false, t).clicked();
                    });
                });
            } else {
                // A long title: Close wraps under it instead of running off the sheet.
                title_label(ui);
                ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                    close_pressed = support::button(ui, close, "Close", false, t).clicked();
                });
            }
            ring.0.push(close);
            ui.add_space(12.0);
            content(ui, ring);
        });
    close_pressed
}

pub struct Sheet {
    id: Id,
    title: String,
    reduced_motion: bool,
    opener: Option<Id>,
    fallback: Option<Id>,
    keep_left: f32,
}

pub fn close_id(id: Id) -> Id {
    id.with("close")
}

impl Sheet {
    /// Draw the sheet in flow in `ui`: the same panel as `show`, with no scrim, no trap, no slide, no modal flag, and the height of
    /// its content. For the kit board. Returns `Closed` when Close is pressed.
    pub fn show_inline(
        self,
        ui: &mut egui::Ui,
        t: &Tokens,
        content: impl FnOnce(&mut egui::Ui, &mut Ring),
    ) -> Outcome {
        let close = close_id(self.id);
        let width = overlay_width(ui.available_width());
        let mut ring = Ring::default();
        let mut pressed = false;
        ui.scope_builder(egui::UiBuilder::new().id_salt(self.id), |ui| {
            pressed = panel(ui, t, width, None, &self.title, close, &mut ring, content);
            let me = ui.id();
            support::publish(ui.ctx(), me, accesskit::Role::Dialog, &self.title, |_| {});
        });
        if pressed {
            Outcome::Closed
        } else {
            Outcome::Open
        }
    }

    pub fn new(id: impl std::hash::Hash, title: impl Into<String>) -> Self {
        Self {
            id: Id::new(("bevy_ui_kit::sheet", id)),
            title: title.into(),
            reduced_motion: false,
            opener: None,
            fallback: None,
            keep_left: 0.0,
        }
    }
    /// In the macOS glass pair the panel keeps its left edge at least this far from the window's (a narrow window's rail).
    pub fn keep_left(mut self, x: f32) -> Self {
        self.keep_left = x;
        self
    }
    pub fn reduced_motion(mut self, on: bool) -> Self {
        self.reduced_motion = on;
        self
    }
    pub fn opener(mut self, id: Id) -> Self {
        self.opener = Some(id);
        self
    }
    pub fn fallback(mut self, id: Id) -> Self {
        self.fallback = Some(id);
        self
    }

    pub fn show(
        self,
        ctx: &egui::Context,
        t: &Tokens,
        content: impl FnOnce(&mut egui::Ui, &mut Ring),
    ) -> Outcome {
        if t.macos_glass {
            return self.show_glass(ctx, t, content);
        }
        if t.gnome_flat || t.windows_fluent || t.kde_flat {
            return self.show_gnome(ctx, t, content);
        }
        let key = self.id.value();
        let area_id = self.id.with("area");
        let layer = egui::LayerId::new(egui::Order::Foreground, area_id);
        let close = close_id(self.id);
        let frame = EguiTrap::begin(ctx, key, close, self.opener, self.fallback);
        let mut outcome = if frame.escape {
            Outcome::Closed
        } else {
            Outcome::Open
        };

        support::paint_scrim(ctx, self.id.with("scrim"), t);
        let screen = ctx.content_rect();
        let width = overlay_width(screen.width() - 32.0);
        // 0 is off screen, 1 is in place. Reduced motion has no in-between frame.
        let slide = if self.reduced_motion {
            1.0
        } else {
            // egui's first call for an id returns the target at once, so the first frame seeds 0 to start from off screen.
            if frame.opened {
                ctx.animate_value_with_time(self.id.with("slide"), 0.0, SLIDE_SECS);
            }
            ctx.animate_value_with_time(self.id.with("slide"), 1.0, SLIDE_SECS)
        };
        let x = screen.right() - width + (1.0 - slide) * width;
        let mut ring = Ring::default();
        let mut close_pressed = false;
        let area = egui::Area::new(area_id)
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(x, screen.top()))
            .constrain(false)
            .show(ctx, |ui| {
                close_pressed = panel(
                    ui,
                    t,
                    width,
                    Some(screen.height() - 32.0),
                    &self.title,
                    close,
                    &mut ring,
                    content,
                );
                let me = ui.id();
                support::publish(ui.ctx(), me, accesskit::Role::Dialog, &self.title, |n| {
                    n.set_modal()
                });
            });
        if outcome == Outcome::Open && close_pressed {
            outcome = Outcome::Closed;
        }
        if outcome == Outcome::Open && !frame.opened {
            let rect: Rect = area.response.rect;
            if ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer.interact_pos().is_some_and(|p| !rect.contains(p))
            }) {
                outcome = Outcome::Closed;
            }
        }
        if outcome == Outcome::Open {
            EguiTrap::end(ctx, key, layer, &ring.0);
        } else {
            EguiTrap::close(ctx, key);
        }
        outcome
    }
}

/// The flat Close icon of a dialog header: the KDE one (spec `g4-kde.md` 7.5: a 30 px slot, radius 5, the Ghost button's wash 0.12 and 0.16
/// and a ring in the KDE ink) or the GNOME one (spec `g2-gnome.md` 7.5: a 34 px slot, radius 6, the fg wash 0.08 and 0.16 in Dark and 0.06 and
/// 0.12 in Light, the accent ring). Both have a 16 px X (two 8 px strokes crossing at the slot's centre). Returns whether it was
/// pressed. Named "Close" for the accessibility tree.
fn flat_close(ui: &mut egui::Ui, t: &Tokens, id: Id, rect: Rect, gnome: bool) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    let p = ui.painter();
    let radius = if gnome { 6.0 } else { 5.0 };
    if resp.is_pointer_button_down_on() || resp.hovered() {
        let dark = t.scheme == bevy_ui_core::tokens::Scheme::Dark;
        let down = resp.is_pointer_button_down_on();
        let fg = if dark { 255.0_f32 } else { 0.0_f32 };
        let a = match (gnome, dark, down) {
            (false, _, false) => 0.12,
            (false, _, true) => 0.16,
            (true, true, false) => 0.08,
            (true, true, true) => 0.16,
            (true, false, false) => 0.06,
            (true, false, true) => 0.12,
        };
        let c = |v: u8| (f32::from(v) * (1.0 - a) + fg * a).round() as u8;
        p.rect_filled(
            rect,
            radius,
            egui::Color32::from_rgb(c(t.panel_top[0]), c(t.panel_top[1]), c(t.panel_top[2])),
        );
    }
    let ink = egui::Stroke::new(1.5, support::rgb(t.text));
    let c = rect.center();
    p.line_segment([c + Vec2::new(-4.0, -4.0), c + Vec2::new(4.0, 4.0)], ink);
    p.line_segment([c + Vec2::new(-4.0, 4.0), c + Vec2::new(4.0, -4.0)], ink);
    if resp.has_focus() {
        let ring = if gnome {
            crate::button::ring_color(t)
        } else {
            crate::button::kde_ring_ink(t)
        };
        p.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(2.0, support::rgb(ring)),
            egui::StrokeKind::Inside,
        );
    }
    support::publish(ui.ctx(), id, accesskit::Role::Button, "Close", |_| {});
    resp.clicked()
}

impl Sheet {
    /// The sheet of the GNOME flat pair: a floating card under the header bar (see `GNOME_PAD`). The trap, the ring, the dialog role
    /// and the focus return are the ordinary sheet's; Escape, Close and a press outside close it.
    fn show_gnome(
        self,
        ctx: &egui::Context,
        t: &Tokens,
        content: impl FnOnce(&mut egui::Ui, &mut Ring),
    ) -> Outcome {
        let key = self.id.value();
        let area_id = self.id.with("area");
        let layer = egui::LayerId::new(egui::Order::Foreground, area_id);
        let close = close_id(self.id);
        let frame = EguiTrap::begin(ctx, key, close, self.opener, self.fallback);
        let mut outcome = if frame.escape {
            Outcome::Closed
        } else {
            Outcome::Open
        };
        let slide_id = self.id.with("gnome-slide");
        let fade_id = self.id.with("gnome-scrim");
        if frame.opened {
            crate::motion::leave(ctx, slide_id);
            crate::motion::leave(ctx, fade_id);
        }
        let screen = ctx.content_rect();
        // The Windows pair's sheet starts under the 32 px caption row; the GNOME one under its header bar.
        let fluent = t.windows_fluent;
        // The KDE pair's dialog (G4 U8) starts under its 30 px title bar.
        let kde = t.kde_flat;
        // The GNOME pair's header holds the flat Close icon (the Windows and KDE ones are drawn elsewhere).
        let gnome_close = t.gnome_flat && !fluent && !kde;
        let bar = if kde {
            bevy_ui_core::layout::titlebar_kde_title_h(crate::theme::text_scale(ctx))
        } else if fluent {
            bevy_ui_core::layout::titlebar_caption_h(crate::theme::text_scale(ctx))
        } else {
            bevy_ui_core::layout::titlebar_h_look(false, true, crate::theme::text_scale(ctx))
        }
        .min(screen.height());
        let radius = if kde {
            KDE_RADIUS
        } else if fluent {
            FLUENT_RADIUS
        } else {
            GNOME_RADIUS
        };
        let panel = if kde {
            kde_dialog_rect(screen, bar)
        } else if fluent {
            fluent_dialog_rect(screen, bar)
        } else {
            glass_panel_rect(screen, bar, GNOME_INSET, self.keep_left)
        };
        let (slide, fade) = if kde {
            // Breeze fades (spec 8.2): 200 ms, no slide and no scale; none at all under reduced motion and in a capture.
            (
                1.0,
                if self.reduced_motion {
                    1.0
                } else {
                    crate::motion::enter(ctx, fade_id, crate::kde_motion::dialog_in())
                },
            )
        } else if self.reduced_motion || fluent {
            (1.0, 1.0)
        } else {
            (
                crate::motion::enter(ctx, slide_id, GLASS_SLIDE),
                crate::motion::enter(ctx, fade_id, crate::button::Motion::ease_out_200()),
            )
        };
        let shown = panel.translate(Vec2::new(
            (screen.right() - panel.left()) * (1.0 - slide),
            0.0,
        ));
        let scrim = Rect::from_min_max(Pos2::new(screen.left(), screen.top() + bar), screen.max);
        let scrim_color = if kde {
            kde_scrim(t, fade)
        } else if fluent {
            fluent_scrim(fade)
        } else {
            gnome_scrim(t, fade)
        };
        egui::Area::new(self.id.with("scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(scrim.min)
            .interactable(false)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(scrim.size(), Sense::hover());
                ui.painter().rect_filled(rect, 0.0, scrim_color);
            });

        let mut ring = Ring::default();
        let mut close_pressed = false;
        let mut facts = None;
        let area = egui::Area::new(area_id)
            .order(egui::Order::Foreground)
            .fixed_pos(shown.min)
            .constrain(false)
            .show(ctx, |ui| {
                let (_, rect) = ui.allocate_space(shown.size());
                if kde {
                    ui.set_opacity(fade);
                }
                let shadow = if kde {
                    kde_shadow(t)
                } else if fluent {
                    fluent_shadow(t)
                } else {
                    gnome_shadow(t)
                };
                let p = ui.painter().clone();
                p.add(shadow.as_shape(rect, radius as u8));
                p.rect_filled(rect, radius, support::rgb(t.panel_top));
                if kde {
                    // The dialog's 1 px frame (1.5).
                    p.rect_stroke(
                        rect,
                        radius,
                        egui::Stroke::new(1.0, support::rgb(t.line)),
                        egui::StrokeKind::Inside,
                    );
                }
                if fluent {
                    // The footer on the base (1.1) with its top edge hairline, then the card's hairline (1.3) over both.
                    let footer = fluent_footer(Rect::from_min_max(rect.min, rect.max));
                    let footer = Rect::from_min_max(
                        Pos2::new(rect.left(), footer.top()),
                        Pos2::new(rect.right(), rect.bottom()),
                    );
                    p.rect_filled(
                        footer,
                        egui::CornerRadius {
                            nw: 0,
                            ne: 0,
                            sw: radius as u8,
                            se: radius as u8,
                        },
                        support::rgb(t.app_bg),
                    );
                    p.hline(
                        footer.x_range(),
                        footer.top() + 0.5,
                        egui::Stroke::new(1.0, support::rgb(t.line)),
                    );
                    // The card's hairline (1.3), as a SettingsCard has.
                    p.rect_stroke(
                        rect,
                        radius,
                        egui::Stroke::new(1.0, support::rgb(t.line)),
                        egui::StrokeKind::Inside,
                    );
                }
                // The Windows dialog has no bottom padding: its footer owns the bottom `FLUENT_FOOTER_H`.
                let inner = if fluent {
                    Rect::from_min_max(
                        rect.min + Vec2::splat(FLUENT_DIALOG_PAD),
                        Pos2::new(rect.right() - FLUENT_DIALOG_PAD, rect.bottom()),
                    )
                } else if kde {
                    // The body of a KDE dialog lies under its 38 px header (drawn edge to edge below).
                    Rect::from_min_max(
                        Pos2::new(
                            rect.left() + KDE_PAD,
                            rect.top() + KDE_DIALOG_HEAD_H + KDE_HEAD_GAP,
                        ),
                        rect.max - Vec2::splat(KDE_PAD),
                    )
                } else {
                    rect.shrink(GNOME_PAD)
                };
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                child.set_clip_rect(rect);
                child.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                let header_h = crate::theme::text_height(
                    ctx,
                    if kde {
                        KDE_DIALOG_HEAD_H
                    } else {
                        GNOME_HEADER_H
                    },
                );
                let header = if kde {
                    Rect::from_min_size(rect.min, Vec2::new(rect.width(), KDE_DIALOG_HEAD_H))
                } else {
                    Rect::from_min_size(inner.min, Vec2::new(inner.width(), header_h))
                };
                if kde {
                    // The title at 18 bold, the Close icon at the right and the 1 px separator under the header (7.5).
                    p.text(
                        Pos2::new(rect.left() + KDE_PAD, header.center().y),
                        egui::Align2::LEFT_CENTER,
                        &self.title,
                        crate::theme::semibold_font(
                            ctx,
                            crate::theme::scaled_px(ctx, KDE_DIALOG_TITLE_PX),
                        ),
                        support::rgb(t.text),
                    );
                    p.hline(
                        rect.x_range().shrink(1.0),
                        header.bottom() - 0.5,
                        egui::Stroke::new(1.0, support::rgb(t.line)),
                    );
                    let slot = Rect::from_center_size(
                        Pos2::new(
                            header.right() - KDE_CLOSE_INSET - KDE_CLOSE_SLOT / 2.0,
                            header.center().y,
                        ),
                        Vec2::splat(KDE_CLOSE_SLOT),
                    );
                    close_pressed = flat_close(ui, t, close, slot, false);
                } else {
                    child.allocate_ui_with_layout(
                        header.size(),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            if gnome_close {
                                // A long title ends before the Close icon (16 px inside the content edge) with 8 px to spare.
                                ui.set_max_width(inner.width() - 24.0);
                            }
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&self.title)
                                        .font(if fluent {
                                            // A ContentDialog title is the Subtitle: 20 semibold (spec 7.4).
                                            crate::theme::semibold_font(
                                                ctx,
                                                crate::theme::scaled_px(ctx, FLUENT_TITLE_PX),
                                            )
                                        } else {
                                            crate::theme::title_font(ctx)
                                        })
                                        .color(support::rgb(t.text)),
                                )
                                .truncate(),
                            );
                            // The Windows dialog's Close is a button of its footer (the content draws it with `fluent_close_id`).
                            // The GNOME dialog's is the flat X icon of the header (spec `g2-gnome.md` 7.5), drawn below.
                            if !fluent && !gnome_close {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        close_pressed = crate::button::Button::new(
                                            crate::button::Kind::Secondary,
                                            "Close",
                                        )
                                        .fixed_id(close)
                                        .show(ui, t, crate::button::Motion::default())
                                        .clicked();
                                    },
                                );
                            }
                        },
                    );
                    if gnome_close {
                        // A 34 px slot centred on the header row, 6 px in from the card's right edge, as the Settings dialog's.
                        let slot = Rect::from_center_size(
                            Pos2::new(
                                rect.right() - GNOME_CLOSE_INSET - GNOME_CLOSE_SLOT / 2.0,
                                header.center().y,
                            ),
                            Vec2::splat(GNOME_CLOSE_SLOT),
                        );
                        close_pressed = flat_close(ui, t, close, slot, true);
                    }
                }
                if !fluent {
                    ring.0.push(close);
                }
                if !kde {
                    child.add_space(8.0);
                }
                content(&mut child, &mut ring);
                let me = ui.id();
                support::publish(ui.ctx(), me, accesskit::Role::Dialog, &self.title, |n| {
                    n.set_modal()
                });
                facts = Some(GlassFacts {
                    panel,
                    shown: rect,
                    radius,
                    inner,
                    header,
                    scrim,
                    scrim_alpha: scrim_color.a(),
                    shadow: (shadow.blur, shadow.offset[1], shadow.color.a()),
                    hairline_alpha: 0,
                    top_light_alpha: 0,
                });
            });
        if let Some(f) = facts {
            let pass = ctx.cumulative_pass_nr();
            ctx.data_mut(|d| d.insert_temp(facts_id(), (pass, f)));
        }
        if outcome == Outcome::Open && close_pressed {
            outcome = Outcome::Closed;
        }
        if outcome == Outcome::Open && !frame.opened {
            let rect: Rect = area.response.rect;
            if ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer.interact_pos().is_some_and(|p| !rect.contains(p))
            }) {
                outcome = Outcome::Closed;
            }
        }
        if outcome == Outcome::Open {
            EguiTrap::end(ctx, key, layer, &ring.0);
        } else {
            EguiTrap::close(ctx, key);
        }
        outcome
    }

    /// The sheet of the macOS glass pair: a floating panel nested like the sidebar (spec section 11). Inset `GLASS_INSET` from the
    /// window's right and bottom edges and from the toolbar, radius `GLASS_PANEL_RADIUS`, the sidebar's fill with a 1 px light along
    /// its top, a hairline and the soft shadow; padding 16; a 24 px header (13 semibold title, a Regular Close button at the right);
    /// then `content`, given the rest of the panel's interior to lay out (its own scroll area and footer). It slides in from the right
    /// edge in 240 ms (instant in a capture and under reduced motion) over a scrim from the toolbar down; Escape, Close and a press
    /// outside close it. The trap, the ring, the dialog role and the focus return are the ordinary sheet's.
    fn show_glass(
        self,
        ctx: &egui::Context,
        t: &Tokens,
        content: impl FnOnce(&mut egui::Ui, &mut Ring),
    ) -> Outcome {
        use bevy_ui_core::layout::{GLASS_INSET, GLASS_PANEL_RADIUS};
        let key = self.id.value();
        let area_id = self.id.with("area");
        let layer = egui::LayerId::new(egui::Order::Foreground, area_id);
        let close = close_id(self.id);
        let frame = EguiTrap::begin(ctx, key, close, self.opener, self.fallback);
        let mut outcome = if frame.escape {
            Outcome::Closed
        } else {
            Outcome::Open
        };
        let slide_id = self.id.with("glass-slide");
        let fade_id = self.id.with("glass-scrim");
        if frame.opened {
            crate::motion::leave(ctx, slide_id);
            crate::motion::leave(ctx, fade_id);
        }
        let screen = ctx.content_rect();
        let bar = bevy_ui_core::layout::titlebar_h_for(true, crate::theme::text_scale(ctx))
            .min(screen.height());
        let panel = glass_panel_rect(screen, bar, GLASS_INSET, self.keep_left);
        let (slide, fade) = if self.reduced_motion {
            (1.0, 1.0)
        } else {
            (
                crate::motion::enter(ctx, slide_id, GLASS_SLIDE),
                crate::motion::enter(ctx, fade_id, crate::button::Motion::ease_out_200()),
            )
        };
        let shown = panel.translate(Vec2::new(
            (screen.right() - panel.left()) * (1.0 - slide),
            0.0,
        ));
        let scrim = Rect::from_min_max(Pos2::new(screen.left(), screen.top() + bar), screen.max);
        let scrim_color = glass_scrim(t, fade);
        egui::Area::new(self.id.with("scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(scrim.min)
            .interactable(false)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(scrim.size(), Sense::hover());
                ui.painter().rect_filled(rect, 0.0, scrim_color);
            });

        let mut ring = Ring::default();
        let mut close_pressed = false;
        let mut facts = None;
        let area = egui::Area::new(area_id)
            .order(egui::Order::Foreground)
            .fixed_pos(shown.min)
            .constrain(false)
            .show(ctx, |ui| {
                let (_, rect) = ui.allocate_space(shown.size());
                let shadow = glass_shadow(t);
                let p = ui.painter();
                p.add(shadow.as_shape(rect, GLASS_PANEL_RADIUS as u8));
                p.rect_filled(rect, GLASS_PANEL_RADIUS, support::rgb(t.dune));
                let top_light = glass_top_light(p, rect, GLASS_PANEL_RADIUS, t);
                let hairline = glass_hairline(t);
                p.rect_stroke(
                    rect,
                    GLASS_PANEL_RADIUS,
                    egui::Stroke::new(1.0, hairline),
                    egui::StrokeKind::Inside,
                );
                let inner = rect.shrink(GLASS_PAD);
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                child.set_clip_rect(rect);
                child.spacing_mut().item_spacing = Vec2::new(GLASS_GAP, GLASS_GAP);
                let header_h = crate::theme::text_height(ctx, GLASS_HEADER_H);
                let header = Rect::from_min_size(inner.min, Vec2::new(inner.width(), header_h));
                child.allocate_ui_with_layout(
                    header.size(),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&self.title)
                                    .font(crate::theme::title_font(ctx))
                                    .color(support::rgb(t.text)),
                            )
                            .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            close_pressed =
                                crate::button::Button::new(crate::button::Kind::Secondary, "Close")
                                    .fixed_id(close)
                                    .show(ui, t, crate::button::Motion::default())
                                    .clicked();
                        });
                    },
                );
                ring.0.push(close);
                content(&mut child, &mut ring);
                let me = ui.id();
                support::publish(ui.ctx(), me, accesskit::Role::Dialog, &self.title, |n| {
                    n.set_modal()
                });
                facts = Some(GlassFacts {
                    panel,
                    shown: rect,
                    radius: GLASS_PANEL_RADIUS,
                    inner,
                    header,
                    scrim,
                    scrim_alpha: scrim_color.a(),
                    shadow: (shadow.blur, shadow.offset[1], shadow.color.a()),
                    hairline_alpha: hairline.a(),
                    top_light_alpha: top_light,
                });
            });
        if let Some(f) = facts {
            let pass = ctx.cumulative_pass_nr();
            ctx.data_mut(|d| d.insert_temp(facts_id(), (pass, f)));
        }
        if outcome == Outcome::Open && close_pressed {
            outcome = Outcome::Closed;
        }
        if outcome == Outcome::Open && !frame.opened {
            let rect: Rect = area.response.rect;
            if ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer.interact_pos().is_some_and(|p| !rect.contains(p))
            }) {
                outcome = Outcome::Closed;
            }
        }
        if outcome == Outcome::Open {
            EguiTrap::end(ctx, key, layer, &ring.0);
        } else {
            EguiTrap::close(ctx, key);
        }
        outcome
    }
}
