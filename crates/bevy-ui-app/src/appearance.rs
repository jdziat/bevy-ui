//! A ready-made Appearance page an app can drop into its settings, and the file it is saved in.
//!
//! The page edits a [`LookSettings`]: theme (the system choice, the built-in themes and every user theme on disk), style (the OS
//! skin, or Auto), text size, reduced motion and the system accent. Every control is a kit widget, so the page itself follows the
//! look it edits.
//!
//! The file is `appearance.json` beside the themes folder. It is small, plain JSON, and read leniently: an unknown or broken
//! value reads as its default, so a bad edit never stops the app from starting.

use std::path::{Path, PathBuf};

use bevy_ui_core::look::LookSettings;
use bevy_ui_core::skin::{Skin, SkinChoice};
use bevy_ui_core::tokens::{Rgb, Theme, ThemeChoice, Tokens};
use bevy_ui_core::usertheme::ThemeSet;
use bevy_ui_kit::button::Motion;
use bevy_ui_kit::egui::{self, RichText, Ui};
use bevy_ui_kit::pane::rgb;
use bevy_ui_kit::select::Select;
use bevy_ui_kit::toggle::{Segmented, Toggle, ToggleKind};
use serde_json::{Value, json};

/// The text sizes the page offers, as (label, scale).
pub const TEXT_SIZES: [(&str, f32); 4] = [
    ("Small", 0.9),
    ("Default", 1.0),
    ("Large", 1.15),
    ("Larger", 1.3),
];

/// The theme choices the page lists, in order: the two system choices, the built-ins, then the user themes.
pub fn theme_choices(themes: &ThemeSet) -> Vec<(String, ThemeChoice)> {
    let mut out = vec![
        ("Match system".to_string(), ThemeChoice::System),
        (
            "Liquid Glass (match system)".to_string(),
            ThemeChoice::AutoLiquidGlass,
        ),
    ];
    out.extend(
        Theme::all()
            .into_iter()
            .map(|t| (t.label().to_string(), ThemeChoice::Fixed(t))),
    );
    for t in &themes.themes {
        out.push((t.name.clone(), ThemeChoice::User(t.id.clone())));
    }
    out
}

/// The skin choices the page lists.
pub fn skin_choices() -> [(&'static str, SkinChoice); 5] {
    [
        ("Auto", SkinChoice::Auto),
        ("macOS", SkinChoice::Fixed(Skin::MacOs)),
        ("Windows", SkinChoice::Fixed(Skin::Windows)),
        ("GNOME", SkinChoice::Fixed(Skin::Gnome)),
        ("KDE", SkinChoice::Fixed(Skin::Kde)),
    ]
}

fn row(ui: &mut Ui, t: &Tokens, label: &str, hint: Option<&str>) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).color(rgb(t.text)));
        if let Some(h) = hint {
            ui.label(
                RichText::new(h)
                    .size(bevy_ui_kit::theme::sizes(ui.ctx()).caption)
                    .color(rgb(t.text_dim)),
            );
        }
    });
}

/// Draw the page. Returns true when `settings` changed.
pub fn panel(
    ui: &mut Ui,
    t: &Tokens,
    motion: Motion,
    settings: &mut LookSettings,
    themes: &ThemeSet,
) -> bool {
    let before = settings.clone();
    egui::Grid::new("bevy-ui-appearance")
        .num_columns(2)
        .spacing([24.0, 14.0])
        .min_col_width(160.0)
        .show(ui, |ui| {
            // Theme.
            row(
                ui,
                t,
                "Theme",
                Some("Your theme files are listed after the built-in ones."),
            );
            let choices = theme_choices(themes);
            let labels: Vec<&str> = choices.iter().map(|(l, _)| l.as_str()).collect();
            let mut at = choices
                .iter()
                .position(|(_, c)| *c == settings.theme)
                .unwrap_or(0);
            Select::new("Theme", &labels)
                .width(240.0)
                .id_salt("appearance-theme")
                .show(ui, t, motion, &mut at);
            if let Some((_, c)) = choices.get(at) {
                settings.theme = c.clone();
            }
            ui.end_row();

            // Style.
            row(ui, t, "Style", Some("Auto follows the system you run on."));
            let skins = skin_choices();
            let names: Vec<&str> = skins.iter().map(|(l, _)| *l).collect();
            let mut at = skins
                .iter()
                .position(|(_, s)| *s == settings.skin)
                .unwrap_or(0);
            Segmented::new("Style", &names).show(ui, t, &mut at);
            settings.skin = skins[at.min(skins.len() - 1)].1;
            ui.end_row();

            // Text size.
            row(ui, t, "Text size", None);
            let names: Vec<&str> = TEXT_SIZES.iter().map(|(l, _)| *l).collect();
            let mut at = TEXT_SIZES
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    (a.1.1 - settings.text_scale)
                        .abs()
                        .total_cmp(&(b.1.1 - settings.text_scale).abs())
                })
                .map_or(1, |(i, _)| i);
            let was = at;
            Segmented::new("Text size", &names).show(ui, t, &mut at);
            if at != was {
                settings.text_scale = TEXT_SIZES[at].1;
            }
            ui.end_row();

            // Motion.
            row(
                ui,
                t,
                "Reduce motion",
                Some("Match system follows the accessibility setting."),
            );
            let names = ["Match system", "On", "Off"];
            let mut at = match settings.reduced_motion {
                None => 0,
                Some(true) => 1,
                Some(false) => 2,
            };
            Segmented::new("Reduce motion", &names).show(ui, t, &mut at);
            settings.reduced_motion = [None, Some(true), Some(false)][at.min(2)];
            ui.end_row();

            // Accent.
            row(ui, t, "Use the system accent colour", None);
            let resp = Toggle::new(
                ToggleKind::Switch,
                settings.follow_os_accent,
                "Use the system accent colour",
            )
            .id_salt("appearance-accent")
            .show(ui, t, motion);
            if resp.clicked() {
                settings.follow_os_accent = !settings.follow_os_accent;
            }
            ui.end_row();
        });
    *settings != before
}

// ---- the file ----

/// The file name beside the themes folder.
pub const FILE: &str = "appearance.json";

/// The settings as the file stores them.
pub fn to_json(s: &LookSettings) -> Value {
    let theme = match &s.theme {
        ThemeChoice::System => "system".to_string(),
        ThemeChoice::AutoLiquidGlass => "auto:liquid-glass".to_string(),
        ThemeChoice::Fixed(t) => t.id().to_string(),
        ThemeChoice::User(id) => format!("user:{id}"),
    };
    json!({
        "theme": theme,
        "skin": s.skin.id(),
        "text_scale": s.text_scale,
        "zoom": s.zoom,
        "reduced_motion": s.reduced_motion,
        "follow_os_accent": s.follow_os_accent,
        "accent": s.accent.map(|a| format!("#{:02x}{:02x}{:02x}", a[0], a[1], a[2])),
    })
}

/// Read the file's JSON over `base`: every key that is there and valid replaces the base's value; the rest keep it.
pub fn from_json(v: &Value, base: &LookSettings) -> LookSettings {
    let mut s = base.clone();
    if let Some(t) = v.get("theme").and_then(Value::as_str) {
        s.theme = ThemeChoice::parse(t);
    }
    if let Some(k) = v.get("skin").and_then(Value::as_str) {
        s.skin = SkinChoice::parse(k);
    }
    if let Some(x) = v.get("text_scale").and_then(Value::as_f64) {
        s.text_scale = bevy_ui_core::tokens::clamp_ui_text_scale(x as f32);
    }
    if let Some(z) = v.get("zoom").and_then(Value::as_f64) {
        s.zoom = bevy_ui_core::look::clamp_zoom(z as f32);
    }
    match v.get("reduced_motion") {
        Some(Value::Bool(b)) => s.reduced_motion = Some(*b),
        Some(Value::Null) => s.reduced_motion = None,
        _ => {}
    }
    if let Some(b) = v.get("follow_os_accent").and_then(Value::as_bool) {
        s.follow_os_accent = b;
    }
    match v.get("accent") {
        Some(Value::String(h)) => s.accent = parse_hex(h).or(s.accent),
        Some(Value::Null) => s.accent = None,
        _ => {}
    }
    s
}

fn parse_hex(s: &str) -> Option<Rgb> {
    crate::os::parse_hex(s)
}

/// Where an app's appearance file lives: beside its themes folder.
pub fn file_for(themes_dir: &Path) -> Option<PathBuf> {
    themes_dir.parent().map(|p| p.join(FILE))
}

/// Read the file over `base`; a missing or unreadable file is `base`.
pub fn load(path: &Path, base: &LookSettings) -> LookSettings {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .map_or_else(|| base.clone(), |v| from_json(&v, base))
}

/// Write the file, creating its folder. The write goes to a temporary file first, so a crash never leaves half a file.
pub fn save(path: &Path, s: &LookSettings) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(&to_json(s)).unwrap_or_else(|_| "{}".into());
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_round_trips() {
        let s = LookSettings {
            theme: ThemeChoice::User("ocean".into()),
            skin: SkinChoice::Fixed(Skin::Kde),
            text_scale: 1.15,
            zoom: 1.25,
            reduced_motion: Some(true),
            accent: Some([1, 2, 3]),
            follow_os_accent: false,
            ..LookSettings::default()
        };
        assert_eq!(from_json(&to_json(&s), &LookSettings::default()), s);
        let d = LookSettings::default();
        assert_eq!(from_json(&to_json(&d), &LookSettings::default()), d);
    }

    #[test]
    fn a_broken_value_keeps_the_base() {
        let v = json!({"theme": 7, "skin": "beos", "text_scale": "big", "zoom": "huge", "reduced_motion": "yes", "accent": "#12"});
        let s = from_json(&v, &LookSettings::default());
        assert_eq!(s.theme, ThemeChoice::System);
        assert_eq!(s.skin, SkinChoice::Auto, "an unknown skin is Auto");
        assert_eq!(s.text_scale, 1.0);
        assert_eq!(s.zoom, 1.0);
        assert_eq!(s.reduced_motion, None);
        assert_eq!(s.accent, None);
    }

    #[test]
    fn a_saved_zoom_is_held_to_the_range_when_read() {
        let s = from_json(&json!({"zoom": 99.0}), &LookSettings::default());
        assert_eq!(s.zoom, bevy_ui_core::look::ZOOM_MAX);
        let s = from_json(&json!({"zoom": 1.1}), &LookSettings::default());
        assert_eq!(s.zoom, 1.1);
    }

    #[test]
    fn save_then_load() {
        let d = std::env::temp_dir().join(format!("bevy-ui-appearance-{}", std::process::id()));
        let path = d.join("app").join(FILE);
        let s = LookSettings {
            theme: ThemeChoice::Fixed(Theme::HighContrast),
            ..LookSettings::default()
        };
        save(&path, &s).unwrap();
        assert_eq!(load(&path, &LookSettings::default()), s);
        assert_eq!(
            load(&d.join("missing.json"), &LookSettings::default()),
            LookSettings::default()
        );
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn the_theme_list_has_the_system_choices_the_builtins_and_the_users() {
        let file = br#"{"format":1,"id":"ocean","name":"Ocean","extends":"dark"}"#;
        let set = ThemeSet::from_files(&[("ocean.json".into(), file.to_vec())]);
        let c = theme_choices(&set);
        assert_eq!(c[0].1, ThemeChoice::System);
        assert_eq!(c.len(), 2 + Theme::all().len() + 1);
        assert_eq!(c.last().unwrap().0, "Ocean");
    }

    #[test]
    fn the_panel_draws_headless_in_every_skin() {
        for skin in Skin::all() {
            let ctx = egui::Context::default();
            let t = Tokens::for_look(Theme::Dark, false, skin);
            bevy_ui_kit::theme::install_look_fonts(&ctx, skin, false);
            bevy_ui_kit::theme::apply(&ctx, &t, &skin.metrics(), 1.0, true);
            let mut s = LookSettings::default();
            for _ in 0..2 {
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        assert!(!panel(ui, &t, Motion::REDUCED, &mut s, &ThemeSet::new()));
                    });
                });
            }
        }
    }
}
