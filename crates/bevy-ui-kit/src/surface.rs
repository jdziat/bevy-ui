//! Floating surfaces: the macOS layout of a polished native app, where the window is a darker ground and each region (a sidebar, a
//! list, an editor) is its own rounded panel inset from the window and from its neighbours.
//!
//! Every other skin keeps its flat, edge-to-edge regions: `ground` and `panel` return the plain fills there, so one app draws all
//! four looks from the same calls.

use crate::egui::{self, Color32, CornerRadius, Frame, Margin, Shadow, Stroke};
use crate::pane::rgb;
use bevy_ui_core::tokens::{Scheme, Tokens};

/// The gap between the window edge and a panel, and between two panels, in the floating layout.
pub const GAP: f32 = 8.0;

/// True for the look that floats its panels (the macOS family).
pub fn floats(t: &Tokens) -> bool {
    t.is_macos_family()
}

/// The window ground: the pane colour pulled toward black (dark) or toward the window gray (light), so the panels that sit on it
/// stand clear of it by a step. Everything else is the plain app background.
pub fn ground_color(t: &Tokens) -> Color32 {
    if !floats(t) {
        return rgb(t.app_bg);
    }
    let k = if t.scheme == Scheme::Dark { 0.45 } else { 0.0 };
    let base = crate::button::lerp(t.app_bg, [0; 3], k);
    rgb(if t.scheme == Scheme::Dark {
        base
    } else {
        // Light: the ground is the window gray (`dune`), the panels are white.
        crate::button::lerp(t.dune, t.app_bg, 0.0)
    })
}

/// The frame of the window ground (the central panel's frame): the ground colour, with the gap as its margin in the floating look.
pub fn ground(t: &Tokens) -> Frame {
    Frame::NONE
        .fill(ground_color(t))
        .inner_margin(if floats(t) {
            Margin::same(GAP as i8)
        } else {
            Margin::ZERO
        })
}

/// The frame of one region. In the floating look: a rounded panel with a hairline and a soft shadow. Elsewhere: the plain pane fill
/// with no rounding, edge to edge.
pub fn panel(t: &Tokens, radius: f32) -> Frame {
    if !floats(t) {
        return Frame::NONE.fill(rgb(t.panel_top));
    }
    let dark = t.scheme == Scheme::Dark;
    Frame::NONE
        .fill(rgb(t.card))
        .corner_radius(CornerRadius::same(radius.round().clamp(0.0, 40.0) as u8))
        .stroke(Stroke::new(1.0, rgb(t.line)))
        .shadow(Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 90 } else { 28 }),
        })
}

/// Draw `body` in a region's frame, filling the room the caller gave it. In the floating look the panel is clipped to its rounded
/// shape, so a list's selection never pokes past a corner.
pub fn region<R>(
    ui: &mut egui::Ui,
    t: &Tokens,
    radius: f32,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let frame = panel(t, radius);
    let room = ui.available_size();
    let shown = frame.show(ui, |ui| {
        ui.set_min_size(room - egui::vec2(2.0, 2.0));
        if floats(t) {
            ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
        }
        body(ui)
    });
    // The Liquid Glass edge, drawn last so it sits over whatever the body painted to the edge.
    crate::glass::rim(ui.painter(), shown.response.rect, radius, t);
    shown.inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_core::skin::Skin;
    use bevy_ui_core::tokens::Theme;

    #[test]
    fn only_the_macos_family_floats_its_panels() {
        for skin in Skin::all() {
            let t = Tokens::for_look(Theme::Dark, false, skin);
            assert_eq!(floats(&t), skin == Skin::MacOs, "{}", skin.id());
        }
    }

    #[test]
    fn the_ground_is_a_step_from_the_panel_and_flat_looks_keep_their_fill() {
        for th in [Theme::Dark, Theme::Light] {
            let t = Tokens::for_look(th, false, Skin::MacOs);
            let g = ground_color(&t);
            assert_ne!(g, rgb(t.card), "{th:?}: ground and panel differ");
            let flat = Tokens::for_look(th, false, Skin::Windows);
            assert_eq!(ground_color(&flat), rgb(flat.app_bg));
            assert_eq!(panel(&flat, 10.0).fill, rgb(flat.panel_top));
        }
    }
}
