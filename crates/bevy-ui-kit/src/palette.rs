//! A command palette: a centred floating card with a search field and a filtered list of actions, each with an icon, a title, a dim
//! subtitle and a shortcut at the right. The highlighted row is the accent with white text (selection is the one place blue appears).
//!
//! Keys: Up and Down move through the matches, Enter chooses, Escape closes, typing filters. The caller owns the query and the
//! highlighted row, so the palette can be driven and tested without a window.

use crate::egui::{self, Align2, Key, Pos2, Rect, Sense, Stroke, Vec2};
use crate::icons::{self, Icon};
use crate::pane::rgb;
use bevy_ui_core::tokens::Tokens;

pub const WIDTH: f32 = 520.0;
pub const ROW_H: f32 = 44.0;
pub const FIELD_H: f32 = 44.0;
/// Rows shown before the list scrolls.
pub const MAX_ROWS: usize = 6;
pub const RADIUS: f32 = 14.0;
pub const ROW_RADIUS: f32 = 8.0;

/// One action in the palette.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub icon: Icon,
    pub title: String,
    pub subtitle: String,
    pub shortcut: String,
}

impl Entry {
    pub fn new(icon: Icon, title: &str, subtitle: &str, shortcut: &str) -> Self {
        Self {
            icon,
            title: title.into(),
            subtitle: subtitle.into(),
            shortcut: shortcut.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Open,
    /// The index into the caller's entries of the one chosen.
    Chosen(usize),
    Closed,
}

/// The indices of `entries` that match `query` (case-insensitive, every word of the query in the title or the subtitle), in order.
pub fn matches(entries: &[Entry], query: &str) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            let hay = format!("{} {}", e.title, e.subtitle).to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .map(|(i, _)| i)
        .collect()
}

/// Where the highlight goes after `key`, among `count` matches: Up and Down move and stop at the ends; anything else leaves it.
pub fn step(highlight: usize, count: usize, down: bool, up: bool) -> usize {
    if count == 0 {
        return 0;
    }
    let h = highlight.min(count - 1);
    if down {
        (h + 1).min(count - 1)
    } else if up {
        h.saturating_sub(1)
    } else {
        h
    }
}

pub struct Palette<'a> {
    pub id: &'a str,
    pub placeholder: &'a str,
    pub entries: &'a [Entry],
}

impl<'a> Palette<'a> {
    pub fn new(id: &'a str, entries: &'a [Entry]) -> Self {
        Self {
            id,
            placeholder: "Type a command",
            entries,
        }
    }

    /// Draw the palette for one frame. `query` and `highlight` live with the caller.
    pub fn show(
        self,
        ctx: &egui::Context,
        t: &Tokens,
        query: &mut String,
        highlight: &mut usize,
    ) -> Outcome {
        let found = matches(self.entries, query);
        let (down, up, enter, escape) = ctx.input(|i| {
            (
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::Escape),
            )
        });
        *highlight = step(*highlight, found.len(), down, up);
        if escape {
            return Outcome::Closed;
        }
        if enter {
            if let Some(&i) = found.get(*highlight) {
                return Outcome::Chosen(i);
            }
        }
        let rows = found.len().clamp(1, MAX_ROWS);
        let height = FIELD_H + 1.0 + rows as f32 * ROW_H + 12.0;
        let screen = ctx.content_rect();
        let pos = Pos2::new(
            screen.center().x - WIDTH / 2.0,
            screen.top() + (screen.height() * 0.18).min(160.0),
        );
        let mut out = Outcome::Open;
        egui::Area::new(egui::Id::new((self.id, "palette")))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(WIDTH, height), Sense::hover());
                let p = ui.painter().clone();
                let p = &p;
                p.add(
                    egui::epaint::Shadow {
                        offset: [0, 12],
                        blur: 32,
                        spread: 0,
                        color: egui::Color32::from_black_alpha(110),
                    }
                    .as_shape(rect, RADIUS),
                );
                p.rect_filled(rect, RADIUS, rgb(t.card));
                p.rect_stroke(
                    rect,
                    RADIUS,
                    Stroke::new(1.0, rgb(t.line)),
                    egui::StrokeKind::Inside,
                );
                crate::glass::rim(p, rect, RADIUS, t);
                // The search field.
                let field = Rect::from_min_size(rect.min, Vec2::new(WIDTH, FIELD_H));
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(field.shrink2(Vec2::new(16.0, 8.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let edit = child.add(
                    egui::TextEdit::singleline(query)
                        .hint_text(self.placeholder)
                        .frame(false)
                        .desired_width(WIDTH - 32.0)
                        .font(crate::theme::font_px(
                            ui.ctx(),
                            bevy_ui_core::tokens::type_scale::TITLE,
                        )),
                );
                edit.request_focus();
                p.hline(
                    rect.x_range(),
                    field.bottom(),
                    Stroke::new(1.0, rgb(t.line)),
                );
                if found.is_empty() {
                    p.text(
                        Pos2::new(rect.center().x, field.bottom() + ROW_H / 2.0),
                        Align2::CENTER_CENTER,
                        "No matching command",
                        egui::FontId::proportional(crate::theme::sizes(ui.ctx()).body),
                        rgb(t.text_dim),
                    );
                    return;
                }
                // The visible window of matches keeps the highlight in view.
                let first = highlight
                    .saturating_sub(MAX_ROWS - 1)
                    .min(found.len().saturating_sub(MAX_ROWS));
                for (n, &i) in found.iter().enumerate().skip(first).take(MAX_ROWS) {
                    let row = Rect::from_min_size(
                        Pos2::new(
                            rect.left() + 6.0,
                            field.bottom() + 6.0 + (n - first) as f32 * ROW_H,
                        ),
                        Vec2::new(WIDTH - 12.0, ROW_H - 2.0),
                    );
                    let e = &self.entries[i];
                    let resp = ui.interact(row, egui::Id::new((self.id, "row", i)), Sense::click());
                    resp.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            true,
                            n == *highlight,
                            e.title.as_str(),
                        )
                    });
                    if resp.hovered() && ui.input(|inp| inp.pointer.delta() != Vec2::ZERO) {
                        *highlight = n;
                    }
                    let on = n == *highlight;
                    if on {
                        p.rect_filled(row, ROW_RADIUS, rgb(t.accent));
                    }
                    let (ink, dim) = if on {
                        (rgb(t.on_accent), rgb(t.on_accent).gamma_multiply(0.8))
                    } else {
                        (rgb(t.text), rgb(t.text_dim))
                    };
                    icons::paint(
                        p,
                        e.icon,
                        Pos2::new(row.left() + 20.0, row.center().y),
                        icons::EM,
                        ink,
                    );
                    p.text(
                        Pos2::new(row.left() + 40.0, row.center().y - 8.0),
                        Align2::LEFT_CENTER,
                        &e.title,
                        crate::theme::semibold_font(ui.ctx(), crate::theme::sizes(ui.ctx()).body),
                        ink,
                    );
                    p.text(
                        Pos2::new(row.left() + 40.0, row.center().y + 9.0),
                        Align2::LEFT_CENTER,
                        &e.subtitle,
                        egui::FontId::proportional(crate::theme::sizes(ui.ctx()).caption),
                        dim,
                    );
                    p.text(
                        Pos2::new(row.right() - 14.0, row.center().y),
                        Align2::RIGHT_CENTER,
                        &e.shortcut,
                        egui::FontId::proportional(crate::theme::sizes(ui.ctx()).caption),
                        dim,
                    );
                    if resp.clicked() {
                        out = Outcome::Chosen(i);
                    }
                }
            });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_core::skin::Skin;
    use bevy_ui_core::tokens::Theme;

    fn entries() -> Vec<Entry> {
        vec![
            Entry::new(
                Icon::Play,
                "Launch Agent: Pi",
                "New Pi in feature/roster",
                "\u{2318}1",
            ),
            Entry::new(
                Icon::Play,
                "Launch Agent: Amp",
                "New Amp in feature/roster",
                "\u{2318}2",
            ),
            Entry::new(Icon::Gear, "Open Settings", "Preferences", "\u{2318},"),
        ]
    }

    #[test]
    fn typing_filters_by_every_word_in_the_title_or_subtitle() {
        let e = entries();
        assert_eq!(matches(&e, ""), vec![0, 1, 2]);
        assert_eq!(matches(&e, "launch"), vec![0, 1]);
        assert_eq!(matches(&e, "LAUNCH amp"), vec![1]);
        assert_eq!(matches(&e, "prefer"), vec![2], "the subtitle counts");
        assert!(matches(&e, "zzz").is_empty());
    }

    #[test]
    fn the_highlight_moves_and_stops_at_the_ends() {
        assert_eq!(step(0, 3, true, false), 1);
        assert_eq!(step(2, 3, true, false), 2);
        assert_eq!(step(0, 3, false, true), 0);
        assert_eq!(step(2, 3, false, true), 1);
        assert_eq!(step(9, 3, false, false), 2, "held inside the matches");
        assert_eq!(step(5, 0, true, false), 0);
    }

    fn frame(
        ctx: &egui::Context,
        t: &Tokens,
        q: &mut String,
        h: &mut usize,
        keys: &[Key],
    ) -> Outcome {
        let mut out = Outcome::Open;
        let events = keys
            .iter()
            .map(|k| egui::Event::Key {
                key: *k,
                physical_key: Some(*k),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            })
            .collect();
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
                events,
                ..Default::default()
            },
            |ctx| out = Palette::new("p", &entries_static()).show(ctx, t, q, h),
        );
        out
    }

    fn entries_static() -> Vec<Entry> {
        entries()
    }

    #[test]
    fn keys_choose_move_and_close() {
        let ctx = egui::Context::default();
        let t = Tokens::for_look(Theme::Dark, false, Skin::MacOs);
        crate::theme::install_look_fonts(&ctx, Skin::MacOs, false);
        crate::theme::apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, true);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let (mut q, mut h) = (String::new(), 0usize);
        assert_eq!(frame(&ctx, &t, &mut q, &mut h, &[]), Outcome::Open);
        assert_eq!(
            frame(&ctx, &t, &mut q, &mut h, &[Key::ArrowDown]),
            Outcome::Open
        );
        assert_eq!(h, 1);
        assert_eq!(
            frame(&ctx, &t, &mut q, &mut h, &[Key::Enter]),
            Outcome::Chosen(1)
        );
        assert_eq!(
            frame(&ctx, &t, &mut q, &mut h, &[Key::Escape]),
            Outcome::Closed
        );
        // With a filter that leaves one match, Enter chooses that one whatever the highlight was.
        q = "settings".into();
        h = 0;
        assert_eq!(
            frame(&ctx, &t, &mut q, &mut h, &[Key::Enter]),
            Outcome::Chosen(2)
        );
        // Nothing matches: Enter does nothing.
        q = "zzz".into();
        assert_eq!(
            frame(&ctx, &t, &mut q, &mut h, &[Key::Enter]),
            Outcome::Open
        );
    }

    #[test]
    fn every_match_is_named_for_a_screen_reader() {
        let ctx = egui::Context::default();
        let t = Tokens::for_look(Theme::Dark, false, Skin::MacOs);
        crate::theme::install_look_fonts(&ctx, Skin::MacOs, false);
        crate::theme::apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, true);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        ctx.enable_accesskit();
        let (mut q, mut h) = (String::new(), 0usize);
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0))),
                ..Default::default()
            },
            |ctx| {
                Palette::new("p", &entries_static()).show(ctx, &t, &mut q, &mut h);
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
        for want in ["Launch Agent: Pi", "Launch Agent: Amp", "Open Settings"] {
            assert!(
                names.iter().any(|n| n == want),
                "{want} named; have {names:?}"
            );
        }
    }
}
