//! Native Bevy 0.18 window Toolbar with responsive overflow planning, capsule/flat OS styles,
//! clickable status pill, picker capsule, bare-area drag move, and double-click maximise.

use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::events::{Click, DragStart, Pointer};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{BorderRadius, UiGlobalTransform, UiSystems};
use bevy::ui_widgets::{Activate, Button as CoreButton};
use bevy_ui_core::tokens::{Rgb, Tokens};

use crate::a11y::{ax_button, ax_node};
use crate::button::{Badge, ControlSize, Kind, UiButton};
use crate::focus::FocusRing;
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::theme::{
    SurfaceKind, TextRole, TokenColor, UiTheme, capsule_fill_rgb, glass_fill, lerp_rgb, rgb,
    rim_color, surface_node,
};

pub const FLAT_RADIUS: f32 = 6.0_f32;
pub const HEIGHT: f32 = 52.0_f32;
pub const LIGHTS_W: f32 = 78.0_f32;
pub const EDGE_PAD: f32 = 12.0_f32;
pub const CLUSTER_GAP: f32 = 12.0_f32;
pub const OVERFLOW_W: f32 = 34.0_f32;

/// How the toolbar is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Style {
    #[default]
    Capsules,
    Flat,
}

impl Style {
    pub fn for_look(t: &Tokens) -> Style {
        if t.is_macos_family() {
            Style::Capsules
        } else {
            Style::Flat
        }
    }
}

/// When trailing action buttons show labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Labels {
    Always,
    #[default]
    Auto,
    Never,
}

/// One control item in a [`UiToolbar`].
#[derive(Clone, Debug)]
pub struct ToolbarItem {
    pub icon: Option<Icon>,
    pub label: String,
    pub name: String,
    pub enabled: bool,
    pub checked: bool,
    pub badge: Option<usize>,
}

impl ToolbarItem {
    pub fn icon(icon: Icon, name: impl Into<String>) -> Self {
        Self {
            icon: Some(icon),
            label: String::new(),
            name: name.into(),
            enabled: true,
            checked: false,
            badge: None,
        }
    }

    pub fn action(icon: Icon, label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            icon: Some(icon),
            name: label.clone(),
            label,
            enabled: true,
            checked: false,
            badge: None,
        }
    }

    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    pub fn checked(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }

    pub fn badge(mut self, count: usize) -> Self {
        self.badge = (count > 0).then_some(count);
        self
    }
}

/// Result of responsive trailing-action overflow planning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub labels: bool,
    pub visible: usize,
    pub overflow: bool,
}

fn run_width(widths: &[f32], n: usize, gap: f32) -> f32 {
    widths[..n].iter().sum::<f32>() + gap * n.saturating_sub(1) as f32
}

/// Decide how `labeled` and `icon_only` action widths fit in `room`.
pub fn plan(
    labeled: &[f32],
    icon_only: &[f32],
    gap: f32,
    overflow_w: f32,
    room: f32,
    labels: Labels,
) -> Plan {
    let n = labeled.len().min(icon_only.len());
    let fit_count = |w: &[f32]| -> usize {
        (0..=n)
            .rev()
            .find(|k| {
                let extra = if *k < n {
                    overflow_w + if *k > 0 { gap } else { 0.0_f32 }
                } else {
                    0.0_f32
                };
                run_width(w, *k, gap) + extra <= room + 1e-3_f32
            })
            .unwrap_or(0)
    };
    let all_fit = |w: &[f32]| run_width(w, n, gap) <= room + 1e-3_f32;
    let make = |labels: bool, w: &[f32]| {
        let visible = fit_count(w);
        Plan {
            labels,
            visible,
            overflow: visible < n,
        }
    };
    match labels {
        Labels::Always => make(true, labeled),
        Labels::Never => make(false, icon_only),
        Labels::Auto => {
            if all_fit(labeled) {
                make(true, labeled)
            } else {
                make(false, icon_only)
            }
        }
    }
}

/// Event emitted on a [`UiToolbar`] entity when any toolbar control (or clickable status pill) is activated.
#[derive(EntityEvent, Clone, Debug)]
pub struct ToolbarPressed {
    pub entity: Entity,
    pub name: String,
}

/// Event emitted on a [`UiToolbar`] entity when the user drags an empty area of the bar.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct ToolbarDragStart {
    pub entity: Entity,
}

/// Event emitted on a [`UiToolbar`] entity when the user double-clicks an empty area of the bar.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct ToolbarDoubleClick {
    pub entity: Entity,
}

#[derive(Component, Clone, Debug)]
struct ToolbarActionBinding {
    toolbar: Entity,
    name: String,
}

#[derive(Component, Clone, Copy, Debug)]
struct ToolbarBarRoot {
    last_click_secs: f64,
}

/// Native Bevy ECS toolbar builder.
pub struct UiToolbar {
    pub leading: Vec<ToolbarItem>,
    pub title: Option<(String, Option<Icon>)>,
    pub status: Option<String>,
    pub summary: Option<String>,
    pub picker: Option<(String, Rgb)>,
    pub trailing: Vec<ToolbarItem>,
    pub reserve: (f32, f32),
}

impl Default for UiToolbar {
    fn default() -> Self {
        Self::new()
    }
}

impl UiToolbar {
    pub fn new() -> Self {
        Self {
            leading: Vec::new(),
            title: None,
            status: None,
            summary: None,
            picker: None,
            trailing: Vec::new(),
            reserve: (0.0_f32, 0.0_f32),
        }
    }

    pub fn leading(mut self, items: Vec<ToolbarItem>) -> Self {
        self.leading = items;
        self
    }

    pub fn title(mut self, text: impl Into<String>, action: Option<Icon>) -> Self {
        self.title = Some((text.into(), action));
        self
    }

    /// Clickable trailing status pill (emits [`ToolbarPressed`] with `name = "Status"` when clicked).
    pub fn status(mut self, text: impl Into<String>) -> Self {
        self.status = Some(text.into());
        self
    }

    /// Read-only text in the trailing cluster, without a pill or button hit target.
    pub fn summary(mut self, text: impl Into<String>) -> Self {
        self.summary = Some(text.into());
        self
    }

    pub fn picker(mut self, label: impl Into<String>, tint: Rgb) -> Self {
        self.picker = Some((label.into(), tint));
        self
    }

    pub fn trailing(mut self, items: Vec<ToolbarItem>) -> Self {
        self.trailing = items;
        self
    }

    pub fn reserve(mut self, left: f32, right: f32) -> Self {
        self.reserve = (left, right);
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                height: Val::Px(HEIGHT),
                min_height: Val::Px(HEIGHT),
                padding: UiRect {
                    left: Val::Px(EDGE_PAD + self.reserve.0),
                    right: Val::Px(EDGE_PAD + self.reserve.1),
                    top: Val::Px(0.0_f32),
                    bottom: Val::Px(0.0_f32),
                },
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: Val::Px(CLUSTER_GAP),
                ..default()
            },
            BackgroundColor::default(),
            crate::theme::BgRole(TokenColor::Ground),
            ToolbarBarRoot {
                last_click_secs: -10.0_f64,
            },
            ax_node(accesskit::Role::Toolbar, "Toolbar"),
        ));
        let toolbar = cmd.id();
        let leading = self.leading;
        let title = self.title;
        let status = self.status;
        let picker = self.picker;
        let summary = self.summary;
        let trailing = self.trailing;

        cmd.with_children(|bar| {
            // Left cluster
            bar.spawn((
                ToolbarSide,
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0_f32),
                    flex_shrink: 0.0,
                    ..default()
                },
            ))
            .with_children(|left| {
                for it in leading {
                    let mut b = if it.label.is_empty() {
                        UiButton::icon_only(
                            Kind::Secondary,
                            it.icon.unwrap_or(Icon::Dots),
                            &it.name,
                        )
                        .size(ControlSize::Medium)
                    } else {
                        let mut btn = UiButton::secondary(&it.label)
                            .name(&it.name)
                            .size(ControlSize::Medium);
                        if let Some(ic) = it.icon {
                            btn = btn.icon(ic);
                        }
                        btn
                    };
                    b = b.disabled(!it.enabled).checked(it.checked);
                    if let Some(n) = it.badge {
                        b = b.badge(Badge::Count(n));
                    }
                    let btn_e = b.spawn_in(left);
                    left.commands().entity(btn_e).insert(ToolbarActionBinding {
                        toolbar,
                        name: it.name,
                    });
                }
            });

            if title.is_some() {
                let inset = Val::Px(EDGE_PAD + self.reserve.0.max(self.reserve.1));
                bar.spawn((
                    ToolbarTitle,
                    Pickable::IGNORE,
                    Node {
                        position_type: PositionType::Absolute,
                        left: inset,
                        right: inset,
                        top: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        overflow: Overflow::clip(),
                        ..default()
                    },
                ))
                .with_children(|center| {
                    if let Some((text, action_icon)) = title {
                        if let Some(ic) = action_icon {
                            center
                                .spawn((
                                    surface_node(
                                        SurfaceKind::Capsule,
                                        Node {
                                            height: Val::Px(30.0_f32),
                                            padding: UiRect::axes(
                                                Val::Px(14.0_f32),
                                                Val::Px(0.0_f32),
                                            ),
                                            flex_direction: FlexDirection::Row,
                                            align_items: AlignItems::Center,
                                            column_gap: Val::Px(8.0_f32),
                                            border: UiRect::all(Val::Px(1.0_f32)),
                                            ..default()
                                        },
                                    ),
                                    CoreButton,
                                    Hovered::default(),
                                    TabIndex(0),
                                    FocusRing::new(),
                                    ax_button(&text),
                                    ToolbarActionBinding {
                                        toolbar,
                                        name: text.clone(),
                                    },
                                ))
                                .with_children(|t| {
                                    t.spawn((
                                        Text::new(text),
                                        TextLayout::new_with_no_wrap(),
                                        Pickable::IGNORE,
                                        TextFont::default(),
                                        TextColor::WHITE,
                                        TextRole::semibold(),
                                    ));
                                    t.spawn(icon_node(ic, EM_SMALL, TokenColor::TextDim));
                                });
                        } else {
                            center.spawn((
                                Node {
                                    padding: UiRect::axes(Val::Px(4.0_f32), Val::Px(0.0_f32)),
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                Pickable::IGNORE,
                                ax_node(accesskit::Role::Heading, &text),
                                children![(
                                    Text::new(text),
                                    TextLayout::new_with_no_wrap(),
                                    Pickable::IGNORE,
                                    TextFont::default(),
                                    TextColor::WHITE,
                                    TextRole::semibold(),
                                )],
                            ));
                        }
                    }
                });
            }

            // Right cluster
            bar.spawn((
                ToolbarSide,
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(10.0_f32),
                    flex_shrink: 0.0,
                    ..default()
                },
            ))
            .with_children(|right| {
                if let Some(text) = summary {
                    right.spawn((
                        Text::new(text),
                        TextLayout::new_with_no_wrap(),
                        TextRole::caption(),
                        Pickable::IGNORE,
                    ));
                }
                if let Some(text) = status {
                    right.spawn((
                        surface_node(
                            SurfaceKind::Capsule,
                            Node {
                                height: Val::Px(28.0_f32),
                                padding: UiRect::axes(Val::Px(14.0_f32), Val::Px(0.0_f32)),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(1.0_f32)),
                                ..default()
                            },
                        ),
                        CoreButton,
                        Hovered::default(),
                        TabIndex(0),
                        FocusRing::new(),
                        ax_button("Status"),
                        ToolbarActionBinding {
                            toolbar,
                            name: "Status".to_string(),
                        },
                        children![(
                            Text::new(text),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole::caption(),
                        )],
                    ));
                }

                if let Some((label, tint)) = picker {
                    right
                        .spawn((
                            surface_node(
                                SurfaceKind::Capsule,
                                Node {
                                    height: Val::Px(32.0_f32),
                                    padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(0.0_f32)),
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(8.0_f32),
                                    border: UiRect::all(Val::Px(1.0_f32)),
                                    ..default()
                                },
                            ),
                            CoreButton,
                            Hovered::default(),
                            TabIndex(0),
                            FocusRing::new(),
                            ax_button(&label),
                            ToolbarActionBinding {
                                toolbar,
                                name: label.clone(),
                            },
                        ))
                        .with_children(|pk| {
                            pk.spawn((
                                Node {
                                    width: Val::Px(20.0_f32),
                                    height: Val::Px(20.0_f32),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border_radius: BorderRadius::all(Val::Px(5.0_f32)),
                                    ..default()
                                },
                                BackgroundColor(rgb(tint)),
                                children![icon_node(
                                    Icon::Terminal,
                                    13.0_f32,
                                    TokenColor::Custom([255, 255, 255])
                                )],
                            ));
                            pk.spawn((
                                Text::new(label),
                                TextFont::default(),
                                TextColor::WHITE,
                                TextRole::semibold(),
                            ));
                            pk.spawn(icon_node(Icon::CaretDown, EM_SMALL, TokenColor::TextDim));
                        });
                }

                if !trailing.is_empty() {
                    right
                        .spawn(surface_node(
                            SurfaceKind::Capsule,
                            Node {
                                height: Val::Px(32.0_f32),
                                padding: UiRect::axes(Val::Px(4.0_f32), Val::Px(0.0_f32)),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(2.0_f32),
                                border: UiRect::all(Val::Px(1.0_f32)),
                                ..default()
                            },
                        ))
                        .with_children(|cap| {
                            for it in trailing {
                                let mut b = UiButton::ghost(&it.label)
                                    .name(&it.name)
                                    .size(ControlSize::Medium)
                                    .disabled(!it.enabled)
                                    .checked(it.checked);
                                if let Some(ic) = it.icon {
                                    b = b.icon(ic);
                                }
                                let btn_e = b.spawn_in(cap);
                                cap.commands().entity(btn_e).insert(ToolbarActionBinding {
                                    toolbar,
                                    name: it.name,
                                });
                            }
                        });
                }
            });
            bar.spawn((
                ToolbarSeparator,
                BackgroundColor::default(),
                Pickable::IGNORE,
                Visibility::Hidden,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    height: Val::Px(1.0),
                    ..default()
                },
                crate::theme::BgRole(TokenColor::Line),
            ));
        });

        toolbar
    }
}

/// Bind the toolbar separator to a scroll viewport (not its content entity).
#[derive(Component)]
pub struct ToolbarScrollSource(pub Entity);

#[derive(Component)]
struct ToolbarSeparator;

#[derive(Component)]
struct ToolbarSide;

#[derive(Component)]
struct ToolbarTitle;

fn title_inset(left_edge: f32, right_edge: f32, width: f32) -> f32 {
    (left_edge.max(width - right_edge) + CLUSTER_GAP).min(width * 0.5)
}

// Balance the space taken up by the two clusters without shifting the title.
// Clip the title rather than shifting it into an occupied cluster at narrow widths.
fn layout_title(
    mut commands: Commands,
    bars: Query<(&ComputedNode, &UiGlobalTransform, &Children), With<ToolbarBarRoot>>,
    sides: Query<(&ComputedNode, &UiGlobalTransform), With<ToolbarSide>>,
    mut titles: Query<&mut Node, With<ToolbarTitle>>,
    title_actions: Query<(Entity, &ChildOf, Has<TabIndex>), With<ToolbarActionBinding>>,
) {
    for (bounds, root, children) in &bars {
        let w = bounds.size().x;
        if w <= 0.0 {
            continue;
        }
        let mut side_bounds = children.iter().filter_map(|child| sides.get(child).ok());
        let (Some((left, left_transform)), Some((right, right_transform))) =
            (side_bounds.next(), side_bounds.next())
        else {
            continue;
        };
        let x0 = root.translation.x - w * 0.5;
        let left_edge = left_transform.translation.x - x0 + left.size().x * 0.5;
        let right_edge = right_transform.translation.x - x0 - right.size().x * 0.5;
        let inset = Val::Px(title_inset(
            left_edge * bounds.inverse_scale_factor(),
            right_edge * bounds.inverse_scale_factor(),
            w * bounds.inverse_scale_factor(),
        ));
        for child in children.iter() {
            if let Ok(mut title) = titles.get_mut(child)
                && title.left != inset
            {
                title.left = inset;
                title.right = inset;
            }
        }
        // A title clipped to no width is not reachable: drop the Tab stop from its actions, and
        // restore it once there is room again, so keyboard focus never lands on invisible controls.
        let room = (w * bounds.inverse_scale_factor())
            - 2.0
                * title_inset(
                    left_edge * bounds.inverse_scale_factor(),
                    right_edge * bounds.inverse_scale_factor(),
                    w * bounds.inverse_scale_factor(),
                );
        let title_visible = room > 0.0;
        for child in children.iter() {
            if titles.get(child).is_err() {
                continue;
            }
            for (action, parent, has_stop) in &title_actions {
                if parent.parent() != child {
                    continue;
                }
                match (title_visible, has_stop) {
                    (true, false) => {
                        commands.entity(action).insert(TabIndex(0));
                    }
                    (false, true) => {
                        commands.entity(action).remove::<TabIndex>();
                    }
                    _ => {}
                }
            }
        }
    }
}

fn sync_separators(
    bars: Query<(&ToolbarScrollSource, &Children)>,
    positions: Query<&ScrollPosition>,
    mut separators: Query<&mut Visibility, With<ToolbarSeparator>>,
) {
    for (source, children) in &bars {
        let visible = positions.get(source.0).is_ok_and(|pos| pos.y > 0.0);
        for child in children.iter() {
            if let Ok(mut v) = separators.get_mut(child) {
                v.set_if_neq(if visible {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        }
    }
}

/// Plugin routing toolbar button activations, bare-bar drags, and double-clicks.
pub struct ToolbarPlugin;

impl Plugin for ToolbarPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_toolbar_item_activate)
            .add_observer(on_toolbar_drag_start)
            .add_observer(on_toolbar_click)
            .add_systems(
                PostUpdate,
                (
                    sync_toolbar_pills.after(crate::theme::ThemeSyncSet),
                    sync_separators,
                    layout_title.after(UiSystems::Layout),
                ),
            );
    }
}

fn on_toolbar_item_activate(
    activate: On<Activate>,
    bindings: Query<&ToolbarActionBinding>,
    mut commands: Commands,
) {
    if let Ok(b) = bindings.get(activate.entity) {
        commands.trigger(ToolbarPressed {
            entity: b.toolbar,
            name: b.name.clone(),
        });
    }
}

fn on_toolbar_drag_start(
    drag: On<Pointer<DragStart>>,
    bars: Query<(), With<ToolbarBarRoot>>,
    mut commands: Commands,
) {
    if drag.original_event_target() == drag.entity && bars.contains(drag.entity) {
        commands.trigger(ToolbarDragStart {
            entity: drag.entity,
        });
    }
}

fn on_toolbar_click(
    click: On<Pointer<Click>>,
    time: Option<Res<Time<Real>>>,
    mut bars: Query<&mut ToolbarBarRoot>,
    mut commands: Commands,
) {
    if click.original_event_target() != click.entity {
        return;
    }
    if let Ok(mut bar) = bars.get_mut(click.entity) {
        let now = time.map_or(0.0_f64, |t| t.elapsed_secs_f64());
        if now - bar.last_click_secs <= 0.65_f64 {
            bar.last_click_secs = -10.0_f64;
            commands.trigger(ToolbarDoubleClick {
                entity: click.entity,
            });
        } else {
            bar.last_click_secs = now;
        }
    }
}

fn sync_toolbar_pills(
    theme: Res<UiTheme>,
    mut q: Query<
        (
            &Hovered,
            Option<&crate::theme::SurfaceStyle>,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        With<ToolbarActionBinding>,
    >,
) {
    let t = theme.tokens();
    for (hovered, style, mut bg, mut border) in &mut q {
        if t.is_macos_family() {
            if matches!(style.map(|s| s.0), Some(SurfaceKind::Capsule)) {
                let fill = capsule_fill_rgb(t);
                bg.0 = glass_fill(
                    t,
                    if hovered.get() {
                        lerp_rgb(fill, t.text, 0.025)
                    } else {
                        fill
                    },
                );
            }
        } else if hovered.get() && bg.0 != Color::NONE {
            bg.0 = rgb(lerp_rgb(capsule_fill_rgb(t), t.text, 0.07_f32));
            *border = BorderColor::all(rim_color(t));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_keeps_the_window_midpoint_with_unequal_clusters() {
        let width = 600.0;
        let inset = title_inset(110.0, 430.0, width);
        assert_eq!(inset, 182.0);
        assert_eq!((inset + width - inset) / 2.0, width / 2.0);
        assert_eq!(title_inset(110.0, 140.0, 250.0), 122.0);
        assert_eq!(title_inset(180.0, 160.0, 250.0), 125.0);
    }

    #[test]
    fn separator_only_shows_once_content_scrolls() {
        let mut app = App::new();
        app.add_systems(Update, sync_separators);
        let viewport = app.world_mut().spawn(ScrollPosition::default()).id();
        let bar = app.world_mut().spawn(ToolbarScrollSource(viewport)).id();
        let line = app
            .world_mut()
            .spawn((ToolbarSeparator, Visibility::Hidden, ChildOf(bar)))
            .id();
        for (y, expected) in [
            (0.0, Visibility::Hidden),
            (10.0, Visibility::Inherited),
            (0.0, Visibility::Hidden),
        ] {
            app.world_mut()
                .get_mut::<ScrollPosition>(viewport)
                .unwrap()
                .y = y;
            app.update();
            assert_eq!(*app.world().get::<Visibility>(line).unwrap(), expected);
        }
    }
}
