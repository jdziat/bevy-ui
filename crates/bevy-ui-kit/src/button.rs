//! Native Bevy 0.18 ECS button widget with Primary, Secondary, Ghost, and Destructive kinds,
//! OS-calibrated sizes (>= 24 px target), icons, badges, busy/disabled/checked states, and AccessKit.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, Checked, InteractionDisabled, Pressed};
use bevy::ui_widgets::Button as CoreButton;

use crate::a11y::ax_button;
use crate::focus::FocusRing;
use crate::icons::{EM, EM_ROUND, EM_SMALL, Icon, icon_node};
use crate::theme::{
    FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, capsule_fill_rgb, lerp_rgb, rgb,
    rim_color,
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

/// Component describing a styled [`UiButton`] for reactive theme/hover/press/disabled styling.
#[derive(Component, Clone, Debug)]
pub struct UiButtonStyle {
    pub kind: Kind,
    pub size: ControlSize,
    pub round: bool,
    pub busy: bool,
    pub checked: bool,
}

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

    /// Spawn this button as a child of `parent`, returning its [`Entity`] so callers can attach
    /// `.observe(|_: On<Activate>, ...| ...)` or markers.
    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let h = self.size.height();
        let node = Node {
            height: Val::Px(h),
            min_height: Val::Px(h.max(24.0_f32)),
            min_width: Val::Px(if self.round && self.label.is_empty() {
                h.max(24.0_f32)
            } else {
                24.0_f32
            }),
            width: if self.full_width {
                Val::Percent(100.0_f32)
            } else if self.round && self.label.is_empty() {
                Val::Px(h)
            } else {
                Val::Auto
            },
            padding: if self.round && self.label.is_empty() {
                UiRect::ZERO
            } else {
                UiRect::axes(Val::Px(self.size.pad_x()), Val::Px(0.0_f32))
            },
            column_gap: Val::Px(6.0_f32),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.0_f32)),
            border_radius: BorderRadius::all(Val::Px(if self.round { 999.0_f32 } else { 6.0_f32 })),
            ..default()
        };

        let text_color = match self.kind {
            Kind::Primary => TokenColor::OnAccent,
            Kind::Destructive => TokenColor::OnDanger,
            Kind::Secondary | Kind::Ghost => TokenColor::Text,
        };

        let mut cmd = parent.spawn((
            node,
            CoreButton,
            Hovered::default(),
            TabIndex(0),
            FocusRing::new(),
            ax_button(self.accessible_name),
            BackgroundColor::default(),
            BorderColor::default(),
            UiButtonStyle {
                kind: self.kind,
                size: self.size,
                round: self.round,
                busy: self.busy,
                checked: self.checked,
            },
        ));
        if self.disabled || self.busy {
            cmd.insert(InteractionDisabled);
        }
        if self.checked {
            cmd.insert(Checked);
        }

        let icon = self.icon;
        let label = self.label;
        let badge = self.badge;
        let busy = self.busy;
        let em = self.size.icon_em(self.round);
        let font_role = if matches!(self.kind, Kind::Primary | Kind::Destructive)
            || self.size == ControlSize::Large
        {
            FontRole::Semibold
        } else {
            FontRole::Ui
        };

        cmd.with_children(|p| {
            if busy {
                p.spawn(icon_node(Icon::Refresh, em, text_color));
            } else if let Some(ic) = icon {
                p.spawn(icon_node(ic, em, text_color));
            }
            if !label.is_empty() {
                p.spawn((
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

        cmd.id()
    }
}

/// Plugin maintaining button visual states (rest / hover / pressed / checked / disabled).
pub struct ButtonStylePlugin;

impl Plugin for ButtonStylePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, sync_button_styles);
    }
}

#[allow(clippy::type_complexity)]
fn sync_button_styles(
    theme: Res<UiTheme>,
    mut q: Query<(
        &UiButtonStyle,
        &Hovered,
        Has<Pressed>,
        Has<InteractionDisabled>,
        Has<Checked>,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Node,
    )>,
) {
    let t = theme.tokens();
    for (style, hovered, pressed, disabled, checked, mut bg, mut border, mut node) in &mut q {
        let radius = if style.round || (t.is_macos_family() && style.size == ControlSize::Large) {
            999.0_f32
        } else {
            t.r_control
        };
        node.border_radius = BorderRadius::all(Val::Px(radius));

        let (fill, stroke) = match style.kind {
            Kind::Primary => {
                let base = t.accent;
                let col = if disabled {
                    lerp_rgb(t.card, t.text_dim, 0.25_f32)
                } else if pressed {
                    lerp_rgb(base, [0, 0, 0], 0.16_f32)
                } else if hovered.get() {
                    lerp_rgb(base, [255, 255, 255], 0.10_f32)
                } else {
                    base
                };
                (rgb(col), Color::NONE)
            }
            Kind::Destructive => {
                let base = t.blocked;
                let col = if disabled {
                    lerp_rgb(t.card, t.text_dim, 0.25_f32)
                } else if pressed {
                    lerp_rgb(base, [0, 0, 0], 0.18_f32)
                } else if hovered.get() {
                    lerp_rgb(base, [255, 255, 255], 0.10_f32)
                } else {
                    base
                };
                (rgb(col), Color::NONE)
            }
            Kind::Secondary => {
                let base = if t.is_macos_family() {
                    capsule_fill_rgb(t)
                } else {
                    t.card
                };
                let col = if disabled {
                    lerp_rgb(base, t.app_bg, 0.4_f32)
                } else if pressed {
                    lerp_rgb(base, t.text, 0.14_f32)
                } else if checked || style.checked {
                    lerp_rgb(base, t.accent, 0.22_f32)
                } else if hovered.get() {
                    lerp_rgb(base, t.text, 0.08_f32)
                } else {
                    base
                };
                let stroke = if checked || style.checked {
                    rgb(t.accent)
                } else {
                    rim_color(t)
                };
                (rgb(col), stroke)
            }
            Kind::Ghost => {
                let fill = if disabled {
                    Color::NONE
                } else if pressed {
                    rgb(lerp_rgb(t.card, t.text, 0.16_f32))
                } else if checked || style.checked {
                    rgb(t.segment)
                } else if hovered.get() {
                    rgb(t.hover)
                } else {
                    Color::NONE
                };
                let stroke = if checked || style.checked {
                    rgb(t.line)
                } else {
                    Color::NONE
                };
                (fill, stroke)
            }
        };

        bg.0 = fill;
        *border = BorderColor::all(stroke);
    }
}
