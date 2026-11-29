//! Text fields and search fields (task K1).
//!
//! The editing is egui's `TextEdit` (so IME composition, selection and the caret behave as everywhere else in the
//! window); this file draws the surface around it from tokens and names it for a reader. A search field adds a magnifier
//! and, once there is text, a clear button.

use crate::button::{
    ControlSize, Look, MIN_TARGET, Resolved, State, control_h_for, drawn_rect_for, lerp,
    paint_ring, publish, radius_for, resolve, rgb,
};
use crate::egui::{
    self, Align, Color32, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui,
    Vec2, accesskit,
};
use bevy_ui_core::tokens::{Rgb, SPACING, Tokens};

/// The 2 px bottom edge that marks a focused field in the Windows skin, inside `outer`; `None` in every other skin and in the High
/// contrast theme (whose ring stays).
pub fn focus_edge(ctx: &egui::Context, outer: Rect, t: &Tokens) -> Option<Rect> {
    let m = crate::theme::skin_metrics(ctx)?;
    (m.selection_style == bevy_ui_core::skin::SelectionStyle::AccentBar
        && t.theme != bevy_ui_core::tokens::Theme::HighContrast)
        .then(|| {
            Rect::from_min_max(
                Pos2::new(outer.min.x, outer.max.y - FOCUS_EDGE_H),
                outer.max,
            )
        })
}

/// The height of the Windows focus edge.
pub const FOCUS_EDGE_H: f32 = 2.0;

/// The colours of a field in one state. `Pressed` reads as focus (a click lands focus), `Busy` as rest.
pub fn look(t: &Tokens, state: State) -> Look {
    if t.kde_flat {
        return kde_look(t, state);
    }
    if t.windows_fluent {
        return windows_look(t, state);
    }
    if t.gnome_flat {
        // The GNOME flat pair (spec `g2-gnome.md` 6.3): the field fill (1.6) with no stroke, a step lighter under the pointer. Focus is
        // the 2 px ring around the field.
        let fill = match state {
            State::Hover => crate::button::lerp(t.input, t.text, 0.04),
            _ => t.input,
        };
        return Look {
            fill: Some(fill),
            text: if state == State::Disabled {
                t.text_dim
            } else {
                t.text
            },
            edge: None,
        };
    }
    if t.macos_glass {
        // Recessed fill, no stroke (spec 6.5); the hover step is the hover wash. Focus is the ring around the field.
        let fill = match state {
            State::Hover => crate::button::over(
                crate::button::stack(&[
                    crate::button::glass_field_layer(t),
                    (
                        crate::button::glass_secondary_layer(t).0,
                        crate::button::GLASS_HOVER_STEP,
                    ),
                ]),
                t.panel_top,
            ),
            _ => t.input,
        };
        return Look {
            fill: Some(fill),
            text: if state == State::Disabled {
                t.text_dim
            } else {
                t.text
            },
            edge: None,
        };
    }
    match state {
        State::Rest | State::Busy => Look {
            fill: Some(crate::button::input_fill(t)),
            text: t.text,
            edge: Some(t.border),
        },
        State::Hover => Look {
            fill: Some(t.hover),
            text: t.text,
            edge: Some(t.border),
        },
        // The focus mark is the ring around the field, so the edge stays the control border: an accent edge inside an accent ring
        // read as one thick double ring.
        State::Focus | State::Pressed => Look {
            fill: Some(crate::button::input_fill(t)),
            text: t.text,
            edge: Some(t.border),
        },
        State::Disabled => Look {
            fill: Some(crate::button::input_fill(t)),
            text: t.text_dim,
            edge: Some(t.border),
        },
    }
}

/// The text box of the Windows Fluent pair (spec `g3-windows.md` 6.3): the text box fill (dark `#383838`, light white) with the card
/// hairline (1.3) round it, one step lighter under the pointer (`#3d3d3d`, `#f9f9f9`), and while focused the fill dark `#1f1f1f`
/// (light stays white). The 1 px strong bottom line (1.13) and the 2 px accent line of focus are drawn by `show`. Disabled is the
/// fill at 0.8 and the text at 0.36 over it (6.4).
pub fn windows_look(t: &Tokens, state: State) -> Look {
    let dark = t.scheme != bevy_ui_core::tokens::Scheme::Light;
    let rest = t.input;
    let (fill, text) = match state {
        State::Hover => (
            if dark {
                [0x3d, 0x3d, 0x3d]
            } else {
                [0xf9, 0xf9, 0xf9]
            },
            t.text,
        ),
        State::Focus | State::Pressed => (if dark { [0x1f, 0x1f, 0x1f] } else { rest }, t.text),
        State::Disabled => {
            let fill = lerp(t.panel_top, rest, crate::button::WINDOWS_DISABLED_FILL);
            (
                fill,
                lerp(fill, t.text, crate::button::WINDOWS_DISABLED_TEXT),
            )
        }
        State::Rest | State::Busy => (rest, t.text),
    };
    Look {
        fill: Some(fill),
        text,
        edge: Some(t.line),
    }
}

/// The field and the closed select of the KDE Breeze pair (spec `g4-kde.md` 6.3): the field fill (1.6) with a 1 px frame (1.5), the
/// accent frame under the pointer, and while focused the 2 px ring (drawn by `show`) over the frame. Disabled is the content and the
/// frame at 0.5 over the pane (6.1).
pub fn kde_look(t: &Tokens, state: State) -> Look {
    let off = crate::button::KDE_DISABLED_ALPHA;
    match state {
        State::Disabled => Look {
            fill: Some(t.input),
            text: crate::button::kde_disabled_text(t.input, t.text),
            edge: Some(lerp(t.panel_top, t.line, off)),
        },
        State::Hover | State::Pressed => Look {
            fill: Some(t.input),
            text: t.text,
            edge: Some(t.accent),
        },
        State::Rest | State::Busy | State::Focus => Look {
            fill: Some(t.input),
            text: t.text,
            edge: Some(t.line),
        },
    }
}

/// The placeholder colour: the dim text, at least 4.5:1 on the field fill in every state.
pub fn placeholder_color(t: &Tokens) -> Rgb {
    t.text_dim
}

/// The fill behind selected text: the well washed with the accent, light enough that the text still reads (4.5:1).
pub fn selection_fill(t: &Tokens) -> Rgb {
    lerp(crate::button::input_fill(t), t.accent, 0.25)
}

pub struct TextField<'a> {
    text: &'a mut String,
    hint: &'a str,
    name: &'a str,
    search: bool,
    enabled: bool,
    forced: Option<State>,
    width: Option<f32>,
    salt: egui::Id,
    secret: bool,
    size: ControlSize,
}

/// The alpha (of 255) of the 1 px inner shadow along the top edge of a glass field.
pub const GLASS_FIELD_SHADE_DARK: u8 = 60;
pub const GLASS_FIELD_SHADE_LIGHT: u8 = 26;
/// How much of the shade each of the three top rows of a glass field keeps.
pub const GLASS_FIELD_SHADE_FADE: [f32; 3] = [1.0, 0.5, 0.2];

impl<'a> TextField<'a> {
    /// A single line field. `name` is what a screen reader says (a placeholder is not a name).
    pub fn new(text: &'a mut String, name: &'a str) -> Self {
        debug_assert!(!name.trim().is_empty(), "a field needs an accessible name");
        TextField {
            text,
            hint: "",
            name,
            search: false,
            enabled: true,
            forced: None,
            width: None,
            salt: egui::Id::new(("kit-field", name)),
            secret: false,
            size: ControlSize::Regular,
        }
    }

    /// A search field: magnifier, and a clear button while there is text.
    pub fn search(text: &'a mut String, name: &'a str) -> Self {
        let mut f = TextField::new(text, name);
        f.search = true;
        f
    }

    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// A secret field (a client secret, a token): the text is drawn as dots, and copying it out is blocked.
    pub fn secret(mut self) -> Self {
        self.secret = true;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The control size (`ControlSize`): Regular unless said; Large only differs in the macOS glass pair.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Draw a fixed state (kit board, screenshots).
    pub fn state(mut self, state: State) -> Self {
        self.forced = Some(state);
        self
    }

    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.salt = egui::Id::new(salt);
        self
    }

    /// Show the field. The response is the text edit's: `changed()` says the text changed (a clear counts).
    pub fn show(self, ui: &mut Ui, t: &Tokens) -> Response {
        let enabled = self.enabled && self.forced != Some(State::Disabled);
        let w = self
            .width
            .unwrap_or(220.0)
            .min(ui.available_width().max(MIN_TARGET));
        let (_, outer) = ui.allocate_space(Vec2::new(w, control_h_for(ui.ctx(), self.size)));
        let pad = SPACING[1];
        let lead = if self.search {
            if crate::controls::is_capsule(ui.ctx()) {
                // The capsule's radius, then the icon, then a gap: the text starts after the magnifier.
                outer.height() / 2.0 + crate::controls::COMPACT_INK + crate::controls::ICON_GAP
                    - pad
            } else {
                20.0
            }
        } else {
            0.0
        };
        let clear_w = MIN_TARGET;
        let show_clear = self.search && enabled && !self.text.is_empty();
        let trail = if self.search && enabled { clear_w } else { pad };
        let inner = Rect::from_min_max(
            Pos2::new(outer.min.x + pad + lead, outer.min.y),
            Pos2::new(outer.max.x - trail, outer.max.y),
        );
        let bg = ui.painter().add(egui::Shape::Noop);

        let sel = rgb(selection_fill(t));
        let hint = RichText::new(self.hint)
            .color(rgb(placeholder_color(t)))
            .size(crate::theme::sizes(ui.ctx()).body);
        let text_color = if enabled {
            rgb(t.text)
        } else if t.windows_fluent {
            rgb(windows_look(t, State::Disabled).text)
        } else if t.kde_flat {
            rgb(kde_look(t, State::Disabled).text)
        } else {
            rgb(t.text_dim)
        };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
        {
            let v = &mut child.style_mut().visuals;
            v.selection.bg_fill = sel;
            v.selection.stroke = Stroke::new(0.0, Color32::TRANSPARENT);
            v.text_cursor.stroke = Stroke::new(1.5, rgb(t.text));
        }
        let mut resp = child.add(
            TextEdit::singleline(self.text)
                .password(self.secret)
                .id_salt(self.salt)
                .frame(false)
                .margin(egui::Margin::ZERO)
                .interactive(enabled)
                .hint_text(hint)
                .text_color(text_color)
                .font(egui::FontId::proportional(
                    crate::theme::sizes(ui.ctx()).body,
                ))
                .vertical_align(Align::Center)
                .desired_width(inner.width())
                // The edit fills the control, so a press anywhere in the 32 px box focuses it (it was one text row tall).
                .min_size(Vec2::new(inner.width(), inner.height())),
        );

        // The clear button sits in the right inset, drawn and sensed after the edit so a click on it is its own.
        if self.search && enabled {
            let clear_rect = Rect::from_min_size(
                Pos2::new(
                    outer.max.x - clear_w,
                    outer.min.y + (outer.height() - clear_w) / 2.0,
                ),
                Vec2::splat(clear_w),
            );
            if show_clear {
                let cr = ui.interact(clear_rect, self.salt.with("clear"), Sense::click());
                let c = clear_rect.center();
                if cr.hovered() {
                    ui.painter().circle_filled(c, 9.0, rgb(t.segment));
                }
                crate::icons::paint_fixed(
                    ui.painter(),
                    crate::icons::Icon::Close,
                    c,
                    crate::icons::em_for_ink(crate::icons::Icon::Close, 9.0),
                    rgb(if cr.hovered() { t.text } else { t.text_dim }),
                );
                if cr.has_focus() {
                    paint_ring(ui, clear_rect.shrink(2.0), t, egui::CornerRadius::same(10));
                }
                publish(
                    ui,
                    &cr,
                    accesskit::Role::Button,
                    "Clear search",
                    true,
                    false,
                    |_| {},
                );
                if cr.clicked() {
                    self.text.clear();
                    resp.mark_changed();
                    resp.request_focus();
                }
            }
        }

        let hovered = ui.rect_contains_pointer(outer);
        let focus = resp.has_focus();
        let r = match self.forced {
            Some(_) => resolve(&resp, enabled, false, self.forced),
            None => Resolved {
                state: if !enabled {
                    State::Disabled
                } else if focus {
                    State::Focus
                } else if hovered {
                    State::Hover
                } else {
                    State::Rest
                },
                ring: enabled && focus,
            },
        };
        let lk = look(
            t,
            if r.ring && r.state == State::Rest {
                State::Focus
            } else {
                r.state
            },
        );
        let shape = drawn_rect_for(ui.ctx(), outer, self.size);
        // A search field in the capsule family is a capsule, so it is of the family of the cluster and the buttons beside it
        // (`controls::field_radius`); every other field keeps the skin's radius.
        let corner = crate::controls::field_radius(ui.ctx(), shape.height(), self.search)
            .unwrap_or_else(|| radius_for(ui.ctx(), shape.height(), self.size));
        if t.macos_glass {
            // Translucent recessed fill over whatever the field sits on, no stroke, and a 1 px shadow along the inside of the top edge.
            let hover = matches!(r.state, State::Hover);
            let layers = if hover {
                vec![
                    crate::button::glass_field_layer(t),
                    (
                        crate::button::glass_secondary_layer(t).0,
                        crate::button::GLASS_HOVER_STEP,
                    ),
                ]
            } else {
                vec![crate::button::glass_field_layer(t)]
            };
            ui.painter().set(
                bg,
                egui::Shape::Vec(vec![
                    egui::epaint::RectShape::filled(
                        shape,
                        corner,
                        crate::button::render_layer(crate::button::stack(&layers), t.panel_top),
                    )
                    .into(),
                ]),
            );
            let radius = f32::from(corner.nw);
            // Black 24 percent in the dark theme; in the light one the fill is only black 5 percent over a white pane, so the shadow that
            // makes it read as a well is stronger (black 20 percent).
            let shade = if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
                GLASS_FIELD_SHADE_DARK
            } else {
                GLASS_FIELD_SHADE_LIGHT
            };
            // The shade fades over `GLASS_FIELD_SHADE_FADE` rows (full, then 50 and 20 percent of it). Every row stops where the rounded
            // fill's own edge is at that row (the circle of the corner, half a pixel in), so the shade ends in the same curve as the fill:
            // no left or right line, and no square nub of unshaded fill at the corner.
            for (row, k) in GLASS_FIELD_SHADE_FADE.iter().enumerate() {
                let y = shape.min.y + 0.5 + row as f32;
                let dy = (radius - (row as f32 + 0.5)).max(0.0);
                let inset = radius - (radius * radius - dy * dy).max(0.0).sqrt() + 0.5;
                ui.painter().line_segment(
                    [
                        Pos2::new(shape.min.x + inset, y),
                        Pos2::new(shape.max.x - inset, y),
                    ],
                    Stroke::new(
                        1.0,
                        crate::button::render_layer(
                            ([0; 3], f32::from(shade) / 255.0 * k),
                            crate::button::over(crate::button::glass_field_layer(t), t.panel_top),
                        ),
                    ),
                );
            }
            crate::button::record_control_r(ui.ctx(), "field", shape, f32::from(corner.nw));
        } else if t.windows_fluent {
            // The text box fill, the card hairline and a 1 px strong line along the bottom edge (spec 6.3); the 2 px accent line of focus
            // is drawn over it below.
            let cr = f32::from(corner.sw);
            let mut shapes: Vec<egui::Shape> = vec![
                egui::epaint::RectShape::filled(shape, corner, rgb(lk.fill.unwrap_or(t.input)))
                    .into(),
                egui::epaint::RectShape::stroke(
                    shape,
                    corner,
                    Stroke::new(1.0, rgb(lk.edge.unwrap_or(t.line))),
                    StrokeKind::Inside,
                )
                .into(),
            ];
            if !r.ring {
                let y = shape.max.y - 0.5;
                shapes.push(egui::Shape::line_segment(
                    [
                        Pos2::new(shape.min.x + cr, y),
                        Pos2::new(shape.max.x - cr, y),
                    ],
                    Stroke::new(1.0, rgb(t.border)),
                ));
            }
            ui.painter().set(bg, egui::Shape::Vec(shapes));
            crate::button::record_control_r(ui.ctx(), "field", shape, f32::from(corner.nw));
        } else if t.gnome_flat {
            // A flat fill and never a stroke (spec 6.3).
            ui.painter().set(
                bg,
                egui::Shape::Vec(vec![
                    egui::epaint::RectShape::filled(shape, corner, rgb(lk.fill.unwrap_or(t.input)))
                        .into(),
                ]),
            );
            crate::button::record_control_r(ui.ctx(), "field", shape, f32::from(corner.nw));
        } else {
            ui.painter().set(
                bg,
                egui::Shape::Vec(vec![
                    egui::epaint::RectShape::filled(
                        shape,
                        corner,
                        rgb(lk.fill.unwrap_or(crate::button::input_fill(t))),
                    )
                    .into(),
                    egui::epaint::RectShape::stroke(
                        shape,
                        corner,
                        Stroke::new(1.0, rgb(lk.edge.unwrap_or(t.border))),
                        StrokeKind::Inside,
                    )
                    .into(),
                ]),
            );
            if t.kde_flat {
                crate::button::record_control_r(ui.ctx(), "field", shape, f32::from(corner.nw));
            }
        }
        if self.search {
            // The magnifier is the icon font's, at the table's ink for the field's size, inset by the capsule's padding.
            let m = crate::controls::metrics(ui.ctx(), crate::controls::Size::Compact);
            let inset = if crate::controls::is_capsule(ui.ctx()) {
                (shape.height() / 2.0).max(pad + m.ink / 2.0)
            } else {
                pad + 6.0
            };
            let c = Pos2::new(shape.min.x + inset, shape.center().y);
            crate::icons::paint_fixed(
                ui.painter(),
                crate::icons::Icon::Search,
                c,
                crate::icons::em_for_ink(crate::icons::Icon::Search, m.ink),
                rgb(t.text_dim),
            );
        }
        if r.ring {
            if let Some(edge) = focus_edge(ui.ctx(), shape, t) {
                // The Windows skin: focus is a 2 px accent line along the bottom edge, not a ring around the field.
                if t.windows_fluent {
                    crate::button::record_control(ui.ctx(), "field-focus-edge", edge);
                }
                ui.painter().rect_filled(
                    edge,
                    egui::CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: corner.sw,
                        se: corner.se,
                    },
                    rgb(crate::theme::selection_accent(ui.ctx(), t)),
                );
            } else {
                paint_ring(ui, shape, t, corner);
            }
        }

        let (name, search) = (self.name, self.search);
        let role = if search {
            accesskit::Role::SearchInput
        } else {
            accesskit::Role::TextInput
        };
        crate::a11y::publish_at(ui.ctx(), resp.id, outer, false, role, name, |n| {
            if !enabled {
                n.set_disabled();
            }
        });
        resp
    }
}
