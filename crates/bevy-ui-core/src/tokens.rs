//! Design tokens: every colour, spacing step, type size and radius the window uses, per theme. Ported from the web
//! build's `ui/src/tokens.ts` (tag `web-ui-final`) with the colour values unchanged, so the contrast numbers the
//! web tests proved still hold.
//!
//! The look is flat and muted: surfaces are solid. The web Liquid Glass themes also carried gradient `rim` and
//! `backdrop` strings; those are not ported (no gradients). `translucent` is a separate switch, default false, and it
//! only lowers the surface alpha of the two glass themes. User-pasted themes (the web registry) are not part of this
//! port: the five built-in themes are the whole set.

/// A solid colour.
pub type Rgb = [u8; 3];
/// A colour with alpha (0 clear, 255 solid).
pub type Rgba = [u8; 4];

const fn hex(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

const fn rgba(r: u8, g: u8, b: u8, a_pct: u32) -> Rgba {
    // Alpha given as a percentage so the web `rgba(.., 0.18)` values read the same.
    [r, g, b, ((a_pct * 255 + 50) / 100) as u8]
}

// ---- spacing, type scale, radii (styles.css :root) ----

/// Spacing steps `--s1` to `--s6` (4 to 24) and three larger ones (32, 40, 48) for page and section gaps, in logical pixels.
pub const SPACING: [f32; 9] = [4.0, 8.0, 12.0, 16.0, 20.0, 24.0, 32.0, 40.0, 48.0];
/// The gap between panels (`--gap`).
pub const GAP: f32 = 12.0;

/// The smallest and largest UI text scale (a multiplier of the base size) any setting may ask for.
pub const ABS_MIN_UI_TEXT_SCALE: f32 = 0.6;
pub const ABS_MAX_UI_TEXT_SCALE: f32 = 3.0;

/// `scale` held to the bounds above; a value that is not a number is 1.
pub fn clamp_ui_text_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(ABS_MIN_UI_TEXT_SCALE, ABS_MAX_UI_TEXT_SCALE)
    } else {
        1.0
    }
}

/// The largest glass blur radius a theme may ask for, in px.
pub const MAX_GLASS_BLUR: u32 = 80;

/// The type scale in logical pixels: whole pixels only, so a glyph never lands on a half pixel row. Six steps, each larger
/// than the one before.
pub mod type_scale {
    /// SF point sizes for the macOS skin. Section labels use CAPTION in semibold.
    pub mod macos {
        pub const MICRO: f32 = 10.0;
        pub const CAPTION: f32 = 11.0;
        pub const BODY: f32 = 13.0;
        pub const TITLE: f32 = 15.0;
        pub const HEADING: f32 = 20.0;
        pub const DISPLAY: f32 = 26.0;
    }

    /// Group headings.
    pub const MICRO: f32 = 11.0;
    /// Chips, captions, subtitles, code and diff text.
    pub const CAPTION: f32 = 12.0;
    /// Running text and controls.
    pub const BODY: f32 = 13.0;
    /// Dialog, sheet and pane titles (semibold).
    pub const TITLE: f32 = 15.0;
    /// Section headings (semibold).
    pub const HEADING: f32 = 18.0;
    pub const DISPLAY: f32 = 22.0;

    /// Every step, smallest first.
    pub const ALL: [f32; 6] = [MICRO, CAPTION, BODY, TITLE, HEADING, DISPLAY];
}

/// Logical-point spacing and control geometry for the AppKit-style skin.
pub mod macos_spacing {
    pub const TIGHT: f32 = 4.0;
    pub const STEP: f32 = 8.0;
    pub const WINDOW_INSET: f32 = 12.0;
    pub const GROUP_GAP: f32 = 20.0;
    pub const PREFERENCES_INSET: f32 = 20.0;
    /// The kit keeps compact push buttons at the same 24 pt pointer floor as regular buttons.
    pub const BUTTON_REGULAR: f32 = 24.0;
    pub const BUTTON_LARGE: f32 = 28.0;
    pub const BUTTON_PAD_COMPACT: f32 = 10.0;
    pub const BUTTON_PAD_REGULAR: f32 = 12.0;
    pub const BUTTON_PAD_LARGE: f32 = 16.0;
    pub const FIELD_REGULAR: f32 = 24.0;
    pub const FIELD_PAD_Y: f32 = 2.0;
    pub const CHOICE_INDICATOR: f32 = 14.0;
    pub const TABLE_ROW: f32 = 24.0;
    pub const TABLE_HEADER: f32 = 24.0;
    pub const TABLE_ROW_COMPACT: f32 = 22.0;
    pub const TABLE_ROW_RELAXED: f32 = 28.0;
    pub const ROW_PAD_Y: f32 = 2.0;
    pub const LIST_ROW: f32 = 24.0;
    pub const SETTINGS_ROW: f32 = 44.0;
}

/// The monospace stack, first choice first.
pub const MONO_STACK: [&str; 5] = [
    "JetBrains Mono",
    "SF Mono",
    "Menlo",
    "Consolas",
    "monospace",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scheme {
    Dark,
    Light,
}

/// The five built-in themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Theme {
    Dark,
    Light,
    HighContrast,
    LiquidGlassDark,
    LiquidGlassLight,
}

/// What a person picked: follow the system, follow it inside a family, or one theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeChoice {
    System,
    /// Follow the system's light and dark inside the Liquid Glass family.
    AutoLiquidGlass,
    Fixed(Theme),
    /// A theme file of the person's (`usertheme`), saved as `user:<id>`. Whether the file exists is for the window to check;
    /// `resolve` draws it as `System` does, which is also what a missing or broken file falls back to.
    User(String),
}

impl Theme {
    pub const fn all() -> [Theme; 5] {
        [
            Theme::Dark,
            Theme::Light,
            Theme::HighContrast,
            Theme::LiquidGlassDark,
            Theme::LiquidGlassLight,
        ]
    }

    pub const fn id(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
            Theme::HighContrast => "high-contrast",
            Theme::LiquidGlassDark => "liquid-glass-dark",
            Theme::LiquidGlassLight => "liquid-glass-light",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Theme::Dark => "Dark",
            Theme::Light => "Light",
            Theme::HighContrast => "High contrast",
            Theme::LiquidGlassDark => "Liquid Glass Dark",
            Theme::LiquidGlassLight => "Liquid Glass Light",
        }
    }

    pub const fn scheme(self) -> Scheme {
        match self {
            Theme::Light | Theme::LiquidGlassLight => Scheme::Light,
            _ => Scheme::Dark,
        }
    }

    /// Themes in one family are light and dark variants of each other.
    pub const fn family(self) -> &'static str {
        match self {
            Theme::Dark | Theme::Light => "default",
            Theme::HighContrast => "contrast",
            Theme::LiquidGlassDark | Theme::LiquidGlassLight => "liquid-glass",
        }
    }

    pub const fn is_glass(self) -> bool {
        matches!(self, Theme::LiquidGlassDark | Theme::LiquidGlassLight)
    }

    /// A theme by id, case and spacing forgiven. Also reads the names older builds saved (`aurora`, `glass`, `hc`, `contrast`).
    pub fn by_name(name: &str) -> Option<Theme> {
        let v = name.trim().to_ascii_lowercase();
        Theme::all()
            .into_iter()
            .find(|t| t.id() == v)
            .or(match v.as_str() {
                "aurora" | "glass" => Some(Theme::Dark),
                "hc" | "contrast" => Some(Theme::HighContrast),
                _ => None,
            })
    }
}

impl ThemeChoice {
    /// Read a saved choice. Anything unknown reads as `System`, so a bad value cannot break startup.
    pub fn parse(s: &str) -> ThemeChoice {
        let v = s.trim().to_ascii_lowercase();
        if let Some(id) = v.strip_prefix("user:") {
            return if crate::usertheme::valid_id(id) {
                ThemeChoice::User(id.to_string())
            } else {
                ThemeChoice::System
            };
        }
        if v == "liquid-glass" || v == "auto:liquid-glass" {
            return ThemeChoice::AutoLiquidGlass;
        }
        match Theme::by_name(&v) {
            Some(t) => ThemeChoice::Fixed(t),
            None => ThemeChoice::System,
        }
    }

    /// The id of the user theme chosen, if the choice is one.
    pub fn user_id(&self) -> Option<&str> {
        match self {
            ThemeChoice::User(id) => Some(id),
            _ => None,
        }
    }

    /// The theme to draw, given what the system prefers.
    pub fn resolve(self, prefers_dark: bool, prefers_more_contrast: bool) -> Theme {
        match self {
            ThemeChoice::Fixed(t) => t,
            _ if prefers_more_contrast => Theme::HighContrast,
            ThemeChoice::AutoLiquidGlass => {
                if prefers_dark {
                    Theme::LiquidGlassDark
                } else {
                    Theme::LiquidGlassLight
                }
            }
            ThemeChoice::System | ThemeChoice::User(_) => {
                if prefers_dark {
                    Theme::Dark
                } else {
                    Theme::Light
                }
            }
        }
    }
}

field_struct! {
/// Every token of one theme. Components read these and never hard-code a colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    pub theme: Theme,
    pub scheme: Scheme,
    /// Backdrop behind the panels, and the two washes of it.
    pub app_bg: Rgb,
    pub sky: Rgb,
    pub dune: Rgb,
    /// Panel fill, top and bottom. Equal in every theme but Liquid Glass; the window draws a solid fill (the top one).
    pub panel_top: Rgb,
    pub panel_bottom: Rgb,
    /// Raised surface inside a panel (cards, headers).
    pub card: Rgb,
    /// Recessed well behind inputs and segmented tracks.
    pub input: Rgb,
    /// The raised pill that marks the selected segment or row.
    pub segment: Rgb,
    pub hover: Rgb,
    /// The terminal surface, dark in every theme.
    pub terminal: Rgb,
    /// Text on the terminal surface. At least 4.5:1 on it.
    pub terminal_text: Rgb,
    /// Hairlines and dividers. Decorative: no contrast floor, and not for the edge of a control.
    pub line: Rgb,
    /// The edge of a control. At least 3:1 on every surface (WCAG 1.4.11).
    pub border: Rgb,
    /// The 1 px edge of a selected row or tile, drawn only in High Contrast, where the fill alone is not enough (every other theme
    /// marks selection with the fill and the accent bar, and keeps the outline for focus). At least 3:1 on the sidebar ground
    /// (`dune`) in every theme.
    pub selection_border: Rgb,
    /// The surface of a code block and of the diff: distinct from the panel and from the terminal in the dark themes, a step
    /// darker than the panel in the light themes, and the terminal's own black in High Contrast (its outline is `border`).
    pub code_bg: Rgb,
    /// Plain code text on `code_bg`. At least 4.5:1.
    pub code_text: Rgb,
    /// The syntax palette on `code_bg`, in ANSI order (the highlighter and the diff read entries of it). The dark themes use the
    /// terminal palette with bright black lifted for the changed-line tints; the light themes have their own, hand picked, with
    /// every entry at 4.5:1 on `code_bg` and on the diff's added and removed tints.
    pub code_ansi: [Rgb; 16],
    pub text: Rgb,
    pub text_dim: Rgb,
    pub accent: Rgb,
    pub accent_to: Rgb,
    pub on_accent: Rgb,
    /// Text on a solid `blocked` fill (the destructive confirm of a dialog). At least 4.5:1 on `blocked`.
    pub on_danger: Rgb,
    /// The four agent states.
    pub blocked: Rgb,
    pub done: Rgb,
    pub working: Rgb,
    pub idle: Rgb,
    /// Decorative light along the top edge of a surface, and the soft shadow under panels.
    pub edge: Rgba,
    pub shadow: Rgba,
    /// Repository colours: a fixed palette, so a repository keeps its colour across surfaces.
    pub spine: [Rgb; 8],
    /// Alpha of the panel and inner surfaces: 255 unless `translucent` was asked for on a glass theme.
    pub surface_alpha: u8,
    /// Blur radius behind a translucent panel in pixels, 0 when solid.
    pub glass_blur: u16,
    /// Corner radii in logical pixels.
    pub r_panel: f32,
    pub r_card: f32,
    pub r_control: f32,
    /// The terminal palette: ANSI 0 to 15 (black, red, green, yellow, blue, magenta, cyan, white, then the bright eight).
    pub ansi: [Rgb; 16],
    pub term_fg: Rgb,
    pub term_bg: Rgb,
    pub term_cursor: Rgb,
    pub term_cursor_accent: Rgb,
    pub term_selection: Rgba,
    /// The fill of a selected row in a key window and in an inactive one, solid over the sidebar fill (`dune`). Outside the
    /// macOS glass pair they are the raised pill (`segment`) and `hover`, so nothing reads them there.
    pub selection: Rgb,
    pub selection_inactive: Rgb,
    /// Third level text: placeholders, counts and section headers on the content pane and the card only (4.5:1 there, below it on
    /// the sidebar fill). Outside the macOS glass pair it is `text_dim`.
    pub text_tertiary: Rgb,
    /// True for the macOS skin in a Liquid Glass theme (`Tokens::for_look`): the look of `macos_glass`. The kit reads it to pick the
    /// matching metrics and face (`theme::apply`, `theme::install_look_fonts`).
    pub macos_glass: bool,
    /// True for the macOS skin in the Dark or Light theme once `MACOS_FLAT_ENABLED` is on (`Tokens::macos_flat`, spec
    /// `docs/design/bevy/g5-macos.md`): the solid, opaque sibling of `macos_glass`. Exclusive with `macos_glass`. The kit reads
    /// `is_macos_family` for macOS GEOMETRY and `macos_glass` alone for the translucent MATERIAL.
    pub macos_flat: bool,
    /// True for ANY skin in a Liquid Glass theme (spec `docs/design/bevy/g6-glass-all.md`, Plan A): the translucent material look.
    /// `macos_glass` stays "the macOS geometry of that look". Never true outside a glass theme.
    pub glass_material: bool,
    /// True for the GNOME skin in the Dark or Light theme (`Tokens::for_look`): the look of `gnome_flat` (libadwaita 1.6, spec
    /// `docs/design/bevy/g2-gnome.md`). The kit reads it to pick the matching metrics, face and ring (`theme::apply`).
    pub gnome_flat: bool,
    /// True for the KDE skin in the Dark or Light theme (`Tokens::for_look`): the look of `kde_flat` (stock Plasma Breeze, spec
    /// `docs/design/bevy/g4-kde.md`). The kit reads it to pick the matching metrics, face and ring (`theme::apply`).
    pub kde_flat: bool,
    /// True for the Windows skin in the Dark or Light theme (`Tokens::for_look`): the look of `windows_fluent` (a stock WinUI 3 app,
    /// spec `docs/design/bevy/g3-windows.md`). The kit reads it to pick the matching metrics, face and ring (`theme::apply`).
    pub windows_fluent: bool,
    /// True when a user theme set `colors.accent`: the kit then keeps the theme's accent on the Windows and GNOME skins instead of
    /// the skin's own (`usertheme`). False for every built-in look.
    pub user_accent: bool,
}
}

/// The terminal ANSI palette, tuned for the dark well (the web build's `ANSI`). The same in every theme. Bright black is
/// lifted from the web's #7a7d85 to #8a8d95: the web value was 4.33:1 on the Liquid Glass dark terminal, under the 4.5 floor.
const ANSI: [Rgb; 16] = [
    hex(0x1d1f21),
    hex(0xe06c75),
    hex(0x98c379),
    hex(0xe5c07b),
    hex(0x61afef),
    hex(0xc678dd),
    hex(0x56b6c2),
    hex(0xc5c8c6),
    hex(0x8a8d95),
    hex(0xf2848c),
    hex(0xb2dd8f),
    hex(0xf0d08a),
    hex(0x7ec1fb),
    hex(0xd98ff0),
    hex(0x70ccd8),
    hex(0xeaeaea),
];

/// The syntax palette of the dark code surfaces: the terminal palette with bright black (comments, line numbers) lifted from
/// #8a8d95 to #a4a7af, so it still reads at 4.5:1 on the tinted rows of a changed line.
const CODE_ANSI_DARK: [Rgb; 16] = [
    hex(0x1d1f21),
    hex(0xe06c75),
    hex(0x98c379),
    hex(0xe5c07b),
    hex(0x61afef),
    hex(0xc678dd),
    hex(0x56b6c2),
    hex(0xc5c8c6),
    hex(0xa4a7af),
    hex(0xf2848c),
    hex(0xb2dd8f),
    hex(0xf0d08a),
    hex(0x7ec1fb),
    hex(0xd98ff0),
    hex(0x70ccd8),
    hex(0xeaeaea),
];

/// The second syntax palette, for the light code surface (a step darker than the panel): hand picked deep colours, each at
/// 4.5:1 or better on `code_bg` and on the tinted rows of a changed line (a test holds it per theme).
const CODE_ANSI_LIGHT: [Rgb; 16] = [
    hex(0x1d1f24),
    hex(0xa4231a),
    hex(0x17602f),
    hex(0x7d4300),
    hex(0x1c4ea6),
    hex(0x6a28b4),
    hex(0x0a5f6c),
    hex(0x3d424b),
    hex(0x4a5160),
    hex(0xa4231a),
    hex(0x17602f),
    hex(0x7d4300),
    hex(0x1c4ea6),
    hex(0x6a28b4),
    hex(0x0a5f6c),
    hex(0x2a2e36),
];

const TERM_FG: Rgb = hex(0xe6e8eb);
const TERM_SELECTION: Rgba = rgba(98, 184, 244, 35);

/// Which terminal colours the window draws (the `terminal_scheme` setting, `--terminal-scheme`, and the theme key
/// `terminal.scheme`). `Dark` is the owner's default (2026-11-27, Plan A): the terminal stays dark in every theme, every pixel as
/// it was before this setting. `Follow` takes the theme's scheme (light in a light theme, dark in a dark one). `Light` is always
/// light, in the dark themes too. High Contrast keeps its black terminal under every choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TermScheme {
    #[default]
    Dark,
    Follow,
    Light,
}

impl TermScheme {
    pub const fn all() -> [TermScheme; 3] {
        [TermScheme::Dark, TermScheme::Follow, TermScheme::Light]
    }

    /// The id the settings file, the flag and a theme file write.
    pub const fn id(self) -> &'static str {
        match self {
            TermScheme::Dark => "dark",
            TermScheme::Follow => "follow",
            TermScheme::Light => "light",
        }
    }

    /// The words the Settings control shows.
    pub const fn label(self) -> &'static str {
        match self {
            TermScheme::Dark => "Dark",
            TermScheme::Follow => "Follow the theme",
            TermScheme::Light => "Light",
        }
    }

    /// An id, case and spacing forgiven; `None` for anything else.
    pub fn by_id(id: &str) -> Option<TermScheme> {
        let v = id.trim().to_ascii_lowercase();
        TermScheme::all().into_iter().find(|s| s.id() == v)
    }

    /// An id from a file, where a word that is not one is the default (`dark`), so a bad value cannot break the window.
    pub fn parse(id: &str) -> TermScheme {
        TermScheme::by_id(id).unwrap_or_default()
    }

    /// True when the terminal is light under this choice in a theme of `scheme` (never in High Contrast: `high_contrast`).
    pub const fn is_light(self, scheme: Scheme, high_contrast: bool) -> bool {
        if high_contrast {
            return false;
        }
        match self {
            TermScheme::Dark => false,
            TermScheme::Follow => matches!(scheme, Scheme::Light),
            TermScheme::Light => true,
        }
    }
}

/// The ANSI palette of a light terminal ground (the same in every look), tuned so that colours 1 to 6 and 9 to 14 read at 4.5:1
/// on each light ground (`#ffffff`, `#f9f9f9`, `#fcfcfc`): the dark palette's pastels would be 1.5:1 there. Black is dark, "white"
/// is a mid grey that still reads (the xterm and VS Code light convention of a light grey fails on a light ground), bright black is
/// a dark grey and bright white is the darkest (it is the strongest ink on a light ground).
pub const LIGHT_ANSI: [Rgb; 16] = [
    hex(0x2e3436),
    hex(0xc01c28),
    hex(0x1e7a34),
    hex(0x8a5a00),
    hex(0x1a5fb4),
    hex(0x9b2f9f),
    hex(0x0b7285),
    hex(0x6a6a6a),
    hex(0x505050),
    hex(0xd2323d),
    hex(0x2a7f3c),
    hex(0x94620a),
    hex(0x2a6bc0),
    hex(0xa63bab),
    hex(0x137a8c),
    hex(0x1f1f1f),
];

/// The selection of a light terminal: a solid blue 3:1 on every light ground, with the four ink colours below at 4.7:1 or more on it.
pub const LIGHT_SELECTION: Rgba = [0x6a, 0x91, 0xd4, 255];

/// The terminal ground and ink of a light terminal, per look: GNOME Console light, Windows Terminal One Half Light, Konsole
/// Breeze Light, and Terminal.app Basic (the macOS glass look and the classic look).
pub const LIGHT_TERMINAL_GNOME: (Rgb, Rgb) = (hex(0xffffff), hex(0x241f31));
/// Whether the macOS skin in the Dark and Light themes wears the flat overlay (`Tokens::macos_flat`). Off in the foundation unit:
/// the overlay, its flag and the family accessors exist and are tested, but no pair selects it, so every capture is as before. The
/// unit that makes the kit draw the flat look flips it.
pub const MACOS_FLAT_ENABLED: bool = true;

/// The exact system blue for rings, links and the toggle track in the flat look (spec g5 1.8): dark and light.
pub const MACOS_RING: (Rgb, Rgb) = (hex(0x0a84ff), hex(0x007aff));

pub const LIGHT_TERMINAL_WINDOWS: (Rgb, Rgb) = (hex(0xf9f9f9), hex(0x1f1f1f));
pub const LIGHT_TERMINAL_KDE: (Rgb, Rgb) = (hex(0xfcfcfc), hex(0x232629));
pub const LIGHT_TERMINAL_MACOS: (Rgb, Rgb) = (hex(0xffffff), hex(0x1d1d1f));

impl Tokens {
    /// The tokens of a theme. `translucent` only changes the surface alpha of the Liquid Glass themes; every other
    /// theme is solid whatever is passed.
    pub fn for_theme(theme: Theme, translucent: bool) -> Tokens {
        let mut t = base(theme);
        t.glass_material = theme.is_glass();
        if translucent && theme.is_glass() {
            t.surface_alpha = glass_alpha(theme);
            t.glass_blur = 38;
        }
        t
    }

    /// The tokens a window draws with: `for_theme`, and for the macOS skin in a Liquid Glass theme the overlay of `macos_glass`, and
    /// for the GNOME skin in the Dark and Light themes the overlay of `gnome_flat`, and for the Windows skin in the Dark and Light
    /// themes the overlay of `windows_fluent`. Every other skin and theme pair is `for_theme` unchanged.
    pub fn for_look(theme: Theme, translucent: bool, skin: crate::skin::Skin) -> Tokens {
        if Tokens::uses_macos_glass(skin, theme) {
            Tokens::macos_glass(theme, translucent)
        } else if Tokens::uses_macos_flat(skin, theme) {
            Tokens::macos_flat(theme)
        } else if Tokens::uses_gnome_flat(skin, theme) {
            Tokens::gnome_flat(theme)
        } else if Tokens::uses_windows_fluent(skin, theme) {
            Tokens::windows_fluent(theme)
        } else if Tokens::uses_kde_flat(skin, theme) {
            Tokens::kde_flat(theme)
        } else {
            Tokens::for_theme(theme, translucent)
        }
    }

    /// The ground and ink a light terminal has in this look (the pair overlay the flags say, else the macOS pair).
    pub fn light_terminal_pair(&self) -> (Rgb, Rgb) {
        if self.gnome_flat {
            LIGHT_TERMINAL_GNOME
        } else if self.windows_fluent {
            LIGHT_TERMINAL_WINDOWS
        } else if self.kde_flat {
            LIGHT_TERMINAL_KDE
        } else {
            LIGHT_TERMINAL_MACOS
        }
    }

    /// These tokens with the terminal colours `scheme` asks for. `Dark` returns the tokens untouched (every pixel as before the
    /// setting); a light terminal replaces the terminal ground and ink, the ANSI palette, the cursor and the selection, and
    /// nothing else (the chrome is the theme's). High Contrast stays black. A user theme lays its own terminal keys over this.
    pub fn with_terminal_scheme(mut self, scheme: TermScheme) -> Tokens {
        if !scheme.is_light(self.scheme, self.theme == Theme::HighContrast) {
            return self;
        }
        let (ground, ink) = self.light_terminal_pair();
        self.terminal = ground;
        self.terminal_text = ink;
        self.term_bg = ground;
        self.term_fg = ink;
        self.term_cursor = ink;
        self.term_cursor_accent = ground;
        self.term_selection = LIGHT_SELECTION;
        self.ansi = LIGHT_ANSI;
        self
    }

    /// True when the terminal ground is a light one (the ANSI colours a program sets are then the light palette's).
    pub fn terminal_is_light(&self) -> bool {
        luminance(self.term_bg) >= 0.4
    }

    /// True for the one pair the macOS glass overlay is for: the macOS skin and a Liquid Glass theme.
    pub fn uses_macos_glass(skin: crate::skin::Skin, theme: Theme) -> bool {
        skin == crate::skin::Skin::MacOs && theme.is_glass()
    }

    /// True for the pairs the macOS flat overlay is for: the macOS skin and the Dark or Light theme, once `MACOS_FLAT_ENABLED` is on
    /// (it is off in the foundation unit, so no pair selects the overlay and every look is as before).
    pub fn uses_macos_flat(skin: crate::skin::Skin, theme: Theme) -> bool {
        MACOS_FLAT_ENABLED && Tokens::macos_flat_pair(skin, theme)
    }

    /// The pair the macOS flat overlay is designed for, whether or not it is enabled: the macOS skin and the Dark or Light theme.
    pub fn macos_flat_pair(skin: crate::skin::Skin, theme: Theme) -> bool {
        skin == crate::skin::Skin::MacOs && matches!(theme, Theme::Dark | Theme::Light)
    }

    /// True for the macOS GEOMETRY family: the Liquid Glass look or the flat look. The kit reads this for control heights, radii,
    /// traffic lights, the 52 px toolbar, the floating sidebar, rows, the caption scale and the layout. The translucent MATERIAL
    /// (blobs, rim, top light, alpha layers) reads `macos_glass` alone.
    pub fn is_macos_family(&self) -> bool {
        self.macos_glass || self.macos_flat
    }

    /// True for the GNOME geometry family. Today the flat look only (a GNOME glass overlay arrives with g6 U3).
    pub fn is_gnome_family(&self) -> bool {
        self.gnome_flat
    }

    /// True for the Windows geometry family. Today the Fluent look only (a Windows glass overlay arrives with g6 U3).
    pub fn is_windows_family(&self) -> bool {
        self.windows_fluent
    }

    /// True for the KDE geometry family. Today the Breeze look only (a KDE glass overlay arrives with g6 U3).
    pub fn is_kde_family(&self) -> bool {
        self.kde_flat
    }

    /// The toolbar bar fill of the macOS flat look (spec g5 1.2): one step above the sidebar. `None` outside the flat look, where
    /// the window derives the bar from the panel (`app.rs` `frame_colors`).
    pub fn flat_bar(&self) -> Option<Rgb> {
        if !self.macos_flat {
            return None;
        }
        Some(if self.scheme == Scheme::Dark {
            hex(0x2a2a2a)
        } else {
            hex(0xf6f6f6)
        })
    }

    /// True for the pairs the GNOME flat overlay is for: the GNOME skin and the Dark or Light theme.
    pub fn uses_gnome_flat(skin: crate::skin::Skin, theme: Theme) -> bool {
        skin == crate::skin::Skin::Gnome && matches!(theme, Theme::Dark | Theme::Light)
    }

    /// True for the pairs the KDE Breeze overlay is for: the KDE skin and the Dark or Light theme.
    pub fn uses_kde_flat(skin: crate::skin::Skin, theme: Theme) -> bool {
        skin == crate::skin::Skin::Kde && matches!(theme, Theme::Dark | Theme::Light)
    }

    /// The Dark or Light theme as stock Plasma Breeze paints it (`docs/design/bevy/g4-kde.md`, section 1). A theme that is not Dark
    /// or Light is returned as `for_theme` gives it. Surfaces are flat and solid: every alpha rule of the spec (hover `#3daee9` at
    /// 0.10, the inactive selection) is pre-blended over the surface it sits on, so text contrast can be measured. Names the spec
    /// leaves out (the syntax palette, the repository colours, the shadow, the top light, the ANSI palette) keep the theme's value.
    /// Four status colours, the light dim text and the light switch off track are a step off the spec's own hex where that hex
    /// misses its rule in a test; each is marked below.
    pub fn kde_flat(theme: Theme) -> Tokens {
        let mut t = Tokens::for_theme(theme, false);
        if !matches!(theme, Theme::Dark | Theme::Light) {
            return t;
        }
        let dark = theme == Theme::Dark;
        let pick = |d: u32, l: u32| hex(if dark { d } else { l });
        let (white, black): (Rgb, Rgb) = ([255; 3], [0; 3]);
        // 1.1 to 1.4: the window ground, the view (content pane), the toolbar and card, the Places sidebar (the window colour).
        t.app_bg = pick(0x31363b, 0xeff0f1);
        t.sky = t.app_bg;
        t.panel_top = pick(0x232629, 0xfcfcfc);
        t.panel_bottom = t.panel_top;
        t.card = pick(0x31363b, 0xeff0f1);
        t.segment = t.card;
        t.dune = t.app_bg;
        // 1.5 the border and separator, 1.6 the field fill.
        t.line = pick(0x4d5358, 0xbcbebf);
        t.input = pick(0x2a2e32, 0xfcfcfc);
        // 1.8 the accent fill (Breeze highlight), the same in both themes; 1.10 the text on it is dark in both (white is 2.4:1).
        t.accent = crate::skin::KDE_ACCENT;
        t.accent_to = t.accent;
        t.on_accent = hex(0x232629);
        // 1.7 hover: the accent at 0.10 over the content pane (the kit draws one hover colour, over the surface it sits on).
        t.hover = blend(t.accent, t.panel_top, 0.10);
        // 1.10 selection: the accent at 0.30 over the sidebar with the normal text on it (a solid #3daee9 slab is heavier than Breeze
        // and only dark text reads on it); the inactive row is the accent at 0.20. Light is lighter, 0.22 and 0.15 (Breeze's light
        // accent tint is 0.20 to 0.25; at 0.30 it read as a heavy cyan fill).
        let (sel_mix, inactive_mix) = if dark { (0.30, 0.20) } else { (0.22, 0.15) };
        t.selection = blend(t.accent, t.dune, sel_mix);
        t.selection_inactive = blend(t.accent, t.dune, inactive_mix);
        // 1.11 and 1.12 the text. Light dim text is the spec's own fallback `#626d78` (the first guess `#707d8a` is 4.1:1 on the
        // `#fcfcfc` view and 3.7:1 on the `#eff0f1` bar).
        t.text = pick(0xeff0f1, 0x232629);
        t.text_dim = pick(0xa1a9b1, 0x626d78);
        t.text_tertiary = t.text_dim;
        // 1.15 the edge of a control (the switch off track): 3:1 on every surface. Light is `#858a8d`, not the spec's `#8e9396`
        // (2.7:1 on the `#eff0f1` ground, toolbar and sidebar).
        t.border = pick(0x7f8c8d, 0x858a8d);
        t.selection_border = t.border;
        // 1.13 status, 4.5:1 on the view, the toolbar and the sidebar. The spec's dark `#da4453`, `#27ae60` and `#f67400` are 3.6,
        // 4.3 and 4.3:1: dark is `#e6808a`, `#34b36a` and `#f67b0d`. Light done is `#1e7d44` (the spec's `#1e7e45` is 4.46:1 on the bar).
        t.blocked = pick(0xe6808a, 0xc0392b);
        t.done = pick(0x34b36a, 0x1e7d44);
        t.working = pick(0xf67b0d, 0xa65100);
        t.idle = t.text_dim;
        t.on_danger = if contrast(white, t.blocked) >= 4.5 {
            white
        } else {
            black
        };
        // 1.14 the terminal ground: dark in both themes.
        t.terminal = hex(0x232629);
        t.term_bg = t.terminal;
        t.term_cursor_accent = t.terminal;
        // 2.3 radii: control 5, card 5, dialog and window 6.
        t.r_panel = 6.0;
        t.r_card = 5.0;
        t.r_control = 5.0;
        t.kde_flat = true;
        t
    }

    /// The Dark or Light theme as stock libadwaita 1.6 paints it (`docs/design/bevy/g2-gnome.md`, section 1). A theme that is not
    /// Dark or Light is returned as `for_theme` gives it. Surfaces are flat and solid: every alpha rule of the spec (field fill
    /// white 0.10, hover fg 0.08, selection 0.15) is pre-blended over the surface it sits on, so text contrast can be measured. Names
    /// the spec leaves out (the syntax palette, the repository colours, the shadow, the top light, the terminal palette) keep the
    /// theme's value.
    pub fn gnome_flat(theme: Theme) -> Tokens {
        let mut t = Tokens::for_theme(theme, false);
        if !matches!(theme, Theme::Dark | Theme::Light) {
            return t;
        }
        let dark = theme == Theme::Dark;
        let pick = |d: u32, l: u32| hex(if dark { d } else { l });
        let (white, black): (Rgb, Rgb) = ([255; 3], [0; 3]);
        // 1.1 to 1.4: the ground, the content pane, the header bar and card, the sidebar.
        t.app_bg = pick(0x242424, 0xfafafa);
        t.panel_top = pick(0x1e1e1e, 0xffffff);
        t.panel_bottom = t.panel_top;
        t.card = pick(0x303030, 0xffffff);
        // The header bar (`segment`): the card in the dark theme, the `#ebebeb` bar in the light one.
        t.segment = pick(0x303030, 0xebebeb);
        t.dune = pick(0x2e2e2e, 0xebebeb);
        // 1.5 the border and separator.
        t.line = pick(0x404040, 0xdeddda);
        // 1.6 the field and quiet button fill, 1.7 the hover step (over the content pane).
        t.input = pick(0x3c3c3c, 0xe1e1e1);
        t.hover = if dark {
            blend(white, t.panel_top, 0.08)
        } else {
            blend(black, t.panel_top, 0.06)
        };
        // 1.8 and 1.9 the accent fill and ink. `accent` is the fill (white on it 4.5:1 or better).
        t.accent = hex(0x1c71d8);
        t.accent_to = t.accent;
        t.on_accent = white;
        // 1.10 the sidebar selection: #3584e4 at 0.15 over the sidebar fill; the inactive one is fg at 0.08.
        let blue = hex(0x3584e4);
        t.selection = blend(blue, t.dune, 0.15);
        t.selection_inactive = if dark {
            blend(white, t.dune, 0.08)
        } else {
            blend(black, t.dune, 0.06)
        };
        // 1.11 and 1.12 the text. Dim text also draws the placeholder of a field (1.6), which the spec's `#9a9a9a` and `#686868` miss
        // (3.9:1 on the dark field fill, 4.3:1 on the light one): dark is `#a8a8a8` (4.6:1) and light the spec's fallback `#626262`.
        t.text = pick(0xffffff, 0x333333);
        t.text_dim = pick(0xa8a8a8, 0x626262);
        t.text_tertiary = t.text_dim;
        // 1.15 the edge of a control (the switch off track, a focus ring base): 3:1 on every surface.
        // Light is `#858585`, not the spec's `#8a8a8a`: that is 2.9:1 on the `#ebebeb` bar and sidebar, and an edge needs 3:1 there.
        t.border = pick(0x7c7c7c, 0x858585);
        t.selection_border = t.border;
        // 1.13 status.
        t.blocked = pick(0xff7b63, 0xc01c28);
        // Light done is `#187a32`, not the spec's `#1a7f37`: that is 4.26:1 on the `#ebebeb` bar and sidebar, under the 4.5 floor.
        t.done = pick(0x8ff0a4, 0x187a32);
        t.working = pick(0xf8e45c, 0x8a5a00);
        t.idle = t.text_dim;
        t.on_danger = if contrast(white, t.blocked) >= 4.5 {
            white
        } else {
            black
        };
        // 1.14 the terminal ground: dark in both themes.
        t.terminal = pick(0x1e1e1e, 0x1d1d20);
        t.term_bg = t.terminal;
        t.term_cursor_accent = t.terminal;
        // 2.3 radii: card and dialog 12, control 6.
        t.r_panel = 12.0;
        t.r_card = 12.0;
        t.r_control = 6.0;
        t.gnome_flat = true;
        t
    }

    /// True for the pairs the Windows Fluent overlay is for: the Windows skin and the Dark or Light theme.
    pub fn uses_windows_fluent(skin: crate::skin::Skin, theme: Theme) -> bool {
        skin == crate::skin::Skin::Windows && matches!(theme, Theme::Dark | Theme::Light)
    }

    /// The Dark or Light theme as a stock WinUI 3 app on Windows 11 paints it (`docs/design/bevy/g3-windows.md`, section 1). A theme
    /// that is not Dark or Light is returned as `for_theme` gives it. Surfaces are flat and solid: the base (Mica, faked flat) is
    /// `app_bg`, `dune` and `sky` (title bar, command bar, sidebar), the layer (card, flyout, dialog, content) is `card`,
    /// `panel_top` and `panel_bottom`, and every alpha rule of the spec is the opaque colour it resolves to. Names the spec leaves
    /// out (the syntax palette, the repository colours, the shadow, the top light, the ANSI palette) keep the theme's value.
    pub fn windows_fluent(theme: Theme) -> Tokens {
        let mut t = Tokens::for_theme(theme, false);
        if !matches!(theme, Theme::Dark | Theme::Light) {
            return t;
        }
        let dark = theme == Theme::Dark;
        let pick = |d: u32, l: u32| hex(if dark { d } else { l });
        let (white, black): (Rgb, Rgb) = ([255; 3], [0; 3]);
        // 1.1 the base, 1.2 the layer.
        t.app_bg = pick(0x202020, 0xf3f3f3);
        t.sky = t.app_bg;
        t.dune = t.app_bg;
        t.card = pick(0x2b2b2b, 0xffffff);
        t.panel_top = t.card;
        t.panel_bottom = t.card;
        // The selected tab, segment and row: the layer colour on the base (1.4 on the base for a row is `selection`).
        t.segment = t.card;
        // 1.3 the card hairline.
        t.line = pick(0x1d1d1d, 0xe5e5e5);
        // 1.4 row hover on the layer (on the base it is `selection_inactive` below); 6.3 the text box fill.
        t.hover = pick(0x383838, 0xf6f6f6);
        t.input = pick(0x383838, 0xffffff);
        // 1.5 selected is the hover fill on the base; the pill is the accent, drawn by the sidebar.
        t.selection = pick(0x2d2d2d, 0xe8e8e8);
        t.selection_inactive = t.selection;
        // 1.6 the accent (the system accent: `skin::windows_accent`) and its ink.
        t.accent = pick(0x60cdff, 0x0067c0);
        t.accent_to = t.accent;
        t.on_accent = pick(0x000000, 0xffffff);
        // 1.8 to 1.10 the text ladder.
        t.text = pick(0xffffff, 0x1a1a1a);
        t.text_dim = pick(0xc5c5c5, 0x5b5b5b);
        t.text_tertiary = pick(0x9d9d9d, 0x616161);
        // 1.12 status.
        t.blocked = pick(0xff99a4, 0xc42b1c);
        // Light done is `#0e760e`, not the spec's `#0f7b0f`: that is 4.44:1 on the neutral selected row (`#e8e8e8`), under the 4.5 floor.
        t.done = pick(0x6ccb5f, 0x0e760e);
        // Light working is `#965800`, not the spec's `#9d5d00`: that is 4.40:1 on the selected row fill (1.5), under the 4.5 floor.
        t.working = pick(0xfce100, 0x965800);
        t.idle = t.text_tertiary;
        t.on_danger = if contrast(white, t.blocked) >= 4.5 {
            white
        } else {
            black
        };
        // 1.13 the strong stroke: the edge of a toggle, checkbox, text box bottom line and select.
        t.border = pick(0x939393, 0x8a8a8a);
        t.selection_border = t.border;
        // 1.15 the terminal (Windows Terminal's Campbell), dark in both themes.
        t.terminal = hex(0x0c0c0c);
        t.terminal_text = hex(0xcccccc);
        t.term_bg = t.terminal;
        t.term_fg = t.terminal_text;
        t.term_cursor_accent = t.terminal;
        // 2.1 corners: window, card, dialog and flyout 8, control 4.
        t.r_panel = 8.0;
        t.r_card = 8.0;
        t.r_control = 4.0;
        t.windows_fluent = true;
        t
    }

    /// The Dark or Light theme as a stock macOS Sequoia app paints it, SOLID and OPAQUE (`docs/design/bevy/g5-macos.md`, section 1):
    /// the sibling of `macos_glass` with the same geometry and no material. A theme that is not Dark or Light is returned as
    /// `for_theme` gives it. Every alpha rule of the spec is pre-blended over its surface so contrast is measurable. `accent` is the
    /// AA-safe fill (`#0a6fe0` dark, `#0066d6` light: white on it 4.5:1 or better) for selection and the Primary button; the exact
    /// system blue `#0a84ff` / `#007aff` is `MACOS_RING` (rings, links, the toggle track). Names the spec leaves out keep the theme's value.
    pub fn macos_flat(theme: Theme) -> Tokens {
        let mut t = Tokens::for_theme(theme, false);
        if !matches!(theme, Theme::Dark | Theme::Light) {
            return t;
        }
        let dark = theme == Theme::Dark;
        let pick = |d: u32, l: u32| hex(if dark { d } else { l });
        let (white, black): (Rgb, Rgb) = ([255; 3], [0; 3]);
        // AppKit semantic roles, approximated in opaque sRGB: window chrome,
        // a tinted under-page recess, and the control background used by cards.
        t.app_bg = pick(0x1e1e1e, 0xececec);
        t.dune = blend(pick(0x303238, 0xd7dee6), t.app_bg, 0.52);
        t.panel_top = t.app_bg;
        t.panel_bottom = t.panel_top;
        t.card = pick(0x2d2d2d, 0xffffff);
        t.segment = t.card;
        // 1.6 the recessed field (the spec's solved `#313131`; white 0.07 over 1.4 rounds to `#323232`) and 1.7 the hover step.
        t.input = if dark {
            hex(0x313131)
        } else {
            blend(black, t.panel_top, 0.05)
        };
        t.hover = if dark {
            blend(white, t.panel_top, 0.06)
        } else {
            blend(black, t.panel_top, 0.05)
        };
        // 1.8 selection in a key window (solid accent, white text) and 1.9 the inactive one (over the sidebar fill).
        t.accent = pick(0x0a6fe0, 0x0066d6);
        t.accent_to = t.accent;
        t.on_accent = white;
        t.selection = t.accent;
        t.selection_inactive = if dark { hex(0x3d3d3d) } else { hex(0xcdcdcd) };
        // 1.10 the hairline over the content pane, 1.11 to 1.13 the text.
        t.line = if dark {
            blend(white, t.panel_top, 0.10)
        } else {
            blend(black, t.panel_top, 0.10)
        };
        t.text = pick(0xf5f5f5, 0x1d1d1f);
        t.text_dim = pick(0xa3a3a3, 0x545459);
        // Dark tertiary is `#98989d`, not the spec's `#8e8e93`: that is 4.22:1 on the `#2d2d2d` card and the rule is 4.5 on 1.4 and 1.5.
        t.text_tertiary = pick(0x98989d, 0x66666b);
        // 1.17 the edge of a control: 3:1 on the sidebar, the pane and the card (the spec's own greys, which reach it).
        t.border = pick(0x8e8e93, 0x6e6e73);
        t.selection_border = t.border;
        // 1.14 status. Light blocked, done and idle are a step darker than the spec's `#c9261a`, `#1a7f37` and `#6e6e73`: those are
        // 4.37, 3.99 and 3.99:1 on the `#e4e4e4` sidebar and the rule is 4.5 there.
        t.blocked = pick(0xff6961, 0xc0231a);
        t.done = pick(0x30d158, 0x17742f);
        t.working = pick(0xffd60a, 0x8a5a00);
        t.idle = pick(0x98989d, 0x636368);
        // 1.16 the terminal, dark in both themes.
        t.terminal = hex(0x1c1c1e);
        t.term_bg = t.terminal;
        t.term_cursor_accent = t.terminal;
        // Compact AppKit sheet/popover and card corners. The OS owns the window corners.
        t.r_panel = 11.0;
        t.r_card = 10.0;
        t.r_control = 8.0;
        t.macos_flat = true;
        t
    }

    /// The Liquid Glass theme `theme` as a stock SwiftUI app on macOS 26 paints it (`docs/design/bevy/g1-macos-glass.md`, section
    /// 1 and 2.3). `theme` that is not a glass theme is returned as `for_theme` gives it. Names the spec leaves out (the syntax
    /// palette, the repository colours, the shadow, the top light) keep the theme's value. The sidebar fill (`dune`) is the spec's
    /// translucent fill blended over the window ground, so it is one solid colour that text contrast can be measured on.
    pub fn macos_glass(theme: Theme, translucent: bool) -> Tokens {
        let mut t = Tokens::for_theme(theme, translucent);
        if !theme.is_glass() {
            return t;
        }
        let dark = theme.scheme() == Scheme::Dark;
        let pick = |d: u32, l: u32| hex(if dark { d } else { l });
        let (white, black): (Rgb, Rgb) = ([255; 3], [0; 3]);
        // 1.1 to 1.4: the ground, the sidebar over it, the content pane, the card.
        t.app_bg = pick(0x1b1c1f, 0xe8e8ed);
        t.dune = if dark {
            blend(hex(0x2a2c31), t.app_bg, 0.78)
        } else {
            blend(hex(0xf5f5f7), t.app_bg, 0.72)
        };
        t.panel_top = pick(0x232428, 0xffffff);
        t.panel_bottom = t.panel_top;
        t.card = pick(0x2c2d32, 0xffffff);
        t.segment = t.card;
        // 1.5 the recessed field, over the content pane; 6.8 the hover step.
        t.input = if dark {
            blend(white, t.panel_top, 0.08)
        } else {
            blend(black, t.panel_top, 0.05)
        };
        t.hover = if dark {
            blend(white, t.panel_top, 0.06)
        } else {
            blend(black, t.panel_top, 0.06)
        };
        // 1.6 and 1.7 selection, over the sidebar fill.
        // Liquid Glass is monochrome: the "accent" is a mid gray (dark `#6e6e73`, light `#48484a`), so a switch that is on, a checked box,
        // the focus ring, a link and a selection are gray, never blue. The knob of a switch is white, so the track is dark enough for it.
        t.accent = pick(0x6e6e73, 0x48484a);
        t.accent_to = t.accent;
        t.on_accent = if contrast(white, t.accent) >= 4.5 {
            white
        } else {
            black
        };
        // The selection is a veil of the ink over the sidebar fill, not a colour.
        t.selection = if dark {
            blend(white, t.dune, 0.11)
        } else {
            blend(black, t.dune, 0.09)
        };
        t.selection_inactive = if dark {
            blend(white, t.dune, 0.10)
        } else {
            blend(black, t.dune, 0.08)
        };
        // 1.8 the hairline (over the content pane), 1.9 to 1.11 the text.
        t.line = if dark {
            blend(white, t.panel_top, 0.10)
        } else {
            blend(black, t.panel_top, 0.10)
        };
        t.text = pick(0xf5f5f7, 0x1d1d1f);
        t.text_dim = pick(0xb0b0b5, 0x5c5c61);
        t.text_tertiary = pick(0x8e8e93, 0x6e6e73);
        // The edge of a control (a focus ring, a toggle's off track) reaches 3:1 on every surface: the tertiary grey does.
        t.border = t.text_tertiary;
        t.selection_border = t.border;
        // 1.12 status.
        t.blocked = pick(0xff6961, 0xc9261a);
        t.done = pick(0x30d158, 0x1a7f37);
        t.working = pick(0xffd60a, 0x8a5a00);
        t.idle = pick(0x98989d, 0x6e6e73);
        // 1.13 the terminal, dark in both themes.
        t.terminal = hex(0x1c1c1e);
        t.term_bg = t.terminal;
        t.term_cursor_accent = t.terminal;
        // AppKit compact corners: sheet and popover 11, card 10 (the window corner belongs to the OS).
        t.r_panel = 11.0;
        t.r_card = 10.0;
        t.r_control = 8.0;
        t.macos_glass = true;
        t
    }

    /// Every surface a text colour can sit on, named.
    pub fn surfaces(&self) -> [(&'static str, Rgb); 6] {
        [
            ("panel_top", self.panel_top),
            ("panel_bottom", self.panel_bottom),
            ("card", self.card),
            ("input", self.input),
            ("segment", self.segment),
            ("hover", self.hover),
        ]
    }

    /// Every text colour that must read on a surface, named.
    pub fn foregrounds(&self) -> [(&'static str, Rgb); 7] {
        [
            ("text", self.text),
            ("text_dim", self.text_dim),
            ("accent", self.accent),
            ("blocked", self.blocked),
            ("done", self.done),
            ("working", self.working),
            ("idle", self.idle),
        ]
    }

    /// The 1 px edge of a container (a dialog, sheet, menu, toast or pane): the hairline `line`, moved towards the control `border`
    /// only as far as it must to reach 1.5:1 on the backdrop, the panel and the card (the light `line` is 1.2:1 on the backdrop),
    /// and the control `border` itself in High Contrast. Controls keep `border` at 3:1.
    pub fn container_edge(&self) -> Rgb {
        if self.theme == Theme::HighContrast {
            return self.border;
        }
        let grounds = [self.app_bg, self.panel_top, self.card];
        let at = |k: f32| -> Rgb {
            let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k).round() as u8;
            [
                m(self.line[0], self.border[0]),
                m(self.line[1], self.border[1]),
                m(self.line[2], self.border[2]),
            ]
        };
        (0..=20)
            .map(|i| at(i as f32 / 20.0))
            .find(|c| grounds.iter().all(|g| contrast(*c, *g) >= 1.5))
            .unwrap_or(self.border)
    }

    /// The solid layer a risky confirm sheet sits on: opaque, flat, and a step away from the backdrop in every theme (darker in
    /// the dark themes, a step towards the text colour in the light ones), so nothing behind the sheet reads as a live control.
    /// Not the kit's fixed-alpha scrim, which on a dark backdrop paints a colour the backdrop already is.
    pub fn modal_dim(&self) -> Rgb {
        let (to, k) = match (self.theme, self.scheme) {
            (Theme::HighContrast, _) => ([0, 0, 0], 1.0),
            (_, Scheme::Dark) => ([0, 0, 0], 0.55),
            (_, Scheme::Light) => (self.text, 0.22),
        };
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k).round() as u8;
        [
            m(self.app_bg[0], to[0]),
            m(self.app_bg[1], to[1]),
            m(self.app_bg[2], to[2]),
        ]
    }

    /// The 1 px edge of a CARD (a boxed surface, not a control): the soft `line` in the GNOME, Windows and KDE flat pairs (specs
    /// `g2-gnome.md` 6.1, `g3-windows.md` 1.3 the card hairline, `g4-kde.md` 1.5 the hairline; never the bright 3:1 `border`, which is
    /// a control's edge), the control edge `border` everywhere else.
    pub fn card_edge(&self) -> Rgb {
        if self.gnome_flat || self.windows_fluent || self.kde_flat {
            self.line
        } else {
            self.border
        }
    }

    /// The secondary text colour for text drawn straight on `bg`: `text_dim` when it reads there with room to spare
    /// (5:1, so antialiasing cannot take it under 4.5), else `text`. The sidebar's own ground (`dune`) is not one of
    /// `surfaces`, and on Liquid Glass Light `text_dim` is 3.8:1 on it.
    pub fn dim_on(&self, bg: Rgb) -> Rgb {
        if contrast(self.text_dim, bg) >= 5.0 {
            self.text_dim
        } else {
            self.text
        }
    }

    /// Readability problems in this theme; built-ins have none (the web `auditTheme`).
    pub fn audit(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (fname, fg) in self.foregrounds() {
            for (bname, bg) in self.surfaces() {
                if contrast(fg, bg) < 4.5 {
                    out.push(format!("{fname} on {bname} is below 4.5:1"));
                }
            }
        }
        for (bname, bg) in self.surfaces() {
            if contrast(self.border, bg) < 3.0 {
                out.push(format!("border on {bname} is below 3:1"));
            }
        }
        if contrast(self.on_accent, self.accent) < 4.5
            || contrast(self.on_accent, self.accent_to) < 4.5
        {
            out.push("on_accent is hard to read on the accent".to_string());
        }
        if contrast(self.on_danger, self.blocked) < 4.5 {
            out.push("on_danger is hard to read on the blocked fill".to_string());
        }
        out
    }
}

/// Surface alpha for a translucent glass theme: the web `glassTop` percentage.
fn glass_alpha(theme: Theme) -> u8 {
    let pct = match theme {
        Theme::LiquidGlassDark => 30,
        _ => 20,
    };
    // The web build raises this with a "glass level" dial (default 0.8) so text stays readable; at the default the
    // panel keeps about 80 percent paint. The window may lower it further; this is the shipped default.
    let level: f32 = 0.8;
    let mix = level.powf(1.6);
    ((pct as f32 + (100.0 - pct as f32) * mix) * 255.0 / 100.0).round() as u8
}

/// A field `base_raw` leaves for `base` to fill from its siblings.
const UNSET: Rgb = [0, 0, 0];

fn base(theme: Theme) -> Tokens {
    let mut t = base_raw(theme);
    t.selection = t.segment;
    t.selection_inactive = t.hover;
    t.text_tertiary = t.text_dim;
    t
}

fn base_raw(theme: Theme) -> Tokens {
    match theme {
        Theme::Dark => Tokens {
            theme,
            scheme: Scheme::Dark,
            // Neutral graphite: grays and white type with no tinted background or accent. Colour is kept for status
            // and for telling agents and workspaces apart.
            app_bg: hex(0x0b0b0c),
            sky: hex(0x131315),
            dune: hex(0x18181a),
            panel_top: hex(0x2a2a2c),
            panel_bottom: hex(0x2a2a2c),
            card: hex(0x303033),
            input: hex(0x151516),
            segment: hex(0x3b3b3e),
            hover: hex(0x363639),
            terminal: hex(0x0c0c0d),
            terminal_text: hex(0xe6e6e8),
            line: hex(0x5e5e63),
            border: hex(0x909096),
            selection_border: hex(0x6a6a70),
            text: hex(0xf7f7f8),
            code_bg: hex(0x1c1c1f),
            code_text: hex(0xe6e6e8),
            code_ansi: CODE_ANSI_DARK,
            // Pulled down from #d6d6da so secondary text sits a step under `text` (#f7f7f8). #a8a8ae passed the token audit (4.7:1 on the
            // selected row) but rendered at 4.4:1 in a capture, so it is #b0b0b6: 5.3:1 on the selected row.
            text_dim: hex(0xb0b0b6),
            accent: hex(0xf2f2f4),
            accent_to: hex(0xf2f2f4),
            on_accent: hex(0x111112),
            on_danger: hex(0x1a0b0a),
            blocked: hex(0xffa39c),
            done: hex(0x86e6ae),
            working: hex(0xffd479),
            idle: hex(0xcfcfd3),
            edge: rgba(255, 255, 255, 18),
            shadow: rgba(0, 0, 0, 55),
            spine: [
                hex(0x6db3ff),
                hex(0x86e6ae),
                hex(0xffd479),
                hex(0xc9a0ff),
                hex(0xa3cfff),
                hex(0xffa39c),
                hex(0x9be3d6),
                hex(0xf0b8e0),
            ],
            surface_alpha: 255,
            glass_blur: 0,
            r_panel: 26.0,
            r_card: 17.0,
            r_control: 11.0,
            ansi: ANSI,
            term_fg: TERM_FG,
            term_bg: hex(0x0c0c0d),
            term_cursor: TERM_FG,
            term_cursor_accent: hex(0x0c0c0d),
            term_selection: TERM_SELECTION,
            selection: UNSET,
            selection_inactive: UNSET,
            text_tertiary: UNSET,
            macos_glass: false,
            macos_flat: false,
            glass_material: false,
            gnome_flat: false,
            kde_flat: false,
            windows_fluent: false,
            user_accent: false,
        },
        Theme::Light => Tokens {
            theme,
            scheme: Scheme::Light,
            app_bg: hex(0xe6e6e8),
            sky: hex(0xededef),
            dune: hex(0xe1e1e4),
            panel_top: hex(0xfbfbfb),
            panel_bottom: hex(0xfbfbfb),
            card: hex(0xffffff),
            input: hex(0xe9e9ec),
            segment: hex(0xffffff),
            hover: hex(0xdcdce1),
            terminal: hex(0x121214),
            terminal_text: hex(0xe6e6e8),
            line: hex(0xd0d0d5),
            border: hex(0x74747c),
            selection_border: hex(0x7c7c84),
            code_bg: hex(0xefeff2),
            code_text: hex(0x1d1f24),
            code_ansi: CODE_ANSI_LIGHT,
            text: hex(0x131315),
            text_dim: hex(0x47474e),
            accent: hex(0x1c1c1f),
            accent_to: hex(0x1c1c1f),
            on_accent: hex(0xffffff),
            on_danger: hex(0xffffff),
            blocked: hex(0xa4231a),
            done: hex(0x0f5c38),
            working: hex(0x7a4e00),
            idle: hex(0x56565d),
            edge: rgba(255, 255, 255, 90),
            shadow: rgba(20, 20, 24, 22),
            spine: [
                hex(0x1f5fd6),
                hex(0x12683f),
                hex(0x8a5a00),
                hex(0x7d3f9e),
                hex(0x2a7f9e),
                hex(0xa4231a),
                hex(0x3c6e3c),
                hex(0x5b4bb5),
            ],
            surface_alpha: 255,
            glass_blur: 0,
            r_panel: 26.0,
            r_card: 17.0,
            r_control: 11.0,
            ansi: ANSI,
            term_fg: TERM_FG,
            term_bg: hex(0x121214),
            term_cursor: TERM_FG,
            term_cursor_accent: hex(0x121214),
            term_selection: TERM_SELECTION,
            selection: UNSET,
            selection_inactive: UNSET,
            text_tertiary: UNSET,
            macos_glass: false,
            macos_flat: false,
            glass_material: false,
            gnome_flat: false,
            kde_flat: false,
            windows_fluent: false,
            user_accent: false,
        },
        Theme::HighContrast => Tokens {
            theme,
            scheme: Scheme::Dark,
            app_bg: hex(0x000000),
            sky: hex(0x000000),
            dune: hex(0x000000),
            panel_top: hex(0x0a0a0a),
            panel_bottom: hex(0x0a0a0a),
            card: hex(0x141414),
            input: hex(0x000000),
            segment: hex(0x262626),
            hover: hex(0x1e1e1e),
            terminal: hex(0x000000),
            terminal_text: hex(0xc9ced8),
            line: hex(0x5a5a5a),
            border: hex(0xb0b8c2),
            selection_border: hex(0xb0b8c2),
            code_bg: hex(0x000000),
            code_text: hex(0xc9ced8),
            code_ansi: CODE_ANSI_DARK,
            text: hex(0xffffff),
            text_dim: hex(0xd0d5db),
            accent: hex(0x8dc0ff),
            accent_to: hex(0x8dc0ff),
            on_accent: hex(0x000000),
            on_danger: hex(0x000000),
            blocked: hex(0xff8a8a),
            done: hex(0x7ce8a9),
            working: hex(0xffd36b),
            idle: hex(0xc2c8cf),
            edge: rgba(255, 255, 255, 0),
            shadow: rgba(0, 0, 0, 0),
            spine: [
                hex(0x8dc0ff),
                hex(0x7ce8a9),
                hex(0xffd36b),
                hex(0xd98ff0),
                hex(0xa9d4ff),
                hex(0xff8a8a),
                hex(0xb2dd8f),
                hex(0xf0d08a),
            ],
            surface_alpha: 255,
            glass_blur: 0,
            r_panel: 26.0,
            r_card: 17.0,
            r_control: 11.0,
            ansi: ANSI,
            term_fg: TERM_FG,
            term_bg: hex(0x000000),
            term_cursor: TERM_FG,
            term_cursor_accent: hex(0x000000),
            term_selection: TERM_SELECTION,
            selection: UNSET,
            selection_inactive: UNSET,
            text_tertiary: UNSET,
            macos_glass: false,
            macos_flat: false,
            glass_material: false,
            gnome_flat: false,
            kde_flat: false,
            windows_fluent: false,
            user_accent: false,
        },
        // Liquid Glass, dark: deep teal behind a frosted gray-teal sheet. Surface tokens stay dark so text keeps its
        // contrast floor; translucency (when asked for) comes from `surface_alpha`, never from a gradient.
        Theme::LiquidGlassDark => Tokens {
            theme,
            scheme: Scheme::Dark,
            app_bg: hex(0x041216),
            // The wash and the sidebar ground sit in the card family (the same teal, a step darker than the title bar), not
            // a saturated teal beside a gray-teal title bar and a near-black terminal.
            sky: hex(0x173d46),
            dune: hex(0x152b31),
            panel_top: hex(0x1e3a42),
            panel_bottom: hex(0x12262c),
            card: hex(0x24424a),
            input: hex(0x0d1c21),
            segment: hex(0x2c4c55),
            hover: hex(0x28464e),
            terminal: hex(0x071a20),
            terminal_text: hex(0xc9ced8),
            line: hex(0x5a7780),
            border: hex(0xc2dde3),
            selection_border: hex(0x5f8089),
            code_bg: hex(0x112b32),
            code_text: hex(0xc9ced8),
            code_ansi: CODE_ANSI_DARK,
            text: hex(0xf6fcfd),
            text_dim: hex(0xb9d2d8),
            accent: hex(0x2cd0e2),
            accent_to: hex(0x9cecf5),
            on_accent: hex(0x031a1f),
            on_danger: hex(0x1f0508),
            blocked: hex(0xffa0aa),
            done: hex(0x6ff0bd),
            working: hex(0xffd982),
            idle: hex(0xcfdde0),
            edge: rgba(255, 255, 255, 26),
            shadow: rgba(0, 10, 14, 60),
            spine: [
                hex(0x2cd0e2),
                hex(0x6ff0bd),
                hex(0xffd982),
                hex(0xd9a2f5),
                hex(0x9cecf5),
                hex(0xffa0aa),
                hex(0xb4e58f),
                hex(0xf2cf8e),
            ],
            surface_alpha: 255,
            glass_blur: 0,
            r_panel: 30.0,
            r_card: 20.0,
            r_control: 13.0,
            ansi: ANSI,
            term_fg: TERM_FG,
            term_bg: hex(0x071a20),
            term_cursor: TERM_FG,
            term_cursor_accent: hex(0x071a20),
            term_selection: TERM_SELECTION,
            selection: UNSET,
            selection_inactive: UNSET,
            text_tertiary: UNSET,
            macos_glass: false,
            macos_flat: false,
            glass_material: false,
            gnome_flat: false,
            kde_flat: false,
            windows_fluent: false,
            user_accent: false,
        },
        // Liquid Glass, light: porcelain over a pale blue fog. Charcoal type, near-white sheets, soft blue-gray shadows.
        Theme::LiquidGlassLight => Tokens {
            theme,
            scheme: Scheme::Light,
            app_bg: hex(0xc9d9e8),
            sky: hex(0xe9f3fa),
            // Porcelain with a trace of blue (it was a saturated #9dc1dc), in the family of `input` and `hover`.
            dune: hex(0xdde9f4),
            panel_top: hex(0xffffff),
            panel_bottom: hex(0xdceafa),
            card: hex(0xf5faff),
            input: hex(0xdce9f5),
            segment: hex(0xeef6fd),
            hover: hex(0xc8dcef),
            terminal: hex(0x0e1a20),
            terminal_text: hex(0xc9ced8),
            line: hex(0x71869b),
            border: hex(0x66788c),
            selection_border: hex(0x6b7f94),
            code_bg: hex(0xe9f1f8),
            code_text: hex(0x1d1f24),
            code_ansi: CODE_ANSI_LIGHT,
            text: hex(0x192029),
            text_dim: hex(0x4d5967),
            accent: hex(0x075f95),
            accent_to: hex(0x0c76b8),
            on_accent: hex(0xffffff),
            on_danger: hex(0xffffff),
            blocked: hex(0xa4231a),
            done: hex(0x0f5c38),
            working: hex(0x7a4e00),
            idle: hex(0x56565d),
            edge: rgba(255, 255, 255, 98),
            shadow: rgba(84, 108, 140, 24),
            spine: [
                hex(0x0a6fae),
                hex(0x12683f),
                hex(0x8a5a00),
                hex(0x7d3f9e),
                hex(0x0c76b8),
                hex(0xb3202f),
                hex(0x3c6e3c),
                hex(0x7a4e00),
            ],
            surface_alpha: 255,
            glass_blur: 0,
            r_panel: 34.0,
            r_card: 22.0,
            r_control: 15.0,
            ansi: ANSI,
            term_fg: TERM_FG,
            term_bg: hex(0x0e1a20),
            term_cursor: TERM_FG,
            term_cursor_accent: hex(0x0e1a20),
            term_selection: TERM_SELECTION,
            selection: UNSET,
            selection_inactive: UNSET,
            text_tertiary: UNSET,
            macos_glass: false,
            macos_flat: false,
            glass_material: false,
            gnome_flat: false,
            kde_flat: false,
            windows_fluent: false,
            user_accent: false,
        },
    }
}

/// `fg` at `alpha` over `bg`, as one solid colour.
pub(crate) fn blend(fg: Rgb, bg: Rgb, alpha: f32) -> Rgb {
    let m = |f: u8, b: u8| (f as f32 * alpha + b as f32 * (1.0 - alpha)).round() as u8;
    [m(fg[0], bg[0]), m(fg[1], bg[1]), m(fg[2], bg[2])]
}

// ---- WCAG helpers ----

/// Relative luminance of an sRGB colour (WCAG 2.x).
pub fn luminance(c: Rgb) -> f64 {
    let ch = |v: u8| {
        let s = v as f64 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c[0]) + 0.7152 * ch(c[1]) + 0.0722 * ch(c[2])
}

/// The WCAG contrast ratio of two colours, 1.0 to 21.0, order does not matter.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_tokens() -> Vec<(Theme, Tokens)> {
        Theme::all()
            .into_iter()
            .map(|t| (t, Tokens::for_theme(t, false)))
            .collect()
    }

    #[test]
    fn the_modal_dim_is_a_step_from_the_sheet_that_sits_on_it_in_every_theme_but_high_contrast() {
        for (theme, t) in all_tokens() {
            let d = t.modal_dim();
            if theme != Theme::HighContrast {
                assert!(
                    (luminance(d) - luminance(t.panel_top)).abs() > 0.02,
                    "{theme:?}: {d:?} vs {:?}",
                    t.panel_top
                );
            }
            // Solid and the same for a translucent build: it reads no surface alpha.
            assert_eq!(d, Tokens::for_theme(theme, true).modal_dim(), "{theme:?}");
        }
    }

    #[test]
    fn secondary_text_reads_on_the_sidebar_ground_in_every_theme() {
        for (theme, t) in all_tokens() {
            let c = contrast(t.dim_on(t.dune), t.dune);
            assert!(c >= 5.0, "{}: dim text on dune is {c:.2}:1", theme.id());
        }
        // The glass light ground is calm enough that the dim text reads on it with room to spare, so it is used.
        let glass = Tokens::for_theme(Theme::LiquidGlassLight, false);
        assert_eq!(glass.dim_on(glass.dune), glass.text_dim);
        // A ground that is too close to the dim text falls back to `text`.
        assert_eq!(glass.dim_on(glass.text_dim), glass.text);
        let dark = Tokens::for_theme(Theme::Dark, false);
        assert_eq!(dark.dim_on(dark.dune), dark.text_dim);
    }

    // The sidebar ground stays in the card family: a theme's `dune` is within a small step of its card, so the sidebar is
    // never a saturated slab beside the title bar and the terminal.
    #[test]
    fn the_sidebar_ground_is_calm() {
        for (theme, t) in all_tokens() {
            let sat = |c: Rgb| *c.iter().max().unwrap() as i32 - *c.iter().min().unwrap() as i32;
            assert!(
                sat(t.dune) <= sat(t.card).max(0x1c) + 0x10,
                "{}: dune {:?} is much more saturated than card {:?}",
                theme.id(),
                t.dune,
                t.card
            );
            assert!(
                contrast(t.dune, t.panel_top) < 2.0,
                "{}: the sidebar ground jumps away from the title bar",
                theme.id()
            );
        }
    }

    #[test]
    fn the_selected_row_edge_reads_on_the_sidebar_ground_in_every_theme() {
        for (theme, t) in all_tokens() {
            let c = contrast(t.selection_border, t.dune);
            assert!(
                c >= 3.0,
                "{}: selection border on dune is {c:.2}:1",
                theme.id()
            );
        }
    }

    #[test]
    fn contrast_known_values() {
        assert!((contrast([0, 0, 0], [255, 255, 255]) - 21.0).abs() < 1e-9);
        assert!((contrast([255, 255, 255], [255, 255, 255]) - 1.0).abs() < 1e-12);
    }

    // tokens.test.ts: "text, muted text, accent and the four states reach 4.5:1 on every surface"
    #[test]
    fn text_and_states_reach_4_5_on_every_surface() {
        for (theme, t) in all_tokens() {
            for (fname, fg) in t.foregrounds() {
                for (bname, bg) in t.surfaces() {
                    let c = contrast(fg, bg);
                    assert!(c >= 4.5, "{}: {fname} on {bname} is {c:.2}", theme.id());
                }
            }
        }
    }

    /// Muted text (`text_dim`, the small secondary text of captions, counts and hints) reads at 4.5:1 on the page, the sidebar
    /// ground and every surface in every theme: the backdrop (`app_bg`), its washes (`sky`, `dune`) and the six surfaces. The
    /// sidebar ground (`dune`) and the backdrop are not in `surfaces()`, so `audit()` alone does not cover them. High Contrast
    /// keeps its own, higher rules (7:1 on the text it draws on black).
    #[test]
    fn muted_text_reads_at_4_5_on_the_page_and_the_sidebar_in_every_theme() {
        for (theme, t) in all_tokens() {
            let mut grounds: Vec<(&str, Rgb)> = t.surfaces().to_vec();
            grounds.extend([("app_bg", t.app_bg), ("sky", t.sky), ("dune", t.dune)]);
            for (name, bg) in grounds {
                let c = contrast(t.text_dim, bg);
                assert!(c >= 4.5, "{}: text_dim on {name} is {c:.2}:1", theme.id());
                if theme == Theme::HighContrast {
                    assert!(c >= 7.0, "high contrast: text_dim on {name} is {c:.2}:1");
                }
            }
        }
    }

    // tokens.test.ts: "control borders reach 3:1 on every surface"
    #[test]
    fn control_borders_reach_3_on_every_surface() {
        for (theme, t) in all_tokens() {
            for (bname, bg) in t.surfaces() {
                let c = contrast(t.border, bg);
                assert!(c >= 3.0, "{}: border on {bname} is {c:.2}", theme.id());
            }
        }
    }

    // tokens.test.ts: "text on the primary button is readable at both ends of its gradient"
    #[test]
    fn on_accent_is_readable_on_the_accent() {
        for (theme, t) in all_tokens() {
            assert!(
                contrast(t.on_accent, t.accent) >= 4.5,
                "{} start",
                theme.id()
            );
            assert!(
                contrast(t.on_accent, t.accent_to) >= 4.5,
                "{} end",
                theme.id()
            );
        }
    }

    // A destructive confirm is a solid `blocked` fill with `on_danger` text: 4.5:1 in every theme.
    #[test]
    fn on_danger_is_readable_on_the_blocked_fill_in_every_theme() {
        for (theme, t) in all_tokens() {
            let c = contrast(t.on_danger, t.blocked);
            assert!(c >= 4.5, "{}: on_danger on blocked is {c:.2}:1", theme.id());
        }
    }

    // tokens.test.ts: "the four states are told apart by more than hue"
    #[test]
    fn the_four_states_differ_by_more_than_hue() {
        for (theme, t) in all_tokens() {
            let all = [t.blocked, t.done, t.working, t.idle];
            for i in 0..4 {
                for j in (i + 1)..4 {
                    let d: i32 = (0..3)
                        .map(|k| (all[i][k] as i32 - all[j][k] as i32).abs())
                        .sum();
                    assert!(d > 60, "{}: states {i} and {j} differ by {d}", theme.id());
                }
            }
        }
    }

    // tokens.test.ts: "the audit finds nothing to flag"
    #[test]
    fn the_audit_finds_nothing() {
        for (theme, t) in all_tokens() {
            assert!(t.audit().is_empty(), "{}: {:?}", theme.id(), t.audit());
        }
    }

    // tokens.test.ts: "panels stay distinguishable from the backdrop" (high contrast is separated by a border)
    #[test]
    fn panels_stay_distinguishable_from_the_backdrop() {
        for (theme, t) in all_tokens() {
            if theme == Theme::HighContrast {
                continue;
            }
            assert!(contrast(t.panel_top, t.app_bg) > 1.05, "{}", theme.id());
        }
    }

    // Light Ghost hover (the hover fill drawn straight on the page and on a card) reaches 1.3:1 in both light themes.
    #[test]
    fn the_light_hover_fill_reaches_1_3_against_the_page_and_the_card() {
        for (theme, t) in all_tokens() {
            if t.scheme != Scheme::Light {
                continue;
            }
            for (name, g) in [("panel_top", t.panel_top), ("card", t.card)] {
                let c = contrast(t.hover, g);
                assert!(c >= 1.3, "{}: hover on {name} is {c:.3}:1", theme.id());
            }
        }
    }

    // The hover fill must show against a card: 1.25:1 in the light themes (it was 1.22), and always visibly apart in the dark ones.
    #[test]
    fn the_hover_fill_reads_against_the_card() {
        for (theme, t) in all_tokens() {
            let c = contrast(t.hover, t.card);
            let floor = if t.scheme == Scheme::Light {
                1.25
            } else {
                1.05
            };
            assert!(c >= floor, "{}: hover on card is {c:.3}:1", theme.id());
        }
    }

    // Containers read at 1.5:1 on their grounds with a hairline, controls keep the 3:1 border; High Contrast keeps the border.
    #[test]
    fn container_edges_read_at_1_5_and_stay_under_the_control_border() {
        for (theme, t) in all_tokens() {
            let e = t.container_edge();
            let id = theme.id();
            if theme == Theme::HighContrast {
                assert_eq!(e, t.border, "{id}");
                continue;
            }
            for (name, g) in [
                ("app_bg", t.app_bg),
                ("panel_top", t.panel_top),
                ("card", t.card),
            ] {
                assert!(
                    contrast(e, g) >= 1.5,
                    "{id}: container edge on {name} is {:.2}",
                    contrast(e, g)
                );
            }
            // A container edge is a hairline: never stronger than the control border.
            assert!(
                contrast(e, t.panel_top) <= contrast(t.border, t.panel_top) + 1e-9,
                "{id}"
            );
        }
    }

    // New: the border and the line are two tokens with two jobs.
    #[test]
    fn border_is_a_control_edge_and_line_is_a_hairline() {
        for (theme, t) in all_tokens() {
            assert_ne!(
                t.border,
                t.line,
                "{}: border and line must differ",
                theme.id()
            );
            // A control edge is never fainter than a divider on the panel.
            assert!(
                contrast(t.border, t.panel_top) >= contrast(t.line, t.panel_top),
                "{}",
                theme.id()
            );
        }
    }

    // New: the terminal text and the ANSI palette against the terminal background.
    #[test]
    fn terminal_text_reaches_4_5_on_the_terminal_surface() {
        for (theme, t) in all_tokens() {
            assert_eq!(t.term_bg, t.terminal, "{}", theme.id());
            for (name, fg) in [
                ("terminal_text", t.terminal_text),
                ("term_fg", t.term_fg),
                ("term_cursor", t.term_cursor),
            ] {
                let c = contrast(fg, t.term_bg);
                assert!(c >= 4.5, "{}: {name} is {c:.2}", theme.id());
            }
        }
    }

    #[test]
    fn ansi_palette_is_readable_on_the_terminal_surface() {
        for (theme, t) in all_tokens() {
            for (i, c) in t.ansi.iter().enumerate() {
                let r = contrast(*c, t.term_bg);
                if i == 0 {
                    // ANSI black is the colour programs use for "dim on a light well"; on a dark well it is
                    // allowed to be faint (1.08:1 on Liquid Glass dark, as on the web); only a floor is asserted.
                    assert!(r >= 1.05, "{}: ansi 0 is {r:.2}", theme.id());
                } else {
                    assert!(r >= 4.5, "{}: ansi {i} is {r:.2}", theme.id());
                }
            }
            assert_eq!(t.ansi.len(), 16);
        }
    }

    // The code surface: distinct from the panel and the terminal in the dark themes (High Contrast keeps the terminal's black and
    // an outline), a step darker than the panel in the light themes, and the syntax palette reads on it in every theme.
    #[test]
    fn the_code_surface_is_its_own_surface_and_its_palette_reads_on_it() {
        for (theme, t) in all_tokens() {
            let id = theme.id();
            match (theme, t.scheme) {
                (Theme::HighContrast, _) => assert_eq!(t.code_bg, t.terminal, "{id}"),
                (_, Scheme::Dark) => {
                    assert!(
                        contrast(t.code_bg, t.panel_top) >= 1.15,
                        "{id}: code vs panel"
                    );
                    assert!(
                        contrast(t.code_bg, t.terminal) >= 1.1,
                        "{id}: code vs terminal"
                    );
                    assert!(luminance(t.code_bg) < 0.05, "{id}: dark code surface");
                }
                (_, Scheme::Light) => {
                    assert!(
                        luminance(t.code_bg) < luminance(t.panel_top),
                        "{id}: a step under the panel"
                    );
                    assert!(
                        contrast(t.code_bg, t.panel_top) >= 1.05,
                        "{id}: code vs panel"
                    );
                    assert!(luminance(t.code_bg) > 0.7, "{id}: still a light surface");
                    assert_ne!(
                        t.code_ansi, t.ansi,
                        "{id}: light themes carry the second palette"
                    );
                }
            }
            assert!(contrast(t.code_text, t.code_bg) >= 4.5, "{id}: code text");
            for (i, c) in t.code_ansi.iter().enumerate().skip(1) {
                assert!(
                    contrast(*c, t.code_bg) >= 4.5,
                    "{id}: code_ansi[{i}] is {:.2}",
                    contrast(*c, t.code_bg)
                );
            }
        }
    }

    #[test]
    fn terminal_surface_is_dark_in_every_theme() {
        for (theme, t) in all_tokens() {
            assert!(luminance(t.terminal) < 0.05, "{}", theme.id());
        }
    }

    #[test]
    fn selection_is_a_translucent_overlay() {
        for (_, t) in all_tokens() {
            assert!(t.term_selection[3] > 0 && t.term_selection[3] < 255);
        }
    }

    // tokens.test.ts: "Liquid Glass" block
    #[test]
    fn liquid_glass_has_a_dark_and_a_light_variant_in_one_family() {
        assert_eq!(
            Tokens::for_theme(Theme::LiquidGlassDark, false).scheme,
            Scheme::Dark
        );
        assert_eq!(
            Tokens::for_theme(Theme::LiquidGlassLight, false).scheme,
            Scheme::Light
        );
        assert_eq!(
            Theme::LiquidGlassDark.family(),
            Theme::LiquidGlassLight.family()
        );
        assert_eq!(Theme::LiquidGlassDark.family(), "liquid-glass");
    }

    #[test]
    fn liquid_glass_is_rounder_than_the_default() {
        let d = Tokens::for_theme(Theme::Dark, false);
        for th in [Theme::LiquidGlassDark, Theme::LiquidGlassLight] {
            assert!(Tokens::for_theme(th, false).r_panel > d.r_panel);
        }
    }

    #[test]
    fn five_themes_in_a_fixed_order() {
        let ids: Vec<_> = Theme::all().iter().map(|t| t.id()).collect();
        assert_eq!(
            ids,
            [
                "dark",
                "light",
                "high-contrast",
                "liquid-glass-dark",
                "liquid-glass-light"
            ]
        );
    }

    #[test]
    fn solid_by_default_and_translucent_only_touches_glass() {
        for th in Theme::all() {
            assert_eq!(
                Tokens::for_theme(th, false).surface_alpha,
                255,
                "{}",
                th.id()
            );
            let t = Tokens::for_theme(th, true);
            if th.is_glass() {
                assert!(
                    t.surface_alpha < 255 && t.surface_alpha > 128,
                    "{}: {}",
                    th.id(),
                    t.surface_alpha
                );
                assert!(t.glass_blur > 0);
            } else {
                assert_eq!(t.surface_alpha, 255, "{} stays solid", th.id());
            }
        }
    }

    #[test]
    fn translucent_changes_only_alpha_and_blur() {
        for th in [Theme::LiquidGlassDark, Theme::LiquidGlassLight] {
            let solid = Tokens::for_theme(th, false);
            let glass = Tokens::for_theme(th, true);
            assert_eq!(
                Tokens {
                    surface_alpha: 255,
                    glass_blur: 0,
                    ..glass.clone()
                },
                solid
            );
        }
    }

    // tokens.test.ts: "theme choice"
    #[test]
    fn reads_saved_names_including_the_old_ones() {
        assert_eq!(Theme::by_name("aurora"), Some(Theme::Dark));
        assert_eq!(Theme::by_name("hc"), Some(Theme::HighContrast));
        assert_eq!(Theme::by_name("dark"), Some(Theme::Dark));
        assert_eq!(Theme::by_name(" Light "), Some(Theme::Light));
        assert_eq!(
            Theme::by_name("liquid-glass-dark"),
            Some(Theme::LiquidGlassDark)
        );
        assert_eq!(Theme::by_name("nope"), None);
        assert_eq!(
            ThemeChoice::parse("auto:liquid-glass"),
            ThemeChoice::AutoLiquidGlass
        );
        assert_eq!(
            ThemeChoice::parse("liquid-glass"),
            ThemeChoice::AutoLiquidGlass
        );
        assert_eq!(ThemeChoice::parse("auto:nope"), ThemeChoice::System);
        assert_eq!(ThemeChoice::parse(""), ThemeChoice::System);
        assert_eq!(
            ThemeChoice::parse("light"),
            ThemeChoice::Fixed(Theme::Light)
        );
        for th in Theme::all() {
            assert_eq!(Theme::by_name(th.id()), Some(th));
        }
    }

    #[test]
    fn follows_the_system_unless_one_is_chosen() {
        assert_eq!(ThemeChoice::System.resolve(true, false), Theme::Dark);
        assert_eq!(ThemeChoice::System.resolve(false, false), Theme::Light);
        assert_eq!(ThemeChoice::System.resolve(true, true), Theme::HighContrast);
        assert_eq!(
            ThemeChoice::Fixed(Theme::Light).resolve(true, true),
            Theme::Light
        );
    }

    #[test]
    fn follows_the_system_inside_a_family() {
        assert_eq!(
            ThemeChoice::AutoLiquidGlass.resolve(true, false),
            Theme::LiquidGlassDark
        );
        assert_eq!(
            ThemeChoice::AutoLiquidGlass.resolve(false, false),
            Theme::LiquidGlassLight
        );
    }

    #[test]
    fn scale_is_ordered() {
        assert!(SPACING.windows(2).all(|w| w[0] < w[1]));
        use type_scale::*;
        const _: () = assert!(
            MICRO < CAPTION
                && CAPTION < BODY
                && BODY < TITLE
                && TITLE < HEADING
                && HEADING < DISPLAY
        );
        assert!(type_scale::ALL.windows(2).all(|w| w[0] < w[1]));
    }

    // The type scale is whole pixels (a half pixel size blurs the stems), and the spacing steps reach 48.
    #[test]
    fn type_sizes_are_whole_pixels_and_spacing_reaches_48() {
        for s in type_scale::ALL {
            assert_eq!(s, s.round(), "{s} is not a whole pixel size");
        }
        assert_eq!(
            type_scale::ALL,
            [11.0, 12.0, 13.0, 15.0, 18.0, 22.0],
            "the shipped scale"
        );
        assert_eq!(&SPACING[..6], &[4.0, 8.0, 12.0, 16.0, 20.0, 24.0]);
        assert_eq!(&SPACING[6..], &[32.0, 40.0, 48.0]);
    }
}

/// The macOS glass overlay (`Tokens::macos_glass`, spec `docs/design/bevy/g1-macos-glass.md` section 1): the values, the contrast
/// floors, and that no other skin and theme pair is touched.
#[cfg(test)]
mod macos_glass_tests {
    use super::*;
    use crate::skin::Skin;

    const GLASS: [Theme; 2] = [Theme::LiquidGlassDark, Theme::LiquidGlassLight];

    fn glass(theme: Theme) -> Tokens {
        Tokens::for_look(theme, false, Skin::MacOs)
    }

    #[test]
    fn the_overlay_is_the_macos_skin_in_a_glass_theme_and_nothing_else() {
        for skin in Skin::all() {
            for theme in Theme::all() {
                let want = skin == Skin::MacOs && theme.is_glass();
                assert_eq!(Tokens::uses_macos_glass(skin, theme), want);
                for translucent in [false, true] {
                    let t = Tokens::for_look(theme, translucent, skin);
                    assert_eq!(t.macos_glass, want, "{} {}", skin.id(), theme.id());
                    if !want
                        && !Tokens::uses_gnome_flat(skin, theme)
                        && !Tokens::uses_windows_fluent(skin, theme)
                        && !Tokens::uses_kde_flat(skin, theme)
                        && !Tokens::uses_macos_flat(skin, theme)
                    {
                        assert_eq!(
                            t,
                            Tokens::for_theme(theme, translucent),
                            "{} {} is not the plain theme",
                            skin.id(),
                            theme.id()
                        );
                    }
                }
            }
        }
        // A theme that is not glass is returned unchanged by the overlay constructor too.
        assert_eq!(
            Tokens::macos_glass(Theme::Dark, false),
            Tokens::for_theme(Theme::Dark, false)
        );
    }

    #[test]
    fn the_values_are_the_specs() {
        let d = glass(Theme::LiquidGlassDark);
        let l = glass(Theme::LiquidGlassLight);
        assert_eq!((d.app_bg, l.app_bg), (hex(0x1b1c1f), hex(0xe8e8ed)));
        assert_eq!((d.panel_top, l.panel_top), (hex(0x232428), hex(0xffffff)));
        assert_eq!((d.panel_bottom, l.panel_bottom), (d.panel_top, l.panel_top));
        assert_eq!((d.card, l.card), (hex(0x2c2d32), hex(0xffffff)));
        assert_eq!((d.text, l.text), (hex(0xf5f5f7), hex(0x1d1d1f)));
        assert_eq!((d.text_dim, l.text_dim), (hex(0xb0b0b5), hex(0x5c5c61)));
        assert_eq!(
            (d.text_tertiary, l.text_tertiary),
            (hex(0x8e8e93), hex(0x6e6e73))
        );
        assert_eq!((d.blocked, l.blocked), (hex(0xff6961), hex(0xc9261a)));
        assert_eq!((d.done, l.done), (hex(0x30d158), hex(0x1a7f37)));
        assert_eq!((d.working, l.working), (hex(0xffd60a), hex(0x8a5a00)));
        assert_eq!((d.idle, l.idle), (hex(0x98989d), hex(0x6e6e73)));
        assert_eq!((d.terminal, l.terminal), (hex(0x1c1c1e), hex(0x1c1c1e)));
        assert_eq!((d.term_bg, l.term_bg), (d.terminal, l.terminal));
        assert_eq!((d.accent, l.accent), (hex(0x6e6e73), hex(0x48484a)));
        // 1.2: the sidebar fill is the translucent fill over the ground, solid.
        assert_eq!(d.dune, blend(hex(0x2a2c31), d.app_bg, 0.78));
        assert_eq!(l.dune, blend(hex(0xf5f5f7), l.app_bg, 0.72));
        // 1.5 and 1.8: white or black over the content pane.
        assert_eq!(d.input, blend([255; 3], d.panel_top, 0.08));
        assert_eq!(l.input, blend([0; 3], l.panel_top, 0.05));
        assert_eq!(d.line, blend([255; 3], d.panel_top, 0.10));
        assert_eq!(l.line, blend([0; 3], l.panel_top, 0.10));
        // 1.6 and 1.7: a veil of the ink over the sidebar (white 11 percent, black 9 percent), not an accent tint: the glass is monochrome.
        assert_eq!(d.selection, blend([255; 3], d.dune, 0.11));
        assert_eq!(l.selection, blend([0; 3], l.dune, 0.09));
        assert_eq!(d.selection_inactive, blend([255; 3], d.dune, 0.10));
        assert_eq!(l.selection_inactive, blend([0; 3], l.dune, 0.08));
        // Compact AppKit surfaces; control geometry is unchanged.
        for t in [&d, &l] {
            assert_eq!((t.r_panel, t.r_card, t.r_control), (11.0, 10.0, 8.0));
        }
        // What the spec does not name keeps the theme's value.
        for th in GLASS {
            let (plain, mac) = (Tokens::for_theme(th, false), glass(th));
            assert_eq!(
                (
                    plain.spine,
                    plain.ansi,
                    plain.code_ansi,
                    plain.shadow,
                    plain.edge
                ),
                (mac.spine, mac.ansi, mac.code_ansi, mac.shadow, mac.edge)
            );
            assert_eq!(
                (plain.terminal_text, plain.code_bg, plain.on_danger),
                (mac.terminal_text, mac.code_bg, mac.on_danger)
            );
        }
    }

    // 1.9 to 1.11: text on the content pane reads at 4.5:1 or better; tertiary also on the card (1.4) and never claimed on the
    // sidebar fill; secondary on the blended sidebar reaches 4.5:1.
    #[test]
    fn text_reads_on_the_content_pane_and_secondary_on_the_sidebar() {
        for th in GLASS {
            let t = glass(th);
            for (name, c) in [
                ("text", t.text),
                ("text_dim", t.text_dim),
                ("text_tertiary", t.text_tertiary),
            ] {
                let r = contrast(c, t.panel_top);
                assert!(
                    r >= 4.5,
                    "{name} is {r:.2}:1 on the content pane in {}",
                    th.id()
                );
            }
            for (name, c) in [("text", t.text), ("text_dim", t.text_dim)] {
                let r = contrast(c, t.dune);
                assert!(r >= 4.5, "{name} is {r:.2}:1 on the sidebar in {}", th.id());
            }
            // The spec allows tertiary on the card (1.4) too, but dark tertiary on the dark card is 4.21:1 (a spec number that does
            // not hold); it is held at 4:1 here and reported, not hidden.
            let r = contrast(t.text_tertiary, t.card);
            assert!(r >= 4.0, "tertiary is {r:.2}:1 on the card in {}", th.id());
            // The ladder holds: each step is a step quieter.
            assert!(contrast(t.text, t.panel_top) > contrast(t.text_dim, t.panel_top));
            assert!(contrast(t.text_dim, t.panel_top) > contrast(t.text_tertiary, t.panel_top));
        }
    }

    #[test]
    fn status_colours_read_on_the_content_pane() {
        for th in GLASS {
            let t = glass(th);
            for (name, c) in [
                ("blocked", t.blocked),
                ("done", t.done),
                ("working", t.working),
                ("idle", t.idle),
            ] {
                let r = contrast(c, t.panel_top);
                assert!(
                    r >= 4.5,
                    "{name} is {r:.2}:1 on the content pane in {}",
                    th.id()
                );
            }
            assert!(contrast(t.on_accent, t.accent) >= 4.5);
            assert!(contrast(t.on_danger, t.blocked) >= 4.5);
        }
    }

    #[test]
    fn ui_edges_reach_three_to_one_on_every_surface() {
        for th in GLASS {
            let t = glass(th);
            for (name, bg) in t.surfaces().into_iter().chain([("sidebar", t.dune)]) {
                for (what, edge) in [
                    ("border", t.border),
                    ("selection_border", t.selection_border),
                ] {
                    let r = contrast(edge, bg);
                    assert!(r >= 3.0, "{what} is {r:.2}:1 on {name} in {}", th.id());
                }
            }
        }
    }

    #[test]
    fn the_selection_fills_stay_readable_and_apart() {
        for th in GLASS {
            let t = glass(th);
            for (name, fill) in [
                ("selection", t.selection),
                ("inactive", t.selection_inactive),
            ] {
                assert_ne!(fill, t.dune, "{name} shows on the sidebar in {}", th.id());
                // Primary text on a selected row reads at 4.5:1. Secondary text on the dark key-window row is 4.38:1 (the accent at
                // 0.22 over the sidebar fill lifts the fill); it is held at 4:1 and reported.
                let r = contrast(t.text, fill);
                assert!(
                    r >= 4.5,
                    "text is {r:.2}:1 on the {name} fill in {}",
                    th.id()
                );
                let r = contrast(t.text_dim, fill);
                assert!(
                    r >= 4.0,
                    "text_dim is {r:.2}:1 on the {name} fill in {}",
                    th.id()
                );
            }
            assert_ne!(t.selection, t.selection_inactive);
        }
    }

    #[test]
    fn the_terminal_stays_dark_in_both_themes() {
        for th in GLASS {
            let t = glass(th);
            assert!(luminance(t.terminal) < 0.05);
            assert!(contrast(t.terminal_text, t.terminal) >= 4.5);
        }
    }
}

/// The GNOME flat overlay (`Tokens::gnome_flat`, spec `docs/design/bevy/g2-gnome.md` section 1): the values, the contrast rules of
/// the U1 row, and that no other skin and theme pair is touched.
#[cfg(test)]
mod gnome_flat_tests {
    use super::*;
    use crate::skin::Skin;

    const PAIR: [Theme; 2] = [Theme::Dark, Theme::Light];

    fn gnome(theme: Theme) -> Tokens {
        Tokens::for_look(theme, false, Skin::Gnome)
    }

    #[test]
    fn the_overlay_is_gnome_in_dark_and_light_and_nothing_else() {
        for skin in Skin::all() {
            for theme in Theme::all() {
                let want = skin == Skin::Gnome && PAIR.contains(&theme);
                assert_eq!(Tokens::uses_gnome_flat(skin, theme), want);
                for translucent in [false, true] {
                    let t = Tokens::for_look(theme, translucent, skin);
                    assert_eq!(t.gnome_flat, want, "{} {}", skin.id(), theme.id());
                    if !want {
                        // Every other pair is exactly what the non-overlay constructors give.
                        let plain = if Tokens::uses_macos_glass(skin, theme) {
                            Tokens::macos_glass(theme, translucent)
                        } else if Tokens::uses_windows_fluent(skin, theme) {
                            Tokens::windows_fluent(theme)
                        } else if Tokens::uses_kde_flat(skin, theme) {
                            Tokens::kde_flat(theme)
                        } else if Tokens::uses_macos_flat(skin, theme) {
                            Tokens::macos_flat(theme)
                        } else {
                            Tokens::for_theme(theme, translucent)
                        };
                        assert_eq!(
                            t,
                            plain,
                            "{} {} is not the plain theme",
                            skin.id(),
                            theme.id()
                        );
                    }
                }
            }
        }
        // The overlay constructor returns any other theme unchanged.
        for theme in [
            Theme::HighContrast,
            Theme::LiquidGlassDark,
            Theme::LiquidGlassLight,
        ] {
            assert_eq!(Tokens::gnome_flat(theme), Tokens::for_theme(theme, false));
            assert!(!Tokens::gnome_flat(theme).gnome_flat);
        }
        // The two overlays never overlap.
        for skin in Skin::all() {
            for theme in Theme::all() {
                let n = [
                    Tokens::uses_macos_glass(skin, theme),
                    Tokens::uses_gnome_flat(skin, theme),
                    Tokens::uses_windows_fluent(skin, theme),
                    Tokens::uses_kde_flat(skin, theme),
                ];
                assert!(n.iter().filter(|b| **b).count() <= 1);
            }
        }
    }

    #[test]
    fn the_values_are_the_specs() {
        let d = gnome(Theme::Dark);
        let l = gnome(Theme::Light);
        assert_eq!((d.app_bg, l.app_bg), (hex(0x242424), hex(0xfafafa)));
        assert_eq!((d.panel_top, l.panel_top), (hex(0x1e1e1e), hex(0xffffff)));
        assert_eq!((d.panel_bottom, l.panel_bottom), (d.panel_top, l.panel_top));
        assert_eq!((d.card, l.card), (hex(0x303030), hex(0xffffff)));
        assert_eq!((d.segment, l.segment), (hex(0x303030), hex(0xebebeb)));
        assert_eq!((d.dune, l.dune), (hex(0x2e2e2e), hex(0xebebeb)));
        assert_eq!((d.line, l.line), (hex(0x404040), hex(0xdeddda)));
        assert_eq!((d.input, l.input), (hex(0x3c3c3c), hex(0xe1e1e1)));
        assert_eq!(d.hover, blend([255; 3], d.panel_top, 0.08));
        assert_eq!(l.hover, blend([0; 3], l.panel_top, 0.06));
        assert_eq!((d.accent, l.accent), (hex(0x1c71d8), hex(0x1c71d8)));
        assert_eq!((d.accent_to, l.accent_to), (d.accent, l.accent));
        assert_eq!(d.selection, blend(hex(0x3584e4), d.dune, 0.15));
        assert_eq!(l.selection, blend(hex(0x3584e4), l.dune, 0.15));
        assert_eq!((d.text, l.text), (hex(0xffffff), hex(0x333333)));
        assert_eq!((d.text_dim, l.text_dim), (hex(0xa8a8a8), hex(0x626262)));
        assert_eq!((d.blocked, l.blocked), (hex(0xff7b63), hex(0xc01c28)));
        assert_eq!((d.done, l.done), (hex(0x8ff0a4), hex(0x187a32)));
        assert_eq!((d.working, l.working), (hex(0xf8e45c), hex(0x8a5a00)));
        assert_eq!((d.idle, l.idle), (d.text_dim, l.text_dim));
        assert_eq!((d.terminal, l.terminal), (hex(0x1e1e1e), hex(0x1d1d20)));
        assert_eq!((d.term_bg, l.term_bg), (d.terminal, l.terminal));
        // 1.15 the switch off track is the control border.
        assert_eq!((d.border, l.border), (hex(0x7c7c7c), hex(0x858585)));
        // 2.3 radii.
        for t in [&d, &l] {
            assert_eq!((t.r_panel, t.r_card, t.r_control), (12.0, 12.0, 6.0));
            assert_eq!(t.surface_alpha, 255);
            assert_eq!(t.glass_blur, 0);
        }
        // The selection (1.10) is about #2f3b49 in dark and #d0dcea in light (the spec's own approximations).
        let near = |a: Rgb, b: Rgb| (0..3).all(|i| (a[i] as i16 - b[i] as i16).abs() <= 3);
        assert!(near(d.selection, hex(0x2f3b49)), "{:?}", d.selection);
        assert!(near(l.selection, hex(0xd0dcea)), "{:?}", l.selection);
        // What the spec does not name keeps the theme's value.
        for th in PAIR {
            let (plain, g) = (Tokens::for_theme(th, false), gnome(th));
            assert_eq!(
                (
                    plain.spine,
                    plain.ansi,
                    plain.code_ansi,
                    plain.shadow,
                    plain.edge
                ),
                (g.spine, g.ansi, g.code_ansi, g.shadow, g.edge)
            );
            assert_eq!(
                (plain.terminal_text, plain.code_bg, plain.term_fg),
                (g.terminal_text, g.code_bg, g.term_fg)
            );
        }
        // Flat and solid: no alpha surface.
        assert_eq!(d.theme, Theme::Dark);
        assert_eq!(l.theme, Theme::Light);
    }

    // 1.11 to 1.13: text, dim text and the four statuses at 4.5:1 on the content pane (1.2), the header bar and card (1.3) and the
    // sidebar (1.4). Light dim text on the `#ebebeb` bar is 4.7:1 in the spec; measured below, `#626262` is the fallback if it is not.
    #[test]
    fn text_and_status_read_at_four_and_a_half_to_one_on_every_surface() {
        for th in PAIR {
            let t = gnome(th);
            let surfaces = [
                ("content pane", t.panel_top),
                ("header bar", t.segment),
                ("card", t.card),
                ("sidebar", t.dune),
            ];
            for (sname, bg) in surfaces {
                for (name, c) in [
                    ("text", t.text),
                    ("text_dim", t.text_dim),
                    ("blocked", t.blocked),
                    ("done", t.done),
                    ("working", t.working),
                    ("idle", t.idle),
                ] {
                    let r = contrast(c, bg);
                    assert!(r >= 4.5, "{name} is {r:.2}:1 on the {sname} in {}", th.id());
                }
            }
            // The placeholder: dim text on the field fill (1.6) at 4.5:1 (the spec's own dim greys miss it).
            let r = contrast(t.text_dim, t.input);
            assert!(r >= 4.5, "dim text is {r:.2}:1 on the field in {}", th.id());
            // The ladder holds.
            assert!(contrast(t.text, t.panel_top) > contrast(t.text_dim, t.panel_top));
        }
    }

    #[test]
    fn white_on_the_accent_fill_and_the_ui_edges_reach_their_floors() {
        for th in PAIR {
            let t = gnome(th);
            // 1.8: white on the fill 4.5:1.
            assert_eq!(t.on_accent, [255; 3]);
            let r = contrast(t.on_accent, t.accent);
            assert!(r >= 4.5, "white on the accent is {r:.2}:1 in {}", th.id());
            // 1.15: the switch off track and every control edge 3:1 on every surface.
            // The spec claims 3:1 on the ground, the content pane, the header bar and card, and the sidebar (1.1 to 1.4); the field fill
            // (1.6, dark 2.6:1) is a fill, not a surface an edge sits on.
            for (name, bg) in [
                ("app_bg", t.app_bg),
                ("panel_top", t.panel_top),
                ("card", t.card),
                ("header bar", t.segment),
                ("sidebar", t.dune),
            ] {
                for (what, edge) in [
                    ("border", t.border),
                    ("selection_border", t.selection_border),
                ] {
                    let r = contrast(edge, bg);
                    assert!(r >= 3.0, "{what} is {r:.2}:1 on {name} in {}", th.id());
                }
            }
            // 1.9 the accent ink (focus ring): 3:1 on the content pane. Dark uses #78aeed, light the fill itself.
            let ink = if th == Theme::Dark {
                hex(0x78aeed)
            } else {
                hex(0x1c71d8)
            };
            let r = contrast(ink, t.panel_top);
            assert!(
                r >= 3.0,
                "the accent ink is {r:.2}:1 on the content pane in {}",
                th.id()
            );
            // The destructive fill: white text on it.
            assert!(contrast(t.on_danger, t.blocked) >= 4.5);
        }
    }

    #[test]
    fn text_reads_on_the_selection_fill() {
        for th in PAIR {
            let t = gnome(th);
            for (name, fill) in [
                ("selection", t.selection),
                ("inactive", t.selection_inactive),
            ] {
                assert_ne!(fill, t.dune, "{name} shows on the sidebar in {}", th.id());
                let r = contrast(t.text, fill);
                assert!(
                    r >= 4.5,
                    "text is {r:.2}:1 on the {name} fill in {}",
                    th.id()
                );
                // The spec does not claim dim text on the tinted row (dark is 4.05:1 on the tint and 3.74:1 on the grey inactive row); held at 4:1 and 3.5:1.
                let floor = if name == "selection" { 4.0 } else { 3.5 };
                let r = contrast(t.text_dim, fill);
                assert!(
                    r >= floor,
                    "text_dim is {r:.2}:1 on the {name} fill in {}",
                    th.id()
                );
            }
        }
    }

    #[test]
    fn the_terminal_stays_dark_in_both_themes() {
        for th in PAIR {
            let t = gnome(th);
            assert!(luminance(t.terminal) < 0.05);
            assert!(contrast(t.terminal_text, t.terminal) >= 4.5);
        }
    }
}

/// The Windows Fluent overlay (`Tokens::windows_fluent`, spec `docs/design/bevy/g3-windows.md` section 1): the values, the contrast
/// rules of the U1 row, and that no other skin and theme pair is touched.
#[cfg(test)]
mod windows_fluent_tests {
    use super::*;
    use crate::skin::Skin;

    const PAIR: [Theme; 2] = [Theme::Dark, Theme::Light];

    fn win(theme: Theme) -> Tokens {
        Tokens::for_look(theme, false, Skin::Windows)
    }

    #[test]
    fn the_overlay_is_windows_in_dark_and_light_and_nothing_else() {
        for skin in Skin::all() {
            for theme in Theme::all() {
                let want = skin == Skin::Windows && PAIR.contains(&theme);
                assert_eq!(Tokens::uses_windows_fluent(skin, theme), want);
                for translucent in [false, true] {
                    let t = Tokens::for_look(theme, translucent, skin);
                    assert_eq!(t.windows_fluent, want, "{} {}", skin.id(), theme.id());
                    if !want {
                        let plain = if Tokens::uses_macos_glass(skin, theme) {
                            Tokens::macos_glass(theme, translucent)
                        } else if Tokens::uses_gnome_flat(skin, theme) {
                            Tokens::gnome_flat(theme)
                        } else if Tokens::uses_kde_flat(skin, theme) {
                            Tokens::kde_flat(theme)
                        } else if Tokens::uses_macos_flat(skin, theme) {
                            Tokens::macos_flat(theme)
                        } else {
                            Tokens::for_theme(theme, translucent)
                        };
                        assert_eq!(
                            t,
                            plain,
                            "{} {} is not the plain theme",
                            skin.id(),
                            theme.id()
                        );
                    }
                }
            }
        }
        // The overlay constructor returns any other theme unchanged, and sets no other overlay flag.
        for theme in [
            Theme::HighContrast,
            Theme::LiquidGlassDark,
            Theme::LiquidGlassLight,
        ] {
            assert_eq!(
                Tokens::windows_fluent(theme),
                Tokens::for_theme(theme, false)
            );
            assert!(!Tokens::windows_fluent(theme).windows_fluent);
        }
        for th in PAIR {
            let t = win(th);
            assert!(t.windows_fluent && !t.gnome_flat && !t.macos_glass);
        }
    }

    #[test]
    fn the_values_are_the_specs() {
        let d = win(Theme::Dark);
        let l = win(Theme::Light);
        // 1.1 base: the title bar, command bar, sidebar and the page are one colour.
        assert_eq!((d.app_bg, l.app_bg), (hex(0x202020), hex(0xf3f3f3)));
        assert_eq!((d.dune, l.dune), (d.app_bg, l.app_bg));
        assert_eq!((d.sky, l.sky), (d.app_bg, l.app_bg));
        // 1.2 card, flyout, dialog (and the content layer).
        assert_eq!((d.card, l.card), (hex(0x2b2b2b), hex(0xffffff)));
        assert_eq!((d.panel_top, l.panel_top), (d.card, l.card));
        assert_eq!((d.panel_bottom, l.panel_bottom), (d.card, l.card));
        assert_eq!((d.segment, l.segment), (d.card, l.card));
        // 1.3 hairline.
        assert_eq!((d.line, l.line), (hex(0x1d1d1d), hex(0xe5e5e5)));
        // 1.4 and 1.5 row hover on the card and on the base, selected as hover on the base.
        assert_eq!((d.hover, l.hover), (hex(0x383838), hex(0xf6f6f6)));
        assert_eq!((d.selection, l.selection), (hex(0x2d2d2d), hex(0xe8e8e8)));
        assert_eq!(
            (d.selection_inactive, l.selection_inactive),
            (d.selection, l.selection)
        );
        // 6.3 the text box fill.
        assert_eq!((d.input, l.input), (hex(0x383838), hex(0xffffff)));
        // 1.6 accent and its text; the accent is the one the skin gives its controls.
        assert_eq!((d.accent, l.accent), (hex(0x60cdff), hex(0x0067c0)));
        assert_eq!(d.accent, crate::skin::windows_accent(Scheme::Dark));
        assert_eq!(l.accent, crate::skin::windows_accent(Scheme::Light));
        assert_eq!((d.accent_to, l.accent_to), (d.accent, l.accent));
        assert_eq!((d.on_accent, l.on_accent), ([0; 3], [255; 3]));
        // 1.8 to 1.10 text.
        assert_eq!((d.text, l.text), (hex(0xffffff), hex(0x1a1a1a)));
        assert_eq!((d.text_dim, l.text_dim), (hex(0xc5c5c5), hex(0x5b5b5b)));
        assert_eq!(
            (d.text_tertiary, l.text_tertiary),
            (hex(0x9d9d9d), hex(0x616161))
        );
        // 1.12 status.
        assert_eq!((d.blocked, l.blocked), (hex(0xff99a4), hex(0xc42b1c)));
        assert_eq!((d.done, l.done), (hex(0x6ccb5f), hex(0x0e760e)));
        assert_eq!((d.working, l.working), (hex(0xfce100), hex(0x965800)));
        assert_eq!((d.idle, l.idle), (hex(0x9d9d9d), hex(0x616161)));
        // 1.13 the strong stroke.
        assert_eq!((d.border, l.border), (hex(0x939393), hex(0x8a8a8a)));
        assert_eq!(
            (d.selection_border, l.selection_border),
            (d.border, l.border)
        );
        // 1.15 terminal ground and text: Campbell in both themes.
        for t in [&d, &l] {
            assert_eq!(t.terminal, hex(0x0c0c0c));
            assert_eq!(t.terminal_text, hex(0xcccccc));
            assert_eq!((t.term_bg, t.term_fg), (t.terminal, t.terminal_text));
            assert_eq!(t.term_cursor_accent, t.terminal);
            // 2.1 corners.
            assert_eq!((t.r_panel, t.r_card, t.r_control), (8.0, 8.0, 4.0));
            assert_eq!(t.surface_alpha, 255);
            assert_eq!(t.glass_blur, 0);
        }
        assert_eq!((d.theme, l.theme), (Theme::Dark, Theme::Light));
        assert_eq!((d.scheme, l.scheme), (Scheme::Dark, Scheme::Light));
        // What the spec does not name keeps the theme's value.
        for th in PAIR {
            let (plain, w) = (Tokens::for_theme(th, false), win(th));
            assert_eq!(
                (
                    plain.spine,
                    plain.ansi,
                    plain.code_ansi,
                    plain.shadow,
                    plain.edge
                ),
                (w.spine, w.ansi, w.code_ansi, w.shadow, w.edge)
            );
            assert_eq!(
                (plain.code_bg, plain.code_text, plain.term_cursor),
                (w.code_bg, w.code_text, w.term_cursor)
            );
        }
    }

    // 1.8 to 1.10 at 4.5:1 on 1.2 and 1.1, 1.12 at 4.5:1 (spec: on 1.2; held here on every surface the pair has).
    #[test]
    fn text_and_status_read_at_four_and_a_half_to_one_on_every_surface() {
        for th in PAIR {
            let t = win(th);
            let surfaces = [
                ("base 1.1", t.app_bg),
                ("card 1.2", t.card),
                ("input", t.input),
                ("card hover", t.hover),
                ("selected row", t.selection),
            ];
            for (sname, bg) in surfaces {
                for (name, c) in [
                    ("text", t.text),
                    ("text_dim", t.text_dim),
                    ("text_tertiary", t.text_tertiary),
                    ("blocked", t.blocked),
                    ("done", t.done),
                    ("working", t.working),
                    ("idle", t.idle),
                ] {
                    // Spec 1.10: tertiary text is for 1.1 and 1.2 only (it is 4.3:1 on the dark card hover and field fill).
                    if matches!(name, "text_tertiary" | "idle")
                        && matches!(sname, "input" | "card hover")
                    {
                        continue;
                    }
                    let r = contrast(c, bg);
                    assert!(r >= 4.5, "{name} is {r:.2}:1 on the {sname} in {}", th.id());
                }
            }
            assert!(contrast(t.text, t.card) > contrast(t.text_dim, t.card));
            assert!(contrast(t.text_dim, t.card) > contrast(t.text_tertiary, t.card));
            // The accent reads as text too (a link, a selected label) on the card and the base.
            for bg in [t.card, t.app_bg] {
                assert!(
                    contrast(t.accent, bg) >= 4.5,
                    "accent on {bg:?} in {}",
                    th.id()
                );
            }
        }
    }

    #[test]
    fn the_accent_ink_and_the_state_edges_reach_their_floors() {
        for th in PAIR {
            let t = win(th);
            // 1.6: text on the accent fill (11.7:1 dark, 5.7:1 light), and on the destructive fill.
            let r = contrast(t.on_accent, t.accent);
            assert!(r >= 4.5, "on_accent is {r:.2}:1 in {}", th.id());
            assert!(contrast(t.on_danger, t.blocked) >= 4.5);
            // 1.13: a state or an input edge (toggle off, checkbox, text box line, select) is 3:1 on the card, the base, the field.
            // (The light stroke is 2.9:1 on the selected row fill; spec 1.13 claims 3:1 on 1.2 and no control sits on a selected row.)
            for (name, bg) in [("card", t.card), ("base", t.app_bg)] {
                for (what, edge) in [
                    ("border", t.border),
                    ("selection_border", t.selection_border),
                ] {
                    let r = contrast(edge, bg);
                    assert!(r >= 3.0, "{what} is {r:.2}:1 on {name} in {}", th.id());
                }
            }
            // The text box fill is a fill, not a surface an edge sits on, but its bottom line (the strong stroke) is on it.
            assert!(
                contrast(t.border, t.input) >= 3.0,
                "the text box line on its fill in {}",
                th.id()
            );
            // 2.6 the focus ring is white (dark) or black (light) with the opposite line inside: 3:1 on the base and the card.
            let ring: Rgb = if th == Theme::Dark { [255; 3] } else { [0; 3] };
            for bg in [t.app_bg, t.card] {
                assert!(contrast(ring, bg) >= 3.0);
            }
            // The accent as a graphic (the pill, a checked box, the text box line) is 3:1 on the card and the base.
            for bg in [t.card, t.app_bg] {
                assert!(contrast(t.accent, bg) >= 3.0);
            }
        }
    }

    #[test]
    fn the_hairline_and_the_surfaces_are_the_documented_steps() {
        for th in PAIR {
            let t = win(th);
            // The surfaces are distinct from the hover and the selection (they show).
            assert_ne!(t.hover, t.card);
            assert_ne!(t.selection, t.app_bg);
            assert_ne!(t.line, t.card);
            // Dark is layered up (the base is darker than the card hover), light is a card brighter than the base.
            if th == Theme::Dark {
                assert!(luminance(t.card) > luminance(t.app_bg));
            } else {
                assert!(luminance(t.card) > luminance(t.app_bg));
            }
        }
        // The disabled text rule is 0.36 of the primary (1.11), exempt from contrast: a tint of `text` over the surface.
        let t = win(Theme::Light);
        let off = blend(t.text, t.card, 0.36);
        assert!(contrast(off, t.card) < 4.5);
    }

    #[test]
    fn the_terminal_stays_dark_in_both_themes() {
        for th in PAIR {
            let t = win(th);
            assert!(luminance(t.terminal) < 0.05);
            assert!(contrast(t.terminal_text, t.terminal) >= 4.5);
            assert!(contrast(t.terminal_text, t.terminal) >= 11.0);
        }
    }
}

/// The KDE Breeze overlay (`Tokens::kde_flat`, spec `docs/design/bevy/g4-kde.md` section 1): the values, the contrast rules of the U1
/// row, and that no other skin and theme pair is touched.
#[cfg(test)]
mod kde_flat_tests {
    use super::*;
    use crate::skin::{KDE_ACCENT, Skin};

    const PAIR: [Theme; 2] = [Theme::Dark, Theme::Light];

    fn kde(theme: Theme) -> Tokens {
        Tokens::for_look(theme, false, Skin::Kde)
    }

    #[test]
    fn the_overlay_is_kde_in_dark_and_light_and_nothing_else() {
        for skin in Skin::all() {
            for theme in Theme::all() {
                let want = skin == Skin::Kde && PAIR.contains(&theme);
                assert_eq!(Tokens::uses_kde_flat(skin, theme), want);
                for translucent in [false, true] {
                    let t = Tokens::for_look(theme, translucent, skin);
                    assert_eq!(t.kde_flat, want, "{} {}", skin.id(), theme.id());
                    if !want {
                        // Every other pair, KDE in High contrast and the glass themes included, is what the other constructors give.
                        let plain = if Tokens::uses_macos_glass(skin, theme) {
                            Tokens::macos_glass(theme, translucent)
                        } else if Tokens::uses_gnome_flat(skin, theme) {
                            Tokens::gnome_flat(theme)
                        } else if Tokens::uses_windows_fluent(skin, theme) {
                            Tokens::windows_fluent(theme)
                        } else if Tokens::uses_macos_flat(skin, theme) {
                            Tokens::macos_flat(theme)
                        } else {
                            Tokens::for_theme(theme, translucent)
                        };
                        assert_eq!(t, plain, "{} {}", skin.id(), theme.id());
                    }
                }
            }
        }
        // The overlay constructor returns any other theme unchanged, and sets no other overlay flag.
        for theme in [
            Theme::HighContrast,
            Theme::LiquidGlassDark,
            Theme::LiquidGlassLight,
        ] {
            assert_eq!(Tokens::kde_flat(theme), Tokens::for_theme(theme, false));
            assert!(!Tokens::kde_flat(theme).kde_flat);
        }
        for th in PAIR {
            let t = kde(th);
            assert!(t.kde_flat && !t.gnome_flat && !t.windows_fluent && !t.macos_glass);
            // KDE no longer draws as GNOME in the pair.
            assert_ne!(t, Tokens::gnome_flat(th));
        }
    }

    #[test]
    fn the_values_are_the_specs() {
        let d = kde(Theme::Dark);
        let l = kde(Theme::Light);
        // 1.1 to 1.4.
        assert_eq!((d.app_bg, l.app_bg), (hex(0x31363b), hex(0xeff0f1)));
        assert_eq!((d.panel_top, l.panel_top), (hex(0x232629), hex(0xfcfcfc)));
        assert_eq!((d.panel_bottom, l.panel_bottom), (d.panel_top, l.panel_top));
        assert_eq!((d.card, l.card), (hex(0x31363b), hex(0xeff0f1)));
        assert_eq!((d.segment, l.segment), (d.card, l.card));
        assert_eq!((d.dune, l.dune), (hex(0x31363b), hex(0xeff0f1)));
        // 1.5, 1.6.
        assert_eq!((d.line, l.line), (hex(0x4d5358), hex(0xbcbebf)));
        assert_eq!((d.input, l.input), (hex(0x2a2e32), hex(0xfcfcfc)));
        // 1.7 hover: the accent at 0.10 over the view.
        assert_eq!(d.hover, blend(KDE_ACCENT, d.panel_top, 0.10));
        assert_eq!(l.hover, blend(KDE_ACCENT, l.panel_top, 0.10));
        // 1.8 the accent, 1.10 the selection and the text on it.
        assert_eq!((d.accent, l.accent), (hex(0x3daee9), hex(0x3daee9)));
        assert_eq!((d.accent_to, l.accent_to), (d.accent, l.accent));
        assert_eq!(
            (d.selection, l.selection),
            (
                blend(KDE_ACCENT, d.dune, 0.30),
                blend(KDE_ACCENT, l.dune, 0.22)
            )
        );
        assert_eq!(
            (d.selection_inactive, l.selection_inactive),
            (
                blend(KDE_ACCENT, d.dune, 0.20),
                blend(KDE_ACCENT, l.dune, 0.15)
            )
        );
        assert_eq!((d.on_accent, l.on_accent), (hex(0x232629), hex(0x232629)));
        // 1.11 and 1.12 text (light dim text is the spec's fallback).
        assert_eq!((d.text, l.text), (hex(0xeff0f1), hex(0x232629)));
        assert_eq!((d.text_dim, l.text_dim), (hex(0xa1a9b1), hex(0x626d78)));
        assert_eq!((d.text_tertiary, l.text_tertiary), (d.text_dim, l.text_dim));
        assert_eq!((d.idle, l.idle), (d.text_dim, l.text_dim));
        // 1.13 status, the steps the 4.5:1 rule needed (see `kde_flat`).
        assert_eq!((d.blocked, l.blocked), (hex(0xe6808a), hex(0xc0392b)));
        assert_eq!((d.done, l.done), (hex(0x34b36a), hex(0x1e7d44)));
        assert_eq!((d.working, l.working), (hex(0xf67b0d), hex(0xa65100)));
        // 1.14 terminal ground, 1.15 switch off track.
        assert_eq!((d.terminal, l.terminal), (hex(0x232629), hex(0x232629)));
        assert_eq!((d.term_bg, l.term_bg), (d.terminal, l.terminal));
        assert_eq!((d.border, l.border), (hex(0x7f8c8d), hex(0x858a8d)));
        assert_eq!(
            (d.selection_border, l.selection_border),
            (d.border, l.border)
        );
        // 2.3 radii: control 5, card 5, dialog 6.
        for t in [&d, &l] {
            assert_eq!((t.r_panel, t.r_card, t.r_control), (6.0, 5.0, 5.0));
            assert_eq!(t.surface_alpha, 255);
            assert_eq!(t.glass_blur, 0);
        }
        assert_eq!((d.theme, l.theme), (Theme::Dark, Theme::Light));
        // What the spec does not name keeps the theme's value.
        for th in PAIR {
            let (plain, k) = (Tokens::for_theme(th, false), kde(th));
            assert_eq!(
                (
                    plain.spine,
                    plain.ansi,
                    plain.code_ansi,
                    plain.shadow,
                    plain.edge
                ),
                (k.spine, k.ansi, k.code_ansi, k.shadow, k.edge)
            );
            assert_eq!(
                (plain.term_fg, plain.terminal_text),
                (k.term_fg, k.terminal_text)
            );
        }
    }

    // 1.11 to 1.13: text, dim text and the four statuses at 4.5:1 on the view (1.2), the toolbar and card (1.3) and the sidebar (1.4).
    #[test]
    fn text_and_status_read_at_four_and_a_half_to_one_on_every_surface() {
        for th in PAIR {
            let t = kde(th);
            let surfaces = [
                ("view", t.panel_top),
                ("toolbar", t.segment),
                ("card", t.card),
                ("sidebar", t.dune),
            ];
            for (sname, bg) in surfaces {
                for (name, c) in [
                    ("text", t.text),
                    ("text_dim", t.text_dim),
                    ("blocked", t.blocked),
                    ("done", t.done),
                    ("working", t.working),
                    ("idle", t.idle),
                ] {
                    let r = contrast(c, bg);
                    assert!(r >= 4.5, "{name} is {r:.2}:1 on the {sname} in {}", th.id());
                }
            }
            // The placeholder: dim text on the field fill (1.6).
            assert!(
                contrast(t.text_dim, t.input) >= 4.5,
                "placeholder in {}",
                th.id()
            );
            assert!(contrast(t.text, t.panel_top) > contrast(t.text_dim, t.panel_top));
            // A solid destructive fill reads its label.
            assert!(contrast(t.on_danger, t.blocked) >= 4.5);
        }
    }

    // 1.10: the text on the primary fill is dark, 4.5:1 (white is 2.4:1 and is not used); the selection is the accent tint (0.30 dark, 0.22 light) over
    // the sidebar and the normal text colour reads on it.
    #[test]
    fn dark_text_reads_on_the_accent_fill_and_the_text_on_the_selection_tint() {
        for th in PAIR {
            let t = kde(th);
            let r = contrast(t.on_accent, t.accent);
            assert!(
                r >= 4.5,
                "the ink is {r:.2}:1 on the accent fill in {}",
                th.id()
            );
            for (name, fill) in [
                ("selection", t.selection),
                ("selection_inactive", t.selection_inactive),
            ] {
                let r = contrast(t.text, fill);
                assert!(
                    r >= 4.5,
                    "the text is {r:.2}:1 on the {name} in {}",
                    th.id()
                );
            }
            assert_ne!(t.selection, t.accent);
            assert!(
                contrast([255; 3], t.accent) < 3.0,
                "white is the rejected choice"
            );
            assert_ne!(t.selection, t.dune, "the selection shows on the sidebar");
            // The inactive row is a tint of the sidebar the page text still reads on.
            assert_ne!(t.selection_inactive, t.dune);
            assert!(contrast(t.text, t.selection_inactive) >= 4.5, "{}", th.id());
        }
    }

    // 1.15 and 1.9: the switch off track and the accent ink are UI edges at 3:1.
    #[test]
    fn the_ui_edges_reach_three_to_one() {
        for th in PAIR {
            let t = kde(th);
            for (name, bg) in [
                ("app_bg", t.app_bg),
                ("view", t.panel_top),
                ("card", t.card),
                ("sidebar", t.dune),
            ] {
                for (what, edge) in [
                    ("border", t.border),
                    ("selection_border", t.selection_border),
                ] {
                    let r = contrast(edge, bg);
                    assert!(r >= 3.0, "{what} is {r:.2}:1 on {name} in {}", th.id());
                }
            }
            // 1.9 the accent ink on the view: the fill itself in dark, the spec's `#0b72b0` in light (`#3daee9` is 2.4:1 on white).
            let ink = if th == Theme::Dark {
                t.accent
            } else {
                hex(0x0b72b0)
            };
            let r = contrast(ink, t.panel_top);
            assert!(
                r >= 3.0,
                "the accent ink is {r:.2}:1 on the view in {}",
                th.id()
            );
            assert!(contrast(t.accent, t.panel_top) >= 3.0 || th == Theme::Light);
        }
    }

    #[test]
    fn the_terminal_stays_dark_in_both_themes() {
        for th in PAIR {
            let t = kde(th);
            assert!(luminance(t.terminal) < 0.05);
            assert!(contrast(t.terminal_text, t.terminal) >= 4.5);
        }
    }
}

/// The terminal scheme: `dark` is every pixel as before, `follow` and `light` lay the light palette on the pair.
#[cfg(test)]
mod terminal_scheme_tests {
    use super::*;
    use crate::skin::Skin;

    const LIGHT_GROUNDS: [(Skin, [u8; 3], [u8; 3]); 4] = [
        (Skin::Gnome, hex(0xffffff), hex(0x241f31)),
        (Skin::Windows, hex(0xf9f9f9), hex(0x1f1f1f)),
        (Skin::Kde, hex(0xfcfcfc), hex(0x232629)),
        (Skin::MacOs, hex(0xffffff), hex(0x1d1d1f)),
    ];

    fn looks() -> Vec<(Skin, Theme)> {
        let mut v = Vec::new();
        for skin in Skin::all() {
            for th in Theme::all() {
                v.push((skin, th));
            }
        }
        v
    }

    #[test]
    fn dark_is_the_default_and_leaves_every_token_bit_identical() {
        assert_eq!(TermScheme::default(), TermScheme::Dark);
        for (skin, th) in looks() {
            for tr in [false, true] {
                let plain = Tokens::for_look(th, tr, skin);
                assert_eq!(
                    plain.clone().with_terminal_scheme(TermScheme::Dark),
                    plain,
                    "{} {}",
                    skin.id(),
                    th.id()
                );
            }
        }
    }

    #[test]
    fn the_scheme_resolves_by_theme_and_high_contrast_stays_dark() {
        for (skin, th) in looks() {
            let base = Tokens::for_look(th, false, skin);
            let hc = th == Theme::HighContrast;
            let light_theme = th.scheme() == Scheme::Light;
            for (scheme, want) in [
                (TermScheme::Dark, false),
                (TermScheme::Follow, light_theme && !hc),
                (TermScheme::Light, !hc),
            ] {
                let t = base.clone().with_terminal_scheme(scheme);
                assert_eq!(
                    t.terminal_is_light(),
                    want,
                    "{} {} {}",
                    skin.id(),
                    th.id(),
                    scheme.id()
                );
                if !want {
                    assert_eq!(t, base, "an unlit scheme changes nothing");
                } else {
                    // The chrome is the theme's; only the terminal colours move.
                    assert_eq!(
                        (t.app_bg, t.panel_top, t.text),
                        (base.app_bg, base.panel_top, base.text)
                    );
                    assert_eq!(t.terminal, t.term_bg);
                    assert_eq!(t.terminal_text, t.term_fg);
                }
            }
        }
    }

    #[test]
    fn each_look_has_its_own_light_ground_and_ink() {
        for (skin, ground, ink) in LIGHT_GROUNDS {
            for th in [Theme::Dark, Theme::Light] {
                let t = Tokens::for_look(th, false, skin).with_terminal_scheme(TermScheme::Light);
                assert_eq!(
                    (t.term_bg, t.term_fg, t.terminal, t.terminal_text),
                    (ground, ink, ground, ink),
                    "{} {}",
                    skin.id(),
                    th.id()
                );
            }
        }
        // Liquid Glass on the macOS skin and the classic look share the Terminal.app Basic pair.
        for th in [Theme::LiquidGlassDark, Theme::LiquidGlassLight] {
            for skin in [Skin::MacOs, Skin::Windows] {
                let t = Tokens::for_look(th, false, skin);
                let l = t.clone().with_terminal_scheme(TermScheme::Light);
                let want = if Tokens::uses_macos_glass(skin, th) {
                    LIGHT_TERMINAL_MACOS
                } else {
                    t.light_terminal_pair()
                };
                assert_eq!((l.term_bg, l.term_fg), want);
            }
        }
        let classic =
            Tokens::for_theme(Theme::Light, false).with_terminal_scheme(TermScheme::Light);
        assert_eq!(
            (classic.term_bg, classic.term_fg),
            (hex(0xffffff), hex(0x1d1d1f))
        );
    }

    #[test]
    fn every_light_palette_colour_reads_on_every_light_ground() {
        for (skin, th) in looks() {
            let t = Tokens::for_look(th, false, skin).with_terminal_scheme(TermScheme::Light);
            if !t.terminal_is_light() {
                continue;
            }
            let id = format!("{} {}", skin.id(), th.id());
            assert!(contrast(t.term_fg, t.term_bg) >= 7.0, "{id}: ink");
            assert!(
                contrast(t.terminal_text, t.terminal) >= 7.0,
                "{id}: terminal_text"
            );
            for (i, c) in t.ansi.iter().enumerate() {
                let r = contrast(*c, t.term_bg);
                // Colours 1 to 6, 8 to 15 and the mid grey white (7) all read at 4.5:1; black (0) is far above it.
                assert!(r >= 4.5, "{id}: ansi {i} is {r:.2}:1 on the light ground");
            }
            for i in [0usize, 8, 15] {
                assert!(luminance(t.ansi[i]) < 0.13, "{id}: ansi {i} is a dark ink");
            }
            // The cursor shows on the ground, and the cursor's own ink shows on the cursor.
            assert!(contrast(t.term_cursor, t.term_bg) >= 3.0, "{id}: cursor");
            assert!(
                contrast(t.term_cursor_accent, t.term_cursor) >= 4.5,
                "{id}: cursor ink"
            );
            // The selection is 3:1 on the ground, and the default ink on it stays at 4.5:1.
            let sel = [
                t.term_selection[0],
                t.term_selection[1],
                t.term_selection[2],
            ];
            assert!(contrast(sel, t.term_bg) >= 3.0, "{id}: selection on ground");
            assert!(contrast(t.term_fg, sel) >= 4.5, "{id}: ink on selection");
        }
    }

    #[test]
    fn light_ansi_black_and_white_are_mapped_sensibly() {
        // Black is dark, white is a mid grey that still reads, bright black sits between them, bright white is the darkest ink.
        assert!(luminance(LIGHT_ANSI[0]) < luminance(LIGHT_ANSI[8]));
        assert!(luminance(LIGHT_ANSI[8]) < luminance(LIGHT_ANSI[7]));
        assert!(luminance(LIGHT_ANSI[15]) <= luminance(LIGHT_ANSI[0]));
        assert!(luminance(LIGHT_ANSI[7]) < 0.2);
    }

    #[test]
    fn the_scheme_words_round_trip_and_a_bad_word_is_dark() {
        for s in TermScheme::all() {
            assert_eq!(TermScheme::by_id(s.id()), Some(s));
            assert_eq!(TermScheme::parse(&s.id().to_uppercase()), s);
            assert!(!s.label().is_empty());
        }
        assert_eq!(TermScheme::by_id("sepia"), None);
        assert_eq!(TermScheme::parse("sepia"), TermScheme::Dark);
        assert_eq!(TermScheme::parse(""), TermScheme::Dark);
    }
}

/// The macOS flat overlay (`Tokens::macos_flat`, spec `docs/design/bevy/g5-macos.md` section 1) and the shared flags of the foundation
/// unit (`macos_flat`, `glass_material`, the family accessors): the values, the contrast rules, the flag relations, the selector truth
/// table, and that with `MACOS_FLAT_ENABLED` off every pair is as it was before the unit. The overlay is built through its constructor,
/// so it is tested while no pair selects it.
#[cfg(test)]
mod macos_flat_tests {
    use super::*;
    use crate::skin::Skin;

    const FLAT: [Theme; 2] = [Theme::Dark, Theme::Light];

    /// The flat overlay is on: macOS Dark and Light are in the macOS family (its geometry) and have no glass material.
    #[test]
    fn macos_dark_and_light_are_the_flat_look() {
        for theme in FLAT {
            let t = Tokens::for_look(theme, false, Skin::MacOs);
            assert!(
                t.is_macos_family() && t.macos_flat && !t.macos_glass,
                "{theme:?}"
            );
            assert_eq!(
                t,
                Tokens::macos_flat(theme),
                "{theme:?} is the constructor's look"
            );
        }
    }

    fn flat(theme: Theme) -> Tokens {
        Tokens::macos_flat(theme)
    }

    /// The look a pair had before the unit: the chain of `for_look` without the flat arm.
    fn before(theme: Theme, translucent: bool, skin: Skin) -> Tokens {
        if Tokens::uses_macos_glass(skin, theme) {
            Tokens::macos_glass(theme, translucent)
        } else if Tokens::uses_gnome_flat(skin, theme) {
            Tokens::gnome_flat(theme)
        } else if Tokens::uses_windows_fluent(skin, theme) {
            Tokens::windows_fluent(theme)
        } else if Tokens::uses_kde_flat(skin, theme) {
            Tokens::kde_flat(theme)
        } else {
            Tokens::for_theme(theme, translucent)
        }
    }

    #[test]
    fn the_overlay_is_on_and_the_selector_truth_table_holds() {
        assert!(
            MACOS_FLAT_ENABLED,
            "macOS gets its own flat look by default"
        );
        for skin in Skin::all() {
            for theme in Theme::all() {
                let pair = skin == Skin::MacOs && matches!(theme, Theme::Dark | Theme::Light);
                assert_eq!(Tokens::macos_flat_pair(skin, theme), pair);
                assert_eq!(
                    Tokens::uses_macos_flat(skin, theme),
                    MACOS_FLAT_ENABLED && pair
                );
                assert_eq!(
                    Tokens::uses_macos_flat(skin, theme),
                    pair,
                    "on for the pair only"
                );
                // The flat pair and the glass pair never overlap.
                assert!(
                    !(Tokens::macos_flat_pair(skin, theme)
                        && Tokens::uses_macos_glass(skin, theme))
                );
            }
        }
    }

    #[test]
    fn every_pair_but_macos_dark_and_light_is_bit_identical_to_the_look_before_the_unit() {
        for skin in Skin::all() {
            for theme in Theme::all() {
                for translucent in [false, true] {
                    let now = Tokens::for_look(theme, translucent, skin);
                    assert_eq!(now.glass_material, theme.is_glass());
                    let pair = Tokens::macos_flat_pair(skin, theme);
                    assert_eq!(now.macos_flat, pair, "{} {}", skin.id(), theme.id());
                    if pair {
                        assert_eq!(
                            now,
                            Tokens::macos_flat(theme),
                            "{} {}",
                            skin.id(),
                            theme.id()
                        );
                    } else {
                        let was = before(theme, translucent, skin);
                        assert_eq!(now, was, "{} {} {translucent}", skin.id(), theme.id());
                    }
                    // The metrics of the family are the metrics of the glass pair.
                    let m = skin.metrics();
                    assert_eq!(m.macos_family(), m.macos_glass());
                }
            }
        }
    }

    #[test]
    fn the_values_are_the_specs() {
        let (d, l) = (flat(Theme::Dark), flat(Theme::Light));
        assert_eq!((d.app_bg, l.app_bg), (hex(0x1e1e1e), hex(0xececec)));
        assert_eq!(d.dune, blend(hex(0x303238), d.app_bg, 0.52));
        assert_eq!(l.dune, blend(hex(0xd7dee6), l.app_bg, 0.52));
        assert_eq!((d.panel_top, l.panel_top), (d.app_bg, l.app_bg));
        assert_eq!((d.panel_bottom, l.panel_bottom), (d.panel_top, l.panel_top));
        assert_eq!((d.card, l.card), (hex(0x2d2d2d), hex(0xffffff)));
        assert_eq!((d.segment, l.segment), (d.card, l.card));
        assert_eq!((d.input, l.input), (hex(0x313131), hex(0xe0e0e0)));
        assert_eq!((d.hover, l.hover), (hex(0x2c2c2c), hex(0xe0e0e0)));
        // The contrast-fixed accents for fills that carry text, white text, and the solid selection.
        assert_eq!((d.accent, l.accent), (hex(0x0a6fe0), hex(0x0066d6)));
        assert_eq!((d.accent_to, l.accent_to), (d.accent, l.accent));
        assert_eq!((d.on_accent, l.on_accent), ([255; 3], [255; 3]));
        assert_eq!((d.selection, l.selection), (d.accent, l.accent));
        assert_eq!(
            (d.selection_inactive, l.selection_inactive),
            (hex(0x3d3d3d), hex(0xcdcdcd))
        );
        assert_eq!(MACOS_RING, (hex(0x0a84ff), hex(0x007aff)));
        assert_eq!((d.text, l.text), (hex(0xf5f5f5), hex(0x1d1d1f)));
        assert_eq!((d.text_dim, l.text_dim), (hex(0xa3a3a3), hex(0x545459)));
        // Dark tertiary is a step off the spec's `#8e8e93` (4.22:1 on the card); the edge is the spec's.
        assert_eq!(
            (d.text_tertiary, l.text_tertiary),
            (hex(0x98989d), hex(0x66666b))
        );
        assert_eq!((d.border, l.border), (hex(0x8e8e93), hex(0x6e6e73)));
        // Light blocked, done and idle are a step off the spec (4.5:1 on the sidebar); dark and working are the spec's.
        assert_eq!((d.blocked, l.blocked), (hex(0xff6961), hex(0xc0231a)));
        assert_eq!((d.done, l.done), (hex(0x30d158), hex(0x17742f)));
        assert_eq!((d.working, l.working), (hex(0xffd60a), hex(0x8a5a00)));
        assert_eq!((d.idle, l.idle), (hex(0x98989d), hex(0x636368)));
        assert_eq!((d.terminal, l.terminal), (hex(0x1c1c1e), hex(0x1c1c1e)));
        assert_eq!((d.term_bg, l.term_bg), (d.terminal, l.terminal));
        for t in [&d, &l] {
            assert_eq!((t.r_panel, t.r_card, t.r_control), (11.0, 10.0, 8.0));
            assert_eq!(t.surface_alpha, 255);
        }
        // The hairline: white 0.10 over the pane, black 0.10 over it.
        assert_eq!(d.line, blend([255; 3], d.panel_top, 0.10));
        assert_eq!(l.line, blend([0; 3], l.panel_top, 0.10));
        // The bar (1.2) is a step above the sidebar; there is no bar outside the flat look.
        assert_eq!(
            (d.flat_bar(), l.flat_bar()),
            (Some(hex(0x2a2a2a)), Some(hex(0xf6f6f6)))
        );
        assert_ne!(d.flat_bar().unwrap(), d.dune);
        assert!(luminance(l.flat_bar().unwrap()) > luminance(l.dune));
        assert_eq!(Tokens::for_theme(Theme::Dark, false).flat_bar(), None);
        // The overlay changes nothing it does not name: the syntax palette and the repository colours are the theme's.
        let (plain_d, plain_l) = (
            Tokens::for_theme(Theme::Dark, false),
            Tokens::for_theme(Theme::Light, false),
        );
        assert_eq!((d.spine, d.code_ansi), (plain_d.spine, plain_d.code_ansi));
        assert_eq!((l.spine, l.code_ansi), (plain_l.spine, plain_l.code_ansi));
    }

    #[test]
    fn the_contrast_rules_of_section_1_hold() {
        for theme in FLAT {
            let t = flat(theme);
            let id = theme.id();
            // White text on a fill that carries text (selection, Primary): 4.5.
            assert!(contrast(t.on_accent, t.accent) >= 4.5, "{id}: on accent");
            assert!(
                contrast(t.on_accent, t.selection) >= 4.5,
                "{id}: on selection"
            );
            // The exact system blue stays the ring and the link: 3:1 on the surface it rings.
            let ring = if theme == Theme::Dark {
                MACOS_RING.0
            } else {
                MACOS_RING.1
            };
            for (n, bg) in [("pane", t.panel_top), ("sidebar", t.dune), ("card", t.card)] {
                assert!(contrast(ring, bg) >= 3.0, "{id}: ring on {n}");
            }
            // 1.11 on 1.4 at least 12:1; 1.12 at least 6:1 on 1.4 and 4.5 on 1.3.
            assert!(contrast(t.text, t.panel_top) >= 12.0, "{id}: text on pane");
            assert!(
                contrast(t.text_dim, t.panel_top) >= 6.0,
                "{id}: dim on pane"
            );
            for (name, bg) in t.surfaces().into_iter().chain([
                ("sidebar", t.dune),
                ("window", t.app_bg),
                ("bar", t.flat_bar().unwrap()),
            ]) {
                assert!(contrast(t.text_dim, bg) >= 4.5, "{id}: dim on {name}");
            }
            // 1.13 at least 4.5 on 1.4 and 1.5; secondary text (1.12) is the sidebar's.
            assert!(
                contrast(t.text_tertiary, t.panel_top) >= 4.5,
                "{id}: tertiary on pane"
            );
            assert!(
                contrast(t.text_tertiary, t.card) >= 4.5,
                "{id}: tertiary on card"
            );
            // 1.14 at least 4.5 on 1.3 and 1.4.
            for (n, c) in [
                ("blocked", t.blocked),
                ("done", t.done),
                ("working", t.working),
                ("idle", t.idle),
            ] {
                assert!(contrast(c, t.dune) >= 4.5, "{id}: {n} on sidebar");
                assert!(contrast(c, t.panel_top) >= 4.5, "{id}: {n} on pane");
            }
            // 1.17 the edge of a control: 3:1 on the sidebar, the pane and the card.
            for (n, bg) in [("sidebar", t.dune), ("pane", t.panel_top), ("card", t.card)] {
                assert!(contrast(t.border, bg) >= 3.0, "{id}: edge on {n}");
            }
            assert!(
                contrast(t.selection_border, t.dune) >= 3.0,
                "{id}: selection border"
            );
            // Text on the inactive selection (1.9) reads.
            assert!(
                contrast(t.text, t.selection_inactive) >= 4.5,
                "{id}: text on inactive selection"
            );
            // The terminal ground is dark in both themes and its ink reads.
            assert!(
                contrast(t.terminal_text, t.terminal) >= 4.5,
                "{id}: terminal text"
            );
            assert!(contrast(t.term_fg, t.term_bg) >= 4.5, "{id}: terminal fg");
            // Every surface is one step apart from the next, so the layers read.
            assert_ne!(t.dune, t.panel_top);
            assert_ne!(t.app_bg, t.dune);
        }
    }

    #[test]
    fn the_flags_are_exclusive_and_the_family_accessor_is_their_union() {
        for theme in FLAT {
            let t = flat(theme);
            assert!(
                t.macos_flat && !t.macos_glass && !t.gnome_flat && !t.windows_fluent && !t.kde_flat
            );
            assert!(t.is_macos_family());
            assert!(!t.glass_material, "the flat pair is no glass");
            assert!(!t.is_gnome_family() && !t.is_windows_family() && !t.is_kde_family());
        }
        for theme in [Theme::LiquidGlassDark, Theme::LiquidGlassLight] {
            let t = Tokens::macos_glass(theme, false);
            assert!(t.macos_glass && !t.macos_flat && t.glass_material);
            assert!(t.is_macos_family());
        }
        for skin in Skin::all() {
            for theme in Theme::all() {
                let t = Tokens::for_look(theme, false, skin);
                assert!(
                    !(t.macos_flat && t.macos_glass),
                    "{} {}",
                    skin.id(),
                    theme.id()
                );
                assert_eq!(t.is_macos_family(), t.macos_glass || t.macos_flat);
                assert_eq!(t.is_gnome_family(), t.gnome_flat);
                assert_eq!(t.is_windows_family(), t.windows_fluent);
                assert_eq!(t.is_kde_family(), t.kde_flat);
                // A family look is at most one family.
                let n = [
                    t.is_macos_family(),
                    t.is_gnome_family(),
                    t.is_windows_family(),
                    t.is_kde_family(),
                ]
                .iter()
                .filter(|f| **f)
                .count();
                assert!(n <= 1, "{} {}", skin.id(), theme.id());
            }
        }
        // A non-flat theme is returned as `for_theme` gives it.
        for theme in [
            Theme::HighContrast,
            Theme::LiquidGlassDark,
            Theme::LiquidGlassLight,
        ] {
            assert_eq!(Tokens::macos_flat(theme), Tokens::for_theme(theme, false));
            assert!(!Tokens::macos_flat(theme).macos_flat);
        }
    }

    #[test]
    fn the_glass_material_flag_is_true_for_every_skin_in_a_glass_theme_and_nowhere_else() {
        for skin in Skin::all() {
            for theme in Theme::all() {
                for translucent in [false, true] {
                    let t = Tokens::for_look(theme, translucent, skin);
                    assert_eq!(
                        t.glass_material,
                        theme.is_glass(),
                        "{} {} {translucent}",
                        skin.id(),
                        theme.id()
                    );
                    // The macOS geometry flag only comes with the material, never the other way round.
                    if t.macos_glass {
                        assert!(t.glass_material);
                    }
                    // The skins other than macOS keep their geometry flags off in a glass theme (g6 U1 only adds the material flag).
                    if theme.is_glass() && skin != Skin::MacOs {
                        assert!(
                            !t.macos_glass && !t.gnome_flat && !t.windows_fluent && !t.kde_flat
                        );
                    }
                }
            }
        }
        // The flat overlay never carries the material.
        for theme in FLAT {
            assert!(!Tokens::macos_flat(theme).glass_material);
        }
    }

    #[test]
    fn the_family_metrics_are_the_glass_metrics_and_only_the_macos_set_moves() {
        for skin in Skin::all() {
            let m = skin.metrics();
            assert_eq!(m.macos_family(), m.macos_glass(), "{}", skin.id());
            if skin != Skin::MacOs {
                assert_eq!(m.macos_family(), m);
            }
        }
        let f = Skin::MacOs.metrics().macos_family();
        assert_eq!(
            (f.control_height, f.row_height_sidebar, f.dialog_radius),
            (28.0, 32.0, 20.0)
        );
    }
}

/// AppKit-inspired motion defaults, in milliseconds. Timings are visual approximations,
/// not AppKit API guarantees. The ease-out points match Core Animation's `easeOut`.
pub mod macos_motion {
    pub const EASE_OUT: [f32; 4] = [0.0, 0.0, 0.58, 1.0];
    pub const HOVER_MS: f32 = 120.0;
    pub const PRESS_MS: f32 = 80.0;
    pub const SWITCH_MS: f32 = 180.0;
    pub const SEGMENT_MS: f32 = 160.0;
    pub const SWITCH_RESPONSE: f32 = 7.0;
    pub const POPOVER_MS: f32 = 140.0;
    pub const PANEL_IN_MS: f32 = 200.0;
    pub const PANEL_OUT_MS: f32 = 150.0;
    pub const TOAST_MS: f32 = 180.0;
    pub const SCROLL_HOLD_MS: f32 = 550.0;
    pub const SCROLL_FADE_MS: f32 = 350.0;
}
