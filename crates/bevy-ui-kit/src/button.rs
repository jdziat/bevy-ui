//! Native Bevy 0.18 ECS button widget with OS-authentic styling per skin (macOS capsules,
//! GNOME 48 borderless washes, Windows 11 Fluent elevation hairlines, KDE Plasma 6 Breeze frames),
//! WCAG >= 24 px hit targets, icons, badges, busy/disabled/checked states, forced preview states,
//! and AccessKit.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, BoxShadow, Checked, InteractionDisabled, Pressed, ShadowStyle};
use bevy::ui_widgets::Button as CoreButton;
use bevy_ui_core::tokens::{Rgb, Scheme, Tokens, macos_motion as mac};

use crate::motion::{
    ActiveTransitions, Ease, MotionTickSet, UiTransition, frame_secs, tick_transitions,
};

use crate::a11y::ax_button;
use crate::controls::{self, Size, fg_wash, windows_control_edge};
use crate::focus::FocusRing;
use crate::icons::{EM, EM_ROUND, EM_SMALL, Icon, icon_node};
use crate::theme::{
    FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, UiWindowActive, capsule_fill_rgb,
    lerp_rgb, rgb, rim_color,
};

/// Visual prominence of a button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    Primary,
    #[default]
    Secondary,
    Ghost,
    Destructive,
}

impl Kind {
    pub const ALL: [Kind; 4] = [
        Kind::Primary,
        Kind::Secondary,
        Kind::Ghost,
        Kind::Destructive,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Kind::Primary => "Primary",
            Kind::Secondary => "Secondary",
            Kind::Ghost => "Ghost",
            Kind::Destructive => "Destructive",
        }
    }
}

/// Optional forced visual state for Kit Board / state-matrix previews (ported from manta-ray `State`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PreviewState {
    Rest,
    Hover,
    Focus,
    Pressed,
    Disabled,
    Busy,
}

impl PreviewState {
    pub const ALL: [PreviewState; 6] = [
        PreviewState::Rest,
        PreviewState::Hover,
        PreviewState::Focus,
        PreviewState::Pressed,
        PreviewState::Disabled,
        PreviewState::Busy,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            PreviewState::Rest => "Rest",
            PreviewState::Hover => "Hover",
            PreviewState::Focus => "Focus",
            PreviewState::Pressed => "Pressed",
            PreviewState::Disabled => "Disabled",
            PreviewState::Busy => "Busy",
        }
    }
}

/// Standard control heights (every size meets the 24 px WCAG target floor).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ControlSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl ControlSize {
    pub const fn height(self) -> f32 {
        match self {
            ControlSize::Small => 26.0_f32,
            ControlSize::Medium => 30.0_f32,
            ControlSize::Large => 34.0_f32,
        }
    }

    pub const fn pad_x(self) -> f32 {
        match self {
            ControlSize::Small => 10.0_f32,
            ControlSize::Medium => 12.0_f32,
            ControlSize::Large => 14.0_f32,
        }
    }

    pub const fn to_control_size(self) -> Size {
        match self {
            ControlSize::Small => Size::Compact,
            ControlSize::Medium => Size::Regular,
            ControlSize::Large => Size::Large,
        }
    }

    pub const fn icon_em(self, round: bool) -> f32 {
        if round {
            EM_ROUND
        } else {
            match self {
                ControlSize::Small => EM_SMALL,
                ControlSize::Medium | ControlSize::Large => EM,
            }
        }
    }
}

/// Optional count or dot badge shown on a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Badge {
    Dot,
    Count(usize),
}

/// Resolved visual colours for one button state (pure, unit-testable per OS skin).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonVisuals {
    pub fill: Color,
    pub stroke: Color,
    pub text: TokenColor,
    pub has_border: bool,
    pub on_accent_ring: bool,
}

/// Lighten or darken `danger` slightly until it clears WCAG AA (4.5:1) against `bg`.
fn solve_danger_ink(danger: Rgb, bg: Rgb, dark: bool) -> Rgb {
    if crate::theme::contrast_ratio(danger, bg) >= 4.5_f32 {
        return danger;
    }
    let target = if dark { [255, 255, 255] } else { [0, 0, 0] };
    for step in 1..=16 {
        let candidate = lerp_rgb(danger, target, step as f32 * 0.05_f32);
        if crate::theme::contrast_ratio(candidate, bg) >= 4.6_f32 {
            return candidate;
        }
    }
    crate::theme::ink_on(bg)
}

/// Resolve OS-authentic fill, stroke, and ink for a button of `kind` in the given interaction state.
pub fn resolve_button_visuals(
    t: &Tokens,
    kind: Kind,
    hovered: bool,
    pressed: bool,
    disabled: bool,
    checked: bool,
) -> ButtonVisuals {
    resolve_button_visuals_with_active(t, kind, hovered, pressed, disabled, checked, true)
}

/// Like [`resolve_button_visuals`], accounting for whether the host window is currently active/key
/// (on macOS, inactive windows dim Primary default buttons into neutral secondary push buttons).
pub fn resolve_button_visuals_with_active(
    t: &Tokens,
    kind: Kind,
    hovered: bool,
    pressed: bool,
    disabled: bool,
    checked: bool,
    window_active: bool,
) -> ButtonVisuals {
    let dark = t.scheme != Scheme::Light;
    let ground = t.panel_top;

    // ---- GNOME 48 / Adwaita flat (g2-gnome.md & g8-ubuntu-current.md): ZERO strokes, pre-blended fg washes
    if t.gnome_flat {
        let red = if dark { [0xc0, 0x1c, 0x28] } else { t.blocked };
        let on_red = crate::theme::ink_on(red);
        if disabled {
            let fill = match kind {
                Kind::Primary => rgb(lerp_rgb(ground, t.accent, 0.45_f32)),
                Kind::Destructive => rgb(lerp_rgb(ground, red, 0.45_f32)),
                Kind::Secondary => rgb(fg_wash(t, ground, 0.05_f32)),
                Kind::Ghost => Color::NONE,
            };
            return ButtonVisuals {
                fill,
                stroke: Color::NONE,
                text: TokenColor::TextDim,
                has_border: false,
                on_accent_ring: false,
            };
        }
        return match kind {
            Kind::Primary => {
                let c = if pressed {
                    lerp_rgb(t.accent, [0, 0, 0], 0.22_f32)
                } else if hovered {
                    lerp_rgb(t.accent, [255, 255, 255], 0.10_f32)
                } else {
                    t.accent
                };
                ButtonVisuals {
                    fill: rgb(c),
                    stroke: Color::NONE,
                    text: TokenColor::OnAccent,
                    has_border: false,
                    on_accent_ring: true,
                }
            }
            Kind::Destructive => {
                let c = if pressed {
                    lerp_rgb(red, [0, 0, 0], 0.22_f32)
                } else if hovered {
                    lerp_rgb(red, [0, 0, 0], 0.10_f32)
                } else {
                    red
                };
                ButtonVisuals {
                    fill: rgb(c),
                    stroke: Color::NONE,
                    text: TokenColor::Custom(on_red),
                    has_border: false,
                    on_accent_ring: true,
                }
            }
            Kind::Secondary => {
                let a = if pressed {
                    0.26_f32
                } else if checked {
                    0.20_f32
                } else if hovered {
                    0.15_f32
                } else {
                    0.10_f32
                };
                ButtonVisuals {
                    fill: rgb(fg_wash(t, ground, a)),
                    stroke: Color::NONE,
                    text: TokenColor::Text,
                    has_border: false,
                    on_accent_ring: false,
                }
            }
            Kind::Ghost => {
                let fill = if pressed {
                    rgb(fg_wash(t, ground, 0.16_f32))
                } else if checked {
                    rgb(fg_wash(t, ground, 0.12_f32))
                } else if hovered {
                    rgb(fg_wash(t, ground, 0.07_f32))
                } else {
                    Color::NONE
                };
                ButtonVisuals {
                    fill,
                    stroke: Color::NONE,
                    text: TokenColor::Text,
                    has_border: false,
                    on_accent_ring: false,
                }
            }
        };
    }

    // ---- Windows 11 Fluent 2 (g3-windows.md & g10-windows-current.md)
    if t.windows_fluent {
        let edge = rgb(windows_control_edge(t));
        let std_fill = if pressed {
            if dark {
                lerp_rgb(t.card, [255, 255, 255], 0.03_f32)
            } else {
                t.panel_top
            }
        } else if hovered {
            if dark {
                lerp_rgb(t.input, [255, 255, 255], 0.05_f32)
            } else {
                lerp_rgb(t.input, [0, 0, 0], 0.03_f32)
            }
        } else if checked {
            lerp_rgb(t.input, t.accent, 0.18_f32)
        } else {
            t.input
        };
        if disabled {
            let fill = match kind {
                Kind::Primary => rgb(if dark {
                    [0x3a, 0x3a, 0x3a]
                } else {
                    [0xc8, 0xc8, 0xc8]
                }),
                Kind::Ghost => Color::NONE,
                _ => rgb(lerp_rgb(ground, t.input, 0.7_f32)),
            };
            return ButtonVisuals {
                fill,
                stroke: if kind == Kind::Secondary || kind == Kind::Destructive {
                    edge
                } else {
                    Color::NONE
                },
                text: TokenColor::TextTertiary,
                has_border: kind == Kind::Secondary || kind == Kind::Destructive,
                on_accent_ring: false,
            };
        }
        return match kind {
            Kind::Primary => {
                let c = if pressed {
                    lerp_rgb(ground, t.accent, if dark { 0.80_f32 } else { 0.85_f32 })
                } else if hovered {
                    lerp_rgb(ground, t.accent, 0.90_f32)
                } else {
                    t.accent
                };
                ButtonVisuals {
                    fill: rgb(c),
                    stroke: Color::NONE,
                    text: TokenColor::OnAccent,
                    has_border: false,
                    on_accent_ring: true,
                }
            }
            Kind::Secondary => ButtonVisuals {
                fill: rgb(std_fill),
                stroke: if checked { rgb(t.accent) } else { edge },
                text: TokenColor::Text,
                has_border: true,
                on_accent_ring: false,
            },
            Kind::Destructive => ButtonVisuals {
                // Fluent Danger: standard control surface with AA-solved semantic red text (g3-windows 6.4).
                fill: rgb(std_fill),
                stroke: edge,
                text: TokenColor::Custom(solve_danger_ink(t.blocked, std_fill, dark)),
                has_border: true,
                on_accent_ring: false,
            },
            Kind::Ghost => {
                let fill = if pressed {
                    rgb(lerp_rgb(ground, t.text, 0.08_f32))
                } else if hovered || checked {
                    rgb(t.hover)
                } else {
                    Color::NONE
                };
                ButtonVisuals {
                    fill,
                    stroke: Color::NONE,
                    text: TokenColor::Text,
                    has_border: false,
                    on_accent_ring: false,
                }
            }
        };
    }

    // ---- KDE Plasma 6 Breeze (g4-kde.md & g9-plasma-current.md)
    if t.kde_flat {
        let base_fill = t.card;
        if disabled {
            let fill = match kind {
                Kind::Primary => rgb(lerp_rgb(ground, t.accent, 0.45_f32)),
                Kind::Ghost => Color::NONE,
                _ => rgb(base_fill),
            };
            let stroke = match kind {
                Kind::Ghost => Color::NONE,
                _ => rgb(lerp_rgb(ground, t.line, 0.5_f32)),
            };
            return ButtonVisuals {
                fill,
                stroke,
                text: TokenColor::TextDim,
                has_border: kind != Kind::Ghost,
                on_accent_ring: false,
            };
        }
        return match kind {
            Kind::Primary => {
                let c = if pressed {
                    lerp_rgb(t.accent, [0, 0, 0], 0.14_f32)
                } else if hovered {
                    lerp_rgb(t.accent, [255, 255, 255], 0.12_f32)
                } else {
                    t.accent
                };
                ButtonVisuals {
                    fill: rgb(c),
                    stroke: rgb(t.accent),
                    text: TokenColor::OnAccent,
                    has_border: true,
                    on_accent_ring: true,
                }
            }
            Kind::Secondary => {
                let (fill, stroke) = if pressed {
                    (lerp_rgb(base_fill, t.accent, 0.20_f32), t.accent)
                } else if hovered || checked {
                    (lerp_rgb(base_fill, t.accent, 0.10_f32), t.accent)
                } else {
                    (base_fill, t.line)
                };
                ButtonVisuals {
                    fill: rgb(fill),
                    stroke: rgb(stroke),
                    text: TokenColor::Text,
                    has_border: true,
                    on_accent_ring: false,
                }
            }
            Kind::Destructive => {
                // Breeze Danger: default card fill with AA-solved red text, red frame on hover/press (g4-kde 6.1).
                let stroke = if hovered || pressed {
                    t.blocked
                } else {
                    t.line
                };
                ButtonVisuals {
                    fill: rgb(base_fill),
                    stroke: rgb(stroke),
                    text: TokenColor::Custom(solve_danger_ink(t.blocked, base_fill, dark)),
                    has_border: true,
                    on_accent_ring: false,
                }
            }
            Kind::Ghost => {
                let (fill, stroke, bordered) = if pressed {
                    (
                        rgb(lerp_rgb(base_fill, t.accent, 0.20_f32)),
                        rgb(t.accent),
                        true,
                    )
                } else if hovered {
                    (
                        rgb(lerp_rgb(base_fill, t.accent, 0.10_f32)),
                        rgb(t.accent),
                        true,
                    )
                } else if checked {
                    (
                        rgb(lerp_rgb(base_fill, t.accent, 0.18_f32)),
                        Color::NONE,
                        false,
                    )
                } else {
                    (Color::NONE, Color::NONE, false)
                };
                ButtonVisuals {
                    fill,
                    stroke,
                    text: TokenColor::Text,
                    has_border: bordered,
                    on_accent_ring: false,
                }
            }
        };
    }

    // ---- macOS (AppKit Push Buttons & Liquid Glass, g1-macos-glass.md & g5-macos.md) & High Contrast
    let sec_base: Rgb = if t.is_macos_family() {
        if t.glass_material {
            if dark {
                lerp_rgb(t.panel_top, [255, 255, 255], 0.11_f32)
            } else {
                [255, 255, 255]
            }
        } else if dark {
            [0x3c, 0x3c, 0x40]
        } else {
            [255, 255, 255]
        }
    } else {
        capsule_fill_rgb(t)
    };
    let mac_stroke = if dark {
        Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.13_f32)
    } else {
        Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.14_f32)
    };
    if disabled {
        let fill = match kind {
            Kind::Ghost => Color::NONE,
            _ => rgb(lerp_rgb(sec_base, ground, 0.45_f32)),
        };
        return ButtonVisuals {
            fill,
            stroke: if kind == Kind::Ghost {
                Color::NONE
            } else if t.is_macos_family() {
                Color::srgba(
                    if dark { 1.0_f32 } else { 0.0_f32 },
                    if dark { 1.0_f32 } else { 0.0_f32 },
                    if dark { 1.0_f32 } else { 0.0_f32 },
                    0.07_f32,
                )
            } else {
                Color::NONE
            },
            text: TokenColor::TextTertiary,
            has_border: kind != Kind::Ghost && t.is_macos_family(),
            on_accent_ring: false,
        };
    }
    match kind {
        Kind::Primary => {
            if t.is_macos_family() && !window_active {
                // Iconic AppKit behavior: default button dims to neutral push button when window is inactive.
                return ButtonVisuals {
                    fill: rgb(sec_base),
                    stroke: mac_stroke,
                    text: TokenColor::Text,
                    has_border: true,
                    on_accent_ring: false,
                };
            }
            let c = if pressed {
                lerp_rgb(t.accent, [0, 0, 0], 0.16_f32)
            } else if hovered {
                lerp_rgb(t.accent, [255, 255, 255], 0.09_f32)
            } else {
                t.accent
            };
            ButtonVisuals {
                fill: rgb(c),
                stroke: if t.is_macos_family() {
                    if dark {
                        Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.18_f32)
                    } else {
                        Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.08_f32)
                    }
                } else {
                    Color::NONE
                },
                text: TokenColor::OnAccent,
                has_border: t.is_macos_family(),
                on_accent_ring: true,
            }
        }
        Kind::Destructive => {
            // macOS Danger: refined system red ink on raised AppKit push button (g1-macos-glass 6.9).
            let c = if pressed {
                lerp_rgb(sec_base, t.blocked, 0.22_f32)
            } else if hovered {
                lerp_rgb(sec_base, t.blocked, 0.10_f32)
            } else {
                sec_base
            };
            ButtonVisuals {
                fill: rgb(c),
                stroke: if t.is_macos_family() {
                    mac_stroke
                } else if t.glass_material {
                    rim_color(t)
                } else {
                    Color::NONE
                },
                text: TokenColor::Custom(solve_danger_ink(t.blocked, c, dark)),
                has_border: t.is_macos_family() || t.glass_material,
                on_accent_ring: false,
            }
        }
        Kind::Secondary => {
            let c = if pressed {
                lerp_rgb(sec_base, t.text, if dark { 0.16_f32 } else { 0.12_f32 })
            } else if checked {
                lerp_rgb(sec_base, t.accent, 0.22_f32)
            } else if hovered {
                lerp_rgb(sec_base, t.text, if dark { 0.08_f32 } else { 0.05_f32 })
            } else {
                sec_base
            };
            let bordered = true;
            ButtonVisuals {
                fill: rgb(c),
                stroke: if checked {
                    rgb(t.accent)
                } else if t.is_macos_family() {
                    mac_stroke
                } else {
                    rim_color(t)
                },
                text: TokenColor::Text,
                has_border: bordered,
                on_accent_ring: false,
            }
        }
        Kind::Ghost => {
            let fill = if pressed {
                rgb(lerp_rgb(ground, t.text, 0.14_f32))
            } else if checked {
                rgb(t.segment)
            } else if hovered {
                rgb(t.hover)
            } else {
                Color::NONE
            };
            ButtonVisuals {
                fill,
                stroke: Color::NONE,
                text: TokenColor::Text,
                has_border: false,
                on_accent_ring: false,
            }
        }
    }
}

/// Component describing a styled [`UiButton`] for reactive theme/hover/press/disabled styling.
#[derive(Component, Clone, Debug)]
pub struct UiButtonStyle {
    pub kind: Kind,
    pub size: ControlSize,
    pub round: bool,
    pub icon_only: bool,
    pub busy: bool,
    pub checked: bool,
    pub preview: Option<PreviewState>,
}

#[derive(Component)]
struct ButtonFades {
    hover: UiTransition,
    press: UiTransition,
    initialized: bool,
}

impl Default for ButtonFades {
    fn default() -> Self {
        Self {
            hover: UiTransition::new(0.0, mac::HOVER_MS).with_ease(Ease::MacOut),
            press: UiTransition::new(0.0, mac::PRESS_MS).with_ease(Ease::MacOut),
            initialized: false,
        }
    }
}

fn tick_button_fades(
    time: Option<Res<Time<Real>>>,
    theme: Res<UiTheme>,
    mut active: ResMut<ActiveTransitions>,
    mut buttons: Query<(
        &mut ButtonFades,
        &UiButtonStyle,
        &Hovered,
        Has<Pressed>,
        Has<InteractionDisabled>,
    )>,
) {
    let dt = frame_secs(time.as_deref());
    for (fades, style, hovered, pressed, disabled) in &mut buttons {
        let snap = !fades.initialized
            || theme.reduced_motion()
            || !theme.tokens().is_macos_family()
            || style.preview.is_some()
            || disabled;
        let targets = (
            f32::from(hovered.get() && !disabled),
            f32::from(pressed && !disabled),
        );
        if fades.initialized
            && !fades.hover.is_animating()
            && !fades.press.is_animating()
            && (fades.hover.target, fades.press.target) == targets
        {
            continue;
        }
        let fades = fades.into_inner();
        fades.initialized = true;
        fades.hover.target = targets.0;
        fades.press.target = targets.1;
        fades.hover.duration_ms = theme.knobs.hover_ms;
        fades.press.duration_ms = theme.knobs.press_ms;
        fades.hover.step(dt, snap);
        fades.press.step(dt, snap);
        active.0 |= fades.hover.is_animating() || fades.press.is_animating();
    }
}

#[derive(Component, Clone, Copy, Debug)]
struct ButtonContentInk(Entity);

/// Builder for a native Bevy ECS button.
#[derive(Clone, Debug)]
pub struct UiButton {
    pub kind: Kind,
    pub label: String,
    pub accessible_name: String,
    pub icon: Option<Icon>,
    pub size: ControlSize,
    pub round: bool,
    pub disabled: bool,
    pub busy: bool,
    pub checked: bool,
    pub badge: Option<Badge>,
    pub full_width: bool,
    pub preview: Option<PreviewState>,
}

impl UiButton {
    pub fn new(kind: Kind, label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            kind,
            accessible_name: label.clone(),
            label,
            icon: None,
            size: ControlSize::Medium,
            round: false,
            disabled: false,
            busy: false,
            checked: false,
            badge: None,
            full_width: false,
            preview: None,
        }
    }

    pub fn primary(label: impl Into<String>) -> Self {
        Self::new(Kind::Primary, label)
    }

    pub fn secondary(label: impl Into<String>) -> Self {
        Self::new(Kind::Secondary, label)
    }

    pub fn ghost(label: impl Into<String>) -> Self {
        Self::new(Kind::Ghost, label)
    }

    pub fn destructive(label: impl Into<String>) -> Self {
        Self::new(Kind::Destructive, label)
    }

    pub fn icon_only(kind: Kind, icon: Icon, accessible_name: impl Into<String>) -> Self {
        Self {
            kind,
            label: String::new(),
            accessible_name: accessible_name.into(),
            icon: Some(icon),
            size: ControlSize::Medium,
            round: true,
            disabled: false,
            busy: false,
            checked: false,
            badge: None,
            full_width: false,
            preview: None,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.accessible_name = name.into();
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn small(mut self) -> Self {
        self.size = ControlSize::Small;
        self
    }

    pub fn large(mut self) -> Self {
        self.size = ControlSize::Large;
        self
    }

    pub fn round(mut self, on: bool) -> Self {
        self.round = on;
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn busy(mut self, on: bool) -> Self {
        self.busy = on;
        self
    }

    pub fn checked(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }

    pub fn badge(mut self, badge: Badge) -> Self {
        self.badge = Some(badge);
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// Force a visual state (e.g. for a Kit Board state matrix).
    pub fn preview_state(mut self, state: PreviewState) -> Self {
        self.preview = Some(state);
        if state == PreviewState::Busy {
            self.busy = true;
        }
        if state == PreviewState::Disabled {
            self.disabled = true;
        }
        self
    }

    /// Spawn this button as a child of `parent`, returning its [`Entity`] so callers can attach
    /// `.observe(|_: On<Activate>, ...| ...)` or markers.
    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let icon_only = self.label.is_empty();
        let h = self.size.height();
        let node = Node {
            height: Val::Px(h),
            min_height: Val::Px(h.max(24.0_f32)),
            min_width: Val::Px(if icon_only { h.max(24.0_f32) } else { 24.0_f32 }),
            width: if self.full_width {
                Val::Percent(100.0_f32)
            } else if icon_only {
                Val::Px(h)
            } else {
                Val::Auto
            },
            padding: if icon_only {
                UiRect::ZERO
            } else {
                UiRect::axes(Val::Px(self.size.pad_x()), Val::Px(0.0_f32))
            },
            column_gap: Val::Px(7.0_f32),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.0_f32)),
            border_radius: BorderRadius::all(Val::Px(if self.round { 999.0_f32 } else { 6.0_f32 })),
            ..default()
        };

        let text_color = match self.kind {
            Kind::Primary => TokenColor::OnAccent,
            Kind::Destructive => TokenColor::Danger,
            Kind::Secondary | Kind::Ghost => TokenColor::Text,
        };

        let forced_focus = self.preview == Some(PreviewState::Focus);
        let mut cmd = parent.spawn((
            node,
            CoreButton,
            Hovered::default(),
            TabIndex(0),
            FocusRing::new()
                .forced(forced_focus)
                .on_accent(self.kind == Kind::Primary),
            ax_button(self.accessible_name),
            BackgroundColor::default(),
            BorderColor::default(),
            BoxShadow::default(),
            ButtonFades::default(),
            UiButtonStyle {
                kind: self.kind,
                size: self.size,
                round: self.round,
                icon_only,
                busy: self.busy,
                checked: self.checked,
                preview: self.preview,
            },
        ));
        if self.disabled || self.busy {
            cmd.insert(InteractionDisabled);
        }
        if self.checked {
            cmd.insert(Checked);
        }

        let button_entity = cmd.id();
        let icon = self.icon;
        let label = self.label;
        let badge = self.badge;
        let busy = self.busy;
        let em = self.size.icon_em(self.round);
        let font_role = if self.kind == Kind::Primary {
            FontRole::Semibold
        } else {
            FontRole::Ui
        };

        cmd.with_children(|p| {
            if busy {
                p.spawn((
                    ButtonContentInk(button_entity),
                    icon_node(Icon::Refresh, em, text_color),
                ));
            } else if let Some(ic) = icon {
                p.spawn((
                    ButtonContentInk(button_entity),
                    icon_node(ic, em, text_color),
                ));
            }
            if !label.is_empty() {
                p.spawn((
                    ButtonContentInk(button_entity),
                    Text::new(label),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole {
                        color: text_color,
                        size: if self.size == ControlSize::Small {
                            TextSizeRole::Caption
                        } else {
                            TextSizeRole::Body
                        },
                        font: font_role,
                    },
                ));
            }
            if let Some(b) = badge {
                match b {
                    Badge::Dot => {
                        p.spawn((
                            Node {
                                width: Val::Px(7.0_f32),
                                height: Val::Px(7.0_f32),
                                border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                                ..default()
                            },
                            BackgroundColor::default(),
                            crate::theme::BgRole(TokenColor::Accent),
                        ));
                    }
                    Badge::Count(n) => {
                        p.spawn((
                            Node {
                                min_width: Val::Px(18.0_f32),
                                height: Val::Px(18.0_f32),
                                padding: UiRect::axes(Val::Px(5.0_f32), Val::Px(0.0_f32)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                                ..default()
                            },
                            BackgroundColor::default(),
                            crate::theme::BgRole(TokenColor::Accent),
                            children![(
                                Text::new(n.to_string()),
                                TextFont::default(),
                                TextColor::WHITE,
                                TextRole {
                                    color: TokenColor::OnAccent,
                                    size: TextSizeRole::Micro,
                                    font: FontRole::Semibold,
                                },
                            )],
                        ));
                    }
                }
            }
        });

        button_entity
    }
}

/// Plugin maintaining OS-native button visual states (rest / hover / pressed / checked / disabled).
pub struct ButtonStylePlugin;

impl Plugin for ButtonStylePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            tick_button_fades
                .after(tick_transitions)
                .in_set(MotionTickSet),
        )
        .add_systems(PostUpdate, sync_button_styles.in_set(crate::UiStyleSet));
    }
}

type ButtonQueryItem<'a> = (
    Entity,
    Ref<'a, UiButtonStyle>,
    Ref<'a, Hovered>,
    Option<Ref<'a, ButtonFades>>,
    Has<Pressed>,
    Has<InteractionDisabled>,
    Has<Checked>,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut Node,
    Option<&'a mut BoxShadow>,
    Option<&'a mut FocusRing>,
);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_button_styles(
    theme: Res<UiTheme>,
    window_active: Option<Res<UiWindowActive>>,
    added_pressed: Query<(), Added<Pressed>>,
    mut removed_pressed: RemovedComponents<Pressed>,
    added_checked: Query<(), Added<Checked>>,
    mut removed_checked: RemovedComponents<Checked>,
    added_disabled: Query<(), Added<InteractionDisabled>>,
    mut removed_disabled: RemovedComponents<InteractionDisabled>,
    mut q: Query<ButtonQueryItem<'_>>,
    mut inks: Query<(Ref<ButtonContentInk>, &mut TextRole)>,
) {
    let is_active = window_active.as_ref().is_none_or(|w| w.0);
    let active_changed = window_active.as_ref().is_some_and(|w| w.is_changed());
    let global_dirty = theme.is_changed()
        || active_changed
        || !added_pressed.is_empty()
        || removed_pressed.read().next().is_some()
        || !added_checked.is_empty()
        || removed_checked.read().next().is_some()
        || !added_disabled.is_empty()
        || removed_disabled.read().next().is_some();
    let t = theme.tokens();
    let dark = t.scheme != Scheme::Light;
    let text_scale = theme.look.text_scale;

    for (
        _entity,
        style,
        hovered,
        fades,
        pressed,
        disabled,
        checked,
        mut bg,
        mut border,
        mut node,
        shadow,
        ring,
    ) in &mut q
    {
        if !global_dirty
            && !style.is_changed()
            && !hovered.is_changed()
            && !fades.as_ref().is_some_and(|f| f.is_changed())
        {
            continue;
        }
        let m = controls::control_metrics(t, text_scale, style.size.to_control_size());
        if node.height != Val::Px(m.height) {
            node.height = Val::Px(m.height);
        }
        let mh = Val::Px(m.height.max(24.0_f32));
        if node.min_height != mh {
            node.min_height = mh;
        }
        if style.icon_only {
            if node.width != Val::Px(m.height) {
                node.width = Val::Px(m.height);
            }
            if node.min_width != mh {
                node.min_width = mh;
            }
            if node.padding != UiRect::ZERO {
                node.padding = UiRect::ZERO;
            }
        } else {
            let pad = UiRect::axes(Val::Px(m.pad_x), Val::Px(0.0_f32));
            if node.padding != pad {
                node.padding = pad;
            }
            if node.column_gap != Val::Px(m.icon_gap) {
                node.column_gap = Val::Px(m.icon_gap);
            }
        }

        let radius = if style.round && t.is_macos_family() {
            999.0_f32
        } else if style.round && style.icon_only {
            if t.gnome_flat { 999.0_f32 } else { m.corner() }
        } else {
            m.corner()
        };
        let rad = BorderRadius::all(Val::Px(radius));
        if node.border_radius != rad {
            node.border_radius = rad;
        }

        let (eff_hover, eff_press, eff_disabled) = match style.preview {
            Some(PreviewState::Rest) | Some(PreviewState::Focus) => (false, false, false),
            Some(PreviewState::Hover) => (true, false, false),
            Some(PreviewState::Pressed) => (true, true, false),
            Some(PreviewState::Disabled) | Some(PreviewState::Busy) => (false, false, true),
            None => (hovered.get(), pressed, disabled),
        };

        let vis = resolve_button_visuals_with_active(
            t,
            style.kind,
            eff_hover,
            eff_press,
            eff_disabled,
            checked || style.checked,
            is_active,
        );
        let (fill, stroke) = if let Some(ref fades) = fades
            && t.is_macos_family()
            && style.preview.is_none()
            && !eff_disabled
            && fades.initialized
        {
            let state = |h, p| {
                resolve_button_visuals_with_active(
                    t,
                    style.kind,
                    h,
                    p,
                    false,
                    checked || style.checked,
                    is_active,
                )
            };
            let rest = state(false, false);
            let hover = state(true, false);
            let press = state(true, true);
            let mix = |a: Color, b: Color, c: Color| {
                let interpolate = |a: Color, b: Color, p| {
                    // A transparent wash has the RGB of its visible endpoint, not black.
                    let (mut a, mut b) = (a.to_srgba(), b.to_srgba());
                    if a.alpha == 0.0 {
                        a = Srgba::new(b.red, b.green, b.blue, 0.0);
                    }
                    if b.alpha == 0.0 {
                        b = Srgba::new(a.red, a.green, a.blue, 0.0);
                    }
                    Color::from(a.mix(&b, p))
                };
                interpolate(
                    interpolate(a, b, fades.hover.value()),
                    c,
                    fades.press.value(),
                )
            };
            (
                mix(rest.fill, hover.fill, press.fill),
                mix(rest.stroke, hover.stroke, press.stroke),
            )
        } else {
            (vis.fill, vis.stroke)
        };
        bg.0 = fill;
        *border = BorderColor::all(stroke);
        let b = if vis.has_border {
            UiRect::all(Val::Px(1.0_f32))
        } else {
            UiRect::ZERO
        };
        if node.border != b {
            node.border = b;
        }
        if let Some(mut sh) = shadow {
            let want_shadow = if t.is_macos_family() && !eff_disabled && style.kind != Kind::Ghost {
                BoxShadow(vec![ShadowStyle {
                    color: Color::srgba(
                        0.0_f32,
                        0.0_f32,
                        0.0_f32,
                        (if dark { 0.28_f32 } else { 0.13_f32 })
                            * (1.0
                                - if style.preview.is_none() {
                                    fades
                                        .as_ref()
                                        .filter(|f| f.initialized)
                                        .map_or(f32::from(eff_press), |f| f.press.value())
                                } else {
                                    f32::from(eff_press)
                                }),
                    ),
                    x_offset: Val::Px(0.0_f32),
                    y_offset: Val::Px(0.75_f32),
                    spread_radius: Val::Px(0.0_f32),
                    blur_radius: Val::Px(1.75_f32),
                }])
            } else {
                BoxShadow::default()
            };
            if *sh != want_shadow {
                *sh = want_shadow;
            }
        }
        if let Some(mut r) = ring
            && r.on_accent_fill != vis.on_accent_ring
        {
            r.on_accent_fill = vis.on_accent_ring;
        }
    }

    for (ink_ref, mut role) in &mut inks {
        if let Ok((_, style, hovered, _, pressed, disabled, checked, ..)) = q.get(ink_ref.0) {
            if !global_dirty
                && !ink_ref.is_changed()
                && !style.is_changed()
                && !hovered.is_changed()
            {
                continue;
            }
            let (eff_hover, eff_press, eff_disabled) = match style.preview {
                Some(PreviewState::Rest) | Some(PreviewState::Focus) => (false, false, false),
                Some(PreviewState::Hover) => (true, false, false),
                Some(PreviewState::Pressed) => (true, true, false),
                Some(PreviewState::Disabled) | Some(PreviewState::Busy) => (false, false, true),
                None => (hovered.get(), pressed, disabled),
            };
            let vis = resolve_button_visuals_with_active(
                t,
                style.kind,
                eff_hover,
                eff_press,
                eff_disabled,
                checked || style.checked,
                is_active,
            );
            if role.color != vis.text {
                role.color = vis.text;
            }
        }
    }
}

#[cfg(test)]
mod motion_tests {
    use super::*;

    #[test]
    fn macos_button_hover_and_press_ease_out_on_their_respective_deadlines() {
        let fades = ButtonFades::default();
        for (mut transition, ms) in [(fades.hover, 120.0), (fades.press, 80.0)] {
            assert_eq!(transition.duration_ms, ms);
            transition.target = 1.0;
            transition.step(ms / 2000.0, false);
            assert!((0.5..1.0).contains(&transition.value()));
            transition.step(ms / 2000.0, false);
            assert_eq!(transition.value(), 1.0);
            transition.target = 0.0;
            transition.step(0.0, true);
            assert_eq!(transition.value(), 0.0);
        }
    }
}
