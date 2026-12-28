//! Flagship data view component ([`UiDataView`]) powered by [`bevy_ui_core::datalist`],
//! ported from manta-ray's G12 data-view architecture.
//!
//! Features:
//! - Persistent [`UiTextField::search`] bar supporting full `datalist` syntax (`status:failed`, `"exact phrase"`, `-negated`).
//! - Facet filter pill chips with active counts and one-click toggle / clear.
//! - Clickable sortable column headers (`Asc` / `Desc` / `Off`) with sort-direction indicator.
//! - Row selection checkboxes + contextual bulk action bar when rows are selected.
//! - Density toggle (`Compact` / `Default` / `Relaxed`).
//! - Pagination bar (`Showing X to Y of Z`, Prev/Next, page size toggle).
//! - Built-in `Ready`, `Loading` (calm skeleton rows), `Empty`, and `Error` (with Retry) states.

use bevy::input_focus::InputFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy::ui_widgets::{Activate, Button as CoreButton, ValueChange};
use bevy_ui_core::datalist::{self, ColId, Dir, FacetId, FilterOp, ListState, Row, Value};
use bevy_ui_core::status::Status;
use bevy_ui_core::tokens::macos_spacing as mac;

use crate::a11y::{ax_button, ax_checkbox, ax_node};
use crate::button::{ControlSize, Kind, UiButton};
use crate::chip::{ChipKind, UiChip};
use crate::controls::{fg_wash, windows_control_edge};
use crate::empty::UiEmptyState;
use crate::field::UiTextField;
use crate::focus::FocusRing;
use crate::icons::{Icon, icon_node};
use crate::scroll::UiScrollArea;
use crate::theme::{
    FontRole, SurfaceKind, TextRole, TextSizeRole, TokenColor, UiTheme, lerp_rgb, rgb, surface_node,
};

/// Visual row height tier for a [`UiDataView`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DataViewDensity {
    Compact,
    #[default]
    Default,
    Relaxed,
}

impl DataViewDensity {
    pub const ALL: [DataViewDensity; 3] = [
        DataViewDensity::Compact,
        DataViewDensity::Default,
        DataViewDensity::Relaxed,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            DataViewDensity::Compact => "Compact",
            DataViewDensity::Default => "Default",
            DataViewDensity::Relaxed => "Relaxed",
        }
    }

    pub const fn row_height(self) -> f32 {
        match self {
            DataViewDensity::Compact => 32.0_f32,
            DataViewDensity::Default => 40.0_f32,
            DataViewDensity::Relaxed => 52.0_f32,
        }
    }

    /// Minimum row height at the skin's native density; other skins keep the portable tier sizes.
    pub const fn row_height_for(self, macos: bool) -> f32 {
        if macos {
            match self {
                Self::Compact => mac::TABLE_ROW_COMPACT,
                Self::Default => mac::TABLE_ROW,
                Self::Relaxed => mac::TABLE_ROW_RELAXED,
            }
        } else {
            self.row_height()
        }
    }

    pub fn next(self) -> Self {
        match self {
            DataViewDensity::Compact => DataViewDensity::Default,
            DataViewDensity::Default => DataViewDensity::Relaxed,
            DataViewDensity::Relaxed => DataViewDensity::Compact,
        }
    }
}

/// View lifecycle mode for [`UiDataView`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum DataViewMode {
    #[default]
    Ready,
    Loading,
    Empty,
    Error(String),
}

/// One column definition in a [`UiDataView`].
#[derive(Clone, Debug)]
pub struct DataViewColumn {
    pub id: ColId,
    pub label: String,
    pub weight: f32,
    pub mono: bool,
    pub status_badge: bool,
    pub right_align: bool,
}

impl DataViewColumn {
    pub fn new(id: ColId, label: impl Into<String>, weight: f32) -> Self {
        Self {
            id,
            label: label.into(),
            weight: weight.max(0.2_f32),
            mono: false,
            status_badge: false,
            right_align: false,
        }
    }

    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    pub fn status_badge(mut self) -> Self {
        self.status_badge = true;
        self
    }

    pub fn right_align(mut self) -> Self {
        self.right_align = true;
        self
    }
}

/// One facet filter offered in the toolbar (e.g. `Status: Running | Failed | Succeeded`).
#[derive(Clone, Debug)]
pub struct DataViewFacet {
    pub id: FacetId,
    pub label: String,
    pub options: Vec<String>,
}

impl DataViewFacet {
    pub fn new(id: FacetId, label: impl Into<String>, options: Vec<String>) -> Self {
        Self {
            id,
            label: label.into(),
            options,
        }
    }
}

/// One contextual bulk action shown when >= 1 rows are selected.
#[derive(Clone, Debug)]
pub struct DataViewBulkAction {
    pub id: String,
    pub label: String,
    pub destructive: bool,
}

impl DataViewBulkAction {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            destructive: false,
        }
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }
}

/// Concrete row payload stored inside [`DataViewState`].
#[derive(Clone, Debug)]
pub struct DataViewRowData {
    pub key: String,
    pub cells: Vec<String>,
    pub sort_values: Vec<(ColId, Value)>,
    pub facets: Vec<(FacetId, String)>,
    pub search_text: String,
}

impl Row for DataViewRowData {
    fn key(&self) -> String {
        self.key.clone()
    }

    fn search_text(&self) -> String {
        self.search_text.clone()
    }

    fn sort_value(&self, col: ColId) -> Value {
        self.sort_values
            .iter()
            .find(|(c, _)| *c == col)
            .map(|(_, v)| v.clone())
            .unwrap_or(Value::None)
    }

    fn facet(&self, f: &str) -> Option<String> {
        self.facets
            .iter()
            .find(|(id, _)| *id == f)
            .map(|(_, v)| v.clone())
    }
}

/// Event emitted on a [`UiDataView`] root entity for row clicks, bulk actions, or error retry.
#[derive(EntityEvent, Clone, Debug)]
pub struct DataViewAction {
    pub entity: Entity,
    pub kind: DataViewActionKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataViewActionKind {
    RowActivated { key: String },
    BulkAction { id: String, keys: Vec<String> },
    Retry,
}

/// Live ECS state component on a [`UiDataView`] root entity.
#[derive(Component, Clone, Debug)]
pub struct DataViewState {
    pub title: String,
    pub columns: Vec<DataViewColumn>,
    pub facets: Vec<DataViewFacet>,
    pub bulk_actions: Vec<DataViewBulkAction>,
    pub rows: Vec<DataViewRowData>,
    pub list: ListState,
    pub density: DataViewDensity,
    pub mode: DataViewMode,
    pub empty_title: String,
    pub empty_body: String,
}

impl DataViewState {
    /// Compute the filtered + sorted view using `bevy_ui_core::datalist::apply`.
    pub fn compute_view(&self) -> datalist::View {
        datalist::apply(&self.rows, &self.list)
    }
}

#[derive(Component, Clone, Copy, Debug)]
struct DvSearchField(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct DvFacetSlot(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct DvBulkSlot(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct DvTableSlot(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct DvFooterSlot(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct DvDensityBtn(Entity);

#[derive(Component, Clone, Debug)]
struct DvFacetChipBtn {
    view: Entity,
    facet: FacetId,
    value: String,
}

#[derive(Component, Clone, Copy, Debug)]
struct DvClearFiltersBtn(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct DvSortHeaderBtn {
    view: Entity,
    col: ColId,
}

#[derive(Component, Clone, Copy, Debug)]
struct DvSelectPageBtn(Entity);

#[derive(Component, Clone, Debug)]
struct DvRowCheckBtn {
    view: Entity,
    key: String,
}

#[derive(Component, Clone, Debug)]
struct DvRowBodyBtn {
    view: Entity,
    key: String,
}

#[derive(Component, Clone, Debug)]
struct DvBulkBtn {
    view: Entity,
    action_id: String,
}

#[derive(Component, Clone, Copy, Debug)]
struct DvClearSelectionBtn(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct DvPageBtn {
    view: Entity,
    delta: isize,
}

#[derive(Component, Clone, Copy, Debug)]
struct DvPageSizeBtn(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct DvRetryBtn(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct DvRowVisual {
    selected: bool,
    striped: bool,
}

#[derive(Component, Clone, Copy, Debug)]
struct DvHeaderCellVisual;

#[derive(Component, Clone, Copy, Debug)]
struct DvCheckVisual {
    checked: bool,
}

#[derive(Component, Clone, Copy, Debug)]
struct DvSkeletonBar;

/// Builder for a full-featured [`UiDataView`].
#[derive(Clone, Debug)]
pub struct UiDataView {
    pub state: DataViewState,
    pub search_placeholder: String,
}

impl UiDataView {
    pub fn new(
        title: impl Into<String>,
        columns: Vec<DataViewColumn>,
        rows: Vec<DataViewRowData>,
    ) -> Self {
        Self {
            state: DataViewState {
                title: title.into(),
                columns,
                facets: Vec::new(),
                bulk_actions: Vec::new(),
                rows,
                list: ListState::new(),
                density: DataViewDensity::Default,
                mode: DataViewMode::Ready,
                empty_title: "No matching items".to_string(),
                empty_body: "Adjust your search query or clear active filters.".to_string(),
            },
            search_placeholder: "Search… (try status:failed, \"exact phrase\", -cancelled)"
                .to_string(),
        }
    }

    pub fn facets(mut self, facets: Vec<DataViewFacet>) -> Self {
        self.state.facets = facets;
        self
    }

    pub fn bulk_actions(mut self, actions: Vec<DataViewBulkAction>) -> Self {
        self.state.bulk_actions = actions;
        self
    }

    pub fn page_size(mut self, n: usize) -> Self {
        self.state.list.set_page_size(n);
        self
    }

    pub fn density(mut self, density: DataViewDensity) -> Self {
        self.state.density = density;
        self
    }

    pub fn mode(mut self, mode: DataViewMode) -> Self {
        self.state.mode = mode;
        self
    }

    pub fn search_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.search_placeholder = placeholder.into();
        self
    }

    pub fn spawn_in(self, parent: &mut ChildSpawnerCommands) -> Entity {
        let placeholder = self.search_placeholder;
        let state = self.state;
        let title = state.title.clone();

        let mut root_cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                flex_grow: 1.0_f32,
                min_height: Val::Px(0.0_f32),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0_f32),
                ..default()
            },
            state,
            ax_node(accesskit::Role::Table, title),
        ));
        let view_id = root_cmd.id();

        root_cmd.with_children(|col| {
            // Persistent top toolbar: search box + density toggle
            col.spawn(Node {
                width: Val::Percent(100.0_f32),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0_f32),
                ..default()
            })
            .with_children(|bar| {
                bar.spawn(Node {
                    flex_grow: 1.0_f32,
                    ..default()
                })
                .with_children(|slot| {
                    let search_e = UiTextField::search("Search table")
                        .placeholder(placeholder)
                        .spawn_in(slot);
                    slot.commands()
                        .entity(search_e)
                        .insert(DvSearchField(view_id));
                });

                let density_btn = UiButton::secondary("Density")
                    .icon(Icon::Sliders)
                    .size(ControlSize::Medium)
                    .spawn_in(bar);
                bar.commands()
                    .entity(density_btn)
                    .insert(DvDensityBtn(view_id));
            });

            // Dynamic facet pills strip
            col.spawn((
                Node {
                    width: Val::Percent(100.0_f32),
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(6.0_f32),
                    row_gap: Val::Px(6.0_f32),
                    ..default()
                },
                DvFacetSlot(view_id),
            ));

            // Dynamic contextual bulk selection bar
            col.spawn((
                Node {
                    width: Val::Percent(100.0_f32),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                DvBulkSlot(view_id),
            ));

            // Scrollable table card
            col.spawn(surface_node(
                SurfaceKind::Card,
                Node {
                    width: Val::Percent(100.0_f32),
                    flex_grow: 1.0_f32,
                    min_height: Val::Px(200.0_f32),
                    flex_direction: FlexDirection::Column,
                    border: UiRect::all(Val::Px(1.0_f32)),
                    overflow: Overflow::clip(),
                    ..default()
                },
            ))
            .with_children(|card| {
                UiScrollArea::vertical().spawn_in(card, |scroll| {
                    scroll.spawn((
                        Node {
                            width: Val::Percent(100.0_f32),
                            flex_direction: FlexDirection::Column,
                            ..default()
                        },
                        DvTableSlot(view_id),
                    ));
                });
            });

            // Footer pagination bar
            col.spawn((
                Node {
                    width: Val::Percent(100.0_f32),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: Val::Px(12.0_f32),
                    ..default()
                },
                DvFooterSlot(view_id),
            ));
        });

        view_id
    }
}

/// Plugin maintaining [`UiDataView`] filtering, sorting, selection, pagination, and visual styling.
pub struct DataViewPlugin;

impl Plugin for DataViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_dv_search)
            .add_observer(on_dv_activate)
            .add_systems(Update, rebuild_changed_data_views)
            .add_systems(
                PostUpdate,
                (
                    sync_dv_row_visuals,
                    sync_dv_header_visuals,
                    sync_dv_check_visuals,
                    sync_dv_skeleton_visuals,
                )
                    .in_set(crate::UiStyleSet),
            );
    }
}

fn on_dv_search(
    change: On<ValueChange<String>>,
    fields: Query<&DvSearchField>,
    mut views: Query<&mut DataViewState>,
) {
    let Ok(field) = fields.get(change.source) else {
        return;
    };
    if let Ok(mut state) = views.get_mut(field.0) {
        state.list.set_query(&change.value);
    }
}

#[allow(clippy::too_many_arguments)]
fn on_dv_activate(
    activate: On<Activate>,
    density_btns: Query<&DvDensityBtn>,
    facet_btns: Query<&DvFacetChipBtn>,
    clear_filters_btns: Query<&DvClearFiltersBtn>,
    sort_btns: Query<&DvSortHeaderBtn>,
    select_page_btns: Query<&DvSelectPageBtn>,
    row_checks: Query<&DvRowCheckBtn>,
    row_bodies: Query<&DvRowBodyBtn>,
    bulk_btns: Query<&DvBulkBtn>,
    clear_sel_btns: Query<&DvClearSelectionBtn>,
    page_btns: Query<&DvPageBtn>,
    page_size_btns: Query<&DvPageSizeBtn>,
    retry_btns: Query<&DvRetryBtn>,
    mut views: Query<&mut DataViewState>,
    mut commands: Commands,
) {
    let target = activate.entity;

    if let Ok(b) = density_btns.get(target)
        && let Ok(mut state) = views.get_mut(b.0)
    {
        state.density = state.density.next();
        return;
    }

    if let Ok(b) = facet_btns.get(target)
        && let Ok(mut state) = views.get_mut(b.view)
    {
        let existing = state
            .list
            .filters
            .iter()
            .find(|(f, _, _)| *f == b.facet)
            .map(|(_, _, ops)| ops.clone())
            .unwrap_or_default();
        let next = if existing.iter().any(|v| v.eq_ignore_ascii_case(&b.value)) {
            existing
                .into_iter()
                .filter(|v| !v.eq_ignore_ascii_case(&b.value))
                .collect()
        } else {
            let mut v = existing;
            v.push(b.value.clone());
            v
        };
        state.list.set_filter(b.facet, FilterOp::AnyOf, next);
        return;
    }

    if let Ok(b) = clear_filters_btns.get(target)
        && let Ok(mut state) = views.get_mut(b.0)
    {
        state.list.clear_filters();
        return;
    }

    if let Ok(b) = sort_btns.get(target)
        && let Ok(mut state) = views.get_mut(b.view)
    {
        state.list.cycle_sort(b.col);
        return;
    }

    if let Ok(b) = select_page_btns.get(target)
        && let Ok(mut state) = views.get_mut(b.0)
    {
        let view = state.compute_view();
        let slice = datalist::paginate(&view, state.list.page, state.list.page_size);
        let page_all_selected = !slice.range.is_empty()
            && slice
                .range
                .clone()
                .all(|pos| state.list.selection.is_selected(&view.keys[pos]));
        if page_all_selected {
            for pos in slice.range {
                let key = view.keys[pos].clone();
                if state.list.selection.is_selected(&key) {
                    state.list.toggle(&key);
                }
            }
        } else {
            state.list.select_page(&view);
        }
        return;
    }

    if let Ok(b) = row_checks.get(target)
        && let Ok(mut state) = views.get_mut(b.view)
    {
        state.list.toggle(&b.key);
        return;
    }

    if let Ok(b) = row_bodies.get(target) {
        commands.trigger(DataViewAction {
            entity: b.view,
            kind: DataViewActionKind::RowActivated { key: b.key.clone() },
        });
        return;
    }

    if let Ok(b) = bulk_btns.get(target)
        && let Ok(state) = views.get(b.view)
    {
        let view = state.compute_view();
        let keys = state.list.selection.keys_in(&view);
        commands.trigger(DataViewAction {
            entity: b.view,
            kind: DataViewActionKind::BulkAction {
                id: b.action_id.clone(),
                keys,
            },
        });
        return;
    }

    if let Ok(b) = clear_sel_btns.get(target)
        && let Ok(mut state) = views.get_mut(b.0)
    {
        state.list.clear_selection();
        return;
    }

    if let Ok(b) = page_btns.get(target)
        && let Ok(mut state) = views.get_mut(b.view)
    {
        let view = state.compute_view();
        let slice = datalist::paginate(&view, state.list.page, state.list.page_size);
        let next = if b.delta < 0 {
            slice.page.saturating_sub((-b.delta) as usize)
        } else {
            (slice.page + b.delta as usize).min(slice.pages.saturating_sub(1))
        };
        state.list.page = next;
        return;
    }

    if let Ok(b) = page_size_btns.get(target)
        && let Ok(mut state) = views.get_mut(b.0)
    {
        let cur = state.list.page_size;
        let next = match cur {
            25 => 50,
            50 => 100,
            100 => 200,
            _ => 25,
        };
        state.list.set_page_size(next);
        return;
    }

    if let Ok(b) = retry_btns.get(target) {
        commands.trigger(DataViewAction {
            entity: b.0,
            kind: DataViewActionKind::Retry,
        });
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum DvFocusKey {
    SelectPage(Entity),
    SortHeader(Entity, ColId),
    RowCheck(Entity, String),
    RowBody(Entity, String),
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn rebuild_changed_data_views(
    theme: Res<UiTheme>,
    mut previous_macos: Local<Option<bool>>,
    mut commands: Commands,
    mut focus: ResMut<InputFocus>,
    views: Query<(Entity, Ref<DataViewState>)>,
    facet_slots: Query<(Entity, &DvFacetSlot, Option<&Children>)>,
    bulk_slots: Query<(Entity, &DvBulkSlot, Option<&Children>)>,
    table_slots: Query<(Entity, &DvTableSlot, Option<&Children>)>,
    footer_slots: Query<(Entity, &DvFooterSlot, Option<&Children>)>,
    focus_select_page: Query<&DvSelectPageBtn>,
    focus_sort: Query<&DvSortHeaderBtn>,
    focus_row_check: Query<&DvRowCheckBtn>,
    focus_row_body: Query<&DvRowBodyBtn>,
) {
    let focused_key = focus.0.and_then(|fe| {
        if let Ok(b) = focus_select_page.get(fe) {
            Some(DvFocusKey::SelectPage(b.0))
        } else if let Ok(b) = focus_sort.get(fe) {
            Some(DvFocusKey::SortHeader(b.view, b.col))
        } else if let Ok(b) = focus_row_check.get(fe) {
            Some(DvFocusKey::RowCheck(b.view, b.key.clone()))
        } else if let Ok(b) = focus_row_body.get(fe) {
            Some(DvFocusKey::RowBody(b.view, b.key.clone()))
        } else {
            None
        }
    });

    let macos = theme.tokens().is_macos_family();
    let density_changed = previous_macos.replace(macos) != Some(macos);
    let header_h = if macos { mac::TABLE_HEADER } else { 36.0 };
    let table_pad = if macos { mac::WINDOW_INSET } else { 12.0 };
    let cell_gap = if macos { mac::STEP } else { 10.0 };
    let checkbox_px = if macos { mac::CHOICE_INDICATOR } else { 16.0 };
    for (view_id, state) in &views {
        if !state.is_changed() && !density_changed {
            continue;
        }
        let row_h = state.density.row_height_for(macos);
        let computed = state.compute_view();
        let slice = datalist::paginate(&computed, state.list.page, state.list.page_size);
        let selected_count = state.list.selection.count(&computed);
        let page_all_selected = !slice.range.is_empty()
            && slice
                .range
                .clone()
                .all(|pos| state.list.selection.is_selected(&computed.keys[pos]));
        let mut restored_focus: Option<Entity> = None;

        // 1. Rebuild facet filter pills
        for (slot_e, slot, children) in &facet_slots {
            if slot.0 != view_id {
                continue;
            }
            despawn_children(&mut commands, children);
            commands.entity(slot_e).with_children(|row| {
                for facet in &state.facets {
                    row.spawn((
                        Text::new(format!("{}:", facet.label)),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::caption(),
                    ));
                    let active_vals: Vec<String> = state
                        .list
                        .filters
                        .iter()
                        .find(|(f, _, _)| *f == facet.id)
                        .map(|(_, _, v)| v.clone())
                        .unwrap_or_default();
                    for opt in &facet.options {
                        let active = active_vals.iter().any(|v| v.eq_ignore_ascii_case(opt));
                        let btn = UiButton::new(
                            if active {
                                Kind::Primary
                            } else {
                                Kind::Secondary
                            },
                            opt.clone(),
                        )
                        .size(ControlSize::Small)
                        .spawn_in(row);
                        row.commands().entity(btn).insert(DvFacetChipBtn {
                            view: view_id,
                            facet: facet.id,
                            value: opt.clone(),
                        });
                    }
                }
                if !state.list.filters.is_empty() {
                    let clear_btn = UiButton::ghost("Clear filters")
                        .icon(Icon::Close)
                        .size(ControlSize::Small)
                        .spawn_in(row);
                    row.commands()
                        .entity(clear_btn)
                        .insert(DvClearFiltersBtn(view_id));
                }
            });
        }

        // 2. Rebuild contextual bulk selection bar
        for (slot_e, slot, children) in &bulk_slots {
            if slot.0 != view_id {
                continue;
            }
            despawn_children(&mut commands, children);
            if selected_count > 0 && state.mode == DataViewMode::Ready {
                commands.entity(slot_e).with_children(|bar| {
                    bar.spawn(surface_node(
                        SurfaceKind::Card,
                        Node {
                            width: Val::Percent(100.0_f32),
                            padding: UiRect::axes(Val::Px(12.0_f32), Val::Px(8.0_f32)),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceBetween,
                            border: UiRect::all(Val::Px(1.0_f32)),
                            ..default()
                        },
                    ))
                    .with_children(|inner| {
                        inner.spawn((
                            Text::new(format!(
                                "{} {} selected",
                                datalist::thousands(selected_count),
                                if selected_count == 1 { "row" } else { "rows" }
                            )),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole::semibold(),
                        ));
                        inner
                            .spawn(Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(8.0_f32),
                                ..default()
                            })
                            .with_children(|acts| {
                                for act in &state.bulk_actions {
                                    let btn = UiButton::new(
                                        if act.destructive {
                                            Kind::Destructive
                                        } else {
                                            Kind::Secondary
                                        },
                                        act.label.clone(),
                                    )
                                    .size(ControlSize::Small)
                                    .spawn_in(acts);
                                    acts.commands().entity(btn).insert(DvBulkBtn {
                                        view: view_id,
                                        action_id: act.id.clone(),
                                    });
                                }
                                let clr = UiButton::ghost("Clear")
                                    .size(ControlSize::Small)
                                    .spawn_in(acts);
                                acts.commands()
                                    .entity(clr)
                                    .insert(DvClearSelectionBtn(view_id));
                            });
                    });
                });
            }
        }

        // 3. Rebuild table header + body rows (or Loading / Empty / Error state)
        for (slot_e, slot, children) in &table_slots {
            if slot.0 != view_id {
                continue;
            }
            despawn_children(&mut commands, children);
            commands.entity(slot_e).with_children(|table| {
                // Header row
                table
                    .spawn((
                        Node {
                            width: Val::Percent(100.0_f32),
                            min_height: Val::Px(header_h),
                            padding: UiRect::horizontal(Val::Px(table_pad)),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(cell_gap),
                            border: UiRect::bottom(Val::Px(1.0_f32)),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                        BorderColor::all(Color::NONE),
                        DvHeaderCellVisual,
                    ))
                    .with_children(|hdr| {
                        // Select-page checkbox button
                        let sp_e = hdr
                            .spawn((
                                Node {
                                    width: Val::Px(24.0_f32),
                                    height: Val::Px(if macos { header_h - 1.0 } else { 24.0 }),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                CoreButton,
                                Hovered::default(),
                                TabIndex(0),
                                FocusRing::inset(),
                                ax_checkbox("Select page", page_all_selected),
                                DvSelectPageBtn(view_id),
                            ))
                            .with_children(|slot| {
                                spawn_check_box(slot, page_all_selected, checkbox_px);
                            })
                            .id();
                        if focused_key.as_ref() == Some(&DvFocusKey::SelectPage(view_id)) {
                            restored_focus = Some(sp_e);
                        }

                        for col in &state.columns {
                            let sort_dir = state
                                .list
                                .sort
                                .iter()
                                .find(|(c, _)| *c == col.id)
                                .map(|(_, d)| *d);
                            let sort_ax_label = match sort_dir {
                                Some(Dir::Asc) => format!("Sort by {} (ascending)", col.label),
                                Some(Dir::Desc) => format!("Sort by {} (descending)", col.label),
                                None => format!("Sort by {}", col.label),
                            };
                            let sh_e = hdr
                                .spawn((
                                    Node {
                                        flex_grow: col.weight,
                                        flex_basis: Val::Px(0.0_f32),
                                        min_height: Val::Px(if macos { header_h - 1.0 } else { 28.0 }),
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        justify_content: if col.right_align {
                                            JustifyContent::FlexEnd
                                        } else {
                                            JustifyContent::FlexStart
                                        },
                                        column_gap: Val::Px(if macos { mac::TIGHT } else { 5.0 }),
                                        ..default()
                                    },
                                    CoreButton,
                                    Hovered::default(),
                                    TabIndex(0),
                                    FocusRing::inset(),
                                    ax_button(sort_ax_label),
                                    DvSortHeaderBtn {
                                        view: view_id,
                                        col: col.id,
                                    },
                                ))
                                .with_children(|hcell| {
                                    hcell.spawn((
                                        Text::new(col.label.clone()),
                                        TextFont::default(),
                                        TextColor::WHITE,
                                        TextRole {
                                            size: TextSizeRole::Caption,
                                            color: if sort_dir.is_some() {
                                                TokenColor::Accent
                                            } else {
                                                TokenColor::TextDim
                                            },
                                            font: FontRole::Semibold,
                                        },
                                    ));
                                    if let Some(dir) = sort_dir {
                                        hcell.spawn(icon_node(
                                            match dir {
                                                Dir::Asc => Icon::CaretUp,
                                                Dir::Desc => Icon::CaretDown,
                                            },
                                            12.0_f32,
                                            TokenColor::Accent,
                                        ));
                                    }
                                })
                                .id();
                            if focused_key.as_ref()
                                == Some(&DvFocusKey::SortHeader(view_id, col.id))
                            {
                                restored_focus = Some(sh_e);
                            }
                        }
                    });

                // Body content by mode
                match &state.mode {
                    DataViewMode::Loading => {
                        for idx in 0..8 {
                            table
                                .spawn((
                                    Node {
                                        width: Val::Percent(100.0_f32),
                                        height: Val::Px(row_h),
                                        padding: UiRect::horizontal(Val::Px(table_pad)),
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(cell_gap),
                                        border: UiRect::bottom(Val::Px(1.0_f32)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::NONE),
                                    BorderColor::all(Color::NONE),
                                    DvRowVisual {
                                        selected: false,
                                        striped: idx % 2 == 1,
                                    },
                                ))
                                .with_children(|r| {
                                    r.spawn(Node {
                                        width: Val::Px(24.0_f32),
                                        ..default()
                                    });
                                    for (c_idx, col) in state.columns.iter().enumerate() {
                                        let pct = 45.0_f32 + ((idx * 17 + c_idx * 23) % 40) as f32;
                                        r.spawn(Node {
                                            flex_grow: col.weight,
                                            flex_basis: Val::Px(0.0_f32),
                                            ..default()
                                        })
                                        .with_children(|cell| {
                                            cell.spawn((
                                                Node {
                                                    width: Val::Percent(pct),
                                                    height: Val::Px(11.0_f32),
                                                    border_radius: BorderRadius::all(Val::Px(
                                                        4.0_f32,
                                                    )),
                                                    ..default()
                                                },
                                                BackgroundColor(Color::NONE),
                                                DvSkeletonBar,
                                            ));
                                        });
                                    }
                                });
                        }
                    }
                    DataViewMode::Error(msg) => {
                        table
                            .spawn(Node {
                                width: Val::Percent(100.0_f32),
                                padding: UiRect::all(Val::Px(32.0_f32)),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(12.0_f32),
                                ..default()
                            })
                            .with_children(|err| {
                                UiEmptyState::new(
                                    Icon::NetworkSlash,
                                    "Could not load rows",
                                    msg.clone(),
                                )
                                .spawn_in(err);
                                let retry = UiButton::primary("Retry")
                                    .icon(Icon::Refresh)
                                    .spawn_in(err);
                                err.commands().entity(retry).insert(DvRetryBtn(view_id));
                            });
                    }
                    DataViewMode::Empty => {
                        table
                            .spawn(Node {
                                width: Val::Percent(100.0_f32),
                                padding: UiRect::all(Val::Px(32.0_f32)),
                                ..default()
                            })
                            .with_children(|emp| {
                                UiEmptyState::new(
                                    Icon::Search,
                                    state.empty_title.clone(),
                                    state.empty_body.clone(),
                                )
                                .spawn_in(emp);
                            });
                    }
                    DataViewMode::Ready if slice.is_empty() => {
                        table
                            .spawn(Node {
                                width: Val::Percent(100.0_f32),
                                padding: UiRect::all(Val::Px(32.0_f32)),
                                ..default()
                            })
                            .with_children(|emp| {
                                UiEmptyState::new(
                                    Icon::Search,
                                    state.empty_title.clone(),
                                    state.empty_body.clone(),
                                )
                                .spawn_in(emp);
                            });
                    }
                    DataViewMode::Ready => {
                        for (pos_in_page, view_pos) in slice.range.clone().enumerate() {
                            let row_idx = computed.order[view_pos];
                            let row_data = &state.rows[row_idx];
                            let selected = state.list.selection.is_selected(&row_data.key);

                            table
                                .spawn((
                                    Node {
                                        width: Val::Percent(100.0_f32),
                                        min_height: Val::Px(row_h),
                                        padding: UiRect::horizontal(Val::Px(table_pad)),
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(cell_gap),
                                        border: UiRect::bottom(Val::Px(1.0_f32)),
                                        ..default()
                                    },
                                    Hovered::default(),
                                    BackgroundColor(Color::NONE),
                                    BorderColor::all(Color::NONE),
                                    DvRowVisual {
                                        selected,
                                        striped: pos_in_page % 2 == 1,
                                    },
                                ))
                                .with_children(|r| {
                                    // Row selection checkbox
                                    let rc_e = r
                                        .spawn((
                                            Node {
                                                width: Val::Px(24.0_f32),
                                                height: Val::Px(if macos { row_h - 1.0 } else { 24.0 }),
                                                justify_content: JustifyContent::Center,
                                                align_items: AlignItems::Center,
                                                ..default()
                                            },
                                            CoreButton,
                                            Hovered::default(),
                                            TabIndex(0),
                                            FocusRing::inset(),
                                            ax_checkbox(
                                                format!("Select {}", row_data.key),
                                                selected,
                                            ),
                                            DvRowCheckBtn {
                                                view: view_id,
                                                key: row_data.key.clone(),
                                            },
                                        ))
                                        .with_children(|slot| {
                                            spawn_check_box(slot, selected, checkbox_px);
                                        })
                                        .id();
                                    if focused_key.as_ref()
                                        == Some(&DvFocusKey::RowCheck(
                                            view_id,
                                            row_data.key.clone(),
                                        ))
                                    {
                                        restored_focus = Some(rc_e);
                                    }

                                    // Clickable row cells container
                                    let rb_e = r
                                        .spawn((
                                            Node {
                                                flex_grow: 1.0_f32,
                                                flex_direction: FlexDirection::Row,
                                                align_items: AlignItems::Center,
                                                column_gap: Val::Px(cell_gap),
                                                min_height: Val::Px(row_h - if macos { 1.0 } else { 4.0 }),
                                                ..default()
                                            },
                                            CoreButton,
                                            Hovered::default(),
                                            TabIndex(0),
                                            FocusRing::inset(),
                                            ax_button(format!("Open {}", row_data.key)),
                                            DvRowBodyBtn {
                                                view: view_id,
                                                key: row_data.key.clone(),
                                            },
                                        ))
                                        .with_children(|cells| {
                                        for (col_idx, col) in state.columns.iter().enumerate() {
                                            let text = row_data
                                                .cells
                                                .get(col_idx)
                                                .cloned()
                                                .unwrap_or_default();
                                            cells
                                                .spawn(Node {
                                                    flex_grow: col.weight,
                                                    flex_basis: Val::Px(0.0_f32),
                                                    flex_direction: FlexDirection::Row,
                                                    align_items: AlignItems::Center,
                                                    justify_content: if col.right_align {
                                                        JustifyContent::FlexEnd
                                                    } else {
                                                        JustifyContent::FlexStart
                                                    },
                                                    overflow: Overflow::clip(),
                                                    ..default()
                                                })
                                                .with_children(|cell| {
                                                    if col.status_badge {
                                                        let st = Status::from_word(&text);
                                                        let tone = match st.color_role() {
                                                            bevy_ui_core::status::ColorRole::Done => ChipKind::Good,
                                                            bevy_ui_core::status::ColorRole::Working => ChipKind::Warn,
                                                            bevy_ui_core::status::ColorRole::Blocked => ChipKind::Danger,
                                                            bevy_ui_core::status::ColorRole::Idle => ChipKind::Neutral,
                                                        };
                                                        UiChip::new(tone, st.label())
                                                            .dot()
                                                            .spawn_in(cell);
                                                    } else {
                                                        cell.spawn((
                                                            Text::new(text),
                                                            TextFont::default(),
                                                            TextColor::WHITE,
                                                            TextRole {
                                                                size: if state.density
                                                                    == DataViewDensity::Compact
                                                                {
                                                                    TextSizeRole::Caption
                                                                } else {
                                                                    TextSizeRole::Body
                                                                },
                                                                color: if col_idx == 0 {
                                                                    TokenColor::Text
                                                                } else {
                                                                    TokenColor::TextDim
                                                                },
                                                                font: if col.mono {
                                                                    FontRole::Mono
                                                                } else if col_idx == 0 {
                                                                    FontRole::Semibold
                                                                } else {
                                                                    FontRole::Ui
                                                                },
                                                            },
                                                        ));
                                                    }
                                                });
                                        }
                                    })
                                    .id();
                                    if focused_key.as_ref()
                                        == Some(&DvFocusKey::RowBody(view_id, row_data.key.clone()))
                                    {
                                        restored_focus = Some(rb_e);
                                    }
                                });
                        }
                    }
                }
            });
        }

        // 4. Rebuild pagination footer
        for (slot_e, slot, children) in &footer_slots {
            if slot.0 != view_id {
                continue;
            }
            despawn_children(&mut commands, children);
            commands.entity(slot_e).with_children(|foot| {
                let label = match &state.mode {
                    DataViewMode::Ready => {
                        format!("{}  ·  Density: {}", slice.label(), state.density.label())
                    }
                    DataViewMode::Loading => {
                        format!("Loading…  ·  Density: {}", state.density.label())
                    }
                    DataViewMode::Empty => {
                        format!("No items  ·  Density: {}", state.density.label())
                    }
                    DataViewMode::Error(_) => {
                        format!("Load error  ·  Density: {}", state.density.label())
                    }
                };
                foot.spawn((
                    Text::new(label),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::caption(),
                ));

                foot.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0_f32),
                    ..default()
                })
                .with_children(|pager| {
                    let size_btn = UiButton::ghost(format!("{} / page", state.list.page_size))
                        .size(ControlSize::Small)
                        .spawn_in(pager);
                    pager
                        .commands()
                        .entity(size_btn)
                        .insert(DvPageSizeBtn(view_id));

                    let prev = UiButton::secondary("Prev")
                        .icon(Icon::CaretLeft)
                        .size(ControlSize::Small)
                        .disabled(!slice.has_prev() || state.mode != DataViewMode::Ready)
                        .spawn_in(pager);
                    pager.commands().entity(prev).insert(DvPageBtn {
                        view: view_id,
                        delta: -1,
                    });

                    pager.spawn((
                        Text::new(slice.page_label()),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::caption(),
                    ));

                    let next = UiButton::secondary("Next")
                        .icon(Icon::CaretRight)
                        .size(ControlSize::Small)
                        .disabled(!slice.has_next() || state.mode != DataViewMode::Ready)
                        .spawn_in(pager);
                    pager.commands().entity(next).insert(DvPageBtn {
                        view: view_id,
                        delta: 1,
                    });
                });
            });
        }

        if let Some(new_focus) = restored_focus {
            focus.set(new_focus);
        }
    }
}

fn despawn_children(commands: &mut Commands, children: Option<&Children>) {
    if let Some(ch) = children {
        for child in ch.iter() {
            commands.entity(child).despawn();
        }
    }
}

fn spawn_check_box(parent: &mut ChildSpawnerCommands, checked: bool, size: f32) {
    parent.spawn((
        Node {
            width: Val::Px(size),
            height: Val::Px(size),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.5_f32)),
            border_radius: BorderRadius::all(Val::Px(4.0_f32)),
            ..default()
        },
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
        DvCheckVisual { checked },
        children![icon_node(
            Icon::Check,
            11.0_f32,
            if checked {
                TokenColor::OnAccent
            } else {
                TokenColor::TextDim
            },
        )],
    ));
}

type DvRowQuery<'a> = (
    Ref<'a, DvRowVisual>,
    Ref<'a, Hovered>,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
);
type DvRowFilter = (
    Without<DvHeaderCellVisual>,
    Without<DvCheckVisual>,
    Without<DvSkeletonBar>,
);
type DvHeaderFilter = (
    Without<DvRowVisual>,
    Without<DvCheckVisual>,
    Without<DvSkeletonBar>,
);
type DvCheckQuery<'a> = (
    Ref<'a, DvCheckVisual>,
    &'a mut Node,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    Option<&'a Children>,
);
type DvCheckFilter = (
    Without<DvRowVisual>,
    Without<DvHeaderCellVisual>,
    Without<DvSkeletonBar>,
);
type DvSkeletonFilter = (
    Without<DvRowVisual>,
    Without<DvHeaderCellVisual>,
    Without<DvCheckVisual>,
);

fn sync_dv_row_visuals(theme: Res<UiTheme>, mut rows: Query<DvRowQuery<'_>, DvRowFilter>) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    let dark = t.scheme != bevy_ui_core::tokens::Scheme::Light;
    let mac = t.is_macos_family();
    let sep = if mac {
        // Authentic AppKit NSTableView: no horizontal gridlines between alternating rows.
        Color::NONE
    } else {
        rgb(lerp_rgb(t.card, t.line, 0.55_f32))
    };
    let stripe_fill = if mac {
        if dark {
            Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.035_f32)
        } else {
            Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.032_f32)
        }
    } else {
        rgb(lerp_rgb(t.card, t.dune, 0.35_f32))
    };
    for (row, hovered, mut bg, mut border) in &mut rows {
        if !theme_changed && !row.is_changed() && !hovered.is_changed() {
            continue;
        }
        *border = BorderColor::all(sep);
        bg.0 = if row.selected {
            rgb(lerp_rgb(
                t.card,
                t.accent,
                if mac { 0.24_f32 } else { 0.16_f32 },
            ))
        } else if hovered.get() {
            rgb(t.hover)
        } else if row.striped {
            stripe_fill
        } else {
            Color::NONE
        };
    }
}

fn sync_dv_header_visuals(
    theme: Res<UiTheme>,
    mut hdrs: Query<
        (
            Ref<DvHeaderCellVisual>,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        DvHeaderFilter,
    >,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    for (hdr, mut bg, mut border) in &mut hdrs {
        if !theme_changed && !hdr.is_changed() {
            continue;
        }
        bg.0 = rgb(t.dune);
        *border = BorderColor::all(rgb(t.line));
    }
}

fn sync_dv_check_visuals(
    theme: Res<UiTheme>,
    mut boxes: Query<DvCheckQuery<'_>, DvCheckFilter>,
    mut icons: Query<&mut Visibility>,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    let r = if t.gnome_flat {
        5.0_f32
    } else if t.windows_fluent {
        3.0_f32
    } else {
        4.0_f32
    };
    let rad = BorderRadius::all(Val::Px(r));
    for (cb, mut node, mut bg, mut border, children) in &mut boxes {
        if !theme_changed && !cb.is_changed() {
            continue;
        }
        if node.border_radius != rad {
            node.border_radius = rad;
        }
        let dark = t.scheme != bevy_ui_core::tokens::Scheme::Light;
        if cb.checked {
            bg.0 = rgb(t.accent);
            *border = BorderColor::all(rgb(t.accent));
        } else if t.is_macos_family() {
            bg.0 = if dark {
                Color::srgb_u8(0x2c, 0x2c, 0x30)
            } else {
                Color::WHITE
            };
            *border = BorderColor::all(if dark {
                Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.22_f32)
            } else {
                Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.24_f32)
            });
        } else {
            bg.0 = Color::NONE;
            *border = BorderColor::all(if t.windows_fluent {
                rgb(windows_control_edge(t))
            } else {
                rgb(t.line)
            });
        }
        if let Some(ch) = children {
            for c in ch.iter() {
                if let Ok(mut vis) = icons.get_mut(c) {
                    *vis = if cb.checked {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    };
                }
            }
        }
    }
}

fn sync_dv_skeleton_visuals(
    theme: Res<UiTheme>,
    mut bars: Query<(Ref<DvSkeletonBar>, &mut BackgroundColor), DvSkeletonFilter>,
) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    let fill = rgb(fg_wash(t, t.card, 0.10_f32));
    for (bar, mut bg) in &mut bars {
        if !theme_changed && !bar.is_changed() {
            continue;
        }
        bg.0 = fill;
    }
}
