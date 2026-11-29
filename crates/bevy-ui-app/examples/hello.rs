//! The smallest app: one window, the OS's look, a button and a switch.
//!
//! `cargo run -p bevy-ui-app --example hello`

use bevy::prelude::*;
use bevy_ui_app::kit::button::{Button, Kind};
use bevy_ui_app::kit::toggle::{Toggle, ToggleKind};
use bevy_ui_app::{BevyUiPlugin, BevyUiSet, UiContext, UiPass, egui};

#[derive(Resource, Default)]
struct State {
    clicks: u32,
    on: bool,
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin("Hello")))
        .add_plugins(BevyUiPlugin::new("hello"))
        .init_resource::<State>()
        .add_systems(UiPass, ui.after(BevyUiSet))
        .run();
}

fn ui(mut ui: UiContext, mut state: ResMut<State>) {
    let Some(cx) = ui.get() else { return };
    let (t, m) = (cx.tokens, cx.motion);
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(bevy_ui_app::kit::pane::rgb(t.app_bg))
                .inner_margin(24),
        )
        .show(cx.ctx, |ui| {
            ui.heading("Hello");
            ui.add_space(12.0);
            if Button::new(Kind::Primary, "Click me")
                .show(ui, t, m)
                .clicked()
            {
                state.clicks += 1;
            }
            ui.label(format!("Clicked {} times", state.clicks));
            ui.add_space(12.0);
            if Toggle::new(ToggleKind::Switch, state.on, "Notifications")
                .show(ui, t, m)
                .clicked()
            {
                state.on = !state.on;
            }
        });
}
