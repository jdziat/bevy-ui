//! The Liquid Glass edge: a thin specular rim around a glass surface, bright at two opposite corners (top left and bottom right, where a
//! lens catches the light) and fading to almost nothing between them, over a faint inner echo one pixel in.
//!
//! Glass here is monochrome: neutral translucent fills with this rim. The rim is drawn only in the macOS glass themes
//! (`Tokens::macos_glass`); `rim` does nothing in any other look, so one widget draws every skin.

use crate::egui::{self, Color32, Pos2, Rect, Shape, Stroke, epaint};
use bevy_ui_core::tokens::{Scheme, Tokens};

/// How much of the highlight reaches the middle of an edge, 0 to 1 (the corners it does not light).
const FLOOR: f32 = 0.12;
/// The sharpness of the falloff from a lit corner: higher keeps the highlight tight to the corner.
const FALLOFF: f32 = 1.6;

/// How lit a point is, 0 to 1, from where it is in `rect`: 1 at the top left and the bottom right, 0 at the other two corners.
pub fn lit(rect: Rect, p: Pos2) -> f32 {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return FLOOR;
    }
    let u = ((p.x - rect.left()) / rect.width() + (p.y - rect.top()) / rect.height()) / 2.0;
    let edge = ((u - 0.5).abs() * 2.0).clamp(0.0, 1.0);
    FLOOR + (1.0 - FLOOR) * edge.powf(FALLOFF)
}

/// The points of a rounded rectangle's outline, clockwise from the top left, `steps` per corner.
pub fn outline(rect: Rect, radius: f32, steps: usize) -> Vec<Pos2> {
    let r = radius
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0);
    let corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -90.0_f32),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0),
        (Pos2::new(rect.left() + r, rect.bottom() - r), 90.0),
        (Pos2::new(rect.left() + r, rect.top() + r), 180.0),
    ];
    let mut out = Vec::with_capacity(4 * (steps + 1));
    for (c, start) in corners {
        for i in 0..=steps {
            let a = (start + 90.0 * i as f32 / steps as f32).to_radians();
            out.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
        }
    }
    out
}

/// The rim's colour at `p`, for a stroke of peak alpha `peak` (0 to 1) in `ink`.
fn tone(rect: Rect, p: Pos2, ink: [u8; 3], peak: f32) -> Color32 {
    let a = (lit(rect, p) * peak * 255.0).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(ink[0], ink[1], ink[2], a)
}

/// The shapes of the rim of `rect` (outer edge at `rect`): a gradient stroke on the edge and a fainter one inside it.
pub fn rim_shapes(rect: Rect, radius: f32, t: &Tokens) -> Vec<Shape> {
    if !t.macos_glass {
        return Vec::new();
    }
    let dark = t.scheme == Scheme::Dark;
    // Dark glass: a white rim. Light glass: the white highlight is invisible on a pale pane, so the outer edge is a soft shade and the
    // highlight is the inner line.
    let (outer_ink, outer_peak, inner_peak) = if dark {
        ([255, 255, 255], 0.62, 0.16)
    } else {
        ([0, 0, 0], 0.14, 0.95)
    };
    let edge = rect.shrink(0.5);
    let inner = rect.shrink(1.5);
    let mk = |r: Rect, rad: f32, ink: [u8; 3], peak: f32| {
        let bounds = r;
        Shape::Path(epaint::PathShape::closed_line(
            outline(r, rad, 6),
            epaint::PathStroke::new_uv(1.0, move |_, p| tone(bounds, p, ink, peak)),
        ))
    };
    vec![
        mk(edge, (radius - 0.5).max(0.0), outer_ink, outer_peak),
        mk(inner, (radius - 1.5).max(0.0), [255, 255, 255], inner_peak),
    ]
}

/// Draw the rim of `rect` with `painter`. Does nothing outside the macOS glass themes.
pub fn rim(painter: &egui::Painter, rect: Rect, radius: f32, t: &Tokens) {
    for s in rim_shapes(rect, radius, t) {
        painter.add(s);
    }
}

#[allow(dead_code)]
fn _keep(_: Stroke) {}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_core::skin::Skin;
    use bevy_ui_core::tokens::Theme;

    fn r() -> Rect {
        Rect::from_min_size(Pos2::ZERO, egui::vec2(200.0, 100.0))
    }

    #[test]
    fn two_opposite_corners_are_lit_and_the_other_two_are_not() {
        let rect = r();
        let tl = lit(rect, rect.left_top());
        let br = lit(rect, rect.right_bottom());
        let tr = lit(rect, rect.right_top());
        let bl = lit(rect, rect.left_bottom());
        assert!(
            (tl - 1.0).abs() < 1e-3 && (br - 1.0).abs() < 1e-3,
            "{tl} {br}"
        );
        assert!(
            (tr - FLOOR).abs() < 1e-3 && (bl - FLOOR).abs() < 1e-3,
            "{tr} {bl}"
        );
        // Along the top edge it fades from the lit corner to the dark one.
        let mid = lit(rect, Pos2::new(100.0, 0.0));
        assert!(tl > mid && mid > tr, "{tl} {mid} {tr}");
    }

    #[test]
    fn the_outline_is_a_closed_rounded_rect_inside_its_bounds() {
        let rect = r();
        let pts = outline(rect, 12.0, 6);
        assert_eq!(pts.len(), 4 * 7);
        assert!(pts.iter().all(|p| rect.expand(0.01).contains(*p)));
        // A radius larger than half the height is held to it (a capsule).
        let cap = outline(rect, 500.0, 6);
        assert!(cap.iter().all(|p| rect.expand(0.01).contains(*p)));
    }

    #[test]
    fn only_the_glass_themes_get_a_rim() {
        for skin in Skin::all() {
            for th in Theme::all() {
                let t = Tokens::for_look(th, false, skin);
                let n = rim_shapes(r(), 12.0, &t).len();
                assert_eq!(n > 0, t.macos_glass, "{} {}", skin.id(), th.id());
            }
        }
    }
}
