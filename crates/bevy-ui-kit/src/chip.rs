//! Semantic Chip and Badge pills (status tags, counters, filter chips).

use bevy::prelude::*;
use bevy::ui::BorderRadius;

use crate::theme::{FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, lerp_rgb, rgb};

/// Semantic tone for a chip or badge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChipKind {
    #[default]
    Neutral,
    Accent,
    Good,
    Warn,
    Danger,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct UiChipStyle(pub ChipKind);

/// Compact pill chip with optional status dot.
pub struct UiChip {
    pub kind: ChipKind,
    pub label: String,
    pub dot: bool,
}

impl UiChip {
    pub fn new(kind: ChipKind, label: impl Into<String>) -> Self {
        Self {
            kind,
            label: label.into(),
            dot: false,
        }
    }

    pub fn dot(mut self) -> Self {
        self.dot = true;
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let fg = match self.kind {
            ChipKind::Neutral => TokenColor::TextDim,
            ChipKind::Accent => TokenColor::Accent,
            ChipKind::Good => TokenColor::Done,
            ChipKind::Warn => TokenColor::Working,
            ChipKind::Danger => TokenColor::Danger,
        };
        let mut cmd = parent.spawn((
            Node {
                height: Val::Px(22.0_f32),
                padding: UiRect::axes(Val::Px(8.0_f32), Val::Px(0.0_f32)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(5.0_f32),
                border: UiRect::all(Val::Px(1.0_f32)),
                border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                ..default()
            },
            BackgroundColor::default(),
            BorderColor::default(),
            UiChipStyle(self.kind),
        ));
        let dot = self.dot;
        let label = self.label;
        cmd.with_children(|p| {
            if dot {
                p.spawn((
                    Node {
                        width: Val::Px(6.0_f32),
                        height: Val::Px(6.0_f32),
                        border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                        ..default()
                    },
                    BackgroundColor::default(),
                    crate::theme::BgRole(fg),
                ));
            }
            p.spawn((
                Text::new(label),
                TextFont::default(),
                TextColor::WHITE,
                TextRole {
                    color: fg,
                    size: TextSizeRole::Caption,
                    font: FontRole::Semibold,
                },
            ));
        });
        cmd.id()
    }
}

/// Plugin updating chip surface & hairline tints from [`UiTheme`].
pub struct ChipPlugin;

impl Plugin for ChipPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, sync_chips.in_set(crate::UiStyleSet));
    }
}

fn sync_chips(
    theme: Res<UiTheme>,
    mut q: Query<(
        Ref<UiChipStyle>,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Node,
    )>,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    let radius = if t.windows_fluent { 4.0_f32 } else { 999.0_f32 };
    let bordered = !(t.gnome_flat || t.windows_fluent || t.is_macos_family() || t.kde_flat);
    let rad = BorderRadius::all(Val::Px(radius));
    let b = if bordered {
        UiRect::all(Val::Px(1.0_f32))
    } else {
        UiRect::ZERO
    };
    for (style, mut bg, mut border, mut node) in &mut q {
        if !theme_changed && !style.is_changed() {
            continue;
        }
        if node.border_radius != rad {
            node.border_radius = rad;
        }
        if node.border != b {
            node.border = b;
        }
        let dark = t.scheme != bevy_ui_core::tokens::Scheme::Light;
        let (fill, stroke) = match style.0 {
            ChipKind::Neutral => (
                crate::controls::fg_wash(t, t.card, if dark { 0.11_f32 } else { 0.08_f32 }),
                t.line,
            ),
            ChipKind::Accent => (
                lerp_rgb(t.card, t.accent, 0.16_f32),
                lerp_rgb(t.card, t.accent, 0.36_f32),
            ),
            ChipKind::Good => (
                lerp_rgb(t.card, t.done, 0.16_f32),
                lerp_rgb(t.card, t.done, 0.36_f32),
            ),
            ChipKind::Warn => (
                lerp_rgb(t.card, t.working, 0.16_f32),
                lerp_rgb(t.card, t.working, 0.36_f32),
            ),
            ChipKind::Danger => (
                lerp_rgb(t.card, t.blocked, 0.16_f32),
                lerp_rgb(t.card, t.blocked, 0.36_f32),
            ),
        };
        bg.0 = rgb(fill);
        *border = BorderColor::all(if bordered { rgb(stroke) } else { Color::NONE });
    }
}
