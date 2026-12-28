//! Portable native Bevy 0.18 window chrome per OS skin (`ChromeMode`: `Auto`, `Native`, `Custom`, `Unified`, `None`).
//!
//! - `Auto` / `Custom`: frameless window with a portable ECS title bar drawn in the active skin's style
//!   (macOS traffic lights with simultaneous hover glyphs, Windows 11 caption buttons, GNOME round discs,
//!   KDE Breeze slots), drag move, double-click maximise, and named AccessKit window controls — identical on every OS.
//! - `Unified`: frameless window with the active skin's ECS window controls embedded directly inside the toolbar
//!   and live-swapping when the user switches skins at runtime.
//! - `Native`: opt-in OS-drawn window decorations.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::CompassOctant;
use bevy::picking::events::{Click, DragStart, Pointer};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy::ui_widgets::{Activate, Button as CoreButton};
use bevy::window::PrimaryWindow;
use bevy_ui_core::skin::{SkinMetrics, TitlebarButtons};
use bevy_ui_kit::a11y::ax_button;
use bevy_ui_kit::focus::FocusRing;
use bevy_ui_kit::icons::{Icon, icon_node};
use bevy_ui_kit::theme::{BgRole, BorderRole, TextRole, TokenColor, UiTheme, UiWindowActive, rgb};
use bevy_ui_kit::toolbar::{self, ToolbarDoubleClick, ToolbarDragStart, UiToolbar};

/// Who draws the window frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChromeMode {
    /// Portable ECS chrome matching the active skin on every OS (`Custom`).
    #[default]
    Auto,
    /// OS-drawn window decorations (opt-in).
    Native,
    /// Frameless window with an ECS title bar drawn in the active skin's style.
    Custom,
    /// Frameless window where the app's own toolbar is the title bar (`chrome::spawn_toolbar`)
    /// with the active skin's ECS window controls embedded directly inside it.
    Unified,
    /// No title bar from this crate.
    None,
}

impl ChromeMode {
    pub fn resolve(self) -> ChromeMode {
        match self {
            ChromeMode::Auto => ChromeMode::Custom,
            other => other,
        }
    }
}

pub const MAC_NATIVE_BAR_H: f32 = 28.0_f32;
pub const MAC_NATIVE_LIGHTS_W: f32 = 78.0_f32;
pub const EDGE: f32 = 5.0_f32;
pub const CORNER: f32 = 12.0_f32;

const MAC_LIGHT_DIAMETER: f32 = 12.0;
const MAC_LIGHT_HIT: f32 = 24.0;
const MAC_LIGHT_ROOM: f32 = 78.0;

fn traffic_light_insets() -> (f32, f32) {
    // AppKit-like visual insets (12 pt from the left, 7 pt from the top), with
    // larger 24 pt hit targets centred on the discs.
    let extra = (MAC_LIGHT_HIT - MAC_LIGHT_DIAMETER) / 2.0;
    (12.0 - extra, 7.0 - extra)
}

fn controls_slot_node(style: TitlebarButtons) -> Node {
    let (left, top) = traffic_light_insets();
    let on_left = style == TitlebarButtons::TrafficLights;
    Node {
        position_type: PositionType::Absolute,
        left: if on_left { Val::Px(left) } else { Val::Auto },
        right: if on_left { Val::Auto } else { Val::Px(8.0) },
        top: Val::Px(if on_left { top } else { 0.0 }),
        bottom: if on_left { Val::Auto } else { Val::Px(0.0) },
        align_items: AlignItems::Center,
        ..default()
    }
}

/// One window control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Control {
    Minimise,
    Maximise,
    Close,
}

impl Control {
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

/// Action requested of the OS window by chrome or a unified toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChromeAction {
    DragMove,
    Resize(CompassOctant),
    Minimise,
    ToggleMaximise,
    Close,
}

/// Height of the custom title bar for `m` at `text_scale`, never under 32 px.
pub fn bar_height(m: &SkinMetrics, text_scale: f32) -> f32 {
    let k = if text_scale.is_finite() {
        text_scale.max(1.0_f32)
    } else {
        1.0_f32
    };
    (m.titlebar_height * k).max(32.0_f32).round()
}

/// Room kept clear for window controls at `(left, right)` of a unified toolbar.
pub fn controls_room(m: &SkinMetrics, text_scale: f32) -> (f32, f32) {
    let k = if text_scale.is_finite() {
        text_scale.clamp(1.0_f32, 2.0_f32)
    } else {
        1.0_f32
    };
    match m.titlebar_button_style {
        TitlebarButtons::TrafficLights => (MAC_LIGHT_ROOM, 0.0_f32),
        TitlebarButtons::Caption => (0.0_f32, 3.0_f32 * m.titlebar_button_size * k),
        TitlebarButtons::Round | TitlebarButtons::Breeze => (0.0_f32, 108.0_f32 * k),
    }
}

/// Hit-test a frameless window's resize band at `pos` inside `size`. Corners win over edges.
pub fn hit(pos: Vec2, size: Vec2) -> Option<CompassOctant> {
    let (x, y, w, h) = (pos.x, pos.y, size.x, size.y);
    if !(x >= 0.0_f32 && y >= 0.0_f32 && x < w && y < h) {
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

/// Marker on a native ECS window control button (Close / Minimise / Maximise).
#[derive(Component, Clone, Copy, Debug)]
pub struct ChromeControlButton(pub Control);

#[derive(Component, Clone, Copy, Debug)]
struct CaptionMaxSquare;

/// Container around macOS traffic light dots so hovering any light reveals all three glyphs.
#[derive(Component, Clone, Copy, Debug)]
struct TrafficLightCluster;

/// Individual macOS traffic light colored circle.
#[derive(Component, Clone, Copy, Debug)]
struct TrafficLightDisc(Control);

/// Hover symbol (`×`, `−`, `+`) inside a macOS traffic light disc.
#[derive(Component, Clone, Copy, Debug)]
struct TrafficLightGlyph;

/// Marker on the draggable empty region of a custom title bar.
#[derive(Component, Clone, Debug)]
pub struct ChromeDragBar {
    pub last_click_secs: f64,
    title: String,
    built_style: TitlebarButtons,
}

/// Marker on the embedded window-controls overlay inside a [`ChromeMode::Unified`] toolbar so
/// switching skins at runtime swaps traffic lights / caption buttons / GNOME discs / KDE Breeze live.
#[derive(Component, Clone, Copy, Debug)]
struct UnifiedControlsSlot {
    toolbar: Entity,
    built_style: TitlebarButtons,
}

/// Spawn the skin's three window controls (`Close`, `Minimise`, `Maximise`) into `parent`.
pub fn spawn_controls(parent: &mut ChildSpawnerCommands, style: TitlebarButtons, maximised: bool) {
    let order = match style {
        TitlebarButtons::TrafficLights => [Control::Close, Control::Minimise, Control::Maximise],
        _ => [Control::Minimise, Control::Maximise, Control::Close],
    };
    let mut container = parent.spawn((
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(match style {
                TitlebarButtons::Caption | TitlebarButtons::TrafficLights => 0.0_f32,
                _ => 6.0_f32,
            }),
            ..default()
        },
        Hovered::default(),
    ));
    if style == TitlebarButtons::TrafficLights {
        container.insert(TrafficLightCluster);
    }
    container.with_children(|row| {
        for control in order {
            let label = control.label(style, maximised);
            match style {
                TitlebarButtons::TrafficLights => {
                    let (color, glyph) = match control {
                        Control::Close => (Color::srgb_u8(0xff, 0x5f, 0x57), "\u{00d7}"),
                        Control::Minimise => (Color::srgb_u8(0xfe, 0xbc, 0x2e), "\u{2212}"),
                        Control::Maximise => (Color::srgb_u8(0x28, 0xc8, 0x40), "+"),
                    };
                    row.spawn((
                        ChromeControlButton(control),
                        Node {
                            width: Val::Px(MAC_LIGHT_HIT),
                            height: Val::Px(MAC_LIGHT_HIT),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        CoreButton,
                        Hovered::default(),
                        TabIndex(0),
                        FocusRing::inset(),
                        ax_button(label),
                        children![(
                            TrafficLightDisc(control),
                            Node {
                                width: Val::Px(MAC_LIGHT_DIAMETER),
                                height: Val::Px(MAC_LIGHT_DIAMETER),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(0.5_f32)),
                                border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                                ..default()
                            },
                            BackgroundColor(color),
                            BorderColor::all(Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.16_f32)),
                            children![(
                                TrafficLightGlyph,
                                Text::new(glyph),
                                TextFont {
                                    font_size: 9.0_f32,
                                    ..default()
                                },
                                TextColor(Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.65_f32)),
                                Visibility::Hidden,
                            )],
                        )],
                    ));
                }
                TitlebarButtons::Caption => {
                    let mut btn = row.spawn((
                        ChromeControlButton(control),
                        Node {
                            width: Val::Px(46.0_f32),
                            height: Val::Px(32.0_f32),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        CoreButton,
                        Hovered::default(),
                        TabIndex(0),
                        FocusRing::inset(),
                        ax_button(label),
                        BackgroundColor(Color::NONE),
                    ));
                    match control {
                        Control::Minimise => {
                            btn.with_children(|b| {
                                b.spawn(icon_node(Icon::Minus, 13.0_f32, TokenColor::Text));
                            });
                        }
                        Control::Maximise => {
                            // Windows 11 Segoe Fluent Maximize glyph: crisp 10x10 1px square.
                            btn.with_children(|b| {
                                b.spawn((
                                    Node {
                                        width: Val::Px(10.0_f32),
                                        height: Val::Px(10.0_f32),
                                        border: UiRect::all(Val::Px(1.0_f32)),
                                        border_radius: BorderRadius::all(Val::Px(1.5_f32)),
                                        ..default()
                                    },
                                    BorderColor::all(Color::WHITE),
                                    CaptionMaxSquare,
                                ));
                            });
                        }
                        Control::Close => {
                            btn.with_children(|b| {
                                b.spawn(icon_node(Icon::Close, 13.0_f32, TokenColor::Text));
                            });
                        }
                    }
                }
                TitlebarButtons::Round | TitlebarButtons::Breeze => {
                    let ic = match control {
                        Control::Minimise => Icon::Minus,
                        Control::Maximise => Icon::CaretUp,
                        Control::Close => Icon::Close,
                    };
                    let (size, radius) = if style == TitlebarButtons::Round {
                        (24.0_f32, 999.0_f32)
                    } else {
                        (26.0_f32, 4.0_f32)
                    };
                    row.spawn((
                        ChromeControlButton(control),
                        Node {
                            width: Val::Px(size),
                            height: Val::Px(size),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border_radius: BorderRadius::all(Val::Px(radius)),
                            ..default()
                        },
                        CoreButton,
                        Hovered::default(),
                        TabIndex(0),
                        FocusRing::inset(),
                        ax_button(label),
                        BackgroundColor::default(),
                        children![icon_node(ic, 12.0_f32, TokenColor::Text)],
                    ));
                }
            }
        }
    });
}

/// Spawn a custom skin-styled title bar (`ChromeMode::Custom`).
pub fn spawn_custom_titlebar(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    metrics: &SkinMetrics,
    text_scale: f32,
    maximised: bool,
) -> Entity {
    let h = bar_height(metrics, text_scale);
    let style = metrics.titlebar_button_style;

    parent
        .spawn((
            ChromeDragBar {
                last_click_secs: -10.0_f64,
                title: title.to_string(),
                built_style: style,
            },
            Node {
                width: Val::Percent(100.0_f32),
                height: Val::Px(h),
                min_height: Val::Px(h),
                padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(0.0_f32)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::bottom(Val::Px(1.0_f32)),
                ..default()
            },
            BackgroundColor::default(),
            BorderColor::default(),
            BgRole(TokenColor::Panel),
            BorderRole(TokenColor::Line),
        ))
        .with_children(|bar| {
            populate_custom_titlebar(bar, title, style, maximised);
        })
        .id()
}

fn populate_custom_titlebar(
    bar: &mut ChildSpawnerCommands,
    title: &str,
    style: TitlebarButtons,
    maximised: bool,
) {
    let lights_left = style == TitlebarButtons::TrafficLights;
    if lights_left {
        bar.spawn(controls_slot_node(style))
            .with_children(|slot| spawn_controls(slot, style, maximised));
        bar.spawn(Node {
            width: Val::Percent(100.0),
            padding: UiRect::axes(Val::Px(MAC_LIGHT_ROOM), Val::Px(0.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|center| {
            center.spawn((
                Text::new(title.to_string()),
                TextFont::default(),
                TextColor::WHITE,
                TextRole::semibold(),
            ));
        });
    } else {
        bar.spawn((
            Text::new(title.to_string()),
            TextFont::default(),
            TextColor::WHITE,
            TextRole::semibold(),
        ));
        spawn_controls(bar, style, maximised);
    }
}

/// Spawn a [`UiToolbar`] configured as the window's unified title bar.
///
/// Always draws the active skin's portable ECS window controls inside the toolbar in `Unified`
/// mode and wires bare-bar drag & double-click maximise to [`crate::WindowChrome`] on every OS.
pub fn spawn_toolbar(
    parent: &mut ChildSpawnerCommands,
    mode: ChromeMode,
    metrics: &SkinMetrics,
    text_scale: f32,
    maximised: bool,
    tb: UiToolbar,
) -> Entity {
    let mode = mode.resolve();
    let (left, right) = if mode == ChromeMode::Unified {
        controls_room(metrics, text_scale)
    } else {
        (0.0_f32, 0.0_f32)
    };

    let tb_entity = tb.reserve(left, right).spawn_in(parent);
    if mode == ChromeMode::Unified {
        let style = metrics.titlebar_button_style;
        parent.commands().entity(tb_entity).with_children(|bar| {
            bar.spawn((
                UnifiedControlsSlot {
                    toolbar: tb_entity,
                    built_style: style,
                },
                controls_slot_node(style),
            ))
            .with_children(|slot| {
                spawn_controls(slot, style, maximised);
            });
        });
    }
    tb_entity
}

/// Plugin forwarding native ECS chrome control activations, drag bars, and toolbar drag/double-click
/// into [`crate::WindowChrome`].
pub struct ChromePlugin;

impl Plugin for ChromePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_chrome_control)
            .add_observer(on_chrome_bar_drag)
            .add_observer(on_chrome_bar_click)
            .add_observer(on_toolbar_drag)
            .add_observer(on_toolbar_double_click)
            .add_systems(Update, sync_chrome_skin_switch)
            .add_systems(
                PostUpdate,
                sync_chrome_control_hover.after(bevy_ui_kit::UiStyleSet),
            );
    }
}

fn on_chrome_control(
    activate: On<Activate>,
    controls: Query<&ChromeControlButton>,
    mut chrome: ResMut<crate::WindowChrome>,
) {
    let Ok(ctrl) = controls.get(activate.entity) else {
        return;
    };
    let action = match ctrl.0 {
        Control::Minimise => ChromeAction::Minimise,
        Control::Maximise => ChromeAction::ToggleMaximise,
        Control::Close => ChromeAction::Close,
    };
    chrome.request(action);
}

fn on_chrome_bar_drag(
    drag: On<Pointer<DragStart>>,
    bars: Query<(), With<ChromeDragBar>>,
    mut chrome: ResMut<crate::WindowChrome>,
) {
    if drag.original_event_target() == drag.entity && bars.contains(drag.entity) {
        chrome.request(ChromeAction::DragMove);
    }
}

fn on_chrome_bar_click(
    click: On<Pointer<Click>>,
    time: Option<Res<Time<Real>>>,
    mut bars: Query<&mut ChromeDragBar>,
    mut chrome: ResMut<crate::WindowChrome>,
) {
    if click.original_event_target() != click.entity {
        return;
    }
    if let Ok(mut bar) = bars.get_mut(click.entity) {
        let now = time.map_or(0.0_f64, |t| t.elapsed_secs_f64());
        if now - bar.last_click_secs <= 0.65_f64 {
            bar.last_click_secs = -10.0_f64;
            chrome.request(ChromeAction::ToggleMaximise);
        } else {
            bar.last_click_secs = now;
        }
    }
}

fn on_toolbar_drag(_drag: On<ToolbarDragStart>, mut chrome: ResMut<crate::WindowChrome>) {
    chrome.request(ChromeAction::DragMove);
}

fn on_toolbar_double_click(_dc: On<ToolbarDoubleClick>, mut chrome: ResMut<crate::WindowChrome>) {
    chrome.request(ChromeAction::ToggleMaximise);
}

#[allow(clippy::type_complexity)]
fn sync_chrome_skin_switch(
    theme: Res<UiTheme>,
    chrome: Option<Res<crate::WindowChrome>>,
    mut commands: Commands,
    mut bars: Query<(Entity, &mut ChromeDragBar, &mut Node, Option<&Children>)>,
    mut slots: Query<
        (
            Entity,
            &mut UnifiedControlsSlot,
            &mut Node,
            Option<&Children>,
        ),
        Without<ChromeDragBar>,
    >,
    mut toolbars: Query<&mut Node, (Without<ChromeDragBar>, Without<UnifiedControlsSlot>)>,
) {
    if !theme.is_changed() {
        return;
    }
    let style = theme.look.metrics.titlebar_button_style;
    let maximised = chrome.as_ref().is_some_and(|c| c.maximised);
    let bar_h = bar_height(&theme.look.metrics, theme.look.text_scale);
    for (bar_e, mut bar, mut node, children) in &mut bars {
        node.height = Val::Px(bar_h);
        node.min_height = Val::Px(bar_h);
        if bar.built_style == style {
            continue;
        }
        bar.built_style = style;
        if let Some(ch) = children {
            for c in ch.iter() {
                commands.entity(c).despawn();
            }
        }
        let title = bar.title.clone();
        commands.entity(bar_e).with_children(|p| {
            populate_custom_titlebar(p, &title, style, maximised);
        });
    }

    let (left_room, right_room) = controls_room(&theme.look.metrics, theme.look.text_scale);
    for (slot_e, mut slot, mut slot_node, children) in &mut slots {
        if let Ok(mut tb_node) = toolbars.get_mut(slot.toolbar) {
            tb_node.padding.left = Val::Px(toolbar::EDGE_PAD + left_room);
            tb_node.padding.right = Val::Px(toolbar::EDGE_PAD + right_room);
        }
        if slot.built_style == style {
            continue;
        }
        slot.built_style = style;
        *slot_node = controls_slot_node(style);
        if let Some(ch) = children {
            for c in ch.iter() {
                commands.entity(c).despawn();
            }
        }
        commands.entity(slot_e).with_children(|p| {
            spawn_controls(p, style, maximised);
        });
    }
}

type ChromeControlHoverQuery<'a> = (
    Ref<'a, ChromeControlButton>,
    Ref<'a, Hovered>,
    &'a mut BackgroundColor,
    Option<&'a Children>,
);

/// The traffic-light cluster a glyph belongs to: its nearest ancestor that is a cluster.
fn cluster_of(entity: Entity, parents: &Query<&ChildOf>) -> Option<Entity> {
    let mut cur = entity;
    while let Ok(parent) = parents.get(cur) {
        cur = parent.parent();
        if parents.get(cur).is_err() {
            return Some(cur);
        }
    }
    None
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn sync_chrome_control_hover(
    theme: Res<UiTheme>,
    window_active: Option<Res<UiWindowActive>>,
    primary: Query<&Window, With<PrimaryWindow>>,
    mut last_active: Local<Option<bool>>,
    clusters: Query<Ref<Hovered>, With<TrafficLightCluster>>,
    parents: Query<&ChildOf>,
    mut q: Query<ChromeControlHoverQuery<'_>, Without<TrafficLightDisc>>,
    mut discs: Query<(&TrafficLightDisc, &mut BackgroundColor, &mut BorderColor)>,
    mut glyphs: Query<(Entity, &mut Visibility), With<TrafficLightGlyph>>,
    mut max_squares: Query<(Ref<CaptionMaxSquare>, &mut BorderColor), Without<TrafficLightDisc>>,
    mut icon_colors: Query<&mut TextColor>,
) {
    let theme_changed = theme.is_changed();
    // winit updates this field from the key-window event. Reading the window directly
    // avoids stale app-wide state (and focus events from secondary windows).
    let is_active = primary.single().map_or_else(
        |_| window_active.as_ref().is_none_or(|w| w.0),
        |window| window.focused,
    );
    let active_changed = last_active.replace(is_active) != Some(is_active);
    let t = theme.tokens();
    for (sq, mut bc) in &mut max_squares {
        if theme_changed || sq.is_added() {
            *bc = BorderColor::all(rgb(t.text));
        }
    }
    let style = theme.look.metrics.titlebar_button_style;
    if style == TitlebarButtons::TrafficLights {
        let cluster_hovered =
            clusters.iter().any(|h| h.get()) || q.iter().any(|(_, h, _, _)| h.get());
        let any_hover_changed =
            clusters.iter().any(|h| h.is_changed()) || q.iter().any(|(_, h, _, _)| h.is_changed());
        if !theme_changed && !active_changed && !any_hover_changed {
            return;
        }
        let dark = t.scheme != bevy_ui_core::tokens::Scheme::Light;
        let inactive_fill = if dark {
            Color::srgb_u8(0x4d, 0x4d, 0x50)
        } else {
            Color::srgb_u8(0xd1, 0xd1, 0xd6)
        };
        let disc_border = if dark {
            Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.08_f32)
        } else {
            Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.16_f32)
        };
        for (disc, mut bg, mut border) in &mut discs {
            bg.0 = if is_active {
                match disc.0 {
                    Control::Close => Color::srgb_u8(0xff, 0x5f, 0x57),
                    Control::Minimise => Color::srgb_u8(0xfe, 0xbc, 0x2e),
                    Control::Maximise => Color::srgb_u8(0x28, 0xc8, 0x40),
                }
            } else {
                inactive_fill
            };
            *border = BorderColor::all(disc_border);
        }
        // A glyph shows only while its own cluster is hovered, so hovering one cluster does not reveal the
        // glyphs of the others.
        for (glyph, mut vis) in &mut glyphs {
            let hovered = cluster_of(glyph, &parents)
                .and_then(|cluster| clusters.get(cluster).ok())
                .is_some_and(|h| h.get());
            let glyph_vis = if is_active && hovered {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if *vis != glyph_vis {
                *vis = glyph_vis;
            }
        }
        let _ = cluster_hovered;
        return;
    }
    for (ctrl, hovered, mut bg, children) in &mut q {
        if !theme_changed && !hovered.is_changed() && !ctrl.is_changed() {
            continue;
        }
        if hovered.get() {
            bg.0 = if ctrl.0 == Control::Close {
                if style == TitlebarButtons::Round {
                    Color::srgb_u8(0xc0, 0x1c, 0x28)
                } else if style == TitlebarButtons::Breeze {
                    Color::srgb_u8(0xda, 0x44, 0x53)
                } else {
                    Color::srgb_u8(0xc4, 0x2b, 0x1c)
                }
            } else if style == TitlebarButtons::Round {
                rgb(bevy_ui_kit::controls::fg_wash(t, t.panel_top, 0.16_f32))
            } else {
                rgb(t.hover)
            };
        } else {
            bg.0 = match style {
                TitlebarButtons::Caption | TitlebarButtons::Breeze => Color::NONE,
                TitlebarButtons::Round => {
                    rgb(bevy_ui_kit::controls::fg_wash(t, t.panel_top, 0.10_f32))
                }
                TitlebarButtons::TrafficLights => Color::NONE,
            };
        }
        if ctrl.0 == Control::Close
            && let Some(ch) = children
        {
            let fg = if hovered.get() {
                Color::WHITE
            } else {
                rgb(t.text)
            };
            for c in ch.iter() {
                if let Ok(mut tc) = icon_colors.get_mut(c) {
                    tc.0 = fg;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_core::skin::Skin;

    #[test]
    fn traffic_light_discs_match_the_appkit_insets_and_spacing() {
        let (left, top) = traffic_light_insets();
        let inset = (MAC_LIGHT_HIT - MAC_LIGHT_DIAMETER) / 2.0;
        assert_eq!((left + inset, top + inset), (12.0, 7.0));
        assert_eq!(MAC_LIGHT_HIT - MAC_LIGHT_DIAMETER, 12.0);
        let (room, _) = controls_room(&bevy_ui_core::skin::Skin::MacOs.metrics(), 1.0);
        assert!(room >= left + 3.0 * MAC_LIGHT_HIT);
    }

    #[test]
    fn hovering_one_traffic_light_cluster_does_not_reveal_the_others() {
        let mut app = App::new();
        app.init_resource::<UiTheme>()
            .insert_resource(UiWindowActive(true))
            .add_systems(Update, sync_chrome_control_hover);
        app.world_mut().resource_mut::<UiTheme>().look.metrics =
            bevy_ui_core::skin::Skin::MacOs.metrics();
        app.world_mut().spawn((Window::default(), PrimaryWindow));

        // Two clusters, each with one disc and one glyph beneath the disc.
        let mut clusters = Vec::new();
        for _ in 0..2 {
            let cluster = app
                .world_mut()
                .spawn((TrafficLightCluster, Hovered::default()))
                .id();
            let disc = app
                .world_mut()
                .spawn((
                    ChildOf(cluster),
                    TrafficLightDisc(Control::Close),
                    BackgroundColor::default(),
                    BorderColor::default(),
                ))
                .id();
            let glyph = app
                .world_mut()
                .spawn((ChildOf(disc), TrafficLightGlyph, Visibility::Hidden))
                .id();
            clusters.push((cluster, glyph));
        }
        app.update();

        // Hover the first cluster only.
        app.world_mut()
            .entity_mut(clusters[0].0)
            .insert(Hovered(true));
        app.update();

        assert_eq!(
            *app.world().get::<Visibility>(clusters[0].1).unwrap(),
            Visibility::Inherited,
            "the hovered cluster's glyph shows"
        );
        assert_eq!(
            *app.world().get::<Visibility>(clusters[1].1).unwrap(),
            Visibility::Hidden,
            "the other cluster's glyph stays hidden"
        );
    }

    #[test]
    fn traffic_light_colours_follow_only_the_primary_windows_key_state() {
        let mut app = App::new();
        app.init_resource::<UiTheme>()
            .insert_resource(UiWindowActive(false))
            .add_systems(Update, sync_chrome_control_hover);
        app.world_mut().resource_mut::<UiTheme>().look.metrics =
            bevy_ui_core::skin::Skin::MacOs.metrics();
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.world_mut()
            .spawn((TrafficLightCluster, Hovered::default()));
        let lights = [Control::Close, Control::Minimise, Control::Maximise].map(|control| {
            app.world_mut()
                .spawn((
                    TrafficLightDisc(control),
                    BackgroundColor::default(),
                    BorderColor::default(),
                ))
                .id()
        });
        app.update();
        for (light, colour) in
            lights
                .into_iter()
                .zip([[0xff, 0x5f, 0x57], [0xfe, 0xbc, 0x2e], [0x28, 0xc8, 0x40]])
        {
            assert_eq!(
                app.world().get::<BackgroundColor>(light).unwrap().0,
                rgb(colour)
            );
        }
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        app.update();
        let inactive = app.world().get::<BackgroundColor>(lights[0]).unwrap().0;
        assert_ne!(inactive, rgb([0xff, 0x5f, 0x57]));
        for light in lights {
            assert_eq!(
                app.world().get::<BackgroundColor>(light).unwrap().0,
                inactive
            );
        }
    }

    #[test]
    fn corners_win_over_edges_and_the_middle_is_not_a_band() {
        let size = Vec2::new(800.0_f32, 600.0_f32);
        assert_eq!(
            hit(Vec2::new(1.0_f32, 1.0_f32), size),
            Some(CompassOctant::NorthWest)
        );
        assert_eq!(
            hit(Vec2::new(799.0_f32, 599.0_f32), size),
            Some(CompassOctant::SouthEast)
        );
        assert_eq!(
            hit(Vec2::new(400.0_f32, 1.0_f32), size),
            Some(CompassOctant::North)
        );
        assert_eq!(
            hit(Vec2::new(0.0_f32, 300.0_f32), size),
            Some(CompassOctant::West)
        );
        assert_eq!(hit(Vec2::new(400.0_f32, 300.0_f32), size), None);
        assert_eq!(hit(Vec2::new(-1.0_f32, 300.0_f32), size), None);
    }

    #[test]
    fn auto_resolves_to_portable_custom_chrome_across_all_os() {
        assert_eq!(ChromeMode::Auto.resolve(), ChromeMode::Custom);
        assert_eq!(ChromeMode::Native.resolve(), ChromeMode::Native);
        assert_eq!(ChromeMode::Unified.resolve(), ChromeMode::Unified);
        assert_eq!(ChromeMode::None.resolve(), ChromeMode::None);
    }

    #[test]
    fn the_room_a_toolbar_keeps_is_the_lights_on_macos_and_the_caption_group_elsewhere() {
        let (l, r) = controls_room(&Skin::MacOs.metrics(), 1.0_f32);
        assert!(l > 60.0_f32 && l < 120.0_f32 && r == 0.0_f32, "{l} {r}");
        let (l, r) = controls_room(&Skin::Windows.metrics(), 1.0_f32);
        assert!(
            l == 0.0_f32 && (130.0_f32..=150.0_f32).contains(&r),
            "3 x 46 caption buttons: {l} {r}"
        );
        for skin in [Skin::Gnome, Skin::Kde] {
            let (l, r) = controls_room(&skin.metrics(), 1.0_f32);
            assert!(
                l == 0.0_f32 && r > 60.0_f32 && r < 140.0_f32,
                "{skin:?}: {l} {r}"
            );
        }
        let (_, r1) = controls_room(&Skin::Windows.metrics(), 1.0_f32);
        let (_, r2) = controls_room(&Skin::Windows.metrics(), 1.5_f32);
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
}
