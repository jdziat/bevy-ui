# Themes

A theme is one JSON file. It changes colours, sizes, fonts, motion and window shape. You do not need to build anything: save the file
and a running app shows the change in about a second.

The built-in themes stay as they are. A theme file lays your changes over one of them, and with no theme file nothing changes.

Everything here is read by `bevy_ui_core::usertheme`, and every app built with `bevy-ui-app` gets it without code.

## 1. Where theme files live

An app made with `BevyUiPlugin::new("notes")` reads `<config dir>/notes/themes/*.json`. The folder is not created for you.

The config dir is, in order:

1. `BEVY_UI_CONFIG_DIR`, when it is an absolute path.
2. `%APPDATA%` on Windows, or `$XDG_CONFIG_HOME` elsewhere, when it is an absolute path.
3. `~/.config` (Linux and macOS).

An app can name the folder itself with `BevyUiPlugin::themes_dir(path)`. The plugin reads at most 256 files of at most 64 KB. A folder
with no valid file is the same as no folder.

## 2. Five minute quickstart

1. Start from a built-in theme (`list` shows them):

   ```sh
   mkdir -p ~/.config/notes/themes
   cargo run -p bevy-ui-app --example theme -- dump dark > ~/.config/notes/themes/mine.json
   ```

2. Open `mine.json`. Change `"id"` to `"mine"` and `"name"` to what you like. You can delete every key you do not want to change and
   add `"extends": "dark"`, so the file only holds your changes.

3. Check it:

   ```sh
   cargo run -p bevy-ui-app --example theme -- check ~/.config/notes/themes/mine.json
   ```

   It prints every problem with its line number: a bad colour, a key that does nothing, a value that was clamped, a pair of colours
   that is hard to read. Exit code 0 means the theme loads; warnings do not stop it.

4. Pick it: in the app's Appearance page (`bevy_ui_app::appearance::panel`), or set `"theme": "user:mine"` in
   `appearance.json` beside the `themes` folder.

5. Keep the app open and edit the file. A save shows within about a second. A save that does not parse keeps the last good version.

The smallest useful theme is one key:

```json
{ "format": 1, "id": "mine", "extends": "dark", "colors": { "accent": "#7dd3fc" } }
```

That changes the Primary button fill, the focus ring and the selection tint, and nothing else.

## 3. What a theme is made of

A look is built in layers; a later layer wins.

1. The built-in theme: `dark`, `light`, `high-contrast`, `liquid-glass-dark` or `liquid-glass-light`.
2. The skin overlay for the OS (macOS, Windows, GNOME or KDE): its sizes, radii, title bar and fonts.
3. Your theme files, from the base of the `extends` chain to the file chosen.
4. The accent: the app's own, else the OS accent when the app follows it. It rides on the theme as `colors.accent`.

### The top of a file

| Key | Meaning |
| --- | --- |
| `format` | Always `1`. A file with another number is refused: it was written by a newer build. A missing `format` reads as `1` with a warning. |
| `id` | The name of the theme: 1 to 48 characters of `a-z`, `0-9` and `-`. Required. The built-in ids, `system` and `liquid-glass` are taken. |
| `name` | The name shown to people. Defaults to the id. |
| `extends` | A built-in id or the id of another user theme. Cycles are refused. |
| `scheme` | `dark` or `light`. Required when there is no `extends`. |
| `skin` | `macos`, `windows`, `gnome` or `kde`. Pins the skin for this theme; an app that pins its own skin wins. |
| `glass` | `true` or `false`. `true` lays the macOS Liquid Glass overlay under your keys (it has an effect only on the macOS skin). |
| `colors`, `metrics`, `fonts`, `motion`, `window`, `material`, `terminal` | The blocks below. All are optional. |

Keys that start with `//` are ignored: use them for comments. Any other unknown key gets a warning and is ignored.

### Resolution order

For one theme the `extends` chain is read from the built-in root to your file, and each file is applied in turn:

1. Aliases (`accent`, `surface`, `background`, `foreground`, `muted`, `danger`).
2. The fields of `colors`, in the order of the colour table below.
3. The `terminal` block.

A colour expression may read a colour name only if that name is set earlier in the same file, or is not set in that file at all. A mix
that reads a name set later is ignored and the colour of the layer below stays. `metrics` are laid on after the skin overlays, so
your number wins.

### Colour syntax

| Form | Meaning |
| --- | --- |
| `"#rrggbb"` | A solid colour. |
| `"#rrggbbaa"` | With alpha. Allowed only on `edge`, `shadow` and `terminal.selection`. |
| `{"mix": ["accent", "panel_top", 0.2]}` | The first colour with 20 percent of the second mixed in. Each is a colour name, a hex colour or another expression. |
| `{"lighten": ["accent", 0.1]}` | Mix with white by 10 percent. |
| `{"darken": ["accent", 0.1]}` | Mix with black by 10 percent. |
| `"system-accent"`, `"system-accent-fg"` | The accent colour of the OS (and white or black readable on it). |

Amounts are numbers from 0 to 1. Expressions may nest up to four deep.

### The accent alias

`colors.accent` is the most useful key. It sets `accent` and `accent_to`, picks `on_accent` (white or black, whichever reaches 4.5:1),
and recomputes `selection` and `selection_inactive`. The focus ring, the Primary button and the text selection follow it. Give
`selection` yourself and your value beats the alias.

### What a theme file cannot do

- It cannot carry fonts. A font entry is a name; no file is copied, saved or exported. A name with `/`, `\` or `:` is refused.
- It cannot name a path, a URL or a script.
- It cannot turn motion on against the OS "reduce motion" setting or the app's. Motion keys set lengths only.
- It cannot make a hit target smaller than 24 px, text smaller than 9 px, or a focus ring thinner than 2 px.
- It cannot be larger than 64 KB.

## 4. Fields

The tables in this section list every key. They were produced from the tables the code reads. A test (`docs_name_every_field`) fails
when a token or metric exists that this page does not name.

<!-- ref:start -->

### Colours (`colors`)

| Field | Key in the file | Value |
| --- | --- | --- |
| `app_bg` | `colors.app_bg` | colour |
| `sky` | `colors.sky` | colour |
| `dune` | `colors.dune` | colour |
| `panel_top` | `colors.panel_top` | colour |
| `panel_bottom` | `colors.panel_bottom` | colour |
| `card` | `colors.card` | colour |
| `input` | `colors.input` | colour |
| `segment` | `colors.segment` | colour |
| `hover` | `colors.hover` | colour |
| `terminal` | `colors.terminal` | colour |
| `terminal_text` | `colors.terminal_text` | colour |
| `line` | `colors.line` | colour |
| `border` | `colors.border` | colour |
| `selection_border` | `colors.selection_border` | colour |
| `code_bg` | `colors.code_bg` | colour |
| `code_text` | `colors.code_text` | colour |
| `code_ansi` | `colors.code_ansi` | list of 16 colours |
| `text` | `colors.text` | colour |
| `text_dim` | `colors.text_dim` | colour |
| `accent` | `colors.accent` (an alias, see below) | colour |
| `accent_to` | `colors.accent_to` | colour |
| `on_accent` | `colors.on_accent` | colour |
| `on_danger` | `colors.on_danger` | colour |
| `blocked` | `colors.blocked` | colour |
| `done` | `colors.done` | colour |
| `working` | `colors.working` | colour |
| `idle` | `colors.idle` | colour |
| `edge` | `colors.edge` | `#rrggbb`, `#rrggbbaa` or a colour expression |
| `shadow` | `colors.shadow` | `#rrggbb`, `#rrggbbaa` or a colour expression |
| `spine` | `colors.spine` | list of 8 colours |
| `surface_alpha` | `colors.surface_alpha` | number 0..=255 |
| `glass_blur` | `colors.glass_blur` | number 0..=80 |
| `r_panel` | `colors.r_panel` | number 0..=48 |
| `r_card` | `colors.r_card` | number 0..=48 |
| `r_control` | `colors.r_control` | number 0..=48 |
| `selection` | `colors.selection` | colour |
| `selection_inactive` | `colors.selection_inactive` | colour |
| `text_tertiary` | `colors.text_tertiary` | colour |

Alpha (`#rrggbbaa`) is allowed only on `edge`, `shadow` and `terminal.selection`.

### Terminal colours (`terminal`)

| Field | Key in the file | Note |
| --- | --- | --- |
| `ansi` | `terminal.ansi` | list of 16 colours |
| `term_fg` | `terminal.fg` | also sets terminal_text |
| `term_bg` | `terminal.bg` | also sets terminal |
| `term_cursor` | `terminal.cursor` |  |
| `term_cursor_accent` | `terminal.cursor_accent` |  |
| `term_selection` | `terminal.selection` | `#rrggbb` or `#rrggbbaa` |

### Aliases

| Alias | Sets |
| --- | --- |
| `colors.accent` | accent, accent_to, on_accent, selection, selection_inactive |
| `colors.surface` | panel_top, panel_bottom |
| `colors.background` | app_bg |
| `colors.foreground` | text |
| `colors.muted` | text_dim, text_tertiary |
| `colors.danger` | blocked, on_danger |

### Metrics (`metrics`)

| Metric | Allowed | Rule |
| --- | --- | --- |
| `radius_control` | number 0..=32 |  |
| `control_radius` | number 0..=32 |  |
| `dialog_radius` | number 0..=32 |  |
| `chip_radius` | number 0..=32 |  |
| `radius_surface` | number 0..=32 |  |
| `radius_window` | number 0..=32 |  |
| `control_height` | number 20..=64 |  |
| `control_height_large` | number 24..=64 | not under control_height |
| `row_height` | number 24..=64 |  |
| `pad_control_x` | number 0..=32 |  |
| `pad_surface` | number 0..=32 |  |
| `gap` | number 0..=32 |  |
| `font_size_small` | number 9..=32 | not over font_size_base |
| `font_size_base` | number 9..=32 | between small and title |
| `font_size_title` | number 9..=32 | not under font_size_base |
| `titlebar_height` | number 28..=64 |  |
| `titlebar_button_side` | left or right | |
| `titlebar_button_style` | traffic-lights or caption or round or breeze | |
| `titlebar_button_size` | number 12..=64 |  |
| `title_font_size` | number 9..=32 |  |
| `title_semibold` | bool | |
| `title_icon` | number 0..=24 |  |
| `sidebar_style` | source or pane or flat | |
| `selection_style` | rounded-fill or accent-bar | |
| `focus_ring_width` | number 2..=6 |  |
| `scrollbar_width` | number 6..=16 |  |
| `focus_ring_gap` | number -4..=4 |  |
| `focus_ring_alpha` | number 0.5..=1 |  |
| `focus_ring_inner` | number 0..=4 |  |
| `scrollbar_rest_width` | number 3..=16 |  |
| `row_height_sidebar` | number 24..=64 |  |
| `grid` | number 4..=16 |  |
| `toolbar_item_height` | number 24..=64 |  |
| `control_draw_height` | number 20..=64 |  |

### Fields a theme cannot set

#### Colours and identity

| Field | Why a theme cannot set it |
| --- | --- |
| `theme` | identity of the built-in base the kit and the gate read; set by `extends` and `glass` |
| `scheme` | set by the file's `scheme` key only, so the base and the flag cannot disagree by accident |
| `macos_glass` | identity flag of the macOS glass overlay; set by the base theme and the skin |
| `macos_flat` | identity flag of the macOS flat overlay; set by the base theme and the skin |
| `glass_material` | true for any skin in a Liquid Glass theme; set by the base theme, so a skin cannot lose the material by a key |
| `gnome_flat` | identity flag of the GNOME flat overlay; set by the base theme and the skin |
| `kde_flat` | identity flag of the KDE Breeze overlay; set by the base theme and the skin |
| `windows_fluent` | identity flag of the Windows Fluent overlay; set by the base theme and the skin |
| `user_accent` | set by `colors.accent` itself; tells the kit to keep the theme's accent over the skin's |

#### Metrics

| Field | Why a theme cannot set it |
| --- | --- |
| `shortcut_platform` | picks Cmd or Ctrl for the shortcuts of the skin's OS: the keymap, not a look |
| `accent_light` | derived from the skin's accent; use colors.accent |
| `accent_dark` | derived from the skin's accent; use colors.accent |
| `font_family` | a static list of the skin; replaced by the `fonts` block |

### Whole-look keys

| Key | Replaces | Allowed |
| --- | --- | --- |
| `fonts.ui` | the skin font list | list of font names, at most 6 entries of 80 characters |
| `fonts.ui_semibold` | the semibold UI face | list of font names, at most 6 entries of 80 characters |
| `fonts.serif` | the serif face | list of font names, at most 6 entries of 80 characters |
| `motion.hover_ms` | the hover fade | number 0..=600 |
| `motion.press_ms` | the press | number 0..=600 |
| `motion.popover_ms` | a popover opening | number 0..=600 |
| `motion.select_ms` | a selection move | number 0..=600 |
| `motion.ease` | the move curve | `linear` or `out-cubic` |
| `motion.spring_omega` | spring stiffness | number 10..=40 |
| `window.radius` | the window corner radius | number 0..=24 |
| `window.hairline_alpha` | the window hairline | number 0..=64 |
| `window.shadow` | the window shadow strength | number 0..=1 |
| `material.ground_strength` | the glass ground tint | number 0..=1 |
| `material.blobs` | the glass ground blobs | exactly 3 of `{x, y, r, alpha, color}`: x -2..=3, y -2..=3, r 0..=3, alpha 0..=0.12, color `#rrggbb` |
| `material.sidebar_alpha` | the sidebar fill alpha | number 0.5..=1 |
| `material.capsule_alpha` | the toolbar capsule alpha | number 0.5..=1 |
| `material.card_shadow` | the card shadow | `{blur, y, alpha}`: blur 0..=48, y -16..=16, alpha 0..=0.5 |
| `material.popover_shadow` | the popover shadow | `{blur, y, alpha}`: blur 0..=48, y -16..=16, alpha 0..=0.5 |
| `material.alert_shadow` | the alert shadow | `{blur, y, alpha}`: blur 0..=48, y -16..=16, alpha 0..=0.5 |

### System references

| Form | Meaning |
| --- | --- |
| `"system-accent"` | the OS accent colour, or the base theme's accent when the OS has none |
| `{"system": "accent", "fallback": "#0a84ff"}` | the OS accent colour, or the fallback when the OS has none |
| `"system-accent-fg"` | white or black, whichever reaches 4.5:1 on the OS accent |
| `{"mix": ["system-accent", "dune", 0.22]}` | a system colour works inside a mix, lighten and darken |
| `"system-ui"`, `"system-mono"`, `"system-serif"` | the interface, monospace and serif font of the OS, as an entry of a font list |
| `"SF Pro Text"` | any installed family by name; names are not case sensitive |

### Limits

| Limit | Value |
| --- | --- |
| Size of a theme file | 64 KB, a larger file is ignored |
| Length of any string | 200 characters |
| Depth of an `extends` chain | 4 user themes |
| Entries in a font list | 6 |
| Length of a font name | 80 characters |
| Id | 1 to 48 characters of `a-z`, `0-9` and `-`, not a built-in id, `system` or `liquid-glass` |

### Messages, with an example of each

#### Not JSON

```json
{
  "format": 1,
  "id": "ocean",
  "scheme": "dark",
}
```

```text
$ manta-ray-window --check-theme themes/ocean.json
error: themes/ocean.json:5: not valid JSON: trailing comma at line 5 column 1
(exit 2)
```

#### An id that is a built-in id

```json
{ "format": 1, "id": "dark", "scheme": "dark" }
```

```text
$ manta-ray-window --check-theme themes/ocean.json
error: themes/ocean.json:1 id: "dark" is a built-in id
(exit 2)
```

#### No scheme and nothing to extend

```json
{ "format": 1, "id": "ocean" }
```

```text
$ manta-ray-window --check-theme themes/ocean.json
error: themes/ocean.json:1 scheme: is required when there is no `extends`
(exit 2)
```

#### A file written by a newer build

```json
{ "format": 2, "id": "ocean", "scheme": "dark" }
```

```text
$ manta-ray-window --check-theme themes/ocean.json
error: themes/ocean.json:1 format: is not 1: written by a newer build?
(exit 2)
```

#### Extends something that does not exist

```json
{ "format": 1, "id": "ocean", "extends": "nonesuch", "scheme": "dark" }
```

```text
$ manta-ray-window --check-theme themes/ocean.json
error: themes/ocean.json extends: extends "nonesuch", which is not a built-in or user theme
(exit 2)
```

#### A colour that is not a colour

```json
{
  "format": 1, "id": "ocean", "extends": "dark", "scheme": "dark",
  "colors": {
    "accent": "#12"
  }
}
```

```text
$ manta-ray-window --check-theme themes/ocean.json
warning: themes/ocean.json:4 colors.accent: "#12" is not #rrggbb, ignored
(exit 0)
```

#### A key that does not exist, and a read-only key

```json
{
  "format": 1, "id": "ocean", "extends": "dark", "scheme": "dark",
  "colors": { "acent": "#ff6b57" },
}
```

```text
$ manta-ray-window --check-theme themes/ocean.json
warning: themes/ocean.json:3 colors.acent: unknown key, ignored
(exit 0)
```

#### A number outside its bounds

```json
{
  "format": 1, "id": "ocean", "extends": "dark", "scheme": "dark",
  "metrics": { "row_height": 12, "focus_ring_width": 1 }
}
```

```text
$ manta-ray-window --check-theme themes/ocean.json
warning: themes/ocean.json:3 metrics.focus_ring_width: 1 is outside 2 to 6, using 2
warning: themes/ocean.json:3 metrics.row_height: 12 is outside 24 to 64, using 24
(exit 0)
```

#### A colour that is a mix of the wrong shape

```json
{
  "format": 1, "id": "ocean", "extends": "dark", "scheme": "dark",
  "colors": { "accent": { "mix": ["#ff6b57", 0.5] } }
}
```

```text
$ manta-ray-window --check-theme themes/ocean.json
warning: themes/ocean.json:3 colors.accent: mix takes [colour, colour, amount], ignored
(exit 0)
```

#### A list of the wrong length

```json
{
  "format": 1, "id": "ocean", "extends": "dark", "scheme": "dark",
  "terminal": { "ansi": ["#000000", "#ffffff"] }
}
```

```text
$ manta-ray-window --check-theme themes/ocean.json
warning: themes/ocean.json:3 terminal.ansi: is not a list of exactly 16 colours, ignored
(exit 0)
```

#### A skin that does not exist

```json
{
  "format": 1, "id": "ocean", "extends": "dark", "scheme": "dark",
  "skin": "beos"
}
```

```text
$ manta-ray-window --check-theme themes/ocean.json
warning: themes/ocean.json:3 skin: is not macos, windows, gnome or kde, ignored
(exit 0)
```

#### Text that is hard to read

```json
{
  "format": 1, "id": "ocean", "extends": "dark", "scheme": "dark",
  "colors": { "text": "#777777" }
}
```

```text
$ manta-ray-window --check-theme themes/ocean.json
warning: themes/ocean.json: text on panel_top is below 4.5:1
warning: themes/ocean.json: text on panel_bottom is below 4.5:1
warning: themes/ocean.json: text on card is below 4.5:1
warning: themes/ocean.json: text on input is below 4.5:1
warning: themes/ocean.json: text on segment is below 4.5:1
warning: themes/ocean.json: text on hover is below 4.5:1
warning: themes/ocean.json: text on selection is under 4.5:1
(exit 0)
```

#### A font given as a path

```json
{
  "format": 1, "id": "ocean", "extends": "dark", "scheme": "dark",
  "fonts": { "ui": ["/usr/share/fonts/x.ttf", "Inter"] }
}
```

```text
$ manta-ray-window --check-theme themes/ocean.json
warning: themes/ocean.json:3 fonts.ui: an entry is not a font name (names only: no path, no : and at most 80 characters), skipped
(exit 0)
```

#### A material key on a base that is not Liquid Glass

```json
{
  "format": 1, "id": "ocean", "extends": "dark", "scheme": "dark",
  "material": { "sidebar_alpha": 0.8 }
}
```

```text
$ manta-ray-window --check-theme themes/ocean.json
info: themes/ocean.json material: material and shadow keys take effect only on a Liquid Glass base, ignored
(exit 0)
```
<!-- ref:end -->

## 5. Using themes from an app

```rust
use bevy::prelude::*;
use bevy_ui_app::{BevyUiPlugin, core::look::LookSettings, core::tokens::ThemeChoice};

App::new()
    .add_plugins(DefaultPlugins.set(bevy_ui_app::window_plugin("Notes")))
    .add_plugins(
        BevyUiPlugin::new("notes")
            .persist(true) // keep the person's choice in appearance.json
            .settings(LookSettings {
                theme: ThemeChoice::System, // follow light and dark
                ..LookSettings::default()
            }),
    );
```

Change the look at run time by writing the `UiSettings` resource; read the result from `CurrentLook` (tokens, metrics, skin) and the
files found from `UserThemes`. The `gallery` example shows the whole loop.
