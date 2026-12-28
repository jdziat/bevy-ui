//! Native Bevy 0.18 dropdown Select control with OS-native chrome (GNOME borderless wash,
//! macOS recessed pop-up button, Windows 11 ComboBox hairline, KDE Breeze frame) and root-level
//! portal popup (escaping ancestor `Overflow::clip()` containers like `UiSettingsGroup`).

use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::events::{Click, Pointer};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{
    BorderRadius, BoxShadow, ComputedUiRenderTargetInfo, ComputedUiTargetCamera, GlobalZIndex,
    InteractionDisabled, ShadowStyle, UiGlobalTransform, UiTargetCamera,
};
use bevy::ui_widgets::{Activate, Button as CoreButton, ValueChange};
use bevy::window::PrimaryWindow;
use bevy_ui_core::tokens::Scheme;

use crate::a11y::{ax_node, ax_option};
use crate::controls::{self, Size, fg_wash, windows_control_edge};
use crate::focus::{FocusRing, FocusTrap, FocusTrapEscape};
use crate::icons::{EM_SMALL, Icon, icon_node};
use crate::popover::{MAC_MENU_INSET, MAC_MENU_ROW_HEIGHT, style_mac_menu_panel};
use crate::scroll::UiScrollContainer;
use crate::theme::{
    FontRole, SurfaceKind, TextRole, TextSizeRole, TokenColor, UiTheme, UiWindowActive, lerp_rgb,
    rgb, surface_node,
};
use bevy::input_focus::{InputFocus, InputFocusVisible};

/// State component on a [`UiSelect`] trigger entity.
#[derive(Component, Clone, Debug)]
pub struct UiSelectState {
    pub label: String,
    pub options: Vec<String>,
    pub selected: usize,
    pub open: bool,
}

#[derive(Component, Clone, Copy, Debug)]
struct SelectLabel(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct SelectChevronBadge;

#[derive(Component, Clone, Copy, Debug)]
struct SelectChevronIcon;

#[derive(Component, Clone, Copy, Debug)]
struct SelectOptionInk {
    row: Entity,
    is_check: bool,
}

#[derive(Component, Clone, Copy, Debug)]
struct SelectPopup(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct SelectBackdrop {
    popup: Entity,
    select: Entity,
}

#[derive(Component, Clone, Copy, Debug)]
struct SelectPopupPanel {
    select: Entity,
    anchor_left: f32,
    anchor_top: f32,
    anchor_bottom: f32,
    min_width: f32,
    mac_anchor: Option<Rect>,
    opening_row_center: f32,
}

#[derive(Component, Clone, Copy, Debug)]
struct SelectOptionRow {
    select: Entity,
    index: usize,
}

/// Dropdown selector emitting [`ValueChange<usize>`] on the select entity.
pub struct UiSelect {
    pub label: String,
    pub options: Vec<String>,
    pub selected: usize,
    pub width: f32,
    pub disabled: bool,
}

impl UiSelect {
    pub fn new(
        label: impl Into<String>,
        options: impl IntoIterator<Item = impl Into<String>>,
        selected: usize,
    ) -> Self {
        Self {
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected,
            width: 220.0_f32,
            disabled: false,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let current = self.options.get(self.selected).cloned().unwrap_or_default();
        let mut ax = accesskit::Node::new(accesskit::Role::ComboBox);
        ax.set_label(format!("{}: {}", self.label, current));
        ax.set_expanded(false);
        ax.add_action(accesskit::Action::Click);
        ax.add_action(accesskit::Action::Focus);

        let mut cmd = parent.spawn((
            Node {
                width: Val::Px(self.width),
                min_height: Val::Px(30.0_f32),
                padding: UiRect::axes(Val::Px(10.0_f32), Val::Px(4.0_f32)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0_f32),
                border: UiRect::all(Val::Px(1.0_f32)),
                border_radius: BorderRadius::all(Val::Px(6.0_f32)),
                position_type: PositionType::Relative,
                ..default()
            },
            CoreButton,
            Hovered::default(),
            TabIndex(0),
            FocusRing::new(),
            AccessibilityNode::from(ax),
            BackgroundColor::default(),
            BorderColor::default(),
            BoxShadow::default(),
            UiSelectState {
                label: self.label,
                options: self.options,
                selected: self.selected,
                open: false,
            },
        ));
        if self.disabled {
            cmd.insert(InteractionDisabled);
        }
        let select_entity = cmd.id();
        cmd.with_children(|p| {
            p.spawn((
                SelectLabel(select_entity),
                Text::new(current),
                TextFont::default(),
                TextColor::WHITE,
                TextRole::body(),
            ));
            p.spawn((
                SelectChevronBadge,
                Node {
                    width: Val::Px(18.0_f32),
                    height: Val::Px(18.0_f32),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(4.5_f32)),
                    ..default()
                },
                BackgroundColor(Color::NONE),
                children![(
                    SelectChevronIcon,
                    icon_node(Icon::CaretUpDown, 12.0_f32, TokenColor::TextDim),
                )],
            ));
        });
        select_entity
    }
}

/// Plugin managing root-level select popups, click-outside & Escape dismissal, and option picking.
pub struct SelectPlugin;

impl Plugin for SelectPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<bevy::window::RequestRedraw>()
            .add_observer(on_select_activate)
            .add_observer(on_select_option_activate)
            .add_observer(on_select_backdrop_click)
            .add_observer(on_select_escape)
            .add_observer(on_select_option_key)
            .add_systems(PostUpdate, focus_opened_select_popup)
            .add_systems(
                PostUpdate,
                reveal_focused_select_option
                    .after(focus_opened_select_popup)
                    .after(bevy::ui::UiSystems::Layout),
            )
            .add_systems(
                PostUpdate,
                (
                    sync_select_visuals
                        .after(focus_opened_select_popup)
                        .before(crate::theme::ThemeSyncSet),
                    clamp_select_popups.after(bevy::ui::UiSystems::Layout),
                    sync_select_popup_accessibility
                        .before(bevy::a11y::AccessibilitySystems::Update),
                )
                    .in_set(crate::UiStyleSet),
            );
    }
}

fn close_all_popups(
    popups: &Query<(Entity, &SelectPopup)>,
    selects: &mut Query<(
        &mut UiSelectState,
        Option<&UiGlobalTransform>,
        Option<&ComputedNode>,
    )>,
    commands: &mut Commands,
) {
    for (pe, p) in popups.iter() {
        commands.entity(pe).despawn();
        if let Ok((mut other, ..)) = selects.get_mut(p.0) {
            other.open = false;
        }
    }
}

fn on_select_escape(
    esc: On<FocusTrapEscape>,
    popups: Query<&SelectPopup>,
    mut selects: Query<&mut UiSelectState>,
    mut commands: Commands,
) {
    if let Ok(p) = popups.get(esc.entity) {
        if let Ok(mut st) = selects.get_mut(p.0) {
            st.open = false;
        }
        commands.entity(esc.entity).despawn();
    }
}

fn on_select_backdrop_click(
    click: On<Pointer<Click>>,
    backdrops: Query<&SelectBackdrop>,
    mut selects: Query<&mut UiSelectState>,
    mut commands: Commands,
) {
    if let Ok(b) = backdrops.get(click.entity) {
        if let Ok(mut st) = selects.get_mut(b.select) {
            st.open = false;
        }
        commands.entity(b.popup).despawn();
    }
}

fn on_select_activate(
    activate: On<Activate>,
    mut selects: Query<(
        &mut UiSelectState,
        Option<&UiGlobalTransform>,
        Option<&ComputedNode>,
    )>,
    popups: Query<(Entity, &SelectPopup)>,
    targets: Query<(&ComputedUiTargetCamera, &ComputedUiRenderTargetInfo)>,
    layers: (Query<&ChildOf>, Query<&GlobalZIndex>),
    windows: Query<&Window, With<PrimaryWindow>>,
    ui_scale: Option<Res<UiScale>>,
    theme: Res<UiTheme>,
    mut commands: Commands,
) {
    let was_open = selects
        .get(activate.entity)
        .map(|(st, ..)| st.open)
        .unwrap_or(false);
    if selects.get(activate.entity).is_err() {
        return;
    }

    // Always close any open select popup (including this one if toggling closed).
    close_all_popups(&popups, &mut selects, &mut commands);

    if was_open {
        return;
    }

    let Ok((mut st, xform, computed)) = selects.get_mut(activate.entity) else {
        return;
    };
    st.open = true;
    let options = st.options.clone();
    let label = st.label.clone();
    let selected = st.selected;
    let select = activate.entity;

    let mac = theme.tokens().is_macos_family();
    let anchor = match (xform, computed) {
        (Some(xf), Some(cn)) if cn.size().x > 0.0 => {
            let inv = cn.inverse_scale_factor();
            Rect::from_center_size(xf.translation * inv, cn.size() * inv)
        }
        _ => Rect::from_corners(Vec2::splat(16.0), Vec2::new(236.0, 48.0)),
    };
    let mac_anchor = mac.then_some(anchor);
    let row_height = mac_select_row_height(theme.look.text_scale);
    let opening_index = if selected < options.len() {
        selected
    } else {
        0
    };
    let opening_row_center = MAC_MENU_INSET + (opening_index as f32 + 0.5) * row_height;
    let menu_height = options.len() as f32 * row_height + 2.0 * MAC_MENU_INSET;
    let mut initial_scroll = 0.0;
    let target = targets.get(select).ok();
    let viewport = select_viewport(target.map(|(_, info)| info), &windows, ui_scale.as_deref());
    let popup_width = if let (true, Some(viewport)) = (mac, viewport) {
        anchor.width().min((viewport.x - 2.0 * POPUP_EDGE).max(1.0))
    } else {
        anchor.width()
    };

    let (anchor_left, anchor_top, anchor_bottom, min_width) =
        if let (Some(xf), Some(cn)) = (xform, computed) {
            let inv = cn.inverse_scale_factor();
            let size = cn.size() * inv;
            let center = xf.translation * inv;
            let left = (center.x - size.x * 0.5_f32).max(8.0_f32);
            let top = (center.y - size.y * 0.5_f32).max(8.0_f32);
            let bottom = center.y + size.y * 0.5_f32 + 4.0_f32;
            (left, top, bottom, size.x.max(160.0_f32))
        } else {
            (16.0_f32, 16.0_f32, 52.0_f32, 220.0_f32)
        };

    let initial_max_height = viewport.map_or(Val::Auto, |size| Val::Px(popup_height_limit(size.y)));
    let (initial_left, initial_top) = if let Some(anchor) = mac_anchor {
        if let Some(viewport) = viewport {
            let height = menu_height.min(popup_height_limit(viewport.y));
            let pos = place_mac_select(
                anchor,
                Vec2::new(popup_width, height),
                viewport,
                opening_row_center,
            );
            initial_scroll = (pos.y + opening_row_center - anchor.center().y)
                .clamp(0.0, (menu_height - height).max(0.0));
            (pos.x, pos.y)
        } else {
            (
                anchor.min.x - MAC_SELECT_LABEL_OUTSET,
                anchor.center().y - opening_row_center,
            )
        }
    } else if let Some(Vec2 { x: vw, y: vh }) = viewport {
        let est_h = (options.len() as f32 * 28.0_f32 + 12.0_f32).min(vh - 16.0_f32);
        let left = anchor_left.clamp(8.0_f32, (vw - min_width - 8.0_f32).max(8.0_f32));
        let top = if anchor_bottom + est_h <= vh - 8.0_f32 {
            anchor_bottom
        } else {
            (anchor_top - est_h - 4.0_f32).max(8.0_f32)
        };
        (left, top)
    } else {
        (anchor_left, anchor_bottom)
    };

    // The root-level portal escapes ancestor clipping, but must still stack above its owner.
    let (parents, z_indices) = &layers;
    let popup_z = std::iter::once(select)
        .chain(parents.iter_ancestors(select))
        .filter_map(|entity| z_indices.get(entity).ok())
        .fold(240, |z, parent| z.max(parent.0.saturating_add(1)));
    let mut overlay = commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(0.0_f32),
            left: Val::Px(0.0_f32),
            width: Val::Percent(100.0_f32),
            height: Val::Percent(100.0_f32),
            ..default()
        },
        GlobalZIndex(popup_z),
        SelectPopup(select),
        FocusTrap::modal(Some(select)),
        TabGroup::modal(),
        crate::a11y::ax_modal(accesskit::Role::Dialog, "Options"),
    ));
    if let Some(camera) = target.and_then(|(camera, _)| camera.get()) {
        overlay.insert(UiTargetCamera(camera));
    }
    let popup_id = overlay.id();
    overlay.with_children(|layer| {
        layer.spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0_f32),
                left: Val::Px(0.0_f32),
                width: Val::Percent(100.0_f32),
                height: Val::Percent(100.0_f32),
                ..default()
            },
            BackgroundColor(Color::NONE),
            SelectBackdrop {
                popup: popup_id,
                select,
            },
        ));

        let mut panel = Node {
            position_type: PositionType::Absolute,
            top: Val::Px(initial_top),
            left: Val::Px(initial_left),
            min_width: Val::Px(min_width),
            max_height: initial_max_height,
            overflow: Overflow::scroll_y(),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(4.0)),
            row_gap: Val::Px(2.0),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        };
        if mac {
            style_mac_menu_panel(&mut panel);
            panel.width = Val::Px(popup_width);
            panel.min_width = Val::Auto;
        }
        layer
            .spawn((
                SelectPopupPanel {
                    select,
                    anchor_left,
                    anchor_top,
                    anchor_bottom,
                    min_width,
                    mac_anchor,
                    opening_row_center,
                },
                surface_node(SurfaceKind::Popover, panel),
                ax_node(accesskit::Role::ListBox, label),
                ScrollPosition(Vec2::new(0.0, initial_scroll)),
                UiScrollContainer {
                    line_height: if mac { MAC_MENU_ROW_HEIGHT } else { 28.0 },
                    ..default()
                },
            ))
            .with_children(|menu| {
                for (index, label) in options.into_iter().enumerate() {
                    let is_sel = index == selected;
                    let mut row_cmd = menu.spawn((
                        Node {
                            width: Val::Percent(100.0_f32),
                            min_height: Val::Px(if mac { row_height } else { 26.0 }),
                            flex_shrink: 0.0,
                            padding: if mac {
                                UiRect::horizontal(Val::Px(MAC_SELECT_ROW_PADDING))
                            } else {
                                UiRect::axes(Val::Px(8.0), Val::Px(3.0))
                            },
                            justify_content: JustifyContent::FlexStart,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(if mac { MAC_SELECT_ROW_GAP } else { 6.0 }),
                            border_radius: BorderRadius::all(Val::Px(5.0_f32)),
                            ..default()
                        },
                        CoreButton,
                        SelectOptionRow { select, index },
                        Hovered::default(),
                        TabIndex(0),
                        ax_option(&label, is_sel),
                        BackgroundColor::default(),
                    ));
                    if !mac {
                        row_cmd.insert(FocusRing::inset());
                    }
                    let row_id = row_cmd.id();
                    row_cmd.with_children(|row| {
                        // Dedicated left checkmark column (authentic macOS NSPopUpButton / NSMenu).
                        row.spawn(Node {
                            flex_shrink: if mac { 0.0 } else { 1.0 },
                            width: Val::Px(MAC_SELECT_CHECK_SLOT),
                            height: Val::Px(14.0_f32),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|slot| {
                            slot.spawn((
                                SelectOptionInk {
                                    row: row_id,
                                    is_check: true,
                                },
                                icon_node(
                                    Icon::Check,
                                    if mac { 12.0 } else { EM_SMALL },
                                    TokenColor::Accent,
                                ),
                                if is_sel {
                                    Visibility::Inherited
                                } else {
                                    Visibility::Hidden
                                },
                            ));
                        });
                        let mut title = row.spawn((
                            SelectOptionInk {
                                row: row_id,
                                is_check: false,
                            },
                            Text::new(if mac {
                                mac_select_title(&label).into_owned()
                            } else {
                                label
                            }),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole {
                                color: TokenColor::Text,
                                size: TextSizeRole::Body,
                                font: if is_sel && !mac {
                                    FontRole::Semibold
                                } else {
                                    FontRole::Ui
                                },
                            },
                        ));
                        if mac {
                            title.insert((
                                TextLayout::new_with_no_wrap(),
                                Node {
                                    min_width: Val::ZERO,
                                    overflow: Overflow::clip_x(),
                                    ..default()
                                },
                            ));
                        }
                    });
                }
            });
    });
}

const MAC_SELECT_TRIGGER_LABEL_INSET: f32 = 12.0;
const MAC_SELECT_ROW_PADDING: f32 = 4.0;
const MAC_SELECT_CHECK_SLOT: f32 = 14.0;
const MAC_SELECT_ROW_GAP: f32 = 4.0;
const MAC_SELECT_LABEL_OUTSET: f32 =
    MAC_MENU_INSET + MAC_SELECT_ROW_PADDING + MAC_SELECT_CHECK_SLOT + MAC_SELECT_ROW_GAP
        - MAC_SELECT_TRIGGER_LABEL_INSET;
const POPUP_EDGE: f32 = 8.0;

fn mac_select_row_height(text_scale: f32) -> f32 {
    let text_scale = if text_scale.is_finite() {
        text_scale.clamp(0.8, 2.0)
    } else {
        1.0
    };
    (MAC_MENU_ROW_HEIGHT * text_scale)
        .round()
        .max(MAC_MENU_ROW_HEIGHT)
}

fn mac_select_title(label: &str) -> std::borrow::Cow<'_, str> {
    const LINE_BREAKS: [char; 8] = [
        '\r', '\n', '\u{000b}', '\u{000c}', '\u{0085}', '\u{2028}', '\u{2029}', '\u{001c}',
    ];
    if label.contains(LINE_BREAKS) {
        label.replace("\r\n", " ").replace(LINE_BREAKS, " ").into()
    } else {
        label.into()
    }
}

fn select_viewport(
    target: Option<&ComputedUiRenderTargetInfo>,
    windows: &Query<&Window, With<PrimaryWindow>>,
    ui_scale: Option<&UiScale>,
) -> Option<Vec2> {
    if let Some(target) = target.filter(|info| info.physical_size().min_element() > 0) {
        return Some(target.logical_size());
    }
    let window = windows.single().ok()?;
    Some(Vec2::new(window.width(), window.height()) / ui_scale.map_or(1.0, |s| s.0.max(0.1)))
}

fn popup_height_limit(viewport_height: f32) -> f32 {
    (viewport_height - 2.0 * POPUP_EDGE).max(1.0)
}

// AppKit positions the chosen row over the trigger and aligns the two titles.
// Keep that as the preferred origin, but never place the panel past a window edge.
fn place_mac_select(anchor: Rect, size: Vec2, viewport: Vec2, row_center: f32) -> Vec2 {
    (Vec2::new(
        anchor.min.x - MAC_SELECT_LABEL_OUTSET,
        anchor.center().y - row_center,
    ))
    .clamp(
        Vec2::splat(POPUP_EDGE),
        (viewport - size - Vec2::splat(POPUP_EDGE)).max(Vec2::splat(POPUP_EDGE)),
    )
}

fn clamp_select_popups(
    windows: Query<&Window, With<PrimaryWindow>>,
    ui_scale: Option<Res<UiScale>>,
    triggers: Query<
        (
            &ComputedNode,
            &UiGlobalTransform,
            &ComputedUiRenderTargetInfo,
        ),
        With<UiSelectState>,
    >,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
    mut panels: Query<(&SelectPopupPanel, Ref<ComputedNode>, &mut Node)>,
) {
    for (p, computed, mut node) in &mut panels {
        let trigger = triggers.get(p.select).ok();
        let Some(Vec2 { x: vw, y: vh }) = select_viewport(
            trigger.map(|(_, _, info)| info),
            &windows,
            ui_scale.as_deref(),
        ) else {
            continue;
        };
        let live_anchor = trigger.and_then(|(node, transform, _)| {
            (node.size.x > 0.0 && node.size.y > 0.0).then(|| {
                let inv = node.inverse_scale_factor();
                Rect::from_center_size(transform.translation * inv, node.size() * inv)
            })
        });
        let mac_anchor = p.mac_anchor.map(|fallback| live_anchor.unwrap_or(fallback));
        let cap = popup_height_limit(vh);
        if node.max_height != Val::Px(cap) {
            node.max_height = Val::Px(cap);
        }
        if let Some(anchor) = mac_anchor {
            let width = anchor.width().min((vw - 16.0).max(1.0));
            let height = (computed.size().y * computed.inverse_scale_factor()).min(cap);
            // Wait for layout rather than replacing the opening estimate with zero height.
            if height > 0.0 {
                let pos = place_mac_select(
                    anchor,
                    Vec2::new(width, height),
                    Vec2::new(vw, vh),
                    p.opening_row_center,
                );
                if (node.left, node.top, node.width)
                    != (Val::Px(pos.x), Val::Px(pos.y), Val::Px(width))
                {
                    node.left = Val::Px(pos.x);
                    node.top = Val::Px(pos.y);
                    node.width = Val::Px(width);
                }
            }
            if node.is_changed() {
                redraw.write(bevy::window::RequestRedraw);
            }
            continue;
        }
        let inv = computed.inverse_scale_factor();
        if computed.size.y <= 0.0 {
            continue;
        }
        let (left, top, min_width) =
            live_anchor.map_or((p.anchor_left, p.anchor_top, p.min_width), |rect| {
                (
                    rect.min.x.max(8.0),
                    rect.min.y.max(8.0),
                    rect.width().max(160.0),
                )
            });
        let anchor_bottom = live_anchor.map_or(p.anchor_bottom, |rect| rect.max.y + 4.0);
        let pw = (computed.size().x * inv).max(min_width);
        let ph = (computed.size().y * inv).min(cap);
        let left = left.clamp(8.0_f32, (vw - pw - 8.0_f32).max(8.0_f32));
        let top = if anchor_bottom + ph <= vh - 8.0_f32 {
            anchor_bottom
        } else {
            (top - ph - 4.0_f32).clamp(8.0_f32, (vh - ph - 8.0_f32).max(8.0_f32))
        };
        if node.left != Val::Px(left) {
            node.left = Val::Px(left);
        }
        if node.top != Val::Px(top) {
            node.top = Val::Px(top);
        }
        if node.is_changed() {
            redraw.write(bevy::window::RequestRedraw);
        }
    }
}

/// When a select popup opens, keyboard focus moves to its selected option (or its first option), so
/// the arrow keys work straight away, as they do in an AppKit pop-up menu.
fn focus_opened_select_popup(
    popups: Query<(Entity, &SelectPopup), Added<SelectPopup>>,
    children: Query<&Children>,
    options: Query<(Entity, &SelectOptionRow)>,
    selects: Query<&UiSelectState>,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
) {
    for (popup, SelectPopup(select)) in &popups {
        let mut rows: Vec<(usize, Entity)> = Vec::new();
        let mut stack = vec![popup];
        while let Some(e) = stack.pop() {
            if let Ok((entity, row)) = options.get(e) {
                rows.push((row.index, entity));
            }
            if let Ok(kids) = children.get(e) {
                stack.extend(kids.iter());
            }
        }
        rows.sort_unstable_by_key(|(i, _)| *i);
        let Some(&(_, first)) = rows.first() else {
            continue;
        };
        // Focus the option at the select's current index; otherwise the first option.
        let current = selects.get(*select).ok().map(|st| st.selected);
        let chosen = current
            .and_then(|index| rows.iter().find(|(i, _)| *i == index).map(|(_, e)| *e))
            .unwrap_or(first);
        focus.set(chosen);
        focus_visible.0 = true;
    }
}

// Reveal a newly focused row once, after layout provides its position. Do not
// continually re-center it: the pointer must still be able to scroll elsewhere.
fn reveal_focused_select_option(
    focus: Res<InputFocus>,
    mut last_panel_size: Local<Option<(Entity, Vec2, f32)>>,
    mut pending: Local<bool>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
    options: Query<(&ChildOf, &ComputedNode, &UiGlobalTransform), With<SelectOptionRow>>,
    mut panels: Query<
        (&ComputedNode, &UiGlobalTransform, &mut ScrollPosition),
        With<SelectPopupPanel>,
    >,
) {
    let Some((parent, row, row_transform)) =
        focus.get().and_then(|entity| options.get(entity).ok())
    else {
        *last_panel_size = None;
        *pending = false;
        return;
    };
    let Ok((panel, panel_transform, mut scroll)) = panels.get_mut(parent.parent()) else {
        return;
    };
    let size = (parent.parent(), panel.size, panel.inverse_scale_factor);
    *pending |= focus.is_changed() || *last_panel_size != Some(size);
    *last_panel_size = Some(size);
    if !*pending || panel.size.y <= 0.0 || row.size.y <= 0.0 {
        return;
    }
    *pending = false;
    let top = panel_transform.translation.y - panel.size.y * 0.5 + panel.border.min_inset.y;
    let bottom = panel_transform.translation.y + panel.size.y * 0.5 - panel.border.max_inset.y;
    let row_top = row_transform.translation.y - row.size.y * 0.5;
    let row_bottom = row_transform.translation.y + row.size.y * 0.5;
    let delta = if row_top < top {
        row_top - top
    } else {
        (row_bottom - bottom).max(0.0)
    };
    if delta != 0.0 {
        let max = (panel.content_size.y - panel.size.y).max(0.0);
        let desired =
            (panel.scroll_position.y + delta).clamp(0.0, max) * panel.inverse_scale_factor;
        if scroll.y != desired {
            scroll.y = desired;
            redraw.write(bevy::window::RequestRedraw);
        }
    }
}

/// Arrow keys move among a select popup's options; Home and End jump to the ends.
fn on_select_option_key(
    mut event: On<bevy::input_focus::FocusedInput<bevy::input::keyboard::KeyboardInput>>,
    mut focus: ResMut<InputFocus>,
    mut focus_visible: ResMut<InputFocusVisible>,
    options: Query<(Entity, &SelectOptionRow)>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
) {
    if event.input.state != bevy::input::ButtonState::Pressed
        || focus.0 != Some(event.focused_entity)
    {
        return;
    }
    let Ok((_, current)) = options.get(event.focused_entity) else {
        return;
    };
    let key = event.input.key_code;
    if !matches!(
        key,
        KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::Home | KeyCode::End
    ) {
        return;
    }
    // The popup root is the top ancestor of this option.
    let mut root = event.focused_entity;
    while let Ok(parent) = parents.get(root) {
        root = parent.parent();
    }
    let mut rows: Vec<(usize, Entity)> = Vec::new();
    let mut stack = vec![root];
    while let Some(e) = stack.pop() {
        if let Ok((entity, row)) = options.get(e) {
            rows.push((row.index, entity));
        }
        if let Ok(kids) = children.get(e) {
            stack.extend(kids.iter());
        }
    }
    rows.sort_unstable_by_key(|(i, _)| *i);
    let Some(pos) = rows.iter().position(|(i, _)| *i == current.index) else {
        return;
    };
    let last = rows.len().saturating_sub(1);
    let next = match key {
        KeyCode::ArrowUp => pos.saturating_sub(1),
        KeyCode::ArrowDown => (pos + 1).min(last),
        KeyCode::Home => 0,
        KeyCode::End => last,
        _ => pos,
    };
    event.propagate(false);
    // Re-request visibility even at an endpoint: wheel scrolling may have hidden it.
    focus.set(rows[next].1);
    focus_visible.0 = true;
}

fn on_select_option_activate(
    activate: On<Activate>,
    rows: Query<&SelectOptionRow>,
    mut selects: Query<&mut UiSelectState>,
    popups: Query<(Entity, &SelectPopup)>,
    mut commands: Commands,
) {
    let Ok(row) = rows.get(activate.entity) else {
        return;
    };
    if let Ok(mut st) = selects.get_mut(row.select) {
        st.selected = row.index;
        st.open = false;
        commands.trigger(ValueChange {
            source: row.select,
            value: row.index,
        });
    }
    for (pe, p) in &popups {
        if p.0 == row.select {
            commands.entity(pe).despawn();
        }
    }
}

// Bevy's AccessKit bridge uses the entity bits as the exported NodeId.
fn sync_select_popup_accessibility(
    panels: Query<(Entity, &SelectPopupPanel)>,
    mut triggers: Query<(Entity, &UiSelectState, &mut AccessibilityNode), Without<SelectOptionRow>>,
    mut rows: Query<(&SelectOptionRow, &mut AccessibilityNode), Without<UiSelectState>>,
    mut inks: Query<(&SelectOptionInk, &mut Visibility)>,
) {
    for (entity, state, mut ax) in &mut triggers {
        if state.open
            && let Some((panel, _)) = panels.iter().find(|(_, panel)| panel.select == entity)
        {
            let target = [accesskit::NodeId(panel.to_bits())];
            if ax.controls() != target {
                ax.set_controls(target);
            }
            continue;
        }
        if !ax.controls().is_empty() {
            ax.clear_controls();
        }
    }
    for (row, mut ax) in &mut rows {
        let selected = triggers
            .get(row.select)
            .is_ok_and(|(_, state, _)| state.selected == row.index);
        if ax.is_selected() != Some(selected) {
            ax.set_selected(selected);
        }
    }
    for (ink, mut visibility) in &mut inks {
        if !ink.is_check {
            continue;
        }
        let selected = rows
            .get(ink.row)
            .is_ok_and(|(_, ax)| ax.is_selected() == Some(true));
        let desired = if selected {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(desired);
    }
}

type SelectRowFilter = (
    With<SelectOptionRow>,
    Without<UiSelectState>,
    Without<SelectChevronBadge>,
);

type SelectTriggerQuery<'a> = (
    Ref<'a, UiSelectState>,
    Ref<'a, Hovered>,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut Node,
    Option<&'a mut BoxShadow>,
    &'a mut AccessibilityNode,
);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_select_visuals(
    theme: Res<UiTheme>,
    window_active: Option<Res<UiWindowActive>>,
    focus: Res<InputFocus>,
    mut pointer_highlight: Local<(Option<Entity>, bool)>,
    mut selects: Query<
        SelectTriggerQuery<'_>,
        (Without<SelectChevronBadge>, Without<SelectOptionRow>),
    >,
    mut badges: Query<
        (Ref<SelectChevronBadge>, &mut BackgroundColor, &mut Node),
        (Without<UiSelectState>, Without<SelectOptionRow>),
    >,
    mut chevron_icons: Query<(Ref<SelectChevronIcon>, &mut TextRole), Without<SelectOptionInk>>,
    mut labels: Query<(&SelectLabel, &mut Text)>,
    mut rows: Query<(Entity, &Hovered, &mut BackgroundColor), SelectRowFilter>,
    mut row_inks: Query<(Ref<SelectOptionInk>, &mut TextRole), Without<SelectChevronIcon>>,
) {
    let theme_changed = theme.is_changed();
    let active_changed = window_active.as_ref().is_some_and(|w| w.is_changed());
    let is_active = window_active.as_ref().is_none_or(|w| w.0);
    let t = theme.tokens();
    let dark = t.scheme != Scheme::Light;
    let m = controls::control_metrics(t, theme.look.text_scale, Size::Regular);

    let mac = t.is_macos_family();
    let text_scale = if theme.look.text_scale.is_finite() {
        theme.look.text_scale.clamp(0.8, 2.0)
    } else {
        1.0
    };

    for (st, hovered, mut bg, mut border, mut node, shadow, mut ax) in &mut selects {
        if !theme_changed && !active_changed && !st.is_changed() && !hovered.is_changed() {
            continue;
        }
        // NSPopUpButton regular intrinsic height (AppKit 26.5), not the push-button height.
        let mh = Val::Px(if mac {
            (24.0 * text_scale).round().max(24.0)
        } else {
            m.height
        });
        let pad = if mac {
            UiRect {
                left: Val::Px(MAC_SELECT_TRIGGER_LABEL_INSET - 1.0),
                right: Val::Px(5.0), // 6 pt caret slot inset; center is 14 pt from the edge
                ..UiRect::ZERO
            }
        } else {
            UiRect::axes(Val::Px(10.0), Val::Px(4.0))
        };
        if node.padding != pad {
            node.padding = pad;
        }
        let gap = Val::Px(if mac { 6.0 } else { 8.0 });
        if node.column_gap != gap {
            node.column_gap = gap;
        }
        if node.min_height != mh {
            node.min_height = mh;
        }
        if t.gnome_flat {
            let rad = BorderRadius::all(Val::Px(9.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            if node.border != UiRect::ZERO {
                node.border = UiRect::ZERO;
            }
            *border = BorderColor::all(Color::NONE);
            let a = if st.open {
                0.20_f32
            } else if hovered.get() {
                0.15_f32
            } else {
                0.10_f32
            };
            bg.0 = rgb(fg_wash(t, t.app_bg, a));
            if let Some(mut sh) = shadow {
                sh.0.clear();
            }
        } else if t.windows_fluent {
            let rad = BorderRadius::all(Val::Px(4.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            *border = BorderColor::all(if st.open {
                rgb(t.accent)
            } else {
                rgb(windows_control_edge(t))
            });
            bg.0 = rgb(if hovered.get() || st.open {
                t.hover
            } else {
                t.input
            });
            if let Some(mut sh) = shadow {
                sh.0.clear();
            }
        } else if t.kde_flat {
            let rad = BorderRadius::all(Val::Px(5.0_f32));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            *border = BorderColor::all(if st.open || hovered.get() {
                rgb(t.accent)
            } else {
                rgb(t.line)
            });
            bg.0 = rgb(if hovered.get() || st.open {
                lerp_rgb(t.card, t.accent, 0.10_f32)
            } else {
                t.card
            });
            if let Some(mut sh) = shadow {
                sh.0.clear();
            }
        } else if t.is_macos_family() {
            // AppKit NSPopUpButton: crisp raised bezel + right padding tucked around blue chevron badge.
            let rad =
                BorderRadius::all(Val::Px(if t.glass_material { 999.0_f32 } else { 6.0_f32 }));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            *border = BorderColor::all(if dark {
                Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.13_f32)
            } else {
                Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.14_f32)
            });
            let base = if dark {
                [0x3c, 0x3c, 0x40]
            } else {
                [255, 255, 255]
            };
            bg.0 = rgb(if hovered.get() || st.open {
                lerp_rgb(base, t.text, if dark { 0.08_f32 } else { 0.05_f32 })
            } else {
                base
            });
            if let Some(mut sh) = shadow {
                let want = BoxShadow(vec![ShadowStyle {
                    color: Color::srgba(
                        0.0_f32,
                        0.0_f32,
                        0.0_f32,
                        if dark { 0.26_f32 } else { 0.12_f32 },
                    ),
                    x_offset: Val::Px(0.0_f32),
                    y_offset: Val::Px(0.75_f32),
                    spread_radius: Val::Px(0.0_f32),
                    blur_radius: Val::Px(1.75_f32),
                }]);
                if *sh != want {
                    *sh = want;
                }
            }
        } else {
            let rad = BorderRadius::all(Val::Px(t.r_control));
            if node.border_radius != rad {
                node.border_radius = rad;
            }
            let b = UiRect::all(Val::Px(1.0_f32));
            if node.border != b {
                node.border = b;
            }
            bg.0 = if hovered.get() || st.open {
                rgb(t.hover)
            } else {
                rgb(t.input)
            };
            *border = BorderColor::all(if st.open {
                rgb(t.accent)
            } else {
                rgb(t.border)
            });
            if let Some(mut sh) = shadow {
                sh.0.clear();
            }
        }
        if st.is_changed() {
            let current = st
                .options
                .get(st.selected)
                .map(String::as_str)
                .unwrap_or("");
            ax.set_label(format!("{}: {}", st.label, current));
            ax.set_expanded(st.open);
        }
    }
    for (badge, mut bbg, mut node) in &mut badges {
        if !theme_changed && !active_changed && !badge.is_changed() {
            continue;
        }
        let size = Val::Px(if mac { 16.0 } else { 18.0 });
        if node.width != size || node.height != size {
            node.width = size;
            node.height = size;
        }
        let shrink = if mac { 0.0 } else { 1.0 };
        if node.flex_shrink != shrink {
            node.flex_shrink = shrink;
        }
        bbg.0 = Color::NONE;
    }
    for (icon, mut role) in &mut chevron_icons {
        if !theme_changed && !active_changed && !icon.is_changed() {
            continue;
        }
        let want = if t.is_macos_family() && is_active {
            TokenColor::Text
        } else {
            TokenColor::TextDim
        };
        if role.color != want {
            role.color = want;
        }
    }
    for (lbl, mut text) in &mut labels {
        if let Ok((st, ..)) = selects.get(lbl.0)
            && (st.is_changed() || theme_changed)
        {
            let val = st.options.get(st.selected).map_or("", String::as_str);
            let title = if mac {
                mac_select_title(val)
            } else {
                val.into()
            };
            if text.0 != title {
                text.0 = title.into_owned();
            }
        }
    }
    let hovered_row = rows
        .iter()
        .find(|(_, hovered, _)| hovered.get())
        .map(|(e, _, _)| e);
    if pointer_highlight.0 != hovered_row {
        *pointer_highlight = (hovered_row, hovered_row.is_some());
    }
    if focus.is_changed() {
        pointer_highlight.1 = false;
    }
    let highlighted = if pointer_highlight.1 {
        hovered_row
    } else {
        focus.get().filter(|e| rows.contains(*e)).or(hovered_row)
    };
    // The stock AppKit popup highlight is distinct from the control accent. Darken
    // the sampled sRGB blues enough to retain 4.5:1 contrast with white row text.
    // Leave system accents, user themes, and glass/high-contrast looks alone.
    let popup_highlight = if t.macos_flat && theme.look.user.is_none() && t.on_accent == [255; 3] {
        match (t.scheme, t.accent) {
            (Scheme::Dark, [10, 111, 224]) => [58, 115, 214],
            (Scheme::Light, [0, 102, 214]) => [50, 118, 204],
            _ => t.accent,
        }
    } else {
        t.accent
    };
    for (entity, hovered, mut bg) in &mut rows {
        let fill = if mac && highlighted == Some(entity) {
            rgb(popup_highlight)
        } else if !mac && hovered.get() {
            rgb(t.hover)
        } else {
            Color::NONE
        };
        if bg.0 != fill {
            bg.0 = fill;
        }
    }
    for (ink, mut role) in &mut row_inks {
        if !rows.contains(ink.row) {
            continue;
        }
        let want = if mac && highlighted == Some(ink.row) {
            TokenColor::OnAccent
        } else if ink.is_check {
            if t.is_macos_family() {
                TokenColor::Text
            } else {
                TokenColor::Accent
            }
        } else {
            TokenColor::Text
        };
        if role.color != want {
            role.color = want;
        }
    }
}
