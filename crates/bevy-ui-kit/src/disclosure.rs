//! Collapsible Disclosure section (e.g., collapsible reasoning blocks, sidebar groups, advanced settings).

use bevy::a11y::AccessibilityNode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::BorderRadius;
use bevy::ui_widgets::{Activate, Button as CoreButton, ValueChange};

use crate::a11y::ax_button;
use crate::focus::FocusRing;
use crate::icons::{EM_SMALL, Icon, UiIcon, icon_node};
use crate::theme::{FontRole, TextRole, TextSizeRole, TokenColor, UiTheme, rgb};

/// State component on a [`UiDisclosure`] root entity.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiDisclosureState {
    pub expanded: bool,
}

#[derive(Component, Clone, Copy, Debug)]
struct DisclosureHeader(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct DisclosureChevron(Entity);

#[derive(Component, Clone, Copy, Debug)]
struct DisclosureBody(Entity);

/// Collapsible section with clickable header, chevron indicator, and toggleable body container.
/// Emits [`ValueChange<bool>`] on the root entity whenever toggled.
pub struct UiDisclosure {
    pub title: String,
    pub subtitle: Option<String>,
    pub expanded: bool,
}

impl UiDisclosure {
    pub fn new(title: impl Into<String>, expanded: bool) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            expanded,
        }
    }

    pub fn subtitle(mut self, sub: impl Into<String>) -> Self {
        self.subtitle = Some(sub.into());
        self
    }

    /// Spawn the disclosure section and populate its collapsible body via `body`.
    pub fn spawn_in(
        self,
        parent: &mut ChildSpawnerCommands,
        body: impl FnOnce(&mut ChildSpawnerCommands),
    ) -> Entity {
        let mut cmd = parent.spawn((
            Node {
                width: Val::Percent(100.0_f32),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0_f32),
                ..default()
            },
            UiDisclosureState {
                expanded: self.expanded,
            },
        ));
        let root = cmd.id();
        let expanded = self.expanded;
        let title = self.title;
        let subtitle = self.subtitle;
        cmd.with_children(|p| {
            let mut ax = ax_button(&title);
            ax.set_expanded(expanded);
            p.spawn((
                DisclosureHeader(root),
                Node {
                    width: Val::Percent(100.0_f32),
                    min_height: Val::Px(28.0_f32),
                    padding: UiRect::axes(Val::Px(6.0_f32), Val::Px(4.0_f32)),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(6.0_f32),
                    border_radius: BorderRadius::all(Val::Px(6.0_f32)),
                    ..default()
                },
                CoreButton,
                Hovered::default(),
                TabIndex(0),
                FocusRing::inset(),
                ax,
                BackgroundColor::default(),
            ))
            .with_children(|hdr| {
                hdr.spawn((
                    DisclosureChevron(root),
                    icon_node(
                        if expanded {
                            Icon::CaretDown
                        } else {
                            Icon::CaretRight
                        },
                        EM_SMALL,
                        TokenColor::TextDim,
                    ),
                ));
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
                DisclosureBody(root),
                Node {
                    width: Val::Percent(100.0_f32),
                    display: if expanded {
                        Display::Flex
                    } else {
                        Display::None
                    },
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::left(Val::Px(18.0_f32)),
                    row_gap: Val::Px(6.0_f32),
                    ..default()
                },
            ))
            .with_children(body);
        });
        root
    }
}

/// Plugin toggling disclosure body visibility, chevron icon, and AccessKit `expanded` state.
pub struct DisclosurePlugin;

impl Plugin for DisclosurePlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_disclosure_header_activate)
            .add_systems(PostUpdate, sync_disclosures);
    }
}

fn on_disclosure_header_activate(
    activate: On<Activate>,
    headers: Query<&DisclosureHeader>,
    mut states: Query<&mut UiDisclosureState>,
    mut commands: Commands,
) {
    let Ok(hdr) = headers.get(activate.entity) else {
        return;
    };
    if let Ok(mut st) = states.get_mut(hdr.0) {
        st.expanded = !st.expanded;
        commands.trigger(ValueChange {
            source: hdr.0,
            value: st.expanded,
        });
    }
}

fn sync_disclosures(
    theme: Res<UiTheme>,
    states: Query<&UiDisclosureState>,
    mut headers: Query<(
        &DisclosureHeader,
        &Hovered,
        &mut BackgroundColor,
        &mut AccessibilityNode,
    )>,
    mut chevrons: Query<(&DisclosureChevron, &mut UiIcon, &mut Text)>,
    mut bodies: Query<(&DisclosureBody, &mut Node)>,
) {
    let t = theme.tokens();
    for (hdr, hovered, mut bg, mut ax) in &mut headers {
        bg.0 = if hovered.get() {
            rgb(t.hover)
        } else {
            Color::NONE
        };
        if let Ok(st) = states.get(hdr.0) {
            ax.set_expanded(st.expanded);
        }
    }
    for (chev, mut icon, mut text) in &mut chevrons {
        if let Ok(st) = states.get(chev.0) {
            let want = if st.expanded {
                Icon::CaretDown
            } else {
                Icon::CaretRight
            };
            if icon.0 != want {
                icon.0 = want;
                text.0 = want.ch().to_string();
            }
        }
    }
    for (body, mut node) in &mut bodies {
        if let Ok(st) = states.get(body.0) {
            let want = if st.expanded {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != want {
                node.display = want;
            }
        }
    }
}
