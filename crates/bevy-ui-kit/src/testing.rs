//! Headless Bevy 0.18 ECS UI test harness for deterministic widget, layout, contrast, and a11y tests.

use accesskit::Role;
use bevy::MinimalPlugins;
use bevy::a11y::{AccessibilityNode, ActionRequest};
use bevy::asset::AssetPlugin;
use bevy::input::InputPlugin;
use bevy::input_focus::{InputDispatchPlugin, InputFocus, InputFocusVisible};
use bevy::prelude::*;
use bevy::text::Font;
use bevy::ui_widgets::{Activate, UiWidgetsPlugins};

use crate::BevyUiKitPlugin;
use crate::theme::UiTheme;

/// Minimal headless Bevy app configured with `BevyUiKitPlugin`, fonts, focus, and AccessKit actions.
pub struct TestUiApp {
    pub app: App,
}

impl Default for TestUiApp {
    fn default() -> Self {
        Self::new()
    }
}

impl TestUiApp {
    pub fn new() -> Self {
        Self::build(false)
    }

    /// Like [`TestUiApp::new`], but the primary window exists before the first update, as it does
    /// in a real app. Window-scoped plugins (Tab navigation, key dispatch) attach in `Startup`, so
    /// tests that depend on them need the window spawned first.
    pub fn with_primary_window() -> Self {
        Self::build(true)
    }

    fn build(with_window: bool) -> Self {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            InputPlugin,
            InputDispatchPlugin,
            UiWidgetsPlugins,
            BevyUiKitPlugin,
        ))
        .init_asset::<Font>()
        .init_asset::<Image>();
        if with_window {
            app.world_mut()
                .spawn((bevy::window::Window::default(), bevy::window::PrimaryWindow));
        }
        app.update();
        Self { app }
    }

    pub fn world(&self) -> &World {
        self.app.world()
    }

    pub fn world_mut(&mut self) -> &mut World {
        self.app.world_mut()
    }

    pub fn tick(&mut self) {
        self.app.update();
    }

    pub fn tick_n(&mut self, n: usize) {
        for _ in 0..n {
            self.app.update();
        }
    }

    pub fn set_theme(&mut self, theme: UiTheme) {
        self.app.world_mut().insert_resource(theme);
        self.tick();
    }

    /// Spawn a UI subtree using `ChildSpawnerCommands` (matching normal Bevy systems) and flush.
    pub fn spawn_ui<R>(&mut self, build: impl FnOnce(&mut ChildSpawnerCommands) -> R) -> R {
        let mut out = None;
        {
            let mut cmds = self.app.world_mut().commands();
            cmds.spawn(Node::default()).with_children(|p| {
                out = Some(build(p));
            });
        }
        self.app.world_mut().flush();
        self.tick();
        out.expect("build closure runs synchronously")
    }

    /// Trigger an `Activate` event directly on `entity` and run one frame.
    pub fn activate(&mut self, entity: Entity) {
        self.app.world_mut().trigger(Activate { entity });
        self.tick();
    }

    /// Send an AccessKit `ActionRequest` (simulating VoiceOver / Orca / Narrator) and run two frames.
    pub fn send_a11y_action(&mut self, entity: Entity, action: accesskit::Action) {
        self.app
            .world_mut()
            .write_message(ActionRequest(accesskit::ActionRequest {
                action,
                target: accesskit::NodeId(entity.to_bits()),
                data: None,
            }));
        self.tick_n(2);
    }

    /// Set keyboard focus visibly on `entity` and tick.
    pub fn focus(&mut self, entity: Entity) {
        self.app
            .world_mut()
            .resource_mut::<InputFocus>()
            .set(entity);
        self.app.world_mut().resource_mut::<InputFocusVisible>().0 = true;
        self.tick();
    }

    /// Collect all `(Entity, Role, label)` AccessibilityNodes currently in the world.
    pub fn a11y_nodes(&mut self) -> Vec<(Entity, Role, String)> {
        let mut q = self.app.world_mut().query::<(Entity, &AccessibilityNode)>();
        q.iter(self.app.world())
            .map(|(e, n)| (e, n.role(), n.label().unwrap_or("").to_string()))
            .collect()
    }

    /// Find the first entity whose AccessibilityNode matches `role` and `label`.
    pub fn find_a11y(&mut self, role: Role, label: &str) -> Option<Entity> {
        self.a11y_nodes()
            .into_iter()
            .find(|(_, r, l)| *r == role && l == label)
            .map(|(e, _, _)| e)
    }
}
