# bevy-ui

Themable, OS-native-feeling UI for Bevy apps, drawn with egui (`bevy_egui`).

Extracted from the Manta Ray window. Two crates:

- `bevy-ui-core`: the pure model. Design tokens, five built-in themes (dark, light, high-contrast, two Liquid Glass), per-OS skins
  (macOS, Windows, GNOME, KDE), user theme files (JSON, `extends`, colour expressions, validation), geometry and key maps. No Bevy, no egui, no IO.
- `bevy-ui-kit`: the widgets. Buttons, toggles, fields, selects, tabs, panes and splits, menus, popovers, dialogs, sheets, toasts,
  lists, trees, tables and data views, markdown, diff and syntax highlighting. Every widget reads tokens, draws every state and
  publishes an AccessKit node.

Status: extraction in progress. Both crates compile and `bevy-ui-core` tests pass.
