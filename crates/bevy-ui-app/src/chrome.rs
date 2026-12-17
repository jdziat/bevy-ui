//! The window's title bar, per OS.
//!
//! Two modes ([`ChromeMode`]):
//! - `Native`: the OS draws the frame. On macOS the title bar is transparent over the content (the unified look of a native Mac
//!   app): the traffic lights are the system's and the app draws its title and toolbar in the same strip, clear of them.
//! - `Custom`: the window has no system frame and this module draws one in the skin's own style: traffic lights on the left
//!   (macOS), 46 px caption buttons flush right (Windows 11), round discs (GNOME), Breeze slots (KDE). It handles the drag, the
//!   double click that maximises, the resize edges, and names every control for assistive technology.
//!
//! `Auto`, the default, is `Native` on macOS and Windows (their frames are the native look) and `Custom` elsewhere, where GNOME and
//! KDE apps draw their own header bars.
//!
//! The geometry is pure (`layout`, `hit`) and unit tested; `draw` turns it into egui widgets and returns [`ChromeAction`]s for the
//! plugin to apply to the Bevy window.

use bevy::math::CompassOctant;
use bevy_ui_core::skin::{Skin, SkinMetrics, TitlebarButtons};
use bevy_ui_core::tokens::{Rgb, Tokens};
use bevy_ui_kit::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};

/// Who draws the window frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChromeMode {
    /// `Native` on macOS and Windows, `Custom` on Linux and the BSDs.
    #[default]
    Auto,
    Native,
    Custom,
    /// A frameless window whose title bar is the app's own toolbar (`chrome::toolbar`): the toolbar drags the window, maximises it on a
    /// double click, and has the skin's window controls drawn into it. The plugin draws no bar of its own, only the resize edges.
    Unified,
    /// No title bar at all from this crate (a game, a kiosk, or an app that draws its own).
    None,
}

impl ChromeMode {
    /// `Auto` decided for the OS this binary runs on.
    pub fn resolve(self) -> ChromeMode {
        match self {
            ChromeMode::Auto if cfg!(any(target_os = "macos", target_os = "windows")) => {
                ChromeMode::Native
            }
            ChromeMode::Auto => ChromeMode::Custom,
            other => other,
        }
    }
}

/// The height of the macOS title bar strip the content shares with the system's traffic lights.
pub const MAC_NATIVE_BAR_H: f32 = 28.0;
/// The room the system traffic lights take at the left of that strip.
pub const MAC_NATIVE_LIGHTS_W: f32 = 78.0;
/// Width of the resize band along each edge of a custom frame, in logical pixels.
pub const EDGE: f32 = 5.0;
/// How far a corner zone reaches along each edge from the corner.
pub const CORNER: f32 = 12.0;

/// One window control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Control {
    Minimise,
    Maximise,
    Close,
}

impl Control {
    /// The accessible name, in the words of the skin's OS (macOS calls the green button Zoom).
    pub fn label(self, style: TitlebarButtons, maximised: bool) -> &'static str {
        match (self, style, maximised) {
            (Control::Minimise, ..) => "Minimise",
            (Control::Maximise, TitlebarButtons::TrafficLights, _) => "Zoom",
            (Control::Maximise, _, false) => "Maximise",
            (Control::Maximise, _, true) => "Restore",
            (Control::Close, ..) => "Close",
        }
    }
}

/// What a press on the frame asked of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChromeAction {
    DragMove,
    Resize(CompassOctant),
    Minimise,
    ToggleMaximise,
    Close,
}

/// Where the controls and the free part of a bar go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarLayout {
    /// Hit areas, in reading order.
    pub controls: [(Control, Rect); 3],
    /// The part of the bar no control is in: it drags the window, and the app may put a title or toolbar in it.
    pub free: Rect,
    /// Centre the title on the window (macOS, GNOME, KDE) or start it at the left of `free` (Windows).
    pub title_centred: bool,
}

/// The height of the custom bar of `m` at `text_scale`, never under the 24 px target plus air.
pub fn bar_height(m: &SkinMetrics, text_scale: f32) -> f32 {
    let k = if text_scale.is_finite() {
        text_scale.max(1.0)
    } else {
        1.0
    };
    (m.titlebar_height * k).max(32.0).round()
}

/// The layout of a custom bar `bar` in the skin `m`.
pub fn layout(bar: Rect, m: &SkinMetrics, text_scale: f32) -> BarLayout {
    let k = if text_scale.is_finite() {
        text_scale.clamp(1.0, 2.0)
    } else {
        1.0
    };
    let cy = bar.center().y;
    match m.titlebar_button_style {
        TitlebarButtons::TrafficLights => {
            // 12 px lights 8 px apart, each in a hit cell of at least 24 px; the first light's left edge 13 px in.
            let size = m.titlebar_button_size * k;
            let pitch = (size + 8.0 * k).max(24.0);
            let first = (13.0 * k + size / 2.0 - pitch / 2.0).max(0.0);
            let cell = |i: f32| {
                Rect::from_min_size(
                    Pos2::new(bar.left() + first + pitch * i, cy - pitch.max(24.0) / 2.0),
                    Vec2::new(pitch, pitch.max(24.0)),
                )
            };
            let controls = [
                (Control::Close, cell(0.0)),
                (Control::Minimise, cell(1.0)),
                (Control::Maximise, cell(2.0)),
            ];
            let x = controls[2].1.right() + 8.0;
            BarLayout {
                controls,
                free: Rect::from_min_max(Pos2::new(x.min(bar.right()), bar.top()), bar.max),
                title_centred: true,
            }
        }
        TitlebarButtons::Caption => {
            // Windows 11: three 46 x 32 buttons flush with the top right corner, as tall as the bar.
            let w = m.titlebar_button_size * k;
            let x0 = bar.right() - 3.0 * w;
            let cell = |i: f32| {
                Rect::from_min_size(Pos2::new(x0 + w * i, bar.top()), Vec2::new(w, bar.height()))
            };
            BarLayout {
                controls: [
                    (Control::Minimise, cell(0.0)),
                    (Control::Maximise, cell(1.0)),
                    (Control::Close, cell(2.0)),
                ],
                free: Rect::from_min_max(bar.min, Pos2::new(x0.max(bar.left()), bar.bottom())),
                title_centred: false,
            }
        }
        TitlebarButtons::Round | TitlebarButtons::Breeze => {
            // GNOME: 24 px discs 6 apart, 6 from the edge. KDE Breeze: 26 px slots 4 apart, 4 from the edge.
            let (size, gap, margin) = if m.titlebar_button_style == TitlebarButtons::Round {
                (24.0 * k, 6.0 * k, 6.0 * k)
            } else {
                (26.0 * k, 4.0 * k, 4.0 * k)
            };
            let x0 = bar.right() - margin - 3.0 * size - 2.0 * gap;
            let cell = |i: f32| {
                Rect::from_center_size(
                    Pos2::new(x0 + size / 2.0 + (size + gap) * i, cy),
                    Vec2::new(size + gap, bar.height().min(34.0 * k).max(size)),
                )
            };
            BarLayout {
                controls: [
                    (Control::Minimise, cell(0.0)),
                    (Control::Maximise, cell(1.0)),
                    (Control::Close, cell(2.0)),
                ],
                free: Rect::from_min_max(
                    bar.min,
                    Pos2::new((x0 - 8.0 * k).max(bar.left()), bar.bottom()),
                ),
                title_centred: true,
            }
        }
    }
}

/// What is under a point of a window `size` big with a custom frame: a resize band, or nothing. Corners win over edges.
pub fn hit(pos: Pos2, size: Vec2) -> Option<CompassOctant> {
    let (x, y, w, h) = (pos.x, pos.y, size.x, size.y);
    if !(x >= 0.0 && y >= 0.0 && x < w && y < h) {
        return None;
    }
    let (l, r, t, b) = (x < EDGE, x >= w - EDGE, y < EDGE, y >= h - EDGE);
    let (cl, cr, ct, cb) = (x < CORNER, x >= w - CORNER, y < CORNER, y >= h - CORNER);
    use CompassOctant as O;
    if (l && ct) || (t && cl) {
        Some(O::NorthWest)
    } else if (r && ct) || (t && cr) {
        Some(O::NorthEast)
    } else if (l && cb) || (b && cl) {
        Some(O::SouthWest)
    } else if (r && cb) || (b && cr) {
        Some(O::SouthEast)
    } else if t {
        Some(O::North)
    } else if b {
        Some(O::South)
    } else if l {
        Some(O::West)
    } else if r {
        Some(O::East)
    } else {
        None
    }
}

fn cursor_for(o: CompassOctant) -> egui::CursorIcon {
    use CompassOctant as O;
    use egui::CursorIcon as C;
    match o {
        O::North => C::ResizeNorth,
        O::South => C::ResizeSouth,
        O::East => C::ResizeEast,
        O::West => C::ResizeWest,
        O::NorthEast => C::ResizeNorthEast,
        O::NorthWest => C::ResizeNorthWest,
        O::SouthEast => C::ResizeSouthEast,
        O::SouthWest => C::ResizeSouthWest,
    }
}

fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// `a` moved `t` of the way to `b`, solid.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// The state of the frame between frames.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameState {
    pub maximised: bool,
    pub focused: bool,
}

/// What `draw` produced.
#[derive(Debug, Clone)]
pub struct DrawnBar {
    pub actions: Vec<ChromeAction>,
    /// The bar's rect (empty when nothing was drawn).
    pub bar: Rect,
    /// The free part of the bar, for the app's title widgets.
    pub free: Rect,
}

impl Default for DrawnBar {
    fn default() -> Self {
        Self {
            actions: Vec::new(),
            bar: Rect::NOTHING,
            free: Rect::NOTHING,
        }
    }
}

/// The id of the title bar panel.
pub fn bar_id() -> egui::Id {
    egui::Id::new("bevy_ui_app::titlebar")
}

/// What `draw` needs to know about the look and the window.
pub struct Bar<'a> {
    pub mode: ChromeMode,
    pub tokens: &'a Tokens,
    pub metrics: &'a SkinMetrics,
    pub skin: Skin,
    pub text_scale: f32,
    /// Painted in the skin's place for it (`None`: no title).
    pub title: Option<&'a str>,
    pub state: FrameState,
}

/// Draw the title bar and report what was asked.
pub fn draw(ctx: &egui::Context, bar: &Bar) -> DrawnBar {
    let Bar {
        mode,
        tokens,
        metrics: m,
        skin,
        text_scale,
        title,
        state,
    } = *bar;
    let mut out = DrawnBar::default();
    let bar_fill = rgb(tokens.panel_top);
    let text = rgb(tokens.text);
    let line = rgb(tokens.line);
    match mode.resolve() {
        ChromeMode::None | ChromeMode::Auto => out,
        ChromeMode::Native if skin != Skin::MacOs || !cfg!(target_os = "macos") => out,
        ChromeMode::Native => {
            // The macOS unified strip: our title in the bar the system lights sit in.
            let h = MAC_NATIVE_BAR_H;
            let panel = egui::TopBottomPanel::top(bar_id())
                .exact_height(h)
                .show_separator_line(false)
                .frame(egui::Frame::NONE.fill(bar_fill))
                .show(ctx, |ui| {
                    let bar = ui.max_rect();
                    let free = Rect::from_min_max(
                        Pos2::new(bar.left() + MAC_NATIVE_LIGHTS_W, bar.top()),
                        bar.max,
                    );
                    let resp = ui.interact(free, bar_id().with("drag"), Sense::click_and_drag());
                    if resp.double_clicked() {
                        out.actions.push(ChromeAction::ToggleMaximise);
                    } else if resp.drag_started() {
                        out.actions.push(ChromeAction::DragMove);
                    }
                    if let Some(t) = title {
                        paint_title(
                            ui,
                            bar,
                            free,
                            true,
                            t,
                            text,
                            state.focused,
                            m.title_font_size,
                        );
                    }
                    ui.painter()
                        .hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0, line));
                    (bar, free)
                });
            out.bar = panel.inner.0;
            out.free = panel.inner.1;
            out
        }
        ChromeMode::Unified => {
            // The app's toolbar is the bar: on non-macOS it is frameless so draw custom resize edges;
            // macOS keeps its native decorated full-size window frame.
            if !cfg!(target_os = "macos")
                && !state.maximised
                && let Some(a) = edges(ctx)
            {
                out.actions.push(a);
            }
            out
        }
        ChromeMode::Custom => {
            let h = bar_height(m, text_scale);
            let panel = egui::TopBottomPanel::top(bar_id())
                .exact_height(h)
                .show_separator_line(false)
                .frame(egui::Frame::NONE.fill(bar_fill))
                .show(ctx, |ui| {
                    let bar = ui.max_rect();
                    let l = layout(bar, m, text_scale);
                    // The drag region first, so the controls drawn after it win the pointer.
                    let resp = ui.interact(l.free, bar_id().with("drag"), Sense::click_and_drag());
                    if resp.double_clicked() {
                        out.actions.push(ChromeAction::ToggleMaximise);
                    } else if resp.drag_started() {
                        out.actions.push(ChromeAction::DragMove);
                    }
                    if let Some(t) = title {
                        paint_title(
                            ui,
                            bar,
                            l.free,
                            l.title_centred,
                            t,
                            text,
                            state.focused,
                            m.title_font_size,
                        );
                    }
                    for (control, rect) in l.controls {
                        if paint_control(ui, control, rect, m, tokens, state) {
                            out.actions.push(match control {
                                Control::Minimise => ChromeAction::Minimise,
                                Control::Maximise => ChromeAction::ToggleMaximise,
                                Control::Close => ChromeAction::Close,
                            });
                        }
                    }
                    ui.painter()
                        .hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0, line));
                    (bar, l.free)
                });
            out.bar = panel.inner.0;
            out.free = panel.inner.1;
            // The resize bands of a frameless window (not while maximised: the OS would refuse anyway).
            if !state.maximised
                && let Some(a) = edges(ctx)
            {
                out.actions.push(a);
            }
            out
        }
    }
}

/// Resize bands: the cursor over a band, and a press on one.
fn edges(ctx: &egui::Context) -> Option<ChromeAction> {
    let size = ctx.content_rect().size();
    let pos = ctx.input(|i| i.pointer.hover_pos())?;
    let dir = hit(pos, size)?;
    ctx.set_cursor_icon(cursor_for(dir));
    ctx.input(|i| i.pointer.primary_pressed())
        .then_some(ChromeAction::Resize(dir))
}

#[allow(clippy::too_many_arguments)]
fn paint_title(
    ui: &egui::Ui,
    bar: Rect,
    free: Rect,
    centred: bool,
    title: &str,
    text: Color32,
    focused: bool,
    size: f32,
) {
    let color = if focused {
        text
    } else {
        text.gamma_multiply(0.55)
    };
    let font = egui::FontId::new(
        size.max(12.0),
        egui::FontFamily::Name(bevy_ui_kit::theme::SEMIBOLD.into()),
    );
    let galley = ui.painter().layout_no_wrap(title.to_string(), font, color);
    let w = galley.size().x;
    let x = if centred {
        // On the window's centre, slid into the free part when the controls are in the way.
        (bar.center().x - w / 2.0).clamp(
            free.left() + 8.0,
            (free.right() - 8.0 - w).max(free.left() + 8.0),
        )
    } else {
        free.left() + 12.0
    };
    if w > free.width() - 16.0 {
        return;
    }
    let pos = Pos2::new(x, bar.center().y - galley.size().y / 2.0);
    ui.painter().galley(pos, galley, color);
}

/// Draw one control in its skin's style; true when it was clicked.
fn paint_control(
    ui: &mut egui::Ui,
    control: Control,
    rect: Rect,
    m: &SkinMetrics,
    t: &Tokens,
    state: FrameState,
) -> bool {
    let style = m.titlebar_button_style;
    let id = bar_id().with(("control", control as u8));
    let resp = ui.interact(rect, id, Sense::click());
    let label = control.label(style, state.maximised);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let p = ui.painter();
    let bar = rgb(t.panel_top);
    let text = rgb(t.text);
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    let c = rect.center();
    let ring = |p: &egui::Painter, r: Rect| {
        if resp.has_focus() {
            p.rect_stroke(
                r.expand(2.0),
                4.0,
                Stroke::new(2.0, rgb(t.accent)),
                egui::StrokeKind::Outside,
            );
        }
    };
    match style {
        TitlebarButtons::TrafficLights => {
            let r = m.titlebar_button_size / 2.0;
            let fill = if !state.focused && !hovered {
                mix(bar, text, 0.25)
            } else {
                match control {
                    Control::Close => Color32::from_rgb(0xff, 0x5f, 0x57),
                    Control::Minimise => Color32::from_rgb(0xfe, 0xbc, 0x2e),
                    Control::Maximise => Color32::from_rgb(0x28, 0xc8, 0x40),
                }
            };
            let fill = if pressed {
                mix(fill, Color32::BLACK, 0.2)
            } else {
                fill
            };
            p.circle_filled(c, r, fill);
            p.circle_stroke(c, r - 0.25, Stroke::new(0.5, Color32::from_black_alpha(40)));
            // The glyphs show while the pointer is over the group, as on macOS.
            let over_group =
                ui.rect_contains_pointer(rect.expand2(Vec2::new(rect.width() * 2.0, 0.0)));
            if over_group || resp.has_focus() {
                let ink = Color32::from_black_alpha(150);
                glyph(p, control, state.maximised, style, c, 0.55, ink, 1.1);
            }
            ring(p, Rect::from_center_size(c, Vec2::splat(r * 2.0)));
        }
        TitlebarButtons::Caption => {
            let (fill, ink) = match (control, hovered, pressed) {
                (Control::Close, true, false) => {
                    (Some(Color32::from_rgb(0xc4, 0x2b, 0x1c)), Color32::WHITE)
                }
                (Control::Close, true, true) => (
                    Some(mix(bar, Color32::from_rgb(0xc4, 0x2b, 0x1c), 0.9)),
                    Color32::WHITE,
                ),
                (_, true, false) => (Some(mix(bar, text, 0.06)), text),
                (_, true, true) => (Some(mix(bar, text, 0.10)), text),
                _ => (
                    None,
                    if state.focused {
                        text
                    } else {
                        text.gamma_multiply(0.55)
                    },
                ),
            };
            if let Some(f) = fill {
                p.rect_filled(rect, 0.0, f);
            }
            glyph(p, control, state.maximised, style, c, 1.0, ink, 1.0);
            ring(p, rect.shrink(3.0));
        }
        TitlebarButtons::Round => {
            let d = 24.0_f32.min(rect.height());
            let (fill, ink) = match (control, hovered) {
                (Control::Close, true) => (Color32::from_rgb(0xc0, 0x1c, 0x28), Color32::WHITE),
                (_, true) => (mix(bar, text, if pressed { 0.26 } else { 0.18 }), text),
                _ => (mix(bar, text, 0.10), text),
            };
            p.circle_filled(c, d / 2.0, fill);
            glyph(p, control, state.maximised, style, c, 0.8, ink, 1.4);
            ring(p, Rect::from_center_size(c, Vec2::splat(d)));
        }
        TitlebarButtons::Breeze => {
            let s = 26.0_f32.min(rect.height());
            let slot = Rect::from_center_size(c, Vec2::splat(s));
            let (fill, ink) = match (control, hovered) {
                (Control::Close, true) => {
                    (Some(Color32::from_rgb(0xda, 0x44, 0x53)), Color32::WHITE)
                }
                (_, true) => (Some(mix(bar, text, if pressed { 0.2 } else { 0.12 })), text),
                _ => (None, text),
            };
            if let Some(f) = fill {
                if control == Control::Close {
                    p.circle_filled(c, s / 2.0 - 3.0, f);
                } else {
                    p.rect_filled(slot, 3.0, f);
                }
            }
            glyph(p, control, state.maximised, style, c, 1.0, ink, 1.2);
            ring(p, slot);
        }
    }
    resp.clicked()
}

/// The glyph of a control, drawn as strokes so it never depends on a font. `k` scales the 10 px design.
#[allow(clippy::too_many_arguments)]
fn glyph(
    p: &egui::Painter,
    control: Control,
    maximised: bool,
    style: TitlebarButtons,
    c: Pos2,
    k: f32,
    color: Color32,
    width: f32,
) {
    let s = Stroke::new(width, color);
    let v = |x: f32, y: f32| egui::vec2(x * k, y * k);
    match control {
        Control::Minimise => {
            p.line_segment([c + v(-5.0, 0.5), c + v(5.0, 0.5)], s);
        }
        Control::Maximise if style == TitlebarButtons::TrafficLights => {
            // Zoom: two small triangles pointing apart.
            p.line_segment([c + v(-3.5, 3.5), c + v(3.5, -3.5)], s);
            p.line_segment([c + v(3.5, -3.5), c + v(0.0, -3.5)], s);
            p.line_segment([c + v(3.5, -3.5), c + v(3.5, 0.0)], s);
            p.line_segment([c + v(-3.5, 3.5), c + v(0.0, 3.5)], s);
            p.line_segment([c + v(-3.5, 3.5), c + v(-3.5, 0.0)], s);
        }
        Control::Maximise if style == TitlebarButtons::Breeze && !maximised => {
            // Breeze maximise is a chevron.
            p.line_segment([c + v(-5.0, 2.5), c + v(0.0, -2.5)], s);
            p.line_segment([c + v(0.0, -2.5), c + v(5.0, 2.5)], s);
        }
        Control::Maximise if !maximised => {
            p.rect_stroke(
                Rect::from_center_size(c, v(10.0, 10.0)),
                1.0,
                s,
                egui::StrokeKind::Middle,
            );
        }
        Control::Maximise => {
            p.rect_stroke(
                Rect::from_center_size(c + v(-1.0, 1.0), v(8.0, 8.0)),
                1.0,
                s,
                egui::StrokeKind::Middle,
            );
            p.line_segment([c + v(-2.0, -4.0), c + v(5.0, -4.0)], s);
            p.line_segment([c + v(5.0, -4.0), c + v(5.0, 3.0)], s);
        }
        Control::Close => {
            p.line_segment([c + v(-5.0, -5.0), c + v(5.0, 5.0)], s);
            p.line_segment([c + v(-5.0, 5.0), c + v(5.0, -5.0)], s);
        }
    }
}

/// The room the skin's window controls take at the left and at the right of a bar: the macOS lights at the left, a caption group at the
/// right elsewhere. A toolbar that is the title bar keeps this much clear.
pub fn controls_room(m: &SkinMetrics, text_scale: f32) -> (f32, f32) {
    let bar = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, bar_height(m, text_scale)));
    let l = layout(bar, m, text_scale);
    match m.titlebar_button_style {
        TitlebarButtons::TrafficLights => (l.free.left() - bar.left(), 0.0),
        _ => (0.0, bar.right() - l.free.right()),
    }
}

/// Draw the skin's window controls into `bar` (the toolbar's rect) and say what was pressed.
pub fn controls_in(
    ui: &mut egui::Ui,
    bar: Rect,
    tokens: &Tokens,
    m: &SkinMetrics,
    text_scale: f32,
    state: FrameState,
) -> Vec<ChromeAction> {
    let l = layout(bar, m, text_scale);
    let mut actions = Vec::new();
    for (control, rect) in l.controls {
        if paint_control(ui, control, rect, m, tokens, state) {
            actions.push(match control {
                Control::Minimise => ChromeAction::Minimise,
                Control::Maximise => ChromeAction::ToggleMaximise,
                Control::Close => ChromeAction::Close,
            });
        }
    }
    actions
}

/// Draw `toolbar` as the window's title bar. What it does depends on the chrome mode:
/// - `Unified` on macOS: the window keeps its native transparent full-size title bar, so the toolbar leaves room for the system
///   traffic lights, drags by its empty parts and maximises on a double click;
/// - `Unified` elsewhere: the frameless toolbar keeps room for the skin's window controls, draws them, drags the window by its empty
///   parts and maximises on a double click;
/// - `Native` on macOS: room is kept for the system's own traffic lights, and the empty parts still drag;
/// - anything else: just the toolbar.
///
/// The style (capsules on macOS, flat elsewhere) follows the look. Returns what the toolbar reports (`pressed` and so on).
pub fn toolbar(
    ui: &mut egui::Ui,
    look: &bevy_ui_core::look::Look,
    window: &mut crate::WindowChrome,
    motion: bevy_ui_kit::button::Motion,
    toolbar: bevy_ui_kit::toolbar::Toolbar,
) -> bevy_ui_kit::toolbar::Output {
    let mode = window.mode.resolve();
    let macos_native_bar =
        cfg!(target_os = "macos") && matches!(mode, ChromeMode::Native | ChromeMode::Unified);
    let (left, right) = if macos_native_bar {
        (bevy_ui_kit::toolbar::LIGHTS_W, 0.0)
    } else if mode == ChromeMode::Unified {
        controls_room(&look.metrics, look.text_scale)
    } else {
        (0.0, 0.0)
    };
    let out = toolbar
        .style(bevy_ui_kit::toolbar::Style::for_look(&look.tokens))
        .reserve(left, right)
        .show(ui, &look.tokens, motion);
    if matches!(
        mode,
        ChromeMode::Unified | ChromeMode::Native | ChromeMode::Custom
    ) {
        if out.double_clicked {
            window.request(ChromeAction::ToggleMaximise);
        } else if out.drag_started {
            window.request(ChromeAction::DragMove);
        }
    }
    if mode == ChromeMode::Unified && !macos_native_bar {
        let state = FrameState {
            maximised: window.maximised,
            focused: window.focused,
        };
        let actions = controls_in(
            ui,
            out.bar,
            &look.tokens,
            &look.metrics,
            look.text_scale,
            state,
        );
        for a in actions {
            window.request(a);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(w: f32, m: &SkinMetrics) -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(w, bar_height(m, 1.0)))
    }

    #[test]
    fn every_skin_keeps_its_controls_inside_the_bar_and_out_of_the_free_part() {
        for skin in Skin::all() {
            let m = skin.metrics();
            let b = bar(900.0, &m);
            let l = layout(b, &m, 1.0);
            for (c, r) in l.controls {
                assert!(
                    b.expand(0.5).contains_rect(r),
                    "{skin:?} {c:?} {r:?} leaves {b:?}"
                );
                assert!(
                    !l.free.intersects(r.shrink(0.5)),
                    "{skin:?} {c:?} is in the free part"
                );
                assert!(
                    r.width() >= 24.0 && r.height() >= 24.0,
                    "{skin:?} {c:?} is under the 24 px target"
                );
            }
            assert!(l.free.width() > 600.0, "{skin:?} leaves room for the app");
        }
    }

    #[test]
    fn macos_puts_the_lights_left_in_close_minimise_zoom_order_and_the_rest_right() {
        let m = Skin::MacOs.metrics();
        let l = layout(bar(900.0, &m), &m, 1.0);
        let order: Vec<_> = l.controls.iter().map(|c| c.0).collect();
        assert_eq!(
            order,
            [Control::Close, Control::Minimise, Control::Maximise]
        );
        assert!(l.controls[0].1.left() < 20.0);
        for skin in [Skin::Windows, Skin::Gnome, Skin::Kde] {
            let m = skin.metrics();
            let l = layout(bar(900.0, &m), &m, 1.0);
            assert_eq!(l.controls[2].0, Control::Close, "{skin:?} ends in close");
            assert!(
                l.controls[2].1.right() > 880.0,
                "{skin:?} close is at the right edge"
            );
        }
    }

    #[test]
    fn windows_caption_buttons_are_46_wide_and_flush_with_the_corner() {
        let m = Skin::Windows.metrics();
        let b = bar(1000.0, &m);
        let l = layout(b, &m, 1.0);
        for (_, r) in l.controls {
            assert_eq!(r.width(), 46.0);
            assert_eq!(r.top(), 0.0);
        }
        assert_eq!(l.controls[2].1.right(), 1000.0);
        assert!(!l.title_centred);
    }

    #[test]
    fn corners_win_over_edges_and_the_middle_is_not_a_band() {
        let size = Vec2::new(800.0, 600.0);
        assert_eq!(
            hit(Pos2::new(1.0, 1.0), size),
            Some(CompassOctant::NorthWest)
        );
        assert_eq!(
            hit(Pos2::new(799.0, 599.0), size),
            Some(CompassOctant::SouthEast)
        );
        assert_eq!(hit(Pos2::new(400.0, 1.0), size), Some(CompassOctant::North));
        assert_eq!(hit(Pos2::new(0.0, 300.0), size), Some(CompassOctant::West));
        assert_eq!(hit(Pos2::new(400.0, 300.0), size), None);
        assert_eq!(hit(Pos2::new(-1.0, 300.0), size), None);
    }

    #[test]
    fn auto_is_native_on_mac_and_windows_and_custom_elsewhere() {
        let want = if cfg!(any(target_os = "macos", target_os = "windows")) {
            ChromeMode::Native
        } else {
            ChromeMode::Custom
        };
        assert_eq!(ChromeMode::Auto.resolve(), want);
        assert_eq!(ChromeMode::None.resolve(), ChromeMode::None);
    }

    #[test]
    fn the_room_a_toolbar_keeps_is_the_lights_on_macos_and_the_caption_group_elsewhere() {
        let (l, r) = controls_room(&Skin::MacOs.metrics(), 1.0);
        assert!(l > 60.0 && l < 120.0 && r == 0.0, "{l} {r}");
        let (l, r) = controls_room(&Skin::Windows.metrics(), 1.0);
        assert!(
            l == 0.0 && (130.0..=150.0).contains(&r),
            "3 x 46 caption buttons: {l} {r}"
        );
        for skin in [Skin::Gnome, Skin::Kde] {
            let (l, r) = controls_room(&skin.metrics(), 1.0);
            assert!(l == 0.0 && r > 60.0 && r < 140.0, "{skin:?}: {l} {r}");
        }
        // The room grows with the text scale (the controls do).
        let (_, r1) = controls_room(&Skin::Windows.metrics(), 1.0);
        let (_, r2) = controls_room(&Skin::Windows.metrics(), 1.5);
        assert!(r2 > r1, "{r1} {r2}");
    }

    #[test]
    fn the_names_follow_the_os() {
        assert_eq!(
            Control::Maximise.label(TitlebarButtons::TrafficLights, false),
            "Zoom"
        );
        assert_eq!(
            Control::Maximise.label(TitlebarButtons::Caption, false),
            "Maximise"
        );
        assert_eq!(
            Control::Maximise.label(TitlebarButtons::Caption, true),
            "Restore"
        );
    }

    #[test]
    fn a_custom_bar_draws_and_names_its_controls_headless() {
        let ctx = egui::Context::default();
        let t = Tokens::for_look(bevy_ui_core::tokens::Theme::Dark, false, Skin::Windows);
        let m = Skin::Windows.metrics();
        ctx.enable_accesskit();
        // Fonts take effect on the pass after they are set, as in the plugin.
        bevy_ui_kit::theme::install_look_fonts(&ctx, Skin::Windows, false);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let mut drawn = DrawnBar::default();
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            drawn = draw(
                ctx,
                &Bar {
                    mode: ChromeMode::Custom,
                    tokens: &t,
                    metrics: &m,
                    skin: Skin::Windows,
                    text_scale: 1.0,
                    title: Some("Notes"),
                    state: FrameState {
                        focused: true,
                        ..FrameState::default()
                    },
                },
            );
        });
        assert!(drawn.bar.height() >= 32.0);
        let update = out.platform_output.accesskit_update.expect("a tree");
        let names: Vec<String> = update
            .nodes
            .iter()
            .filter_map(|(_, n)| n.label().map(str::to_owned))
            .collect();
        for want in ["Minimise", "Maximise", "Close"] {
            assert!(
                names.iter().any(|n| n == want),
                "{want} is named; have {names:?}"
            );
        }
    }
}
