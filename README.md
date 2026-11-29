# bevy-ui

Themable, OS-native-feeling desktop apps in Rust, on [Bevy](https://bevy.org) 0.18 and egui (`bevy_egui`).

You write the UI once. On each OS the app takes that OS's look: its sizes, corner radii, fonts, window controls and accent colour,
and it follows the OS's light or dark setting, high contrast and reduced motion while it runs. People restyle it by dropping a JSON
file in a folder; a running app shows the edit within a second.

```rust
use bevy::prelude::*;
use bevy_ui_app::kit::button::{Button, Kind};
use bevy_ui_app::{BevyUiPlugin, BevyUiSet, UiContext, UiPass, egui};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin("Hello")))
        .add_plugins(BevyUiPlugin::new("hello").persist(true))
        .add_systems(UiPass, ui.after(BevyUiSet))
        .run();
}

fn ui(mut ui: UiContext) {
    let Some(cx) = ui.get() else { return };
    egui::CentralPanel::default().show(cx.ctx, |ui| {
        if Button::new(Kind::Primary, "Click me").show(ui, cx.tokens, cx.motion).clicked() {
            println!("clicked");
        }
    });
}
```

## Crates

| Crate | What it is |
| --- | --- |
| `bevy-ui-core` | The pure model: design tokens, five built-in themes, the four OS skins, user theme files (JSON, `extends`, colour expressions, validation), the `Look` resolver, geometry. No Bevy, no egui, no IO. |
| `bevy-ui-kit` | The widgets: buttons, toggles, fields, selects, tabs, panes and splits, menus, popovers, dialogs, sheets, toasts, lists, trees, tables and data views, markdown, diff and code highlighting, and the macOS app pieces: `toolbar` (round icon buttons, title, status and picker capsules, a grouped action capsule), `sidebar` (view switcher, section headers, repository and worktree rows, active agents), `card`, `palette`, `surface` (floating panels) and `glass` (the Liquid Glass edge). Every widget reads the tokens, draws every state, meets the 24 px target size and publishes AccessKit nodes. |
| `bevy-ui-app` | The Bevy plugin that ties them to a window. |

## What the plugin does

- **Skin per OS.** macOS, Windows 11, GNOME and KDE each get their own metrics, fonts and window controls. `BEVY_UI_DESKTOP=kde` (or
  `gnome`, `windows`, `macos`) forces one, for testing.
- **Follows the OS, live.** Light or dark, high contrast, reduced motion and the accent colour are read on a worker thread and applied
  without a restart. (macOS: `defaults`; Windows: `reg query`; Linux: the settings portal, then `gsettings`, then KDE's config.)
- **User themes.** `<config dir>/<app>/themes/*.json`, hot reloaded; a save that does not parse keeps the last good version.
  See [docs/theming.md](docs/theming.md).
- **Window chrome.** `ChromeMode::Auto` keeps the OS frame on macOS (a unified transparent title bar) and Windows, and draws the
  skin's own header bar on Linux, with drag, double click to maximise, resize edges and named controls for screen readers.
  `ChromeMode::Unified` makes the app's own toolbar the title bar: `chrome::toolbar` keeps room for the skin's window controls, draws
  them, drags the window by the toolbar's bare parts and maximises on a double click; items that do not fit fold into a "More actions" menu.
- **Remembers the window** (size, position, maximised) and keeps it on a monitor that still exists.
- **Native file dialogs** (feature `dialogs`, on by default): the platform's panels on macOS and Windows, the desktop portal on Linux.
  A missing portal is an error you can show, not a hang.
- **An Appearance page** (`bevy_ui_app::appearance::panel`) that edits theme, style, text size, motion and accent, and saves them to
  `appearance.json`.

## Linux runtime libraries

On X11, winit loads `libxkbcommon-x11` at run time and the app panics at start without it (Debian and Ubuntu: `libxkbcommon-x11-0`;
Fedora: `libxkbcommon-x11`). A Wayland-only session does not need it. This was found by CI: a bare runner lacks it.

## Try it

```sh
cargo run -p bevy-ui-app --example hello     # the smallest app
cargo run -p bevy-ui-app --example gallery   # every widget, with a live Appearance sheet
cargo run -p bevy-ui-app --example notes     # a small complete app: list, editor, dialogs, toasts with Undo
cargo run -p bevy-ui-app --example shell     # a Prowl-style window: toolbar, sidebar, session tabs, canvas of cards, Cmd/Ctrl+K palette
cargo run -p bevy-ui-app --example theme -- dump dark > mine.json   # start a theme
cargo run -p bevy-ui-app --example theme -- check mine.json         # check one
```

## Verified, and not

`scripts/e2e.sh` runs the examples in a virtual X display with injected mouse input and asserts on what they draw and write. 56
checks, all passing on Linux, including on a real GitHub Linux runner:

- every skin (GNOME, KDE, Windows, macOS) starts without a panic and draws its window controls;
- a saved light choice draws a light page; a user theme's accent reaches the Primary button, and an edit to the file changes it
  while the app runs;
- the window's size and position are written after a move and restored on relaunch; a window the OS maximises is saved as maximised;
  a position on a monitor that is gone opens on screen;
- the notes app: New note adds a row, Delete asks and shows an Undo toast, Undo clears it;
- the Prowl-style shell on the macOS look: floating panels on a darker ground, the capsule toolbar, and clicks on a card, a worktree
  row, the view switcher and a session tab each move the selection; the command palette opens, filters and highlights one row;
- Open without a D-Bus session shows an error toast instead of hanging;
- a real AT-SPI client (what Orca uses) reads the app's accessibility tree and finds the window controls, a button and a switch by
  role and name.

The checks were tried against deliberate breakage (title bar not drawn, floating panels off, card, worktree and tab clicks removed)
and fail when they should. There are also 900 unit and integration tests. The virtual display has no window manager, so two stand-ins answer what a real one would: `wm_move.py` and `wm_maximise.py` send the events a
WM sends, and `mini_wm.py` is a small WM that handles `_NET_WM_MOVERESIZE` and `_NET_WM_STATE`, which is what lets the toolbar's drag and
double-click maximise be tested with real mouse input. It is not a desktop's WM.

**Not run on real macOS or Windows hardware.** Both targets type-check from Linux: the app crate and every example for
`x86_64-pc-windows-gnu`, and for `x86_64-apple-darwin` once `blake3`'s `pure` feature is set (Bevy's `blake3` otherwise needs an Apple C
toolchain; the setting is a local-only edit, not in the repo). Type-checking is not running. CI builds and tests on all three OSes, runs the e2e suite on Linux, and runs a GUI smoke on real macOS and Windows runners (the OS
reads return answers, `hello`, `shell` and `gallery` open a window, draw and do not panic; no input is injected there). The OS reads for dark mode,
accent and contrast on macOS and Windows parse the commands' output (tested against sample output) but have not been run against the
real commands. Native file dialogs were only exercised on their failure path (no session bus), not with a real picker. The Linux screen
reader bridge (`screen-reader` feature, AT-SPI) compiles and starts but was not tested with Orca.

Linux screen readers: Bevy does not enable `accesskit_unix` by default, so an app has no accessibility tree on Linux without the
`screen-reader` feature, which this crate turns on. Upstream `accesskit_unix` panics on its own thread when a session bus exists but the
AT-SPI bus socket does not (a minimal container or CI runner); the app keeps running. Turn the feature off for such environments.

Known gaps: the macOS menu bar is not wired (egui menus are drawn in the window). egui cannot blur what is behind the window, so the
Liquid Glass themes are translucent-looking fills and a rim, not the system compositor's glass.

## Licence

MIT, see `LICENSE`. The bundled fonts keep their own licences: see `THIRD_PARTY.md`.

Extracted from the Manta Ray window.
