# bevy-ui

Themable, OS-native-feeling desktop apps in Rust, built directly on native [Bevy](https://bevy.org) 0.18 ECS UI (`bevy_ui`, `bevy_ui_widgets`, `bevy_picking`, `bevy_input_focus`, and `bevy_a11y`).

You write the UI once. On each OS the app takes that OS's look: its sizes, corner radii, fonts, window controls and accent colour,
and it follows the OS's light or dark setting, high contrast and reduced motion while it runs. People restyle it by dropping a JSON
file in a folder; a running app shows the edit within a second.

```rust
use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use bevy_ui_app::kit::button::UiButton;
use bevy_ui_app::{BevyUiPlugin, BevyUiStartup, UiShell};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin("Hello")))
        .add_plugins(BevyUiPlugin::new("hello").persist(true))
        .add_systems(Startup, setup.after(BevyUiStartup))
        .run();
}

fn setup(mut commands: Commands, shell: Res<UiShell>) {
    commands.entity(shell.content).with_children(|root| {
        let btn = UiButton::primary("Click me").spawn_in(root);
        root.commands().entity(btn).observe(|_: On<Activate>| {
            println!("clicked");
        });
    });
}
```

## Crates

| Crate | What it is |
| --- | --- |
| `bevy-ui-core` | The pure model: design tokens, five built-in themes, the four OS skins, user theme files (JSON, `extends`, colour expressions, validation), the `Look` resolver, geometry. No Bevy, no IO. |
| `bevy-ui-kit` | Native Bevy 0.18 ECS widgets styled reactively from `UiTheme`: buttons, toggles (switch, checkbox, radio, segmented), sliders & steppers, text fields & multiline areas (with clipboard & IME), selects, chips, meters, dividers, disclosures, empty states, stat cards, tabs, split panes, menus, dialogs, sheets, toasts, lists, trees, tables, virtualized 100k+ row scrolling, CommonMark markdown, unified diffs and syntax highlighting, plus workspace shell pieces (`UiToolbar` with capsule/flat OS styles and clickable status pill, resizable/collapsible `sidebar` + `UiNavRow`, `UiCard`, `UiPalette`). Every widget meets the 24 px target size, renders visible focus rings, publishes AccessKit nodes, and bridges incoming AccessKit `ActionRequest`s. |
| `bevy-ui-app` | The Bevy plugin that ties them to a window (`UiShell`, live OS prefs, theme hot reload, `UiScale` zoom, window/sidebar persistence, native OS chrome, and native file dialogs). |

## What the plugin does

- **Skin per OS.** macOS, Windows 11, GNOME and KDE each get their own metrics, bundled fonts and window controls. `BEVY_UI_DESKTOP=kde` (or
  `gnome`, `windows`, `macos`) forces one, for testing.
- **Follows the OS, live.** Light or dark, high contrast, reduced motion and the accent colour are read on a worker thread and applied
  without a restart. (macOS: `defaults`; Windows: `reg query`; Linux: the settings portal, then `gsettings`, then KDE's config.)
- **User themes.** `<config dir>/<app>/themes/*.json`, hot reloaded; a save that does not parse keeps the last good version.
  See [docs/theming.md](docs/theming.md).
- **Window chrome.** `ChromeMode::Auto` keeps the OS frame on macOS (a unified transparent title bar) and Windows, and draws the
  skin's own header bar on Linux, with drag, double click to maximise, resize edges and named controls for screen readers.
  `ChromeMode::Unified` makes the app's own toolbar the title bar (`chrome::spawn_toolbar`): on macOS it keeps the native transparent
  full-size title bar with real system traffic lights; elsewhere it embeds the skin's window controls, drags the window by the
  toolbar's bare parts and maximises on a double click.
- **Remembers the window & sidebars** (size, position, maximised, sidebar width and collapsed state) and keeps windows on a monitor that still exists.
- **Native file dialogs** (feature `dialogs`, on by default): the platform's panels on macOS and Windows, the desktop portal on Linux.
  A missing portal is an error you can show, not a hang.
- **An Appearance page** (`bevy_ui_app::appearance::spawn_panel`) that edits theme, style, text size, motion and accent, and saves them to
  `appearance.json`.

## Linux runtime libraries

On X11, winit loads `libxkbcommon-x11` at run time and the app panics at start without it (Debian and Ubuntu: `libxkbcommon-x11-0`;
Fedora: `libxkbcommon-x11`). A Wayland-only session does not need it.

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

`scripts/e2e.sh` runs the examples in a virtual X display with injected mouse and keyboard input and asserts on what they draw and write. 56
checks, all passing on Linux and on GitHub Actions Linux runners:

- every skin (GNOME, KDE, Windows, macOS) starts without a panic and draws its window controls;
- a saved light choice draws a light page; a user theme's accent reaches the Primary button, and an edit to the file changes it
  while the app runs;
- the window's size and position are written after a move and restored on relaunch; a window the OS maximises is saved as maximised;
  a position on a monitor that is gone opens on screen;
- zoom (`Ctrl+=` / `Ctrl+0`) scales UI via `UiScale` and persists to `appearance.json`;
- the notes app: New note adds a row, Delete asks and shows an Undo toast, Undo clears it;
- the Prowl-style shell on the macOS look: floating panels on a darker ground, the capsule toolbar, clicks on a card, a worktree
  row, the view switcher and a session tab each move the selection; the command palette opens, filters and highlights one row;
  unified toolbar drag-move, double-click maximise/restore, and close; resizable/collapsible sidebar persistence; and 100,000 virtualized rows scrolling and selecting smoothly;
- Open without a D-Bus session shows an error toast instead of hanging;
- a real AT-SPI client (what Orca uses) reads the app's accessibility tree and finds the window controls, a button and a switch by
  role and name.

On real macOS hardware (`scripts/smoke/macos.sh`) and GitHub Actions macOS/Windows runners:
- OS preference reads return real answers; `hello`, `shell`, and `gallery` open native windows, draw without panics, and on real macOS a CoreGraphics click on `"Toggle sidebar"` collapses the sidebar and persists `layout.json`.

Linux screen readers: Bevy does not enable `accesskit_unix` by default, so an app has no accessibility tree on Linux without the
`screen-reader` feature, which this crate turns on. Upstream `accesskit_unix` panics on its own thread when a session bus exists but the
AT-SPI bus socket does not (a minimal container or CI runner); the app keeps running. Turn the feature off for such environments.

Known gaps: the macOS global menu bar is not wired (menus are drawn inside the window). True behind-window compositor blur for the Liquid Glass themes is not yet wired, so they use translucent-looking fills and crisp rims.

## Licence

MIT, see `LICENSE`. The bundled fonts keep their own licences: see `THIRD_PARTY.md`.

Extracted from the Manta Ray window.
