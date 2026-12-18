//! bevy-ui-app: native Bevy 0.18 desktop UI plugin with live OS theme/accent following, user JSON
//! themes with hot reload, persistent window/sidebar state, native OS chrome, and AccessKit support.

pub mod appearance;
pub mod chrome;
#[cfg(feature = "dialogs")]
pub mod dialogs;
pub mod fonts;
pub mod knobs;
pub mod layout;
pub use layout::UiLayout;
pub mod os;
pub mod themes;
pub mod window_state;
pub mod zoom;
pub use zoom::{ZoomAction, ZoomChanged};

pub use bevy_ui_core as core;
pub use bevy_ui_kit as kit;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use bevy::input_focus::InputDispatchPlugin;
use bevy::input_focus::tab_navigation::TabNavigationPlugin;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::Font;
use bevy::ui_widgets::UiWidgetsPlugins;
use bevy::window::{
    CursorIcon, PrimaryWindow, SystemCursorIcon, WindowFocused, WindowTheme, WindowThemeChanged,
};

use bevy_ui_core::look::{Look, LookSettings, SystemPrefs};
use bevy_ui_core::skin::Skin;
use bevy_ui_core::usertheme::ThemeSet;
use bevy_ui_kit::BevyUiKitPlugin;
use bevy_ui_kit::theme::{BgRole, TokenColor, UiFonts, UiTheme};

pub use chrome::{ChromeAction, ChromeMode};

/// The plugin. Build it with [`BevyUiPlugin::new`] and the builder methods.
#[derive(Clone)]
pub struct BevyUiPlugin {
    pub app: String,
    pub settings: LookSettings,
    pub chrome: ChromeMode,
    pub themes_dir: Option<PathBuf>,
    pub follow_os: bool,
    pub title: Option<String>,
    pub idle_frame: Duration,
    pub zoom_keys: bool,
    pub persist: bool,
}

impl BevyUiPlugin {
    pub fn new(app: &str) -> Self {
        Self {
            app: app.to_string(),
            settings: LookSettings::default(),
            chrome: ChromeMode::Auto,
            themes_dir: None,
            follow_os: true,
            title: Some(app.to_string()),
            idle_frame: Duration::from_millis(500),
            persist: false,
            zoom_keys: true,
        }
    }

    pub fn zoom_keys(mut self, on: bool) -> Self {
        self.zoom_keys = on;
        self
    }

    pub fn persist(mut self, on: bool) -> Self {
        self.persist = on;
        self
    }

    pub fn settings(mut self, settings: LookSettings) -> Self {
        self.settings = settings;
        self
    }

    pub fn chrome(mut self, chrome: ChromeMode) -> Self {
        self.chrome = chrome;
        self
    }

    pub fn themes_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.themes_dir = Some(dir.into());
        self
    }

    pub fn follow_os(mut self, on: bool) -> Self {
        self.follow_os = on;
        self
    }

    pub fn title(mut self, title: Option<&str>) -> Self {
        self.title = title.map(str::to_string);
        self
    }
}

/// What the app wants the look to be. Mutate it at runtime to update theme, skin, zoom, or text scale.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct UiSettings(pub LookSettings);

/// The resolved look in force.
#[derive(Resource, Clone, Debug)]
pub struct CurrentLook {
    pub look: Look,
    pub revision: u64,
}

/// User themes loaded from `<config dir>/<app>/themes/*.json`.
#[derive(Resource, Default, Clone)]
pub struct UserThemes {
    pub set: ThemeSet,
    pub warnings: Vec<(String, String)>,
    pub dir: Option<PathBuf>,
}

/// Polled OS preferences + window theme event.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct OsPrefs(pub os::OsValues, pub Option<WindowTheme>);

/// Root entity for the window's content area (below any custom title bar).
/// Apps spawn their UI as children of `UiShell::content` in `Startup` (`.after(BevyUiStartup)`).
#[derive(Resource, Clone, Copy, Debug)]
pub struct UiShell {
    pub root: Entity,
    pub content: Entity,
}

/// Startup system set in which [`BevyUiPlugin`] spawns the 2D camera, [`UiShell`], and any custom title bar.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct BevyUiStartup;

/// The state of the window's frame and queued window actions.
#[derive(Resource, Debug)]
pub struct WindowChrome {
    pub mode: ChromeMode,
    pub title: Option<String>,
    pub maximised: bool,
    pub focused: bool,
    actions: Vec<ChromeAction>,
}

impl WindowChrome {
    pub fn request(&mut self, action: ChromeAction) {
        self.actions.push(action);
    }
}

impl Default for WindowChrome {
    fn default() -> Self {
        Self {
            mode: ChromeMode::Auto,
            title: None,
            maximised: false,
            focused: true,
            actions: Vec::new(),
        }
    }
}

#[derive(Resource)]
struct Inbox {
    os: Mutex<Receiver<os::OsValues>>,
    font: Mutex<Receiver<fonts::FontReply>>,
    font_tx: Sender<fonts::FontReply>,
}

#[derive(Resource, Default)]
struct Applied {
    fonts_key: Option<(Skin, Option<u64>)>,
    fonts_asked: Option<u64>,
    reply: Option<fonts::FontReply>,
}

#[derive(Resource)]
struct Dirty(bool);

#[derive(Resource)]
struct Store(Option<PathBuf>);

#[derive(Resource)]
struct WindowStore {
    dir: Option<PathBuf>,
    saver: window_state::Saver,
    normal: (f32, f32),
    checked_monitors: bool,
}

#[derive(Resource)]
struct Watch(themes::Watcher, Timer);

/// Primary window setup for `ChromeMode::Auto`.
pub fn window_plugin(title: &str) -> WindowPlugin {
    window_plugin_for(title, ChromeMode::Auto)
}

/// `window_plugin` for a chosen [`ChromeMode`].
pub fn window_plugin_for(title: &str, chrome: ChromeMode) -> WindowPlugin {
    let mode = chrome.resolve();
    let frameless = matches!(mode, ChromeMode::Custom | ChromeMode::Unified);
    // On macOS, borderless NSWindows (`decorations: false`) lose rounded corners, shadow, and drop
    // `mouseUp` events. Keeping a titled window with a transparent full-size titlebar and hidden
    // OS buttons/title gives reliable input delivery while drawing zero native chrome so our
    // portable ECS window controls render identically across Linux, Windows, and macOS.
    let macos_titled_frameless = cfg!(target_os = "macos") && frameless;
    WindowPlugin {
        primary_window: Some(Window {
            title: title.to_string(),
            resolution: bevy::window::WindowResolution::new(
                window_state::DEFAULT_SIZE.0 as u32,
                window_state::DEFAULT_SIZE.1 as u32,
            ),
            decorations: macos_titled_frameless || !frameless,
            transparent: false,
            fullsize_content_view: macos_titled_frameless,
            titlebar_transparent: macos_titled_frameless,
            titlebar_show_title: !macos_titled_frameless && mode == ChromeMode::Native,
            titlebar_show_buttons: !macos_titled_frameless,
            resize_constraints: bevy::window::WindowResizeConstraints {
                min_width: 360.0_f32,
                min_height: 240.0_f32,
                ..default()
            },
            ..default()
        }),
        ..default()
    }
}

impl Plugin for BevyUiPlugin {
    fn build(&self, app: &mut App) {
        let dir = self
            .themes_dir
            .clone()
            .or_else(|| themes::themes_dir(&self.app));
        let mut watcher = themes::Watcher::new(dir.clone());
        let set = watcher.poll().unwrap_or_default();
        let user = UserThemes {
            set,
            warnings: watcher
                .warnings
                .iter()
                .map(|(a, b)| (a.clone(), b.clone()))
                .collect(),
            dir,
        };

        let first_os = if self.follow_os {
            os::OsPoller::real().poll(os::Deadline::after(Duration::from_millis(800)))
        } else {
            None
        }
        .unwrap_or_default();

        let (os_tx, os_rx) = channel();
        let (font_tx, font_rx) = channel();
        if self.follow_os {
            spawn_os_worker(os_tx);
        }

        let store = if self.persist {
            user.dir.as_deref().and_then(appearance::file_for)
        } else {
            None
        };
        let settings = match &store {
            Some(path) => appearance::load(path, &self.settings),
            None => self.settings.clone(),
        };
        let sys = system_prefs(&first_os, None);
        let look = Look::resolve(&settings, &sys, &user.set, Skin::host());
        let initial_knobs = knobs::look_knobs(&look);

        let window_dir = if self.persist {
            user.dir
                .as_deref()
                .and_then(Path::parent)
                .map(Path::to_path_buf)
        } else {
            None
        };
        let saved = window_dir.as_deref().map(window_state::load);
        let layout = window_dir.as_deref().map(layout::load).unwrap_or_default();
        let mut start_maximised = false;
        if let Some(state) = saved {
            let state = state.fit(&[], 1.0_f32);
            let mut q = app
                .world_mut()
                .query_filtered::<&mut Window, With<PrimaryWindow>>();
            if let Ok(mut w) = q.single_mut(app.world_mut()) {
                w.resolution.set(state.width, state.height);
                if let Some((x, y)) = state.position {
                    w.position = bevy::window::WindowPosition::At(IVec2::new(x, y));
                }
                start_maximised = state.maximised;
            }
        }

        if !app.is_plugin_added::<InputDispatchPlugin>() {
            app.add_plugins(InputDispatchPlugin);
        }
        if !app.is_plugin_added::<TabNavigationPlugin>() {
            app.add_plugins(TabNavigationPlugin);
        }
        app.add_plugins((UiWidgetsPlugins, BevyUiKitPlugin, chrome::ChromePlugin));

        let bg = look.tokens.app_bg;
        app.insert_resource(ClearColor(Color::srgb_u8(bg[0], bg[1], bg[2])))
            .insert_resource(UiTheme::from_look(look.clone(), initial_knobs))
            .insert_resource(UiScale(look.zoom))
            .insert_resource(UiSettings(settings))
            .insert_resource(Store(store))
            .insert_resource(CurrentLook { look, revision: 1 })
            .insert_resource(user)
            .insert_resource(OsPrefs(first_os, None))
            .insert_resource(WindowChrome {
                mode: self.chrome,
                title: self.title.clone(),
                maximised: start_maximised,
                ..default()
            })
            .insert_resource(WindowStore {
                saver: window_state::Saver::new(saved.unwrap_or_default()),
                normal: saved.map_or(window_state::DEFAULT_SIZE, |s| (s.width, s.height)),
                dir: window_dir.clone(),
                checked_monitors: false,
            })
            .insert_resource(Inbox {
                os: Mutex::new(os_rx),
                font: Mutex::new(font_rx),
                font_tx,
            })
            .insert_resource(Applied::default())
            .insert_resource(layout::LayoutStore {
                dir: window_dir.clone(),
                last: layout.clone(),
                observed: layout.clone(),
                changed_at: 0.0_f32,
            })
            .insert_resource(layout)
            .insert_resource(zoom::ZoomInput(self.zoom_keys))
            .add_message::<ZoomChanged>()
            .insert_resource(Dirty(true))
            .insert_resource(Watch(
                watcher,
                Timer::new(Duration::from_secs(1), TimerMode::Repeating),
            ))
            .insert_resource(bevy::winit::WinitSettings {
                focused_mode: bevy::winit::UpdateMode::reactive(self.idle_frame),
                unfocused_mode: bevy::winit::UpdateMode::reactive_low_power(self.idle_frame * 4),
            })
            .add_systems(
                Startup,
                (spawn_camera_and_shell, restore_maximised)
                    .chain()
                    .in_set(BevyUiStartup),
            )
            .add_systems(
                PostUpdate,
                normalize_window_focus_for_a11y.before(bevy::a11y::AccessibilitySystems::Update),
            )
            .add_systems(
                Update,
                (
                    zoom::input.run_if(|z: Res<zoom::ZoomInput>| z.0),
                    poll_inputs,
                    resolve_look,
                    sync_theme_and_fonts,
                    zoom::apply_to_ui_scale,
                    layout::persist,
                    save_settings,
                    track_maximised,
                    apply_chrome_actions,
                    sync_window_focus,
                    sync_cursor_icon,
                    remember_window,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                redraw_for_transitions.after(bevy_ui_kit::motion::MotionTickSet),
            );
    }
}

fn system_prefs(os: &os::OsValues, window: Option<WindowTheme>) -> SystemPrefs {
    let from_window = window.map(|w| w == WindowTheme::Dark);
    let prefers_dark = if cfg!(any(target_os = "macos", target_os = "windows")) {
        from_window.or(os.prefers_dark)
    } else {
        os.prefers_dark.or(from_window)
    };
    SystemPrefs {
        prefers_dark: prefers_dark.unwrap_or(true),
        high_contrast: os.high_contrast.unwrap_or(false),
        reduced_motion: os.reduced_motion.unwrap_or(false),
        accent: os.accent,
    }
}

fn spawn_os_worker(tx: Sender<os::OsValues>) {
    let _ = std::thread::Builder::new()
        .name("bevy-ui-os".into())
        .spawn(move || {
            let mut poller = os::OsPoller::real();
            loop {
                if let Some(v) = poller.poll(os::Deadline::after(Duration::from_secs(2)))
                    && tx.send(v).is_err()
                {
                    break;
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
}

fn spawn_camera_and_shell(
    mut commands: Commands,
    chrome: Res<WindowChrome>,
    current: Res<CurrentLook>,
) {
    commands.spawn(Camera2d);

    let mode = chrome.mode.resolve();
    let title = chrome.title.clone().unwrap_or_default();
    let metrics = current.look.metrics;
    let text_scale = current.look.text_scale;
    let maximised = chrome.maximised;
    let mut content = Entity::PLACEHOLDER;

    let root = commands
        .spawn((
            Node {
                width: Val::Percent(100.0_f32),
                height: Val::Percent(100.0_f32),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor::default(),
            BgRole(TokenColor::Ground),
        ))
        .with_children(|root| {
            if mode == ChromeMode::Custom {
                chrome::spawn_custom_titlebar(root, &title, &metrics, text_scale, maximised);
            }
            content = root
                .spawn(Node {
                    width: Val::Percent(100.0_f32),
                    flex_grow: 1.0_f32,
                    min_height: Val::Px(0.0_f32),
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::clip(),
                    ..default()
                })
                .id();
        })
        .id();

    commands.insert_resource(UiShell { root, content });
}

#[allow(clippy::too_many_arguments)]
fn poll_inputs(
    time: Res<Time<Real>>,
    inbox: Res<Inbox>,
    mut os_prefs: ResMut<OsPrefs>,
    mut watch: ResMut<Watch>,
    mut user: ResMut<UserThemes>,
    mut dirty: ResMut<Dirty>,
    mut applied: ResMut<Applied>,
    settings: Res<UiSettings>,
    mut theme_events: MessageReader<WindowThemeChanged>,
) {
    if let Ok(rx) = inbox.os.lock() {
        while let Ok(v) = rx.try_recv() {
            if os_prefs.0 != v {
                os_prefs.0 = v;
                dirty.0 = true;
            }
        }
    }
    if let Ok(rx) = inbox.font.lock() {
        while let Ok(r) = rx.try_recv() {
            applied.reply = Some(r);
            applied.fonts_key = None;
        }
    }
    for e in theme_events.read() {
        os_prefs.1 = Some(e.theme);
        dirty.0 = true;
    }
    if settings.is_changed() {
        dirty.0 = true;
    }
    if watch.1.tick(time.delta()).just_finished()
        && let Some(set) = watch.0.poll()
    {
        user.warnings = watch
            .0
            .warnings
            .iter()
            .map(|(a, b)| (a.clone(), b.clone()))
            .collect();
        user.set = set;
        dirty.0 = true;
    }
}

fn resolve_look(
    settings: Res<UiSettings>,
    os_prefs: Res<OsPrefs>,
    user: Res<UserThemes>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut current: ResMut<CurrentLook>,
    mut dirty: ResMut<Dirty>,
    mut clear: ResMut<ClearColor>,
) {
    if !dirty.0 {
        return;
    }
    let window_theme = os_prefs
        .1
        .or_else(|| windows.single().ok().and_then(|w| w.window_theme));
    let sys = system_prefs(&os_prefs.0, window_theme);
    let look = Look::resolve(&settings.0, &sys, &user.set, Skin::host());
    if look != current.look {
        let t = &look.tokens;
        clear.0 = Color::srgb_u8(t.app_bg[0], t.app_bg[1], t.app_bg[2]);
        current.look = look;
        current.revision += 1;
    }
    dirty.0 = false;
}

fn sync_theme_and_fonts(
    current: Res<CurrentLook>,
    mut ui_theme: ResMut<UiTheme>,
    mut ui_fonts: ResMut<UiFonts>,
    mut applied: ResMut<Applied>,
    inbox: Res<Inbox>,
    fonts: Option<ResMut<Assets<Font>>>,
) {
    let look = &current.look;
    ui_theme.apply(look.clone(), knobs::look_knobs(look));

    let want = look
        .user
        .as_ref()
        .filter(|u| !u.fonts.is_empty())
        .map(|u| fonts::FontRequest::new(u.fonts.clone(), look.skin));
    let wanted_key = want.as_ref().map(|r| r.key);
    if let Some(req) = want {
        if applied.fonts_asked != Some(req.key) {
            applied.fonts_asked = Some(req.key);
            let tx = inbox.font_tx.clone();
            let _ = std::thread::Builder::new()
                .name("bevy-ui-fonts".into())
                .spawn(move || {
                    let _ = tx.send(fonts::resolve_on_this_machine(&req));
                });
        }
    } else {
        applied.fonts_asked = None;
    }
    let reply = applied.reply.clone().filter(|r| Some(r.key) == wanted_key);
    let target_key = Some((look.skin, reply.as_ref().map(|r| r.key)));
    if applied.fonts_key != target_key
        && let Some(mut font_assets) = fonts
    {
        *ui_fonts = match &reply {
            Some(r) => UiFonts::load_with_overrides(&mut font_assets, look.skin, &r.plan, &r.faces),
            None => UiFonts::load_bundled(&mut font_assets, look.skin),
        };
        applied.fonts_key = target_key;
    }
}

fn sync_window_focus(
    mut seen_focused: Local<bool>,
    mut events: MessageReader<WindowFocused>,
    mut active: ResMut<bevy_ui_kit::theme::UiWindowActive>,
    mut chrome: ResMut<WindowChrome>,
) {
    for ev in events.read() {
        if ev.focused {
            *seen_focused = true;
            if !active.0 {
                active.0 = true;
            }
            chrome.focused = true;
        } else if *seen_focused && active.0 {
            active.0 = false;
            chrome.focused = false;
        }
    }
}

fn sync_cursor_icon(
    mut commands: Commands,
    windows: Query<(Entity, Option<&CursorIcon>), With<PrimaryWindow>>,
    text_fields: Query<
        (&Hovered, Has<bevy::ui::InteractionDisabled>),
        With<bevy_ui_kit::field::UiTextFieldState>,
    >,
    sashes: Query<&Hovered, With<bevy_ui_kit::sidebar::SidebarResizeHandle>>,
) {
    let Ok((win_e, current)) = windows.single() else {
        return;
    };
    let want = if text_fields.iter().any(|(h, disabled)| !disabled && h.get()) {
        SystemCursorIcon::Text
    } else if sashes.iter().any(|h| h.get()) {
        SystemCursorIcon::ColResize
    } else {
        SystemCursorIcon::Default
    };
    let want_icon = CursorIcon::System(want);
    if current != Some(&want_icon) {
        commands.entity(win_e).insert(want_icon);
    }
}

fn save_settings(settings: Res<UiSettings>, store: Res<Store>) {
    if settings.is_changed()
        && !settings.is_added()
        && let Some(path) = &store.0
        && let Err(e) = appearance::save(path, &settings.0)
    {
        warn!("bevy-ui: could not save {}: {e}", path.display());
    }
}

fn redraw_for_transitions(
    active: Option<Res<bevy_ui_kit::motion::ActiveTransitions>>,
    mut redraw: MessageWriter<bevy::window::RequestRedraw>,
) {
    if active.is_some_and(|a| a.0) {
        redraw.write(bevy::window::RequestRedraw);
    }
}

fn normalize_window_focus_for_a11y(
    mut focus: ResMut<bevy::input_focus::InputFocus>,
    windows: Query<(), With<Window>>,
    a11y: Query<(), With<bevy::a11y::AccessibilityNode>>,
) {
    // Bevy 0.18's InputDispatchPlugin::set_initial_focus sets InputFocus to the primary Window
    // entity, which lacks an AccessibilityNode; bevy_winit skips publishing the entire AccessKit
    // tree whenever InputFocus points at an entity without AccessibilityNode.
    if let Some(ent) = focus.0
        && windows.contains(ent)
        && !a11y.contains(ent)
    {
        focus.0 = None;
    }
}

fn restore_maximised(
    chrome: Res<WindowChrome>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if chrome.maximised
        && let Ok(mut w) = windows.single_mut()
    {
        w.set_maximized(true);
    }
}

fn track_maximised(
    _main_thread: bevy::ecs::system::NonSendMarker,
    windows: Query<Entity, With<PrimaryWindow>>,
    mut chrome: ResMut<WindowChrome>,
) {
    let Ok(entity) = windows.single() else {
        return;
    };
    let now =
        bevy::winit::WINIT_WINDOWS.with_borrow(|w| w.get_window(entity).map(|w| w.is_maximized()));
    if let Some(now) = now
        && chrome.maximised != now
    {
        chrome.maximised = now;
    }
}

fn remember_window(
    time: Res<Time<Real>>,
    mut store: ResMut<WindowStore>,
    chrome: Res<WindowChrome>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    monitors: Query<&bevy::window::Monitor>,
) {
    let Ok(mut w) = windows.single_mut() else {
        return;
    };
    let mons: Vec<window_state::Monitor> = monitors
        .iter()
        .map(|m| window_state::Monitor {
            x: m.physical_position.x,
            y: m.physical_position.y,
            w: m.physical_width as f32,
            h: m.physical_height as f32,
        })
        .collect();
    let scale = w.resolution.scale_factor();
    let (width, height) = (w.resolution.width(), w.resolution.height());
    let position = match w.position {
        bevy::window::WindowPosition::At(p) => Some((p.x, p.y)),
        _ => None,
    };
    if !store.checked_monitors && !mons.is_empty() {
        store.checked_monitors = true;
        if let Some(p) = position {
            let probe = window_state::State {
                width,
                height,
                position: Some(p),
                maximised: false,
            };
            if probe.fit(&mons, scale).position.is_none() {
                w.position =
                    bevy::window::WindowPosition::Centered(bevy::window::MonitorSelection::Primary);
            }
        }
    }
    let Some(dir) = store.dir.clone() else {
        return;
    };
    if !chrome.maximised {
        store.normal = (width, height);
    }
    let now = window_state::State {
        width: store.normal.0,
        height: store.normal.1,
        position,
        maximised: chrome.maximised,
    };
    if let Some(write) = store.saver.tick(now, time.delta())
        && let Err(e) = window_state::save(&dir, &write)
    {
        warn!(
            "bevy-ui: could not save the window state in {}: {e}",
            dir.display()
        );
    }
}

fn apply_chrome_actions(
    mut chrome_state: ResMut<WindowChrome>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
) {
    let actions = std::mem::take(&mut chrome_state.actions);
    if actions.is_empty() {
        return;
    }
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    for a in actions {
        match a {
            ChromeAction::DragMove => window.start_drag_move(),
            ChromeAction::Resize(dir) => window.start_drag_resize(dir),
            ChromeAction::Minimise => window.set_minimized(true),
            ChromeAction::ToggleMaximise => {
                chrome_state.maximised = !chrome_state.maximised;
                window.set_maximized(chrome_state.maximised);
            }
            ChromeAction::Close => {
                exit.write(AppExit::Success);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unified_is_portable_frameless_across_all_operating_systems() {
        let plugin = window_plugin_for("Shell", ChromeMode::Unified);
        let w = plugin.primary_window.expect("primary window");
        assert_eq!(w.decorations, cfg!(target_os = "macos"));
        assert_eq!(w.fullsize_content_view, cfg!(target_os = "macos"));
        assert_eq!(w.titlebar_transparent, cfg!(target_os = "macos"));
        assert_eq!(w.titlebar_show_buttons, !cfg!(target_os = "macos"));
        assert!(!w.titlebar_show_title);
        let native = window_plugin_for("Shell", ChromeMode::Native);
        let nw = native.primary_window.expect("native window");
        assert!(nw.decorations);
        assert!(nw.titlebar_show_buttons);
    }
}
