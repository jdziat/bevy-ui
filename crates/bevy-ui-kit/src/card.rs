//! A canvas card: one live surface (a terminal, an editor, a log) as a rounded tile with a header line and a body.
//!
//! The header carries a status dot, the card's title in the body weight and a dim subtitle. A card that is selected, or that needs the
//! person, wears a 2 px border in its tint and a header washed with the same tint (a polished AppKit canvas marks a card the same
//! way). Rounded corners and a hairline come from the skin (`surface::panel`); in the flat looks the card is a plain bordered box.

use crate::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use crate::pane::rgb;
use bevy_ui_core::tokens::{Rgb, Tokens};

/// Height of the header line.
pub const HEADER_H: f32 = 26.0;
/// The corner of a card.
pub const RADIUS: f32 = 10.0;
/// The width of the border of a marked card.
pub const MARK_W: f32 = 2.0;

pub struct Card<'a> {
    id: egui::Id,
    title: &'a str,
    subtitle: &'a str,
    dot: Option<Rgb>,
    tint: Option<Rgb>,
    selected: bool,
}

impl<'a> Card<'a> {
    pub fn new(id: impl std::hash::Hash, title: &'a str) -> Self {
        Self {
            id: egui::Id::new(id),
            title,
            subtitle: "",
            dot: None,
            tint: None,
            selected: false,
        }
    }
    pub fn subtitle(mut self, s: &'a str) -> Self {
        self.subtitle = s;
        self
    }
    /// A status dot before the title.
    pub fn dot(mut self, c: Rgb) -> Self {
        self.dot = Some(c);
        self
    }
    /// The colour of the border and the header wash when the card is marked.
    pub fn tint(mut self, c: Rgb) -> Self {
        self.tint = Some(c);
        self
    }
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    /// Draw the card in the room `size` and run `body` in its body area. Returns whether the header was pressed (to select it).
    pub fn show(self, ui: &mut Ui, t: &Tokens, size: Vec2, body: impl FnOnce(&mut Ui)) -> bool {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let header = Rect::from_min_size(rect.min, Vec2::new(rect.width(), HEADER_H));
        let resp = ui.interact(header, self.id.with("header"), Sense::click());
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, self.selected, self.title)
        });
        let marked = self.selected;
        let tint = self.tint.unwrap_or(t.accent);
        let p = ui.painter();
        // The surface and, when marked, the header wash.
        p.rect_filled(rect, RADIUS, rgb(t.terminal));
        if marked {
            p.rect_filled(
                header,
                egui::CornerRadius {
                    nw: RADIUS as u8,
                    ne: RADIUS as u8,
                    sw: 0,
                    se: 0,
                },
                rgb(crate::button::lerp(t.terminal, tint, 0.22)),
            );
        } else {
            p.rect_filled(
                header,
                egui::CornerRadius {
                    nw: RADIUS as u8,
                    ne: RADIUS as u8,
                    sw: 0,
                    se: 0,
                },
                rgb(crate::button::lerp(t.terminal, t.text, 0.06)),
            );
        }
        let mut x = header.left() + 10.0;
        if let Some(d) = self.dot {
            p.circle_filled(Pos2::new(x + 3.0, header.center().y), 3.0, rgb(d));
            x += 12.0;
        }
        let title = crate::theme::semibold_font(ui.ctx(), crate::theme::sizes(ui.ctx()).caption);
        // The card's surface is the terminal ground, which stays dark in the light theme: its ink is the terminal's, not the theme's.
        let ink = t.terminal_text;
        let dim = crate::button::lerp(t.terminal, ink, 0.62);
        let g = p.layout_no_wrap(self.title.to_string(), title, rgb(ink));
        let tw = g.size().x;
        p.galley(
            Pos2::new(x, header.center().y - g.size().y / 2.0),
            g,
            rgb(ink),
        );
        if !self.subtitle.is_empty() {
            let room = (header.right() - 10.0 - (x + tw + 8.0)).max(0.0);
            let sub = p.layout_no_wrap(
                self.subtitle.to_string(),
                egui::FontId::proportional(crate::theme::sizes(ui.ctx()).caption),
                rgb(dim),
            );
            if sub.size().x <= room {
                p.galley(
                    Pos2::new(x + tw + 8.0, header.center().y - sub.size().y / 2.0),
                    sub,
                    rgb(dim),
                );
            }
        }
        // The outline: the hairline at rest, the tint when marked.
        let (w, c) = if marked {
            (MARK_W, rgb(tint))
        } else {
            (1.0, rgb(t.line))
        };
        p.rect_stroke(rect, RADIUS, Stroke::new(w, c), StrokeKind::Inside);
        // The body.
        let inner = Rect::from_min_max(
            Pos2::new(rect.left() + 10.0, header.bottom() + 6.0),
            rect.max - Vec2::splat(8.0),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(inner.intersect(ui.clip_rect()));
        body(&mut child);
        resp.clicked()
    }
}

/// The card wash colour of a marked header, for a test that the title still reads on it.
pub fn header_wash(t: &Tokens, tint: Rgb) -> Rgb {
    crate::button::lerp(t.terminal, tint, 0.22)
}

#[allow(dead_code)]
fn _color(_: Color32) {}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_core::skin::Skin;
    use bevy_ui_core::tokens::{Theme, contrast};

    #[test]
    fn the_title_reads_on_a_marked_header_for_every_status_tint_in_both_themes() {
        for th in [Theme::Dark, Theme::Light] {
            let t = Tokens::for_look(th, false, Skin::MacOs);
            for tint in [t.blocked, t.done, t.working, t.accent] {
                let wash = header_wash(&t, tint);
                // The card is the terminal ground (dark in both themes), so its ink is the terminal's.
                assert!(
                    contrast(t.terminal_text, wash) >= 4.5,
                    "{th:?} {tint:?}: {:.2}",
                    contrast(t.terminal_text, wash)
                );
            }
        }
    }

    #[test]
    fn a_card_draws_names_its_header_and_keeps_its_body_inside() {
        for skin in Skin::all() {
            let ctx = egui::Context::default();
            let t = Tokens::for_look(Theme::Dark, false, skin);
            crate::theme::install_look_fonts(&ctx, skin, false);
            crate::theme::apply(&ctx, &t, &skin.metrics(), 1.0, true);
            let _ = ctx.run(egui::RawInput::default(), |_| {});
            ctx.enable_accesskit();
            let mut body_rect = Rect::NOTHING;
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 300.0))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        Card::new("c", "Prowl")
                            .subtitle("main")
                            .selected(true)
                            .show(ui, &t, egui::vec2(300.0, 200.0), |ui| {
                                ui.label("hello");
                                body_rect = ui.min_rect();
                            });
                    });
                },
            );
            let names: Vec<String> = out
                .platform_output
                .accesskit_update
                .map(|u| {
                    u.nodes
                        .iter()
                        .filter_map(|(_, n)| n.label().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            assert!(names.iter().any(|n| n == "Prowl"), "{skin:?}: {names:?}");
            assert!(
                body_rect.width() <= 300.0 && body_rect.height() <= 200.0,
                "{skin:?}: {body_rect:?}"
            );
        }
    }
}
