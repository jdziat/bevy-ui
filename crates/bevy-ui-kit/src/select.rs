//! Select and dropdown controls (task K1).
//!
//! The closed control looks like a secondary button with the current option and a chevron. Click, Enter, Space or the
//! Down arrow opens a list below it; Up and Down move the highlight, Enter or a click chooses, Escape closes. A reader
//! gets a combo box with its value and expanded state, and a list option per row with its selected state.

use crate::button::{
    ControlSize, Kind, MIN_TARGET, Motion, State, control_h_for, drawn_rect_for,
    look as button_look, paint_ring, publish, radius_for, resolve, rgb,
};
use crate::egui::{
    self, Align, FontId, Key, Layout, Modifiers, Pos2, Rect, Response, Sense, SetOpenCommand,
    Stroke, StrokeKind, Ui, Vec2, accesskit,
};
use bevy_ui_core::tokens::{SPACING, Tokens};

/// The id salt the sidebar gives its sort select; the Windows pair draws that one without an outline (`g3-windows.md` 5.1).
pub const SIDEBAR_SORT_SALT: &str = "sb-sort-select";

/// A dropdown over a fixed list of option names. The chosen option is an index the caller owns.
pub struct Select<'a> {
    name: &'a str,
    options: &'a [&'a str],
    enabled: bool,
    forced: Option<State>,
    width: f32,
    salt: Option<egui::Id>,
    size: ControlSize,
}

/// The box the glass pop-up button's chevron pair sits in (spec 6.6, `chevron.up.chevron.down`), 16 px square.
pub const GLASS_CHEVRON_BOX: f32 = 16.0;

/// Two small chevrons stacked, one pointing up above one pointing down, in a 16 px box at the right of `rect`, drawn with strokes.
fn paint_updown_chevrons(ui: &Ui, rect: Rect, col: egui::Color32) {
    let c = Pos2::new(rect.max.x - 6.0 - GLASS_CHEVRON_BOX / 2.0, rect.center().y);
    // The icon font's up-and-down carets pair (a sort mark), one weight with every other icon.
    crate::icons::paint_fixed(
        ui.painter(),
        crate::icons::Icon::CaretUpDown,
        c,
        crate::icons::em_for_ink(crate::icons::Icon::CaretUpDown, 12.0),
        col,
    );
}

/// The box the GNOME select's `pan-down` glyph sits in (spec `g2-gnome.md` 6.3), 16 px square, 12 px from the right edge.
pub const GNOME_PAN_DOWN: f32 = 16.0;

/// The `pan-down` glyph: one chevron pointing down in a 16 px box 12 px from the right of `rect`, drawn with strokes.
fn paint_pan_down(ui: &Ui, rect: Rect, col: egui::Color32) {
    let c = Pos2::new(rect.max.x - 12.0 - GNOME_PAN_DOWN / 2.0, rect.center().y);
    crate::icons::paint_fixed(
        ui.painter(),
        crate::icons::Icon::CaretDown,
        c,
        crate::icons::em_for_ink(crate::icons::Icon::CaretDown, 9.0),
        col,
    );
}

/// The box the KDE select's `pan-down` glyph sits in (spec `g4-kde.md` 6.3), 16 px square, 8 px from the right edge.
pub const KDE_PAN_DOWN: f32 = 16.0;

/// The `pan-down` glyph of the KDE select: one chevron pointing down in a 16 px box 8 px from the right of `rect`.
fn paint_kde_pan_down(ui: &Ui, rect: Rect, col: egui::Color32) {
    let c = Pos2::new(rect.max.x - 8.0 - KDE_PAN_DOWN / 2.0, rect.center().y);
    crate::icons::paint_fixed(
        ui.painter(),
        crate::icons::Icon::CaretDown,
        c,
        crate::icons::em_for_ink(crate::icons::Icon::CaretDown, 9.0),
        col,
    );
}

/// The box the Windows Fluent combo box's chevron sits in (spec `g3-windows.md` 6.3), 12 px square, 12 px from the right edge.
pub const WINDOWS_CHEVRON_BOX: f32 = 12.0;

/// The chevron of the Windows Fluent combo box: one down chevron in a 12 px box 12 px from the right of `rect`.
fn paint_windows_chevron(ui: &Ui, rect: Rect, col: egui::Color32) {
    let c = Pos2::new(
        rect.max.x - 12.0 - WINDOWS_CHEVRON_BOX / 2.0,
        rect.center().y,
    );
    crate::icons::paint_fixed(
        ui.painter(),
        crate::icons::Icon::CaretDown,
        c,
        crate::icons::em_for_ink(crate::icons::Icon::CaretDown, 9.0),
        col,
    );
}

/// Height of one row of the open list.
pub const ROW_H: f32 = 28.0;

impl<'a> Select<'a> {
    /// `name` is what a reader says for the control ("Theme"); the value it holds is the chosen option.
    pub fn new(name: &'a str, options: &'a [&'a str]) -> Self {
        debug_assert!(!name.trim().is_empty(), "a select needs an accessible name");
        debug_assert!(!options.is_empty(), "a select needs at least one option");
        Select {
            name,
            options,
            enabled: true,
            forced: None,
            width: 180.0,
            salt: None,
            size: ControlSize::Regular,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(MIN_TARGET);
        self
    }

    /// The control size (`ControlSize`): Regular unless said; Large only differs in the macOS glass pair.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Draw a fixed state of the closed control (kit board, screenshots).
    pub fn state(mut self, state: State) -> Self {
        self.forced = Some(state);
        self
    }

    pub fn id_salt(mut self, salt: impl std::hash::Hash) -> Self {
        self.salt = Some(egui::Id::new(salt));
        self
    }

    /// The select of the sidebar head ("Sort agents", the salt `SIDEBAR_SORT_SALT`) draws no outline in the Windows pair.
    fn flat_in_head(&self) -> bool {
        self.salt == Some(egui::Id::new(SIDEBAR_SORT_SALT))
    }

    /// Show the control. The response is the closed control's; `changed()` says `selected` moved.
    pub fn show(self, ui: &mut Ui, t: &Tokens, _motion: Motion, selected: &mut usize) -> Response {
        if self.options.is_empty() {
            // Nothing to choose from: an inert, empty box of the control's size, and no panic on `len() - 1`.
            return ui.allocate_response(
                Vec2::new(self.width, control_h_for(ui.ctx(), self.size)),
                Sense::hover(),
            );
        }
        *selected = (*selected).min(self.options.len() - 1);
        let enabled = self.enabled && self.forced != Some(State::Disabled);
        let (id, rect) =
            ui.allocate_space(Vec2::new(self.width, control_h_for(ui.ctx(), self.size)));
        let id = self.salt.map_or(id, |s| ui.make_persistent_id(s));
        let mut resp = ui.interact(
            rect,
            id,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        // The hit rect is the slot (24 px at the least); the box is drawn at the skin's control height, centred in it.
        let rect = drawn_rect_for(ui.ctx(), rect, self.size);
        let popup_id = resp.id.with("popup");
        crate::popover::note_anchor(ui.ctx(), &format!("select:{}", self.name), resp.rect);
        let open = enabled
            && ui
                .data(|d| d.get_temp::<bool>(popup_id.with("open-flag")))
                .unwrap_or(false);

        // Down arrow on the focused closed control opens it, like a click does.
        let mut command = resp.clicked().then_some(SetOpenCommand::Toggle);
        if enabled
            && resp.has_focus()
            && !open
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown))
        {
            command = Some(SetOpenCommand::Bool(true));
        }

        let r = resolve(&resp, enabled, false, self.forced);
        let state = if open { State::Pressed } else { r.state };
        // The KDE select is the field (spec 6.3): the field fill, a 1 px frame and the accent frame under the pointer or while open.
        let lk = if t.kde_flat {
            crate::field::kde_look(t, state)
        } else {
            button_look(t, Kind::Secondary, state)
        };
        let corner = radius_for(ui.ctx(), rect.height(), self.size);
        let glass = t.macos_glass;
        let gnome = t.gnome_flat;
        let windows = t.windows_fluent;
        let kde = t.kde_flat;
        if ui.is_rect_visible(rect) {
            if kde {
                ui.painter()
                    .rect_filled(rect, corner, rgb(lk.fill.unwrap_or(t.input)));
                if let Some(e) = lk.edge {
                    ui.painter().rect_stroke(
                        rect,
                        corner,
                        Stroke::new(1.0, rgb(e)),
                        StrokeKind::Inside,
                    );
                }
                crate::button::record_control_r(ui.ctx(), "select", rect, f32::from(corner.nw));
            } else if windows {
                // A combo box is a standard button (spec `g3-windows.md` 6.3): its fill and hairline, the darker bottom edge in the
                // light theme.
                ui.painter().rect_filled(
                    rect,
                    corner,
                    rgb(lk.fill.unwrap_or(crate::button::control_fill(t))),
                );
                // The sidebar head's Recent select is a fill with no outline (spec 5.1: "fills, no outlined rects").
                if let Some(e) = lk.edge.filter(|_| !self.flat_in_head()) {
                    crate::button::paint_windows_edge(ui.painter(), rect, corner, t, e, true);
                }
                crate::button::record_control_r(ui.ctx(), "select", rect, f32::from(corner.nw));
            } else if gnome {
                // The field fill and no stroke (spec 6.3).
                ui.painter()
                    .rect_filled(rect, corner, rgb(lk.fill.unwrap_or(t.input)));
                crate::button::record_control_r(ui.ctx(), "select", rect, f32::from(corner.nw));
            } else if glass {
                // A pop-up button (spec 6.6): the Secondary fill (translucent, no stroke).
                let layer = if state == State::Disabled {
                    crate::button::glass_secondary_layer(t)
                } else {
                    crate::button::stack(&crate::button::glass_layers(t, Kind::Secondary, state))
                };
                ui.painter().rect_filled(
                    rect,
                    corner,
                    crate::button::render_layer(layer, t.panel_top),
                );
                crate::button::record_control_r(ui.ctx(), "select", rect, f32::from(corner.nw));
            } else {
                ui.painter().rect_filled(
                    rect,
                    corner,
                    rgb(lk.fill.unwrap_or(crate::button::control_fill(t))),
                );
                if let Some(e) = lk.edge {
                    ui.painter().rect_stroke(
                        rect,
                        corner,
                        Stroke::new(1.0, rgb(e)),
                        StrokeKind::Inside,
                    );
                }
            }
            let pad = SPACING[2];
            let col = if glass && state == State::Disabled {
                let c = t.text;
                egui::Color32::from_rgba_unmultiplied(
                    c[0],
                    c[1],
                    c[2],
                    (crate::button::glass_disabled_alpha(t) * 255.0).round() as u8,
                )
            } else {
                rgb(lk.text)
            };
            // One line held to the room the chevron leaves, with an ellipsis, so a large text never cuts a word in half.
            let mut job = egui::text::LayoutJob::simple_singleline(
                self.options[*selected].to_string(),
                FontId::proportional(crate::theme::sizes(ui.ctx()).body),
                col,
            );
            job.wrap = egui::text::TextWrapping {
                max_width: (rect.width()
                    - 2.0 * pad
                    - if glass {
                        GLASS_CHEVRON_BOX
                    } else if gnome {
                        GNOME_PAN_DOWN
                    } else if windows {
                        WINDOWS_CHEVRON_BOX
                    } else if kde {
                        KDE_PAN_DOWN
                    } else {
                        14.0
                    })
                .max(8.0),
                max_rows: 1,
                break_anywhere: true,
                overflow_character: Some('\u{2026}'),
            };
            let g = ui.painter().layout_job(job);
            ui.painter().galley(
                Pos2::new(rect.min.x + pad, rect.center().y - g.size().y / 2.0),
                g,
                col,
            );
            if glass {
                paint_updown_chevrons(ui, rect, col);
            } else if gnome {
                paint_pan_down(ui, rect, col);
            } else if windows {
                paint_windows_chevron(ui, rect, col);
            } else if kde {
                paint_kde_pan_down(ui, rect, col);
            } else {
                // The chevron: a down caret, or up while open (the icon font's).
                let c = Pos2::new(rect.max.x - pad - 4.0, rect.center().y);
                let icon = if open {
                    crate::icons::Icon::CaretUp
                } else {
                    crate::icons::Icon::CaretDown
                };
                crate::icons::paint_fixed(
                    ui.painter(),
                    icon,
                    c,
                    crate::icons::em_for_ink(icon, 9.0),
                    col,
                );
            }
            if r.ring {
                paint_ring(ui, rect, t, corner);
            }
        }

        let mut chosen: Option<usize> = None;
        let hl_id = popup_id.with("highlight");
        let open_id = popup_id.with("open-flag");
        let want_open = match command {
            Some(SetOpenCommand::Toggle) => !open,
            Some(SetOpenCommand::Bool(b)) => b,
            None => open,
        } && enabled;
        let mut open_now = want_open;
        if want_open {
            // One popup path for every select: anchored to the box, as wide as the box (wider when a label needs it), on the kit surface.
            let label_w = self
                .options
                .iter()
                .map(|o| {
                    let font = FontId::proportional(crate::theme::sizes(ui.ctx()).body);
                    ui.painter()
                        .layout_no_wrap((*o).to_string(), font, egui::Color32::WHITE)
                        .size()
                        .x
                })
                .fold(0.0, f32::max);
            let m = crate::popover::metrics(t);
            let need = label_w
                + SPACING[1]
                + if glass { 14.0 } else { 6.0 }
                + 16.0
                + 2.0 * (f32::from(m.pad) + m.stroke);
            let popover = crate::popover::Popover::new(popup_id, rect)
                .width(rect.width().max(need))
                .gap(if glass { 2.0 } else { crate::popover::GAP });
            let (shown, _) = popover.show(ui.ctx(), t, |ui| {
                ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                    list(
                        ui,
                        t,
                        self.name,
                        self.options,
                        *selected,
                        hl_id,
                        &mut chosen,
                    )
                });
            });
            if let Some(close) = shown.closed {
                open_now = false;
                if close == crate::popover::Close::Escape {
                    resp.request_focus();
                }
            }
        }
        if let Some(i) = chosen {
            if i != *selected {
                *selected = i;
                resp.mark_changed();
            }
            open_now = false;
        }
        if open_now != open || (!open_now && command.is_some()) {
            ui.data_mut(|d| d.insert_temp(open_id, open_now));
            if !open_now {
                ui.data_mut(|d| d.remove_temp::<usize>(hl_id));
                crate::popover::Popover::forget(ui.ctx(), popup_id);
            }
        }

        let expanded = open;
        let value = self.options[*selected];
        publish(
            ui,
            &resp,
            accesskit::Role::ComboBox,
            self.name,
            enabled,
            false,
            |n| {
                n.set_value(value);
                if expanded {
                    n.set_expanded(true);
                } else {
                    n.set_expanded(false);
                }
            },
        );
        resp
    }
}

/// The open list: rows with a chosen mark, a hover wash and a keyboard highlight.
fn list(
    ui: &mut Ui,
    t: &Tokens,
    name: &str,
    options: &[&str],
    selected: usize,
    hl_id: egui::Id,
    chosen: &mut Option<usize>,
) {
    let mut hl: usize = ui.data(|d| d.get_temp(hl_id)).unwrap_or(selected);
    let last = options.len() - 1;
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
        hl = (hl + 1).min(last);
    }
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
        hl = hl.saturating_sub(1);
    }
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
        *chosen = Some(hl);
    }
    ui.data_mut(|d| d.insert_temp(hl_id, hl));
    let list_id = ui.id();
    crate::a11y::publish(ui.ctx(), list_id, accesskit::Role::ListBox, name, |_| {});
    let pad = SPACING[1];
    let font = FontId::proportional(crate::theme::sizes(ui.ctx()).body);
    for (i, opt) in options.iter().enumerate() {
        let w = ui.available_width();
        let row_h = crate::popover::metrics(t).row_h;
        let (id, rect) = ui.allocate_space(Vec2::new(w, row_h));
        let resp = ui.interact(rect, id, Sense::click());
        let is_sel = i == selected;
        let lit = resp.hovered() || i == hl;
        let glass = t.macos_glass;
        let fill = if glass {
            // The Primary fill under the pointer or the keyboard (a Mac menu row), nothing on the chosen row but its check.
            lit.then_some(t.accent)
        } else if lit {
            Some(t.hover)
        } else if is_sel {
            Some(t.segment)
        } else {
            None
        };
        if resp.hovered() {
            hl = i;
            ui.data_mut(|d| d.insert_temp(hl_id, hl));
        }
        let corner = if glass {
            egui::CornerRadius::same(crate::menu::POPOVER_ROW_RADIUS)
        } else {
            egui::CornerRadius::same(
                (crate::theme::control_radius(ui.ctx()) - 2.0)
                    .max(2.0)
                    .round() as u8,
            )
        };
        if glass {
            if fill.is_some() {
                // The Primary fill with white text, radius 4, inset 4 by the popover frame.
                ui.painter()
                    .rect_filled(rect, corner, crate::menu::popover_row_fill(t));
                crate::button::record_control(ui.ctx(), "popover-row", rect);
            }
        } else if let Some(f) = fill {
            ui.painter().rect_filled(rect, corner, rgb(f));
        }
        let ink = if glass && lit {
            crate::menu::popover_row_ink(t)
        } else {
            t.text
        };
        if is_sel && glass {
            // A check mark at the left, in the text colour (no accent bar in the glass pair).
            let c = Pos2::new(rect.min.x + 12.0, rect.center().y);
            crate::icons::paint_fixed(
                ui.painter(),
                crate::icons::Icon::Check,
                c,
                crate::icons::em_for_ink(crate::icons::Icon::Check, 10.0),
                rgb(ink),
            );
        } else if is_sel {
            // A chosen row says so without colour: a 2 px bar on the left edge in the accent.
            let bar = Rect::from_min_size(
                Pos2::new(rect.min.x + 2.0, rect.min.y + 6.0),
                Vec2::new(2.0, row_h - 12.0),
            );
            ui.painter()
                .rect_filled(bar, egui::CornerRadius::same(1), rgb(t.accent));
        }
        let g = ui
            .painter()
            .layout_no_wrap((*opt).to_string(), font.clone(), rgb(ink));
        ui.painter().galley(
            Pos2::new(
                rect.min.x + pad + if glass { 14.0 } else { 6.0 },
                rect.center().y - g.size().y / 2.0,
            ),
            g,
            rgb(ink),
        );
        publish(
            ui,
            &resp,
            accesskit::Role::ListBoxOption,
            opt,
            true,
            false,
            |n| {
                n.set_selected(is_sel);
                n.set_position_in_set(i + 1);
                n.set_size_of_set(options.len());
            },
        );
        if resp.clicked() {
            *chosen = Some(i);
        }
    }
}
