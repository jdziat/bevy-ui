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
| `bevy-ui-kit` | The widgets: buttons, toggles, fields, selects, tabs, panes and splits, menus, popovers, dialogs, sheets, toasts, lists, trees, tables and data views, markdown, diff and code highlighting. Every widget reads the tokens, draws every state, meets the 24 px target size and publishes AccessKit nodes. |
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
- **Remembers the window** (size, position, maximised) and keeps it on a monitor that still exists.
- **Native file dialogs** (feature `dialogs`, on by default): the platform's panels on macOS and Windows, the desktop portal on Linux.
  A missing portal is an error you can show, not a hang.
- **An Appearance page** (`bevy_ui_app::appearance::panel`) that edits theme, style, text size, motion and accent, and saves them to
  `appearance.json`.

## Try it

```sh
cargo run -p bevy-ui-app --example hello     # the smallest app
cargo run -p bevy-ui-app --example gallery   # every widget, with a live Appearance sheet
cargo run -p bevy-ui-app --example notes     # a small complete app: list, editor, dialogs, toasts with Undo
cargo run -p bevy-ui-app --example theme -- dump dark > mine.json   # start a theme
cargo run -p bevy-ui-app --example theme -- check mine.json         # check one
```

## Verified, and not

Tested here on Linux (GNOME on Wayland and X11): 882 tests, and the examples run under a virtual display with injected mouse
input (a click adds a note; a delete, its confirm dialog and its Undo toast work). The GNOME, KDE, Windows and macOS skins were
rendered and compared from a Linux machine by forcing the skin.

**Not run on real macOS or Windows hardware.** The Windows build type-checks (`x86_64-pc-windows-gnu`); macOS does not type-check
from Linux because Bevy's `blake3` needs an Apple C toolchain. The CI workflow builds and tests on all three OSes, and that is the
check to trust. The OS reads for dark mode, accent and contrast on macOS and Windows parse the commands' output (tested against
sample output) but have not been run against the real commands.

Known gaps: the macOS menu bar is not wired (egui menus are drawn in the window), and a window maximised by the OS rather than by the
app's own button is not remembered as maximised.

## Licence

MIT, see `LICENSE`. The bundled fonts keep their own licences: see `THIRD_PARTY.md`.

Extracted from the Manta Ray window.
