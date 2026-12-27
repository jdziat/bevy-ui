//! Compact 5-cell sidebar status filter bar ([`UiStatusStrip`]), ported from manta-ray's G21 spec.
//!
//! Renders the five operational states (`Blocked`, `Working`, `Idle`, `Done`, `Exited`) as a
//! single capsule on macOS or 5 OS-native interactive cells on GNOME / Windows / KDE:
//! - Windows 11 adds a 16×3 px bottom accent pill on selected filter cells.
//! - Zero-count cells stay legible (>= 3:1 contrast) without shouting.
//! - Counts cap at `99+` so widths never jump.
//! - Collapsible to a single quiet summary line that omits zero counts.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BackgroundGradient, BorderGradient, BorderRadius};
use bevy::ui_widgets::{Activate, Button as CoreButton};
use bevy_ui_core::tokens::{Rgb, Scheme, Tokens};

use crate::a11y::{ax_button, ax_node};
use crate::controls::{InkRole, fg_wash, ink, windows_control_edge};
use crate::focus::FocusRing;
use crate::icons::{Icon, icon_node};
use crate::theme::{
    FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, capsule_fill_rgb, glass_fill,
    glass_highlight, glass_rim, lerp_rgb, rgb, rim_color,
};

/// The five status cells in fixed visual order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatusCellKind {
    Blocked,
    Working,
    Idle,
    Done,
    Exited,
}

impl StatusCellKind {
    pub const ALL: [StatusCellKind; 5] = [
        StatusCellKind::Blocked,
        StatusCellKind::Working,
        StatusCellKind::Idle,
        StatusCellKind::Done,
        StatusCellKind::Exited,
    ];

    pub const fn bit(self) -> u8 {
        match self {
            StatusCellKind::Blocked => 1 << 0,
            StatusCellKind::Working => 1 << 1,
            StatusCellKind::Idle => 1 << 2,
            StatusCellKind::Done => 1 << 3,
            StatusCellKind::Exited => 1 << 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            StatusCellKind::Blocked => "Blocked",
            StatusCellKind::Working => "Working",
            StatusCellKind::Idle => "Idle",
            StatusCellKind::Done => "Done",
            StatusCellKind::Exited => "Exited",
        }
    }

    pub const fn short(self) -> &'static str {
        match self {
            StatusCellKind::Blocked => "Blk",
            StatusCellKind::Working => "Wrk",
            StatusCellKind::Idle => "Idl",
            StatusCellKind::Done => "Don",
            StatusCellKind::Exited => "Ext",
        }
    }

    pub fn accent_rgb(self, t: &Tokens) -> Rgb {
        match self {
            StatusCellKind::Blocked => t.blocked,
            StatusCellKind::Working => t.working,
            StatusCellKind::Idle => t.idle,
            StatusCellKind::Done => t.done,
            StatusCellKind::Exited => t.text_dim,
        }
    }
}

/// Counts for the five cells of a [`UiStatusStrip`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatusCounts {
    pub blocked: usize,
    pub working: usize,
    pub idle: usize,
    pub done: usize,
    pub exited: usize,
}

impl StatusCounts {
    pub const fn get(self, kind: StatusCellKind) -> usize {
        match kind {
            StatusCellKind::Blocked => self.blocked,
            StatusCellKind::Working => self.working,
            StatusCellKind::Idle => self.idle,
            StatusCellKind::Done => self.done,
            StatusCellKind::Exited => self.exited,
        }
    }

    /// Format a cell count capped at `99+`.
    pub fn format_count(n: usize) -> String {
        if n > 99 {
            "99+".to_string()
        } else {
            n.to_string()
        }
    }

    /// Single-line collapsed summary omitting zero counts (e.g. `"2 blocked · 4 working · 1 done"`).
    pub fn summary_line(self) -> String {
        let mut parts = Vec::new();
        for kind in StatusCellKind::ALL {
            let n = self.get(kind);
            if n > 0 {
                parts.push(format!("{} {}", n, kind.label().to_lowercase()));
            }
        }
        if parts.is_empty() {
            "All clear".to_string()
        } else {
            parts.join(" · ")
        }
    }
}

/// Live state component on a [`UiStatusStrip`] root entity. Mutate `counts` or `active_mask`
/// at any time and the strip updates reactively.
#[derive(Component, Clone, Debug)]
pub struct UiStatusStripState {
    pub counts: StatusCounts,
    /// Bitmask of active [`StatusCellKind::bit`] filters (`0` = show all).
    pub active_mask: u8,
    pub collapsed: bool,
}

impl UiStatusStripState {
    pub fn is_selected(&self, kind: StatusCellKind) -> bool {
        (self.active_mask & kind.bit()) != 0
    }

    pub fn toggle(&mut self, kind: StatusCellKind) {
        self.active_mask ^= kind.bit();
    }
}

/// Event emitted on a [`UiStatusStrip`] root entity whenever the user toggles a cell filter.
#[derive(EntityEvent, Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusFilterChanged {
    pub entity: Entity,
    pub active_mask: u8,
    pub toggled: StatusCellKind,
}

#[derive(Component, Clone, Copy, Debug)]
struct StatusStripRow(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct StatusStripSummary(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct StatusStripSummaryText(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct StatusStripCollapseBtn(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct StatusStripCell {
    strip: Entity,
    kind: StatusCellKind,
}

#[derive(Component, Clone, Copy, Debug)]
struct StatusCellDot {
    strip: Entity,
    kind: StatusCellKind,
}

#[derive(Component, Clone, Copy, Debug)]
struct StatusCellCount {
    strip: Entity,
    kind: StatusCellKind,
}

#[derive(Component, Clone, Copy, Debug)]
struct StatusCellLabel {
    strip: Entity,
    kind: StatusCellKind,
}

#[derive(Component, Clone, Copy, Debug)]
struct StatusCellFluentPill {
    strip: Entity,
    kind: StatusCellKind,
}

/// Compact 5-cell status filter bar builder.
#[derive(Clone, Debug)]
pub struct UiStatusStrip {
    pub counts: StatusCounts,
    pub active_mask: u8,
    pub collapsed: bool,
    pub collapsible: bool,
}

impl UiStatusStrip {
    pub fn new(counts: StatusCounts) -> Self {
        Self {
            counts,
            active_mask: 0,
            collapsed: false,
            collapsible: true,
        }
    }

    pub fn active_mask(mut self, mask: u8) -> Self {
        self.active_mask = mask;
        self
    }

    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let counts = self.counts;
        let active_mask = self.active_mask;
        let collapsed = self.collapsed;
        let collapsible = self.collapsible;

        let mut root = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0_f32),
                ..default()
            },
            UiStatusStripState {
                counts,
                active_mask,
                collapsed,
            },
            ax_node(accesskit::Role::Group, "Status filters"),
        ));
        let strip_id = root.id();

        root.with_children(|col| {
            if collapsible {
                col.spawn(Node {
                    width: Val::Percent(100.0_f32),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn((
                        Text::new("STATUS"),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::micro(),
                    ));
                    hdr.spawn((
                        Node {
                            width: Val::Px(24.0_f32),
                            height: Val::Px(24.0_f32),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border_radius: BorderRadius::all(Val::Px(4.0_f32)),
                            ..default()
                        },
                        CoreButton,
                        Hovered::default(),
                        TabIndex(0),
                        FocusRing::inset(),
                        ax_button("Collapse status strip"),
                        BackgroundColor(Color::NONE),
                        StatusStripCollapseBtn(strip_id),
                        children![icon_node(Icon::CaretDown, 12.0_f32, TokenColor::TextDim)],
                    ));
                });
            }

            // Expanded 5-cell bar
            col.spawn((
                Node {
                    width: Val::Percent(100.0_f32),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Stretch,
                    column_gap: Val::Px(4.0_f32),
                    padding: UiRect::all(Val::Px(2.0_f32)),
                    border: UiRect::all(Val::Px(1.0_f32)),
                    display: if collapsed {
                        Display::None
                    } else {
                        Display::Flex
                    },
                    ..default()
                },
                BackgroundColor(Color::NONE),
                BorderColor::all(Color::NONE),
                BackgroundGradient::default(),
                BorderGradient::default(),
                StatusStripRow(strip_id),
            ))
            .with_children(|row| {
                for kind in StatusCellKind::ALL {
                    row.spawn((
                        Node {
                            flex_grow: 1.0_f32,
                            flex_basis: Val::Px(0.0_f32),
                            min_height: Val::Px(40.0_f32),
                            padding: UiRect::axes(Val::Px(4.0_f32), Val::Px(5.0_f32)),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            row_gap: Val::Px(2.0_f32),
                            border: UiRect::all(Val::Px(1.0_f32)),
                            border_radius: BorderRadius::all(Val::Px(6.0_f32)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        CoreButton,
                        Hovered::default(),
                        TabIndex(0),
                        FocusRing::inset(),
                        ax_button(format!("Filter {}", kind.label())),
                        BackgroundColor(Color::NONE),
                        BorderColor::all(Color::NONE),
                        StatusStripCell {
                            strip: strip_id,
                            kind,
                        },
                    ))
                    .with_children(|cell| {
                        cell.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(4.0_f32),
                            ..default()
                        })
                        .with_children(|top| {
                            top.spawn((
                                Node {
                                    width: Val::Px(6.0_f32),
                                    height: Val::Px(6.0_f32),
                                    border_radius: BorderRadius::all(Val::Px(999.0_f32)),
                                    ..default()
                                },
                                BackgroundColor(Color::WHITE),
                                StatusCellDot {
                                    strip: strip_id,
                                    kind,
                                },
                            ));
                            top.spawn((
                                Text::new(StatusCounts::format_count(counts.get(kind))),
                                TextFont::default(),
                                TextColor::WHITE,
                                TextRole {
                                    size: TextSizeRole::Caption,
                                    color: TokenColor::Text,
                                    font: FontRole::Semibold,
                                },
                                StatusCellCount {
                                    strip: strip_id,
                                    kind,
                                },
                            ));
                        });
                        cell.spawn((
                            Text::new(kind.short()),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole {
                                size: TextSizeRole::Micro,
                                color: TokenColor::TextDim,
                                font: FontRole::Ui,
                            },
                            StatusCellLabel {
                                strip: strip_id,
                                kind,
                            },
                        ));
                        // Windows 11 16x3 bottom accent indicator pill (hidden on other OSes or when inactive)
                        cell.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                bottom: Val::Px(1.0_f32),
                                width: Val::Px(16.0_f32),
                                height: Val::Px(3.0_f32),
                                border_radius: BorderRadius::all(Val::Px(2.0_f32)),
                                display: Display::None,
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            StatusCellFluentPill {
                                strip: strip_id,
                                kind,
                            },
                        ));
                    });
                }
            });

            // Collapsed single-line summary
            col.spawn((
                Node {
                    width: Val::Percent(100.0_f32),
                    padding: UiRect::axes(Val::Px(8.0_f32), Val::Px(5.0_f32)),
                    border_radius: BorderRadius::all(Val::Px(6.0_f32)),
                    display: if collapsed {
                        Display::Flex
                    } else {
                        Display::None
                    },
                    ..default()
                },
                BackgroundColor(Color::NONE),
                StatusStripSummary(strip_id),
            ))
            .with_children(|sum| {
                sum.spawn((
                    Text::new(counts.summary_line()),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::caption(),
                    StatusStripSummaryText(strip_id),
                ));
            });
        });

        strip_id
    }
}

/// Plugin maintaining [`UiStatusStrip`] visuals, toggling, and collapse state.
pub struct StatusStripPlugin;

impl Plugin for StatusStripPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_status_strip_activate).add_systems(
            PostUpdate,
            (
                sync_status_strip_containers,
                sync_status_strip_cells,
                sync_status_strip_dots_and_pills,
                sync_status_strip_texts.after(crate::theme::ThemeSyncSet),
            )
                .in_set(crate::UiStyleSet),
        );
    }
}

fn on_status_strip_activate(
    activate: On<Activate>,
    cells: Query<&StatusStripCell>,
    collapse_btns: Query<&StatusStripCollapseBtn>,
    mut strips: Query<&mut UiStatusStripState>,
    mut commands: Commands,
) {
    if let Ok(cell) = cells.get(activate.entity)
        && let Ok(mut state) = strips.get_mut(cell.strip)
    {
        state.toggle(cell.kind);
        let mask = state.active_mask;
        commands.trigger(StatusFilterChanged {
            entity: cell.strip,
            active_mask: mask,
            toggled: cell.kind,
        });
        return;
    }

    if let Ok(btn) = collapse_btns.get(activate.entity)
        && let Ok(mut state) = strips.get_mut(btn.0)
    {
        state.collapsed = !state.collapsed;
    }
}

#[allow(clippy::type_complexity)]
fn sync_status_strip_containers(
    theme: Res<UiTheme>,
    strips: Query<Ref<UiStatusStripState>>,
    mut rows: Query<
        (
            Ref<StatusStripRow>,
            &mut Node,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut BackgroundGradient,
            &mut BorderGradient,
        ),
        Without<StatusStripSummary>,
    >,
    mut summaries: Query<
        (Ref<StatusStripSummary>, &mut Node, &mut BackgroundColor),
        Without<StatusStripRow>,
    >,
    mut collapse_btns: Query<(
        Ref<StatusStripCollapseBtn>,
        &mut bevy::a11y::AccessibilityNode,
    )>,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    for (row, mut node, mut bg, mut border, mut highlight, mut rim) in &mut rows {
        let Ok(state) = strips.get(row.0) else {
            continue;
        };
        if !theme_changed && !state.is_changed() && !row.is_changed() {
            continue;
        }
        let disp = if state.collapsed {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != disp {
            node.display = disp;
        }
        *highlight = glass_highlight(t);
        *rim = glass_rim(t);
        if t.is_macos_family() {
            node.border_radius = BorderRadius::all(Val::Px(12.0_f32));
            node.column_gap = Val::Px(2.0_f32);
            node.padding = UiRect::all(Val::Px(3.0_f32));
            node.border = UiRect::all(Val::Px(1.0_f32));
            bg.0 = glass_fill(t, capsule_fill_rgb(t));
            *border = BorderColor::all(if t.macos_glass {
                Color::NONE
            } else {
                rim_color(t)
            });
        } else {
            node.border_radius = BorderRadius::all(Val::Px(0.0_f32));
            node.column_gap = Val::Px(4.0_f32);
            node.padding = UiRect::all(Val::Px(0.0_f32));
            node.border = UiRect::all(Val::Px(0.0_f32));
            bg.0 = Color::NONE;
            *border = BorderColor::all(Color::NONE);
        }
    }

    for (sum, mut node, mut bg) in &mut summaries {
        let Ok(state) = strips.get(sum.0) else {
            continue;
        };
        if !theme_changed && !state.is_changed() && !sum.is_changed() {
            continue;
        }
        let disp = if state.collapsed {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != disp {
            node.display = disp;
        }
        bg.0 = if t.gnome_flat {
            rgb(fg_wash(t, t.dune, 0.06_f32))
        } else {
            rgb(t.hover)
        };
    }

    for (btn, mut ax) in &mut collapse_btns {
        let Ok(state) = strips.get(btn.0) else {
            continue;
        };
        if state.is_changed() || btn.is_changed() {
            ax.set_expanded(!state.collapsed);
        }
    }
}

#[allow(clippy::type_complexity)]
fn sync_status_strip_cells(
    theme: Res<UiTheme>,
    strips: Query<Ref<UiStatusStripState>>,
    mut cells: Query<(
        Ref<StatusStripCell>,
        Ref<Hovered>,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut bevy::a11y::AccessibilityNode,
    )>,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    for (cell, hovered, mut node, mut bg, mut border, mut ax) in &mut cells {
        let Ok(state) = strips.get(cell.strip) else {
            continue;
        };
        if !theme_changed && !state.is_changed() && !cell.is_changed() && !hovered.is_changed() {
            continue;
        }
        let active = state.is_selected(cell.kind);
        if state.is_changed() || cell.is_changed() {
            ax.set_toggled(if active {
                accesskit::Toggled::True
            } else {
                accesskit::Toggled::False
            });
        }
        let accent = cell.kind.accent_rgb(t);
        let r = if t.is_macos_family() {
            9.0_f32
        } else if t.gnome_flat {
            8.0_f32
        } else if t.windows_fluent {
            4.0_f32
        } else {
            5.0_f32
        };
        let rad = BorderRadius::all(Val::Px(r));
        if node.border_radius != rad {
            node.border_radius = rad;
        }

        if t.is_macos_family() {
            if node.border != UiRect::all(Val::Px(0.0_f32)) {
                node.border = UiRect::all(Val::Px(0.0_f32));
            }
            *border = BorderColor::all(Color::NONE);
            bg.0 = if active {
                let alpha = if t.scheme == Scheme::Light {
                    0.22_f32
                } else {
                    0.28_f32
                };
                rgb(lerp_rgb(capsule_fill_rgb(t), accent, alpha))
            } else if hovered.get() {
                rgb(t.hover)
            } else {
                Color::NONE
            };
        } else if t.gnome_flat {
            if node.border != UiRect::all(Val::Px(0.0_f32)) {
                node.border = UiRect::all(Val::Px(0.0_f32));
            }
            *border = BorderColor::all(Color::NONE);
            bg.0 = if active {
                rgb(lerp_rgb(t.dune, accent, 0.22_f32))
            } else if hovered.get() {
                rgb(fg_wash(t, t.dune, 0.12_f32))
            } else {
                rgb(fg_wash(t, t.dune, 0.06_f32))
            };
        } else if t.windows_fluent {
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            bg.0 = if active {
                rgb(lerp_rgb(t.input, accent, 0.14_f32))
            } else if hovered.get() {
                rgb(t.hover)
            } else {
                rgb(t.input)
            };
            *border = BorderColor::all(if active {
                rgb(lerp_rgb(windows_control_edge(t), accent, 0.45_f32))
            } else {
                rgb(windows_control_edge(t))
            });
        } else {
            // KDE Breeze
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            bg.0 = if active {
                rgb(lerp_rgb(t.card, accent, 0.20_f32))
            } else if hovered.get() {
                rgb(lerp_rgb(t.card, t.accent, 0.12_f32))
            } else {
                rgb(t.card)
            };
            *border = BorderColor::all(if active {
                rgb(accent)
            } else if hovered.get() {
                rgb(t.accent)
            } else {
                rgb(t.line)
            });
        }
    }
}

#[allow(clippy::type_complexity)]
fn sync_status_strip_dots_and_pills(
    theme: Res<UiTheme>,
    strips: Query<Ref<UiStatusStripState>>,
    mut dots: Query<(Ref<StatusCellDot>, &mut BackgroundColor), Without<StatusCellFluentPill>>,
    mut pills: Query<
        (Ref<StatusCellFluentPill>, &mut Node, &mut BackgroundColor),
        Without<StatusCellDot>,
    >,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    for (dot, mut bg) in &mut dots {
        let Ok(state) = strips.get(dot.strip) else {
            continue;
        };
        if !theme_changed && !state.is_changed() && !dot.is_changed() {
            continue;
        }
        let count = state.counts.get(dot.kind);
        let accent = dot.kind.accent_rgb(t);
        bg.0 = if count == 0 && !state.is_selected(dot.kind) {
            rgb(ink(t, InkRole::Disabled, t.dune))
        } else {
            rgb(accent)
        };
    }

    for (pill, mut node, mut bg) in &mut pills {
        let Ok(state) = strips.get(pill.strip) else {
            continue;
        };
        if !theme_changed && !state.is_changed() && !pill.is_changed() {
            continue;
        }
        let show = t.windows_fluent && state.is_selected(pill.kind);
        let disp = if show { Display::Flex } else { Display::None };
        if node.display != disp {
            node.display = disp;
        }
        bg.0 = rgb(pill.kind.accent_rgb(t));
    }
}

type CountTextQuery<'a> = (Ref<'a, StatusCellCount>, &'a mut Text, &'a mut TextColor);
type CountTextFilter = (Without<StatusCellLabel>, Without<StatusStripSummaryText>);
type LabelTextQuery<'a> = (Ref<'a, StatusCellLabel>, &'a mut TextColor);
type LabelTextFilter = (Without<StatusCellCount>, Without<StatusStripSummaryText>);
type SummaryTextQuery<'a> = (Ref<'a, StatusStripSummaryText>, &'a mut Text);
type SummaryTextFilter = (Without<StatusCellCount>, Without<StatusCellLabel>);

fn sync_status_strip_texts(
    theme: Res<UiTheme>,
    strips: Query<Ref<UiStatusStripState>>,
    mut counts: Query<CountTextQuery<'_>, CountTextFilter>,
    mut labels: Query<LabelTextQuery<'_>, LabelTextFilter>,
    mut summaries: Query<SummaryTextQuery<'_>, SummaryTextFilter>,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    for (c, mut text, mut color) in &mut counts {
        let Ok(state) = strips.get(c.strip) else {
            continue;
        };
        if !theme_changed && !state.is_changed() && !c.is_changed() {
            continue;
        }
        let n = state.counts.get(c.kind);
        let formatted = StatusCounts::format_count(n);
        if text.0 != formatted {
            text.0 = formatted;
        }
        color.0 = if n == 0 && !state.is_selected(c.kind) {
            rgb(ink(t, InkRole::Disabled, t.dune))
        } else {
            rgb(t.text)
        };
    }

    for (l, mut color) in &mut labels {
        let Ok(state) = strips.get(l.strip) else {
            continue;
        };
        if !theme_changed && !state.is_changed() && !l.is_changed() {
            continue;
        }
        let n = state.counts.get(l.kind);
        color.0 = if state.is_selected(l.kind) {
            rgb(t.text)
        } else if n == 0 {
            rgb(ink(t, InkRole::Disabled, t.dune))
        } else {
            rgb(ink(t, InkRole::Secondary, t.dune))
        };
    }

    for (s, mut text) in &mut summaries {
        let Ok(state) = strips.get(s.0) else {
            continue;
        };
        if !state.is_changed() && !s.is_changed() {
            continue;
        }
        let line = state.counts.summary_line();
        if text.0 != line {
            text.0 = line;
        }
    }
}
