//! Interface zoom: Cmd or Ctrl with plus, minus and 0, Cmd or Ctrl with the mouse wheel, and the trackpad pinch.
//!
//! Zoom is a setting of the look (`LookSettings::zoom`), so it is saved with the other appearance choices and an app can set it from
//! its own menu by writing `UiSettings`. This module is the input side: it turns keys, the wheel and the pinch into changes of that
//! setting, and tells the app when it changed ([`ZoomChanged`]) so a view that has its own pixel grid (a terminal, a canvas) can
//! resize itself.
//!
//! egui has a zoom of its own on the same keys (`zoom_with_keyboard`); it works by changing the context's zoom factor, which fights
//! the plugin's scale factor, so the plugin turns it off.

use bevy::input::gestures::PinchGesture;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy_ui_core::look::{clamp_zoom, zoom_in, zoom_out};

/// Sent when the zoom changed, with the new factor (1.0 is no zoom).
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct ZoomChanged(pub f32);

/// What a key press asks of the zoom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomAction {
    In,
    Out,
    Reset,
}

/// The zoom a key asks for: plus (the `=` key too, since plus is shifted on most layouts) and numpad plus zoom in, minus zooms out, and 0
/// resets. Only with the platform's modifier held (`modifier`: Cmd on macOS, Ctrl elsewhere).
pub fn key_action(modifier: bool, key: KeyCode) -> Option<ZoomAction> {
    if !modifier {
        return None;
    }
    match key {
        KeyCode::Equal | KeyCode::NumpadAdd => Some(ZoomAction::In),
        KeyCode::Minus | KeyCode::NumpadSubtract => Some(ZoomAction::Out),
        KeyCode::Digit0 | KeyCode::Numpad0 => Some(ZoomAction::Reset),
        _ => None,
    }
}

/// The zoom after `action`.
pub fn apply(zoom: f32, action: ZoomAction) -> f32 {
    match action {
        ZoomAction::In => zoom_in(zoom),
        ZoomAction::Out => zoom_out(zoom),
        ZoomAction::Reset => 1.0,
    }
}

/// The zoom after a pinch of `delta` (a fraction: 0.1 is ten percent bigger): continuous, so it stays where the fingers left it.
pub fn pinch(zoom: f32, delta: f32) -> f32 {
    clamp_zoom(zoom * (1.0 + delta))
}

/// The zoom after `lines` of mouse wheel with the modifier held (up is bigger): one notch is five percent.
pub fn wheel(zoom: f32, lines: f32) -> f32 {
    clamp_zoom(zoom * (lines * 0.05).exp())
}

/// Whether the input systems run (`BevyUiPlugin::zoom_keys`).
#[derive(Resource, Clone, Copy, Debug)]
pub struct ZoomInput(pub bool);

/// Read the keys, the wheel and the pinch, and write the result into the settings.
pub(crate) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel_events: MessageReader<MouseWheel>,
    mut pinches: MessageReader<PinchGesture>,
    mut settings: ResMut<crate::UiSettings>,
    mut changed: MessageWriter<ZoomChanged>,
) {
    let modifier = if cfg!(target_os = "macos") {
        keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight])
    } else {
        keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
    };
    let before = settings.0.zoom;
    let mut z = clamp_zoom(before);
    for key in keys.get_just_pressed() {
        if let Some(a) = key_action(modifier, *key) {
            z = apply(z, a);
        }
    }
    for w in wheel_events.read() {
        if modifier && w.y != 0.0 {
            // A pixel-unit wheel (a trackpad) sends many small values; a line-unit one sends whole notches.
            let lines = match w.unit {
                bevy::input::mouse::MouseScrollUnit::Line => w.y,
                bevy::input::mouse::MouseScrollUnit::Pixel => w.y / 24.0,
            };
            z = wheel(z, lines);
        }
    }
    for p in pinches.read() {
        z = pinch(z, p.0);
    }
    if (z - before).abs() > f32::EPSILON {
        settings.0.zoom = z;
        changed.write(ZoomChanged(z));
    }
}

/// Put the zoom on the primary egui context. The window's own DPI scale is applied by bevy_egui on top, so a zoom of 1.25 on a 2x display
/// is 2.5 device pixels per point.
pub(crate) fn apply_to_context(
    current: Res<crate::CurrentLook>,
    mut contexts: Query<&mut bevy_egui::EguiContextSettings, With<bevy_egui::PrimaryEguiContext>>,
) {
    for mut s in &mut contexts {
        if (s.scale_factor - current.look.zoom).abs() > 1e-4 {
            s.scale_factor = current.look.zoom;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_core::look::{ZOOM_MAX, ZOOM_MIN};

    #[test]
    fn the_modifier_is_required_and_each_key_asks_for_one_thing() {
        assert_eq!(
            key_action(false, KeyCode::Equal),
            None,
            "no modifier, no zoom"
        );
        assert_eq!(key_action(true, KeyCode::Equal), Some(ZoomAction::In));
        assert_eq!(key_action(true, KeyCode::NumpadAdd), Some(ZoomAction::In));
        assert_eq!(key_action(true, KeyCode::Minus), Some(ZoomAction::Out));
        assert_eq!(
            key_action(true, KeyCode::NumpadSubtract),
            Some(ZoomAction::Out)
        );
        assert_eq!(key_action(true, KeyCode::Digit0), Some(ZoomAction::Reset));
        assert_eq!(key_action(true, KeyCode::KeyA), None);
    }

    #[test]
    fn keys_step_the_levels_and_reset_goes_home() {
        let mut z = 1.0;
        z = apply(z, ZoomAction::In);
        z = apply(z, ZoomAction::In);
        assert_eq!(z, 1.25);
        assert_eq!(apply(z, ZoomAction::Out), 1.1);
        assert_eq!(apply(z, ZoomAction::Reset), 1.0);
    }

    #[test]
    fn a_pinch_and_the_wheel_are_continuous_and_held_to_the_range() {
        assert_eq!(pinch(1.0, 0.1), 1.1);
        assert_eq!(pinch(1.0, -0.5), 0.5);
        assert_eq!(pinch(2.9, 0.5), ZOOM_MAX);
        assert_eq!(pinch(0.6, -0.9), ZOOM_MIN);
        assert!(wheel(1.0, 1.0) > 1.0 && wheel(1.0, -1.0) < 1.0);
        assert_eq!(wheel(1.0, 0.0), 1.0);
        // Ten notches up is about 65 percent bigger, not a jump to the top.
        let z = (0..10).fold(1.0, |z, _| wheel(z, 1.0));
        assert!((1.5..=1.8).contains(&z), "{z}");
    }

    #[test]
    fn the_systems_change_the_setting_and_say_so() {
        let mut app = App::new();
        app.add_message::<ZoomChanged>()
            .add_message::<MouseWheel>()
            .add_message::<PinchGesture>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(crate::UiSettings(Default::default()))
            .add_systems(Update, input);
        let key = if cfg!(target_os = "macos") {
            KeyCode::SuperLeft
        } else {
            KeyCode::ControlLeft
        };
        {
            let mut k = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            k.press(key);
            k.press(KeyCode::Equal);
        }
        app.update();
        assert_eq!(app.world().resource::<crate::UiSettings>().0.zoom, 1.1);
        let msgs: Vec<ZoomChanged> = app
            .world_mut()
            .resource_mut::<Messages<ZoomChanged>>()
            .drain()
            .collect();
        assert_eq!(msgs, vec![ZoomChanged(1.1)]);
        // Nothing pressed this frame: nothing changes and nothing is sent.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear_just_pressed(KeyCode::Equal);
        app.update();
        assert_eq!(app.world().resource::<crate::UiSettings>().0.zoom, 1.1);
        assert!(
            app.world_mut()
                .resource_mut::<Messages<ZoomChanged>>()
                .drain()
                .next()
                .is_none()
        );
    }
}
