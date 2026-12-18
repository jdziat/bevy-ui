//! Unified OS-native control metrics table and grouped [`UiClusterBar`] primitive,
//! ported from manta-ray's `controls.rs` (`docs/design/bevy/controls.md`).
//!
//! One single source of truth per OS family:
//! - **macOS (Liquid Glass & Solid)**: capsule geometry (Compact 22, Regular 28, Large 32, radius = h/2),
//!   thin single-weight icons, grouped capsule cluster bars without dividers.
//! - **GNOME 48 (Adwaita)**: 34 Regular / 42 Large, radius 9 (flat) / 6 (glass), borderless fg washes.
//! - **Windows 11 (Fluent 2)**: 32 Regular / 40 Large, radius 4, crisp bevel hairline.
//! - **KDE Plasma 6 (Breeze)**: 30 Regular / 38 Large, radius 5, 1 px frame + Breeze accent hover frame.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy::ui_widgets::{Activate, Button as CoreButton};
use bevy_ui_core::tokens::{Rgb, Scheme, Tokens};

use crate::a11y::ax_button;
use crate::focus::FocusRing;
use crate::icons::{Icon, icon_node};
use crate::theme::{
    TokenColor, UiTheme, capsule_fill_rgb, contrast_ratio, lerp_rgb, rgb, rim_color,
};

/// The three control size tiers shared across buttons, fields, selects, pills, and cluster bars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Size {
    Compact,
    #[default]
    Regular,
    Large,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Compact, Size::Regular, Size::Large];

    pub const fn label(self) -> &'static str {
        match self {
            Size::Compact => "Compact",
            Size::Regular => "Regular",
            Size::Large => "Large",
        }
    }
}

/// How corners are rounded on controls in the active skin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RadiusRule {
    Capsule,
    Fixed(f32),
}

impl RadiusRule {
    pub fn of(self, height: f32) -> f32 {
        match self {
            RadiusRule::Capsule => (height / 2.0_f32).round(),
            RadiusRule::Fixed(r) => r.min(height / 2.0_f32),
        }
    }
}

/// Complete geometry for one control size in the active OS skin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlMetrics {
    pub size: Size,
    /// Visual height (always >= 24.0 hit target for WCAG 2.5.8).
    pub height: f32,
    pub pad_x: f32,
    pub icon_px: f32,
    pub icon_gap: f32,
    pub radius: RadiusRule,
    pub cell_w: f32,
    pub gap: f32,
}

impl ControlMetrics {
    pub fn corner(&self) -> f32 {
        self.radius.of(self.height)
    }
}

pub const CONTROL_GAP: f32 = 8.0_f32;
pub const ICON_GAP: f32 = 7.0_f32;

/// Compute the unified control metrics for `t` at `text_scale` and `size`.
pub fn control_metrics(t: &Tokens, text_scale: f32, size: Size) -> ControlMetrics {
    let k = if text_scale.is_finite() {
        text_scale.clamp(0.8_f32, 2.0_f32)
    } else {
        1.0_f32
    };
    let (icon_px, cell_w) = match size {
        Size::Compact => (13.0_f32, 30.0_f32),
        Size::Regular => (15.0_f32, 34.0_f32),
        Size::Large => (16.0_f32, 36.0_f32),
    };

    if t.is_macos_family() {
        if t.glass_material {
            let (h, pad_x) = match size {
                Size::Compact => (24.0_f32, 10.0_f32),
                Size::Regular => (28.0_f32, 14.0_f32),
                Size::Large => (32.0_f32, 16.0_f32),
            };
            return ControlMetrics {
                size,
                height: (h * k).round().max(24.0_f32),
                pad_x,
                icon_px,
                icon_gap: ICON_GAP,
                radius: RadiusRule::Capsule,
                cell_w,
                gap: CONTROL_GAP,
            };
        }
        // Standard AppKit NSButton geometry: crisp 26 px Regular / 30 px Large push buttons
        // with continuous 6 px corner radius (not chubby oversized pills).
        let (h, pad_x) = match size {
            Size::Compact => (24.0_f32, 10.0_f32),
            Size::Regular => (26.0_f32, 12.0_f32),
            Size::Large => (30.0_f32, 16.0_f32),
        };
        return ControlMetrics {
            size,
            height: (h * k).round().max(24.0_f32),
            pad_x,
            icon_px,
            icon_gap: 6.0_f32,
            radius: RadiusRule::Fixed(6.0_f32),
            cell_w,
            gap: CONTROL_GAP,
        };
    }
    if t.gnome_flat {
        let (h, pad_x) = match size {
            Size::Compact => (30.0_f32, 12.0_f32),
            Size::Regular => (34.0_f32, 16.0_f32),
            Size::Large => (42.0_f32, 20.0_f32),
        };
        return ControlMetrics {
            size,
            height: (h * k).round().max(24.0_f32),
            pad_x,
            icon_px: 15.0_f32,
            icon_gap: 8.0_f32,
            radius: RadiusRule::Fixed(9.0_f32),
            cell_w: 34.0_f32,
            gap: CONTROL_GAP,
        };
    }
    if t.windows_fluent {
        let (h, pad_x) = match size {
            Size::Compact => (28.0_f32, 10.0_f32),
            Size::Regular => (32.0_f32, 12.0_f32),
            Size::Large => (40.0_f32, 16.0_f32),
        };
        return ControlMetrics {
            size,
            height: (h * k).round().max(24.0_f32),
            pad_x,
            icon_px: 15.0_f32,
            icon_gap: 8.0_f32,
            radius: RadiusRule::Fixed(4.0_f32),
            cell_w: 32.0_f32,
            gap: CONTROL_GAP,
        };
    }
    if t.kde_flat {
        let (h, pad_x) = match size {
            Size::Compact => (28.0_f32, 8.0_f32),
            Size::Regular => (30.0_f32, 10.0_f32),
            Size::Large => (38.0_f32, 16.0_f32),
        };
        return ControlMetrics {
            size,
            height: (h * k).round().max(24.0_f32),
            pad_x,
            icon_px: 15.0_f32,
            icon_gap: 6.0_f32,
            radius: RadiusRule::Fixed(5.0_f32),
            cell_w: 30.0_f32,
            gap: 6.0_f32,
        };
    }

    let (h, pad_x) = match size {
        Size::Compact => (26.0_f32, 10.0_f32),
        Size::Regular => (32.0_f32, 12.0_f32),
        Size::Large => (38.0_f32, 16.0_f32),
    };
    ControlMetrics {
        size,
        height: (h * k).round().max(24.0_f32),
        pad_x,
        icon_px,
        icon_gap: ICON_GAP,
        radius: RadiusRule::Fixed(t.r_control),
        cell_w,
        gap: CONTROL_GAP,
    }
}

/// The three-step ink ramp (`Primary`, `Secondary`, `Disabled`) solved against `ground` for AA/3:1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InkRole {
    Primary,
    Secondary,
    Disabled,
}

/// Solve an accessible ink colour on `ground` for `role`.
pub fn ink(t: &Tokens, role: InkRole, ground: Rgb) -> Rgb {
    match role {
        InkRole::Primary => t.text,
        InkRole::Secondary => {
            if contrast_ratio(t.text_dim, ground) >= 4.5_f32 {
                t.text_dim
            } else {
                for step in 1..=20 {
                    let c = lerp_rgb(t.text_dim, t.text, step as f32 * 0.05_f32);
                    if contrast_ratio(c, ground) >= 4.5_f32 {
                        return c;
                    }
                }
                t.text
            }
        }
        InkRole::Disabled => {
            for step in 4..=20 {
                let c = lerp_rgb(ground, t.text, step as f32 * 0.05_f32);
                if contrast_ratio(c, ground) >= 3.0_f32 {
                    return c;
                }
            }
            t.text_dim
        }
    }
}

/// Pre-blend an alpha wash of `t.text` over `ground` (libadwaita / GNOME flat fill model).
pub fn fg_wash(t: &Tokens, ground: Rgb, alpha: f32) -> Rgb {
    lerp_rgb(ground, t.text, alpha.clamp(0.0_f32, 1.0_f32))
}

/// Standard Windows 11 Fluent control elevation border (`#4e4e4e` dark, `#e5e5e5` light).
pub fn windows_control_edge(t: &Tokens) -> Rgb {
    if t.scheme == Scheme::Light {
        lerp_rgb(t.input, [0, 0, 0], 0.12_f32)
    } else {
        lerp_rgb(t.input, [255, 255, 255], 0.10_f32)
    }
}

// ---- UiClusterBar ------------------------------------------------------------------------------

/// One icon cell inside a [`UiClusterBar`].
#[derive(Clone, Debug)]
pub struct ClusterItem {
    pub icon: Icon,
    pub name: String,
    pub active: bool,
}

impl ClusterItem {
    pub fn new(icon: Icon, name: impl Into<String>) -> Self {
        Self {
            icon,
            name: name.into(),
            active: false,
        }
    }

    pub fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }
}

/// Event emitted on a [`UiClusterBar`] entity when one of its cells is clicked.
#[derive(EntityEvent, Clone, Debug)]
pub struct ClusterPressed {
    pub entity: Entity,
    pub index: usize,
    pub name: String,
}

#[derive(Component, Clone, Copy, Debug)]
struct ClusterBarRoot {
    size: Size,
}

#[derive(Component, Clone, Debug)]
struct ClusterCell {
    bar: Entity,
    index: usize,
    name: String,
    active: bool,
}

/// A grouped action bar: ONE translucent capsule on macOS (evenly spaced icon cells, no dividers)
/// or an OS-styled linked bar on GNOME / Windows / KDE.
pub struct UiClusterBar {
    pub items: Vec<ClusterItem>,
    pub size: Size,
}

impl UiClusterBar {
    pub fn new(items: Vec<ClusterItem>) -> Self {
        Self {
            items,
            size: Size::Regular,
        }
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let size = self.size;
        let items = self.items;
        let mut cmd = parent.spawn((
            Node {
                height: Val::Px(32.0_f32),
                padding: UiRect::axes(Val::Px(3.0_f32), Val::Px(2.0_f32)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(2.0_f32),
                border: UiRect::all(Val::Px(1.0_f32)),
                ..default()
            },
            BackgroundColor(Color::NONE),
            BorderColor::all(Color::NONE),
            ClusterBarRoot { size },
        ));
        let bar_entity = cmd.id();
        cmd.with_children(|bar| {
            for (idx, it) in items.into_iter().enumerate() {
                bar.spawn((
                    Node {
                        width: Val::Px(30.0_f32),
                        height: Val::Px(26.0_f32),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                        ..default()
                    },
                    CoreButton,
                    Hovered::default(),
                    TabIndex(0),
                    FocusRing::inset(),
                    ax_button(&it.name),
                    BackgroundColor(Color::NONE),
                    ClusterCell {
                        bar: bar_entity,
                        index: idx,
                        name: it.name,
                        active: it.active,
                    },
                    children![icon_node(
                        it.icon,
                        15.0_f32,
                        if it.active {
                            TokenColor::Accent
                        } else {
                            TokenColor::Text
                        }
                    )],
                ));
            }
        });
        bar_entity
    }
}

/// Plugin maintaining [`UiClusterBar`] layout and click routing.
pub struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_cluster_activate).add_systems(
            PostUpdate,
            (sync_cluster_bars, sync_cluster_cells).in_set(crate::UiStyleSet),
        );
    }
}

fn on_cluster_activate(activate: On<Activate>, cells: Query<&ClusterCell>, mut commands: Commands) {
    if let Ok(cell) = cells.get(activate.entity) {
        commands.trigger(ClusterPressed {
            entity: cell.bar,
            index: cell.index,
            name: cell.name.clone(),
        });
    }
}

fn sync_cluster_bars(
    theme: Res<UiTheme>,
    mut bars: Query<(
        Ref<ClusterBarRoot>,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let dirty = theme.is_changed();
    let t = theme.tokens();
    for (root, mut node, mut bg, mut border) in &mut bars {
        if !dirty && !root.is_changed() {
            continue;
        }
        let m = control_metrics(t, theme.look.text_scale, root.size);
        node.height = Val::Px(m.height);
        node.border_radius = BorderRadius::all(Val::Px(m.corner()));
        if t.gnome_flat {
            bg.0 = rgb(fg_wash(t, t.app_bg, 0.10_f32));
            *border = BorderColor::all(Color::NONE);
        } else if t.windows_fluent {
            bg.0 = rgb(t.input);
            *border = BorderColor::all(rgb(windows_control_edge(t)));
        } else if t.kde_flat {
            bg.0 = rgb(t.card);
            *border = BorderColor::all(rgb(t.line));
        } else {
            bg.0 = rgb(capsule_fill_rgb(t));
            *border = BorderColor::all(rim_color(t));
        }
    }
}

fn sync_cluster_cells(
    theme: Res<UiTheme>,
    bars: Query<Ref<ClusterBarRoot>>,
    mut cells: Query<(
        Ref<ClusterCell>,
        Ref<Hovered>,
        &mut Node,
        &mut BackgroundColor,
    )>,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    let r = if t.is_macos_family() {
        999.0_f32
    } else if t.gnome_flat {
        6.0_f32
    } else if t.windows_fluent {
        3.0_f32
    } else {
        4.0_f32
    };
    let rad = BorderRadius::all(Val::Px(r));
    for (cell, hovered, mut node, mut bg) in &mut cells {
        let bar_ref = bars.get(cell.bar).ok();
        let bar_changed = bar_ref.as_ref().is_some_and(|b| b.is_changed());
        if !theme_changed && !bar_changed && !cell.is_changed() && !hovered.is_changed() {
            continue;
        }
        if let Some(bar) = bar_ref {
            let m = control_metrics(t, theme.look.text_scale, bar.size);
            let inner_h = (m.height - 6.0_f32).max(18.0_f32);
            let inner_w = (m.height - 2.0_f32).max(24.0_f32);
            if node.height != Val::Px(inner_h) {
                node.height = Val::Px(inner_h);
            }
            if node.width != Val::Px(inner_w) {
                node.width = Val::Px(inner_w);
            }
        }
        if node.border_radius != rad {
            node.border_radius = rad;
        }
        bg.0 = if cell.active {
            if t.gnome_flat {
                rgb(fg_wash(t, t.app_bg, 0.18_f32))
            } else {
                rgb(lerp_rgb(t.card, t.accent, 0.20_f32))
            }
        } else if hovered.get() {
            if t.gnome_flat {
                rgb(fg_wash(t, t.app_bg, 0.08_f32))
            } else if t.kde_flat {
                rgb(lerp_rgb(t.card, t.accent, 0.12_f32))
            } else {
                rgb(t.hover)
            }
        } else {
            Color::NONE
        };
    }
}
