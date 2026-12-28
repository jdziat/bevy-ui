//! Native Bevy 0.18 Card widget with header tint, status dot, selection outline, and body slot.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BackgroundGradient, BorderGradient, BorderRadius, BoxShadow};
use bevy::ui_widgets::Button as CoreButton;
use bevy_ui_core::tokens::Rgb;

use crate::a11y::ax_button;
use crate::focus::FocusRing;
use crate::theme::{
    FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, UiWindowActive, glass_fill,
    glass_highlight, glass_rim, lerp_rgb, panel_shadow, rgb, rim_color,
};

/// Reactive state on a [`UiCard`] entity.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiCardState {
    pub selected: bool,
    pub tint: Option<Rgb>,
}

#[derive(Component, Clone, Copy, Debug)]
struct CardHeader(Entity);

/// Selectable card surface with header bar, optional status dot, subtitle, and body content.
pub struct UiCard {
    pub title: String,
    pub subtitle: Option<String>,
    pub tint: Option<Rgb>,
    pub dot: Option<Rgb>,
    pub selected: bool,
}

impl UiCard {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            tint: None,
            dot: None,
            selected: false,
        }
    }

    pub fn subtitle(mut self, sub: impl Into<String>) -> Self {
        self.subtitle = Some(sub.into());
        self
    }

    pub fn tint(mut self, tint: Rgb) -> Self {
        self.tint = Some(tint);
        self
    }

    pub fn dot(mut self, dot: Rgb) -> Self {
        self.dot = Some(dot);
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    pub fn spawn_in(
        self,
        parent: &mut ChildSpawnerCommands,
        body: impl FnOnce(&mut ChildSpawnerCommands),
    ) -> Entity {
        let mut cmd = parent.spawn((
            Node {
                flex_grow: 1.0_f32,
                min_height: Val::Px(120.0_f32),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(Val::Px(1.5_f32)),
                border_radius: BorderRadius::all(Val::Px(10.0_f32)),
                overflow: Overflow::clip(),
                ..default()
            },
            CoreButton,
            Hovered::default(),
            TabIndex(0),
            FocusRing::new(),
            ax_button(&self.title),
            BackgroundColor::default(),
            BorderColor::default(),
            BoxShadow::default(),
            BackgroundGradient::default(),
            BorderGradient::default(),
            UiCardState {
                selected: self.selected,
                tint: self.tint,
            },
        ));
        let card = cmd.id();
        let title = self.title;
        let subtitle = self.subtitle;
        let dot = self.dot;
        cmd.with_children(|p| {
            p.spawn((
                CardHeader(card),
                Node {
                    width: Val::Percent(100.0_f32),
                    min_height: Val::Px(32.0_f32),
                    padding: UiRect::axes(Val::Px(12.0_f32), Val::Px(6.0_f32)),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0_f32),
                    ..default()
                },
                BackgroundColor::default(),
            ))
            .with_children(|hdr| {
                if let Some(d) = dot {
                    hdr.spawn((
                        Node {
                            width: Val::Px(7.0_f32),
                            height: Val::Px(7.0_f32),
                            border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                            ..default()
                        },
                        BackgroundColor(rgb(d)),
                    ));
                }
                hdr.spawn((
                    Text::new(title),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole {
                        color: TokenColor::Text,
                        size: TextSizeRole::Body,
                        font: FontRole::Semibold,
                    },
                ));
                if let Some(sub) = subtitle {
                    hdr.spawn((
                        Text::new(sub),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::caption(),
                    ));
                }
            });

            p.spawn((
                Node {
                    width: Val::Percent(100.0_f32),
                    flex_grow: 1.0_f32,
                    padding: UiRect::all(Val::Px(12.0_f32)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0_f32),
                    ..default()
                },
                BackgroundColor::default(),
                crate::theme::BgRole(TokenColor::TerminalBg),
            ))
            .with_children(body);
        });
        card
    }
}

/// Plugin maintaining [`UiCard`] surface, header tint, and selection highlight.
pub struct CardPlugin;

impl Plugin for CardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, sync_cards.in_set(crate::UiStyleSet));
    }
}

#[allow(clippy::type_complexity)]
fn sync_cards(
    theme: Res<UiTheme>,
    window_active: Option<Res<UiWindowActive>>,
    mut cards: Query<(
        Ref<UiCardState>,
        Ref<Hovered>,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut BoxShadow,
        &mut BackgroundGradient,
        &mut BorderGradient,
        &mut Node,
    )>,
    mut headers: Query<(&CardHeader, &mut BackgroundColor), Without<UiCardState>>,
) {
    let theme_changed = theme.is_changed();
    let active_changed = window_active.as_ref().is_some_and(|w| w.is_changed());
    let is_active = window_active.as_ref().is_none_or(|w| w.0);
    let global_dirty = theme_changed || active_changed;
    let t = theme.tokens();
    let rad = BorderRadius::all(Val::Px(t.r_card));
    for (st, hovered, mut bg, mut border, mut shadow, mut highlight, mut rim, mut node) in
        &mut cards
    {
        if !global_dirty && !st.is_changed() && !hovered.is_changed() {
            continue;
        }
        if node.border_radius != rad {
            node.border_radius = rad;
        }
        bg.0 = glass_fill(t, t.card);
        *highlight = glass_highlight(t);
        let directional = t.macos_glass && !(hovered.get() || st.selected && is_active);
        *rim = if directional {
            glass_rim(t)
        } else {
            BorderGradient::default()
        };
        node.border = UiRect::all(Val::Px(if t.is_macos_family() { 1.0 } else { 1.5 }));
        *border = BorderColor::all(if directional {
            Color::NONE
        } else if st.selected {
            if t.is_macos_family() {
                let a = t.accent;
                if is_active {
                    Color::srgba_u8(a[0], a[1], a[2], 188)
                } else {
                    rim_color(t)
                }
            } else {
                rgb(t.accent)
            }
        } else if hovered.get() {
            rgb(t.border)
        } else {
            rim_color(t)
        });
        let target_shadow = if t.macos_glass {
            panel_shadow(t, if st.selected { 0.8_f32 } else { 0.45_f32 })
        } else {
            BoxShadow::default()
        };
        if *shadow != target_shadow {
            *shadow = target_shadow;
        }
    }
    for (hdr, mut bg) in &mut headers {
        if let Ok((st, ..)) = cards.get(hdr.0) {
            if !global_dirty && !st.is_changed() {
                continue;
            }
            let base = if st.selected {
                let tint = st.tint.unwrap_or(t.accent);
                lerp_rgb(
                    t.card,
                    tint,
                    if t.is_macos_family() {
                        if is_active { 0.20_f32 } else { 0.08_f32 }
                    } else {
                        0.24_f32
                    },
                )
            } else {
                t.card
            };
            bg.0 = if t.macos_glass && !st.selected {
                Color::NONE
            } else {
                rgb(base)
            };
        }
    }
}
