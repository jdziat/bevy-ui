//! Values the operating system owns and the look follows: the accent colour, the light or dark preference, reduced motion and
//! high contrast.
//!
//! The source is a trait ([`OsValueSource`]) so tests inject values; [`RealOsValues`] is the per-OS implementation. It reads with
//! short child processes (each killed at 400 ms) and never links a platform SDK:
//! - macOS: `defaults read` of `AppleAccentColor`, `AppleInterfaceStyle` and the `com.apple.universalaccess` keys.
//! - Windows: `reg query` of the DWM accent, `AppsUseLightTheme` and the high contrast flags.
//! - Linux: the settings portal (`org.freedesktop.appearance`: `accent-color`, `color-scheme`, `contrast`, `reduced-motion`),
//!   then `gsettings`, then KDE's `kdeglobals`. A machine with none of them answers `None`, and the look falls back to the
//!   theme's own values.
//!
//! Test hook: `BEVY_UI_OS_ACCENT=#rrggbb` replaces the accent query (a value that is not a colour means no accent).
//!
//! Delivery is a poll: [`OsPoller::poll`] returns `Some` only when the values differ from the last answer. The plugin runs it on a
//! worker thread every two seconds, never on the frame.
use bevy_ui_core::tokens::Rgb;
pub use bevy_ui_kit::sysfonts::Deadline;
use bevy_ui_kit::sysfonts::run_helper;

/// The environment variable of the test hook.
pub const OS_ACCENT_ENV: &str = "BEVY_UI_OS_ACCENT";

/// What the OS says. `None` for a field means the OS has no answer (the theme's fallback applies).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OsValues {
    pub accent: Option<Rgb>,
    /// `Some(true)` when the OS prefers dark, `Some(false)` light, `None` when it does not say.
    pub prefers_dark: Option<bool>,
    /// The OS asks apps to keep motion to a minimum.
    pub reduced_motion: Option<bool>,
    /// The OS asks for more contrast (Windows High Contrast, macOS Increase Contrast, GNOME High Contrast).
    pub high_contrast: Option<bool>,
}

/// Where [`OsValues`] come from.
pub trait OsValueSource: Send {
    /// Reads the current values. May wait on helper processes, but never past `deadline`.
    fn read(&mut self, deadline: Deadline) -> OsValues;
}

/// Reports changes of a source: the poll of the module doc.
pub struct OsPoller {
    source: Box<dyn OsValueSource>,
    last: Option<OsValues>,
}

impl OsPoller {
    pub fn new(source: Box<dyn OsValueSource>) -> Self {
        Self { source, last: None }
    }

    /// The real per-OS source.
    pub fn real() -> Self {
        Self::new(Box::new(RealOsValues))
    }

    /// Reads the source; `Some(values)` when they differ from the previous answer (always on the first call), else `None`.
    pub fn poll(&mut self, deadline: Deadline) -> Option<OsValues> {
        let now = self.source.read(deadline);
        if self.last == Some(now) {
            return None;
        }
        self.last = Some(now);
        Some(now)
    }
}

/// A source with a value the test sets (and changes) at will.
pub struct FakeOsValues {
    pub values: std::sync::Arc<std::sync::Mutex<OsValues>>,
}

impl FakeOsValues {
    pub fn new(accent: Option<Rgb>) -> (Self, std::sync::Arc<std::sync::Mutex<OsValues>>) {
        let values = std::sync::Arc::new(std::sync::Mutex::new(OsValues {
            accent,
            ..OsValues::default()
        }));
        (
            Self {
                values: values.clone(),
            },
            values,
        )
    }
}

impl OsValueSource for FakeOsValues {
    fn read(&mut self, _: Deadline) -> OsValues {
        *self.values.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The OS this binary runs on, with the test hook in front.
pub struct RealOsValues;

impl OsValueSource for RealOsValues {
    fn read(&mut self, deadline: Deadline) -> OsValues {
        let hook = std::env::var(OS_ACCENT_ENV).ok();
        if cfg!(target_os = "macos") {
            OsValues {
                accent: hook.map_or_else(|| mac_accent(deadline), |v| parse_hex(&v)),
                prefers_dark: mac_dark(deadline),
                reduced_motion: mac_flag("reduceMotion", deadline),
                high_contrast: mac_flag("increaseContrast", deadline),
            }
        } else if cfg!(target_os = "windows") {
            OsValues {
                accent: hook.map_or_else(|| windows_accent(deadline), |v| parse_hex(&v)),
                prefers_dark: windows_dark(deadline),
                reduced_motion: None,
                high_contrast: windows_high_contrast(deadline),
            }
        } else {
            OsValues {
                accent: hook.map_or_else(|| linux_accent(deadline), |v| parse_hex(&v)),
                prefers_dark: linux_dark(deadline),
                reduced_motion: linux_reduced_motion(deadline),
                high_contrast: linux_high_contrast(deadline),
            }
        }
    }
}

/// The value of `system-accent`: the OS accent, or `fallback` when the OS has none.
pub fn system_accent(os: &OsValues, fallback: Rgb) -> Rgb {
    os.accent.unwrap_or(fallback)
}

/// The value of `system-accent-fg`: white or black, whichever reaches 4.5:1 on `accent` (the rule of `button::ink_on`).
pub fn system_accent_fg(accent: Rgb) -> Rgb {
    bevy_ui_kit::button::ink_on(accent)
}

/// `#rrggbb` (or `rrggbb`) as a colour.
pub fn parse_hex(s: &str) -> Option<Rgb> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

// --- macOS -------------------------------------------------------------------------------------------------------------------

/// The macOS system accent palette (light appearance values), by the `AppleAccentColor` integer.
pub fn mac_palette(code: i32) -> Option<Rgb> {
    Some(match code {
        -1 => [152, 152, 157], // graphite
        0 => [255, 59, 48],    // red
        1 => [255, 149, 0],    // orange
        2 => [255, 204, 0],    // yellow
        3 => [40, 205, 65],    // green
        4 => [0, 122, 255],    // blue
        5 => [175, 82, 222],   // purple
        6 => [255, 45, 85],    // pink
        _ => return None,
    })
}

/// The macOS default accent, used when `AppleAccentColor` is unset (the multicolour setting draws blue).
pub const MAC_DEFAULT_ACCENT: Rgb = [0, 122, 255];

/// `defaults read -g AppleAccentColor` printed `4\n`; unknown codes give `None`.
pub fn parse_mac_accent(out: &str) -> Option<Rgb> {
    mac_palette(out.trim().parse().ok()?)
}

fn mac_accent(deadline: Deadline) -> Option<Rgb> {
    // `defaults` exits non-zero when the key is unset, which `run_helper` reports as `None`: that, and a missing binary, read as
    // the default blue only on macOS (this function runs nowhere else).
    match run_helper("defaults", &["read", "-g", "AppleAccentColor"], deadline) {
        Some(out) => parse_mac_accent(&out),
        None => Some(MAC_DEFAULT_ACCENT),
    }
}

// --- Windows -----------------------------------------------------------------------------------------------------------------

/// `reg query` printed `    AccentColor    REG_DWORD    0xffc16700`; the DWORD is `0xAABBGGRR`.
pub fn parse_windows_accent(out: &str) -> Option<Rgb> {
    let line = out
        .lines()
        .find(|l| l.contains("AccentColor") && l.contains("REG_DWORD"))?;
    let hex = line.split_whitespace().last()?.trim_start_matches("0x");
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some([v as u8, (v >> 8) as u8, (v >> 16) as u8])
}

fn windows_accent(deadline: Deadline) -> Option<Rgb> {
    let out = run_helper(
        "reg",
        &[
            "query",
            r"HKCU\Software\Microsoft\Windows\DWM",
            "/v",
            "AccentColor",
        ],
        deadline,
    )?;
    parse_windows_accent(&out)
}

// --- Linux -------------------------------------------------------------------------------------------------------------------

/// The GNOME 47 accent names and their colours.
pub fn gnome_accent(name: &str) -> Option<Rgb> {
    Some(match name.trim().trim_matches('\'') {
        "blue" => [0x35, 0x84, 0xe4],
        "teal" => [0x21, 0x90, 0xa4],
        "green" => [0x3a, 0x94, 0x4a],
        "yellow" => [0xc8, 0x88, 0x00],
        "orange" => [0xed, 0x5b, 0x00],
        "red" => [0xe6, 0x2d, 0x42],
        "pink" => [0xd5, 0x61, 0x99],
        "purple" => [0x91, 0x41, 0xac],
        "slate" => [0x6f, 0x83, 0x96],
        _ => return None,
    })
}

/// The portal answer `(<<(0.2078, 0.5176, 0.894)>>,)`: three doubles in 0..=1. A value outside that range is the portal's "no
/// accent" and gives `None`.
pub fn parse_portal_accent(out: &str) -> Option<Rgb> {
    let inner = &out[out.rfind('(')? + 1..];
    let inner = &inner[..inner.find(')')?];
    let parts: Vec<f64> = inner
        .split(',')
        .map(|p| p.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .ok()?;
    let [r, g, b] = parts[..] else { return None };
    if ![r, g, b].iter().all(|c| (0.0..=1.0).contains(c)) {
        return None;
    }
    let q = |c: f64| (c * 255.0).round() as u8;
    Some([q(r), q(g), q(b)])
}

/// A KDE colour value, `61,174,233` (the `AccentColor` of `kdeglobals` and the answer of `kreadconfig6`): three integers 0..=255.
pub fn parse_kde_color(out: &str) -> Option<Rgb> {
    let parts: Vec<u8> = out
        .trim()
        .split(',')
        .map(|p| p.trim().parse::<u8>())
        .collect::<Result<_, _>>()
        .ok()?;
    let [r, g, b] = parts[..] else { return None };
    Some([r, g, b])
}

/// The `AccentColor` of the `[General]` group of a `kdeglobals` file's text, `None` when the key is not there.
pub fn kdeglobals_accent(text: &str) -> Option<Rgb> {
    let mut in_general = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_general = line == "[General]";
        } else if in_general && let Some(v) = line.strip_prefix("AccentColor=") {
            return parse_kde_color(v);
        }
    }
    None
}

fn kde_accent(deadline: Deadline) -> Option<Rgb> {
    run_helper(
        "kreadconfig6",
        &["--group", "General", "--key", "AccentColor"],
        deadline,
    )
    .and_then(|o| parse_kde_color(&o))
    .or_else(|| {
        let home = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
            })?;
        let text = std::fs::read_to_string(home.join("kdeglobals")).ok()?;
        kdeglobals_accent(&text)
    })
}

fn linux_accent(deadline: Deadline) -> Option<Rgb> {
    if bevy_ui_core::skin::Skin::host() == bevy_ui_core::skin::Skin::Kde
        && let Some(c) = kde_accent(deadline)
    {
        return Some(c);
    }
    let portal = run_helper(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.Read",
            "org.freedesktop.appearance",
            "accent-color",
        ],
        deadline,
    )
    .and_then(|o| parse_portal_accent(&o));
    portal.or_else(|| {
        run_helper(
            "gsettings",
            &["get", "org.gnome.desktop.interface", "accent-color"],
            deadline,
        )
        .and_then(|o| gnome_accent(&o))
    })
}

// --- light and dark, motion, contrast ------------------------------------------------------------------------------------------

fn mac_dark(deadline: Deadline) -> Option<bool> {
    // The key exists only in dark mode: a non-zero exit (unset) is light.
    Some(
        run_helper("defaults", &["read", "-g", "AppleInterfaceStyle"], deadline)
            .is_some_and(|o| o.trim().eq_ignore_ascii_case("dark")),
    )
}

fn mac_flag(key: &str, deadline: Deadline) -> Option<bool> {
    run_helper(
        "defaults",
        &["read", "com.apple.universalaccess", key],
        deadline,
    )
    .map(|o| o.trim() == "1")
}

/// A `reg query` DWORD value (`    Name    REG_DWORD    0x1`).
pub fn parse_reg_dword(out: &str, name: &str) -> Option<u32> {
    let line = out
        .lines()
        .find(|l| l.contains(name) && l.contains("REG_DWORD"))?;
    u32::from_str_radix(line.split_whitespace().last()?.trim_start_matches("0x"), 16).ok()
}

/// A `reg query` string value (`    Name    REG_SZ    126`).
pub fn parse_reg_sz(out: &str, name: &str) -> Option<String> {
    let line = out
        .lines()
        .find(|l| l.contains(name) && l.contains("REG_SZ"))?;
    let at = line.find("REG_SZ")? + "REG_SZ".len();
    Some(line[at..].trim().to_string())
}

fn windows_dark(deadline: Deadline) -> Option<bool> {
    let out = run_helper(
        "reg",
        &[
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "/v",
            "AppsUseLightTheme",
        ],
        deadline,
    )?;
    parse_reg_dword(&out, "AppsUseLightTheme").map(|v| v == 0)
}

fn windows_high_contrast(deadline: Deadline) -> Option<bool> {
    let out = run_helper(
        "reg",
        &[
            "query",
            r"HKCU\Control Panel\Accessibility\HighContrast",
            "/v",
            "Flags",
        ],
        deadline,
    )?;
    // HCF_HIGHCONTRASTON is bit 0 of the flags.
    parse_reg_sz(&out, "Flags")
        .and_then(|v| v.parse::<u32>().ok())
        .map(|f| f & 1 == 1)
}

/// The portal answer `(<<uint32 1>>,)` (or `(<<<uint32 1>>>,)` from older portals): the number inside.
pub fn parse_portal_u32(out: &str) -> Option<u32> {
    let at = out.find("uint32")? + "uint32".len();
    out[at..]
        .trim_start()
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

fn portal_u32(key: &str, deadline: Deadline) -> Option<u32> {
    run_helper(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.Read",
            "org.freedesktop.appearance",
            key,
        ],
        deadline,
    )
    .and_then(|o| parse_portal_u32(&o))
}

fn gsetting(schema: &str, key: &str, deadline: Deadline) -> Option<String> {
    run_helper("gsettings", &["get", schema, key], deadline)
        .map(|o| o.trim().trim_matches('\'').to_string())
}

fn kdeglobals() -> Option<String> {
    let home = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
        })?;
    std::fs::read_to_string(home.join("kdeglobals")).ok()
}

/// The value of `key` in `[group]` of an INI-style KDE config text.
pub fn ini_value(text: &str, group: &str, key: &str) -> Option<String> {
    let head = format!("[{group}]");
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == head;
        } else if inside && let Some(v) = line.strip_prefix(key).and_then(|r| r.strip_prefix('=')) {
            return Some(v.trim().to_string());
        }
    }
    None
}

/// The portal's `color-scheme`: 1 prefers dark, 2 prefers light, 0 (or anything else) says nothing.
pub fn portal_scheme(v: u32) -> Option<bool> {
    match v {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

fn linux_dark(deadline: Deadline) -> Option<bool> {
    portal_u32("color-scheme", deadline)
        .and_then(portal_scheme)
        .or_else(|| {
            gsetting("org.gnome.desktop.interface", "color-scheme", deadline).and_then(|v| match v
                .as_str()
            {
                "prefer-dark" => Some(true),
                "prefer-light" => Some(false),
                _ => None,
            })
        })
        .or_else(|| {
            let scheme = ini_value(&kdeglobals()?, "General", "ColorScheme")?;
            Some(scheme.to_ascii_lowercase().contains("dark"))
        })
}

fn linux_reduced_motion(deadline: Deadline) -> Option<bool> {
    portal_u32("reduced-motion", deadline)
        .map(|v| v == 1)
        .or_else(|| {
            gsetting("org.gnome.desktop.interface", "enable-animations", deadline)
                .map(|v| v == "false")
        })
        .or_else(|| {
            let f = ini_value(&kdeglobals()?, "KDE", "AnimationDurationFactor")?;
            Some(f.parse::<f32>().ok()? == 0.0)
        })
}

fn linux_high_contrast(deadline: Deadline) -> Option<bool> {
    portal_u32("contrast", deadline)
        .map(|v| v == 1)
        .or_else(|| {
            gsetting(
                "org.gnome.desktop.a11y.interface",
                "high-contrast",
                deadline,
            )
            .map(|v| v == "true")
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_core::tokens::contrast;
    use std::time::Duration;

    const RED: Rgb = [255, 0, 0];
    const GREEN: Rgb = [0, 255, 0];
    const FALLBACK: Rgb = [0x0a, 0x84, 0xff];

    fn later() -> Deadline {
        Deadline::after(Duration::from_secs(5))
    }

    #[test]
    fn system_accent_follows_an_injected_value_then_falls_back() {
        let (fake, handle) = FakeOsValues::new(Some(RED));
        let mut poller = OsPoller::new(Box::new(fake));
        let mut seen = Vec::new();
        for next in [Some(RED), Some(GREEN), None] {
            *handle.lock().unwrap() = OsValues {
                accent: next,
                ..OsValues::default()
            };
            let v = poller.poll(later()).expect("a new value is reported");
            let accent = system_accent(&v, FALLBACK);
            let fg = system_accent_fg(accent);
            assert!(
                contrast(fg, accent) >= 4.5,
                "{accent:?} with {fg:?} is {:.2}",
                contrast(fg, accent)
            );
            seen.push(accent);
        }
        assert_eq!(seen, vec![RED, GREEN, FALLBACK]);
    }

    #[test]
    fn poll_reports_changes_only() {
        let (fake, handle) = FakeOsValues::new(Some(RED));
        let mut p = OsPoller::new(Box::new(fake));
        assert_eq!(
            p.poll(later()),
            Some(OsValues {
                accent: Some(RED),
                ..OsValues::default()
            }),
            "the first poll answers"
        );
        assert_eq!(p.poll(later()), None, "no change, no report");
        *handle.lock().unwrap() = OsValues::default();
        assert_eq!(p.poll(later()), Some(OsValues::default()));
        assert_eq!(p.poll(later()), None);
    }

    #[test]
    fn accent_fg_keeps_four_and_a_half_on_every_channel_extreme() {
        for r in [0u8, 64, 128, 192, 255] {
            for g in [0u8, 64, 128, 192, 255] {
                for b in [0u8, 64, 128, 192, 255] {
                    let a = [r, g, b];
                    assert!(contrast(system_accent_fg(a), a) >= 4.5, "{a:?}");
                }
            }
        }
    }

    #[test]
    fn hex_hook_values_parse() {
        assert_eq!(parse_hex("#ff6b57"), Some([255, 107, 87]));
        assert_eq!(parse_hex("ff6b57"), Some([255, 107, 87]));
        assert_eq!(parse_hex("#12"), None);
        assert_eq!(parse_hex("#gg0000"), None);
        assert_eq!(parse_hex(""), None);
    }

    #[test]
    fn per_os_answers_parse() {
        assert_eq!(parse_mac_accent("4\n"), Some([0, 122, 255]));
        assert_eq!(parse_mac_accent("-1\n"), Some([152, 152, 157]));
        assert_eq!(parse_mac_accent("99\n"), None);
        assert_eq!(parse_mac_accent("junk"), None);
        // 0xffc16700: alpha ff, blue c1, green 67, red 00.
        let reg = "\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\DWM\n    AccentColor    REG_DWORD    0xffc16700\n\n";
        assert_eq!(parse_windows_accent(reg), Some([0x00, 0x67, 0xc1]));
        assert_eq!(parse_windows_accent("ERROR: not found"), None);
        assert_eq!(
            parse_portal_accent("(<<(0.2078, 0.5176, 0.894)>>,)\n"),
            Some([53, 132, 228])
        );
        assert_eq!(
            parse_portal_accent("(<<(-1.0, -1.0, -1.0)>>,)\n"),
            None,
            "the portal's no-accent value"
        );
        assert_eq!(parse_portal_accent("(<<(0.1, 0.2)>>,)\n"), None);
        assert_eq!(parse_portal_accent("garbage"), None);
        assert_eq!(gnome_accent("'blue'\n"), Some([0x35, 0x84, 0xe4]));
        assert_eq!(gnome_accent("'mauve'"), None);
        assert_eq!(parse_kde_color("61,174,233\n"), Some([61, 174, 233]));
        assert_eq!(parse_kde_color("61,174"), None);
        assert_eq!(parse_kde_color("61,174,300"), None);
        let rc = "[Colors:View]\nAccentColor=1,2,3\n[General]\nColorScheme=BreezeDark\nAccentColor=61,174,233\n";
        assert_eq!(kdeglobals_accent(rc), Some([61, 174, 233]));
        assert_eq!(kdeglobals_accent("[General]\nColorScheme=x\n"), None);
    }

    #[test]
    fn scheme_motion_and_contrast_answers_parse() {
        assert_eq!(parse_portal_u32("(<<uint32 1>>,)\n"), Some(1));
        assert_eq!(parse_portal_u32("(<<<uint32 2>>>,)\n"), Some(2));
        assert_eq!(parse_portal_u32("Error: no such key"), None);
        assert_eq!(portal_scheme(1), Some(true));
        assert_eq!(portal_scheme(2), Some(false));
        assert_eq!(portal_scheme(0), None);
        let reg = "\nHKEY_CURRENT_USER\\Software\n    AppsUseLightTheme    REG_DWORD    0x0\n";
        assert_eq!(parse_reg_dword(reg, "AppsUseLightTheme"), Some(0));
        let hc = "\nHKEY_CURRENT_USER\\Control Panel\n    Flags    REG_SZ    127\n";
        assert_eq!(parse_reg_sz(hc, "Flags").as_deref(), Some("127"));
        let kde = "[General]\nColorScheme=BreezeDark\n[KDE]\nAnimationDurationFactor=0\n";
        assert_eq!(
            ini_value(kde, "General", "ColorScheme").as_deref(),
            Some("BreezeDark")
        );
        assert_eq!(
            ini_value(kde, "KDE", "AnimationDurationFactor").as_deref(),
            Some("0")
        );
        assert_eq!(ini_value(kde, "KDE", "Missing"), None);
    }

    #[test]
    fn the_real_source_never_panics_and_answers_within_the_deadline() {
        // No environment mutation (the hook is process-global): this reads whatever this machine has, including an absent portal.
        let t = std::time::Instant::now();
        let v = RealOsValues.read(Deadline::after(Duration::from_secs(3)));
        assert!(t.elapsed() < Duration::from_secs(3));
        if let Some(a) = v.accent {
            assert!(contrast(system_accent_fg(a), a) >= 4.5);
        }
        // An expired deadline spawns nothing and still answers.
        let t = std::time::Instant::now();
        let _ = RealOsValues.read(Deadline::after(Duration::ZERO));
        assert!(t.elapsed() < Duration::from_millis(500));
    }
}
