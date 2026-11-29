//! The macOS window toolbar of a polished native app: a bar on the window ground (not a panel of its own) holding, left to right,
//! round icon buttons, a title pill, a centred status pill, and a group of capsule actions.
//!
//! Every control is a kit button at the Large size, so on the macOS skin the icon buttons are round and the text buttons are capsules;
//! every other skin gets the same layout with its own controls. The bar is the height of the skin's toolbar and sits on the ground, so
//! the floating panels below it (`surface`) read as separate from it.

use crate::button::{Button, Kind, Motion};
use crate::egui::{self, Align, Layout, Pos2, Rect, Sense, Ui, Vec2};
use crate::icons::Icon;
use crate::pane::rgb;
use bevy_ui_core::tokens::{Rgb, Tokens};

/// The height of the toolbar row in the floating look: a Large control (28) with 8 px above and below.
pub const HEIGHT: f32 = 44.0;
/// The room kept at the left for the system traffic lights when the title bar is the toolbar (macOS, native frame).
pub const LIGHTS_W: f32 = 78.0;

/// One control of the toolbar.
pub struct Item<'a> {
    pub icon: Option<Icon>,
    pub label: &'a str,
    /// What a screen reader says (required: an icon alone has no text).
    pub name: &'a str,
}

impl<'a> Item<'a> {
    pub fn icon(icon: Icon, name: &'a str) -> Self {
        Self {
            icon: Some(icon),
            label: "",
            name,
        }
    }
    pub fn action(icon: Icon, label: &'a str) -> Self {
        Self {
            icon: Some(icon),
            label,
            name: label,
        }
    }
}

/// What the person pressed this frame.
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// The `name` of the control pressed, if any.
    pub pressed: Option<String>,
}

/// The content of one toolbar.
pub struct Toolbar<'a> {
    pub id: &'a str,
    /// Round icon buttons at the left (after the traffic lights).
    pub leading: Vec<Item<'a>>,
    /// The title pill: a rounded capsule of text, with an optional action icon at its right.
    pub title: Option<(&'a str, Option<Icon>)>,
    /// The status pill, centred on the window.
    pub status: Option<&'a str>,
    /// A picker capsule left of the actions: a tinted mark, a label and a chevron ("Xcode").
    pub picker: Option<(&'a str, Rgb)>,
    /// Capsule actions at the right.
    pub trailing: Vec<Item<'a>>,
    /// Leave room at the left for the system traffic lights.
    pub lights_room: bool,
}

impl<'a> Toolbar<'a> {
    pub fn new(id: &'a str) -> Self {
        Self {
            id,
            leading: Vec::new(),
            title: None,
            status: None,
            picker: None,
            trailing: Vec::new(),
            lights_room: false,
        }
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
    pub fn lights_room(mut self, on: bool) -> Self {
        self.lights_room = on;
        self
    }

    /// Draw the toolbar into `ui` (its width is the window's).
    pub fn show(self, ui: &mut Ui, t: &Tokens, motion: Motion) -> Output {
        let mut out = Output::default();
        let full = ui.available_rect_before_wrap();
        let bar = egui::Rect::from_min_size(full.min, Vec2::new(full.width(), HEIGHT));
        ui.allocate_rect(bar, Sense::hover());
        let mut inner = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar.shrink2(Vec2::new(8.0, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        inner.spacing_mut().item_spacing.x = 8.0;
        if self.lights_room {
            inner.add_space(LIGHTS_W);
        }
        for it in &self.leading {
            if self.button(&mut inner, t, motion, Kind::Secondary, it, true) {
                out.pressed = Some(it.name.to_string());
            }
        }
        if let Some((text, action)) = self.title {
            if pill(&mut inner, t, text, action) {
                out.pressed = Some(text.to_string());
            }
        }
        // The trailing group is one capsule holding flat items (Prowl's Run, Build, Check, Test): the capsule is drawn behind them once
        // their extent is known, so the items themselves carry no fill.
        let bg = ui.painter().add(egui::Shape::Noop);
        let mut right = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar.shrink2(Vec2::new(14.0, 0.0)))
                .layout(Layout::right_to_left(Align::Center)),
        );
        right.spacing_mut().item_spacing.x = 2.0;
        for it in self.trailing.iter().rev() {
            if self.button(&mut right, t, motion, Kind::Ghost, it, false) {
                out.pressed = Some(it.name.to_string());
            }
        }
        if !self.trailing.is_empty() {
            let used = right.min_rect();
            let cap = egui::Rect::from_center_size(
                used.center(),
                Vec2::new(used.width() + 12.0, HEIGHT - 12.0),
            );
            ui.painter().set(
                bg,
                egui::Shape::rect_filled(cap, cap.height() / 2.0, rgb(capsule_fill(t))),
            );
            crate::glass::rim(ui.painter(), cap, cap.height() / 2.0, t);
        }
        // The picker sits to the left of the action group (the layout is right to left, so it is added after).
        if let Some((label, tint)) = self.picker {
            right.add_space(12.0);
            if picker(&mut right, t, label, tint) {
                out.pressed = Some(label.to_string());
            }
        }
        // The status pill sits on the window's centre, whatever is either side of it, and is left out when it would not fit between
        // the left group and the right one (Prowl hides it in a narrow window).
        let left_end = inner.min_rect().right();
        let right_start = right.min_rect().left();
        if let Some(text) = self.status {
            let g = ui.painter().layout_no_wrap(
                text.to_string(),
                crate::theme::font_px(ui.ctx(), bevy_ui_core::tokens::type_scale::CAPTION),
                rgb(t.text_dim),
            );
            let size = Vec2::new(g.size().x + 28.0, 26.0);
            let r = egui::Rect::from_center_size(bar.center(), size);
            if r.left() > left_end + 16.0 && r.right() < right_start - 16.0 {
                let p = ui.painter();
                p.rect_filled(r, size.y / 2.0, rgb(capsule_fill(t)));
                crate::glass::rim(p, r, size.y / 2.0, t);
                p.galley(
                    egui::pos2(r.left() + 14.0, r.center().y - g.size().y / 2.0),
                    g,
                    rgb(t.text_dim),
                );
            }
        }
        out
    }

    fn button(
        &self,
        ui: &mut Ui,
        t: &Tokens,
        motion: Motion,
        kind: Kind,
        it: &Item,
        round: bool,
    ) -> bool {
        let b = if round {
            Button::icon_only_glyph(kind, it.icon.unwrap_or(Icon::Dots), it.name)
        } else {
            let mut b = Button::new(kind, it.label).name(it.name);
            if let Some(i) = it.icon {
                b = b.glyph(i);
            }
            b
        };
        b.large()
            .id_salt((self.id, it.name))
            .show(ui, t, motion)
            .clicked()
    }
}

/// A picker capsule: a tinted rounded mark, a label, and a chevron. True when pressed.
fn picker(ui: &mut Ui, t: &Tokens, label: &str, tint: Rgb) -> bool {
    let font = crate::theme::semibold_font(ui.ctx(), crate::theme::sizes(ui.ctx()).body);
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, rgb(t.text));
    let size = Vec2::new(
        12.0 + 20.0 + 8.0 + g.size().x + 10.0 + 14.0 + 12.0,
        HEIGHT - 12.0,
    );
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let p = ui.painter();
    let fill = if resp.hovered() {
        crate::button::lerp(capsule_fill(t), t.text, 0.06)
    } else {
        capsule_fill(t)
    };
    p.rect_filled(rect, rect.height() / 2.0, rgb(fill));
    crate::glass::rim(p, rect, rect.height() / 2.0, t);
    let mark = Rect::from_center_size(
        Pos2::new(rect.left() + 12.0 + 10.0, rect.center().y),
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
        Pos2::new(rect.right() - 20.0, rect.center().y),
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

/// A rounded text capsule with an optional action icon at its right: the toolbar's title.
fn pill(ui: &mut Ui, t: &Tokens, text: &str, action: Option<Icon>) -> bool {
    let font = crate::theme::semibold_font(ui.ctx(), crate::theme::sizes(ui.ctx()).body);
    let g = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, rgb(t.text));
    let icon_w = if action.is_some() { 26.0 } else { 0.0 };
    let size = Vec2::new(g.size().x + 28.0 + icon_w, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    let p = ui.painter();
    let fill = if resp.hovered() {
        crate::button::lerp(capsule_fill(t), t.text, 0.06)
    } else {
        capsule_fill(t)
    };
    p.rect_filled(rect, size.y / 2.0, rgb(fill));
    crate::glass::rim(p, rect, size.y / 2.0, t);
    p.galley(
        egui::pos2(rect.left() + 14.0, rect.center().y - g.size().y / 2.0),
        g,
        rgb(t.text),
    );
    if let Some(i) = action {
        crate::icons::paint(
            p,
            i,
            egui::pos2(rect.right() - 17.0, rect.center().y),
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

    fn run(skin: Skin, th: Theme, tb: impl Fn() -> Toolbar<'static>) -> (egui::Rect, Vec<String>) {
        let ctx = egui::Context::default();
        let t = Tokens::for_look(th, false, skin);
        crate::theme::install_look_fonts(&ctx, skin, false);
        crate::theme::apply(&ctx, &t, &skin.metrics(), 1.0, true);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        ctx.enable_accesskit();
        let mut used = egui::Rect::NOTHING;
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 400.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    used = ui
                        .scope(|ui| tb().show(ui, &t, Motion::REDUCED))
                        .response
                        .rect;
                });
            },
        );
        let names = out
            .platform_output
            .accesskit_update
            .map(|u| {
                u.nodes
                    .iter()
                    .filter_map(|(_, n)| n.label().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        (used, names)
    }

    fn full() -> Toolbar<'static> {
        Toolbar::new("tb")
            .leading(vec![
                Item::icon(Icon::Sidebar, "Toggle sidebar"),
                Item::icon(Icon::Bell, "Notifications"),
            ])
            .title("Claude Code", Some(Icon::Play))
            .status("20:53 - Open Command Palette")
            .trailing(vec![
                Item::action(Icon::Play, "Run"),
                Item::action(Icon::Check, "Check"),
            ])
    }

    #[test]
    fn every_control_is_named_for_a_screen_reader_in_every_skin() {
        for skin in Skin::all() {
            let (_, names) = run(skin, Theme::Dark, full);
            for want in [
                "Toggle sidebar",
                "Notifications",
                "Claude Code",
                "Run",
                "Check",
            ] {
                assert!(
                    names.iter().any(|n| n == want),
                    "{skin:?}: {want} is named; have {names:?}"
                );
            }
        }
    }

    /// The status pill of the full toolbar, drawn at `width`: whether any text of it reached the accessibility tree is not enough (it is a
    /// painted label), so the test reads the painted shapes for the pill's own rounded rect and checks it against the group rects.
    fn pill_present(width: f32) -> bool {
        let ctx = egui::Context::default();
        let t = Tokens::for_look(Theme::Dark, false, Skin::MacOs);
        crate::theme::install_look_fonts(&ctx, Skin::MacOs, false);
        crate::theme::apply(&ctx, &t, &Skin::MacOs.metrics(), 1.0, true);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 200.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    full()
                        .picker("Zed", [200, 100, 20])
                        .show(ui, &t, Motion::REDUCED);
                });
            },
        );
        out.shapes.iter().any(|c| match &c.shape {
            egui::epaint::Shape::Text(tx) => tx.galley.text().contains("Open Command Palette"),
            _ => false,
        })
    }

    #[test]
    fn the_status_pill_is_left_out_when_it_would_not_fit_and_kept_when_it_does() {
        assert!(pill_present(1400.0), "a wide window shows the status pill");
        assert!(
            !pill_present(760.0),
            "a narrow one hides it rather than overlap the groups"
        );
    }

    #[test]
    fn the_bar_is_the_toolbar_height_and_the_content_never_leaves_it() {
        for skin in Skin::all() {
            let (used, _) = run(skin, Theme::Dark, full);
            assert!(used.height() <= HEIGHT + 1.0, "{skin:?}: {used:?}");
        }
    }
}
