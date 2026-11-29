//! The look of an app, resolved: what a person (or the app) chose, plus what the OS says, plus the user theme files, in one pure
//! function. No Bevy, no egui, no IO: the plugin feeds it and draws what comes out.
//!
//! The rules, in order:
//! 1. The skin is the host OS's, unless the app pins one or the chosen user theme does.
//! 2. The theme is the app's choice resolved against the OS: `System` follows light and dark and High Contrast; a fixed theme
//!    ignores them, High Contrast included; a user theme is its own base.
//! 3. The accent is the app's override, else the OS accent (when the app follows it), else the skin's own. It rides on the
//!    theme as the `colors.accent` alias, so contrast, the focus ring and the selection tint follow it by the same rules as a
//!    theme file's accent.
//! 4. Reduced motion is the app's setting, else the OS's.

use crate::skin::{Skin, SkinChoice, SkinMetrics};
use crate::tokens::{Rgb, TermScheme, Theme, ThemeChoice, Tokens};
use crate::usertheme::{ResolvedUser, ThemeSet};

/// The interface zoom levels, as a browser steps them: what Cmd or Ctrl with plus and minus walks through.
pub const ZOOM_LEVELS: [f32; 13] = [
    0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0,
];
pub const ZOOM_MIN: f32 = 0.5;
pub const ZOOM_MAX: f32 = 3.0;

/// `zoom` held to its range, rounded to a hundredth so repeated steps never drift; a value that is not a number is 1.
pub fn clamp_zoom(zoom: f32) -> f32 {
    if zoom.is_finite() {
        (zoom.clamp(ZOOM_MIN, ZOOM_MAX) * 100.0).round() / 100.0
    } else {
        1.0
    }
}

/// The next level above `zoom` (the top level stays).
pub fn zoom_in(zoom: f32) -> f32 {
    let z = clamp_zoom(zoom);
    ZOOM_LEVELS
        .iter()
        .copied()
        .find(|l| *l > z + 0.004)
        .unwrap_or(ZOOM_MAX)
}

/// The next level below `zoom` (the bottom level stays).
pub fn zoom_out(zoom: f32) -> f32 {
    let z = clamp_zoom(zoom);
    ZOOM_LEVELS
        .iter()
        .rev()
        .copied()
        .find(|l| *l < z - 0.004)
        .unwrap_or(ZOOM_MIN)
}

/// The level nearest `zoom`, for a control that offers the levels.
pub fn nearest_zoom_level(zoom: f32) -> usize {
    let z = clamp_zoom(zoom);
    ZOOM_LEVELS
        .iter()
        .enumerate()
        .min_by(|a, b| (a.1 - z).abs().total_cmp(&(b.1 - z).abs()))
        .map_or(5, |(i, _)| i)
}

/// What the app (or its person) chose. The default follows the OS in everything.
#[derive(Debug, Clone, PartialEq)]
pub struct LookSettings {
    pub theme: ThemeChoice,
    pub skin: SkinChoice,
    /// A multiplier of the text and the controls sized from it (1.0 is the skin's own size).
    pub text_scale: f32,
    /// The interface zoom: everything (layout, hit targets, text) grows by this factor, as a browser's zoom does. 1.0 is the OS's own
    /// scale; the window's DPI scale is applied on top. See [`ZOOM_LEVELS`].
    pub zoom: f32,
    /// `None` follows the OS.
    pub reduced_motion: Option<bool>,
    /// The app's own accent. It beats the OS accent.
    pub accent: Option<Rgb>,
    /// Use the OS accent when the app has none.
    pub follow_os_accent: bool,
    pub terminal_scheme: TermScheme,
}

impl Default for LookSettings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            skin: SkinChoice::Auto,
            text_scale: 1.0,
            zoom: 1.0,
            reduced_motion: None,
            accent: None,
            follow_os_accent: true,
            terminal_scheme: TermScheme::Dark,
        }
    }
}

/// What the OS says. A field the OS does not answer is left at its default.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SystemPrefs {
    pub prefers_dark: bool,
    pub high_contrast: bool,
    pub reduced_motion: bool,
    pub accent: Option<Rgb>,
}

/// The resolved look: everything the kit needs to draw, and the facts a window needs to dress itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub theme: Theme,
    pub skin: Skin,
    pub tokens: Tokens,
    /// The metrics `kit::theme::apply_with` is given. With a user theme or an accent the glass overlay is already in them
    /// (`skip_glass_overlay`).
    pub metrics: SkinMetrics,
    pub text_scale: f32,
    /// The interface zoom, held to its range.
    pub zoom: f32,
    pub reduced_motion: bool,
    /// The user theme in force, if any (its fonts and look knobs are read from it).
    pub user: Option<ResolvedUser>,
    /// Why a chosen user theme was not used, in a sentence. `None` when it was used or none was chosen.
    pub fallback_reason: Option<String>,
}

impl Look {
    /// Resolve a look. `host` is `Skin::host()` in an app and a fixed skin in a test.
    pub fn resolve(
        settings: &LookSettings,
        sys: &SystemPrefs,
        themes: &ThemeSet,
        host: Skin,
    ) -> Look {
        let settings_skin = settings.skin.resolve(host);
        let accent = settings.accent.or(if settings.follow_os_accent {
            sys.accent
        } else {
            None
        });
        let mut fallback_reason = None;

        // A chosen user theme that resolves is the base. One that does not falls back to the system choice, and says why.
        let mut user: Option<ResolvedUser> = None;
        if let ThemeChoice::User(id) = &settings.theme {
            match themes.resolve(id) {
                Ok(u) => user = Some(u.with_os_accent(sys.accent)),
                Err(n) => fallback_reason = Some(n.to_string()),
            }
        }

        let builtin = match &settings.theme {
            ThemeChoice::User(_) => ThemeChoice::System,
            other => other.clone(),
        }
        .resolve(sys.prefers_dark, sys.high_contrast);

        // No user theme but an accent: lay it over the built-in theme as a one-key theme, so it takes the same road a file does.
        if user.is_none()
            && let Some(a) = accent
            && let Some(u) = accent_theme(builtin, a)
        {
            user = Some(u.with_os_accent(sys.accent));
        }

        let skin = match &user {
            Some(u) => u.pick_skin(settings_skin, None),
            None => settings_skin,
        };
        let theme = user.as_ref().map_or(builtin, |u| u.base_theme);
        let tokens = Tokens::for_look_user_scheme(
            theme,
            false,
            skin,
            user.as_ref(),
            settings.terminal_scheme,
        );
        let metrics = laid_metrics(&tokens, skin, user.as_ref());
        Look {
            theme,
            skin,
            tokens,
            metrics,
            text_scale: crate::tokens::clamp_ui_text_scale(settings.text_scale),
            zoom: clamp_zoom(settings.zoom),
            reduced_motion: settings.reduced_motion.unwrap_or(sys.reduced_motion),
            user,
            fallback_reason,
        }
    }

    /// True when `metrics` already carries the glass, flat and user overlays: `apply_with` must not lay them again.
    pub fn overlay_done(&self) -> bool {
        self.user.is_some()
    }
}

/// The skin's metrics with the macOS, GNOME, Windows or KDE overlay the tokens ask for, and then the user's numbers on top.
pub fn laid_metrics(t: &Tokens, skin: Skin, user: Option<&ResolvedUser>) -> SkinMetrics {
    let mut m = skin.metrics();
    if t.is_macos_family() && m.is_macos() {
        m = m.macos_family();
    }
    if t.gnome_flat && m.is_gnome() {
        m = m.gnome_flat();
    }
    if t.windows_fluent && m.is_windows() {
        m = m.windows_fluent();
    }
    if t.kde_flat && m.is_kde() {
        m = m.kde_flat();
    }
    match user {
        Some(u) => u.metrics(&m),
        None => m,
    }
}

/// `builtin` with `accent` as its `colors.accent`: a theme of one key, resolved through the theme machinery.
fn accent_theme(builtin: Theme, accent: Rgb) -> Option<ResolvedUser> {
    let file = format!(
        r##"{{"format":1,"id":"app-accent","extends":"{}","colors":{{"accent":"#{:02x}{:02x}{:02x}"}}}}"##,
        builtin.id(),
        accent[0],
        accent[1],
        accent[2]
    );
    ThemeSet::from_files(&[("app-accent.json".to_string(), file.into_bytes())])
        .resolve("app-accent")
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::{Scheme, contrast};

    fn set(files: &[(&str, &str)]) -> ThemeSet {
        let files: Vec<(String, Vec<u8>)> = files
            .iter()
            .map(|(n, b)| (n.to_string(), b.as_bytes().to_vec()))
            .collect();
        ThemeSet::from_files(&files)
    }

    fn dark() -> SystemPrefs {
        SystemPrefs {
            prefers_dark: true,
            ..SystemPrefs::default()
        }
    }

    #[test]
    fn the_default_follows_the_os_light_and_dark() {
        let s = LookSettings::default();
        let none = ThemeSet::new();
        assert_eq!(
            Look::resolve(&s, &dark(), &none, Skin::Gnome).tokens.scheme,
            Scheme::Dark
        );
        assert_eq!(
            Look::resolve(&s, &SystemPrefs::default(), &none, Skin::Gnome)
                .tokens
                .scheme,
            Scheme::Light
        );
    }

    #[test]
    fn high_contrast_beats_the_system_choice_but_not_a_fixed_theme() {
        let none = ThemeSet::new();
        let sys = SystemPrefs {
            high_contrast: true,
            ..dark()
        };
        let follow = Look::resolve(&LookSettings::default(), &sys, &none, Skin::Windows);
        assert_eq!(follow.theme, Theme::HighContrast);
        let fixed = LookSettings {
            theme: ThemeChoice::Fixed(Theme::Light),
            ..LookSettings::default()
        };
        assert_eq!(
            Look::resolve(&fixed, &sys, &none, Skin::Windows).theme,
            Theme::Light
        );
    }

    #[test]
    fn the_skin_is_the_hosts_unless_pinned() {
        let none = ThemeSet::new();
        for host in Skin::all() {
            assert_eq!(
                Look::resolve(&LookSettings::default(), &dark(), &none, host).skin,
                host
            );
        }
        let pinned = LookSettings {
            skin: SkinChoice::Fixed(Skin::Kde),
            ..LookSettings::default()
        };
        assert_eq!(
            Look::resolve(&pinned, &dark(), &none, Skin::MacOs).skin,
            Skin::Kde
        );
    }

    #[test]
    fn the_os_accent_reaches_the_tokens_and_keeps_its_ink_readable() {
        let none = ThemeSet::new();
        let sys = SystemPrefs {
            accent: Some([0xe6, 0x2d, 0x42]),
            ..dark()
        };
        let look = Look::resolve(&LookSettings::default(), &sys, &none, Skin::Gnome);
        assert_eq!(look.tokens.accent, [0xe6, 0x2d, 0x42]);
        assert!(contrast(look.tokens.on_accent, look.tokens.accent) >= 4.5);
        assert!(look.overlay_done(), "the accent theme carries the overlay");
    }

    #[test]
    fn the_apps_accent_beats_the_os_and_not_following_ignores_it() {
        let none = ThemeSet::new();
        let sys = SystemPrefs {
            accent: Some([1, 2, 3]),
            ..dark()
        };
        let own = LookSettings {
            accent: Some([0x7d, 0xd3, 0xfc]),
            ..LookSettings::default()
        };
        assert_eq!(
            Look::resolve(&own, &sys, &none, Skin::Windows)
                .tokens
                .accent,
            [0x7d, 0xd3, 0xfc]
        );
        let off = LookSettings {
            follow_os_accent: false,
            ..LookSettings::default()
        };
        let look = Look::resolve(&off, &sys, &none, Skin::Windows);
        assert_ne!(look.tokens.accent, [1, 2, 3]);
        assert!(
            !look.overlay_done(),
            "no accent, no user theme, the plain built-in look"
        );
    }

    #[test]
    fn a_user_theme_is_its_own_base_and_a_missing_one_falls_back_with_a_reason() {
        let themes = set(&[(
            "ocean.json",
            r##"{"format":1,"id":"ocean","extends":"light","colors":{"accent":"#0a7ea4"}}"##,
        )]);
        let pick = |id: &str| LookSettings {
            theme: ThemeChoice::User(id.into()),
            follow_os_accent: false,
            ..LookSettings::default()
        };
        let ok = Look::resolve(&pick("ocean"), &dark(), &themes, Skin::Gnome);
        assert_eq!(
            ok.tokens.scheme,
            Scheme::Light,
            "the file's base, not the OS's dark"
        );
        assert_eq!(ok.tokens.accent, [0x0a, 0x7e, 0xa4]);
        assert!(ok.fallback_reason.is_none());
        let gone = Look::resolve(&pick("nope"), &dark(), &themes, Skin::Gnome);
        assert_eq!(
            gone.tokens.scheme,
            Scheme::Dark,
            "falls back to the system choice"
        );
        assert!(gone.fallback_reason.is_some());
    }

    #[test]
    fn reduced_motion_is_the_apps_then_the_os() {
        let none = ThemeSet::new();
        let sys = SystemPrefs {
            reduced_motion: true,
            ..dark()
        };
        assert!(Look::resolve(&LookSettings::default(), &sys, &none, Skin::Gnome).reduced_motion);
        let off = LookSettings {
            reduced_motion: Some(false),
            ..LookSettings::default()
        };
        assert!(!Look::resolve(&off, &sys, &none, Skin::Gnome).reduced_motion);
    }

    #[test]
    fn zoom_steps_through_the_levels_and_stops_at_the_ends() {
        assert_eq!(zoom_in(1.0), 1.1);
        assert_eq!(zoom_in(1.1), 1.25);
        assert_eq!(zoom_out(1.0), 0.9);
        assert_eq!(zoom_out(0.9), 0.8);
        assert_eq!(zoom_in(ZOOM_MAX), ZOOM_MAX, "the top stays");
        assert_eq!(zoom_out(ZOOM_MIN), ZOOM_MIN, "the bottom stays");
        // From between levels (a pinch leaves it there) a step goes to the next level in that direction.
        assert_eq!(zoom_in(1.03), 1.1);
        assert_eq!(zoom_out(1.03), 1.0);
        // Walking all the way up and down visits every level once.
        let mut z = ZOOM_MIN;
        let mut up = vec![z];
        while zoom_in(z) != z {
            z = zoom_in(z);
            up.push(z);
        }
        assert_eq!(up, ZOOM_LEVELS.to_vec());
    }

    #[test]
    fn zoom_is_clamped_rounded_and_never_a_non_number() {
        assert_eq!(clamp_zoom(99.0), ZOOM_MAX);
        assert_eq!(clamp_zoom(0.01), ZOOM_MIN);
        assert_eq!(clamp_zoom(f32::NAN), 1.0);
        assert_eq!(clamp_zoom(1.2345), 1.23);
        let none = ThemeSet::new();
        for z in [0.0, 1.5, 7.0, f32::INFINITY] {
            let s = LookSettings {
                zoom: z,
                ..LookSettings::default()
            };
            let l = Look::resolve(&s, &SystemPrefs::default(), &none, Skin::Gnome);
            assert!((ZOOM_MIN..=ZOOM_MAX).contains(&l.zoom), "{z} -> {}", l.zoom);
        }
        assert_eq!(nearest_zoom_level(1.0), 5);
        assert_eq!(nearest_zoom_level(1.2), 7);
    }

    #[test]
    fn the_text_scale_is_held_to_its_bounds() {
        let none = ThemeSet::new();
        let big = LookSettings {
            text_scale: 99.0,
            ..LookSettings::default()
        };
        let look = Look::resolve(&big, &dark(), &none, Skin::Gnome);
        assert!(look.text_scale <= crate::tokens::ABS_MAX_UI_TEXT_SCALE);
        let nan = LookSettings {
            text_scale: f32::NAN,
            ..LookSettings::default()
        };
        assert_eq!(
            Look::resolve(&nan, &dark(), &none, Skin::Gnome).text_scale,
            1.0
        );
    }

    #[test]
    fn every_skin_and_theme_pair_resolves_to_readable_ink() {
        let none = ThemeSet::new();
        for skin in Skin::all() {
            for theme in Theme::all() {
                let s = LookSettings {
                    theme: ThemeChoice::Fixed(theme),
                    skin: SkinChoice::Fixed(skin),
                    follow_os_accent: false,
                    ..LookSettings::default()
                };
                let l = Look::resolve(&s, &SystemPrefs::default(), &none, skin);
                assert!(
                    contrast(l.tokens.text, l.tokens.panel_top) >= 4.5,
                    "{skin:?} {theme:?} text is {:.2}",
                    contrast(l.tokens.text, l.tokens.panel_top)
                );
            }
        }
    }
}
