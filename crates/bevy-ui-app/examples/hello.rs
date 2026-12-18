//! The smallest native Bevy 0.18 UI app: a window that follows the OS skin, theme, accent, and zoom.
//!
//! `cargo run -p bevy-ui-app --example hello`

use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ValueChange};
use bevy_ui_app::kit::button::UiButton;
use bevy_ui_app::kit::theme::{SurfaceKind, TextRole, surface_node};
use bevy_ui_app::kit::toggle::UiToggle;
use bevy_ui_app::{BevyUiPlugin, BevyUiStartup, UiShell};

#[derive(Resource, Default)]
struct HelloState {
    clicks: u32,
    notifications: bool,
}

#[derive(Component)]
struct ClickReadout;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin("Hello")))
        .add_plugins(BevyUiPlugin::new("hello").title(Some("Hello")))
        .init_resource::<HelloState>()
        .add_systems(Startup, setup.after(BevyUiStartup))
        .run();
}

fn setup(mut commands: Commands, shell: Res<UiShell>) {
    commands.entity(shell.content).with_children(|root| {
        root.spawn(Node {
            width: Val::Percent(100.0_f32),
            height: Val::Percent(100.0_f32),
            padding: UiRect::all(Val::Px(32.0_f32)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|center| {
            center
                .spawn(surface_node(
                    SurfaceKind::Card,
                    Node {
                        width: Val::Px(420.0_f32),
                        padding: UiRect::all(Val::Px(24.0_f32)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(14.0_f32),
                        border: UiRect::all(Val::Px(1.0_f32)),
                        ..default()
                    },
                ))
                .with_children(|card| {
                    card.spawn((
                        Text::new("Hello, bevy-ui"),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::heading(),
                    ));
                    card.spawn((
                        ClickReadout,
                        Text::new(
                            "Native Bevy 0.18 ECS widgets with OS-native themes and AccessKit.",
                        ),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::muted(),
                    ));

                    let btn = UiButton::primary("Click me").spawn_in(card);
                    card.commands().entity(btn).observe(
                        |_: On<Activate>,
                         mut st: ResMut<HelloState>,
                         mut q: Query<&mut Text, With<ClickReadout>>| {
                            st.clicks += 1;
                            if let Ok(mut txt) = q.single_mut() {
                                txt.0 = format!("Clicked {} time(s).", st.clicks);
                            }
                        },
                    );

                    let sw = UiToggle::switch("Notifications", false).spawn_in(card);
                    card.commands().entity(sw).observe(
                        |ev: On<ValueChange<bool>>, mut st: ResMut<HelloState>| {
                            st.notifications = ev.value;
                        },
                    );
                });
        });
    });
}
