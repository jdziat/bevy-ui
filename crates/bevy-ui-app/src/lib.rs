//! bevy-ui-app: one plugin that gives a Bevy app a themable, OS-native look.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_ui_app::{BevyUiPlugin, UiContext};
//!
//! fn main() {
//!     App::new()
//!         .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin("Notes")))
//!         .add_plugins(BevyUiPlugin::new("notes"))
//!         .add_systems(bevy_ui_app::UiPass, ui.after(bevy_ui_app::BevyUiSet))
//!         .run();
//! }
//!
//! fn ui(mut ui: UiContext) {
//!     let Some(cx) = ui.get() else { return };
//!     bevy_ui_app::egui::CentralPanel::default().show(cx.ctx, |panel| {
//!         panel.label("Hello");
//!     });
//! }
//! ```
//!
//! What the plugin does, so an app does not have to:
//! - picks the skin of the OS it runs on (macOS, Windows, GNOME, KDE) and lays the matching sizes, radii, fonts and window
//!   controls over the tokens;
//! - follows the OS light and dark setting, High Contrast, reduced motion and the accent colour, live (the OS is polled on a
//!   worker thread, never on a frame);
//! - reads the user's theme files from `<config dir>/<app>/themes/*.json` and shows an edit within about a second;
//! - draws the title bar in the skin's style when the frame is custom (or leaves the OS frame when it is native);
//! - installs fonts and the AccessKit tree, and keeps every widget of `bevy_ui_kit` reading the same tokens.
//!
//! The app changes the look at run time through [`UiSettings`] and reads the result from [`CurrentLook`].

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
pub use bevy_ui_kit::egui;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowTheme, WindowThemeChanged};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass};

use bevy_ui_core::look::{Look, LookSettings, SystemPrefs};
use bevy_ui_core::skin::Skin;
use bevy_ui_core::usertheme::ThemeSet;
use bevy_ui_kit::theme;

pub use chrome::{ChromeAction, ChromeMode};

/// The schedule an app's UI systems run in: egui's primary pass, after the look is applied. Add systems with
/// `app.add_systems(bevy_ui_app::UiPass, my_ui)`.
pub use bevy_egui::EguiPrimaryContextPass as UiPass;

/// The plugin. Build it with [`BevyUiPlugin::new`] and the builder methods.
#[derive(Clone)]
pub struct BevyUiPlugin {
    /// The app's name: the title of the window, and the folder under the config dir its themes live in.
    pub app: String,
    pub settings: LookSettings,
    pub chrome: ChromeMode,
    /// The themes folder; `None` means `<config dir>/<app>/themes`.
    pub themes_dir: Option<PathBuf>,
    /// Read the OS (dark mode, accent, motion, contrast) on a worker thread. Turn it off for a fixed look and for tests.
    pub follow_os: bool,
    /// Draw the title bar (see [`ChromeMode`]) with the window's title.
    pub title: Option<String>,
    /// How long an idle app waits before it looks at the OS and the themes folder again, focused.
    pub idle_frame: Duration,
    /// Cmd or Ctrl with plus, minus and 0, Cmd or Ctrl with the wheel, and the trackpad pinch change the interface zoom (see [`zoom`]).
    pub zoom_keys: bool,
    /// Load the appearance from `appearance.json` beside the themes folder at start, and save it there on every change.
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
    /// Turn the zoom keys, wheel and pinch on or off. The zoom setting itself works either way.
    pub fn zoom_keys(mut self, on: bool) -> Self {
        self.zoom_keys = on;
        self
    }
    /// Keep the person's appearance choices in `appearance.json` (see [`appearance`]).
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

/// What the app wants the look to be. Change it at run time; the plugin re-resolves and re-applies on the next frame.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct UiSettings(pub LookSettings);

/// The look in force: tokens, metrics, skin, theme, and why a chosen user theme was not used.
#[derive(Resource, Clone, Debug)]
pub struct CurrentLook {
    pub look: Look,
    /// Bumps on every change, so a widget cache can key on it.
    pub revision: u64,
}

/// The user themes found on disk (empty when there is no folder), and a warning per file whose newest save was refused.
#[derive(Resource, Default, Clone)]
pub struct UserThemes {
    pub set: ThemeSet,
    pub warnings: Vec<(String, String)>,
    pub dir: Option<PathBuf>,
}

/// What the OS says right now: the polled values, and the last light or dark report of the window system.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct OsPrefs(pub os::OsValues, pub Option<WindowTheme>);

/// The state of the window's frame, for the title bar.
#[derive(Resource, Debug)]
pub struct WindowChrome {
    pub mode: ChromeMode,
    pub title: Option<String>,
    pub maximised: bool,
    /// The window has the keyboard focus (the title bar draws dimmer without it).
    pub focused: bool,
    /// Where the app may put its own title bar widgets (the free part of the bar), from the last frame.
    pub free: egui::Rect,
    /// Actions waiting for the window system.
    actions: Vec<ChromeAction>,
}

impl WindowChrome {
    /// Ask the window system for `action` (a drag, a minimise, a maximise, a close): the plugin applies it this frame. A toolbar that is the
    /// title bar (`chrome::toolbar`) calls this; an app with its own close button can too.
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
            free: egui::Rect::NOTHING,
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
    revision: u64,
    fonts_key: Option<(Skin, bool, Option<u64>)>,
    fonts_asked: Option<u64>,
    reply: Option<fonts::FontReply>,
    first: bool,
}

#[derive(Resource)]
struct Dirty(bool);

#[derive(Resource)]
struct Store(Option<PathBuf>);

/// Where the window's state is kept, what is on disk, and the size the window had when it was not maximised.
#[derive(Resource)]
struct WindowStore {
    dir: Option<PathBuf>,
    saver: window_state::Saver,
    normal: (f32, f32),
    checked_monitors: bool,
}

/// True once the fonts and the style are in the egui context: drawing a kit widget before that panics (its font family is not bound
/// yet). [`UiContext::get`] returns `None` until then; a system that takes `EguiContexts` itself can use `run_if(ui_ready)`.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct UiReady(pub bool);

/// A run condition: the look is applied and the kit may draw.
pub fn ui_ready(r: Res<UiReady>) -> bool {
    r.0
}

#[derive(Resource)]
struct Watch(themes::Watcher, Timer);

/// A frame of the app's own UI: the egui context and the tokens, or `None` before the first frame has a context.
pub struct Cx<'a> {
    pub ctx: &'a mut egui::Context,
    pub tokens: &'a bevy_ui_core::tokens::Tokens,
    pub look: &'a Look,
    pub motion: bevy_ui_kit::button::Motion,
}

/// The system parameter an app's UI system takes.
#[derive(SystemParam)]
pub struct UiContext<'w, 's> {
    contexts: EguiContexts<'w, 's>,
    look: Res<'w, CurrentLook>,
    ready: Res<'w, UiReady>,
}

impl UiContext<'_, '_> {
    pub fn get(&mut self) -> Option<Cx<'_>> {
        if !self.ready.0 {
            return None;
        }
        let ctx = self.contexts.ctx_mut().ok()?;
        let look = &self.look.look;
        Some(Cx {
            ctx,
            tokens: &look.tokens,
            motion: bevy_ui_kit::button::Motion {
                reduced_motion: look.reduced_motion,
            },
            look,
        })
    }
}

/// The primary window set up for this crate: the title, and on macOS a transparent title bar over the content when the frame is
/// native; with a custom frame, no system decorations. Pass it to `DefaultPlugins.set(...)`.
pub fn window_plugin(title: &str) -> WindowPlugin {
    window_plugin_for(title, ChromeMode::Auto)
}

/// `window_plugin` for a chosen [`ChromeMode`].
pub fn window_plugin_for(title: &str, chrome: ChromeMode) -> WindowPlugin {
    let mode = chrome.resolve();
    // On macOS both Native and Unified keep the OS window frame with a transparent full-size title bar:
    // borderless NSWindows lose rounded corners, shadow, native traffic lights, and drop mouseUp events.
    let macos_native_bar =
        cfg!(target_os = "macos") && matches!(mode, ChromeMode::Native | ChromeMode::Unified);
    WindowPlugin {
        primary_window: Some(Window {
            title: title.to_string(),
            resolution: bevy::window::WindowResolution::new(
                window_state::DEFAULT_SIZE.0 as u32,
                window_state::DEFAULT_SIZE.1 as u32,
            ),
            decorations: macos_native_bar
                || !matches!(mode, ChromeMode::Custom | ChromeMode::Unified),
            transparent: false,
            fullsize_content_view: macos_native_bar,
            titlebar_transparent: macos_native_bar,
            titlebar_show_title: false,
            resize_constraints: bevy::window::WindowResizeConstraints {
                min_width: 360.0,
                min_height: 240.0,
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

        // One read of the OS before the first frame (bounded), so the first frame is already right.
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

        // Remember the window: restore it before the OS window exists (the window entity is there, the OS window is made later).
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
            let state = state.fit(&[], 1.0);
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

        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin::default());
        }
        app.insert_resource(UiSettings(settings))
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
                changed_at: 0.0,
            })
            .insert_resource(layout)
            .insert_resource(zoom::ZoomInput(self.zoom_keys))
            .add_message::<ZoomChanged>()
            .insert_resource(Dirty(true))
            .insert_resource(UiReady(false))
            .insert_resource(Watch(
                watcher,
                Timer::new(Duration::from_secs(1), TimerMode::Repeating),
            ))
            .insert_resource(bevy::winit::WinitSettings {
                focused_mode: bevy::winit::UpdateMode::reactive(self.idle_frame),
                unfocused_mode: bevy::winit::UpdateMode::reactive_low_power(self.idle_frame * 4),
            })
            .add_systems(Startup, (spawn_camera, restore_maximised))
            .add_systems(
                Update,
                (
                    zoom::input.run_if(|z: Res<zoom::ZoomInput>| z.0),
                    poll_inputs,
                    resolve_look,
                    zoom::apply_to_context,
                    layout::persist,
                    save_settings,
                    apply_chrome_actions,
                    track_maximised,
                    remember_window,
                )
                    .chain(),
            )
            .add_systems(
                EguiPrimaryContextPass,
                (apply_look, draw_chrome.run_if(ui_ready))
                    .chain()
                    .in_set(BevyUiSet),
            );
    }
}

/// The plugin's own passes (apply the look, draw the title bar). Put an app's UI systems `.after(BevyUiSet)`: egui lays panels out in
/// the order they are shown, and the title bar must be the first of them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct BevyUiSet;

fn system_prefs(os: &os::OsValues, window: Option<WindowTheme>) -> SystemPrefs {
    let from_window = window.map(|w| w == WindowTheme::Dark);
    // macOS and Windows: winit's report is the system's own and arrives at once. Elsewhere winit has no reliable answer and the
    // settings portal (polled) is the source of truth.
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
                    break; // the app is gone
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

#[allow(clippy::too_many_arguments)] // a Bevy system: every input is a parameter
/// Take what the worker threads found and look at the themes folder, then say whether the look must be re-resolved.
fn poll_inputs(
    time: Res<Time>,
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
            // Force the kit pass: the look itself did not change, only the faces it is drawn with.
            applied.revision = 0;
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
    // The window system's report wins; the window's own field holds what winit said when it opened.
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
    } else {
        // Nothing visible changed: do not wake the kit pass.
        dirty.0 = false;
    }
}

/// Apply the look to egui when it changed: fonts, the kit's style, the look knobs.
fn apply_look(
    mut contexts: EguiContexts,
    current: Res<CurrentLook>,
    mut applied: ResMut<Applied>,
    mut dirty: ResMut<Dirty>,
    inbox: Res<Inbox>,
    mut ready: ResMut<UiReady>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    // egui's own zoom on the same keys changes the context's zoom factor, which fights the plugin's scale factor.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    if applied.revision == current.revision && applied.first && !dirty.0 {
        return Ok(());
    }
    let look = &current.look;
    let t = &look.tokens;
    let glass = t.is_macos_family() || t.gnome_flat || t.windows_fluent || t.kde_flat;

    // Fonts: the theme's own lists are looked up off the frame; until the answer is here the skin's faces stay.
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
    let installed = Some((look.skin, glass, reply.as_ref().map(|r| r.key)));
    if applied.fonts_key != installed {
        match &reply {
            Some(r) => {
                theme::install_look_fonts_with(ctx, look.skin, glass, &r.plan, &r.faces);
            }
            None => theme::install_look_fonts(ctx, look.skin, glass),
        }
        applied.fonts_key = installed;
        // New fonts take effect on the next pass; a family not registered yet is an error to draw with, so style next frame.
        ctx.request_repaint();
        applied.first = true;
        return Ok(());
    }

    bevy_ui_kit::motion::set_look_knobs(ctx, knobs::look_knobs(look));
    theme::apply_with(
        ctx,
        t,
        &look.metrics,
        look.text_scale,
        look.reduced_motion,
        theme::ApplyOptions {
            skip_glass_overlay: look.overlay_done(),
            user_accent: t.user_accent,
        },
    );
    applied.revision = current.revision;
    applied.first = true;
    dirty.0 = false;
    ready.0 = true;
    ctx.request_repaint();
    Ok(())
}

fn draw_chrome(
    mut contexts: EguiContexts,
    current: Res<CurrentLook>,
    mut chrome_state: ResMut<WindowChrome>,
    windows: Query<&Window, With<PrimaryWindow>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let look = &current.look;
    let window = windows.single().ok();
    chrome_state.focused = window.is_none_or(|w| w.focused);
    let state = chrome::FrameState {
        maximised: chrome_state.maximised,
        focused: chrome_state.focused,
    };
    let title = chrome_state.title.clone();
    let drawn = chrome::draw(
        ctx,
        &chrome::Bar {
            mode: chrome_state.mode,
            tokens: &look.tokens,
            metrics: &look.metrics,
            skin: look.skin,
            text_scale: look.text_scale,
            title: title.as_deref(),
            state,
        },
    );
    chrome_state.free = drawn.free;
    chrome_state.actions.extend(drawn.actions);
    Ok(())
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

/// The window's real maximised state, from winit (the OS can maximise a window without our button: a native title bar, a tiling
/// shortcut, a double click). Runs on the main thread, where winit's windows live.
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
    if let Some(now) = now {
        if chrome.maximised != now {
            chrome.maximised = now;
        }
    }
}

/// Keep the window state on disk, and bring a window back on screen when its monitor is gone.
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
    // Once the monitors are known, a window that opened mostly off every one of them is brought to the primary.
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
    fn unified_uses_native_transparent_titlebar_on_macos_and_frameless_elsewhere() {
        let plugin = window_plugin_for("Shell", ChromeMode::Unified);
        let w = plugin.primary_window.expect("primary window");
        assert_eq!(w.decorations, cfg!(target_os = "macos"));
        assert_eq!(w.fullsize_content_view, cfg!(target_os = "macos"));
        assert_eq!(w.titlebar_transparent, cfg!(target_os = "macos"));
        assert!(!w.titlebar_show_title);
    }
}
