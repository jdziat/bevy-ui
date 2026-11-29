//! Small marks that sit on the corner of another widget.

use crate::egui::{Color32, Painter, Pos2, Rect};

/// The status dot at the bottom right of a mark in `glyph`: a disc of `color` ringed in `ground` (the surface under it) so it
/// reads over any fill. It adds to the mark and hides none of it but the corner.
pub fn status_dot(painter: &Painter, glyph: Rect, color: Color32, ground: Color32) {
    let (at, r) = status_dot_geometry(glyph);
    painter.circle_filled(at, r + 1.0, ground);
    painter.circle_filled(at, r, color);
}

/// Where the status dot of a mark in `glyph` is (centre, radius), for a rule.
pub fn status_dot_geometry(glyph: Rect) -> (Pos2, f32) {
    let r = (glyph.width().min(glyph.height()) * 0.2).clamp(2.0, 3.5);
    (Pos2::new(glyph.max.x - r + 1.0, glyph.max.y - r + 1.0), r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui::pos2;

    #[test]
    fn the_dot_sits_on_the_bottom_right_corner() {
        let glyph = Rect::from_min_max(pos2(0.0, 0.0), pos2(14.0, 14.0));
        let (at, r) = status_dot_geometry(glyph);
        assert!((2.0..=3.5).contains(&r));
        assert!(at.x > 7.0 && at.y > 7.0 && at.x <= glyph.max.x);
    }
}
