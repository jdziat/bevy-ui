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
| `bevy-ui-kit` | Native Bevy 0.18 ECS widgets styled reactively from `UiTheme` with desktop-inspired skins (macOS solid and glass-inspired, GNOME 48 Adwaita, Windows 11 Fluent 2, KDE Plasma 6 Breeze): buttons (including `PreviewState` boards), toggles (spring-animated switch, checkbox, radio, segmented), sliders & steppers, text fields & search bars & multiline areas (with clipboard & IME), root-portal selects, chips, meters, dividers, disclosures, empty states, stat cards, tabs, split panes, menus, dialogs, sheets, popovers, toasts, lists, trees, tables, virtualized 100k+ row scrolling, CommonMark markdown, unified diffs (`DiffOptions::wrap`) and syntax highlighting, grouped `UiClusterBar`s, `UiStatusStrip` fleet bars, `UiSettingsGroup` / `UiSettingsRow` / `spawn_skin_swatch`, searchable `UiKeySheet` shortcuts modal, flagship `UiDataView` (search, facets, sort, page-scoped bulk selection, pagination, density, loading/empty/error states), plus workspace shell pieces (`UiToolbar`, resizable/collapsible `sidebar` + `UiNavRow`, `UiCard`, `UiPalette`). Every widget meets the 24 px target size, renders two-tone accessible focus rings (WCAG 1.4.11), publishes live AccessKit state, and bridges incoming AccessKit `ActionRequest`s. |
| `bevy-ui-app` | The Bevy plugin that ties them to a window (`UiShell`, live OS prefs, theme hot reload, `UiScale` zoom, window/sidebar persistence, native OS chrome, and native file dialogs). |

## What the plugin does

- **Skin per OS.** macOS, Windows 11, GNOME and KDE each get their own metrics, bundled fonts and window controls. `BEVY_UI_DESKTOP=kde` (or
  `gnome`, `windows`, `macos`) forces one, for testing.
- **Follows the OS, live.** Light or dark, high contrast, reduced motion and the accent colour are read on a worker thread and applied
  without a restart. (macOS: `defaults`; Windows: `reg query`; Linux: the settings portal, then `gsettings`, then KDE's config.)
- **User themes.** `<config dir>/<app>/themes/*.json`, hot reloaded; a save that does not parse keeps the last good version.
  See [docs/theming.md](docs/theming.md).
- **Window chrome (100% cross-OS portable).** `ChromeMode::Auto` resolves to `Custom` on every OS, drawing the active skin's header bar in pure Bevy ECS (macOS traffic lights with simultaneous `×`/`−`/`+` hover glyphs and inactive-window dimming, Windows 11 Fluent caption buttons, GNOME Adwaita round discs, KDE Breeze buttons) with drag-move, double-click maximise, edge resize, and AccessKit labels — so the macOS skin renders identically on Linux and Windows, and vice versa. `ChromeMode::Unified` embeds those live-swapping ECS controls directly inside the app's `UiToolbar`, while `ChromeMode::Native` remains available as an explicit opt-in for OS-drawn frames.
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
cargo run -p bevy-ui-app --example gallery   # every widget + state board, live OS switcher, popover, key sheet, Appearance sheet
cargo run -p bevy-ui-app --example notes     # a small complete app: list, editor, dialogs, toasts with Undo
cargo run -p bevy-ui-app --example shell     # a Prowl-style window: toolbar, sidebar, session tabs, List/Canvas/Shelf views, Cmd/Ctrl+K palette, ? key sheet
cargo run -p bevy-ui-app --example dataview  # flagship UiDataView: search syntax, facets, sort, bulk selection, pagination, density & mode toggles
cargo run -p bevy-ui-app --example settings  # desktop Preferences window: sidebar categories, OS skin swatches, grouped settings cards
cargo run -p bevy-ui-app --example changes   # code review / diff workbench: file list, cluster bar, live wrap toggle, syntax-highlighted diffs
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

Known gaps: menus and surfaces are rendered by Bevy, not by native controls. The macOS glass-inspired themes use tinted fills, highlights, and rims, without backdrop sampling or compositor blur. There is no OS-native global menu bar integration.
Also not yet done: live VoiceOver has not been run on macOS; popup material and shadow are matched by sampling and constant assertions, not by a pixel comparison; press-drag-release on menus is not implemented; and a popover owned by another popover is not covered by an Escape-order test. Keysheet shortcut rows are not in the accessibility tree; only the keysheet's header, search field and close button are.

## Licence

MIT, see `LICENSE`. The bundled fonts keep their own licences: see `THIRD_PARTY.md`.

Extracted from the Manta Ray window.
