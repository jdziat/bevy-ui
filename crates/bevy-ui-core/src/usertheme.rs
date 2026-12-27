//! User themes: a JSON file per theme (`<config dir>/themes/*.json`) that carries a whole look: colours, metrics, the terminal
//! palette and font, UI fonts, motion, window shape, material and the base skin. Spec: `docs/design/bevy/theming-system.md`.
//!
//! Pure, no IO: the window reads the files and hands their bytes here. The parts, in order of use:
//!
//! - `parse_theme` turns bytes into a `UserTheme` (validated, bounds clamped with a warning) or `Parsed::Broken`.
//! - `ThemeSet::from_files` parses a folder's worth of files, drops duplicate ids and refuses files whose `extends` chain is a
//!   cycle, deeper than 4, or points at nothing.
//! - `ThemeSet::resolve` flattens one chain into a `ResolvedUser`.
//! - `Tokens::for_look_user` and `SkinMetrics::with_user` lay a `ResolvedUser` over the built-in look. With no user theme they
//!   return exactly what `Tokens::for_look` and the skin metrics return today.
//!
//! The tables at the top (`OVERRIDABLE_COLORS`, `READONLY_COLORS`, `OVERRIDABLE_METRICS`, `READONLY_METRICS`, ...) list every
//! field of `Tokens` and `SkinMetrics` with a decision. `Tokens::FIELD_NAMES` and `SkinMetrics::FIELD_NAMES` are generated from
//! the struct definitions (`field_struct!`), and `every_field_is_listed` fails when a field is in neither table.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde_json::{Map, Value, json};

use crate::skin::{SelectionStyle, SidebarStyle, Skin, SkinMetrics, TitlebarButtons, TitlebarSide};
use crate::tokens::{Rgb, Rgba, Scheme, TermScheme, Theme, Tokens, blend, contrast};

/// A theme file larger than this is ignored.
pub const MAX_FILE_BYTES: usize = 64 * 1024;
/// Longest string a theme file may hold.
pub const MAX_STRING: usize = 200;
/// Most user themes in one `extends` chain.
pub const MAX_CHAIN: usize = 4;
/// Most entries in a font list, and the longest name.
pub const MAX_FONT_ENTRIES: usize = 6;
pub const MAX_FONT_NAME: usize = 80;
/// The depth of nested colour expressions (`mix` inside `mix`).
const MAX_COLOR_DEPTH: usize = 4;

// ---- the decision tables ----

/// `Tokens` fields a theme may set through `colors`: (field, the file key that sets it). Declared in field order, which is also
/// the order a layer applies them in.
pub const OVERRIDABLE_COLORS: &[(&str, &str)] = &[
    ("app_bg", "colors.app_bg"),
    ("sky", "colors.sky"),
    ("dune", "colors.dune"),
    ("panel_top", "colors.panel_top"),
    ("panel_bottom", "colors.panel_bottom"),
    ("card", "colors.card"),
    ("input", "colors.input"),
    ("segment", "colors.segment"),
    ("hover", "colors.hover"),
    ("terminal", "colors.terminal"),
    ("terminal_text", "colors.terminal_text"),
    ("line", "colors.line"),
    ("border", "colors.border"),
    ("selection_border", "colors.selection_border"),
    ("code_bg", "colors.code_bg"),
    ("code_text", "colors.code_text"),
    ("code_ansi", "colors.code_ansi (16)"),
    ("text", "colors.text"),
    ("text_dim", "colors.text_dim"),
    ("accent", "colors.accent (alias: fans out)"),
    ("accent_to", "colors.accent_to"),
    ("on_accent", "colors.on_accent"),
    ("on_danger", "colors.on_danger"),
    ("blocked", "colors.blocked"),
    ("done", "colors.done"),
    ("working", "colors.working"),
    ("idle", "colors.idle"),
    ("edge", "colors.edge (rgba)"),
    ("shadow", "colors.shadow (rgba)"),
    ("spine", "colors.spine (8)"),
    ("surface_alpha", "colors.surface_alpha (0..=255)"),
    ("glass_blur", "colors.glass_blur (0..=MAX_GLASS_BLUR)"),
    ("r_panel", "colors.r_panel (0..=48)"),
    ("r_card", "colors.r_card (0..=48)"),
    ("r_control", "colors.r_control (0..=48)"),
    ("selection", "colors.selection"),
    ("selection_inactive", "colors.selection_inactive"),
    ("text_tertiary", "colors.text_tertiary"),
];

/// `Tokens` fields set by the `terminal` block, not `colors`, because the 4.5:1 terminal floor applies to them as a set.
pub const OVERRIDABLE_TERMINAL: &[(&str, &str)] = &[
    ("ansi", "terminal.ansi (16)"),
    ("term_fg", "terminal.fg (also sets terminal_text)"),
    ("term_bg", "terminal.bg (also sets terminal)"),
    ("term_cursor", "terminal.cursor"),
    ("term_cursor_accent", "terminal.cursor_accent"),
    ("term_selection", "terminal.selection (rgba)"),
];

/// `Tokens` fields no theme file sets, with the reason.
pub const READONLY_COLORS: &[(&str, &str)] = &[
    (
        "theme",
        "identity of the built-in base the kit and the gate read; set by `extends` and `glass`",
    ),
    (
        "scheme",
        "set by the file's `scheme` key only, so the base and the flag cannot disagree by accident",
    ),
    (
        "macos_glass",
        "identity flag of the macOS glass overlay; set by the base theme and the skin",
    ),
    (
        "macos_flat",
        "identity flag of the macOS flat overlay; set by the base theme and the skin",
    ),
    (
        "glass_material",
        "true for any skin in a Liquid Glass theme; set by the base theme, so a skin cannot lose the material by a key",
    ),
    (
        "gnome_flat",
        "identity flag of the GNOME flat overlay; set by the base theme and the skin",
    ),
    (
        "kde_flat",
        "identity flag of the KDE Breeze overlay; set by the base theme and the skin",
    ),
    (
        "windows_fluent",
        "identity flag of the Windows Fluent overlay; set by the base theme and the skin",
    ),
    (
        "user_accent",
        "set by `colors.accent` itself; tells the kit to keep the theme's accent over the skin's",
    ),
];

/// Names a colour alias may be given, and what each fans out to.
pub const COLOR_ALIASES: &[(&str, &str)] = &[
    (
        "accent",
        "accent, accent_to, on_accent, selection, selection_inactive",
    ),
    ("surface", "panel_top, panel_bottom"),
    ("background", "app_bg"),
    ("foreground", "text"),
    ("muted", "text_dim, text_tertiary"),
    ("danger", "blocked, on_danger"),
];

/// `SkinMetrics` fields a theme may set through `metrics`: (field, bounds or values).
pub const OVERRIDABLE_METRICS: &[(&str, &str)] = &[
    ("radius_control", "0..=32"),
    ("control_radius", "0..=32"),
    ("dialog_radius", "0..=32"),
    ("chip_radius", "0..=32"),
    ("radius_surface", "0..=32"),
    ("radius_window", "0..=32"),
    ("control_height", "20..=64"),
    ("control_height_large", "24..=64, not under control_height"),
    ("row_height", "24..=64"),
    ("pad_control_x", "0..=32"),
    ("pad_surface", "0..=32"),
    ("gap", "0..=32"),
    ("font_size_small", "9..=32, not over font_size_base"),
    ("font_size_base", "9..=32, between small and title"),
    ("font_size_title", "9..=32, not under font_size_base"),
    ("titlebar_height", "28..=64"),
    ("titlebar_button_side", "left | right"),
    (
        "titlebar_button_style",
        "traffic-lights | caption | round | breeze",
    ),
    ("titlebar_button_size", "12..=64"),
    ("title_font_size", "9..=32"),
    ("title_semibold", "bool"),
    ("title_icon", "0..=24"),
    ("sidebar_style", "source | pane | flat"),
    ("selection_style", "rounded-fill | accent-bar"),
    ("focus_ring_width", "2..=6"),
    ("scrollbar_width", "6..=16"),
    ("focus_ring_gap", "-4..=4"),
    ("focus_ring_alpha", "0.5..=1"),
    ("focus_ring_inner", "0..=4"),
    ("scrollbar_rest_width", "3..=scrollbar_width"),
    ("row_height_sidebar", "24..=64"),
    ("grid", "4..=16"),
    ("toolbar_item_height", "24..=64"),
    ("control_draw_height", "20..=64"),
];

/// `SkinMetrics` fields no theme file sets, with the reason.
pub const READONLY_METRICS: &[(&str, &str)] = &[
    (
        "shortcut_platform",
        "picks Cmd or Ctrl for every shortcut: the keymap, not a look",
    ),
    (
        "accent_light",
        "derived from the skin's accent; use colors.accent",
    ),
    (
        "accent_dark",
        "derived from the skin's accent; use colors.accent",
    ),
    (
        "font_family",
        "a static list of the skin; replaced by the `fonts` block",
    ),
];

/// The knobs of the whole-look blocks: (file key, what it replaces today). The drift test finds each one in the schema the
/// parser accepts and in the `dump` output, so a knob added to the kit without a decision here fails a test.
pub const KNOB_KEYS: &[(&str, &str)] = &[
    ("terminal.font_size", "FONT_SIZE (app.rs)"),
    ("terminal.scheme", "the terminal_scheme setting"),
    ("fonts.ui", "SkinMetrics::font_family"),
    ("fonts.ui_semibold", "the semibold UI face"),
    ("fonts.mono", "MONO_STACK, code blocks and the diff"),
    ("fonts.serif", "the serif face"),
    (
        "fonts.terminal",
        "jetbrains_mono_family and cascadia_code_family",
    ),
    ("motion.hover_ms", "Motion::hover_120"),
    ("motion.press_ms", "Motion::press_120"),
    ("motion.popover_ms", "Motion::popover_140"),
    ("motion.select_ms", "Motion::ease_out_200"),
    ("motion.ease", "motion::Ease"),
    ("motion.spring_omega", "Spring::OMEGA"),
    ("window.radius", "WINDOW_RADIUS"),
    ("window.hairline_alpha", "HAIRLINE_ALPHA"),
    ("window.shadow", "the window shadow strength"),
    ("material.ground_strength", "ground_blob_shapes strength"),
    ("material.blobs", "material_blobs"),
    ("material.sidebar_alpha", "the sidebar fill alpha"),
    ("material.capsule_alpha", "the toolbar capsule alpha"),
    ("material.card_shadow", "the card shadow"),
    ("material.popover_shadow", "the popover shadow"),
    ("material.alert_shadow", "the alert shadow"),
];

const TOP_KEYS: &[&str] = &[
    "format", "id", "name", "extends", "scheme", "skin", "glass", "colors", "metrics", "terminal",
    "fonts", "motion", "window", "material", "migrated", "x-web",
];
const TERMINAL_KEYS: &[&str] = &[
    "ansi",
    "fg",
    "bg",
    "cursor",
    "cursor_accent",
    "selection",
    "font",
    "font_size",
    "scheme",
];
const FONT_KEYS: &[&str] = &["ui", "ui_semibold", "mono", "serif", "terminal"];
const MOTION_KEYS: &[&str] = &[
    "hover_ms",
    "press_ms",
    "popover_ms",
    "select_ms",
    "ease",
    "spring_omega",
];
const WINDOW_KEYS: &[&str] = &["radius", "hairline_alpha", "shadow"];
const MATERIAL_KEYS: &[&str] = &[
    "ground_strength",
    "blobs",
    "sidebar_alpha",
    "capsule_alpha",
    "card_shadow",
    "popover_shadow",
    "alert_shadow",
];

/// True for the schema keys of a block: `block` is `motion`, `window`, ... and `key` one of its knobs.
#[cfg(test)]
fn schema_has(block: &str, key: &str) -> bool {
    let keys: &[&str] = match block {
        "terminal" => TERMINAL_KEYS,
        "fonts" => FONT_KEYS,
        "motion" => MOTION_KEYS,
        "window" => WINDOW_KEYS,
        "material" => MATERIAL_KEYS,
        _ => return false,
    };
    keys.contains(&key)
}

// ---- notices ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// A substitution or an ignored knob: nothing is wrong.
    Info,
    /// Something was clamped, ignored or fails a contrast check; the theme still loads.
    Warning,
    /// The file or the theme is refused.
    Error,
}

/// One message about a theme file: `themes/ocean.json:14 colors.accent: "#12" is not #rrggbb`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub severity: Severity,
    pub file: String,
    pub line: Option<u32>,
    pub key: String,
    pub message: String,
}

impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file)?;
        if let Some(l) = self.line {
            write!(f, ":{l}")?;
        }
        if !self.key.is_empty() {
            write!(f, " {}:", self.key)?;
        } else {
            write!(f, ":")?;
        }
        write!(f, " {}", self.message)
    }
}

// ---- ids ----

/// The ids a user theme may not take: the built-in ids, `system` and `liquid-glass`.
pub fn reserved_id(id: &str) -> bool {
    id == "system" || id == "liquid-glass" || Theme::all().iter().any(|t| t.id() == id)
}

/// 1 to 48 characters of `[a-z0-9-]`.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

// ---- colours ----

/// A colour as a file writes it.
#[derive(Debug, Clone, PartialEq)]
pub enum Color {
    /// `#rrggbb` (alpha 255, `false`) or `#rrggbbaa` (`true`).
    Hex(Rgba, bool),
    /// A Tokens colour name, as an operand of `mix`, `lighten` or `darken`.
    Ref(String),
    /// The OS accent, or this fallback, or the base theme's accent.
    SystemAccent(Option<Rgb>),
    /// White or black, whichever reads on the accent at 4.5:1.
    SystemAccentFg,
    Mix(Box<Color>, Box<Color>, f32),
    Lighten(Box<Color>, f32),
    Darken(Box<Color>, f32),
}

impl Color {
    /// Token names this expression reads.
    fn refs<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Color::Ref(n) => out.push(n),
            Color::Mix(a, b, _) => {
                a.refs(out);
                b.refs(out);
            }
            Color::Lighten(a, _) | Color::Darken(a, _) => a.refs(out),
            _ => {}
        }
    }

    fn uses_system(&self) -> bool {
        match self {
            Color::SystemAccent(_) | Color::SystemAccentFg => true,
            Color::Mix(a, b, _) => a.uses_system() || b.uses_system(),
            Color::Lighten(a, _) | Color::Darken(a, _) => a.uses_system(),
            _ => false,
        }
    }
}

/// `#rrggbb` or `#rrggbbaa`.
fn parse_hex(s: &str) -> Option<(Rgba, bool)> {
    let h = s.strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    if h.len() == 6 {
        Some(([(v >> 16) as u8, (v >> 8) as u8, v as u8, 255], false))
    } else {
        Some((
            [(v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8],
            true,
        ))
    }
}

fn hex_string(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn hex_string_a(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])
}

fn unit_number(v: &Value) -> Result<f32, String> {
    match v.as_f64() {
        Some(n) if n.is_finite() && (0.0..=1.0).contains(&n) => Ok(n as f32),
        Some(n) if n.is_finite() => Err(format!("{n} is not between 0 and 1")),
        _ => Err("is not a number".to_string()),
    }
}

fn parse_color(v: &Value, top: bool, depth: usize) -> Result<Color, String> {
    if depth > MAX_COLOR_DEPTH {
        return Err("colour expressions nest too deep".to_string());
    }
    match v {
        Value::String(s) => {
            if s.len() > MAX_STRING {
                return Err("string is too long".to_string());
            }
            if s.starts_with('#') {
                let (c, alpha) = parse_hex(s).ok_or_else(|| format!("\"{s}\" is not #rrggbb"))?;
                if alpha && !top {
                    return Err("alpha is not allowed inside a mix".to_string());
                }
                return Ok(Color::Hex(c, alpha));
            }
            match s.as_str() {
                "system-accent" => Ok(Color::SystemAccent(None)),
                "system-accent-fg" => Ok(Color::SystemAccentFg),
                n if !top && is_ref_name(n) => Ok(Color::Ref(n.to_string())),
                _ => Err(format!(
                    "\"{s}\" is not #rrggbb, system-accent, system-accent-fg or a mix"
                )),
            }
        }
        Value::Object(o) => {
            if o.len() != 1 && !o.contains_key("system") {
                return Err(
                    "a colour object has exactly one of mix, lighten, darken, system".into(),
                );
            }
            if let Some(sys) = o.get("system") {
                if o.keys().any(|k| k != "system" && k != "fallback") {
                    return Err("a system colour takes only `system` and `fallback`".into());
                }
                let fb = match o.get("fallback") {
                    None => None,
                    Some(Value::String(f)) => match parse_hex(f) {
                        Some((c, false)) => Some([c[0], c[1], c[2]]),
                        _ => return Err(format!("fallback \"{f}\" is not #rrggbb")),
                    },
                    Some(_) => return Err("fallback is not #rrggbb".into()),
                };
                return match sys.as_str() {
                    Some("accent") => Ok(Color::SystemAccent(fb)),
                    Some("accent-fg") => Ok(Color::SystemAccentFg),
                    _ => Err("`system` is accent or accent-fg".into()),
                };
            }
            let (k, a) = o.iter().next().expect("one key");
            let arr = a.as_array().ok_or_else(|| format!("{k} takes an array"))?;
            let sub = |x: &Value| parse_color(x, false, depth + 1).map(Box::new);
            match (k.as_str(), arr.as_slice()) {
                ("mix", [a, b, t]) => Ok(Color::Mix(sub(a)?, sub(b)?, unit_number(t)?)),
                ("lighten", [a, t]) => Ok(Color::Lighten(sub(a)?, unit_number(t)?)),
                ("darken", [a, t]) => Ok(Color::Darken(sub(a)?, unit_number(t)?)),
                ("mix", _) => Err("mix takes [colour, colour, amount]".into()),
                ("lighten" | "darken", _) => Err(format!("{k} takes [colour, amount]")),
                _ => Err(format!("unknown colour form `{k}`")),
            }
        }
        _ => Err("is not a colour".to_string()),
    }
}

/// White or black, whichever reaches 4.5:1 on `c` (white first, as `Tokens::macos_glass` picks `on_accent`).
fn ink_on(c: Rgb) -> Rgb {
    let white = [255u8; 3];
    if contrast(white, c) >= 4.5 {
        white
    } else {
        [0; 3]
    }
}

// ---- the field accessors (one macro line per field, so a table entry without one fails a test) ----

macro_rules! rgb_fields {
    ($($n:ident),* $(,)?) => {
        fn rgb_get(t: &Tokens, name: &str) -> Option<Rgb> {
            match name { $( stringify!($n) => Some(t.$n), )* _ => None }
        }
        fn rgb_set(t: &mut Tokens, name: &str, v: Rgb) -> bool {
            match name { $( stringify!($n) => { t.$n = v; true } )* _ => false }
        }
        const RGB_NAMES: &[&str] = &[$(stringify!($n)),*];
    };
}
rgb_fields!(
    app_bg,
    sky,
    dune,
    panel_top,
    panel_bottom,
    card,
    input,
    segment,
    hover,
    terminal,
    terminal_text,
    line,
    border,
    selection_border,
    code_bg,
    code_text,
    text,
    text_dim,
    accent,
    accent_to,
    on_accent,
    on_danger,
    blocked,
    done,
    working,
    idle,
    selection,
    selection_inactive,
    text_tertiary,
    term_fg,
    term_bg,
    term_cursor,
    term_cursor_accent,
);

macro_rules! f32_metrics {
    ($($n:ident),* $(,)?) => {
        fn metric_get(m: &SkinMetrics, name: &str) -> Option<f32> {
            match name { $( stringify!($n) => Some(m.$n), )* _ => None }
        }
        fn metric_set(m: &mut SkinMetrics, name: &str, v: f32) -> bool {
            match name { $( stringify!($n) => { m.$n = v; true } )* _ => false }
        }
        const NUM_METRICS: &[&str] = &[$(stringify!($n)),*];
    };
}
f32_metrics!(
    radius_control,
    control_radius,
    dialog_radius,
    chip_radius,
    radius_surface,
    radius_window,
    control_height,
    control_height_large,
    row_height,
    pad_control_x,
    pad_surface,
    gap,
    font_size_small,
    font_size_base,
    font_size_title,
    titlebar_height,
    titlebar_button_size,
    title_font_size,
    title_icon,
    focus_ring_width,
    scrollbar_width,
    focus_ring_gap,
    focus_ring_alpha,
    focus_ring_inner,
    scrollbar_rest_width,
    row_height_sidebar,
    grid,
    toolbar_item_height,
    control_draw_height,
);

/// What a `colors` key holds.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ColorKind {
    Rgb,
    Rgba,
    Array(usize),
    Num(f32, f32),
}

fn color_kind(name: &str) -> Option<ColorKind> {
    Some(match name {
        "edge" | "shadow" => ColorKind::Rgba,
        "code_ansi" => ColorKind::Array(16),
        "spine" => ColorKind::Array(8),
        "surface_alpha" => ColorKind::Num(0.0, 255.0),
        "glass_blur" => ColorKind::Num(0.0, crate::tokens::MAX_GLASS_BLUR as f32),
        // The built-in Liquid Glass Light panel is 34, so the spec's 32 is raised to 48.
        "r_panel" | "r_card" | "r_control" => ColorKind::Num(0.0, 48.0),
        n if OVERRIDABLE_COLORS.iter().any(|(f, _)| *f == n) && RGB_NAMES.contains(&n) => {
            ColorKind::Rgb
        }
        _ => return None,
    })
}

fn is_alias(name: &str) -> bool {
    COLOR_ALIASES.iter().any(|(a, _)| *a == name)
}

/// Names a mix operand may read: every Tokens colour.
fn is_ref_name(name: &str) -> bool {
    RGB_NAMES.contains(&name) || matches!(name, "edge" | "shadow" | "term_selection")
}

fn ref_get(t: &Tokens, name: &str) -> Option<Rgb> {
    match name {
        "edge" => Some([t.edge[0], t.edge[1], t.edge[2]]),
        "shadow" => Some([t.shadow[0], t.shadow[1], t.shadow[2]]),
        "term_selection" => Some([
            t.term_selection[0],
            t.term_selection[1],
            t.term_selection[2],
        ]),
        n => rgb_get(t, n),
    }
}

/// The order a layer applies keys in: aliases first, then the `colors` table, then the `terminal` keys. A colour expression
/// may read a name only if that name is applied earlier in the same layer or is not set in it at all.
fn apply_order() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = COLOR_ALIASES.iter().map(|(a, _)| *a).collect();
    v.extend(
        OVERRIDABLE_COLORS
            .iter()
            .map(|(n, _)| *n)
            .filter(|n| !is_alias(n)),
    );
    v.extend(OVERRIDABLE_TERMINAL.iter().map(|(n, _)| *n));
    v
}

// ---- metrics ----

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MetricVal {
    Num(f32),
    Bool(bool),
    Side(TitlebarSide),
    Buttons(TitlebarButtons),
    Sidebar(SidebarStyle),
    Selection(SelectionStyle),
}

fn metric_bounds(name: &str) -> Option<(f32, f32)> {
    Some(match name {
        "radius_control" | "control_radius" | "dialog_radius" | "chip_radius"
        | "radius_surface" | "radius_window" | "pad_control_x" | "pad_surface" | "gap" => {
            (0.0, 32.0)
        }
        // The macOS skin draws a 22 px control; the 24 px hit target is the kit's floor (`MIN_TARGET`), not this bound's.
        "control_height" | "control_draw_height" => (20.0, 64.0),
        "control_height_large" | "row_height" | "row_height_sidebar" | "toolbar_item_height" => {
            (24.0, 64.0)
        }
        "grid" => (4.0, 16.0),
        "font_size_small" | "font_size_base" | "font_size_title" | "title_font_size" => (9.0, 32.0),
        "titlebar_height" => (28.0, 64.0),
        "titlebar_button_size" => (12.0, 64.0),
        "title_icon" => (0.0, 24.0),
        "focus_ring_width" => (2.0, 6.0),
        "focus_ring_gap" => (-4.0, 4.0),
        "focus_ring_alpha" => (0.5, 1.0),
        "focus_ring_inner" => (0.0, 4.0),
        "scrollbar_width" => (6.0, 16.0),
        "scrollbar_rest_width" => (3.0, 16.0),
        _ => return None,
    })
}

fn parse_metric(name: &str, v: &Value) -> Option<Result<MetricVal, String>> {
    let enum_of = |v: &Value, allowed: &[&str]| -> Result<usize, String> {
        match v.as_str() {
            Some(s) => allowed
                .iter()
                .position(|a| *a == s)
                .ok_or_else(|| format!("\"{s}\" is not one of {}", allowed.join(", "))),
            None => Err(format!("is not one of {}", allowed.join(", "))),
        }
    };
    Some(match name {
        "title_semibold" => v
            .as_bool()
            .map(MetricVal::Bool)
            .ok_or_else(|| "is not true or false".to_string()),
        "titlebar_button_side" => enum_of(v, &["left", "right"])
            .map(|i| MetricVal::Side([TitlebarSide::Left, TitlebarSide::Right][i])),
        "titlebar_button_style" => enum_of(v, &["traffic-lights", "caption", "round", "breeze"])
            .map(|i| {
                MetricVal::Buttons(
                    [
                        TitlebarButtons::TrafficLights,
                        TitlebarButtons::Caption,
                        TitlebarButtons::Round,
                        TitlebarButtons::Breeze,
                    ][i],
                )
            }),
        "sidebar_style" => enum_of(v, &["source", "pane", "flat"]).map(|i| {
            MetricVal::Sidebar([SidebarStyle::Source, SidebarStyle::Pane, SidebarStyle::Flat][i])
        }),
        "selection_style" => enum_of(v, &["rounded-fill", "accent-bar"]).map(|i| {
            MetricVal::Selection([SelectionStyle::RoundedFill, SelectionStyle::AccentBar][i])
        }),
        n if NUM_METRICS.contains(&n) => match v.as_f64() {
            Some(x) if x.is_finite() => Ok(MetricVal::Num(x as f32)),
            _ => Err("is not a number".to_string()),
        },
        _ => return None,
    })
}

// ---- fonts, motion, window, material ----

/// One entry of a font list: a symbolic name or a family name (names only, never a path).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FontRef {
    SystemUi,
    SystemMono,
    SystemSerif,
    Family(String),
}

impl FontRef {
    pub fn parse(s: &str) -> Option<FontRef> {
        let t = s.trim();
        if t.is_empty() || t.chars().count() > MAX_FONT_NAME {
            return None;
        }
        if t.contains(['/', '\\', ':']) {
            return None;
        }
        Some(match t.to_ascii_lowercase().as_str() {
            "system-ui" => FontRef::SystemUi,
            "system-mono" => FontRef::SystemMono,
            "system-serif" => FontRef::SystemSerif,
            _ => FontRef::Family(t.to_string()),
        })
    }

    /// The name as a file writes it.
    pub fn name(&self) -> &str {
        match self {
            FontRef::SystemUi => "system-ui",
            FontRef::SystemMono => "system-mono",
            FontRef::SystemSerif => "system-serif",
            FontRef::Family(f) => f,
        }
    }
}

/// The five font slots of a theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontSlot {
    Ui,
    UiSemibold,
    Mono,
    Serif,
    Terminal,
}

impl FontSlot {
    pub const ALL: [FontSlot; 5] = [
        FontSlot::Ui,
        FontSlot::UiSemibold,
        FontSlot::Mono,
        FontSlot::Serif,
        FontSlot::Terminal,
    ];

    pub fn key(self) -> &'static str {
        match self {
            FontSlot::Ui => "ui",
            FontSlot::UiSemibold => "ui_semibold",
            FontSlot::Mono => "mono",
            FontSlot::Serif => "serif",
            FontSlot::Terminal => "terminal",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FontSlot::Ui => "UI font",
            FontSlot::UiSemibold => "UI semibold font",
            FontSlot::Mono => "Mono font",
            FontSlot::Serif => "Serif font",
            FontSlot::Terminal => "Terminal font",
        }
    }

    /// Slots whose faces must be monospace (cell metrics depend on it).
    pub fn needs_monospace(self) -> bool {
        matches!(self, FontSlot::Mono | FontSlot::Terminal)
    }
}

/// The font lists a theme asks for, by slot. `None`: the theme says nothing and the skin's own face stays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct FontLists {
    pub ui: Option<Vec<FontRef>>,
    pub ui_semibold: Option<Vec<FontRef>>,
    pub mono: Option<Vec<FontRef>>,
    pub serif: Option<Vec<FontRef>>,
    pub terminal: Option<Vec<FontRef>>,
}

impl FontLists {
    pub fn get(&self, slot: FontSlot) -> Option<&Vec<FontRef>> {
        match slot {
            FontSlot::Ui => self.ui.as_ref(),
            FontSlot::UiSemibold => self.ui_semibold.as_ref(),
            FontSlot::Mono => self.mono.as_ref(),
            FontSlot::Serif => self.serif.as_ref(),
            FontSlot::Terminal => self.terminal.as_ref(),
        }
    }

    fn slot_mut(&mut self, slot: FontSlot) -> &mut Option<Vec<FontRef>> {
        match slot {
            FontSlot::Ui => &mut self.ui,
            FontSlot::UiSemibold => &mut self.ui_semibold,
            FontSlot::Mono => &mut self.mono,
            FontSlot::Serif => &mut self.serif,
            FontSlot::Terminal => &mut self.terminal,
        }
    }

    pub fn is_empty(&self) -> bool {
        FontSlot::ALL.iter().all(|s| self.get(*s).is_none())
    }

    /// `over` wins slot by slot.
    fn merged(&self, over: &FontLists) -> FontLists {
        let mut out = self.clone();
        for s in FontSlot::ALL {
            if let Some(l) = over.get(s) {
                *out.slot_mut(s) = Some(l.clone());
            }
        }
        out
    }

    /// A stable key of the lists: the window reinstalls fonts only when `(skin, macos_glass, this)` change.
    pub fn key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut h);
        h.finish()
    }
}

/// One substitution or skip the font resolver made: `UI font: "SF Pro Text" not found, using Inter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedFonts {
    pub slot: FontSlot,
    /// The entry as the theme wrote it.
    pub wanted: String,
    /// The family used instead (the next entry that resolved, else the bundled face).
    pub got: String,
    /// `not found`, `not installed`, `not monospace`, ...
    pub why: String,
}

impl ResolvedFonts {
    pub fn message(&self) -> String {
        format!(
            "{}: \"{}\" {}, using {}",
            self.slot.label(),
            self.wanted,
            self.why,
            self.got
        )
    }
}

/// The lookups the font resolver needs. The kit implements it over the installed fonts (unit F); a test injects a fake.
pub trait FontLookup {
    /// The family name a symbolic entry resolves to on this OS, or `None` when the OS cannot answer.
    fn system_family(&self, kind: &FontRef) -> Option<String>;
    /// The installed family that matches `name` (case-insensitive), by its canonical name.
    fn installed_family(&self, name: &str) -> Option<String>;
    /// True when the family's advances are equal (or its fixed-pitch flag is set).
    fn is_monospace(&self, family: &str) -> bool;
}

/// Walk one list: the families that resolved, in order, with the bundled face last and always present, and one
/// `ResolvedFonts` for every entry that did not resolve. Never empty, never fails.
pub fn resolve_font_list(
    slot: FontSlot,
    refs: &[FontRef],
    lookup: &dyn FontLookup,
    bundled: &str,
) -> (Vec<String>, Vec<ResolvedFonts>) {
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut misses: Vec<(usize, String, &'static str)> = Vec::new();
    for (i, r) in refs.iter().enumerate() {
        let hit = match r {
            FontRef::Family(n) => lookup.installed_family(n),
            sys => lookup.system_family(sys),
        };
        match hit {
            None => misses.push((i, r.name().to_string(), "not found")),
            Some(f) if slot.needs_monospace() && !lookup.is_monospace(&f) => {
                misses.push((i, r.name().to_string(), "is not monospace"))
            }
            Some(f) => {
                if !found.iter().any(|(_, g)| g.eq_ignore_ascii_case(&f)) {
                    found.push((i, f));
                }
            }
        }
    }
    let mut families: Vec<String> = found.iter().map(|(_, f)| f.clone()).collect();
    if !families.iter().any(|f| f.eq_ignore_ascii_case(bundled)) {
        families.push(bundled.to_string());
    }
    let notes = misses
        .into_iter()
        .map(|(i, wanted, why)| ResolvedFonts {
            slot,
            wanted,
            got: found
                .iter()
                .find(|(j, _)| *j > i)
                .map(|(_, f)| f.clone())
                .unwrap_or_else(|| bundled.to_string()),
            why: why.to_string(),
        })
        .collect();
    (families, notes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EaseKind {
    Linear,
    OutCubic,
}

/// The motion presets of a theme; `None` keeps the kit's own number. Reduced motion is not here and cannot be set by a theme.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MotionKnobs {
    pub hover_ms: Option<u32>,
    pub press_ms: Option<u32>,
    pub popover_ms: Option<u32>,
    pub select_ms: Option<u32>,
    pub ease: Option<EaseKind>,
    pub spring_omega: Option<f32>,
}

impl MotionKnobs {
    fn merged(&self, o: &MotionKnobs) -> MotionKnobs {
        MotionKnobs {
            hover_ms: o.hover_ms.or(self.hover_ms),
            press_ms: o.press_ms.or(self.press_ms),
            popover_ms: o.popover_ms.or(self.popover_ms),
            select_ms: o.select_ms.or(self.select_ms),
            ease: o.ease.or(self.ease),
            spring_omega: o.spring_omega.or(self.spring_omega),
        }
    }
}

/// The window shape of a theme, where the window is already rounded.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WindowKnobs {
    pub radius: Option<f32>,
    pub hairline_alpha: Option<u8>,
    pub shadow: Option<f32>,
}

impl WindowKnobs {
    fn merged(&self, o: &WindowKnobs) -> WindowKnobs {
        WindowKnobs {
            radius: o.radius.or(self.radius),
            hairline_alpha: o.hairline_alpha.or(self.hairline_alpha),
            shadow: o.shadow.or(self.shadow),
        }
    }
}

/// One blob of the material tint: position and size as the kit's `material_blobs` reads them, alpha 0 to 0.12.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlobKnob {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub alpha: f32,
    pub color: Rgb,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowKnob {
    pub blur: f32,
    pub y: f32,
    pub alpha: f32,
}

/// The glass material of a theme; honoured only on a glass base.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MaterialKnobs {
    pub ground_strength: Option<f32>,
    pub blobs: Option<[BlobKnob; 3]>,
    pub sidebar_alpha: Option<f32>,
    pub capsule_alpha: Option<f32>,
    pub card_shadow: Option<ShadowKnob>,
    pub popover_shadow: Option<ShadowKnob>,
    pub alert_shadow: Option<ShadowKnob>,
}

impl MaterialKnobs {
    fn merged(&self, o: &MaterialKnobs) -> MaterialKnobs {
        MaterialKnobs {
            ground_strength: o.ground_strength.or(self.ground_strength),
            blobs: o.blobs.or(self.blobs),
            sidebar_alpha: o.sidebar_alpha.or(self.sidebar_alpha),
            capsule_alpha: o.capsule_alpha.or(self.capsule_alpha),
            card_shadow: o.card_shadow.or(self.card_shadow),
            popover_shadow: o.popover_shadow.or(self.popover_shadow),
            alert_shadow: o.alert_shadow.or(self.alert_shadow),
        }
    }
}

// ---- the parsed theme ----

/// A value under `colors`.
#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    C(Color),
    N(f32),
    A(Vec<Color>),
}

/// The `terminal` block.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TerminalLayer {
    pub ansi: Option<Vec<Color>>,
    pub fg: Option<Color>,
    pub bg: Option<Color>,
    pub cursor: Option<Color>,
    pub cursor_accent: Option<Color>,
    pub selection: Option<Color>,
    pub font_size: Option<f32>,
    /// `terminal.scheme`: `dark`, `follow` or `light` (the theme's default for the terminal colours).
    pub scheme: Option<TermScheme>,
}

/// One theme file, parsed and validated. Not yet resolved against `extends`.
#[derive(Debug, Clone, PartialEq)]
pub struct UserTheme {
    /// The file it came from, as the notices name it.
    pub file: String,
    pub id: String,
    pub name: String,
    pub extends: Option<String>,
    pub scheme: Option<Scheme>,
    pub skin: Option<Skin>,
    pub glass: Option<bool>,
    pub colors: BTreeMap<String, Val>,
    pub metrics: BTreeMap<String, MetricVal>,
    pub terminal: TerminalLayer,
    pub fonts: FontLists,
    pub motion: MotionKnobs,
    pub window: WindowKnobs,
    pub material: MaterialKnobs,
    /// Written by the migration of the web build's `user_themes`.
    pub migrated: bool,
    /// What the migration could not map, kept untouched.
    pub x_web: Option<Value>,
    /// The first line of each `block.key`, for notices raised after parsing.
    pub lines: BTreeMap<String, u32>,
    /// Clamps and ignored keys found while parsing.
    pub notices: Vec<Notice>,
}

/// The result of reading one file.
#[derive(Debug, Clone, PartialEq)]
pub enum Parsed {
    Theme(Box<UserTheme>),
    /// The file is refused: it does not appear selectable, and the notice says why.
    Broken(Notice),
}

struct P<'a> {
    file: &'a str,
    text: &'a str,
    out: Vec<Notice>,
    lines: BTreeMap<String, u32>,
}

impl<'a> P<'a> {
    fn line(&self, path: &[&str]) -> Option<u32> {
        let mut at = 0usize;
        let mut found = None;
        for seg in path {
            let pat = format!("\"{seg}\"");
            match self.text[at..].find(&pat) {
                Some(i) => {
                    at += i + pat.len();
                    found = Some(at - 1);
                }
                None => break,
            }
        }
        found.map(|off| self.text[..off].bytes().filter(|b| *b == b'\n').count() as u32 + 1)
    }

    fn note(&mut self, sev: Severity, path: &[&str], msg: impl Into<String>) {
        let line = self.line(path);
        let key = path.join(".");
        if let Some(l) = line {
            self.lines.entry(key.clone()).or_insert(l);
        }
        self.out.push(Notice {
            severity: sev,
            file: self.file.to_string(),
            line,
            key,
            message: msg.into(),
        });
    }

    fn warn(&mut self, path: &[&str], msg: impl Into<String>) {
        self.note(Severity::Warning, path, msg);
    }

    fn mark(&mut self, path: &[&str]) {
        if let Some(l) = self.line(path) {
            self.lines.entry(path.join(".")).or_insert(l);
        }
    }

    /// A number held to `lo..=hi`: out of range is clamped with a warning, anything else is `None` with a warning.
    fn bounded(&mut self, path: &[&str], v: &Value, lo: f32, hi: f32) -> Option<f32> {
        match v.as_f64() {
            Some(x) if x.is_finite() => {
                let x = x as f32;
                if x < lo || x > hi {
                    let c = x.clamp(lo, hi);
                    self.warn(path, format!("{x} is outside {lo} to {hi}, using {c}"));
                    Some(c)
                } else {
                    Some(x)
                }
            }
            _ => {
                self.warn(path, "is not a number, ignored");
                None
            }
        }
    }

    fn unknown(&mut self, block: &str, k: &str, known: &[&str]) -> bool {
        if k.starts_with("//") {
            return true;
        }
        if !known.contains(&k) {
            let path: Vec<&str> = if block.is_empty() {
                vec![k]
            } else {
                vec![block, k]
            };
            self.warn(&path, "unknown key, ignored");
            return true;
        }
        false
    }
}

fn broken(file: &str, line: Option<u32>, key: &str, msg: impl Into<String>) -> Parsed {
    Parsed::Broken(Notice {
        severity: Severity::Error,
        file: file.to_string(),
        line,
        key: key.to_string(),
        message: msg.into(),
    })
}

/// Read one theme file. Never panics: it walks the JSON with `get` and `as_*` only.
pub fn parse_theme(file: &str, bytes: &[u8]) -> Parsed {
    if bytes.len() > MAX_FILE_BYTES {
        return broken(
            file,
            None,
            "",
            format!(
                "file is {} bytes, over the {} KB limit, ignored",
                bytes.len(),
                MAX_FILE_BYTES / 1024
            ),
        );
    }
    let root: Value = match serde_json::from_slice(bytes) {
        Ok(v) => v,
        Err(e) => {
            let l = e.line();
            return broken(
                file,
                if l > 0 { Some(l as u32) } else { None },
                "",
                format!("not valid JSON: {e}"),
            );
        }
    };
    let text = String::from_utf8_lossy(bytes).into_owned();
    let Some(obj) = root.as_object() else {
        return broken(file, Some(1), "", "a theme file is a JSON object");
    };
    let mut p = P {
        file,
        text: &text,
        out: Vec::new(),
        lines: BTreeMap::new(),
    };

    match obj.get("format") {
        Some(v) if v.as_u64() == Some(1) => {}
        None => p.warn(&["format"], "missing, reading it as 1"),
        Some(_) => {
            let l = p.line(&["format"]);
            return broken(file, l, "format", "is not 1: written by a newer build?");
        }
    }
    let id = match obj.get("id").and_then(Value::as_str) {
        Some(s) if valid_id(s) && !reserved_id(s) => s.to_string(),
        Some(s) => {
            let l = p.line(&["id"]);
            let why = if reserved_id(s) {
                format!("\"{s}\" is a built-in id")
            } else {
                format!("\"{s}\" is not 1 to 48 characters of a-z, 0-9 and -")
            };
            return broken(file, l, "id", why);
        }
        None => return broken(file, Some(1), "id", "is missing"),
    };
    let name = match obj.get("name") {
        None => id.clone(),
        Some(Value::String(s)) if !s.trim().is_empty() && s.chars().count() <= MAX_STRING => {
            s.trim().to_string()
        }
        Some(_) => {
            p.warn(
                &["name"],
                "is not a string of 1 to 200 characters, using the id",
            );
            id.clone()
        }
    };
    let extends = match obj.get("extends") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if valid_id(s) => Some(s.clone()),
        Some(_) => {
            let l = p.line(&["extends"]);
            return broken(file, l, "extends", "is not a theme id");
        }
    };
    let scheme = match obj.get("scheme") {
        None => None,
        Some(v) => match v.as_str() {
            Some("dark") => Some(Scheme::Dark),
            Some("light") => Some(Scheme::Light),
            _ => {
                let l = p.line(&["scheme"]);
                return broken(file, l, "scheme", "is not dark or light");
            }
        },
    };
    if scheme.is_none() && extends.is_none() {
        return broken(
            file,
            Some(1),
            "scheme",
            "is required when there is no `extends`",
        );
    }
    let skin = match obj.get("skin") {
        None => None,
        Some(v) => match v.as_str().and_then(Skin::by_id) {
            Some(s) => Some(s),
            None => {
                p.warn(&["skin"], "is not macos, windows, gnome or kde, ignored");
                None
            }
        },
    };
    let glass = match obj.get("glass") {
        None => None,
        Some(Value::Bool(b)) => Some(*b),
        Some(_) => {
            p.warn(&["glass"], "is not true or false, ignored");
            None
        }
    };

    for k in obj.keys() {
        if !k.starts_with("//") && !TOP_KEYS.contains(&k.as_str()) {
            p.warn(&[k], "unknown key, ignored");
        }
    }

    let colors = parse_colors(&mut p, obj.get("colors"));
    let metrics = parse_metrics(&mut p, obj.get("metrics"));
    let terminal_block = parse_terminal(&mut p, obj.get("terminal"));
    let (mut terminal, term_font) = terminal_block;
    let mut fonts = parse_fonts(&mut p, obj.get("fonts"));
    if fonts.terminal.is_none() {
        fonts.terminal = term_font;
    }
    let motion = parse_motion(&mut p, obj.get("motion"));
    let window = parse_window(&mut p, obj.get("window"));
    let material = parse_material(&mut p, obj.get("material"));
    terminal.font_size = terminal.font_size.filter(|s| s.is_finite());

    p.mark(&["colors"]);
    Parsed::Theme(Box::new(UserTheme {
        file: file.to_string(),
        id,
        name,
        extends,
        scheme,
        skin,
        glass,
        colors,
        metrics,
        terminal,
        fonts,
        motion,
        window,
        material,
        migrated: obj.get("migrated").and_then(Value::as_bool) == Some(true),
        x_web: obj.get("x-web").cloned(),
        lines: p.lines.clone(),
        notices: p.out,
    }))
}

fn block<'v>(p: &mut P, name: &str, v: Option<&'v Value>) -> Option<&'v Map<String, Value>> {
    match v {
        None | Some(Value::Null) => None,
        Some(Value::Object(m)) => Some(m),
        Some(_) => {
            p.warn(&[name], "is not an object, ignored");
            None
        }
    }
}

fn parse_colors(p: &mut P, v: Option<&Value>) -> BTreeMap<String, Val> {
    let mut out = BTreeMap::new();
    let Some(m) = block(p, "colors", v) else {
        return out;
    };
    for (k, v) in m {
        if k.starts_with("//") {
            continue;
        }
        let path = ["colors", k.as_str()];
        let kind = if is_alias(k) {
            Some(ColorKind::Rgb)
        } else {
            color_kind(k)
        };
        let Some(kind) = kind else {
            if is_ref_name(k) {
                p.warn(&path, "is read-only here (see the terminal block), ignored");
            } else {
                p.warn(&path, "unknown key, ignored");
            }
            continue;
        };
        p.mark(&path);
        match kind {
            ColorKind::Rgb | ColorKind::Rgba => match parse_color(v, true, 0) {
                Ok(c) => {
                    out.insert(k.clone(), Val::C(c));
                }
                Err(e) => p.warn(&path, format!("{e}, ignored")),
            },
            ColorKind::Num(lo, hi) => {
                if let Some(x) = p.bounded(&path, v, lo, hi) {
                    out.insert(k.clone(), Val::N(x.round()));
                }
            }
            ColorKind::Array(n) => match v.as_array() {
                Some(a) if a.len() == n => {
                    let parsed: Result<Vec<Color>, String> =
                        a.iter().map(|x| parse_color(x, true, 0)).collect();
                    match parsed {
                        Ok(list) => {
                            out.insert(k.clone(), Val::A(list));
                        }
                        Err(e) => p.warn(&path, format!("{e}, ignored")),
                    }
                }
                _ => p.warn(
                    &path,
                    format!("is not a list of exactly {n} colours, ignored"),
                ),
            },
        }
    }
    out
}

fn parse_metrics(p: &mut P, v: Option<&Value>) -> BTreeMap<String, MetricVal> {
    let mut out = BTreeMap::new();
    let Some(m) = block(p, "metrics", v) else {
        return out;
    };
    for (k, v) in m {
        if k.starts_with("//") {
            continue;
        }
        let path = ["metrics", k.as_str()];
        if READONLY_METRICS.iter().any(|(n, _)| n == k) {
            p.warn(&path, "is read-only, ignored");
            continue;
        }
        match parse_metric(k, v) {
            None => p.warn(&path, "unknown key, ignored"),
            Some(Err(e)) => p.warn(&path, format!("{e}, ignored")),
            Some(Ok(MetricVal::Num(x))) => {
                let (lo, hi) = metric_bounds(k).unwrap_or((0.0, 0.0));
                p.mark(&path);
                if x < lo || x > hi {
                    let c = x.clamp(lo, hi);
                    p.warn(&path, format!("{x} is outside {lo} to {hi}, using {c}"));
                    out.insert(k.clone(), MetricVal::Num(c));
                } else {
                    out.insert(k.clone(), MetricVal::Num(x));
                }
            }
            Some(Ok(val)) => {
                p.mark(&path);
                out.insert(k.clone(), val);
            }
        }
    }
    out
}

fn font_list(p: &mut P, path: &[&str], v: &Value) -> Option<Vec<FontRef>> {
    let items: Vec<&Value> = match v {
        Value::String(_) => vec![v],
        Value::Array(a) => a.iter().collect(),
        _ => {
            p.warn(path, "is not a list of font names, ignored");
            return None;
        }
    };
    if items.len() > MAX_FONT_ENTRIES {
        p.warn(
            path,
            format!("more than {MAX_FONT_ENTRIES} entries, the rest are ignored"),
        );
    }
    let mut out: Vec<FontRef> = Vec::new();
    for it in items.into_iter().take(MAX_FONT_ENTRIES) {
        match it.as_str().and_then(FontRef::parse) {
            Some(r) => {
                if !out
                    .iter()
                    .any(|o| o.name().eq_ignore_ascii_case(r.name()))
                {
                    out.push(r);
                }
            }
            None => p.warn(
                path,
                "an entry is not a font name (names only: no path, no : and at most 80 characters), skipped",
            ),
        }
    }
    Some(out)
}

fn parse_fonts(p: &mut P, v: Option<&Value>) -> FontLists {
    let mut out = FontLists::default();
    let Some(m) = block(p, "fonts", v) else {
        return out;
    };
    for (k, v) in m {
        if p.unknown("fonts", k, FONT_KEYS) {
            continue;
        }
        let slot = FontSlot::ALL.into_iter().find(|s| s.key() == k);
        if let Some(slot) = slot {
            p.mark(&["fonts", k]);
            *out.slot_mut(slot) = font_list(p, &["fonts", k], v);
        }
    }
    out
}

fn parse_terminal(p: &mut P, v: Option<&Value>) -> (TerminalLayer, Option<Vec<FontRef>>) {
    let mut t = TerminalLayer::default();
    let mut font = None;
    let Some(m) = block(p, "terminal", v) else {
        return (t, font);
    };
    for (k, v) in m {
        if p.unknown("terminal", k, TERMINAL_KEYS) {
            continue;
        }
        let path = ["terminal", k.as_str()];
        p.mark(&path);
        let one = |p: &mut P| -> Option<Color> {
            match parse_color(v, true, 0) {
                Ok(c) => Some(c),
                Err(e) => {
                    p.warn(&path, format!("{e}, ignored"));
                    None
                }
            }
        };
        match k.as_str() {
            "ansi" => match v.as_array() {
                Some(a) if a.len() == 16 => {
                    let r: Result<Vec<Color>, String> =
                        a.iter().map(|x| parse_color(x, true, 0)).collect();
                    match r {
                        Ok(l) => t.ansi = Some(l),
                        Err(e) => p.warn(&path, format!("{e}, ignored")),
                    }
                }
                _ => p.warn(&path, "is not a list of exactly 16 colours, ignored"),
            },
            "fg" => t.fg = one(p),
            "bg" => t.bg = one(p),
            "cursor" => t.cursor = one(p),
            "cursor_accent" => t.cursor_accent = one(p),
            "selection" => t.selection = one(p),
            "font" => font = font_list(p, &path, v),
            "font_size" => t.font_size = p.bounded(&path, v, 8.0, 32.0),
            "scheme" => match v.as_str().and_then(TermScheme::by_id) {
                Some(s) => t.scheme = Some(s),
                None => p.warn(&path, "is not dark, follow or light, ignored"),
            },
            _ => {}
        }
    }
    (t, font)
}

fn parse_motion(p: &mut P, v: Option<&Value>) -> MotionKnobs {
    let mut o = MotionKnobs::default();
    let Some(m) = block(p, "motion", v) else {
        return o;
    };
    for (k, v) in m {
        if p.unknown("motion", k, MOTION_KEYS) {
            continue;
        }
        let path = ["motion", k.as_str()];
        p.mark(&path);
        let ms = |p: &mut P| p.bounded(&path, v, 0.0, 600.0).map(|x| x.round() as u32);
        match k.as_str() {
            "hover_ms" => o.hover_ms = ms(p),
            "press_ms" => o.press_ms = ms(p),
            "popover_ms" => o.popover_ms = ms(p),
            "select_ms" => o.select_ms = ms(p),
            "ease" => match v.as_str() {
                Some("linear") => o.ease = Some(EaseKind::Linear),
                Some("out-cubic") => o.ease = Some(EaseKind::OutCubic),
                _ => p.warn(&path, "is not linear or out-cubic, ignored"),
            },
            "spring_omega" => o.spring_omega = p.bounded(&path, v, 10.0, 40.0),
            _ => {}
        }
    }
    o
}

fn parse_window(p: &mut P, v: Option<&Value>) -> WindowKnobs {
    let mut o = WindowKnobs::default();
    let Some(m) = block(p, "window", v) else {
        return o;
    };
    for (k, v) in m {
        if p.unknown("window", k, WINDOW_KEYS) {
            continue;
        }
        let path = ["window", k.as_str()];
        p.mark(&path);
        match k.as_str() {
            "radius" => o.radius = p.bounded(&path, v, 0.0, 24.0),
            "hairline_alpha" => {
                o.hairline_alpha = p.bounded(&path, v, 0.0, 64.0).map(|x| x.round() as u8)
            }
            "shadow" => o.shadow = p.bounded(&path, v, 0.0, 1.0),
            _ => {}
        }
    }
    o
}

fn parse_shadow(p: &mut P, path: &[&str], v: &Value) -> Option<ShadowKnob> {
    let Some(m) = v.as_object() else {
        p.warn(path, "is not {blur, y, alpha}, ignored");
        return None;
    };
    let get = |p: &mut P, key: &str, lo: f32, hi: f32| -> Option<f32> {
        let mut full: Vec<&str> = path.to_vec();
        full.push(key);
        p.bounded(&full, m.get(key)?, lo, hi)
    };
    let blur = get(p, "blur", 0.0, 48.0);
    let y = get(p, "y", -16.0, 16.0);
    let alpha = get(p, "alpha", 0.0, 0.5);
    match (blur, y, alpha) {
        (Some(blur), Some(y), Some(alpha)) => Some(ShadowKnob { blur, y, alpha }),
        _ => {
            p.warn(path, "needs blur, y and alpha, ignored");
            None
        }
    }
}

fn parse_material(p: &mut P, v: Option<&Value>) -> MaterialKnobs {
    let mut o = MaterialKnobs::default();
    let Some(m) = block(p, "material", v) else {
        return o;
    };
    for (k, v) in m {
        if p.unknown("material", k, MATERIAL_KEYS) {
            continue;
        }
        let path = ["material", k.as_str()];
        p.mark(&path);
        match k.as_str() {
            "ground_strength" => o.ground_strength = p.bounded(&path, v, 0.0, 1.0),
            "sidebar_alpha" => o.sidebar_alpha = p.bounded(&path, v, 0.5, 1.0),
            "capsule_alpha" => o.capsule_alpha = p.bounded(&path, v, 0.5, 1.0),
            "card_shadow" => o.card_shadow = parse_shadow(p, &path, v),
            "popover_shadow" => o.popover_shadow = parse_shadow(p, &path, v),
            "alert_shadow" => o.alert_shadow = parse_shadow(p, &path, v),
            "blobs" => match v.as_array() {
                Some(a) if a.len() == 3 => {
                    let mut blobs = Vec::new();
                    for (i, b) in a.iter().enumerate() {
                        let idx = i.to_string();
                        let bp = ["material", "blobs", idx.as_str()];
                        let Some(bm) = b.as_object() else {
                            p.warn(&bp, "is not {x, y, r, alpha, color}, ignored");
                            break;
                        };
                        let num = |p: &mut P, key: &str, lo: f32, hi: f32| {
                            let full = ["material", "blobs", key];
                            bm.get(key).and_then(|v| p.bounded(&full, v, lo, hi))
                        };
                        let x = num(p, "x", -2.0, 3.0);
                        let y = num(p, "y", -2.0, 3.0);
                        let r = num(p, "r", 0.0, 3.0);
                        let alpha = num(p, "alpha", 0.0, 0.12);
                        let color = bm
                            .get("color")
                            .and_then(Value::as_str)
                            .and_then(parse_hex)
                            .map(|(c, _)| [c[0], c[1], c[2]]);
                        match (x, y, r, alpha, color) {
                            (Some(x), Some(y), Some(r), Some(alpha), Some(color)) => {
                                blobs.push(BlobKnob {
                                    x,
                                    y,
                                    r,
                                    alpha,
                                    color,
                                })
                            }
                            _ => {
                                p.warn(&bp, "needs x, y, r, alpha and a #rrggbb color, ignored");
                                break;
                            }
                        }
                    }
                    if blobs.len() == 3 {
                        o.blobs = Some([blobs[0], blobs[1], blobs[2]]);
                    }
                }
                _ => p.warn(&path, "is not a list of exactly 3 blobs, ignored"),
            },
            _ => {}
        }
    }
    o
}

// ---- the set of themes and the extends chain ----

/// A refused file.
#[derive(Debug, Clone, PartialEq)]
pub struct BrokenTheme {
    pub file: String,
    /// The id, when the file got far enough to have one.
    pub id: Option<String>,
    pub notice: Notice,
}

/// Every user theme found in `themes/`, parsed. Empty when there is no folder or no valid file: then nothing below this module
/// runs and every output is the built-in look.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeSet {
    /// Themes that parsed and whose `extends` chain resolves, in file order.
    pub themes: Vec<UserTheme>,
    /// Refused files: they are not selectable.
    pub broken: Vec<BrokenTheme>,
    /// Set-level notices: duplicate ids.
    pub notices: Vec<Notice>,
}

fn builtin_by_id(id: &str) -> Option<Theme> {
    Theme::all().into_iter().find(|t| t.id() == id)
}

fn glass_of(s: Scheme) -> Theme {
    match s {
        Scheme::Dark => Theme::LiquidGlassDark,
        Scheme::Light => Theme::LiquidGlassLight,
    }
}

fn plain_of(s: Scheme) -> Theme {
    match s {
        Scheme::Dark => Theme::Dark,
        Scheme::Light => Theme::Light,
    }
}

impl ThemeSet {
    pub fn new() -> ThemeSet {
        ThemeSet::default()
    }

    pub fn is_empty(&self) -> bool {
        self.themes.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&UserTheme> {
        self.themes.iter().find(|t| t.id == id)
    }

    /// Parse files given as `(name, bytes)`, names as the notices should show them (`themes/ocean.json`). The file that sorts
    /// first wins a duplicate id.
    pub fn from_files(files: &[(String, Vec<u8>)]) -> ThemeSet {
        let mut sorted: Vec<&(String, Vec<u8>)> = files.iter().collect();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        let mut set = ThemeSet::default();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for (name, bytes) in sorted {
            match parse_theme(name, bytes) {
                Parsed::Broken(notice) => set.broken.push(BrokenTheme {
                    file: name.clone(),
                    id: None,
                    notice,
                }),
                Parsed::Theme(t) => {
                    if !seen.insert(t.id.clone()) {
                        set.notices.push(Notice {
                            severity: Severity::Warning,
                            file: name.clone(),
                            line: None,
                            key: "id".into(),
                            message: format!(
                                "\"{}\" is already taken by an earlier file, ignored",
                                t.id
                            ),
                        });
                    } else {
                        set.themes.push(*t);
                    }
                }
            }
        }
        // Refuse a theme whose chain does not resolve. Each is judged against the whole set, so a child of a refused theme
        // fails too.
        let all = set.clone();
        let mut keep = Vec::new();
        for t in set.themes.drain(..) {
            match all.chain(&t.id) {
                Ok(_) => keep.push(t),
                Err(notice) => set.broken.push(BrokenTheme {
                    file: t.file.clone(),
                    id: Some(t.id.clone()),
                    notice,
                }),
            }
        }
        set.themes = keep;
        set
    }

    fn fail(&self, from: &UserTheme, msg: String) -> Notice {
        Notice {
            severity: Severity::Error,
            file: from.file.clone(),
            line: from.lines.get("extends").copied(),
            key: "extends".into(),
            message: msg,
        }
    }

    /// The user themes of `id`'s chain, leaf first, and the built-in root if the chain ends in one.
    fn chain(&self, id: &str) -> Result<(Vec<&UserTheme>, Option<Theme>), Notice> {
        let leaf = self.get(id).ok_or_else(|| Notice {
            severity: Severity::Error,
            file: String::new(),
            line: None,
            key: String::new(),
            message: format!("no user theme \"{id}\""),
        })?;
        let mut out: Vec<&UserTheme> = vec![leaf];
        let mut cur = leaf;
        loop {
            let Some(next) = cur.extends.as_deref() else {
                return Ok((out, None));
            };
            if let Some(b) = builtin_by_id(next) {
                return Ok((out, Some(b)));
            }
            if out.iter().any(|t| t.id == next) {
                let names: Vec<&str> = out.iter().rev().map(|t| t.id.as_str()).collect();
                return Err(self.fail(
                    leaf,
                    format!("extends form a cycle: {} then {next}", names.join(" then ")),
                ));
            }
            let Some(parent) = self.get(next) else {
                let msg = if self.broken.iter().any(|b| b.id.as_deref() == Some(next)) {
                    format!("extends \"{next}\", which is broken")
                } else {
                    format!("extends \"{next}\", which is not a built-in or user theme")
                };
                return Err(self.fail(cur, msg));
            };
            out.push(parent);
            if out.len() > MAX_CHAIN {
                return Err(self.fail(
                    leaf,
                    format!("extends chain is deeper than {MAX_CHAIN} user themes"),
                ));
            }
            cur = parent;
        }
    }

    /// Flatten the chain of `id` into one `ResolvedUser`.
    pub fn resolve(&self, id: &str) -> Result<ResolvedUser, Notice> {
        let (leaf_first, root) = self.chain(id)?;
        let layers: Vec<UserTheme> = leaf_first.iter().rev().map(|t| (*t).clone()).collect();
        let leaf = layers.last().expect("a chain has a leaf");
        let rev = |f: &dyn Fn(&UserTheme) -> bool| layers.iter().rev().find(|t| f(t));
        let scheme = rev(&|t| t.scheme.is_some())
            .and_then(|t| t.scheme)
            .or(root.map(|r| r.scheme()))
            .unwrap_or(Scheme::Dark);
        let glass = rev(&|t| t.glass.is_some())
            .and_then(|t| t.glass)
            .unwrap_or_else(|| root.is_some_and(|r| r.is_glass()));
        let root_theme = root.unwrap_or(plain_of(scheme));
        let base_theme = match (glass, root_theme.is_glass()) {
            (true, false) => glass_of(scheme),
            (false, true) => plain_of(scheme),
            _ => root_theme,
        };
        let skin = rev(&|t| t.skin.is_some()).and_then(|t| t.skin);
        let mut fonts = FontLists::default();
        let mut motion = MotionKnobs::default();
        let mut window = WindowKnobs::default();
        let mut material = MaterialKnobs::default();
        let mut terminal_font_size = None;
        let mut terminal_scheme = None;
        let mut notices = Vec::new();
        for l in &layers {
            fonts = fonts.merged(&l.fonts);
            motion = motion.merged(&l.motion);
            window = window.merged(&l.window);
            material = material.merged(&l.material);
            terminal_font_size = l.terminal.font_size.or(terminal_font_size);
            terminal_scheme = l.terminal.scheme.or(terminal_scheme);
            notices.extend(l.notices.iter().cloned());
        }
        if root.is_some_and(|r| r.scheme() != scheme) && root.is_none_or(|r| r.is_glass() == glass)
        {
            notices.push(Notice {
                severity: Severity::Warning,
                file: leaf.file.clone(),
                line: leaf.lines.get("scheme").copied(),
                key: "scheme".into(),
                message: format!(
                    "{} differs from the base theme's scheme; the colours are the base's",
                    if scheme == Scheme::Dark {
                        "dark"
                    } else {
                        "light"
                    }
                ),
            });
        }
        let ignored = |key: &str, what: &str| Notice {
            severity: Severity::Info,
            file: leaf.file.clone(),
            line: None,
            key: key.into(),
            message: format!("{what} take effect only on a Liquid Glass base, ignored"),
        };
        if !glass {
            if material != MaterialKnobs::default() {
                notices.push(ignored("material", "material and shadow keys"));
            }
            if window != WindowKnobs::default() {
                notices.push(ignored("window", "window shape keys"));
            }
        }
        Ok(ResolvedUser {
            id: leaf.id.clone(),
            name: leaf.name.clone(),
            chain: layers.iter().map(|t| t.id.clone()).collect(),
            base_theme,
            scheme,
            skin,
            glass,
            layers,
            fonts,
            motion,
            window,
            material,
            terminal_font_size,
            terminal_scheme,
            os_accent: None,
            notices,
        })
    }
}

/// One theme flattened over its `extends` chain, ready to lay over the built-in look.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedUser {
    pub id: String,
    pub name: String,
    /// Ids, base first, the theme itself last.
    pub chain: Vec<String>,
    /// The built-in theme at the root of the chain (or its glass or plain twin when `glass` says so). Stored in
    /// `Tokens::theme`, so every `match t.theme` in the kit keeps working.
    pub base_theme: Theme,
    pub scheme: Scheme,
    /// The base skin the theme pins: it wins over Settings and loses to `--skin` (`pick_skin`).
    pub skin: Option<Skin>,
    /// Whether the macOS glass overlay is the base (it has an effect only when the skin is macOS).
    pub glass: bool,
    layers: Vec<UserTheme>,
    pub fonts: FontLists,
    pub motion: MotionKnobs,
    pub window: WindowKnobs,
    pub material: MaterialKnobs,
    /// The terminal font size that replaces the built-in base.
    pub terminal_font_size: Option<f32>,
    /// `terminal.scheme` of the file (the leaf's, else the nearest `extends` that sets it): the theme's default terminal colours.
    /// The person's own choice (Settings, `--terminal-scheme`) beats it unless it is the default `dark`, which leaves it to the theme.
    pub terminal_scheme: Option<TermScheme>,
    /// The OS accent for `system-accent`; `None` uses each reference's fallback. Set by the window.
    pub os_accent: Option<Rgb>,
    /// Clamps, ignored keys and substitutions found while parsing and resolving.
    pub notices: Vec<Notice>,
}

impl ResolvedUser {
    /// Set the OS accent value (`None`: no OS value).
    pub fn with_os_accent(mut self, accent: Option<Rgb>) -> ResolvedUser {
        self.os_accent = accent;
        self
    }

    /// The skin to draw: `--skin` first, then the theme's pinned skin, then what Settings resolved.
    pub fn pick_skin(&self, settings_skin: Skin, flag_skin: Option<Skin>) -> Skin {
        flag_skin.or(self.skin).unwrap_or(settings_skin)
    }

    /// True when the theme names the OS accent anywhere, so a change of it must rebuild the tokens.
    pub fn uses_system_accent(&self) -> bool {
        self.layers.iter().any(|l| {
            l.colors.values().any(|v| match v {
                Val::C(c) => c.uses_system(),
                Val::A(a) => a.iter().any(Color::uses_system),
                Val::N(_) => false,
            }) || [
                &l.terminal.fg,
                &l.terminal.bg,
                &l.terminal.cursor,
                &l.terminal.cursor_accent,
                &l.terminal.selection,
            ]
            .iter()
            .any(|c| c.as_ref().is_some_and(Color::uses_system))
        })
    }

    /// The tokens this theme draws with.
    pub fn tokens(&self, translucent: bool, skin: Skin) -> Tokens {
        self.tokens_report(translucent, skin).0
    }

    /// The terminal colours this theme draws under the person's choice `chosen` (Settings or `--terminal-scheme`): the choice when
    /// it is not the default `dark`, else the file's `terminal.scheme`, else `dark`.
    pub fn effective_terminal_scheme(&self, chosen: TermScheme) -> TermScheme {
        match chosen {
            TermScheme::Dark => self.terminal_scheme.unwrap_or(TermScheme::Dark),
            other => other,
        }
    }

    /// `tokens`, under the person's terminal choice (`effective_terminal_scheme`).
    pub fn tokens_for(&self, translucent: bool, skin: Skin, chosen: TermScheme) -> Tokens {
        self.tokens_report_for(translucent, skin, chosen).0
    }

    /// The tokens, and the notices found while laying the layers over the base: ignored keys, forward references, floors.
    pub fn tokens_report(&self, translucent: bool, skin: Skin) -> (Tokens, Vec<Notice>) {
        self.tokens_report_for(translucent, skin, TermScheme::Dark)
    }

    /// `tokens_report` under the person's terminal choice. The light palette is laid over the base look first, so a theme's own
    /// `terminal` keys (and `colors.terminal`) still win over it, key by key.
    pub fn tokens_report_for(
        &self,
        translucent: bool,
        skin: Skin,
        chosen: TermScheme,
    ) -> (Tokens, Vec<Notice>) {
        let mut notes = Vec::new();
        let mut t = Tokens::for_look(self.base_theme, translucent, skin);
        t.scheme = self.scheme;
        t = t.with_terminal_scheme(self.effective_terminal_scheme(chosen));
        let see_through = translucent && self.base_theme.is_glass();
        let ctx = Ctx {
            os_accent: self.os_accent,
            base_accent: t.accent,
            base_on_accent: t.on_accent,
        };
        for layer in &self.layers {
            apply_colors(layer, &mut t, &ctx, see_through, &mut notes);
            apply_terminal(layer, &mut t, &ctx, &mut notes);
        }
        let leaf = self.layers.last().expect("a chain has a leaf");
        let floor = |what: &str, notes: &mut Vec<Notice>| {
            notes.push(Notice {
                severity: Severity::Warning,
                file: leaf.file.clone(),
                line: None,
                key: format!("colors.{what}"),
                message: format!("{what} was under 4.5:1, using white or black"),
            });
        };
        if contrast(t.on_accent, t.accent) < 4.5 || contrast(t.on_accent, t.accent_to) < 4.5 {
            t.on_accent = ink_on(t.accent);
            floor("on_accent", &mut notes);
        }
        if contrast(t.on_danger, t.blocked) < 4.5 {
            t.on_danger = ink_on(t.blocked);
            floor("on_danger", &mut notes);
        }
        (t, notes)
    }

    /// The metrics this theme draws with, laid over `base` (the skin's, after the glass overlay).
    pub fn metrics(&self, base: &SkinMetrics) -> SkinMetrics {
        base.with_user(self)
    }

    /// Readability warnings the theme adds to its base: `Tokens::audit`, plus selection against text, the borders against the
    /// sidebar ground, and the terminal and code pairs, minus what the built-in base look already says (the macOS glass accent
    /// is a fill, not text). Warnings only, never blocking.
    pub fn contrast_report(&self, translucent: bool, skin: Skin) -> Vec<Notice> {
        let leaf = self.layers.last().expect("a chain has a leaf");
        let mine = readability(&self.tokens(translucent, skin));
        let base = readability(&Tokens::for_look(self.base_theme, translucent, skin));
        mine.into_iter()
            .filter(|m| !base.contains(m))
            .map(|message| Notice {
                severity: Severity::Warning,
                file: leaf.file.clone(),
                line: None,
                key: String::new(),
                message,
            })
            .collect()
    }
}

fn readability(t: &Tokens) -> Vec<String> {
    let mut out = t.audit();
    let mut check = |name: &str, a: Rgb, b: Rgb, min: f64| {
        let c = contrast(a, b);
        if c < min {
            out.push(format!("{name} is under {min}:1"));
        }
    };
    check("text on selection", t.text, t.selection, 4.5);
    check("border on dune", t.border, t.dune, 3.0);
    check("selection_border on dune", t.selection_border, t.dune, 3.0);
    check("terminal fg on bg", t.term_fg, t.term_bg, 4.5);
    check(
        "terminal_text on terminal",
        t.terminal_text,
        t.terminal,
        4.5,
    );
    check("code_text on code_bg", t.code_text, t.code_bg, 4.5);
    out
}

struct Ctx {
    os_accent: Option<Rgb>,
    base_accent: Rgb,
    base_on_accent: Rgb,
}

fn eval(c: &Color, t: &Tokens, ctx: &Ctx) -> Result<Rgb, String> {
    match c {
        Color::Hex(v, _) => Ok([v[0], v[1], v[2]]),
        Color::Ref(n) => ref_get(t, n).ok_or_else(|| format!("unknown colour name \"{n}\"")),
        Color::SystemAccent(fb) => Ok(ctx.os_accent.or(*fb).unwrap_or(ctx.base_accent)),
        Color::SystemAccentFg => Ok(match ctx.os_accent {
            Some(a) => ink_on(a),
            None => ctx.base_on_accent,
        }),
        Color::Mix(a, b, k) => Ok(blend(eval(a, t, ctx)?, eval(b, t, ctx)?, *k)),
        Color::Lighten(a, k) => Ok(blend([255; 3], eval(a, t, ctx)?, *k)),
        Color::Darken(a, k) => Ok(blend([0; 3], eval(a, t, ctx)?, *k)),
    }
}

fn eval_rgba(c: &Color, base_alpha: u8, t: &Tokens, ctx: &Ctx) -> Result<Rgba, String> {
    match c {
        Color::Hex(v, true) => Ok(*v),
        other => {
            let rgb = eval(other, t, ctx)?;
            Ok([rgb[0], rgb[1], rgb[2], base_alpha])
        }
    }
}

fn eval_rgb(c: &Color, t: &Tokens, ctx: &Ctx) -> Result<Rgb, String> {
    if let Color::Hex(_, true) = c {
        return Err("alpha is allowed only on edge, shadow and the terminal selection".into());
    }
    eval(c, t, ctx)
}

/// A colour key whose read happens before the key it reads from is applied.
fn forward_ref(order: &[&str], set: &dyn Fn(&str) -> bool, me: &str, c: &Color) -> Option<String> {
    let pos = |n: &str| order.iter().position(|o| *o == n);
    let mine = pos(me)?;
    let mut refs = Vec::new();
    c.refs(&mut refs);
    refs.into_iter()
        .find(|r| set(r) && pos(r).is_some_and(|p| p >= mine))
        .map(str::to_string)
}

fn ignore(layer: &UserTheme, key: &str, msg: String, notes: &mut Vec<Notice>) {
    notes.push(Notice {
        severity: Severity::Warning,
        file: layer.file.clone(),
        line: layer.lines.get(key).copied(),
        key: key.to_string(),
        message: format!("{msg}, ignored"),
    });
}

fn apply_colors(
    layer: &UserTheme,
    t: &mut Tokens,
    ctx: &Ctx,
    see_through: bool,
    notes: &mut Vec<Notice>,
) {
    let order = apply_order();
    let dark = t.scheme == Scheme::Dark;
    let set_in_layer = |n: &str| {
        layer.colors.contains_key(n)
            || match n {
                "term_fg" => layer.terminal.fg.is_some(),
                "term_bg" => layer.terminal.bg.is_some(),
                "term_cursor" => layer.terminal.cursor.is_some(),
                "term_cursor_accent" => layer.terminal.cursor_accent.is_some(),
                _ => false,
            }
    };
    for name in &order {
        let Some(val) = layer.colors.get(*name) else {
            continue;
        };
        let key = format!("colors.{name}");
        if let Val::C(c) = val
            && let Some(r) = forward_ref(&order, &set_in_layer, name, c)
        {
            ignore(
                layer,
                &key,
                format!("reads {r}, which is applied later (no forward references)"),
                notes,
            );
            continue;
        }
        match (val, color_kind(name)) {
            (Val::C(c), _) if is_alias(name) => {
                let v = match eval_rgb(c, t, ctx) {
                    Ok(v) => v,
                    Err(e) => {
                        ignore(layer, &key, e, notes);
                        continue;
                    }
                };
                match *name {
                    "accent" => {
                        t.accent = v;
                        t.accent_to = v;
                        t.on_accent = ink_on(v);
                        let k = if dark { 0.22 } else { 0.16 };
                        t.selection = blend(v, t.dune, k);
                        // The macOS glass, GNOME flat, Windows Fluent and KDE flat looks keep their own inactive selection (a flat overlay's is
                        // pre-blended and its spec fixes it); the others tint it.
                        if !t.is_macos_family() && !t.gnome_flat && !t.kde_flat && !t.windows_fluent
                        {
                            t.selection_inactive = blend(v, t.dune, if dark { 0.09 } else { 0.06 });
                        }
                        t.user_accent = true;
                    }
                    "surface" => {
                        t.panel_top = v;
                        t.panel_bottom = v;
                    }
                    "background" => t.app_bg = v,
                    "foreground" => t.text = v,
                    "muted" => {
                        t.text_dim = v;
                        t.text_tertiary = v;
                    }
                    _ => {
                        t.blocked = v;
                        t.on_danger = ink_on(v);
                    }
                }
            }
            (Val::C(c), Some(ColorKind::Rgb)) => match eval_rgb(c, t, ctx) {
                Ok(v) => {
                    rgb_set(t, name, v);
                }
                Err(e) => ignore(layer, &key, e, notes),
            },
            (Val::C(c), Some(ColorKind::Rgba)) => {
                let slot = if *name == "edge" { t.edge } else { t.shadow };
                match eval_rgba(c, slot[3], t, ctx) {
                    Ok(v) => {
                        if *name == "edge" {
                            t.edge = v;
                        } else {
                            t.shadow = v;
                        }
                    }
                    Err(e) => ignore(layer, &key, e, notes),
                }
            }
            (Val::N(x), Some(ColorKind::Num(..))) => match *name {
                "surface_alpha" if see_through => t.surface_alpha = *x as u8,
                "glass_blur" if see_through => t.glass_blur = *x as u16,
                "surface_alpha" | "glass_blur" => notes.push(Notice {
                    severity: Severity::Info,
                    file: layer.file.clone(),
                    line: layer.lines.get(&key).copied(),
                    key,
                    message: "is honoured only while the see-through window is on, ignored".into(),
                }),
                "r_panel" => t.r_panel = *x,
                "r_card" => t.r_card = *x,
                _ => t.r_control = *x,
            },
            (Val::A(list), Some(ColorKind::Array(n))) => {
                let mut vals = Vec::with_capacity(n);
                for c in list {
                    match eval_rgb(c, t, ctx) {
                        Ok(v) => vals.push(v),
                        Err(e) => {
                            ignore(layer, &key, e, notes);
                            break;
                        }
                    }
                }
                if vals.len() == n {
                    if *name == "code_ansi" {
                        t.code_ansi.copy_from_slice(&vals);
                    } else {
                        t.spine.copy_from_slice(&vals);
                    }
                }
            }
            _ => {}
        }
    }
}

fn apply_terminal(layer: &UserTheme, t: &mut Tokens, ctx: &Ctx, notes: &mut Vec<Notice>) {
    let tl = &layer.terminal;
    if let Some(list) = &tl.ansi {
        let mut vals = Vec::new();
        for c in list {
            match eval_rgb(c, t, ctx) {
                Ok(v) => vals.push(v),
                Err(e) => {
                    ignore(layer, "terminal.ansi", e, notes);
                    break;
                }
            }
        }
        if vals.len() == 16 {
            t.ansi.copy_from_slice(&vals);
        }
    }
    let mut rgb = |c: &Option<Color>, key: &str, t: &mut Tokens, set: &dyn Fn(&mut Tokens, Rgb)| {
        if let Some(c) = c {
            match eval_rgb(c, t, ctx) {
                Ok(v) => set(t, v),
                Err(e) => ignore(layer, key, e, notes),
            }
        }
    };
    // An explicit `colors.terminal_text` or `colors.terminal` of the same file is the more specific key and stays.
    let (keep_text, keep_bg) = (
        layer.colors.contains_key("terminal_text"),
        layer.colors.contains_key("terminal"),
    );
    rgb(&tl.fg, "terminal.fg", t, &|t, v| {
        t.term_fg = v;
        if !keep_text {
            t.terminal_text = v;
        }
    });
    rgb(&tl.bg, "terminal.bg", t, &|t, v| {
        t.term_bg = v;
        if !keep_bg {
            t.terminal = v;
        }
    });
    rgb(&tl.cursor, "terminal.cursor", t, &|t, v| t.term_cursor = v);
    rgb(&tl.cursor_accent, "terminal.cursor_accent", t, &|t, v| {
        t.term_cursor_accent = v
    });
    if let Some(c) = &tl.selection {
        match eval_rgba(c, t.term_selection[3], t, ctx) {
            Ok(v) => t.term_selection = v,
            Err(e) => ignore(layer, "terminal.selection", e, notes),
        }
    }
}

impl Tokens {
    /// `Tokens::for_look`, with a user theme laid over it. With `user` `None` this is `for_look` untouched. With a user theme the
    /// base is `ResolvedUser::base_theme` and `theme` is not read: the macOS glass overlay still applies when the skin is macOS
    /// and the base is a glass theme.
    pub fn for_look_user(
        theme: Theme,
        translucent: bool,
        skin: Skin,
        user: Option<&ResolvedUser>,
    ) -> Tokens {
        Tokens::for_look_user_scheme(theme, translucent, skin, user, TermScheme::Dark)
    }

    /// `for_look_user`, with the person's terminal choice (`terminal_scheme`) laid on: `Dark` is `for_look_user` untouched.
    pub fn for_look_user_scheme(
        theme: Theme,
        translucent: bool,
        skin: Skin,
        user: Option<&ResolvedUser>,
        chosen: TermScheme,
    ) -> Tokens {
        match user {
            None => Tokens::for_look(theme, translucent, skin).with_terminal_scheme(chosen),
            Some(u) => u.tokens_for(translucent, skin, chosen),
        }
    }
}

impl SkinMetrics {
    /// The metrics with a user theme's `metrics` laid over them. Call it on the skin's metrics after the macOS glass overlay, so
    /// the person's number wins over the overlay's. Cross rules hold after: `control_height_large` is not under `control_height`,
    /// the type sizes keep small <= base <= title, the resting scroll bar is not wider than the hover one.
    pub fn with_user(&self, user: &ResolvedUser) -> SkinMetrics {
        let mut m = *self;
        let mut touched: BTreeSet<&str> = BTreeSet::new();
        for layer in &user.layers {
            for (k, v) in &layer.metrics {
                touched.insert(k.as_str());
                match v {
                    MetricVal::Num(x) => {
                        metric_set(&mut m, k, *x);
                    }
                    MetricVal::Bool(b) => m.title_semibold = *b,
                    MetricVal::Side(s) => m.titlebar_button_side = *s,
                    MetricVal::Buttons(s) => m.titlebar_button_style = *s,
                    MetricVal::Sidebar(s) => m.sidebar_style = *s,
                    MetricVal::Selection(s) => m.selection_style = *s,
                }
            }
        }
        let any = |names: &[&str]| names.iter().any(|n| touched.contains(n));
        if any(&["control_height", "control_height_large"]) {
            m.control_height_large = m.control_height_large.max(m.control_height);
        }
        if any(&["font_size_small", "font_size_base", "font_size_title"]) {
            m.font_size_base = m.font_size_base.max(m.font_size_small);
            m.font_size_title = m.font_size_title.max(m.font_size_base);
        }
        if any(&["scrollbar_width", "scrollbar_rest_width"]) {
            m.scrollbar_rest_width = m.scrollbar_rest_width.min(m.scrollbar_width);
        }
        m
    }
}

// ---- dump ----

/// The complete theme file of a resolved look: every overridable field, with no `extends`, so it stands alone (what Duplicate
/// writes). System references are flattened to their values. Knobs the theme did not set are left out: their defaults live in
/// the kit (the window fills them in for `--dump-theme --resolved`).
pub fn dump(
    user: Option<&ResolvedUser>,
    t: &Tokens,
    m: &SkinMetrics,
    id: &str,
    name: &str,
) -> Value {
    dump_impl(user, t, m, id, name, false)
}

/// `dump` for the plain `--dump-theme`: a colour the theme gives as a system reference (`system-accent`, or a mix that reads it)
/// is written as that reference and not as today's value, so the file keeps following the OS. An alias that holds a reference
/// (`accent`) stands for the fields it fans out to, so those are left out unless some layer set them itself. Font lists keep
/// their `system-ui` names and only the knobs the theme set are written, as in `dump`.
pub fn dump_plain(
    user: Option<&ResolvedUser>,
    t: &Tokens,
    m: &SkinMetrics,
    id: &str,
    name: &str,
) -> Value {
    dump_impl(user, t, m, id, name, true)
}

/// A colour as a file writes it.
fn color_json(c: &Color) -> Value {
    match c {
        Color::Hex(v, true) => json!(hex_string_a(*v)),
        Color::Hex(v, false) => json!(hex_string([v[0], v[1], v[2]])),
        Color::Ref(n) => json!(n),
        Color::SystemAccent(None) => json!("system-accent"),
        Color::SystemAccent(Some(fb)) => {
            json!({"system": "accent", "fallback": hex_string(*fb)})
        }
        Color::SystemAccentFg => json!("system-accent-fg"),
        Color::Mix(a, b, k) => json!({"mix": [color_json(a), color_json(b), k]}),
        Color::Lighten(a, k) => json!({"lighten": [color_json(a), k]}),
        Color::Darken(a, k) => json!({"darken": [color_json(a), k]}),
    }
}

/// The colour keys (and the terminal keys, as `terminal.fg`) whose winning value reads the OS, with the value as a file writes it.
fn system_colors(u: &ResolvedUser) -> BTreeMap<String, Value> {
    let mut win: BTreeMap<&str, &Val> = BTreeMap::new();
    let mut term: BTreeMap<&str, &Color> = BTreeMap::new();
    for l in &u.layers {
        for (k, v) in &l.colors {
            win.insert(k.as_str(), v);
        }
        for (k, c) in [
            ("fg", &l.terminal.fg),
            ("bg", &l.terminal.bg),
            ("cursor", &l.terminal.cursor),
            ("cursor_accent", &l.terminal.cursor_accent),
            ("selection", &l.terminal.selection),
        ] {
            if let Some(c) = c {
                term.insert(k, c);
            }
        }
    }
    let mut out = BTreeMap::new();
    for (k, v) in win {
        if let Val::C(c) = v
            && c.uses_system()
        {
            out.insert(k.to_string(), color_json(c));
        }
    }
    for (k, c) in term {
        if c.uses_system() {
            out.insert(format!("terminal.{k}"), color_json(c));
        }
    }
    out
}

fn dump_impl(
    user: Option<&ResolvedUser>,
    t: &Tokens,
    m: &SkinMetrics,
    id: &str,
    name: &str,
    keep_refs: bool,
) -> Value {
    let mut colors = Map::new();
    for (n, _) in OVERRIDABLE_COLORS {
        let v = match color_kind(n) {
            Some(ColorKind::Rgb) => rgb_get(t, n).map(|c| json!(hex_string(c))),
            Some(ColorKind::Rgba) => {
                let c = if *n == "edge" { t.edge } else { t.shadow };
                Some(json!(hex_string_a(c)))
            }
            Some(ColorKind::Array(_)) => {
                let list: &[Rgb] = if *n == "code_ansi" {
                    &t.code_ansi
                } else {
                    &t.spine
                };
                Some(json!(
                    list.iter().map(|c| hex_string(*c)).collect::<Vec<_>>()
                ))
            }
            Some(ColorKind::Num(..)) => Some(match *n {
                "surface_alpha" => json!(t.surface_alpha),
                "glass_blur" => json!(t.glass_blur),
                "r_panel" => json!(t.r_panel),
                "r_card" => json!(t.r_card),
                _ => json!(t.r_control),
            }),
            None => None,
        };
        if let Some(v) = v {
            colors.insert((*n).to_string(), v);
        }
    }
    let mut metrics = Map::new();
    for (n, _) in OVERRIDABLE_METRICS {
        let v = match *n {
            "title_semibold" => json!(m.title_semibold),
            "titlebar_button_side" => json!(match m.titlebar_button_side {
                TitlebarSide::Left => "left",
                TitlebarSide::Right => "right",
            }),
            "titlebar_button_style" => json!(match m.titlebar_button_style {
                TitlebarButtons::TrafficLights => "traffic-lights",
                TitlebarButtons::Caption => "caption",
                TitlebarButtons::Round => "round",
                TitlebarButtons::Breeze => "breeze",
            }),
            "sidebar_style" => json!(match m.sidebar_style {
                SidebarStyle::Source => "source",
                SidebarStyle::Pane => "pane",
                SidebarStyle::Flat => "flat",
            }),
            "selection_style" => json!(match m.selection_style {
                SelectionStyle::RoundedFill => "rounded-fill",
                SelectionStyle::AccentBar => "accent-bar",
            }),
            other => json!(metric_get(m, other).unwrap_or(0.0)),
        };
        metrics.insert((*n).to_string(), v);
    }
    let mut terminal = Map::new();
    terminal.insert(
        "ansi".into(),
        json!(t.ansi.iter().map(|c| hex_string(*c)).collect::<Vec<_>>()),
    );
    terminal.insert("fg".into(), json!(hex_string(t.term_fg)));
    terminal.insert("bg".into(), json!(hex_string(t.term_bg)));
    terminal.insert("cursor".into(), json!(hex_string(t.term_cursor)));
    terminal.insert(
        "cursor_accent".into(),
        json!(hex_string(t.term_cursor_accent)),
    );
    terminal.insert("selection".into(), json!(hex_string_a(t.term_selection)));
    let mut fonts = Map::new();
    let mut motion = Map::new();
    let mut window = Map::new();
    let mut material = Map::new();
    let mut doc = Map::new();
    doc.insert("format".into(), json!(1));
    doc.insert("id".into(), json!(id));
    doc.insert("name".into(), json!(name));
    doc.insert("extends".into(), Value::Null);
    doc.insert(
        "scheme".into(),
        json!(if t.scheme == Scheme::Dark {
            "dark"
        } else {
            "light"
        }),
    );
    if let Some(u) = user {
        if let Some(s) = u.skin {
            doc.insert("skin".into(), json!(s.id()));
        }
        doc.insert("glass".into(), json!(u.glass));
        if let Some(s) = u.terminal_font_size {
            terminal.insert("font_size".into(), json!(s));
        }
        if let Some(s) = u.terminal_scheme {
            terminal.insert("scheme".into(), json!(s.id()));
        }
        for s in FontSlot::ALL {
            if let Some(l) = u.fonts.get(s) {
                fonts.insert(
                    s.key().into(),
                    json!(l.iter().map(|f| f.name()).collect::<Vec<_>>()),
                );
            }
        }
        let mo = &u.motion;
        for (k, v) in [
            ("hover_ms", mo.hover_ms),
            ("press_ms", mo.press_ms),
            ("popover_ms", mo.popover_ms),
            ("select_ms", mo.select_ms),
        ] {
            if let Some(v) = v {
                motion.insert(k.into(), json!(v));
            }
        }
        if let Some(e) = mo.ease {
            motion.insert(
                "ease".into(),
                json!(match e {
                    EaseKind::Linear => "linear",
                    EaseKind::OutCubic => "out-cubic",
                }),
            );
        }
        if let Some(v) = mo.spring_omega {
            motion.insert("spring_omega".into(), json!(v));
        }
        let w = &u.window;
        if let Some(v) = w.radius {
            window.insert("radius".into(), json!(v));
        }
        if let Some(v) = w.hairline_alpha {
            window.insert("hairline_alpha".into(), json!(v));
        }
        if let Some(v) = w.shadow {
            window.insert("shadow".into(), json!(v));
        }
        let ma = &u.material;
        if let Some(v) = ma.ground_strength {
            material.insert("ground_strength".into(), json!(v));
        }
        if let Some(v) = ma.sidebar_alpha {
            material.insert("sidebar_alpha".into(), json!(v));
        }
        if let Some(v) = ma.capsule_alpha {
            material.insert("capsule_alpha".into(), json!(v));
        }
        if let Some(b) = ma.blobs {
            material.insert(
                "blobs".into(),
                json!(
                    b.iter()
                        .map(|b| json!({"x": b.x, "y": b.y, "r": b.r, "alpha": b.alpha, "color": hex_string(b.color)}))
                        .collect::<Vec<_>>()
                ),
            );
        }
        for (k, v) in [
            ("card_shadow", ma.card_shadow),
            ("popover_shadow", ma.popover_shadow),
            ("alert_shadow", ma.alert_shadow),
        ] {
            if let Some(s) = v {
                material.insert(
                    k.into(),
                    json!({"blur": s.blur, "y": s.y, "alpha": s.alpha}),
                );
            }
        }
    }
    if keep_refs && let Some(u) = user {
        let refs = system_colors(u);
        let explicit: BTreeSet<&str> = u
            .layers
            .iter()
            .flat_map(|l| l.colors.keys().map(String::as_str))
            .collect();
        for (key, v) in &refs {
            if let Some(tk) = key.strip_prefix("terminal.") {
                terminal.insert(tk.to_string(), v.clone());
                continue;
            }
            if let Some((_, fans)) = COLOR_ALIASES.iter().find(|(a, _)| a == key) {
                for f in fans.split(", ") {
                    if f != key && !explicit.contains(f) {
                        colors.remove(f);
                    }
                }
            }
            colors.insert(key.clone(), v.clone());
        }
    }
    doc.insert("colors".into(), Value::Object(colors));
    doc.insert("metrics".into(), Value::Object(metrics));
    doc.insert("terminal".into(), Value::Object(terminal));
    for (k, v) in [
        ("fonts", fonts),
        ("motion", motion),
        ("window", window),
        ("material", material),
    ] {
        if !v.is_empty() {
            doc.insert(k.into(), Value::Object(v));
        }
    }
    Value::Object(doc)
}

// ---- migration of the web build's `user_themes` ----

/// The web build's colour names and the colour key each maps to. A name that is already a `colors` key maps to itself
/// (`app_bg`, `panel_top`, ...); these are the others. Names are compared lower case with `-` read as `_`.
pub const WEB_COLOR_MAP: &[(&str, &str)] = &[
    ("accent", "accent"),
    ("accent_to", "accent_to"),
    ("bg", "background"),
    ("background", "background"),
    ("fg", "foreground"),
    ("foreground", "foreground"),
    ("text", "text"),
    ("text_dim", "text_dim"),
    ("muted", "muted"),
    ("panel", "surface"),
    ("surface", "surface"),
    ("card", "card"),
    ("input", "input"),
    ("border", "border"),
    ("line", "line"),
    ("danger", "danger"),
    ("success", "done"),
    ("warning", "working"),
];

/// One theme file the migration wants written.
#[derive(Debug, Clone, PartialEq)]
pub struct Migrated {
    pub id: String,
    /// `<id>.json`
    pub file_name: String,
    pub json: Value,
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut dash = true;
    for c in s.trim().chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash {
            out.push('-');
            dash = true;
        }
    }
    let t = out.trim_matches('-');
    t.chars()
        .take(48)
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

fn web_color_key(name: &str) -> Option<&'static str> {
    let n = name
        .trim()
        .trim_start_matches('-')
        .to_ascii_lowercase()
        .replace('-', "_");
    if let Some((_, to)) = WEB_COLOR_MAP.iter().find(|(w, _)| *w == n) {
        return Some(to);
    }
    OVERRIDABLE_COLORS
        .iter()
        .map(|(f, _)| *f)
        .find(|f| *f == n && matches!(color_kind(f), Some(ColorKind::Rgb)))
}

fn web_hex(v: &Value) -> Option<String> {
    let s = v.as_str()?.trim();
    let h = s.strip_prefix('#')?;
    if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match h.len() {
        6 => Some(format!("#{}", h.to_ascii_lowercase())),
        3 => {
            let d: String = h.chars().flat_map(|c| [c, c]).collect();
            Some(format!("#{}", d.to_ascii_lowercase()))
        }
        _ => None,
    }
}

/// Map the raw `user_themes` values to theme files. Known keys are mapped; everything else goes untouched into `x-web`. Entries
/// whose id already exists (`existing_ids`, or an earlier entry) are skipped. The raw array is not changed here or in settings.
pub fn migrate_user_themes(raw: &[Value], existing_ids: &[String]) -> Vec<Migrated> {
    let mut taken: BTreeSet<String> = existing_ids.iter().cloned().collect();
    let mut out = Vec::new();
    for (i, v) in raw.iter().enumerate() {
        let Some(o) = v.as_object() else { continue };
        let name = ["name", "label"]
            .iter()
            .find_map(|k| o.get(*k).and_then(Value::as_str))
            .map(|s| s.trim().chars().take(MAX_STRING).collect::<String>())
            .filter(|s| !s.is_empty());
        let raw_id = o.get("id").and_then(Value::as_str).unwrap_or("");
        let mut id = slug(raw_id);
        if id.is_empty() {
            id = slug(name.as_deref().unwrap_or(""));
        }
        if id.is_empty() {
            id = format!("theme-{}", i + 1);
        }
        if reserved_id(&id) {
            id = format!("{id}-user");
        }
        if !taken.insert(id.clone()) {
            continue;
        }
        let scheme = ["scheme", "mode"]
            .iter()
            .find_map(|k| o.get(*k).and_then(Value::as_str))
            .map(|s| s.to_ascii_lowercase());
        let scheme = if scheme.as_deref() == Some("light") {
            "light"
        } else {
            "dark"
        };
        let mut x_web = Map::new();
        let mut colors = Map::new();
        for (k, val) in o {
            match k.as_str() {
                "id" | "name" | "label" | "scheme" | "mode" => {
                    // Kept when the mapped form lost something (a non-string value, a slugged id).
                    let lossless = match k.as_str() {
                        "id" => val.as_str() == Some(id.as_str()),
                        "name" | "label" => val.as_str().map(str::trim) == name.as_deref(),
                        _ => matches!(val.as_str(), Some("dark" | "light")),
                    };
                    if !lossless {
                        x_web.insert(k.clone(), val.clone());
                    }
                }
                "colors" | "tokens" | "vars" => match val.as_object() {
                    Some(m) => {
                        let mut rest = Map::new();
                        for (cn, cv) in m {
                            match (web_color_key(cn), web_hex(cv)) {
                                (Some(to), Some(hex)) if !colors.contains_key(to) => {
                                    colors.insert(to.to_string(), json!(hex));
                                }
                                _ => {
                                    rest.insert(cn.clone(), cv.clone());
                                }
                            }
                        }
                        if !rest.is_empty() {
                            let slot = x_web
                                .entry(k.clone())
                                .or_insert_with(|| Value::Object(Map::new()));
                            if let Some(s) = slot.as_object_mut() {
                                s.extend(rest);
                            }
                        }
                    }
                    None => {
                        x_web.insert(k.clone(), val.clone());
                    }
                },
                _ => {
                    x_web.insert(k.clone(), val.clone());
                }
            }
        }
        let mut doc = Map::new();
        doc.insert("format".into(), json!(1));
        doc.insert("id".into(), json!(id));
        doc.insert("name".into(), json!(name.unwrap_or_else(|| id.clone())));
        doc.insert(
            "extends".into(),
            json!(if scheme == "light" { "light" } else { "dark" }),
        );
        doc.insert("scheme".into(), json!(scheme));
        if !colors.is_empty() {
            doc.insert("colors".into(), Value::Object(colors));
        }
        doc.insert("migrated".into(), json!(true));
        if !x_web.is_empty() {
            doc.insert("x-web".into(), Value::Object(x_web));
        }
        out.push(Migrated {
            file_name: format!("{id}.json"),
            id,
            json: Value::Object(doc),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::ThemeChoice;

    fn theme(file: &str, json: &str) -> UserTheme {
        match parse_theme(file, json.as_bytes()) {
            Parsed::Theme(t) => *t,
            Parsed::Broken(n) => panic!("{file} is broken: {n}"),
        }
    }

    fn set(files: &[(&str, &str)]) -> ThemeSet {
        let v: Vec<(String, Vec<u8>)> = files
            .iter()
            .map(|(n, j)| (format!("themes/{n}.json"), j.as_bytes().to_vec()))
            .collect();
        ThemeSet::from_files(&v)
    }

    fn one(json: &str) -> ResolvedUser {
        set(&[("t", json)]).resolve("t").expect("resolves")
    }

    /// Names of `Tokens` fields that differ between two token sets, found by `Debug` of each field.
    fn diff_tokens(a: &Tokens, b: &Tokens) -> Vec<&'static str> {
        let (da, db) = (format!("{a:#?}"), format!("{b:#?}"));
        let field = |dump: &str, name: &str| -> String {
            // `    name: value,` possibly spanning lines until the next 4-space field.
            let head = format!("\n    {name}: ");
            let start = dump.find(&head).map(|i| i + head.len()).unwrap_or(0);
            let rest = &dump[start..];
            let mut end = rest.len();
            let mut at = 0;
            for line in rest.split_inclusive('\n') {
                if at > 0 && line.starts_with("    ") && !line.starts_with("     ") {
                    end = at;
                    break;
                }
                at += line.len();
            }
            rest[..end].to_string()
        };
        Tokens::FIELD_NAMES
            .iter()
            .copied()
            .filter(|n| field(&da, n) != field(&db, n))
            .collect()
    }

    // ---- the drift test ----

    fn partition(names: &[&str], tables: &[&[(&str, &str)]], what: &str) {
        for n in names {
            let hits = tables
                .iter()
                .filter(|t| t.iter().any(|(x, _)| x == n))
                .count();
            assert_eq!(
                hits, 1,
                "{what} field `{n}` must be in exactly one of the overridable or read-only tables (found in {hits})"
            );
        }
        for t in tables {
            for (n, reason) in *t {
                assert!(
                    names.contains(n),
                    "{what} table names `{n}`, which is not a field"
                );
                assert!(!reason.is_empty(), "{n} has no reason");
            }
        }
    }

    #[test]
    fn every_field_is_listed() {
        partition(
            Tokens::FIELD_NAMES,
            &[OVERRIDABLE_COLORS, OVERRIDABLE_TERMINAL, READONLY_COLORS],
            "Tokens",
        );
        partition(
            SkinMetrics::FIELD_NAMES,
            &[OVERRIDABLE_METRICS, READONLY_METRICS],
            "SkinMetrics",
        );
        // The alias targets are real fields.
        for (alias, fans) in COLOR_ALIASES {
            for f in fans.split(", ") {
                assert!(
                    Tokens::FIELD_NAMES.contains(&f),
                    "alias {alias} fans out to unknown {f}"
                );
            }
        }
    }

    #[test]
    fn every_listed_field_has_a_working_accessor() {
        let t0 = Tokens::for_theme(Theme::Dark, false);
        for (n, _) in OVERRIDABLE_COLORS {
            let kind = color_kind(n).unwrap_or_else(|| panic!("{n} has no colour kind"));
            let json = match kind {
                ColorKind::Rgb | ColorKind::Rgba => "\"#123456\"".to_string(),
                ColorKind::Array(k) => format!("[{}]", vec!["\"#123456\""; k].join(",")),
                ColorKind::Num(..) => "7".to_string(),
            };
            // `accent` is a real field and an alias; the glass-only numbers need see-through, tested apart.
            let r = one(&format!(
                r#"{{"format":1,"id":"t","extends":"dark","colors":{{"{n}":{json}}}}}"#
            ));
            let (t, notes) = r.tokens_report(true, Skin::Gnome);
            let t = if matches!(*n, "surface_alpha" | "glass_blur") {
                continue;
            } else {
                t
            };
            assert!(
                !diff_tokens(&t0, &t).is_empty(),
                "colors.{n} changes nothing ({notes:?})"
            );
            assert!(
                notes
                    .iter()
                    .all(|x| x.severity != Severity::Warning || x.key.starts_with("colors.on_")),
                "colors.{n}: {notes:?}"
            );
        }
        for (n, _) in OVERRIDABLE_TERMINAL {
            let json = if *n == "ansi" {
                format!("[{}]", vec!["\"#123456\""; 16].join(","))
            } else if *n == "term_selection" {
                "\"#12345678\"".to_string()
            } else {
                "\"#123456\"".to_string()
            };
            let key = match *n {
                "ansi" => "ansi",
                "term_fg" => "fg",
                "term_bg" => "bg",
                "term_cursor" => "cursor",
                "term_cursor_accent" => "cursor_accent",
                _ => "selection",
            };
            let r = one(&format!(
                r#"{{"format":1,"id":"t","extends":"dark","terminal":{{"{key}":{json}}}}}"#
            ));
            let t = r.tokens(false, Skin::Gnome);
            assert!(
                !diff_tokens(&t0, &t).is_empty(),
                "terminal.{key} changes nothing"
            );
        }
        let m0 = Skin::Gnome.metrics();
        for (n, _) in OVERRIDABLE_METRICS {
            let v = match *n {
                "titlebar_button_side" => "\"right\"".to_string(),
                "titlebar_button_style" => "\"round\"".to_string(),
                "sidebar_style" => "\"flat\"".to_string(),
                "selection_style" => "\"accent-bar\"".to_string(),
                "title_semibold" => (!m0.title_semibold).to_string(),
                other => {
                    let (lo, hi) =
                        metric_bounds(other).unwrap_or_else(|| panic!("{other} has no bounds"));
                    let cur = metric_get(&m0, other).expect("numeric");
                    // A value in range that is not the current one, and keeps the cross rules (small<=base<=title).
                    let pick = if (cur - lo).abs() > 0.5 { lo } else { hi };
                    format!("{pick}")
                }
            };
            let r = one(&format!(
                r#"{{"format":1,"id":"t","extends":"dark","metrics":{{"{n}":{v}}}}}"#
            ));
            let m = m0.with_user(&r);
            let (m0, m) = if m == m0 {
                // The GNOME set may already hold the probe value; the macOS set differs on every enum.
                let mac = Skin::MacOs.metrics();
                (mac, mac.with_user(&r))
            } else {
                (m0, m)
            };
            assert_ne!(m, m0, "metrics.{n} changes nothing");
        }
        // Every numeric metric field has an accessor.
        for n in NUM_METRICS {
            assert!(
                OVERRIDABLE_METRICS.iter().any(|(x, _)| x == n),
                "{n} has an accessor but is not overridable"
            );
        }
    }

    #[test]
    fn every_knob_key_is_in_the_schema_and_in_the_dump() {
        for (key, _) in KNOB_KEYS {
            let (block, k) = key.split_once('.').expect("block.key");
            assert!(
                schema_has(block, k),
                "{key} is not in the schema the parser accepts"
            );
        }
        let src = r##"{"format":1,"id":"t","extends":"liquid-glass-dark",
            "terminal":{"font_size":14,"font":["JetBrains Mono"],"scheme":"follow"},
            "fonts":{"ui":["system-ui"],"ui_semibold":["system-ui"],"mono":["system-mono"],"serif":["system-serif"],"terminal":["JetBrains Mono"]},
            "motion":{"hover_ms":100,"press_ms":90,"popover_ms":120,"select_ms":180,"ease":"linear","spring_omega":20},
            "window":{"radius":12,"hairline_alpha":20,"shadow":0.5},
            "material":{"ground_strength":0.5,"sidebar_alpha":0.9,"capsule_alpha":0.8,
              "blobs":[{"x":0,"y":0,"r":1,"alpha":0.05,"color":"#112233"},{"x":0.5,"y":0,"r":1,"alpha":0.05,"color":"#112233"},{"x":1,"y":0,"r":1,"alpha":0.05,"color":"#112233"}],
              "card_shadow":{"blur":10,"y":2,"alpha":0.2},"popover_shadow":{"blur":12,"y":4,"alpha":0.2},"alert_shadow":{"blur":20,"y":8,"alpha":0.3}}}"##;
        let r = one(src);
        assert!(
            r.notices.iter().all(|n| n.severity != Severity::Warning),
            "{:?}",
            r.notices
        );
        let t = r.tokens(false, Skin::MacOs);
        let d = dump(Some(&r), &t, &Skin::MacOs.metrics(), "t", "T");
        for (key, _) in KNOB_KEYS {
            let (block, k) = key.split_once('.').expect("block.key");
            assert!(
                d.get(block).and_then(|b| b.get(k)).is_some(),
                "{key} is missing from the dump"
            );
        }
    }

    // ---- the scope rule ----

    #[test]
    fn no_user_theme_is_for_look_untouched() {
        for th in Theme::all() {
            for skin in Skin::all() {
                for tr in [false, true] {
                    assert_eq!(
                        Tokens::for_look_user(th, tr, skin, None),
                        Tokens::for_look(th, tr, skin),
                        "{} {} {tr}",
                        th.id(),
                        skin.id()
                    );
                }
            }
        }
    }

    #[test]
    fn a_user_theme_with_no_overrides_equals_its_base() {
        for th in Theme::all() {
            let json = format!(r#"{{"format":1,"id":"t","extends":"{}"}}"#, th.id());
            let r = one(&json);
            assert_eq!(r.base_theme, th);
            for skin in Skin::all() {
                for tr in [false, true] {
                    assert_eq!(
                        Tokens::for_look_user(th, tr, skin, Some(&r)),
                        Tokens::for_look(th, tr, skin),
                        "{} {} {tr}",
                        th.id(),
                        skin.id()
                    );
                    assert_eq!(
                        skin.metrics().with_user(&r),
                        skin.metrics(),
                        "metrics {}",
                        skin.id()
                    );
                }
            }
        }
    }

    #[test]
    fn the_macos_glass_overlay_still_applies_under_a_glass_based_user_theme() {
        let r = one(
            r##"{"format":1,"id":"t","extends":"liquid-glass-dark","colors":{"app_bg":"#101010"}}"##,
        );
        let t = r.tokens(false, Skin::MacOs);
        let stock = Tokens::macos_glass(Theme::LiquidGlassDark, false);
        assert!(t.macos_glass);
        assert_eq!(t.app_bg, [0x10; 3]);
        assert_eq!(t.dune, stock.dune);
        assert_eq!(t.r_panel, stock.r_panel);
        // On another skin it is the plain glass theme.
        assert!(!r.tokens(false, Skin::Windows).macos_glass);
        // `glass: true` on a plain base asks for the same overlay.
        let g = one(r#"{"format":1,"id":"t","scheme":"light","glass":true}"#);
        assert_eq!(g.base_theme, Theme::LiquidGlassLight);
        assert!(g.tokens(false, Skin::MacOs).macos_glass);
        // And `glass: false` on a glass base turns it off.
        let n = one(r#"{"format":1,"id":"t","extends":"liquid-glass-dark","glass":false}"#);
        assert_eq!(n.base_theme, Theme::Dark);
        assert!(!n.tokens(false, Skin::MacOs).macos_glass);
    }

    #[test]
    fn an_accent_only_file_changes_exactly_the_accent_fields() {
        // A light accent: white text fails on it, so on_accent flips to black and changes too.
        let json = r##"{"format":1,"id":"t","extends":"dark","colors":{"accent":"#3b5bdb"}}"##;
        let r = one(json);
        let base = Tokens::for_look(Theme::Dark, false, Skin::Gnome);
        let t = r.tokens(false, Skin::Gnome);
        let mut d = diff_tokens(&base, &t);
        d.sort_unstable();
        // GNOME in Dark keeps its grey inactive selection (the flat overlay) and its white on_accent (white already reads on #3b5bdb).
        let mut want = vec!["accent", "accent_to", "selection", "user_accent"];
        want.sort_unstable();
        assert_eq!(d, want);
        // The macOS flat look keeps its grey inactive selection, as the GNOME flat one does.
        let mut w = diff_tokens(
            &Tokens::for_look(Theme::Dark, false, Skin::MacOs),
            &r.tokens(false, Skin::MacOs),
        );
        w.sort_unstable();
        assert!(!w.contains(&"selection_inactive"), "{w:?}");
        // The Windows Fluent look keeps its grey inactive selection, as the GNOME flat one does.
        let mut f = diff_tokens(
            &Tokens::for_look(Theme::Dark, false, Skin::Windows),
            &r.tokens(false, Skin::Windows),
        );
        f.sort_unstable();
        assert!(!f.contains(&"selection_inactive"), "{f:?}");
        assert_eq!(t.accent, [0x3b, 0x5b, 0xdb]);
        assert_eq!(t.on_accent, [255; 3]);
        assert!(t.user_accent);
        // The metrics are untouched.
        assert_eq!(Skin::Gnome.metrics().with_user(&r), Skin::Gnome.metrics());
        // On the macOS glass look the inactive selection stays grey: the rest follow.
        let g = one(
            r##"{"format":1,"id":"t","extends":"liquid-glass-dark","colors":{"accent":"#3b5bdb"}}"##,
        );
        let gb = Tokens::for_look(Theme::LiquidGlassDark, false, Skin::MacOs);
        let mut gd = diff_tokens(&gb, &g.tokens(false, Skin::MacOs));
        gd.sort_unstable();
        assert_eq!(
            gd,
            // `on_accent` is white on both the neutral gray and the user's blue, so it does not move.
            vec!["accent", "accent_to", "selection", "user_accent"]
        );
    }

    #[test]
    fn an_explicit_selection_beats_the_accent_alias() {
        let r = one(
            r##"{"format":1,"id":"t","extends":"dark","colors":{"accent":"#f2c94c","selection":"#334455","on_accent":"#101010"}}"##,
        );
        let t = r.tokens(false, Skin::Gnome);
        assert_eq!(t.selection, [0x33, 0x44, 0x55]);
        assert_eq!(t.on_accent, [0x10, 0x10, 0x10]);
    }

    #[test]
    fn other_aliases_fan_out() {
        let r = one(
            r##"{"format":1,"id":"t","extends":"dark","colors":{"surface":"#202020","background":"#101010","foreground":"#eeeeee","muted":"#aaaaaa","danger":"#aa0000"}}"##,
        );
        let t = r.tokens(false, Skin::Gnome);
        assert_eq!((t.panel_top, t.panel_bottom), ([0x20; 3], [0x20; 3]));
        assert_eq!(t.app_bg, [0x10; 3]);
        assert_eq!(t.text, [0xee; 3]);
        assert_eq!((t.text_dim, t.text_tertiary), ([0xaa; 3], [0xaa; 3]));
        assert_eq!(t.blocked, [0xaa, 0, 0]);
        assert_eq!(t.on_danger, [255; 3]);
        assert!(!t.user_accent);
    }

    // ---- extends ----

    #[test]
    fn an_extends_chain_of_three_resolves_leaf_over_base() {
        let s = set(&[
            (
                "a",
                r##"{"format":1,"id":"a","extends":"dark","colors":{"app_bg":"#111111","card":"#222222"},"metrics":{"gap":10,"grid":6}}"##,
            ),
            (
                "b",
                r##"{"format":1,"id":"b","extends":"a","colors":{"card":"#333333"},"metrics":{"gap":12}}"##,
            ),
            (
                "c",
                r##"{"format":1,"id":"c","extends":"b","colors":{"text":"#fefefe"},"skin":"windows"}"##,
            ),
        ]);
        assert!(s.broken.is_empty(), "{:?}", s.broken);
        let r = s.resolve("c").unwrap();
        assert_eq!(r.chain, ["a", "b", "c"]);
        assert_eq!(r.base_theme, Theme::Dark);
        assert_eq!(r.skin, Some(Skin::Windows));
        let t = r.tokens(false, Skin::Windows);
        assert_eq!(t.app_bg, [0x11; 3]);
        assert_eq!(t.card, [0x33; 3]);
        assert_eq!(t.text, [0xfe; 3]);
        let m = Skin::Windows.metrics().with_user(&r);
        assert_eq!((m.gap, m.grid), (12.0, 6.0));
    }

    #[test]
    fn a_cycle_and_a_chain_of_five_are_refused() {
        let s = set(&[
            ("x", r#"{"format":1,"id":"x","extends":"y"}"#),
            ("y", r#"{"format":1,"id":"y","extends":"x"}"#),
            ("l1", r#"{"format":1,"id":"l1","extends":"dark"}"#),
            ("l2", r#"{"format":1,"id":"l2","extends":"l1"}"#),
            ("l3", r#"{"format":1,"id":"l3","extends":"l2"}"#),
            ("l4", r#"{"format":1,"id":"l4","extends":"l3"}"#),
            ("l5", r#"{"format":1,"id":"l5","extends":"l4"}"#),
            ("lost", r#"{"format":1,"id":"lost","extends":"nowhere"}"#),
            ("self", r#"{"format":1,"id":"self","extends":"self"}"#),
        ]);
        let ids = |v: &[BrokenTheme]| {
            let mut x: Vec<String> = v.iter().filter_map(|b| b.id.clone()).collect();
            x.sort();
            x
        };
        assert_eq!(ids(&s.broken), ["l5", "lost", "self", "x", "y"]);
        let l5 = s
            .broken
            .iter()
            .find(|b| b.id.as_deref() == Some("l5"))
            .unwrap();
        assert!(l5.notice.message.contains("deeper than 4"), "{}", l5.notice);
        let x = s
            .broken
            .iter()
            .find(|b| b.id.as_deref() == Some("x"))
            .unwrap();
        assert!(x.notice.message.contains("cycle"), "{}", x.notice);
        // Depth 4 resolves.
        assert_eq!(s.resolve("l4").unwrap().chain.len(), 4);
        assert!(s.resolve("l5").is_err());
        assert!(s.get("x").is_none());
    }

    #[test]
    fn a_child_of_a_refused_theme_is_refused() {
        let s = set(&[
            ("bad", r#"{"format":1,"id":"bad","extends":"nowhere"}"#),
            ("kid", r#"{"format":1,"id":"kid","extends":"bad"}"#),
        ]);
        assert_eq!(s.broken.len(), 2);
        assert!(s.themes.is_empty());
    }

    #[test]
    fn the_first_file_wins_a_duplicate_id() {
        let s = set(&[
            (
                "b",
                r##"{"format":1,"id":"same","extends":"dark","colors":{"app_bg":"#222222"}}"##,
            ),
            (
                "a",
                r##"{"format":1,"id":"same","extends":"dark","colors":{"app_bg":"#111111"}}"##,
            ),
        ]);
        assert_eq!(s.themes.len(), 1);
        assert_eq!(s.themes[0].file, "themes/a.json");
        assert_eq!(s.notices.len(), 1);
        assert!(s.notices[0].to_string().starts_with("themes/b.json"));
    }

    // ---- broken files ----

    #[test]
    fn a_broken_file_is_broken_with_file_line_and_key() {
        let cases: &[(&str, &str, &str)] = &[
            ("{\n  \"format\": 1,\n  \"id\": \n}", "", "not valid JSON"),
            ("[1]", "", "JSON object"),
            (r#"{"format":1}"#, "id", "missing"),
            (
                r#"{"format":1,"id":"Bad Id","scheme":"dark"}"#,
                "id",
                "not 1 to 48",
            ),
            (
                r#"{"format":1,"id":"dark","scheme":"dark"}"#,
                "id",
                "built-in",
            ),
            (
                r#"{"format":1,"id":"system","scheme":"dark"}"#,
                "id",
                "built-in",
            ),
            (
                r#"{"format":2,"id":"a","scheme":"dark"}"#,
                "format",
                "not 1",
            ),
            (r#"{"format":1,"id":"a"}"#, "scheme", "required"),
            (
                r#"{"format":1,"id":"a","scheme":"blue"}"#,
                "scheme",
                "dark or light",
            ),
            (
                r#"{"format":1,"id":"a","extends":"Not Ok"}"#,
                "extends",
                "not a theme id",
            ),
        ];
        for (src, key, msg) in cases {
            match parse_theme("themes/x.json", src.as_bytes()) {
                Parsed::Broken(n) => {
                    assert_eq!(n.severity, Severity::Error, "{src}");
                    assert_eq!(n.key, *key, "{src}: {n}");
                    assert!(n.message.contains(msg), "{src}: {n}");
                    assert!(n.to_string().starts_with("themes/x.json"));
                }
                Parsed::Theme(_) => panic!("{src} parsed"),
            }
        }
        // The syntax error carries its line.
        let Parsed::Broken(n) = parse_theme("themes/x.json", b"{\n\n \"id\" 1}") else {
            panic!()
        };
        assert_eq!(n.line, Some(3));
        // Garbage bytes and a huge file never panic.
        assert!(matches!(
            parse_theme("f", &[0xff, 0xfe, 0x00]),
            Parsed::Broken(_)
        ));
        let big = vec![b' '; MAX_FILE_BYTES + 1];
        let Parsed::Broken(n) = parse_theme("f", &big) else {
            panic!()
        };
        assert!(n.message.contains("64 KB"));
        // A broken file is not in the set and not selectable.
        let s = set(&[
            ("a", "nope"),
            ("b", r#"{"format":1,"id":"b","scheme":"dark"}"#),
        ]);
        assert_eq!(s.themes.len(), 1);
        assert_eq!(s.broken.len(), 1);
        assert_eq!(s.broken[0].notice.severity, Severity::Error);
    }

    #[test]
    fn a_bad_key_names_file_line_and_key_and_the_theme_still_loads() {
        let src = "{\n \"format\": 1,\n \"id\": \"ocean\",\n \"extends\": \"dark\",\n \"colors\": {\n  \"app_bg\": \"#12\",\n  \"card\": \"#222222\"\n }\n}";
        let t = theme("themes/ocean.json", src);
        assert_eq!(t.notices.len(), 1);
        let n = &t.notices[0];
        assert_eq!(
            n.to_string(),
            "themes/ocean.json:6 colors.app_bg: \"#12\" is not #rrggbb, ignored"
        );
        assert_eq!(t.colors.len(), 1, "the good key is kept");
    }

    #[test]
    fn unknown_keys_warn_and_comment_keys_do_not() {
        let t = theme(
            "f",
            r##"{"format":1,"id":"a","extends":"dark","//":"note","wat":1,"colors":{"//":"x","nope":"#ffffff"},"metrics":{"nah":3},"motion":{"x":1},"terminal":{"y":1}}"##,
        );
        let keys: Vec<&str> = t.notices.iter().map(|n| n.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "wat",
                "colors.nope",
                "metrics.nah",
                "terminal.y",
                "motion.x"
            ]
        );
        assert!(t.notices.iter().all(|n| n.severity == Severity::Warning));
    }

    #[test]
    fn nan_and_infinity_are_rejected() {
        for bad in ["NaN", "Infinity", "-Infinity", "1e999"] {
            let src =
                format!(r#"{{"format":1,"id":"a","extends":"dark","metrics":{{"gap":{bad}}}}}"#);
            assert!(
                matches!(parse_theme("f", src.as_bytes()), Parsed::Broken(_)),
                "{bad}"
            );
        }
        // A string that spells it is not a number either.
        let t = theme(
            "f",
            r#"{"format":1,"id":"a","extends":"dark","metrics":{"gap":"NaN"}}"#,
        );
        assert!(t.metrics.is_empty());
        assert_eq!(t.notices.len(), 1);
    }

    // ---- bounds ----

    #[test]
    fn every_metric_bound_clamps_with_a_warning() {
        for (n, _) in OVERRIDABLE_METRICS {
            let Some((lo, hi)) = metric_bounds(n) else {
                continue;
            };
            for (v, want) in [(lo - 5.0, lo), (hi + 5.0, hi)] {
                let src =
                    format!(r#"{{"format":1,"id":"a","extends":"dark","metrics":{{"{n}":{v}}}}}"#);
                let t = theme("f", &src);
                assert_eq!(t.metrics[*n], MetricVal::Num(want), "{n} {v}");
                assert_eq!(t.notices.len(), 1, "{n}");
                assert!(t.notices[0].message.contains("outside"), "{n}");
                assert_eq!(t.notices[0].key, format!("metrics.{n}"));
            }
            // An in-range value is untouched and quiet.
            let mid = (lo + hi) / 2.0;
            let src =
                format!(r#"{{"format":1,"id":"a","extends":"dark","metrics":{{"{n}":{mid}}}}}"#);
            let t = theme("f", &src);
            assert!(t.notices.is_empty(), "{n}");
        }
    }

    #[test]
    fn colour_numbers_and_knob_bounds_clamp() {
        let t = theme(
            "f",
            r##"{"format":1,"id":"a","extends":"dark",
                "colors":{"r_panel":99,"r_card":-3,"surface_alpha":300,"glass_blur":500},
                "terminal":{"font_size":2},
                "motion":{"hover_ms":9000,"spring_omega":1},
                "window":{"radius":50,"hairline_alpha":200,"shadow":3},
                "material":{"ground_strength":2,"sidebar_alpha":0.1,"capsule_alpha":5,
                            "card_shadow":{"blur":99,"y":99,"alpha":9}}}"##,
        );
        assert_eq!(t.colors["r_panel"], Val::N(48.0));
        assert_eq!(t.colors["r_card"], Val::N(0.0));
        assert_eq!(t.colors["surface_alpha"], Val::N(255.0));
        assert_eq!(
            t.colors["glass_blur"],
            Val::N(crate::tokens::MAX_GLASS_BLUR as f32)
        );
        assert_eq!(t.terminal.font_size, Some(8.0));
        assert_eq!(t.motion.hover_ms, Some(600));
        assert_eq!(t.motion.spring_omega, Some(10.0));
        assert_eq!(t.window.radius, Some(24.0));
        assert_eq!(t.window.hairline_alpha, Some(64));
        assert_eq!(t.window.shadow, Some(1.0));
        assert_eq!(t.material.ground_strength, Some(1.0));
        assert_eq!(t.material.sidebar_alpha, Some(0.5));
        assert_eq!(t.material.capsule_alpha, Some(1.0));
        assert_eq!(
            t.material.card_shadow,
            Some(ShadowKnob {
                blur: 48.0,
                y: 16.0,
                alpha: 0.5
            })
        );
        assert_eq!(t.notices.len(), 16);
        assert!(t.notices.iter().all(|n| n.severity == Severity::Warning));
    }

    #[test]
    fn metric_cross_rules_hold() {
        let r = one(
            r#"{"format":1,"id":"t","extends":"dark","metrics":{"control_height":40,"font_size_small":20,"font_size_base":12,"font_size_title":10,"scrollbar_width":8,"scrollbar_rest_width":12}}"#,
        );
        let m = Skin::Gnome.metrics().with_user(&r);
        assert!(m.control_height_large >= m.control_height);
        assert!(m.font_size_small <= m.font_size_base && m.font_size_base <= m.font_size_title);
        assert!(m.scrollbar_rest_width <= m.scrollbar_width);
    }

    #[test]
    fn metric_enums_and_bool_apply() {
        let r = one(
            r#"{"format":1,"id":"t","extends":"dark","metrics":{"titlebar_button_side":"right","titlebar_button_style":"round","sidebar_style":"flat","selection_style":"accent-bar","title_semibold":false}}"#,
        );
        let m = Skin::MacOs.metrics().with_user(&r);
        assert_eq!(m.titlebar_button_side, TitlebarSide::Right);
        assert_eq!(m.titlebar_button_style, TitlebarButtons::Round);
        assert_eq!(m.sidebar_style, SidebarStyle::Flat);
        assert_eq!(m.selection_style, SelectionStyle::AccentBar);
        assert!(!m.title_semibold);
        let bad = theme(
            "f",
            r#"{"format":1,"id":"a","extends":"dark","metrics":{"sidebar_style":"wide","shortcut_platform":"x"}}"#,
        );
        assert_eq!(bad.notices.len(), 2);
        assert!(bad.notices.iter().any(|n| n.message.contains("read-only")));
    }

    #[test]
    fn read_only_fields_are_refused() {
        let t = theme(
            "f",
            r##"{"format":1,"id":"a","extends":"dark","colors":{"macos_glass":"#ffffff","term_fg":"#ffffff","theme":"#ffffff"}}"##,
        );
        assert!(t.colors.is_empty());
        assert_eq!(t.notices.len(), 3);
    }

    // ---- colours ----

    #[test]
    fn colour_syntax() {
        let r = one(r##"{"format":1,"id":"t","extends":"dark","colors":{
                "accent":"#336699",
                "app_bg":{"mix":["accent","panel_top",0.5]},
                "card":{"lighten":["app_bg",0.1]},
                "sky":{"darken":["#808080",0.5]},
                "edge":"#11223344","shadow":"#112233"}}"##);
        let t = r.tokens(false, Skin::Gnome);
        let base = Tokens::for_look(Theme::Dark, false, Skin::Gnome);
        // The mix reads the accent applied earlier in the same layer.
        assert_eq!(t.app_bg, blend([0x33, 0x66, 0x99], base.panel_top, 0.5));
        assert_eq!(t.sky, blend([0; 3], [0x80; 3], 0.5));
        // `card` is declared before `app_bg`? No: app_bg comes first, so the lighten reads the new value.
        assert_eq!(t.card, blend([255; 3], t.app_bg, 0.1));
        assert_eq!(t.edge, [0x11, 0x22, 0x33, 0x44]);
        // A six digit value keeps the base alpha.
        assert_eq!(t.shadow, [0x11, 0x22, 0x33, base.shadow[3]]);
    }

    #[test]
    fn bad_colour_forms_are_errors_for_that_key() {
        let cases = [
            r##""#12""##,
            r##""#12345g""##,
            r#""red""#,
            r#""accent""#,
            r#"{"mix":["accent","text"]}"#,
            r#"{"mix":["accent","text",2]}"#,
            r#"{"hue":["accent",1]}"#,
            r#"{"mix":["nope","text",0.5]}"#,
            r##"{"mix":["#11223344","text",0.5]}"##,
            r#"12"#,
            r#"{"system":"accent","fallback":"nope"}"#,
            r#"{"system":"hue"}"#,
        ];
        for c in cases {
            let src =
                format!(r#"{{"format":1,"id":"a","extends":"dark","colors":{{"app_bg":{c}}}}}"#);
            let Parsed::Theme(t) = parse_theme("f", src.as_bytes()) else {
                continue;
            };
            let r = ThemeSet {
                themes: vec![*t],
                ..ThemeSet::default()
            }
            .resolve("a")
            .unwrap();
            let (tok, notes) = r.tokens_report(false, Skin::Gnome);
            assert_eq!(
                tok.app_bg,
                Tokens::for_look(Theme::Dark, false, Skin::Gnome).app_bg,
                "{c}"
            );
            assert!(
                !r.notices.is_empty() || !notes.is_empty(),
                "{c} gave no notice"
            );
        }
        // Alpha where the field has none is an error for the key; so is a forward reference and a self reference.
        let r = one(
            r##"{"format":1,"id":"t","extends":"dark","colors":{"app_bg":"#11223344","accent":{"mix":["on_accent","text",0.5]},"on_accent":"#000000","text":{"mix":["text","text",0.5]}}}"##,
        );
        let (t, notes) = r.tokens_report(false, Skin::Gnome);
        let b = Tokens::for_look(Theme::Dark, false, Skin::Gnome);
        assert_eq!(t.app_bg, b.app_bg);
        assert_eq!(t.accent, b.accent, "accent reads on_accent, applied later");
        assert_eq!(t.text, b.text, "text reads itself");
        assert!(
            notes
                .iter()
                .any(|n| n.message.contains("no forward references"))
        );
        assert!(notes.iter().any(|n| n.message.contains("alpha")));
    }

    #[test]
    fn system_accent_follows_the_os_value_and_falls_back() {
        let src = r##"{"format":1,"id":"t","extends":"dark","colors":{
            "accent":"system-accent",
            "on_accent":"system-accent-fg",
            "border":{"mix":["system-accent","panel_top",0.2]},
            "done":{"system":"accent","fallback":"#0a84ff"}}}"##;
        let base = Tokens::for_look(Theme::Dark, false, Skin::Gnome);
        let r = one(src);
        // No OS value: accent keeps the base's; the explicit fallback wins where there is one.
        let t = r.tokens(false, Skin::Gnome);
        assert_eq!(t.accent, base.accent);
        assert_eq!(t.on_accent, base.on_accent);
        assert_eq!(t.done, [0x0a, 0x84, 0xff]);
        assert!(r.uses_system_accent());
        for os in [[255u8, 0, 0], [0, 200, 0], [250, 250, 20]] {
            let r = one(src).with_os_accent(Some(os));
            let t = r.tokens(false, Skin::Gnome);
            assert_eq!(t.accent, os);
            assert_eq!(t.accent_to, os);
            assert_eq!(t.done, os);
            assert!(contrast(t.on_accent, t.accent) >= 4.5, "{os:?}");
            assert_eq!(t.border, blend(os, t.panel_top, 0.2));
        }
        // Not using it: the flag is false and the value changes nothing.
        let plain =
            one(r##"{"format":1,"id":"t","extends":"dark","colors":{"accent":"#336699"}}"##);
        assert!(!plain.uses_system_accent());
        assert_eq!(
            plain
                .clone()
                .with_os_accent(Some([1, 2, 3]))
                .tokens(false, Skin::Gnome),
            plain.tokens(false, Skin::Gnome)
        );
    }

    #[test]
    fn a_failing_on_accent_is_recomputed_with_a_notice() {
        let r = one(
            r##"{"format":1,"id":"t","extends":"dark","colors":{"accent":"#ffff00","on_accent":"#ffffff"}}"##,
        );
        let (t, notes) = r.tokens_report(false, Skin::Gnome);
        assert_eq!(t.on_accent, [0, 0, 0]);
        assert!(notes.iter().any(|n| n.key == "colors.on_accent"));
    }

    #[test]
    fn the_contrast_report_warns_and_never_blocks() {
        let clean = one(r#"{"format":1,"id":"t","extends":"dark"}"#);
        for th in Theme::all() {
            let r = one(&format!(
                r#"{{"format":1,"id":"t","extends":"{}"}}"#,
                th.id()
            ));
            let rep = r.contrast_report(false, Skin::MacOs);
            assert!(rep.is_empty(), "{}: {rep:?}", th.id());
        }
        let r = one(r##"{"format":1,"id":"t","extends":"dark","colors":{"text":"#222222"}}"##);
        let rep = r.contrast_report(false, Skin::Gnome);
        assert!(rep.iter().any(|n| n.message.contains("text on")), "{rep:?}");
        assert!(rep.iter().all(|n| n.severity == Severity::Warning));
        let _ = clean;
    }

    #[test]
    fn translucency_numbers_apply_only_while_see_through_is_on() {
        let src = r#"{"format":1,"id":"t","extends":"liquid-glass-dark","colors":{"surface_alpha":120,"glass_blur":10}}"#;
        let r = one(src);
        let on = r.tokens(true, Skin::Windows);
        assert_eq!((on.surface_alpha, on.glass_blur), (120, 10));
        let off = r.tokens(false, Skin::Windows);
        assert_eq!((off.surface_alpha, off.glass_blur), (255, 0));
        // A non-glass base is solid whatever is asked.
        let d = one(r#"{"format":1,"id":"t","extends":"dark","colors":{"surface_alpha":120}}"#);
        assert_eq!(d.tokens(true, Skin::Windows).surface_alpha, 255);
    }

    #[test]
    fn the_terminal_block_sets_the_pairs() {
        let mut ansi: Vec<String> = (0..16).map(|i| format!("\"#0{:x}0000\"", i)).collect();
        ansi[3] = "\"#abcdef\"".into();
        let src = format!(
            r##"{{"format":1,"id":"t","extends":"dark","terminal":{{"ansi":[{}],"fg":"#d7dae0","bg":"#111317","cursor":"#ffffff","cursor_accent":"#000000","selection":"#11223344"}}}}"##,
            ansi.join(",")
        );
        let t = one(&src).tokens(false, Skin::Gnome);
        assert_eq!(t.ansi[3], [0xab, 0xcd, 0xef]);
        assert_eq!(
            (t.term_fg, t.terminal_text),
            ([0xd7, 0xda, 0xe0], [0xd7, 0xda, 0xe0])
        );
        assert_eq!(
            (t.term_bg, t.terminal),
            ([0x11, 0x13, 0x17], [0x11, 0x13, 0x17])
        );
        assert_eq!(t.term_selection, [0x11, 0x22, 0x33, 0x44]);
        // A list of 15 is refused.
        let bad = theme(
            "f",
            r##"{"format":1,"id":"a","extends":"dark","terminal":{"ansi":["#000000"]}}"##,
        );
        assert!(bad.terminal.ansi.is_none());
        assert_eq!(bad.notices.len(), 1);
    }

    #[test]
    fn terminal_scheme_is_a_theme_key_and_the_persons_choice_beats_it() {
        use crate::tokens::TermScheme;
        let light =
            one(r##"{"format":1,"id":"t","extends":"dark","terminal":{"scheme":"light"}}"##);
        assert_eq!(light.terminal_scheme, Some(TermScheme::Light));
        // The file's key is the default when the person has not chosen (`dark` is the default choice).
        let t = light.tokens_for(false, Skin::Gnome, TermScheme::Dark);
        assert!(t.terminal_is_light());
        assert_eq!(t, light.tokens(false, Skin::Gnome));
        assert_eq!((t.term_bg, t.term_fg), ([0xff; 3], [0x24, 0x1f, 0x31]));
        // The person's `follow` or `light` beats it; `follow` on a dark theme is dark.
        assert!(
            !light
                .tokens_for(false, Skin::Gnome, TermScheme::Follow)
                .terminal_is_light()
        );
        assert!(
            light
                .tokens_for(false, Skin::Gnome, TermScheme::Light)
                .terminal_is_light()
        );
        // A file with no key: the person's choice alone decides.
        let plain = one(r##"{"format":1,"id":"t","extends":"light"}"##);
        assert_eq!(plain.terminal_scheme, None);
        assert!(!plain.tokens(false, Skin::Gnome).terminal_is_light());
        assert!(
            plain
                .tokens_for(false, Skin::Gnome, TermScheme::Follow)
                .terminal_is_light()
        );
        // `follow` in a file reads the theme's own scheme.
        let follow =
            one(r##"{"format":1,"id":"t","extends":"light","terminal":{"scheme":"follow"}}"##);
        assert!(follow.tokens(false, Skin::Kde).terminal_is_light());
        // `extends` carries the key; a leaf can set it again.
        let chain = set(&[
            (
                "a",
                r##"{"format":1,"id":"a","extends":"dark","terminal":{"scheme":"light"}}"##,
            ),
            ("b", r##"{"format":1,"id":"b","extends":"a"}"##),
            (
                "c",
                r##"{"format":1,"id":"c","extends":"a","terminal":{"scheme":"dark"}}"##,
            ),
        ]);
        assert_eq!(
            chain.resolve("b").unwrap().terminal_scheme,
            Some(TermScheme::Light)
        );
        assert_eq!(
            chain.resolve("c").unwrap().terminal_scheme,
            Some(TermScheme::Dark)
        );
        // The theme's own terminal keys win over the light palette, key by key.
        let mixed = one(
            r##"{"format":1,"id":"t","extends":"dark","terminal":{"scheme":"light","bg":"#fdf6e3","fg":"#073642"}}"##,
        );
        let t = mixed.tokens(false, Skin::Gnome);
        assert_eq!(
            (t.term_bg, t.term_fg),
            ([0xfd, 0xf6, 0xe3], [0x07, 0x36, 0x42])
        );
        assert_eq!(t.ansi, crate::tokens::LIGHT_ANSI);
        // A word that is not a scheme is ignored with a warning, and the dump writes the key back.
        let bad = theme(
            "f",
            r##"{"format":1,"id":"a","extends":"dark","terminal":{"scheme":"sepia"}}"##,
        );
        assert!(bad.terminal.scheme.is_none());
        assert_eq!(bad.notices.len(), 1);
        let d = dump(Some(&light), &t, &Skin::Gnome.metrics(), "t", "T");
        assert_eq!(d["terminal"]["scheme"], "light");
        // No user theme at all: the person's choice over the built-in look.
        for scheme in TermScheme::all() {
            assert_eq!(
                Tokens::for_look_user_scheme(Theme::Light, false, Skin::Gnome, None, scheme),
                Tokens::for_look(Theme::Light, false, Skin::Gnome).with_terminal_scheme(scheme)
            );
        }
    }

    // ---- fonts ----

    struct Fake {
        installed: Vec<&'static str>,
        mono: Vec<&'static str>,
        ui: Option<&'static str>,
    }

    impl FontLookup for Fake {
        fn system_family(&self, kind: &FontRef) -> Option<String> {
            match kind {
                FontRef::SystemUi => self.ui.map(str::to_string),
                FontRef::SystemMono => self.mono.first().map(|s| s.to_string()),
                _ => None,
            }
        }
        fn installed_family(&self, name: &str) -> Option<String> {
            self.installed
                .iter()
                .find(|f| f.eq_ignore_ascii_case(name))
                .map(|f| f.to_string())
        }
        fn is_monospace(&self, family: &str) -> bool {
            self.mono.contains(&family)
        }
    }

    #[test]
    fn font_lists_parse_with_limits() {
        let t = theme(
            "f",
            r##"{"format":1,"id":"a","extends":"dark","fonts":{
              "ui":["SF Pro Text","system-ui","SYSTEM-MONO","inter","Inter","a","b","c"],
              "mono":["/usr/share/fonts/x.ttf","C:\\f.ttf","https://x/y","JetBrains Mono"],
              "serif":"Georgia"},
              "terminal":{"font":["Menlo"]}}"##,
        );
        assert_eq!(
            t.fonts.ui.as_ref().unwrap(),
            &[
                FontRef::Family("SF Pro Text".into()),
                FontRef::SystemUi,
                FontRef::SystemMono,
                FontRef::Family("inter".into()),
                FontRef::Family("a".into()),
            ],
            "the first six entries, a duplicate folded, symbolic names read"
        );
        assert_eq!(
            t.fonts.mono.as_ref().unwrap(),
            &[FontRef::Family("JetBrains Mono".into())]
        );
        assert_eq!(
            t.fonts.serif.as_ref().unwrap(),
            &[FontRef::Family("Georgia".into())]
        );
        assert_eq!(
            t.fonts.terminal.as_ref().unwrap(),
            &[FontRef::Family("Menlo".into())],
            "terminal.font"
        );
        assert_eq!(
            t.notices.iter().filter(|n| n.key == "fonts.mono").count(),
            3,
            "paths and urls are skipped"
        );
        assert!(FontRef::parse(&"x".repeat(81)).is_none());
        // A leaf list replaces the base's, slot by slot.
        let s = set(&[
            (
                "a",
                r#"{"format":1,"id":"a","extends":"dark","fonts":{"ui":["Inter"],"mono":["Menlo"]}}"#,
            ),
            (
                "b",
                r#"{"format":1,"id":"b","extends":"a","fonts":{"ui":["Lato"]}}"#,
            ),
        ]);
        let r = s.resolve("b").unwrap();
        assert_eq!(
            r.fonts.ui.as_ref().unwrap(),
            &[FontRef::Family("Lato".into())]
        );
        assert_eq!(
            r.fonts.mono.as_ref().unwrap(),
            &[FontRef::Family("Menlo".into())]
        );
        assert_ne!(r.fonts.key(), s.resolve("a").unwrap().fonts.key());
    }

    #[test]
    fn the_font_resolver_skips_what_is_missing_and_ends_on_the_bundled_face() {
        let lookup = Fake {
            installed: vec!["Inter", "Menlo", "Helvetica"],
            mono: vec!["Menlo"],
            ui: None,
        };
        let refs = [
            FontRef::Family("No Such Sans".into()),
            FontRef::Family("inter".into()),
            FontRef::SystemUi,
        ];
        let (fams, notes) = resolve_font_list(FontSlot::Ui, &refs, &lookup, "Lato");
        assert_eq!(fams, ["Inter", "Lato"]);
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].got, "Inter");
        assert_eq!(
            notes[0].message(),
            "UI font: \"No Such Sans\" not found, using Inter"
        );
        assert_eq!(notes[1].got, "Lato", "nothing after it resolved");
        // An empty list is the bundled face alone.
        assert_eq!(
            resolve_font_list(FontSlot::Ui, &[], &lookup, "Lato").0,
            ["Lato"]
        );
        // A proportional face is skipped for a terminal slot, with its reason.
        let refs = [
            FontRef::Family("Helvetica".into()),
            FontRef::Family("Menlo".into()),
        ];
        let (fams, notes) = resolve_font_list(FontSlot::Terminal, &refs, &lookup, "JetBrains Mono");
        assert_eq!(fams, ["Menlo", "JetBrains Mono"]);
        assert_eq!(
            notes[0].message(),
            "Terminal font: \"Helvetica\" is not monospace, using Menlo"
        );
        // Nothing installed at all: the bundled face, no panic.
        let none = Fake {
            installed: vec![],
            mono: vec![],
            ui: None,
        };
        assert_eq!(
            resolve_font_list(FontSlot::Mono, &refs, &none, "JetBrains Mono").0,
            ["JetBrains Mono"]
        );
    }

    // ---- skin pin and choice ----

    #[test]
    fn the_pinned_skin_loses_to_the_flag_and_beats_settings() {
        let pinned = one(r#"{"format":1,"id":"t","extends":"dark","skin":"windows"}"#);
        assert_eq!(pinned.pick_skin(Skin::MacOs, None), Skin::Windows);
        assert_eq!(
            pinned.pick_skin(Skin::MacOs, Some(Skin::Gnome)),
            Skin::Gnome
        );
        let free = one(r#"{"format":1,"id":"t","extends":"dark"}"#);
        assert_eq!(free.pick_skin(Skin::MacOs, None), Skin::MacOs);
    }

    #[test]
    fn knobs_inherit_and_material_off_glass_is_noted() {
        let r = one(
            r#"{"format":1,"id":"t","extends":"dark","material":{"ground_strength":0.4},"window":{"radius":8}}"#,
        );
        assert!(
            r.notices
                .iter()
                .any(|n| n.key == "material" && n.severity == Severity::Info)
        );
        assert!(r.notices.iter().any(|n| n.key == "window"));
        let g = one(
            r#"{"format":1,"id":"t","extends":"liquid-glass-dark","material":{"ground_strength":0.4}}"#,
        );
        assert!(g.notices.is_empty());
        assert_eq!(g.material.ground_strength, Some(0.4));
    }

    // ---- ThemeChoice ----

    #[test]
    fn the_user_choice_parses_and_an_older_build_reads_it_as_system() {
        assert_eq!(
            ThemeChoice::parse("user:ocean"),
            ThemeChoice::User("ocean".into())
        );
        assert_eq!(
            ThemeChoice::parse(" USER:Ocean "),
            ThemeChoice::User("ocean".into())
        );
        assert_eq!(ThemeChoice::parse("user:"), ThemeChoice::System);
        assert_eq!(ThemeChoice::parse("user:bad id"), ThemeChoice::System);
        assert_eq!(ThemeChoice::parse("user:ocean").user_id(), Some("ocean"));
        // An older build had no `user:` prefix: its reading (`Theme::by_name`, then System) finds nothing.
        assert_eq!(Theme::by_name("user:ocean"), None);
        // A missing user theme draws the system choice.
        assert_eq!(
            ThemeChoice::parse("user:ocean").resolve(true, false),
            Theme::Dark
        );
        assert_eq!(
            ThemeChoice::parse("user:ocean").resolve(false, false),
            Theme::Light
        );
    }

    // ---- migration ----

    #[test]
    fn user_themes_migrate_with_unknown_keys_kept() {
        let raw = vec![
            json!({"id":"My Theme!","label":"Mine","mode":"light",
                   "colors":{"bg":"#fafafa","fg":"#112233","accent":"#abc","weird":"#123456","rgbish":"rgb(1,2,3)"},
                   "glow":0.4,"extra":{"a":[1,2]}}),
            json!({"id":"dark","name":"Taken"}),
            json!("not an object"),
            json!({"name":"No id"}),
            json!({"id":"mine"}),
        ];
        let out = migrate_user_themes(&raw, &["no-id".to_string()]);
        let ids: Vec<&str> = out.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            ["my-theme", "dark-user", "mine"],
            "an existing id is skipped, a reserved one renamed"
        );
        let m = &out[0];
        assert_eq!(m.file_name, "my-theme.json");
        assert_eq!(m.json["migrated"], json!(true));
        assert_eq!(m.json["scheme"], json!("light"));
        assert_eq!(m.json["name"], json!("Mine"));
        assert_eq!(m.json["colors"]["background"], json!("#fafafa"));
        assert_eq!(m.json["colors"]["foreground"], json!("#112233"));
        assert_eq!(m.json["colors"]["accent"], json!("#aabbcc"));
        assert_eq!(m.json["x-web"]["colors"]["weird"], json!("#123456"));
        assert_eq!(m.json["x-web"]["colors"]["rgbish"], json!("rgb(1,2,3)"));
        assert_eq!(m.json["x-web"]["glow"], json!(0.4));
        assert_eq!(m.json["x-web"]["extra"], json!({"a":[1,2]}));
        assert_eq!(
            m.json["x-web"]["id"],
            json!("My Theme!"),
            "a slugged id keeps the original"
        );
        // Every migrated file parses clean and resolves.
        for m in &out {
            let bytes = serde_json::to_vec_pretty(&m.json).unwrap();
            let t = theme("f", std::str::from_utf8(&bytes).unwrap());
            assert!(t.notices.is_empty(), "{}: {:?}", m.id, t.notices);
            assert!(t.migrated);
            assert_eq!(t.x_web.is_some(), m.json.get("x-web").is_some());
        }
        let r = one(&serde_json::to_string(&out[0].json)
            .unwrap()
            .replace("my-theme", "t"));
        assert_eq!(r.tokens(false, Skin::Gnome).text, [0x11, 0x22, 0x33]);
        // The raw array is a Settings value this module never touches.
        assert_eq!(raw.len(), 5);
    }

    // ---- dump ----

    #[test]
    fn the_plain_dump_keeps_system_references_and_the_flat_dump_does_not() {
        let r = one(
            r##"{"format":1,"id":"t","extends":"dark","scheme":"dark",
              "colors":{"accent":"system-accent","card":{"mix":["system-accent","panel_top",0.2]},"text":"#eeeeee"},
              "terminal":{"cursor":{"system":"accent","fallback":"#0a84ff"}}}"##,
        )
        .with_os_accent(Some([10, 20, 30]));
        let t = r.tokens(false, Skin::Gnome);
        let m = Skin::Gnome.metrics();
        let flat = dump(Some(&r), &t, &m, "t", "T");
        assert_eq!(flat["colors"]["accent"], json!("#0a141e"));
        assert!(!flat.to_string().contains("system"));
        let plain = dump_plain(Some(&r), &t, &m, "t", "T");
        assert_eq!(plain["colors"]["accent"], json!("system-accent"));
        assert_eq!(plain["colors"]["card"]["mix"][0], json!("system-accent"));
        assert_eq!(
            plain["colors"]["text"],
            json!("#eeeeee"),
            "a fixed colour stays flat"
        );
        assert_eq!(plain["terminal"]["cursor"]["fallback"], json!("#0a84ff"));
        for gone in ["accent_to", "on_accent", "selection", "selection_inactive"] {
            assert!(
                plain["colors"].get(gone).is_none(),
                "{gone} follows the alias"
            );
        }
        // The plain file reads back to the same look for the same OS value, and follows a new one.
        let back = |os: Option<Rgb>| {
            let bytes = serde_json::to_vec(&plain).unwrap();
            let set = ThemeSet::from_files(&[("themes/t.json".to_string(), bytes)]);
            set.resolve("t").unwrap().with_os_accent(os)
        };
        assert_eq!(back(Some([10, 20, 30])).tokens(false, Skin::Gnome), t);
        assert_eq!(
            back(Some([200, 0, 0])).tokens(false, Skin::Gnome).accent,
            [200, 0, 0]
        );
        // A theme with no reference dumps the same either way.
        let fixed = one(
            r##"{"format":1,"id":"t","extends":"dark","scheme":"dark","colors":{"accent":"#112233"}}"##,
        );
        let ft = fixed.tokens(false, Skin::Gnome);
        assert_eq!(
            dump(Some(&fixed), &ft, &m, "t", "T"),
            dump_plain(Some(&fixed), &ft, &m, "t", "T")
        );
        // An explicit field beats the alias: it is kept.
        let both = one(
            r##"{"format":1,"id":"t","extends":"dark","scheme":"dark","colors":{"accent":"system-accent","selection":"#445566"}}"##,
        );
        let bt = both.tokens(false, Skin::Gnome);
        let bp = dump_plain(Some(&both), &bt, &m, "t", "T");
        assert_eq!(bp["colors"]["selection"], json!("#445566"));
    }

    #[test]
    fn a_dump_stands_alone_and_parses_back_to_the_same_tokens() {
        for th in Theme::all() {
            for skin in Skin::all() {
                let t = Tokens::for_look(th, false, skin);
                let m = skin.metrics();
                let d = dump(None, &t, &m, "copy", "Copy");
                let bytes = serde_json::to_vec(&d).unwrap();
                let parsed = theme("f", std::str::from_utf8(&bytes).unwrap());
                assert!(
                    parsed.notices.is_empty(),
                    "{} {}: {:?}",
                    th.id(),
                    skin.id(),
                    parsed.notices
                );
                assert!(parsed.extends.is_none());
                let r = ThemeSet {
                    themes: vec![parsed],
                    ..ThemeSet::default()
                }
                .resolve("copy")
                .unwrap();
                let back = r.tokens(false, skin);
                // `user_accent` is the one flag the alias sets; everything else matches.
                let mut a = back.clone();
                a.user_accent = false;
                let mut want = t.clone();
                want.theme = a.theme;
                want.macos_glass = a.macos_glass;
                want.macos_flat = a.macos_flat;
                want.glass_material = a.glass_material;
                want.gnome_flat = a.gnome_flat;
                want.kde_flat = a.kde_flat;
                want.windows_fluent = a.windows_fluent;
                // Selection fields are written explicitly after the alias, so they match too.
                assert_eq!(
                    diff_tokens(&want, &a),
                    Vec::<&str>::new(),
                    "{} {}",
                    th.id(),
                    skin.id()
                );
                let mut mm = m;
                mm.font_family = m.font_family;
                assert_eq!(m.with_user(&r), mm, "{} {}", th.id(), skin.id());
            }
        }
    }

    #[test]
    fn notices_read_file_line_key_message() {
        let n = Notice {
            severity: Severity::Warning,
            file: "themes/ocean.json".into(),
            line: Some(14),
            key: "colors.accent".into(),
            message: "\"#12\" is not #rrggbb".into(),
        };
        assert_eq!(
            n.to_string(),
            "themes/ocean.json:14 colors.accent: \"#12\" is not #rrggbb"
        );
        let m = Notice {
            line: None,
            key: String::new(),
            ..n
        };
        assert_eq!(m.to_string(), "themes/ocean.json: \"#12\" is not #rrggbb");
    }

    #[test]
    fn no_source_text_uses_the_em_dash() {
        let src = include_str!("usertheme.rs");
        assert!(!src.contains('\u{2014}'));
    }
}
