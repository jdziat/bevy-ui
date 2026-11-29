//! Status chips and pills (task K1).
//!
//! A chip is a small tinted capsule: a dot in the state colour and a 12 px caption in that colour (or the dim text colour for a
//! neutral chip) on a well tinted towards the state colour. The meaning is in the words, so the dot is never the only cue. It does
//! not take input.
//!
//! The one chip look. The window's sidebar row draws it too (`paint`, no widget and no AccessKit node: the row carries the state
//! in its own name). The corner radius is one rule, `chip_radius`: `r_control` held to half the chip's height. Toggles are the
//! other pill in the kit; every other control uses `r_control` with no clamp but a pixel under half its height.

use crate::button::{Look, lerp, publish, rgb};
use crate::egui::{self, Color32, FontId, Pos2, Response, Sense, Ui, Vec2, accesskit};
use bevy_ui_core::tokens::{Rgb, SPACING, Tokens, contrast};

/// What a chip says about its subject: the four agent states and a neutral one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChipKind {
    Blocked,
    Done,
    Working,
    Idle,
    Neutral,
}

impl ChipKind {
    pub const ALL: [ChipKind; 5] = [
        ChipKind::Blocked,
        ChipKind::Done,
        ChipKind::Working,
        ChipKind::Idle,
        ChipKind::Neutral,
    ];

    /// The caption a chip of this kind carries unless a caller gives its own.
    pub const fn caption(self) -> &'static str {
        match self {
            ChipKind::Blocked => "Blocked",
            ChipKind::Done => "Done",
            ChipKind::Working => "Working",
            ChipKind::Idle => "Idle",
            ChipKind::Neutral => "Info",
        }
    }
}

/// The state colour of a chip: the text and the dot.
pub fn ink(t: &Tokens, kind: ChipKind) -> Rgb {
    match kind {
        ChipKind::Blocked => t.blocked,
        ChipKind::Done => t.done,
        ChipKind::Working => t.working,
        ChipKind::Idle => t.idle,
        ChipKind::Neutral => t.text_dim,
    }
}

/// The most a chip's well moves from `input` towards its state colour.
pub const TINT_MAX: f32 = 0.2;
/// The least contrast the caption keeps on the tinted well. 12 px text renders lighter than its token colour (antialiasing
/// costs about 0.5:1 in the window rig), so the token ratio holds 5.55:1 to keep the rendered one over the 4.5:1 floor.
pub const TINT_FLOOR: f64 = 5.55;

/// The well of a chip: the recessed `input` tinted towards the state colour, as far as the caption still reads at `TINT_FLOOR` (up to
/// `TINT_MAX`). A neutral chip has no tint.
pub fn fill(t: &Tokens, kind: ChipKind) -> Rgb {
    let ink = ink(t, kind);
    if t.macos_glass {
        // The glass tint over the pane (the measured ground); `paint` lays the translucent tint over whatever it is on.
        return if kind == ChipKind::Neutral {
            t.input
        } else {
            lerp(t.panel_top, ink, GLASS_TINT)
        };
    }
    if t.gnome_flat || t.windows_fluent || t.kde_flat {
        // The status colour at 0.15 over the pane (GNOME spec 5.4, Windows spec `g3-windows.md` 5.4, KDE spec `g4-kde.md` 5.4), solid.
        return if kind == ChipKind::Neutral {
            t.input
        } else {
            lerp(t.panel_top, ink, GNOME_TINT)
        };
    }
    if kind == ChipKind::Neutral {
        return t.input;
    }
    (0..=10)
        .rev()
        .map(|i| lerp(t.input, ink, TINT_MAX * i as f32 / 10.0))
        .find(|c| contrast(ink, *c) >= TINT_FLOOR)
        .unwrap_or(t.input)
}

/// The status badge of the GNOME flat pair (spec `g2-gnome.md` 5.4): 20 high, radius 10, the status colour at 0.15 over the row, the
/// caption in the status colour (4.5:1 on its own tint, both themes).
pub const GNOME_TINT: f32 = 0.15;
/// The radius of a GNOME badge: half its 20 px height.
pub const GNOME_CHIP_RADIUS: f32 = 10.0;

/// The status badge of the KDE Breeze pair (spec `g4-kde.md` 5.4): 18 high, radius 9, the status colour at `GNOME_TINT` (0.15) over the row.
pub const KDE_CHIP_H: f32 = 18.0;
pub const KDE_CHIP_RADIUS: f32 = 9.0;

/// The radius of a Windows Fluent badge (spec `g3-windows.md` 2.1): 4; its tint is `GNOME_TINT` (0.15, spec 5.4).
pub const WINDOWS_CHIP_RADIUS: f32 = 4.0;

/// The status badge of the macOS glass pair (spec 5.6): an 18 px high capsule, the caption 11 px semibold, the state colour as text on
/// the state colour at 18 percent alpha.
pub const GLASS_CHIP_H: f32 = 18.0;
pub const GLASS_TINT: f32 = 0.18;
/// The least contrast a glass badge's caption keeps on its tint over every ground it sits on (the pane, a card and the sidebar).
pub const GLASS_TINT_FLOOR: f64 = 4.5;

/// The opacity of a glass badge's tint: the spec's `GLASS_TINT` for every status kind, none for the neutral one (it takes the field
/// fill instead).
pub fn glass_tint_alpha(_t: &Tokens, kind: ChipKind) -> f32 {
    if kind == ChipKind::Neutral {
        0.0
    } else {
        GLASS_TINT
    }
}

/// The ground a glass badge's caption must read on, for each surface the badge sits on: the tint laid over the pane, a card and the
/// sidebar.
fn glass_wells(t: &Tokens, kind: ChipKind) -> Vec<Rgb> {
    let layer = if kind == ChipKind::Neutral {
        crate::button::glass_field_layer(t)
    } else {
        (ink(t, kind), GLASS_TINT)
    };
    [t.panel_top, t.card, t.dune]
        .iter()
        .map(|g| crate::button::over(layer, *g))
        .collect()
}

/// The colour of a glass badge's dot and caption: the status colour (spec 5.6) moved away from the ground (towards white in the
/// dark theme, black in the light one) only as far as it takes to read at `GLASS_TINT_FLOOR` on its own 18 percent tint over the pane,
/// a card and the sidebar. The status colours of spec 1.12 are 4.5:1 on the pane alone; their own tint costs them a little more.
pub fn caption_ink(t: &Tokens, kind: ChipKind) -> Rgb {
    let base = ink(t, kind);
    if t.gnome_flat || t.windows_fluent || t.kde_flat {
        // The status colour moved away from the ground only as far as it takes to read at 4.5:1 on its tint over the pane, a card
        // and the sidebar.
        let away: Rgb = if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
            [255; 3]
        } else {
            [0; 3]
        };
        let wells: Vec<Rgb> = [t.panel_top, t.card, t.dune]
            .iter()
            .map(|g| {
                if kind == ChipKind::Neutral {
                    t.input
                } else {
                    lerp(*g, base, GNOME_TINT)
                }
            })
            .collect();
        return (0..=100)
            .map(|i| lerp(base, away, i as f32 * 0.01))
            .find(|c| wells.iter().all(|w| contrast(*c, *w) >= 4.6))
            .unwrap_or(away);
    }
    if !t.macos_glass {
        return base;
    }
    let away: Rgb = if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
        [255; 3]
    } else {
        [0; 3]
    };
    let wells = glass_wells(t, kind);
    (0..=100)
        .map(|i| lerp(base, away, i as f32 * 0.01))
        .find(|c| {
            wells
                .iter()
                .all(|w| contrast(*c, *w) >= GLASS_TINT_FLOOR + 0.1)
        })
        .unwrap_or(away)
}

/// The colours of a chip: the tinted well, the state colour as text. At least `TINT_FLOOR` (or the caption's own ratio on the plain well, where that is lower) in every theme.
pub fn look(t: &Tokens, kind: ChipKind) -> Look {
    Look {
        fill: Some(fill(t, kind)),
        text: caption_ink(t, kind),
        edge: None,
    }
}

/// The look of a selected filter chip on `ctx`: the skin's accent (`theme::skinned`) as a solid fill with white or black ink on it
/// (4.5:1 or better), the edge the fill. In macOS, High contrast and glass it is the theme's own accent.
pub fn selected_look(ctx: &egui::Context, t: &Tokens) -> Look {
    let s = crate::theme::skinned(ctx, t);
    Look {
        fill: Some(s.accent),
        text: if s.accent == t.accent {
            t.on_accent
        } else {
            s.on_accent
        },
        edge: Some(s.accent),
    }
}

/// Height of a chip in logical pixels.
pub const CHIP_H: f32 = 20.0;

/// Height of a chip at the text scale on `ctx`: `CHIP_H` at scale 1, growing with the caption.
pub fn height(ctx: &egui::Context) -> f32 {
    if crate::theme::is_macos_family(ctx) {
        return (GLASS_CHIP_H * crate::theme::text_scale(ctx)).max(GLASS_CHIP_H);
    }
    if crate::theme::is_kde_flat(ctx) {
        return (KDE_CHIP_H * crate::theme::text_scale(ctx)).max(KDE_CHIP_H);
    }
    (CHIP_H * crate::theme::text_scale(ctx)).max(CHIP_H)
}

/// The corner radius of a chip: `r_control`, held to half the height (so the chip is a capsule exactly where the theme's control
/// radius is at least 10, which is every theme today). The rule for the kit chip, the board and the sidebar row.
pub fn chip_radius(t: &Tokens) -> f32 {
    t.r_control.min(CHIP_H / 2.0)
}

const DOT: f32 = 6.0;

/// The width of a chip whose caption is `text_w` wide.
pub fn chip_width(text_w: f32) -> f32 {
    SPACING[1] + DOT + SPACING[0] + text_w + SPACING[1]
}

/// `chip_width` at the text scale on `ctx`: the side padding grows a little with the text, and is at least 8 px.
pub fn chip_width_at(ctx: &egui::Context, text_w: f32) -> f32 {
    let pad = crate::theme::text_pad(ctx, SPACING[1]);
    pad + DOT + SPACING[0] + text_w + pad
}

/// Paint a chip into `rect` (its height is `CHIP_H`; its width at least `chip_width` of the caption) on `painter`: the tinted well, the
/// dot and the caption. Draws only; it senses nothing and publishes no node. Returns the width the chip needs.
pub fn paint(
    painter: &egui::Painter,
    rect: egui::Rect,
    t: &Tokens,
    kind: ChipKind,
    text: &str,
) -> f32 {
    paint_wrapped(painter, rect, t, kind, text, None)
}

/// The width the caption of a chip may use inside a chip `outer_w` wide: the rest after the side padding, the dot and its gap.
fn text_room(ctx: &egui::Context, outer_w: f32) -> f32 {
    let pad = crate::theme::text_pad(ctx, SPACING[1]);
    (outer_w - 2.0 * pad - DOT - SPACING[0]).max(24.0)
}

/// `paint`, with the caption wrapped at `wrap` wide when that is given (a chip too long for its container grows taller instead
/// of wider). The dot sits on the first line.
fn paint_wrapped(
    painter: &egui::Painter,
    rect: egui::Rect,
    t: &Tokens,
    kind: ChipKind,
    text: &str,
    wrap: Option<f32>,
) -> f32 {
    let col = rgb(caption_ink(t, kind));
    let glass = t.macos_glass;
    let font = if glass {
        crate::theme::semibold_font(painter.ctx(), crate::theme::sizes(painter.ctx()).caption)
    } else {
        FontId::proportional(crate::theme::sizes(painter.ctx()).caption)
    };
    let galley = match wrap {
        Some(w) => painter.layout(text.to_string(), font, col, w),
        None => painter.layout_no_wrap(text.to_string(), font, col),
    };
    let need = chip_width_at(painter.ctx(), galley.size().x);
    let pad = crate::theme::text_pad(painter.ctx(), SPACING[1]);
    let gap = SPACING[0];
    let line_h = height(painter.ctx());
    // The glass badge is its own 18 px capsule, centred in a taller rect a caller gave (the sidebar row's 20 px slot).
    let rect = if (glass || t.kde_flat) && wrap.is_none() && rect.height() > line_h {
        egui::Rect::from_center_size(rect.center(), Vec2::new(rect.width(), line_h))
    } else {
        rect
    };
    if glass {
        let radius = (line_h / 2.0).min(rect.height() / 2.0).round() as u8;
        let layer = if kind == ChipKind::Neutral {
            crate::button::glass_field_layer(t)
        } else {
            (ink(t, kind), glass_tint_alpha(t, kind))
        };
        painter.rect_filled(
            rect,
            egui::CornerRadius::same(radius),
            crate::button::render_layer(layer, t.panel_top),
        );
        crate::button::record_control(painter.ctx(), "chip", rect);
    } else {
        let radius = if t.gnome_flat {
            GNOME_CHIP_RADIUS.min(rect.height() / 2.0)
        } else if t.windows_fluent {
            // The badge of the Windows Fluent pair: 20 high, radius 4 (spec 2.1, 5.4).
            WINDOWS_CHIP_RADIUS.min(rect.height() / 2.0)
        } else if t.kde_flat {
            // The badge of the KDE Breeze pair: 18 high, radius 9 (spec 5.4).
            KDE_CHIP_RADIUS.min(rect.height() / 2.0)
        } else {
            chip_radius(t)
        };
        painter.rect_filled(
            rect,
            egui::CornerRadius::same(radius.round() as u8),
            rgb(fill(t, kind)),
        );
        if t.kde_flat {
            crate::button::record_control_r(painter.ctx(), "chip", rect, radius.round());
        } else if t.gnome_flat || t.windows_fluent {
            crate::button::record_control(painter.ctx(), "chip", rect);
        }
    }
    let cy = if wrap.is_some() {
        rect.min.y + line_h / 2.0
    } else {
        rect.center().y
    };
    let top = if wrap.is_some() {
        rect.min.y + (line_h - galley.rows.first().map_or(galley.size().y, |r| r.height())) / 2.0
    } else {
        cy - galley.size().y / 2.0
    };
    painter.circle_filled(Pos2::new(rect.min.x + pad + DOT / 2.0, cy), DOT / 2.0, col);
    painter.galley(Pos2::new(rect.min.x + pad + DOT + gap, top), galley, col);
    need
}

/// Draw a chip. `text` is the caption; use `ChipKind::caption` for the standard one.
pub fn chip(ui: &mut Ui, t: &Tokens, kind: ChipKind, text: &str) -> Response {
    debug_assert!(
        !text.trim().is_empty(),
        "a chip needs a caption: colour alone says nothing to a reader"
    );
    let font = if t.macos_glass {
        crate::theme::semibold_font(ui.ctx(), crate::theme::sizes(ui.ctx()).caption)
    } else {
        FontId::proportional(crate::theme::sizes(ui.ctx()).caption)
    };
    let natural = {
        let g = ui
            .painter()
            .layout_no_wrap(text.to_string(), font.clone(), Color32::PLACEHOLDER);
        chip_width_at(ui.ctx(), g.size().x)
    };
    // A caption longer than the container wraps (the chip grows taller) rather than push the container wider.
    let room = ui.max_rect().width();
    let (w, h, wrap) = if room.is_finite() && natural > room {
        let wrap_w = text_room(ui.ctx(), room);
        let g = ui
            .painter()
            .layout(text.to_string(), font, Color32::PLACEHOLDER, wrap_w);
        let line_h = height(ui.ctx());
        let pad_y = (line_h - g.rows.first().map_or(g.size().y, |r| r.height())) / 2.0;
        (room, (g.size().y + 2.0 * pad_y).max(line_h), Some(wrap_w))
    } else {
        (natural, height(ui.ctx()), None)
    };
    let (id, rect) = ui.allocate_space(Vec2::new(w, h));
    let resp = ui.interact(rect, id, Sense::hover());
    if ui.is_rect_visible(rect) {
        paint_wrapped(ui.painter(), rect, t, kind, text, wrap);
    }
    publish(ui, &resp, accesskit::Role::Label, text, true, false, |n| {
        n.set_value(text);
        n.clear_actions();
    });
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_core::tokens::Theme;

    /// The rect a chip takes in a ui `width` wide, on a context where `Context::run` has laid out one frame.
    fn chip_rect(width: f32, text: &str) -> egui::Rect {
        let ctx = egui::Context::default();
        let t = Tokens::for_theme(Theme::Dark, false);
        let mut got = egui::Rect::NOTHING;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(800.0, 600.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(
                    egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 400.0)),
                ));
                got = chip(&mut child, &t, ChipKind::Done, text).rect;
            });
        });
        got
    }

    #[test]
    fn a_caption_longer_than_the_container_wraps_instead_of_widening_it() {
        let text = "You have the wheel. sam, ana, leo, tom asked for it.";
        let wide = chip_rect(700.0, text);
        let narrow = chip_rect(200.0, text);
        assert!(
            wide.width() < 700.0,
            "a wide container keeps the natural width"
        );
        assert!(narrow.width() <= 200.0 + 0.01, "{}", narrow.width());
        assert!(
            narrow.height() > wide.height(),
            "the narrow chip grows taller"
        );
    }

    #[test]
    fn a_short_caption_is_one_line_at_its_natural_width() {
        let r = chip_rect(200.0, "Done");
        assert!(r.width() < 200.0);
        assert!(r.height() <= height(&egui::Context::default()) + 0.01);
    }
}
