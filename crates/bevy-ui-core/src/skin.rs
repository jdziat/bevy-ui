//! The platform skin: a second axis next to the colour theme. A `Skin` says which OS the window should look like
//! (macOS, Windows, GNOME or KDE); `SkinMetrics` holds the sizes and styles that differ between them. Colour tokens do not
//! change with the skin. Surfaces are flat and solid: there is no gradient and no transparency field here.
//!
//! Pure: no IO, no UI crate. The kit and the chrome read `Skin::metrics()`; nothing draws from it yet.

use crate::keys::Platform;
use crate::tokens::{Rgb, Scheme};

/// Which OS the window looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Skin {
    MacOs,
    Windows,
    Gnome,
    Kde,
}

impl Skin {
    pub fn all() -> [Skin; 4] {
        [Skin::MacOs, Skin::Windows, Skin::Gnome, Skin::Kde]
    }

    /// The id stored in settings and given to `--skin`.
    pub fn id(self) -> &'static str {
        match self {
            Skin::MacOs => "macos",
            Skin::Windows => "windows",
            Skin::Gnome => "gnome",
            Skin::Kde => "kde",
        }
    }

    /// The name a person reads in Settings.
    pub fn label(self) -> &'static str {
        match self {
            Skin::MacOs => "macOS",
            Skin::Windows => "Windows",
            Skin::Gnome => "GNOME",
            Skin::Kde => "KDE Plasma",
        }
    }

    /// Read an id. Case and surrounding space do not matter; an unknown id is `None`.
    pub fn by_id(id: &str) -> Option<Skin> {
        let v = id.trim().to_ascii_lowercase();
        Skin::all().into_iter().find(|s| s.id() == v)
    }

    /// The skin of the OS this binary was built for: macOS and Windows have their own; on every other OS the desktop decides
    /// (`Skin::linux_desktop`): KDE Plasma gets KDE, anything else GNOME.
    pub fn host() -> Skin {
        if cfg!(target_os = "macos") {
            Skin::MacOs
        } else if cfg!(target_os = "windows") {
            Skin::Windows
        } else {
            let var = |k: &str| std::env::var(k).ok();
            Skin::linux_desktop(&DesktopEnv {
                override_desktop: var(DESKTOP_OVERRIDE_VAR),
                xdg_current_desktop: var("XDG_CURRENT_DESKTOP"),
                kde_full_session: var("KDE_FULL_SESSION"),
                desktop_session: var("DESKTOP_SESSION"),
            })
        }
    }

    /// The skin a Linux desktop gets, from injected values (pure; `host` reads the real environment, tests do not). In order:
    /// `BEVY_UI_DESKTOP` (rig override: `kde`, `gnome`, `windows` or `macos`, case and space ignored; anything else is skipped),
    /// then `XDG_CURRENT_DESKTOP` (a colon list, any entry equal to or containing `kde`, case-insensitive), then
    /// `KDE_FULL_SESSION=true`, then `DESKTOP_SESSION` containing `plasma`. A match is KDE, no match is GNOME.
    pub fn linux_desktop(env: &DesktopEnv) -> Skin {
        if let Some(skin) = env.override_desktop.as_deref().and_then(|v| {
            match v.trim().to_ascii_lowercase().as_str() {
                "kde" => Some(Skin::Kde),
                "gnome" => Some(Skin::Gnome),
                "windows" => Some(Skin::Windows),
                "macos" => Some(Skin::MacOs),
                _ => None,
            }
        }) {
            return skin;
        }
        let lower = |v: &Option<String>| v.as_deref().unwrap_or("").to_ascii_lowercase();
        let kde = lower(&env.xdg_current_desktop)
            .split(':')
            .any(|d| d.trim().contains("kde"))
            || lower(&env.kde_full_session).trim() == "true"
            || lower(&env.desktop_session).contains("plasma");
        if kde { Skin::Kde } else { Skin::Gnome }
    }

    pub fn metrics(self) -> SkinMetrics {
        let mut m = self.base_metrics();
        m.accent_light = skin_accent(self, Scheme::Light);
        m.accent_dark = skin_accent(self, Scheme::Dark);
        m
    }

    fn base_metrics(self) -> SkinMetrics {
        match self {
            Skin::MacOs => SkinMetrics {
                radius_control: 6.0,
                control_radius: 6.0,
                dialog_radius: 8.0,
                chip_radius: 6.0,
                radius_surface: 10.0,
                radius_window: 10.0,
                control_height: 22.0,
                control_height_large: 28.0,
                row_height: 24.0,
                pad_control_x: 10.0,
                pad_surface: 16.0,
                gap: 8.0,
                font_size_small: 11.0,
                font_size_base: 13.0,
                font_size_title: 15.0,
                font_family: &[
                    ".AppleSystemUIFont",
                    "SF Pro Text",
                    "Helvetica Neue",
                    "Lato",
                ],
                titlebar_height: 38.0,
                titlebar_button_side: TitlebarSide::Left,
                titlebar_button_style: TitlebarButtons::TrafficLights,
                titlebar_button_size: 12.0,
                title_font_size: 13.0,
                title_semibold: true,
                title_icon: 0.0,
                sidebar_style: SidebarStyle::Source,
                selection_style: SelectionStyle::RoundedFill,
                focus_ring_width: 3.0,
                scrollbar_width: 8.0,
                shortcut_platform: Platform::MacOs,
                focus_ring_gap: 1.0,
                focus_ring_alpha: 0.5,
                focus_ring_inner: 0.0,
                scrollbar_rest_width: 6.0,
                row_height_sidebar: 28.0,
                grid: 8.0,
                toolbar_item_height: 28.0,
                control_draw_height: 22.0,
                accent_light: None,
                accent_dark: None,
            },
            Skin::Windows => SkinMetrics {
                radius_control: 4.0,
                control_radius: 4.0,
                dialog_radius: 8.0,
                chip_radius: 4.0,
                radius_surface: 8.0,
                radius_window: 8.0,
                control_height: 32.0,
                control_height_large: 40.0,
                row_height: 32.0,
                pad_control_x: 12.0,
                pad_surface: 16.0,
                gap: 8.0,
                font_size_small: 12.0,
                font_size_base: 14.0,
                font_size_title: 20.0,
                font_family: &["Segoe UI Variable", "Segoe UI", "Lato"],
                titlebar_height: 32.0,
                titlebar_button_side: TitlebarSide::Right,
                titlebar_button_style: TitlebarButtons::Caption,
                titlebar_button_size: 46.0,
                title_font_size: 12.0,
                title_semibold: false,
                title_icon: 16.0,
                sidebar_style: SidebarStyle::Pane,
                selection_style: SelectionStyle::AccentBar,
                focus_ring_width: 2.0,
                scrollbar_width: 12.0,
                shortcut_platform: Platform::Other,
                focus_ring_gap: 0.0,
                focus_ring_alpha: 1.0,
                focus_ring_inner: 2.0,
                scrollbar_rest_width: 6.0,
                row_height_sidebar: 32.0,
                grid: 8.0,
                toolbar_item_height: 32.0,
                control_draw_height: 32.0,
                accent_light: None,
                accent_dark: None,
            },
            Skin::Gnome => SkinMetrics {
                radius_control: 8.0,
                control_radius: 8.0,
                dialog_radius: 12.0,
                chip_radius: 8.0,
                radius_surface: 12.0,
                radius_window: 14.0,
                control_height: 34.0,
                control_height_large: 42.0,
                row_height: 36.0,
                pad_control_x: 14.0,
                pad_surface: 18.0,
                gap: 12.0,
                font_size_small: 13.0,
                font_size_base: 15.0,
                font_size_title: 20.0,
                font_family: &["Cantarell", "Adwaita Sans", "Lato"],
                titlebar_height: 46.0,
                titlebar_button_side: TitlebarSide::Right,
                titlebar_button_style: TitlebarButtons::Round,
                titlebar_button_size: 24.0,
                title_font_size: 14.0,
                title_semibold: true,
                title_icon: 0.0,
                sidebar_style: SidebarStyle::Flat,
                selection_style: SelectionStyle::RoundedFill,
                focus_ring_width: 2.0,
                scrollbar_width: 8.0,
                shortcut_platform: Platform::Other,
                focus_ring_gap: -2.0,
                focus_ring_alpha: 1.0,
                focus_ring_inner: 0.0,
                scrollbar_rest_width: 8.0,
                // The N1 numbers for GNOME (36 and 34) moved the sidebar and every control; only macOS takes N1's density now, so
                // GNOME keeps the pre-N1 32 px one-line row, toolbar item and drawn control.
                row_height_sidebar: 32.0,
                grid: 6.0,
                toolbar_item_height: 32.0,
                control_draw_height: 32.0,
                accent_light: None,
                accent_dark: None,
            },
            Skin::Kde => SkinMetrics {
                radius_control: 8.0,
                control_radius: 8.0,
                dialog_radius: 12.0,
                chip_radius: 8.0,
                radius_surface: 12.0,
                radius_window: 14.0,
                control_height: 34.0,
                control_height_large: 42.0,
                row_height: 36.0,
                pad_control_x: 14.0,
                pad_surface: 18.0,
                gap: 12.0,
                font_size_small: 13.0,
                font_size_base: 15.0,
                font_size_title: 20.0,
                font_family: &["Cantarell", "Adwaita Sans", "Lato"],
                titlebar_height: 46.0,
                titlebar_button_side: TitlebarSide::Right,
                titlebar_button_style: TitlebarButtons::Breeze,
                titlebar_button_size: 24.0,
                title_font_size: 14.0,
                title_semibold: true,
                title_icon: 0.0,
                sidebar_style: SidebarStyle::Flat,
                selection_style: SelectionStyle::RoundedFill,
                focus_ring_width: 2.0,
                scrollbar_width: 8.0,
                shortcut_platform: Platform::Other,
                focus_ring_gap: -2.0,
                focus_ring_alpha: 1.0,
                focus_ring_inner: 0.0,
                scrollbar_rest_width: 8.0,
                // KDE starts as a copy of the GNOME set (G4 U0). The N1 numbers for GNOME (36 and 34) moved the sidebar and every control; only macOS takes N1's density now, so
                // GNOME keeps the pre-N1 32 px one-line row, toolbar item and drawn control.
                row_height_sidebar: 32.0,
                grid: 6.0,
                toolbar_item_height: 32.0,
                control_draw_height: 32.0,
                accent_light: None,
                accent_dark: None,
            },
        }
    }
}

/// The environment values `Skin::linux_desktop` reads, passed in so the rule is a pure function.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopEnv {
    /// `BEVY_UI_DESKTOP`.
    pub override_desktop: Option<String>,
    /// `XDG_CURRENT_DESKTOP`.
    pub xdg_current_desktop: Option<String>,
    /// `KDE_FULL_SESSION`.
    pub kde_full_session: Option<String>,
    /// `DESKTOP_SESSION`.
    pub desktop_session: Option<String>,
}

/// The rig override of the host desktop. Read in `Skin::host` and nowhere else.
pub const DESKTOP_OVERRIDE_VAR: &str = "BEVY_UI_DESKTOP";

/// What a person chose: follow the host OS, or one skin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkinChoice {
    Auto,
    Fixed(Skin),
}

impl SkinChoice {
    /// Read a saved choice. Anything unknown reads as `Auto`, so a bad value cannot break startup.
    pub fn parse(s: &str) -> SkinChoice {
        match Skin::by_id(s) {
            Some(skin) => SkinChoice::Fixed(skin),
            None => SkinChoice::Auto,
        }
    }

    /// The id stored in settings.
    pub fn id(self) -> &'static str {
        match self {
            SkinChoice::Auto => "auto",
            SkinChoice::Fixed(s) => s.id(),
        }
    }

    /// The skin to draw, given the host's skin.
    pub fn resolve(self, host: Skin) -> Skin {
        match self {
            SkinChoice::Auto => host,
            SkinChoice::Fixed(s) => s,
        }
    }
}

/// Which side of the titlebar the window buttons sit on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitlebarSide {
    Left,
    Right,
}

/// How the window buttons look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitlebarButtons {
    /// Three round dots (close, minimise, zoom).
    TrafficLights,
    /// Wide flat rectangles with a glyph (minimise, maximise, close).
    Caption,
    /// Small round buttons with a glyph.
    Round,
    /// The KDE Breeze caption glyphs. Until G4 unit U4 it is drawn exactly as `Round`.
    Breeze,
}

/// How the sidebar is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarStyle {
    /// A source list: a solid muted column with grouped rows.
    Source,
    /// A navigation pane: a solid column with a thin edge.
    Pane,
    /// A flat column the colour of the window, split by one line.
    Flat,
}

/// How the selected row is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionStyle {
    /// A solid rounded fill.
    RoundedFill,
    /// A solid fill with a short accent pill on its leading edge (`accent_pill`).
    AccentBar,
}

impl SkinMetrics {
    /// True for the macOS metric set (the traffic lights are its mark).
    pub fn is_macos(&self) -> bool {
        self.titlebar_button_style == TitlebarButtons::TrafficLights
    }

    /// True for the GNOME metric set (round window buttons are its mark).
    pub fn is_gnome(&self) -> bool {
        self.titlebar_button_style == TitlebarButtons::Round
    }

    /// True for the KDE metric set (the Breeze caption buttons are its mark).
    pub fn is_kde(&self) -> bool {
        self.titlebar_button_style == TitlebarButtons::Breeze
    }

    /// True for the Windows metric set (the caption buttons are its mark).
    pub fn is_windows(&self) -> bool {
        self.titlebar_button_style == TitlebarButtons::Caption
    }

    /// The Windows metrics in the Dark and Light themes (`Tokens::windows_fluent`, spec `g3-windows.md` 2.2, 2.4, 2.6, 3.1, 4.2, 5.2):
    /// 36 px rows (the sidebar row too), a 40 px command bar item, `grid` 8, body 14, secondary 12 and a title of 20 (the
    /// subtitle; the kit's type scale gives the pair 14 for the strong body, 20 and 28, `TypeSizes::of_windows_fluent`), and the focus ring of 2.6: 2 px at full alpha, flush against the
    /// control (gap 0) with a 1 px line of the opposite colour inside it (`focus_ring_inner` 1; it was 2). The 2 px resting scroll
    /// thumb (2.5) is U9's. Controls 32 and 40, radii 4 and 8 and the 32 px caption row are the Windows set already. Every other set
    /// is returned as it is.
    pub fn windows_fluent(self) -> SkinMetrics {
        if !self.is_windows() {
            return self;
        }
        SkinMetrics {
            row_height: 36.0,
            row_height_sidebar: 36.0,
            toolbar_item_height: 40.0,
            grid: 8.0,
            font_size_small: 12.0,
            font_size_base: 14.0,
            font_size_title: 20.0,
            title_font_size: 12.0,
            focus_ring_width: 2.0,
            focus_ring_gap: 0.0,
            focus_ring_alpha: 1.0,
            focus_ring_inner: 1.0,
            ..self
        }
    }

    /// The KDE metrics in the Dark and Light themes (`Tokens::kde_flat`, spec `g4-kde.md` 2.3, 2.4, 3.1, 6, 6.4): radii 5 (control,
    /// chip, card), dialog and window 6, a 30 px control drawn at 30 (large 38), a 28 px sidebar row, `grid` 6, body and title 13,
    /// secondary 12 and the title bar text 13, and a 2 px focus ring at full alpha (alpha 255) drawn 2 px inside the edge. The caption
    /// row, toolbar, sidebar width (U4, U5), the scroll bar (U7) and the 8 px content padding keep the shared KDE set until their
    /// units. Every other set is returned as it is.
    pub fn kde_flat(self) -> SkinMetrics {
        if !self.is_kde() {
            return self;
        }
        SkinMetrics {
            radius_control: 5.0,
            control_radius: 5.0,
            chip_radius: 5.0,
            radius_surface: 5.0,
            dialog_radius: 6.0,
            radius_window: 6.0,
            control_height: 30.0,
            control_height_large: 38.0,
            control_draw_height: 30.0,
            row_height_sidebar: 28.0,
            pad_control_x: 10.0,
            grid: 6.0,
            font_size_small: 12.0,
            font_size_base: 13.0,
            font_size_title: 13.0,
            title_font_size: 13.0,
            focus_ring_width: 2.0,
            focus_ring_gap: -2.0,
            focus_ring_alpha: 1.0,
            ..self
        }
    }

    /// The GNOME metrics in the Dark and Light themes (`Tokens::gnome_flat`, spec `g2-gnome.md` 2.3, 2.4, 2.5, 3.1, 3.2, 6): window
    /// radius 12, control radius 6, a 34 px control drawn at 34, a 34 px sidebar row, `grid` 8, body 15, secondary 14 and title 15
    /// (the title bar text 15) and a 2 px focus ring at full alpha. The 3 px resting scroll thumb (6.5) was U7's; the user-theme bound for
    /// `scrollbar_rest_width` is now 3 to 16 (it was 4 to 16). Every other set is returned as it is.
    pub fn gnome_flat(self) -> SkinMetrics {
        if !self.is_gnome() {
            return self;
        }
        SkinMetrics {
            radius_control: 6.0,
            control_radius: 6.0,
            chip_radius: 6.0,
            radius_window: 12.0,
            control_height: 34.0,
            control_height_large: 42.0,
            control_draw_height: 34.0,
            row_height_sidebar: 34.0,
            grid: 8.0,
            font_size_small: 14.0,
            font_size_base: 15.0,
            font_size_title: 15.0,
            title_font_size: 15.0,
            focus_ring_width: 2.0,
            focus_ring_alpha: 1.0,
            ..self
        }
    }

    /// The macOS metrics in a Liquid Glass theme (`Tokens::macos_glass`, spec `g1-macos-glass.md` 2.3, 2.4, 2.5, 3.3): sheet radius
    /// 20, card 10, control 6 (a 22 px control), title 13 semibold, body 13, secondary text 11 and a 28 px sidebar row. Every other set is returned as it is.
    pub fn macos_glass(self) -> SkinMetrics {
        self.macos_family()
    }

    /// The macOS metrics of the whole family (`Tokens::is_macos_family`: the Liquid Glass look and the solid flat look of
    /// `g5-macos.md`, which has the same geometry): the values `macos_glass` has always returned.
    pub fn macos_family(self) -> SkinMetrics {
        if !self.is_macos() {
            return self;
        }
        // Room to breathe: a polished AppKit app (Prowl, Xcode, Notes) draws a control 28 px tall with 16 px of air each side of its
        // label, rows 32 px high, and 12 px between neighbouring controls. The 22 px control of the system's compact density reads
        // cramped on a modern display, so the family uses the roomy one.
        SkinMetrics {
            dialog_radius: 20.0,
            radius_surface: 12.0,
            control_radius: 8.0,
            radius_control: 8.0,
            chip_radius: 8.0,
            control_height: 28.0,
            control_height_large: 34.0,
            control_draw_height: 28.0,
            row_height: 32.0,
            row_height_sidebar: 32.0,
            pad_control_x: 16.0,
            pad_surface: 20.0,
            gap: 12.0,
            font_size_small: 11.0,
            font_size_base: 13.0,
            font_size_title: 13.0,
            title_font_size: 13.0,
            title_semibold: true,
            ..self
        }
    }
}

/// The Windows system accent: the Fluent blue the OS gives a light window and a dark one. The Windows skin marks the selected row
/// and the focused field with it, whatever the theme's own accent is.
pub fn windows_accent(scheme: Scheme) -> Rgb {
    match scheme {
        Scheme::Light => [0x00, 0x67, 0xC0],
        Scheme::Dark => [0x60, 0xCD, 0xFF],
    }
}

/// The accent a skin marks its own controls with, where the OS has one that is not the theme's: the Fluent blue for Windows
/// (`windows_accent`) and the libadwaita blue #1C71D8 for GNOME. macOS keeps the theme's accent (`None`). The window's toolbar
/// fills its selected segment with it; the High contrast theme ignores it.
pub fn skin_accent(skin: Skin, scheme: Scheme) -> Option<Rgb> {
    match skin {
        Skin::MacOs => None,
        Skin::Windows => Some(windows_accent(scheme)),
        Skin::Gnome => Some(GNOME_ACCENT),
        // The Breeze highlight blue, in both schemes (spec `g4-kde.md` 1.8). As a graphic on a light surface it is 2.4:1, so the
        // ring and the toggle edge take `button::accent_mark`, a darker step of it.
        Skin::Kde => Some(KDE_ACCENT),
    }
}

/// The Breeze highlight blue #3DAEE9 (spec `g4-kde.md` 1.8), the same in Dark and Light: the KDE skin's accent.
pub const KDE_ACCENT: Rgb = [0x3D, 0xAE, 0xE9];

/// The GNOME (libadwaita) blue, the darker `blue 4` (#1C71D8): white text on it reads at 4.5:1 or better, which the lighter
/// #3584E4 (3.8:1 with white) does not.
pub const GNOME_ACCENT: Rgb = [0x1C, 0x71, 0xD8];

/// The selection pill of the Windows skin: 3 px wide, 16 px tall, fully rounded, 4 px in from the leading edge of a row of `row_h`
/// and centred on it. Returns (x offset from the row's left edge, y offset from its top, width, height). A row under 16 px keeps
/// the pill within it.
pub fn accent_pill(row_h: f32) -> (f32, f32, f32, f32) {
    let h = ACCENT_PILL_H.min(row_h.max(0.0));
    (ACCENT_PILL_INSET, (row_h - h) / 2.0, ACCENT_PILL_W, h)
}

/// Width, height and inset of the Windows selection pill.
pub const ACCENT_PILL_W: f32 = 3.0;
pub const ACCENT_PILL_H: f32 = 16.0;
pub const ACCENT_PILL_INSET: f32 = 4.0;

field_struct! {
/// The sizes and styles that differ between skins, in logical pixels. All fills are solid; there is no gradient or
/// alpha here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkinMetrics {
    pub radius_control: f32,
    /// The corner of a button, text field, combo and popup list: 4 Windows, 6 macOS, 8 GNOME. The same as `radius_control`
    /// (egui's own widgets); the kit's widgets read this name.
    pub control_radius: f32,
    /// The corner of a dialog or sheet: 8 Windows and macOS, 12 GNOME.
    pub dialog_radius: f32,
    /// The corner of a filter chip or toggle segment. Only a status badge is a pill.
    pub chip_radius: f32,
    pub radius_surface: f32,
    pub radius_window: f32,
    pub control_height: f32,
    pub control_height_large: f32,
    pub row_height: f32,
    pub pad_control_x: f32,
    pub pad_surface: f32,
    pub gap: f32,
    pub font_size_small: f32,
    pub font_size_base: f32,
    pub font_size_title: f32,
    /// Faces to try in order; the bundled face is last, so it is the one used on an OS that has none of the others.
    pub font_family: &'static [&'static str],
    pub titlebar_height: f32,
    pub titlebar_button_side: TitlebarSide,
    pub titlebar_button_style: TitlebarButtons,
    /// The width of one window button (the diameter for round ones).
    pub titlebar_button_size: f32,
    /// The title bar's own text: its size in px at text scale 1, whether it is the semibold face, and the side of the app mark
    /// drawn before it (0 for none). macOS 13 semibold, Windows 12 with a 16 px mark, GNOME 14 bold (the semibold face stands in
    /// for bold: Adwaita Sans bold is not bundled).
    pub title_font_size: f32,
    pub title_semibold: bool,
    pub title_icon: f32,
    pub sidebar_style: SidebarStyle,
    pub selection_style: SelectionStyle,
    pub focus_ring_width: f32,
    pub scrollbar_width: f32,
    pub shortcut_platform: Platform,
    /// The keyboard focus ring (end of the struct: shared file). `focus_ring_gap` is the clear space between the control and the
    /// ring (negative: the ring sits inside the control's edge, GNOME), `focus_ring_alpha` its opacity (macOS 50 percent), and
    /// `focus_ring_inner` the width of the white or black line between the control and the ring (Windows 2 px, else 0).
    pub focus_ring_gap: f32,
    pub focus_ring_alpha: f32,
    pub focus_ring_inner: f32,
    /// The resting width of a scroll bar's thumb: 6 px on macOS and Windows, 8 px on GNOME. It widens to `scrollbar_width` on hover.
    pub scrollbar_rest_width: f32,
    /// The accent this skin marks its controls with in a light and in a dark scheme (`skin_accent`); `None` where the skin keeps the
    /// theme's own (macOS). Filled by `Skin::metrics`; the kit's `theme::apply` picks one by the theme's scheme.
    pub accent_light: Option<Rgb>,
    pub accent_dark: Option<Rgb>,
    /// The native density (N1, end of the struct: shared file), macOS only: Windows and GNOME keep the geometry they had before N1.
    /// `row_height_sidebar` is a one-line sidebar row (macOS 28, Windows 32, GNOME 32), `grid` the spacing unit the skin lays out
    /// on (8, 8, 6), `toolbar_item_height` the side of a toolbar glyph button (28, 32, 32) and `control_draw_height` the height a
    /// kit control is drawn at (22, 32, 32; the pre-N1 `CONTROL_H` for Windows and GNOME). `control_height` stays the 22, 32, 34
    /// the window chrome and the text scale clamp read.
    pub row_height_sidebar: f32,
    pub grid: f32,
    pub toolbar_item_height: f32,
    pub control_draw_height: f32,
}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_macos_glass_metrics_change_only_the_macos_set_and_only_what_the_family_names() {
        let mac = Skin::MacOs.metrics();
        let g = mac.macos_glass();
        // The roomy family: 28 px controls (34 large), 32 px rows, 8 px control radius, 16 px of label padding, 12 px between controls.
        assert_eq!(
            (
                g.dialog_radius,
                g.radius_surface,
                g.control_radius,
                g.control_height
            ),
            (20.0, 12.0, 8.0, 28.0)
        );
        assert_eq!(
            (g.control_height_large, g.control_draw_height),
            (34.0, 28.0)
        );
        assert_eq!((g.row_height, g.row_height_sidebar), (32.0, 32.0));
        assert_eq!((g.pad_control_x, g.pad_surface, g.gap), (16.0, 20.0, 12.0));
        assert_eq!(
            (g.font_size_small, g.font_size_base, g.font_size_title),
            (11.0, 13.0, 13.0)
        );
        // Everything else is the macOS set.
        assert_eq!(
            SkinMetrics {
                dialog_radius: mac.dialog_radius,
                radius_surface: mac.radius_surface,
                control_radius: mac.control_radius,
                radius_control: mac.radius_control,
                chip_radius: mac.chip_radius,
                control_height: mac.control_height,
                control_height_large: mac.control_height_large,
                control_draw_height: mac.control_draw_height,
                row_height: mac.row_height,
                row_height_sidebar: mac.row_height_sidebar,
                pad_control_x: mac.pad_control_x,
                pad_surface: mac.pad_surface,
                gap: mac.gap,
                font_size_title: mac.font_size_title,
                ..g
            },
            mac
        );
        for skin in [Skin::Windows, Skin::Gnome] {
            assert_eq!(skin.metrics().macos_glass(), skin.metrics());
        }
        assert!(mac.is_macos());
    }

    #[test]
    fn the_gnome_flat_metrics_change_only_the_gnome_set_and_only_what_the_spec_names() {
        let base = Skin::Gnome.metrics();
        let g = base.gnome_flat();
        assert_eq!(
            (
                g.radius_window,
                g.control_radius,
                g.radius_control,
                g.chip_radius
            ),
            (12.0, 6.0, 6.0, 6.0)
        );
        assert_eq!(
            (
                g.control_height,
                g.control_height_large,
                g.control_draw_height
            ),
            (34.0, 42.0, 34.0)
        );
        assert_eq!((g.row_height_sidebar, g.grid), (34.0, 8.0));
        assert_eq!(
            (g.font_size_base, g.font_size_small, g.font_size_title),
            (15.0, 14.0, 15.0)
        );
        assert_eq!((g.focus_ring_width, g.focus_ring_alpha), (2.0, 1.0));
        assert_eq!(
            g.scrollbar_rest_width, base.scrollbar_rest_width,
            "U7 owns the thumb width"
        );
        // The dialog radius is already the spec's 12 and the sidebar width is the default 280 (layout.rs).
        assert_eq!(g.dialog_radius, 12.0);
        assert_eq!(crate::layout::sidebar_default(Skin::Gnome), 280.0);
        // Everything else is the GNOME set.
        assert_eq!(
            SkinMetrics {
                radius_control: base.radius_control,
                control_radius: base.control_radius,
                chip_radius: base.chip_radius,
                radius_window: base.radius_window,
                control_draw_height: base.control_draw_height,
                row_height_sidebar: base.row_height_sidebar,
                grid: base.grid,
                font_size_small: base.font_size_small,
                font_size_base: base.font_size_base,
                font_size_title: base.font_size_title,
                title_font_size: base.title_font_size,
                ..g
            },
            base
        );
        for skin in [Skin::Windows, Skin::MacOs] {
            assert_eq!(skin.metrics().gnome_flat(), skin.metrics());
            assert!(!skin.metrics().is_gnome());
        }
        assert!(base.is_gnome());
        // The macOS glass overlay leaves GNOME alone and the other way round.
        assert_eq!(base.macos_glass(), base);
        assert_eq!(Skin::MacOs.metrics().gnome_flat(), Skin::MacOs.metrics());
    }

    #[test]
    fn the_windows_fluent_metrics_change_only_the_windows_set_and_only_what_the_spec_names() {
        let base = Skin::Windows.metrics();
        let w = base.windows_fluent();
        assert_eq!((w.row_height, w.row_height_sidebar), (36.0, 36.0));
        assert_eq!(w.toolbar_item_height, 40.0);
        assert_eq!((w.control_height, w.control_height_large), (32.0, 40.0));
        assert_eq!(w.control_draw_height, 32.0);
        assert_eq!(
            (w.radius_control, w.control_radius, w.chip_radius),
            (4.0, 4.0, 4.0)
        );
        assert_eq!(
            (w.dialog_radius, w.radius_surface, w.radius_window),
            (8.0, 8.0, 8.0)
        );
        assert_eq!((w.titlebar_height, w.titlebar_button_size), (32.0, 46.0));
        assert_eq!(
            (
                w.font_size_base,
                w.font_size_small,
                w.font_size_title,
                w.title_font_size
            ),
            (14.0, 12.0, 20.0, 12.0)
        );
        // 2.6: 2 px at full alpha, gap 0, a 1 px inner line (it was 2).
        assert_eq!(
            (
                w.focus_ring_width,
                w.focus_ring_alpha,
                w.focus_ring_gap,
                w.focus_ring_inner
            ),
            (2.0, 1.0, 0.0, 1.0)
        );
        assert_eq!(base.focus_ring_inner, 2.0);
        assert_eq!(
            w.scrollbar_rest_width, base.scrollbar_rest_width,
            "U9 owns the thumb width"
        );
        assert_eq!(w.scrollbar_width, 12.0);
        // The sidebar width is the default 280 (layout.rs).
        assert_eq!(crate::layout::sidebar_default(Skin::Windows), 280.0);
        // Everything else is the Windows set.
        assert_eq!(
            SkinMetrics {
                row_height: base.row_height,
                row_height_sidebar: base.row_height_sidebar,
                toolbar_item_height: base.toolbar_item_height,
                focus_ring_inner: base.focus_ring_inner,
                ..w
            },
            base
        );
        // The overlay leaves the other sets alone, and the other overlays leave Windows alone.
        for skin in [Skin::MacOs, Skin::Gnome] {
            assert_eq!(skin.metrics().windows_fluent(), skin.metrics());
            assert!(!skin.metrics().is_windows());
        }
        assert!(base.is_windows() && !base.is_macos() && !base.is_gnome());
        assert_eq!(base.macos_glass(), base);
        assert_eq!(base.gnome_flat(), base);
        assert_eq!(
            Skin::MacOs.metrics().windows_fluent(),
            Skin::MacOs.metrics()
        );
        assert_eq!(
            Skin::Gnome.metrics().windows_fluent(),
            Skin::Gnome.metrics()
        );
        // The base-metrics floors still read the base set: a scrollbar of 8 or more, one Large size above the Regular.
        assert!(base.scrollbar_width >= 8.0 && w.control_height_large > w.control_height);
    }

    #[test]
    fn ids_round_trip_and_unknown_ids_are_none() {
        for s in Skin::all() {
            assert_eq!(Skin::by_id(s.id()), Some(s));
            assert!(!s.label().is_empty());
        }
        assert_eq!(Skin::by_id("  MacOS "), Some(Skin::MacOs));
        assert_eq!(Skin::by_id("beos"), None);
        assert_eq!(Skin::by_id(""), None);
    }

    #[test]
    fn auto_resolves_to_the_host_and_a_fixed_choice_ignores_it() {
        for host in Skin::all() {
            assert_eq!(SkinChoice::Auto.resolve(host), host);
            assert_eq!(
                SkinChoice::Fixed(Skin::Windows).resolve(host),
                Skin::Windows
            );
        }
        assert_eq!(SkinChoice::parse("auto"), SkinChoice::Auto);
        assert_eq!(SkinChoice::parse("gnome"), SkinChoice::Fixed(Skin::Gnome));
        assert_eq!(SkinChoice::parse("nonsense"), SkinChoice::Auto);
        assert_eq!(SkinChoice::parse("gnome").id(), "gnome");
        assert_eq!(SkinChoice::Auto.id(), "auto");
        assert!(Skin::all().contains(&Skin::host()));
    }

    #[test]
    fn the_metric_sets_differ_and_kde_is_the_gnome_set_with_its_own_identity_until_the_overlay() {
        let m: Vec<SkinMetrics> = Skin::all().iter().map(|s| s.metrics()).collect();
        for i in 0..m.len() {
            for j in (i + 1)..m.len() {
                assert_ne!(m[i], m[j]);
                if Skin::all()[i] == Skin::Gnome && Skin::all()[j] == Skin::Kde {
                    continue;
                }
                assert_ne!(m[i].control_height, m[j].control_height);
                assert_ne!(m[i].font_size_base, m[j].font_size_base);
                assert_ne!(m[i].font_family[0], m[j].font_family[0]);
            }
        }
        // The plain KDE set (every pair the overlay does not cover) is the GNOME numbers; only the identity (title bar buttons, accent)
        // differs. The Dark and Light pair is `kde_flat`.
        let (g, k) = (Skin::Gnome.metrics(), Skin::Kde.metrics());
        let same = SkinMetrics {
            titlebar_button_style: g.titlebar_button_style,
            accent_light: g.accent_light,
            accent_dark: g.accent_dark,
            ..k
        };
        assert_eq!(same, g);
        assert!(k.is_kde() && !k.is_gnome() && !k.is_windows() && !k.is_macos());
        assert!(g.is_gnome() && !g.is_kde());
        assert_eq!(k.accent_dark, Some(KDE_ACCENT));
        assert_eq!(k.accent_light, Some(KDE_ACCENT));
        assert_eq!(g.accent_dark, Some(GNOME_ACCENT));
        assert_eq!(KDE_ACCENT, [0x3d, 0xae, 0xe9]);
        assert_eq!(k.gnome_flat(), k, "the GNOME overlay leaves KDE alone");
        assert_eq!(g.kde_flat(), g, "the KDE overlay leaves GNOME alone");
        assert_eq!(crate::layout::sidebar_default(Skin::Kde), 280.0);
    }

    #[test]
    fn the_kde_flat_metrics_change_only_the_kde_set_and_only_what_the_spec_names() {
        let base = Skin::Kde.metrics();
        let k = base.kde_flat();
        // 2.3 radii, 2.4 heights, 3.1 type, 6.4 ring.
        assert_eq!(
            (
                k.radius_control,
                k.control_radius,
                k.chip_radius,
                k.radius_surface
            ),
            (5.0, 5.0, 5.0, 5.0)
        );
        assert_eq!((k.dialog_radius, k.radius_window), (6.0, 6.0));
        assert_eq!(
            (
                k.control_height,
                k.control_height_large,
                k.control_draw_height
            ),
            (30.0, 38.0, 30.0)
        );
        assert_eq!(
            (k.row_height_sidebar, k.grid, k.pad_control_x),
            (28.0, 6.0, 10.0)
        );
        assert_eq!(
            (
                k.font_size_base,
                k.font_size_small,
                k.font_size_title,
                k.title_font_size
            ),
            (13.0, 12.0, 13.0, 13.0)
        );
        // The ring is 2 px at alpha 255, drawn 2 px inside the edge.
        assert_eq!(
            (k.focus_ring_width, k.focus_ring_alpha, k.focus_ring_gap),
            (2.0, 1.0, -2.0)
        );
        // Identity and the numbers of later units are untouched.
        assert!(k.is_kde());
        assert_eq!(k.font_family, base.font_family);
        assert_eq!(
            (k.titlebar_height, k.scrollbar_width, k.row_height, k.gap),
            (
                base.titlebar_height,
                base.scrollbar_width,
                base.row_height,
                base.gap
            )
        );
        assert_eq!(
            (k.accent_light, k.accent_dark),
            (base.accent_light, base.accent_dark)
        );
        // Every other set is returned as it is.
        for skin in [Skin::MacOs, Skin::Windows, Skin::Gnome] {
            assert_eq!(skin.metrics().kde_flat(), skin.metrics());
        }
        assert_eq!(Skin::Kde.metrics().windows_fluent(), Skin::Kde.metrics());
        assert_eq!(Skin::Kde.metrics().macos_glass(), Skin::Kde.metrics());
        assert_eq!(k.kde_flat(), k);
    }

    #[test]
    fn kde_has_four_skins_an_id_a_label_and_parses() {
        assert_eq!(Skin::all().len(), 4);
        assert_eq!(Skin::Kde.id(), "kde");
        assert_eq!(Skin::Kde.label(), "KDE Plasma");
        assert_eq!(Skin::by_id("kde"), Some(Skin::Kde));
        assert_eq!(Skin::by_id(" KDE "), Some(Skin::Kde));
        assert_eq!(SkinChoice::parse("kde"), SkinChoice::Fixed(Skin::Kde));
        assert_eq!(SkinChoice::parse("kde").id(), "kde");
        assert_eq!(SkinChoice::Auto.resolve(Skin::Gnome), Skin::Gnome);
        assert_eq!(SkinChoice::Fixed(Skin::Kde).resolve(Skin::Gnome), Skin::Kde);
    }

    fn env(over: &str, xdg: &str, full: &str, session: &str) -> DesktopEnv {
        let some = |v: &str| (!v.is_empty()).then(|| v.to_string());
        DesktopEnv {
            override_desktop: some(over),
            xdg_current_desktop: some(xdg),
            kde_full_session: some(full),
            desktop_session: some(session),
        }
    }

    #[test]
    fn the_linux_auto_rule_picks_kde_for_plasma_and_gnome_otherwise() {
        // XDG_CURRENT_DESKTOP: a colon list, case-insensitive.
        assert_eq!(Skin::linux_desktop(&env("", "KDE", "", "")), Skin::Kde);
        assert_eq!(Skin::linux_desktop(&env("", "kde", "", "")), Skin::Kde);
        assert_eq!(
            Skin::linux_desktop(&env("", "X-Cinnamon:KDE", "", "")),
            Skin::Kde
        );
        assert_eq!(
            Skin::linux_desktop(&env("", "ubuntu:GNOME", "", "")),
            Skin::Gnome
        );
        assert_eq!(Skin::linux_desktop(&env("", "", "", "")), Skin::Gnome);
        assert_eq!(Skin::linux_desktop(&DesktopEnv::default()), Skin::Gnome);
        // KDE_FULL_SESSION is true only when it says true.
        assert_eq!(Skin::linux_desktop(&env("", "", "true", "")), Skin::Kde);
        assert_eq!(Skin::linux_desktop(&env("", "", "TRUE", "")), Skin::Kde);
        assert_eq!(Skin::linux_desktop(&env("", "", "false", "")), Skin::Gnome);
        assert_eq!(Skin::linux_desktop(&env("", "", "1", "")), Skin::Gnome);
        // DESKTOP_SESSION containing plasma.
        assert_eq!(Skin::linux_desktop(&env("", "", "", "plasma")), Skin::Kde);
        assert_eq!(
            Skin::linux_desktop(&env("", "", "", "Plasma-X11")),
            Skin::Kde
        );
        assert_eq!(Skin::linux_desktop(&env("", "", "", "ubuntu")), Skin::Gnome);
        // The first non-matching source does not stop the later ones.
        assert_eq!(
            Skin::linux_desktop(&env("", "ubuntu:GNOME", "true", "")),
            Skin::Kde
        );
    }

    #[test]
    fn the_rig_override_beats_the_environment_and_a_bad_value_is_skipped() {
        assert_eq!(
            Skin::linux_desktop(&env("gnome", "KDE", "true", "plasma")),
            Skin::Gnome
        );
        assert_eq!(
            Skin::linux_desktop(&env("kde", "ubuntu:GNOME", "", "")),
            Skin::Kde
        );
        assert_eq!(Skin::linux_desktop(&env(" KDE ", "", "", "")), Skin::Kde);
        assert_eq!(
            Skin::linux_desktop(&env("windows", "KDE", "", "")),
            Skin::Windows
        );
        assert_eq!(Skin::linux_desktop(&env("macos", "", "", "")), Skin::MacOs);
        assert_eq!(Skin::linux_desktop(&env("beos", "KDE", "", "")), Skin::Kde);
        assert_eq!(
            Skin::linux_desktop(&env("beos", "ubuntu:GNOME", "", "")),
            Skin::Gnome
        );
        assert_eq!(DESKTOP_OVERRIDE_VAR, "BEVY_UI_DESKTOP");
    }

    #[test]
    fn each_skin_has_the_native_shape() {
        let mac = Skin::MacOs.metrics();
        assert_eq!(mac.titlebar_button_side, TitlebarSide::Left);
        assert_eq!(mac.titlebar_button_style, TitlebarButtons::TrafficLights);
        assert_eq!(mac.radius_control, 6.0);
        assert_eq!(mac.control_height, 22.0);
        assert_eq!(mac.font_size_base, 13.0);
        assert_eq!(mac.font_size_small, 11.0);
        assert_eq!(
            (mac.row_height_sidebar, mac.grid, mac.toolbar_item_height),
            (28.0, 8.0, 28.0)
        );
        assert_eq!(mac.shortcut_platform, Platform::MacOs);
        let win = Skin::Windows.metrics();
        assert_eq!(win.titlebar_button_side, TitlebarSide::Right);
        assert_eq!(win.titlebar_button_style, TitlebarButtons::Caption);
        assert_eq!(win.radius_control, 4.0);
        assert_eq!(win.control_height, 32.0);
        assert_eq!(win.font_size_base, 14.0);
        assert_eq!(win.shortcut_platform, Platform::Other);
        let gnome = Skin::Gnome.metrics();
        assert_eq!(gnome.titlebar_button_side, TitlebarSide::Right);
        assert!(gnome.radius_control >= 8.0);
        assert_eq!(gnome.control_height, 34.0);
        assert_eq!(gnome.font_size_base, 15.0);
        assert_eq!(gnome.font_family[0], "Cantarell");
        assert_eq!(gnome.shortcut_platform, Platform::Other);
    }

    #[test]
    fn native_density_per_skin() {
        let got: Vec<(f32, f32, f32, f32, f32, f32, f32)> =
            [Skin::MacOs, Skin::Windows, Skin::Gnome]
                .iter()
                .map(|s| {
                    let m = s.metrics();
                    (
                        m.control_height,
                        m.row_height_sidebar,
                        m.grid,
                        m.toolbar_item_height,
                        m.control_draw_height,
                        m.font_size_base,
                        m.font_size_small,
                    )
                })
                .collect();
        assert_eq!(
            got,
            vec![
                // Only macOS takes the N1 density (22 px control, 28 px row); Windows and GNOME draw the pre-N1 32 px control and
                // 32 px one-line row (GNOME's N1 36 and 34 moved the whole sidebar and are gone).
                (22.0, 28.0, 8.0, 28.0, 22.0, 13.0, 11.0),
                (32.0, 32.0, 8.0, 32.0, 32.0, 14.0, 12.0),
                (34.0, 32.0, 6.0, 32.0, 32.0, 15.0, 13.0),
            ]
        );
    }

    #[test]
    fn control_dialog_and_chip_radii_follow_the_skin() {
        let got: Vec<(f32, f32, f32)> = [Skin::Windows, Skin::MacOs, Skin::Gnome]
            .iter()
            .map(|s| {
                let m = s.metrics();
                (m.control_radius, m.dialog_radius, m.chip_radius)
            })
            .collect();
        assert_eq!(
            got,
            vec![(4.0, 8.0, 4.0), (6.0, 8.0, 6.0), (8.0, 12.0, 8.0)]
        );
        for s in Skin::all() {
            let m = s.metrics();
            assert_eq!(m.control_radius, m.radius_control, "{}", s.id());
            assert!(m.dialog_radius >= m.control_radius, "{}", s.id());
            // Never a pill: under half of the smallest control, the chip (20 px).
            assert!(m.chip_radius < 10.0 && m.control_radius < m.control_height / 2.0);
        }
    }

    #[test]
    fn every_skin_keeps_targets_and_text_readable() {
        for s in Skin::all() {
            let m = s.metrics();
            let name = s.id();
            // Pointer targets: a row or control is never shorter than 22 px, and a large control is taller than a normal one.
            assert!(m.control_height >= 22.0, "{name} control height");
            assert!(m.row_height >= 22.0, "{name} row height");
            assert!(
                m.control_height_large > m.control_height,
                "{name} large control"
            );
            // A control holds its text with room to spare.
            assert!(
                m.control_height >= m.font_size_base + 6.0,
                "{name} control vs text"
            );
            // Text steps go up.
            assert!(m.font_size_small >= 11.0, "{name} small text");
            assert!(m.font_size_small < m.font_size_base, "{name} small < base");
            assert!(m.font_size_base < m.font_size_title, "{name} base < title");
            // The window buttons fit in the titlebar and are big enough to hit.
            assert!(m.titlebar_button_size >= 12.0, "{name} button size");
            assert!(
                m.titlebar_height >= m.control_height,
                "{name} titlebar height"
            );
            // The focus ring and the scrollbar can be seen and grabbed.
            assert!(m.focus_ring_width >= 2.0, "{name} focus ring");
            assert!(m.scrollbar_width >= 8.0, "{name} scrollbar");
            // Radii go from small to large and never exceed half a control (a pill at most).
            assert!(m.radius_control <= m.radius_surface, "{name} radii order");
            assert!(
                m.radius_surface <= m.radius_window + 0.001,
                "{name} radii order"
            );
            assert!(
                m.radius_control <= m.control_height / 2.0,
                "{name} pill limit"
            );
            // The bundled face is always the last fallback.
            assert_eq!(m.font_family.last(), Some(&"Lato"), "{name} fallback face");
        }
    }

    #[test]
    fn each_skin_but_macos_has_its_own_accent() {
        assert_eq!(skin_accent(Skin::MacOs, Scheme::Dark), None);
        assert_eq!(
            skin_accent(Skin::Gnome, Scheme::Light),
            Some([0x1C, 0x71, 0xD8])
        );
        assert_eq!(
            skin_accent(Skin::Gnome, Scheme::Dark),
            Some([0x1C, 0x71, 0xD8])
        );
        for scheme in [Scheme::Light, Scheme::Dark] {
            assert_eq!(
                skin_accent(Skin::Windows, scheme),
                Some(windows_accent(scheme))
            );
        }
    }

    #[test]
    fn metrics_carry_the_skin_accent_for_both_schemes() {
        for skin in Skin::all() {
            let m = skin.metrics();
            assert_eq!(m.accent_light, skin_accent(skin, Scheme::Light), "{skin:?}");
            assert_eq!(m.accent_dark, skin_accent(skin, Scheme::Dark), "{skin:?}");
        }
        assert_eq!(Skin::MacOs.metrics().accent_dark, None);
        assert_eq!(
            Skin::Windows.metrics().accent_light,
            Some([0x00, 0x67, 0xC0])
        );
        assert_eq!(Skin::Gnome.metrics().accent_dark, Some(GNOME_ACCENT));
    }

    #[test]
    fn the_windows_accent_is_fluent_blue_in_light_and_dark() {
        assert_eq!(windows_accent(Scheme::Light), [0x00, 0x67, 0xC0]);
        assert_eq!(windows_accent(Scheme::Dark), [0x60, 0xCD, 0xFF]);
    }

    #[test]
    fn the_accent_pill_is_3_by_16_and_centred_in_a_row_of_any_height() {
        for row_h in [24.0f32, 28.0, 32.0, 36.0, 64.0, 100.0] {
            let (x, y, w, h) = accent_pill(row_h);
            assert_eq!((x, w, h), (4.0, 3.0, 16.0), "row {row_h}");
            assert!(
                ((y + h / 2.0) - row_h / 2.0).abs() < 0.001,
                "centred in {row_h}"
            );
            assert!(y >= 0.0 && y + h <= row_h);
        }
        // A row shorter than the pill keeps it inside.
        let (_, y, _, h) = accent_pill(10.0);
        assert_eq!((y, h), (0.0, 10.0));
    }

    #[test]
    fn each_skin_has_its_own_title_text() {
        let mac = Skin::MacOs.metrics();
        assert_eq!(
            (mac.title_font_size, mac.title_semibold, mac.title_icon),
            (13.0, true, 0.0)
        );
        let win = Skin::Windows.metrics();
        assert_eq!(
            (win.title_font_size, win.title_semibold, win.title_icon),
            (12.0, false, 16.0)
        );
        let gnome = Skin::Gnome.metrics();
        assert_eq!(
            (
                gnome.title_font_size,
                gnome.title_semibold,
                gnome.title_icon
            ),
            (14.0, true, 0.0)
        );
        // The selection pill belongs to the Windows skin alone.
        let pills: Vec<Skin> = Skin::all()
            .into_iter()
            .filter(|s| s.metrics().selection_style == SelectionStyle::AccentBar)
            .collect();
        assert_eq!(pills, vec![Skin::Windows]);
    }

    #[test]
    fn the_windows_body_text_is_14_px_and_the_sidebar_and_settings_share_one_ratio() {
        // One ratio: the sidebar and Settings both ask the kit for the skin's size at a step of the type scale, and the skin's body
        // is 14 for Windows (Fluent body), so 13 px of the fixed scale becomes 14 there.
        let m = Skin::Windows.metrics();
        assert_eq!(m.font_size_base, 14.0);
        for s in Skin::all() {
            let m = s.metrics();
            let ratio = m.font_size_base / crate::tokens::type_scale::BODY;
            assert!((1.0..=1.2).contains(&ratio), "{}: ratio {ratio}", s.id());
        }
    }
}
