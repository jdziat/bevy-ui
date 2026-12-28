//! Resizable horizontal or vertical SplitPane container with draggable sash.

use bevy::picking::events::{Drag, Pointer};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;

use crate::theme::{TokenColor, UiTheme, rgb};

/// Split orientation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

/// Live ratio state (`0.1..=0.9`) of a [`UiSplitPane`].
#[derive(Component, Clone, Copy, Debug)]
pub struct UiSplitState {
    pub axis: SplitAxis,
    pub ratio: f32,
    pub min_ratio: f32,
    pub max_ratio: f32,
}

#[derive(Component, Clone, Copy, Debug)]
struct SplitFirst(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct SplitSecond(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct SplitSash(Entity);

/// Two-pane split container with draggable divider sash.
pub struct UiSplitPane {
    pub axis: SplitAxis,
    pub ratio: f32,
    pub min_ratio: f32,
    pub max_ratio: f32,
}

impl UiSplitPane {
    pub fn horizontal(ratio: f32) -> Self {
        Self {
            axis: SplitAxis::Horizontal,
            ratio: ratio.clamp(0.15_f32, 0.85_f32),
            min_ratio: 0.15_f32,
            max_ratio: 0.85_f32,
        }
    }

    pub fn vertical(ratio: f32) -> Self {
        Self {
            axis: SplitAxis::Vertical,
            ..Self::horizontal(ratio)
        }
    }

    pub fn spawn_in(
        self,
        parent: &mut ChildSpawnerCommands,
        first: impl FnOnce(&mut ChildSpawnerCommands),
        second: impl FnOnce(&mut ChildSpawnerCommands),
    ) -> Entity {
        let horizontal = self.axis == SplitAxis::Horizontal;
        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                height: Val::Percent(100.0_f32),
                flex_grow: 1.0_f32,
                flex_direction: if horizontal {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                },
                ..default()
            },
            UiSplitState {
                axis: self.axis,
                ratio: self.ratio,
                min_ratio: self.min_ratio,
                max_ratio: self.max_ratio,
            },
        ));
        let root = cmd.id();
        let pct_a = self.ratio * 100.0_f32;
        let pct_b = (1.0_f32 - self.ratio) * 100.0_f32;
        cmd.with_children(|p| {
            p.spawn((
                SplitFirst(root),
                Node {
                    width: if horizontal {
                        Val::Percent(pct_a)
                    } else {
                        Val::Percent(100.0_f32)
                    },
                    height: if horizontal {
                        Val::Percent(100.0_f32)
                    } else {
                        Val::Percent(pct_a)
                    },
                    overflow: Overflow::clip(),
                    ..default()
                },
            ))
            .with_children(first);

            p.spawn((
                SplitSash(root),
                Node {
                    width: if horizontal {
                        Val::Px(5.0_f32)
                    } else {
                        Val::Percent(100.0_f32)
                    },
                    height: if horizontal {
                        Val::Percent(100.0_f32)
                    } else {
                        Val::Px(5.0_f32)
                    },
                    ..default()
                },
                Hovered::default(),
                BackgroundColor::default(),
            ));

            p.spawn((
                SplitSecond(root),
                Node {
                    width: if horizontal {
                        Val::Percent(pct_b)
                    } else {
                        Val::Percent(100.0_f32)
                    },
                    height: if horizontal {
                        Val::Percent(100.0_f32)
                    } else {
                        Val::Percent(pct_b)
                    },
                    overflow: Overflow::clip(),
                    ..default()
                },
            ))
            .with_children(second);
        });
        root
    }
}

/// Plugin handling split sash drag and pane sizing.
pub struct SplitPlugin;

impl Plugin for SplitPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_sash_drag)
            .add_systems(PostUpdate, sync_splits);
    }
}

fn on_sash_drag(
    drag: On<Pointer<Drag>>,
    sashes: Query<&SplitSash>,
    mut splits: Query<(&mut UiSplitState, &ComputedNode)>,
) {
    let Ok(sash) = sashes.get(drag.entity) else {
        return;
    };
    let Ok((mut st, computed)) = splits.get_mut(sash.0) else {
        return;
    };
    let scale = computed.inverse_scale_factor;
    let total = match st.axis {
        SplitAxis::Horizontal => (computed.size.x * scale).max(1.0_f32),
        SplitAxis::Vertical => (computed.size.y * scale).max(1.0_f32),
    };
    let delta = match st.axis {
        SplitAxis::Horizontal => drag.delta.x,
        SplitAxis::Vertical => drag.delta.y,
    };
    st.ratio = (st.ratio + delta / total).clamp(st.min_ratio, st.max_ratio);
}

fn sync_splits(
    theme: Res<UiTheme>,
    splits: Query<&UiSplitState>,
    mut firsts: Query<(&SplitFirst, &mut Node), Without<SplitSecond>>,
    mut seconds: Query<(&SplitSecond, &mut Node), Without<SplitFirst>>,
    mut sashes: Query<(&Hovered, &mut BackgroundColor), With<SplitSash>>,
) {
    let t = theme.tokens();
    for (f, mut node) in &mut firsts {
        if let Ok(st) = splits.get(f.0) {
            let pct = st.ratio * 100.0_f32;
            match st.axis {
                SplitAxis::Horizontal => node.width = Val::Percent(pct),
                SplitAxis::Vertical => node.height = Val::Percent(pct),
            }
        }
    }
    for (s, mut node) in &mut seconds {
        if let Ok(st) = splits.get(s.0) {
            let pct = (1.0_f32 - st.ratio) * 100.0_f32;
            match st.axis {
                SplitAxis::Horizontal => node.width = Val::Percent(pct),
                SplitAxis::Vertical => node.height = Val::Percent(pct),
            }
        }
    }
    for (hovered, mut bg) in &mut sashes {
        bg.0 = if hovered.get() {
            rgb(t.accent)
        } else {
            theme.color(TokenColor::Line)
        };
    }
}
