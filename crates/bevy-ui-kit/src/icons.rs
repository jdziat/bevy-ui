//! The icon system: one icon font, one weight, one grid.
//!
//! Every icon of the window is a glyph of `BevyUiIcons.ttf`, a 9 KB subset of Phosphor Icons (Regular, MIT; see `THIRD_PARTY.md`),
//! unmodified. All of them are drawn on the same 1024 unit design box with the same stroke
//! (64 units, round caps), so a plus, a bell and a broom carry the same ink weight at any size. There is no hand drawn icon
//! code: a new icon is a new line of `Icon` and a rebuild of the font (`scripts/fonts/build_icons.py`).
//!
//! The font has its own family (`family()`), registered with every skin's fonts by `theme::font_definitions_in`. An icon is sized
//! by its em, and the em goes through `theme::scaled_px` so the glyph grows with the text scale like the label beside it. The
//! font's ascent and descent are set so the design box is centred on the text row: `paint` puts the glyph's centre on a point
//! and the ink lands centred there (the rig's icon rule measures it).

use crate::egui::{self, Color32, FontFamily, FontId, Pos2};
use crate::theme;

/// The bundled font (the subset), its key in `FontDefinitions`.
pub const FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/BevyUiIcons.ttf");
pub const FONT_KEY: &str = "bevy-ui-icons";

/// The em of a standard icon in px at scale 1 (the glyph's ink is about 0.75 of it: 15 px). Buttons, rows and toolbars.
pub const EM: f32 = 20.0;
/// The em of the icon in a Large capsule button beside its label (ink about 15 px): it carries the semibold label's weight.
pub const EM_CAPSULE: f32 = 20.0;
/// The em of the icon alone in a round button: the glyph's ink is then 50 to 55 percent of the 28 px circle (15 px of a broom's 0.84 em).
pub const EM_ROUND: f32 = 18.0;
/// The em of a compact icon: a disclosure caret in a tree row, a clear mark in a field.
pub const EM_SMALL: f32 = 16.0;

/// The family of the icon font, for `FontId::new`.
pub fn family() -> FontFamily {
    FontFamily::Name(FONT_KEY.into())
}

/// An icon. The name is the Phosphor name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Plus,
    Close,
    CaretDown,
    CaretRight,
    CaretLeft,
    CaretUp,
    Dots,
    Trash,
    FolderPlus,
    Link,
    Sidebar,
    Columns,
    Rows,
    /// `line.3.horizontal.decrease`: the view and sort button.
    Funnel,
    Sliders,
    List,
    Bell,
    /// The Tidy up broom.
    Broom,
    /// Coordination, connected: a hub with branches (Phosphor `network`).
    Network,
    /// Coordination, off: Phosphor's `network-slash`, so the state reads without colour.
    NetworkSlash,
    Search,
    Gear,
    Check,
    Play,
    Branch,
    ArrowUp,
    ArrowDown,
    Star,
    /// A round more button: three dots in a ring (a menu row's trailing action).
    DotsCircle,
    Download,
    /// Three bars: the toolbar's menu button.
    Menu,
    /// The command palette's mark (a terminal window).
    Terminal,
    /// A box with an arrow rising out of it: share.
    Export,
    /// Two arrows, one up one down: sort.
    Sort,
    /// A circular arrow: refresh.
    Refresh,
    /// A bar and a double caret left: first page.
    First,
    Last,
    Minus,
    /// Two carets, one up one down: a pop-up button's mark.
    CaretUpDown,
}

impl Icon {
    pub const ALL: [Icon; 39] = [
        Icon::Plus,
        Icon::Close,
        Icon::CaretDown,
        Icon::CaretRight,
        Icon::CaretLeft,
        Icon::CaretUp,
        Icon::Dots,
        Icon::Trash,
        Icon::FolderPlus,
        Icon::Link,
        Icon::Sidebar,
        Icon::Columns,
        Icon::Rows,
        Icon::Funnel,
        Icon::Sliders,
        Icon::List,
        Icon::Bell,
        Icon::Broom,
        Icon::Network,
        Icon::NetworkSlash,
        Icon::Search,
        Icon::Gear,
        Icon::Check,
        Icon::Play,
        Icon::Branch,
        Icon::ArrowUp,
        Icon::ArrowDown,
        Icon::Star,
        Icon::DotsCircle,
        Icon::Download,
        Icon::Menu,
        Icon::Terminal,
        Icon::Export,
        Icon::Sort,
        Icon::Refresh,
        Icon::First,
        Icon::Last,
        Icon::Minus,
        Icon::CaretUpDown,
    ];

    /// The glyph's code point in the font.
    pub const fn ch(self) -> char {
        match self {
            Icon::Plus => '\u{e3d4}',
            Icon::Close => '\u{e4f6}',
            Icon::CaretDown => '\u{e136}',
            Icon::CaretRight => '\u{e13a}',
            Icon::CaretLeft => '\u{e138}',
            Icon::CaretUp => '\u{e13c}',
            Icon::Dots => '\u{e1fe}',
            Icon::Trash => '\u{e4a6}',
            Icon::FolderPlus => '\u{e258}',
            Icon::Link => '\u{e2e2}',
            Icon::Sidebar => '\u{ec24}',
            Icon::Columns => '\u{e546}',
            Icon::Rows => '\u{e5a2}',
            Icon::Funnel => '\u{e266}',
            Icon::Sliders => '\u{e434}',
            Icon::List => '\u{e2f2}',
            Icon::Bell => '\u{e0ce}',
            Icon::Broom => '\u{ec54}',
            Icon::Network => '\u{edde}',
            Icon::NetworkSlash => '\u{eddc}',
            Icon::Search => '\u{e30c}',
            Icon::Gear => '\u{e270}',
            Icon::Check => '\u{e182}',
            Icon::Play => '\u{e3d0}',
            Icon::Branch => '\u{e278}',
            Icon::ArrowUp => '\u{e08e}',
            Icon::ArrowDown => '\u{e03e}',
            Icon::Star => '\u{e46a}',
            Icon::DotsCircle => '\u{e200}',
            Icon::Download => '\u{e20c}',
            Icon::Menu => '\u{e2f0}',
            Icon::Terminal => '\u{eae8}',
            Icon::Export => '\u{eaf0}',
            Icon::Sort => '\u{e098}',
            Icon::Refresh => '\u{e036}',
            Icon::First => '\u{e128}',
            Icon::Last => '\u{e12a}',
            Icon::Minus => '\u{e32a}',
            Icon::CaretUpDown => '\u{e140}',
        }
    }
}

/// The icon font at `em` px at the text scale (`theme::scaled_px`). Before the fonts are installed (a bare context) the family does not
/// exist and egui would panic, so the proportional family stands in, as `theme::semibold_font` does.
pub fn font(ctx: &egui::Context, em: f32) -> FontId {
    FontId::new(theme::scaled_px(ctx, em), family_in(ctx))
}

/// `family()` when it is registered on `ctx`, else the proportional family.
pub fn family_in(ctx: &egui::Context) -> FontFamily {
    let f = family();
    if ctx.fonts(|fonts| fonts.families().contains(&f)) {
        f
    } else {
        FontFamily::Proportional
    }
}

/// The icon font at exactly `em` px, for an icon in a control whose own size does not follow the text scale (a 24 px row button).
pub fn font_fixed(ctx: &egui::Context, em: f32) -> FontId {
    FontId::new(em, family_in(ctx))
}

/// The longer side of an icon's ink as a fraction of the em, read from the font's own outline: a broom fills 0.84 of its box, a plus 0.75, a
/// bell 0.73. Icons are sized by ink, not by em, so a bell and a broom in the same button have the same weight on the eye.
pub fn ink_ratio(icon: Icon) -> f32 {
    use std::sync::OnceLock;
    static FACE: OnceLock<Option<ttf_parser::Face<'static>>> = OnceLock::new();
    let face = FACE.get_or_init(|| ttf_parser::Face::parse(FONT_BYTES, 0).ok());
    let Some(face) = face else {
        return 0.8;
    };
    face.glyph_index(icon.ch())
        .and_then(|g| face.glyph_bounding_box(g))
        .map_or(0.8, |b| {
            let upm = f32::from(face.units_per_em());
            f32::from(b.width().max(b.height())) / upm
        })
}

/// The em at which `icon`'s ink is `ink_px` on its longer side.
pub fn em_for_ink(icon: Icon, ink_px: f32) -> f32 {
    ink_px / ink_ratio(icon)
}

/// The ink of a full icon in a 28 px button, in px at scale 1: 15, which is 53 percent of the circle (the spec says 50 to 55).
pub const INK: f32 = 15.0;

/// A whole device pixel: `v` rounded on the physical pixel grid, so strokes and ink land on the same pixels every frame.
pub fn snap(ctx: &egui::Context, v: f32) -> f32 {
    let ppp = ctx.pixels_per_point();
    (v * ppp).round() / ppp
}

/// The horizontal ink of a one-line galley, in points: (the room before the first glyph's ink, the ink's width, the room after the last
/// glyph's ink). The advance box of a glyph is wider than its ink (a plus has 2.5 px each side at 20 px, a "t" has under one), so padding
/// that is meant to be seen is measured to the ink, not to the advance.
pub fn ink_x(g: &egui::Galley) -> (f32, f32, f32) {
    let Some(row) = g.rows.first() else {
        return (0.0, 0.0, 0.0);
    };
    let (Some(first), Some(last)) = (row.glyphs.first(), row.glyphs.last()) else {
        return (0.0, row.size.x, 0.0);
    };
    let left = first.pos.x + first.uv_rect.offset.x;
    let right = last.pos.x + last.uv_rect.offset.x + last.uv_rect.size.x;
    (left, (right - left).max(0.0), (row.size.x - right).max(0.0))
}

/// The ink of a one-line galley as a rect relative to the galley's top-left, in points: the glyph images egui rasterised (their offset
/// and size), so it is where the pixels really are, not where the advance box says. Empty for a galley with no glyphs.
pub fn ink_rect(g: &egui::Galley) -> egui::Rect {
    let Some(row) = g.rows.first() else {
        return egui::Rect::NOTHING;
    };
    let mut r = egui::Rect::NOTHING;
    for gl in &row.glyphs {
        let top = row.pos.y + gl.pos.y + gl.uv_rect.offset.y;
        let left = row.pos.x + gl.pos.x + gl.uv_rect.offset.x;
        r = r.union(egui::Rect::from_min_size(
            Pos2::new(left, top),
            gl.uv_rect.size,
        ));
    }
    r
}

/// The width of an icon at `em`, which is its advance: the font's glyphs are one em wide.
pub fn width(ctx: &egui::Context, em: f32) -> f32 {
    theme::scaled_px(ctx, em)
}

/// Paint `icon` centred on `c` at `em` px (at the text scale) in `color`. The glyph's top-left is snapped to a whole device pixel, so the
/// ink is centred on `c` to within half a physical pixel and its strokes land on the same pixels every frame.
pub fn paint(p: &egui::Painter, icon: Icon, c: Pos2, em: f32, color: Color32) {
    paint_with(p, icon, c, font(p.ctx(), em), color);
}

fn paint_with(p: &egui::Painter, icon: Icon, c: Pos2, font: FontId, color: Color32) {
    let g = p.layout_no_wrap(icon.ch().to_string(), font, color);
    // Centre the INK, as rasterised, on `c` (the advance box and the ink differ by the glyph's bearings and by how egui rounds the
    // baseline), then snap the galley to a whole device pixel.
    let ink = ink_rect(&g);
    let centre = if ink.is_positive() {
        ink.center().to_vec2()
    } else {
        g.size() / 2.0
    };
    let tl = Pos2::new(snap(p.ctx(), c.x - centre.x), snap(p.ctx(), c.y - centre.y));
    p.galley(tl, g, color);
}

/// `paint` at exactly `em` px, not scaled with the text: for the glyph of a control that keeps its size at every text scale.
pub fn paint_fixed(p: &egui::Painter, icon: Icon, c: Pos2, em: f32, color: Color32) {
    paint_with(p, icon, c, font_fixed(p.ctx(), em), color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_its_own_glyph_in_the_font() {
        let mut seen = std::collections::HashSet::new();
        for i in Icon::ALL {
            assert!(seen.insert(i.ch()), "{i:?} shares a code point");
        }
        assert_eq!(seen.len(), Icon::ALL.len());
    }

    #[test]
    fn the_font_draws_every_icon() {
        let face = ttf_parser::Face::parse(FONT_BYTES, 0).expect("the icon font parses");
        for i in Icon::ALL {
            let g = face
                .glyph_index(i.ch())
                .unwrap_or_else(|| panic!("{i:?} is not in the font"));
            assert!(face.glyph_bounding_box(g).is_some(), "{i:?} has no outline");
        }
        assert_eq!(face.ascender() - face.descender(), 1024, "one em row");
    }

    #[test]
    fn every_icon_has_an_ink_ratio_between_a_third_and_a_whole_em() {
        for i in Icon::ALL {
            let r = ink_ratio(i);
            assert!((0.3..=1.0).contains(&r), "{i:?}: {r}");
        }
        // The em that gives a broom and a bell the same 15 px of ink differs: the bell's box is the smaller.
        assert!(em_for_ink(Icon::Bell, INK) > em_for_ink(Icon::Broom, INK));
    }

    #[test]
    fn the_font_is_small() {
        assert!(FONT_BYTES.len() < 16 * 1024, "{} bytes", FONT_BYTES.len());
    }
}
