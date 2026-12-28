//! Theme, token-driven reactive styling, bundled OS fonts, and surface roles for native Bevy 0.18 UI.

use bevy::prelude::*;
use bevy::text::{Font, FontWeight};
use bevy::ui::{
    BackgroundGradient, BorderGradient, BorderRadius, BoxShadow, ColorStop, LinearGradient,
    ShadowStyle,
};
use bevy_ui_core::look::{Look, LookSettings, SystemPrefs};
use bevy_ui_core::skin::Skin;
use bevy_ui_core::tokens::{Rgb, Rgba, Scheme, Tokens, type_scale};
use bevy_ui_core::usertheme::ThemeSet;

use crate::icons;
use crate::motion::LookKnobs;

const SEMIBOLD_FONT: &[u8] = include_bytes!("../assets/Lato-Semibold.ttf");
const INTER_FONT: &[u8] = include_bytes!("../assets/fonts/Inter-Variable.ttf");
const INTER_SEMIBOLD_FONT: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const SELAWIK_FONT: &[u8] = include_bytes!("../assets/fonts/Selawik-Regular.ttf");
const SELAWIK_SEMIBOLD_FONT: &[u8] = include_bytes!("../assets/fonts/Selawik-Semibold.ttf");
const ADWAITA_FONT: &[u8] = include_bytes!("../assets/fonts/AdwaitaSans-Regular.ttf");
const NOTO_FONT: &[u8] = include_bytes!("../assets/fonts/NotoSans-Regular.ttf");
const NOTO_BOLD_FONT: &[u8] = include_bytes!("../assets/fonts/NotoSans-Bold.ttf");
const JETBRAINS_MONO_FONT: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const CASCADIA_CODE_FONT: &[u8] = include_bytes!("../assets/fonts/CascadiaCode-Regular.ttf");

/// Bundled primary UI face name and bytes for each OS skin.
pub fn bundled_face(skin: Skin) -> (&'static str, &'static [u8]) {
    match skin {
        Skin::MacOs => ("Inter", INTER_FONT),
        Skin::Windows => ("Selawik", SELAWIK_FONT),
        Skin::Gnome => ("Adwaita Sans", ADWAITA_FONT),
        Skin::Kde => ("Noto Sans", NOTO_FONT),
    }
}

/// Bundled semibold UI face bytes for each OS skin.
pub fn bundled_semibold_bytes(skin: Skin) -> &'static [u8] {
    match skin {
        Skin::MacOs => INTER_SEMIBOLD_FONT,
        Skin::Windows => SELAWIK_SEMIBOLD_FONT,
        // Adwaita Sans is Inter-derived; pairing it with Inter SemiBold keeps one cohesive family (g2-gnome 3.3).
        Skin::Gnome => INTER_SEMIBOLD_FONT,
        Skin::Kde => NOTO_BOLD_FONT,
    }
}

/// Bundled monospace face bytes for each OS skin.
pub fn bundled_mono_bytes(skin: Skin) -> &'static [u8] {
    match skin {
        Skin::Windows => CASCADIA_CODE_FONT,
        _ => JETBRAINS_MONO_FONT,
    }
}

/// All bundled font faces and their byte sizes (for budget tests).
pub fn bundled_faces() -> [(&'static str, usize); 10] {
    [
        ("Lato Semibold", SEMIBOLD_FONT.len()),
        ("Inter", INTER_FONT.len()),
        ("Inter SemiBold", INTER_SEMIBOLD_FONT.len()),
        ("Selawik", SELAWIK_FONT.len()),
        ("Selawik Semibold", SELAWIK_SEMIBOLD_FONT.len()),
        ("Adwaita Sans", ADWAITA_FONT.len()),
        ("Noto Sans", NOTO_FONT.len()),
        ("Noto Sans Bold", NOTO_BOLD_FONT.len()),
        ("JetBrains Mono", JETBRAINS_MONO_FONT.len()),
        ("Cascadia Code", CASCADIA_CODE_FONT.len()),
    ]
}

/// Font slots a user theme can override.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontSlot {
    Ui,
    UiSemibold,
    Mono,
    Serif,
    Terminal,
}

/// A resolved system font face read into memory off the frame.
#[derive(Clone)]
pub struct ResolvedFace {
    pub name: String,
    pub bytes: Vec<u8>,
    pub index: u32,
    pub fixed_pitch: bool,
}

/// Lists of resolved family names per font slot (the bundled face is always fallback).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontPlan {
    pub ui: Vec<String>,
    pub ui_semibold: Vec<String>,
    pub mono: Vec<String>,
    pub serif: Vec<String>,
    pub terminal: Vec<String>,
}

impl FontPlan {
    pub fn is_empty(&self) -> bool {
        self.ui.is_empty()
            && self.ui_semibold.is_empty()
            && self.mono.is_empty()
            && self.serif.is_empty()
            && self.terminal.is_empty()
    }
}

/// Looks up preloaded font bytes by family name and slot.
pub trait FontResolver {
    fn resolve(&self, reference: &str, slot: FontSlot) -> Option<ResolvedFace>;
}

/// Active Bevy font handles for the current skin and user theme.
#[derive(Resource, Clone, Default)]
pub struct UiFonts {
    pub ui: Handle<Font>,
    pub ui_semibold: Handle<Font>,
    /// Weight `FontRole::Semibold` text draws at. A variable face (the macOS SF) is one handle at every weight, so
    /// its semibold is the weight; a static semibold face keeps `FontWeight::NORMAL`.
    pub semibold_weight: FontWeight,
    pub mono: Handle<Font>,
    pub serif: Handle<Font>,
    pub terminal: Handle<Font>,
    pub icons: Handle<Font>,
}

/// The macOS system UI face, read at runtime. SF is Apple's licence, so it is not bundled: a missing or unreadable
/// file falls back to the bundled Inter.
fn macos_system_ui_bytes() -> Option<&'static [u8]> {
    #[cfg(target_os = "macos")]
    {
        static SF: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
        SF.get_or_init(|| std::fs::read("/System/Library/Fonts/SFNS.ttf").ok())
            .as_deref()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

impl UiFonts {
    /// Load bundled fonts for `skin` into `fonts` asset storage (100% cross-OS deterministic).
    pub fn load_bundled(fonts: &mut Assets<Font>, skin: Skin) -> Self {
        let try_load = |fonts: &mut Assets<Font>, bytes: &[u8]| -> Option<Handle<Font>> {
            Font::try_from_bytes(bytes.to_vec())
                .ok()
                .map(|f| fonts.add(f))
        };
        let load = |fonts: &mut Assets<Font>, bytes: &[u8]| -> Handle<Font> {
            try_load(fonts, bytes).unwrap_or_default()
        };
        let sf = if skin == Skin::MacOs {
            macos_system_ui_bytes().and_then(|b| try_load(fonts, b))
        } else {
            None
        };
        let (ui, ui_semibold, semibold_weight) = match sf {
            Some(sf) => (sf.clone(), sf, FontWeight::SEMIBOLD),
            None => (
                load(fonts, bundled_face(skin).1),
                load(fonts, bundled_semibold_bytes(skin)),
                FontWeight::NORMAL,
            ),
        };
        let mono = load(fonts, bundled_mono_bytes(skin));
        let icons_h = load(fonts, icons::FONT_BYTES);
        Self {
            ui: ui.clone(),
            ui_semibold,
            semibold_weight,
            mono: mono.clone(),
            serif: ui,
            terminal: mono,
            icons: icons_h,
        }
    }

    /// Load bundled fonts for `skin` with any resolved user-theme system overrides layered first.
    pub fn load_with_overrides(
        fonts: &mut Assets<Font>,
        skin: Skin,
        plan: &FontPlan,
        resolver: &dyn FontResolver,
    ) -> Self {
        let mut out = Self::load_bundled(fonts, skin);
        let try_override = |fonts: &mut Assets<Font>,
                            list: &[String],
                            slot: FontSlot,
                            target: &mut Handle<Font>|
         -> bool {
            for name in list {
                if let Some(face) = resolver.resolve(name, slot)
                    && let Ok(font) = Font::try_from_bytes(face.bytes)
                {
                    *target = fonts.add(font);
                    return true;
                }
            }
            false
        };
        try_override(fonts, &plan.ui, FontSlot::Ui, &mut out.ui);
        // A user's semibold face is a static face of its own, so it draws at its normal weight.
        if try_override(
            fonts,
            &plan.ui_semibold,
            FontSlot::UiSemibold,
            &mut out.ui_semibold,
        ) {
            out.semibold_weight = FontWeight::NORMAL;
        }
        try_override(fonts, &plan.mono, FontSlot::Mono, &mut out.mono);
        try_override(fonts, &plan.serif, FontSlot::Serif, &mut out.serif);
        try_override(fonts, &plan.terminal, FontSlot::Terminal, &mut out.terminal);
        out
    }

    pub fn for_role(&self, role: FontRole) -> Handle<Font> {
        match role {
            FontRole::Ui => self.ui.clone(),
            FontRole::Semibold => self.ui_semibold.clone(),
            FontRole::Mono => self.mono.clone(),
            FontRole::Serif => self.serif.clone(),
            FontRole::Terminal => self.terminal.clone(),
            FontRole::Icons => self.icons.clone(),
        }
    }
}

/// Tracks whether the application's primary window is currently the key/focused OS window.
/// On macOS, non-key windows dim sidebar/table selections to `selection_inactive`, dim primary
/// buttons to neutral bevels, and dim traffic lights to grey (matching native AppKit).
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiWindowActive(pub bool);

impl Default for UiWindowActive {
    fn default() -> Self {
        Self(true)
    }
}

/// Active theme resource driving all reactive native Bevy UI widgets.
#[derive(Resource, Clone, Debug)]
pub struct UiTheme {
    pub look: Look,
    pub knobs: LookKnobs,
    pub revision: u64,
}

impl Default for UiTheme {
    fn default() -> Self {
        let look = Look::resolve(
            &LookSettings::default(),
            &SystemPrefs::default(),
            &ThemeSet::default(),
            Skin::host(),
        );
        Self {
            knobs: LookKnobs {
                glass_base: look.tokens.macos_glass,
                ..LookKnobs::default()
            },
            look,
            revision: 1,
        }
    }
}

impl UiTheme {
    pub fn from_look(look: Look, knobs: LookKnobs) -> Self {
        Self {
            look,
            knobs,
            revision: 1,
        }
    }

    pub fn tokens(&self) -> &Tokens {
        &self.look.tokens
    }

    pub fn skin(&self) -> Skin {
        self.look.skin
    }

    pub fn reduced_motion(&self) -> bool {
        self.look.reduced_motion
    }

    pub fn scaled_px(&self, px: f32) -> f32 {
        (px * self.look.text_scale).round()
    }

    pub fn font_size(&self, role: TextSizeRole) -> f32 {
        let t = &self.look.tokens;
        let base = if t.is_macos_family() {
            match role {
                TextSizeRole::Micro => type_scale::macos::MICRO,
                TextSizeRole::Caption => type_scale::macos::CAPTION,
                TextSizeRole::Body => type_scale::macos::BODY,
                TextSizeRole::Title => type_scale::macos::TITLE,
                TextSizeRole::Heading => type_scale::macos::HEADING,
                TextSizeRole::Display => type_scale::macos::DISPLAY,
                TextSizeRole::Fixed(px) => return px,
            }
        } else if t.gnome_flat {
            match role {
                TextSizeRole::Micro => 12.0_f32,
                TextSizeRole::Caption => 13.5_f32,
                TextSizeRole::Body => 15.0_f32,
                TextSizeRole::Title => 15.0_f32,
                TextSizeRole::Heading => 20.0_f32,
                TextSizeRole::Display => 26.0_f32,
                TextSizeRole::Fixed(px) => return px,
            }
        } else if t.windows_fluent {
            match role {
                TextSizeRole::Micro => 11.0_f32,
                TextSizeRole::Caption => 12.0_f32,
                TextSizeRole::Body => 14.0_f32,
                TextSizeRole::Title => 16.0_f32,
                TextSizeRole::Heading => 20.0_f32,
                TextSizeRole::Display => 28.0_f32,
                TextSizeRole::Fixed(px) => return px,
            }
        } else if t.kde_flat {
            match role {
                TextSizeRole::Micro => 11.0_f32,
                TextSizeRole::Caption => 12.0_f32,
                TextSizeRole::Body => 13.0_f32,
                TextSizeRole::Title => 14.0_f32,
                TextSizeRole::Heading => 18.0_f32,
                TextSizeRole::Display => 24.0_f32,
                TextSizeRole::Fixed(px) => return px,
            }
        } else {
            match role {
                TextSizeRole::Micro => type_scale::MICRO,
                TextSizeRole::Caption => type_scale::CAPTION,
                TextSizeRole::Body => type_scale::BODY,
                TextSizeRole::Title => type_scale::TITLE,
                TextSizeRole::Heading => type_scale::HEADING,
                TextSizeRole::Display => type_scale::DISPLAY,
                TextSizeRole::Fixed(px) => return px,
            }
        };
        self.scaled_px(base)
    }

    pub fn color(&self, role: TokenColor) -> Color {
        resolve_color(&self.look.tokens, role)
    }

    pub fn radius(&self, kind: RadiusKind) -> BorderRadius {
        let t = &self.look.tokens;
        let r = match kind {
            RadiusKind::None => 0.0_f32,
            RadiusKind::Control => t.r_control,
            RadiusKind::Card => t.r_card,
            RadiusKind::Panel => t.r_panel,
            RadiusKind::Pill => 999.0_f32,
            RadiusKind::Fixed(v) => v,
        };
        BorderRadius::all(Val::Px(r))
    }

    /// Update the active look and bump revision if anything changed.
    pub fn apply(&mut self, look: Look, knobs: LookKnobs) -> bool {
        if self.look != look || self.knobs != knobs {
            self.look = look;
            self.knobs = knobs;
            self.revision = self.revision.wrapping_add(1);
            true
        } else {
            false
        }
    }
}

// ---- colour & surface utilities ----------------------------------------------------------------

/// Convert an sRGB `[u8; 3]` token to a Bevy [`Color`].
#[inline]
pub fn rgb(c: Rgb) -> Color {
    Color::srgb_u8(c[0], c[1], c[2])
}

/// Convert an sRGBA `[u8; 4]` token to a Bevy [`Color`].
#[inline]
pub fn rgba(c: Rgba) -> Color {
    Color::srgba_u8(c[0], c[1], c[2], c[3])
}

/// Linearly blend two `[u8; 3]` colours (`t = 0` -> `a`, `t = 1` -> `b`).
#[inline]
pub fn lerp_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0_f32, 1.0_f32);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])]
}

/// Relative luminance per WCAG 2.1.
pub fn relative_luminance(c: Rgb) -> f32 {
    let chan = |v: u8| {
        let s = v as f32 / 255.0_f32;
        if s <= 0.03928_f32 {
            s / 12.92_f32
        } else {
            ((s + 0.055_f32) / 1.055_f32).powf(2.4_f32)
        }
    };
    0.2126_f32 * chan(c[0]) + 0.7152_f32 * chan(c[1]) + 0.0722_f32 * chan(c[2])
}

/// WCAG contrast ratio between two sRGB colours (1.0 to 21.0).
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05_f32) / (lo + 0.05_f32)
}

/// Choose white or black ink with higher contrast on `bg`.
pub fn ink_on(bg: Rgb) -> Rgb {
    let white = [255, 255, 255];
    let black = [0, 0, 0];
    if contrast_ratio(white, bg) >= contrast_ratio(black, bg) {
        white
    } else {
        black
    }
}

/// True when the skin floats panels on a recessed darker ground (macOS family).
pub fn surface_floats(t: &Tokens) -> bool {
    t.is_macos_family()
}

/// Window ground colour: darker than panels on macOS so floating panels stand clear.
pub fn ground_rgb(t: &Tokens) -> Rgb {
    if t.macos_glass {
        match t.scheme {
            Scheme::Dark => lerp_rgb(t.app_bg, [0, 0, 0], 0.28_f32),
            Scheme::Light => lerp_rgb(t.app_bg, [0, 0, 0], 0.035_f32),
        }
    } else {
        t.app_bg
    }
}

pub fn ground_color(t: &Tokens) -> Color {
    rgb(ground_rgb(t))
}

/// Capsule fill for toolbar pills and round controls.
pub fn capsule_fill_rgb(t: &Tokens) -> Rgb {
    if t.macos_flat {
        t.card
    } else {
        lerp_rgb(t.card, t.text, 0.05_f32)
    }
}

/// Subtle glass/OS rim stroke colour (restrained hairlines instead of harsh boxes).
pub fn rim_color(t: &Tokens) -> Color {
    if t.glass_material || t.is_macos_family() {
        match t.scheme {
            Scheme::Dark => Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.11_f32),
            Scheme::Light => Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.09_f32),
        }
    } else if t.windows_fluent {
        match t.scheme {
            Scheme::Dark => Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.07_f32),
            Scheme::Light => Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.08_f32),
        }
    } else {
        rgb(t.line)
    }
}

// Native UI source-over compositing; no desktop sampling. Use separate fill
// and edge gradients so the tint remains translucent even at the top.
const GLASS_ALPHA: f32 = 0.96;
const GLASS_LIGHT: f32 = 0.06;

pub(crate) fn glass_fill(t: &Tokens, base: Rgb) -> Color {
    rgb(base).with_alpha(if t.macos_glass { GLASS_ALPHA } else { 1.0 })
}

fn top_to_bottom(top: Color, bottom: Color, end: f32) -> LinearGradient {
    LinearGradient::new(
        LinearGradient::TO_BOTTOM,
        vec![
            ColorStop::new(top, Val::Percent(0.0)),
            ColorStop::new(bottom, Val::Percent(end)),
        ],
    )
}

pub(crate) fn glass_highlight(t: &Tokens) -> BackgroundGradient {
    if !t.macos_glass {
        return BackgroundGradient::default();
    }
    let light = match t.scheme {
        Scheme::Dark => rgb([117, 123, 136]),
        Scheme::Light => Color::WHITE,
    };
    top_to_bottom(light.with_alpha(GLASS_LIGHT), light.with_alpha(0.0), 56.0).into()
}

pub(crate) fn glass_rim(t: &Tokens) -> BorderGradient {
    if !t.macos_glass {
        return BorderGradient::default();
    }
    let (top, bottom) = match t.scheme {
        Scheme::Dark => (0.26, Color::WHITE.with_alpha(0.04)),
        Scheme::Light => (0.62, Color::BLACK.with_alpha(0.11)),
    };
    top_to_bottom(Color::WHITE.with_alpha(top), bottom, 100.0).into()
}

/// Standard panel elevation shadow for floating surfaces and popovers.
pub fn panel_shadow(t: &Tokens, elevation: f32) -> BoxShadow {
    let alpha = match t.scheme {
        Scheme::Dark => (0.38_f32 * elevation).min(0.68_f32),
        Scheme::Light => (0.13_f32 * elevation).min(0.28_f32),
    };
    if t.macos_glass {
        // Liquid Glass lifts with a wider, fainter shadow than an opaque panel.
        let alpha = match t.scheme {
            Scheme::Dark => (0.22_f32 * elevation).min(0.36_f32),
            Scheme::Light => (0.10_f32 * elevation).min(0.18_f32),
        };
        return BoxShadow(vec![ShadowStyle {
            color: Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, alpha),
            x_offset: Val::Px(0.0_f32),
            y_offset: Val::Px(6.0_f32 * elevation),
            spread_radius: Val::Px(0.0_f32),
            blur_radius: Val::Px(24.0_f32 * elevation),
        }]);
    }
    BoxShadow(vec![ShadowStyle {
        color: Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, alpha),
        x_offset: Val::Px(0.0_f32),
        y_offset: Val::Px(5.0_f32 * elevation),
        spread_radius: Val::Px(0.0_f32),
        blur_radius: Val::Px(18.0_f32 * elevation),
    }])
}

// ---- semantic role enums & reactive components -------------------------------------------------

/// Semantic colour roles resolved against [`Tokens`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenColor {
    Transparent,
    Ground,
    AppBg,
    Panel,
    Card,
    Capsule,
    Input,
    Segment,
    Hover,
    Selection,
    CodeBg,
    TerminalBg,
    Line,
    Border,
    Rim,
    Text,
    TextDim,
    TextTertiary,
    CodeText,
    TerminalText,
    Accent,
    OnAccent,
    Danger,
    OnDanger,
    Done,
    Working,
    Idle,
    Custom(Rgb),
}

pub fn resolve_color(t: &Tokens, role: TokenColor) -> Color {
    match role {
        TokenColor::Transparent => Color::NONE,
        TokenColor::Ground => ground_color(t),
        TokenColor::AppBg => rgb(t.app_bg),
        TokenColor::Panel => rgb(t.panel_top),
        TokenColor::Card => rgb(t.card),
        TokenColor::Capsule => rgb(capsule_fill_rgb(t)),
        TokenColor::Input => rgb(t.input),
        TokenColor::Segment => rgb(t.segment),
        TokenColor::Hover => rgb(t.hover),
        TokenColor::Selection => rgb(t.selection),
        TokenColor::CodeBg => rgb(t.code_bg),
        TokenColor::TerminalBg => rgb(t.terminal),
        TokenColor::Line => rgb(t.line),
        TokenColor::Border => rgb(t.border),
        TokenColor::Rim => rim_color(t),
        TokenColor::Text => rgb(t.text),
        TokenColor::TextDim => rgb(t.text_dim),
        TokenColor::TextTertiary => rgb(t.text_tertiary),
        TokenColor::CodeText => rgb(t.code_text),
        TokenColor::TerminalText => rgb(t.terminal_text),
        TokenColor::Accent => rgb(t.accent),
        TokenColor::OnAccent => rgb(t.on_accent),
        TokenColor::Danger => rgb(t.blocked),
        TokenColor::OnDanger => rgb(t.on_danger),
        TokenColor::Done => rgb(t.done),
        TokenColor::Working => rgb(t.working),
        TokenColor::Idle => rgb(t.idle),
        TokenColor::Custom(c) => rgb(c),
    }
}

/// Semantic typography size steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextSizeRole {
    Micro,
    Caption,
    Body,
    Title,
    Heading,
    Display,
    Fixed(f32),
}

/// Semantic font family slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FontRole {
    #[default]
    Ui,
    Semibold,
    Mono,
    Serif,
    Terminal,
    Icons,
}

/// Semantic corner radius roles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RadiusKind {
    None,
    Control,
    Card,
    Panel,
    Pill,
    Fixed(f32),
}

/// Surface separation styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SurfaceKind {
    Ground,
    Panel,
    FloatingPanel,
    Sidebar,
    Card,
    Capsule,
    Popover,
    Code,
    Well,
}

/// Reactive background colour driven by [`UiTheme`].
#[derive(Component, Clone, Copy, Debug)]
pub struct BgRole(pub TokenColor);

/// Reactive border colour driven by [`UiTheme`].
#[derive(Component, Clone, Copy, Debug)]
pub struct BorderRole(pub TokenColor);

/// Reactive text colour, size, and font family driven by [`UiTheme`] + [`UiFonts`].
#[derive(Component, Clone, Copy, Debug)]
pub struct TextRole {
    pub color: TokenColor,
    pub size: TextSizeRole,
    pub font: FontRole,
}

impl TextRole {
    pub const fn body() -> Self {
        Self {
            color: TokenColor::Text,
            size: TextSizeRole::Body,
            font: FontRole::Ui,
        }
    }

    pub const fn muted() -> Self {
        Self {
            color: TokenColor::TextDim,
            size: TextSizeRole::Caption,
            font: FontRole::Ui,
        }
    }

    pub const fn heading() -> Self {
        Self {
            color: TokenColor::Text,
            size: TextSizeRole::Heading,
            font: FontRole::Semibold,
        }
    }

    pub const fn title() -> Self {
        Self {
            color: TokenColor::Text,
            size: TextSizeRole::Title,
            font: FontRole::Semibold,
        }
    }

    pub const fn semibold() -> Self {
        Self {
            color: TokenColor::Text,
            size: TextSizeRole::Body,
            font: FontRole::Semibold,
        }
    }

    pub const fn caption() -> Self {
        Self {
            color: TokenColor::TextDim,
            size: TextSizeRole::Caption,
            font: FontRole::Ui,
        }
    }

    pub const fn micro() -> Self {
        Self {
            color: TokenColor::TextDim,
            size: TextSizeRole::Micro,
            font: FontRole::Semibold,
        }
    }

    pub const fn mono() -> Self {
        Self {
            color: TokenColor::CodeText,
            size: TextSizeRole::Caption,
            font: FontRole::Mono,
        }
    }

    pub const fn with_color(mut self, color: TokenColor) -> Self {
        self.color = color;
        self
    }

    pub const fn with_size(mut self, size: TextSizeRole) -> Self {
        self.size = size;
        self
    }

    pub const fn with_font(mut self, font: FontRole) -> Self {
        self.font = font;
        self
    }
}

/// Reactive corner radius driven by [`UiTheme`].
#[derive(Component, Clone, Copy, Debug)]
pub struct RadiusRole(pub RadiusKind);

/// Reactive surface styling component (fill + border + radius + optional elevation shadow).
#[derive(Component, Clone, Copy, Debug)]
pub struct SurfaceStyle(pub SurfaceKind);

/// Helper bundle for a styled text node that tracks theme, font, and text scale live.
pub fn styled_text(content: impl Into<String>, role: TextRole) -> impl Bundle {
    (
        Text::new(content.into()),
        TextFont::default(),
        TextColor::WHITE,
        role,
    )
}

/// Helper bundle for a themed surface container.
pub fn surface_node(kind: SurfaceKind, node: Node) -> impl Bundle {
    (
        node,
        BackgroundColor::default(),
        BorderColor::default(),
        BoxShadow::default(),
        BackgroundGradient::default(),
        BorderGradient::default(),
        SurfaceStyle(kind),
    )
}

/// Internal system set for [`ThemePlugin`] `PostUpdate` role syncing so downstream systems
/// (e.g. `status_strip`) that override `TextColor` run deterministically after `sync_text_roles`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ThemeSyncSet;

/// Plugin registering reactive theme/font/surface synchronization systems.
pub struct ThemePlugin;

impl Plugin for ThemePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiTheme>()
            .init_resource::<UiFonts>()
            .init_resource::<UiWindowActive>()
            .add_systems(PreStartup, init_bundled_fonts)
            .add_systems(
                PostUpdate,
                (
                    sync_bg_roles,
                    sync_border_roles,
                    sync_text_roles,
                    sync_radius_roles,
                    sync_surface_styles,
                )
                    .in_set(ThemeSyncSet)
                    .in_set(crate::UiStyleSet),
            );
    }
}

fn init_bundled_fonts(
    theme: Res<UiTheme>,
    mut ui_fonts: ResMut<UiFonts>,
    fonts: Option<ResMut<Assets<Font>>>,
) {
    if ui_fonts.ui == Handle::default()
        && let Some(mut fonts) = fonts
    {
        *ui_fonts = UiFonts::load_bundled(&mut fonts, theme.skin());
    }
}

fn sync_bg_roles(theme: Res<UiTheme>, mut q: Query<(Ref<BgRole>, &mut BackgroundColor)>) {
    let theme_changed = theme.is_changed();
    for (role, mut bg) in &mut q {
        if theme_changed || role.is_changed() {
            bg.0 = theme.color(role.0);
        }
    }
}

fn sync_border_roles(theme: Res<UiTheme>, mut q: Query<(Ref<BorderRole>, &mut BorderColor)>) {
    let theme_changed = theme.is_changed();
    for (role, mut border) in &mut q {
        if theme_changed || role.is_changed() {
            *border = BorderColor::all(theme.color(role.0));
        }
    }
}

fn sync_text_roles(
    theme: Res<UiTheme>,
    fonts: Res<UiFonts>,
    mut q: Query<(Ref<TextRole>, &mut TextFont, &mut TextColor)>,
) {
    let dirty = theme.is_changed() || fonts.is_changed();
    for (role, mut tf, mut tc) in &mut q {
        if dirty || role.is_changed() {
            tc.0 = theme.color(role.color);
            tf.font_size = theme.font_size(role.size);
            let h = fonts.for_role(role.font);
            if h != Handle::default() {
                tf.font = h;
            }
            let weight = if role.font == FontRole::Semibold {
                fonts.semibold_weight
            } else {
                FontWeight::NORMAL
            };
            if tf.weight != weight {
                tf.weight = weight;
            }
        }
    }
}

fn sync_radius_roles(theme: Res<UiTheme>, mut q: Query<(Ref<RadiusRole>, &mut Node)>) {
    let theme_changed = theme.is_changed();
    for (role, mut node) in &mut q {
        if theme_changed || role.is_changed() {
            node.border_radius = theme.radius(role.0);
        }
    }
}

type SurfaceQueryItem<'a> = (
    Ref<'a, SurfaceStyle>,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut Node,
    Option<&'a mut BoxShadow>,
    Option<&'a mut BackgroundGradient>,
    Option<&'a mut BorderGradient>,
);

fn sync_surface_styles(theme: Res<UiTheme>, mut q: Query<SurfaceQueryItem<'_>>) {
    let theme_changed = theme.is_changed();
    let t = theme.tokens();
    for (style, mut bg, mut border, mut node, shadow, highlight, rim) in &mut q {
        if !theme_changed && !style.is_changed() {
            continue;
        }
        let glass_base = if t.macos_glass {
            match style.0 {
                SurfaceKind::Card | SurfaceKind::Popover => Some(t.card),
                SurfaceKind::Capsule => Some(capsule_fill_rgb(t)),
                SurfaceKind::FloatingPanel => Some(t.dune),
                _ => None,
            }
        } else {
            None
        };
        let directional = glass_base.is_some();
        if let Some(mut g) = highlight {
            *g = if directional {
                glass_highlight(t)
            } else {
                BackgroundGradient::default()
            };
        }
        match style.0 {
            SurfaceKind::Ground => {
                bg.0 = ground_color(t);
                *border = BorderColor::all(Color::NONE);
                if let Some(mut s) = shadow {
                    s.0.clear();
                }
            }
            SurfaceKind::Panel => {
                bg.0 = rgb(t.panel_top);
                *border = BorderColor::all(rgb(t.line));
                if let Some(mut s) = shadow {
                    s.0.clear();
                }
            }
            SurfaceKind::Sidebar if t.is_macos_family() => {
                // AppKit source list: a tinted ground with one hairline on its trailing edge, and no card border.
                bg.0 = rgb(t.dune);
                *border = BorderColor {
                    right: rgb(t.line),
                    ..BorderColor::DEFAULT
                };
                node.border = UiRect::right(Val::Px(1.0_f32));
                node.border_radius = BorderRadius::ZERO;
                if let Some(mut s) = shadow {
                    s.0.clear();
                }
            }
            SurfaceKind::Sidebar | SurfaceKind::FloatingPanel => {
                if surface_floats(t) {
                    bg.0 = rgb(t.panel_top);
                    *border = BorderColor::all(rim_color(t));
                    node.border = UiRect::all(Val::Px(1.0_f32));
                    node.border_radius = BorderRadius::all(Val::Px(12.0_f32));
                    if let Some(mut s) = shadow {
                        *s = panel_shadow(t, 0.65_f32);
                    }
                } else if t.windows_fluent {
                    // WinUI 3 NavigationView pane sits directly on the Mica base with no border or shadow.
                    bg.0 = rgb(t.app_bg);
                    *border = BorderColor::all(Color::NONE);
                    node.border = UiRect::ZERO;
                    node.border_radius = BorderRadius::all(Val::Px(0.0_f32));
                    if let Some(mut s) = shadow {
                        s.0.clear();
                    }
                } else {
                    // GNOME & KDE flat sidebar: dune fill with a single 1 px right separator.
                    bg.0 = rgb(t.dune);
                    *border = BorderColor::all(rgb(t.line));
                    node.border = UiRect::right(Val::Px(1.0_f32));
                    node.border_radius = BorderRadius::all(Val::Px(0.0_f32));
                    if let Some(mut s) = shadow {
                        s.0.clear();
                    }
                }
            }
            SurfaceKind::Card => {
                bg.0 = rgb(t.card);
                *border = BorderColor::all(if t.is_macos_family() && t.scheme == Scheme::Light {
                    Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.08_f32)
                } else {
                    rim_color(t)
                });
                let r = if t.gnome_flat {
                    12.0_f32
                } else if t.windows_fluent {
                    8.0_f32
                } else if t.kde_flat {
                    5.0_f32
                } else if t.is_macos_family() {
                    10.0_f32
                } else {
                    t.r_card
                };
                node.border_radius = BorderRadius::all(Val::Px(r));
                if let Some(mut s) = shadow {
                    *s = if t.macos_glass {
                        panel_shadow(t, 0.45_f32)
                    } else {
                        BoxShadow::default()
                    };
                }
            }
            SurfaceKind::Capsule => {
                if t.gnome_flat {
                    bg.0 = rgb(crate::controls::fg_wash(t, t.app_bg, 0.09_f32));
                    *border = BorderColor::all(Color::NONE);
                    node.border_radius = BorderRadius::all(Val::Px(9.0_f32));
                } else if t.windows_fluent {
                    bg.0 = rgb(t.input);
                    *border = BorderColor::all(rgb(crate::controls::windows_control_edge(t)));
                    node.border_radius = BorderRadius::all(Val::Px(4.0_f32));
                } else if t.kde_flat {
                    bg.0 = rgb(t.card);
                    *border = BorderColor::all(rgb(t.line));
                    node.border_radius = BorderRadius::all(Val::Px(5.0_f32));
                } else {
                    bg.0 = rgb(capsule_fill_rgb(t));
                    *border = BorderColor::all(rim_color(t));
                    node.border_radius = BorderRadius::all(Val::Px(999.0_f32));
                }
                if let Some(mut s) = shadow {
                    s.0.clear();
                }
            }
            SurfaceKind::Popover => {
                // A dark macOS menu sits almost on the window colour, so its fill is darker than
                // the card token, which reads as a lifted card once the display lifts it.
                bg.0 = if t.is_macos_family() && matches!(t.scheme, Scheme::Dark) {
                    Color::srgb_u8(0x24, 0x28, 0x2C)
                } else {
                    rgb(t.card)
                };
                *border = BorderColor::all(if t.is_macos_family() {
                    match t.scheme {
                        Scheme::Dark => Color::srgba(1.0_f32, 1.0_f32, 1.0_f32, 0.14_f32),
                        Scheme::Light => Color::srgba(0.0_f32, 0.0_f32, 0.0_f32, 0.12_f32),
                    }
                } else {
                    rim_color(t)
                });
                let r = if t.is_macos_family() {
                    t.r_panel
                } else if t.gnome_flat {
                    12.0_f32
                } else if t.windows_fluent {
                    8.0_f32
                } else if t.kde_flat {
                    6.0_f32
                } else {
                    t.r_panel.max(8.0_f32)
                };
                node.border_radius = BorderRadius::all(Val::Px(r));
                if let Some(mut s) = shadow {
                    // AppKit's dark menu casts almost no shadow over a near-window-coloured
                    // material, so a dark macOS popover lifts less than a light one.
                    *s = panel_shadow(
                        t,
                        match (t.is_macos_family(), t.scheme) {
                            (true, Scheme::Dark) => 0.6_f32,
                            (true, Scheme::Light) => 1.45_f32,
                            _ => 1.25_f32,
                        },
                    );
                }
            }
            SurfaceKind::Code => {
                bg.0 = rgb(t.code_bg);
                *border = BorderColor::all(rgb(t.border));
                node.border_radius = BorderRadius::all(Val::Px(t.r_control));
                if let Some(mut s) = shadow {
                    s.0.clear();
                }
            }
            SurfaceKind::Well => {
                bg.0 = rgb(t.input);
                *border = BorderColor::all(rgb(t.line));
                node.border_radius = BorderRadius::all(Val::Px(t.r_control));
                if let Some(mut s) = shadow {
                    s.0.clear();
                }
            }
        }
        if let Some(fill) = glass_base {
            bg.0 = glass_fill(t, fill);
        }
        if let Some(mut g) = rim {
            *g = if directional {
                *border = BorderColor::DEFAULT;
                node.border = UiRect::all(Val::Px(1.0));
                glass_rim(t)
            } else {
                BorderGradient::default()
            };
        }
    }
}

#[cfg(test)]
mod material_tests {
    use super::*;
    use bevy::ui::Gradient;
    use bevy_ui_core::tokens::{Theme, ThemeChoice};

    fn mac_theme(theme: Theme) -> UiTheme {
        let look = Look::resolve(
            &LookSettings {
                theme: ThemeChoice::Fixed(theme),
                follow_os_accent: false,
                ..default()
            },
            &SystemPrefs::default(),
            &ThemeSet::default(),
            Skin::MacOs,
        );
        UiTheme::from_look(look, LookKnobs::default())
    }

    #[test]
    fn appkit_surface_entities_switch_between_glass_and_solid_paint() {
        let mut app = App::new();
        app.insert_resource(mac_theme(Theme::LiquidGlassDark))
            .add_systems(Update, sync_surface_styles);
        let kinds = [
            SurfaceKind::Ground,
            SurfaceKind::Panel,
            SurfaceKind::Sidebar,
            SurfaceKind::FloatingPanel,
            SurfaceKind::Card,
            SurfaceKind::Capsule,
            SurfaceKind::Popover,
            SurfaceKind::Code,
            SurfaceKind::Well,
        ];
        let ids = kinds.map(|kind| {
            app.world_mut()
                .spawn(surface_node(kind, Node::default()))
                .id()
        });
        for theme in [
            Theme::LiquidGlassDark,
            Theme::Light,
            Theme::LiquidGlassLight,
            Theme::Dark,
        ] {
            app.insert_resource(mac_theme(theme));
            app.update();
            let w = app.world();
            let t = w.resource::<UiTheme>().tokens();
            for (kind, id) in kinds.into_iter().zip(ids) {
                let node = w.get::<Node>(id).unwrap();
                let bg = w.get::<BackgroundColor>(id).unwrap().0;
                let border = w.get::<BorderColor>(id).unwrap();
                let highlight = &w.get::<BackgroundGradient>(id).unwrap().0;
                let rim = &w.get::<BorderGradient>(id).unwrap().0;
                let shadow = &w.get::<BoxShadow>(id).unwrap().0;
                let lifted = matches!(
                    kind,
                    SurfaceKind::FloatingPanel | SurfaceKind::Card | SurfaceKind::Popover
                );
                if t.macos_glass && (lifted || kind == SurfaceKind::Capsule) {
                    assert_eq!(bg.alpha(), GLASS_ALPHA);
                    assert_eq!(*border, BorderColor::DEFAULT);
                    assert_eq!(node.border, UiRect::all(Val::Px(1.0)));
                    for (layers, end) in [(highlight, 56.0), (rim, 100.0)] {
                        let [Gradient::Linear(g)] = layers.as_slice() else {
                            panic!("one linear layer")
                        };
                        assert_eq!(g.angle, LinearGradient::TO_BOTTOM);
                        assert_eq!(g.stops[0].point, Val::Percent(0.0));
                        assert_eq!(g.stops[1].point, Val::Percent(end));
                        assert!(g.stops[0].color.alpha() > g.stops[1].color.alpha());
                    }
                } else {
                    assert_eq!(bg.alpha(), 1.0);
                    assert!(rim.is_empty() && highlight.is_empty());
                }
                match kind {
                    SurfaceKind::Ground => assert_eq!(bg, ground_color(t)),
                    SurfaceKind::Panel if t.macos_flat => assert_eq!(bg, rgb(t.app_bg)),
                    SurfaceKind::Sidebar => {
                        assert_eq!(bg, rgb(t.dune));
                        assert_eq!(node.border_radius, BorderRadius::ZERO);
                        assert_eq!(node.border, UiRect::right(Val::Px(1.0)));
                        assert_eq!(
                            *border,
                            BorderColor {
                                right: rgb(t.line),
                                ..BorderColor::DEFAULT
                            }
                        );
                        assert!(shadow.is_empty());
                    }
                    SurfaceKind::Card => {
                        assert_eq!(node.border_radius, BorderRadius::all(Val::Px(10.0)));
                        assert_eq!(shadow.is_empty(), t.macos_flat);
                    }
                    SurfaceKind::Popover => {
                        assert_eq!(node.border_radius, BorderRadius::all(Val::Px(11.0)))
                    }
                    _ => (),
                }
            }
        }
    }

    #[test]
    fn glass_elevation_is_wider_and_fainter_than_appkit_solid_elevation() {
        for (glass, solid, opacity) in [
            (Theme::LiquidGlassDark, Theme::Dark, 0.22),
            (Theme::LiquidGlassLight, Theme::Light, 0.10),
        ] {
            let g = panel_shadow(mac_theme(glass).tokens(), 1.0);
            let s = panel_shadow(mac_theme(solid).tokens(), 1.0);
            assert_eq!(g.0[0].blur_radius, Val::Px(24.0));
            assert_eq!(g.0[0].y_offset, Val::Px(6.0));
            assert_eq!(g.0[0].spread_radius, Val::Px(0.0));
            assert_eq!(g.0[0].color.alpha(), opacity);
            assert_eq!(s.0[0].blur_radius, Val::Px(18.0));
            assert!(g.0[0].color.alpha() < s.0[0].color.alpha());
        }
    }

    #[test]
    fn secondary_ink_reads_on_each_macos_surface_after_compositing() {
        fn ratio(fg: f32, bg: f32) -> f32 {
            (fg.max(bg) + 0.05) / (fg.min(bg) + 0.05)
        }
        for th in [
            Theme::Dark,
            Theme::Light,
            Theme::LiquidGlassDark,
            Theme::LiquidGlassLight,
        ] {
            let theme = mac_theme(th);
            let t = theme.tokens();
            let ground = ground_rgb(t);
            let cap = capsule_fill_rgb(t);
            let fg = relative_luminance(t.text_dim);
            for (name, base, layered) in [
                ("ground", ground, false),
                ("panel", t.panel_top, false),
                ("sidebar", t.dune, false),
                (
                    "floating",
                    if t.macos_glass { t.dune } else { t.panel_top },
                    true,
                ),
                ("card/sheet/popover", t.card, true),
                ("toolbar/status", cap, true),
                ("hovered toolbar", lerp_rgb(cap, t.text, 0.025), true),
                ("code", t.code_bg, false),
                ("well", t.input, false),
                ("hover", t.hover, false),
            ] {
                let base = relative_luminance(base);
                let mut bg = base;
                let mut lit = base;
                if t.macos_glass && layered {
                    // Compare both ends of the highlight on the two built-in UI grounds.
                    let ground = if t.scheme == Scheme::Dark {
                        t.panel_top
                    } else {
                        ground
                    };
                    bg = base * GLASS_ALPHA + relative_luminance(ground) * (1.0 - GLASS_ALPHA);
                    let light = if t.scheme == Scheme::Dark {
                        relative_luminance([117, 123, 136])
                    } else {
                        1.0
                    };
                    lit = bg * (1.0 - GLASS_LIGHT) + light * GLASS_LIGHT;
                }
                let r = ratio(fg, bg).min(ratio(fg, lit));
                println!("{th:?} {name}: {r:.2}");
                assert!(r >= 4.5, "{th:?} {name}: {r:.2}");
            }
        }
    }
}
