//! Ready-made native Bevy ECS Appearance settings panel and `appearance.json` persistence.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::ui_widgets::ValueChange;
use bevy_ui_core::look::LookSettings;
use bevy_ui_core::skin::{Skin, SkinChoice};
use bevy_ui_core::tokens::{Rgb, Theme, ThemeChoice};
use bevy_ui_core::usertheme::ThemeSet;
use bevy_ui_kit::select::UiSelect;
use bevy_ui_kit::slider::UiStepper;
use bevy_ui_kit::theme::TextRole;
use bevy_ui_kit::toggle::{UiSegmented, UiToggle};
use serde_json::{Value, json};

/// The text sizes the page offers, as `(label, scale)`.
pub const TEXT_SIZES: [(&str, f32); 4] = [
    ("Small", 0.9_f32),
    ("Default", 1.0_f32),
    ("Large", 1.15_f32),
    ("Larger", 1.3_f32),
];

/// The theme choices listed in order: system choices, built-ins, then user themes.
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

fn spawn_row(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    hint: Option<&str>,
    control: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0_f32),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: Val::Px(16.0_f32),
            ..default()
        })
        .with_children(|row| {
            row.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0_f32),
                flex_shrink: 1.0_f32,
                ..default()
            })
            .with_children(|lhs| {
                lhs.spawn((
                    Text::new(label.to_string()),
                    TextFont::default(),
                    TextColor::WHITE,
                    TextRole::semibold(),
                ));
                if let Some(h) = hint {
                    lhs.spawn((
                        Text::new(h.to_string()),
                        TextFont::default(),
                        TextColor::WHITE,
                        TextRole::caption(),
                    ));
                }
            });
            control(row);
        });
}

/// Spawn a live Appearance settings panel bound directly to [`crate::UiSettings`].
pub fn spawn_panel(
    parent: &mut ChildSpawnerCommands,
    settings: &LookSettings,
    themes: &ThemeSet,
) -> Entity {
    let choices = theme_choices(themes);
    let theme_labels: Vec<String> = choices.iter().map(|(l, _)| l.clone()).collect();
    let theme_idx = choices
        .iter()
        .position(|(_, c)| *c == settings.theme)
        .unwrap_or(0);
    let choice_values: Vec<ThemeChoice> = choices.into_iter().map(|(_, c)| c).collect();

    let skins = skin_choices();
    let skin_labels: Vec<&str> = skins.iter().map(|(l, _)| *l).collect();
    let skin_idx = skins
        .iter()
        .position(|(_, s)| *s == settings.skin)
        .unwrap_or(0);

    let size_labels: Vec<&str> = TEXT_SIZES.iter().map(|(l, _)| *l).collect();
    let size_idx = TEXT_SIZES
        .iter()
        .enumerate()
        .min_by(|a, b| {
            (a.1.1 - settings.text_scale)
                .abs()
                .total_cmp(&(b.1.1 - settings.text_scale).abs())
        })
        .map_or(1, |(i, _)| i);

    let motion_idx = match settings.reduced_motion {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    };
    let follow_accent = settings.follow_os_accent;
    let zoom_pct = (settings.zoom * 100.0_f32).round();

    parent
        .spawn(Node {
            width: Val::Percent(100.0_f32),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(14.0_f32),
            ..default()
        })
        .with_children(|col| {
            spawn_row(
                col,
                "Theme",
                Some("Your theme files are listed after the built-in ones."),
                |r| {
                    let e = UiSelect::new("Theme", theme_labels, theme_idx)
                        .width(220.0_f32)
                        .spawn_in(r);
                    r.commands().entity(e).observe(
                        move |ev: On<ValueChange<usize>>,
                              mut ui_settings: ResMut<crate::UiSettings>| {
                            if let Some(c) = choice_values.get(ev.value) {
                                ui_settings.0.theme = c.clone();
                            }
                        },
                    );
                },
            );

            spawn_row(
                col,
                "Style",
                Some("Auto follows the system you run on."),
                |r| {
                    let e = UiSegmented::text_options("Style", skin_labels, skin_idx).spawn_in(r);
                    r.commands().entity(e).observe(
                        move |ev: On<ValueChange<usize>>,
                              mut ui_settings: ResMut<crate::UiSettings>| {
                            if let Some((_, skin)) = skins.get(ev.value) {
                                ui_settings.0.skin = *skin;
                            }
                        },
                    );
                },
            );

            spawn_row(col, "Text size", None, |r| {
                let e = UiSegmented::text_options("Text size", size_labels, size_idx).spawn_in(r);
                r.commands().entity(e).observe(
                    |ev: On<ValueChange<usize>>, mut ui_settings: ResMut<crate::UiSettings>| {
                        if let Some((_, scale)) = TEXT_SIZES.get(ev.value) {
                            ui_settings.0.text_scale = *scale;
                        }
                    },
                );
            });

            spawn_row(col, "Interface zoom (%)", None, |r| {
                let e = UiStepper::new("Interface zoom", zoom_pct, 50.0_f32, 300.0_f32, 10.0_f32)
                    .spawn_in(r);
                r.commands().entity(e).observe(
                    |ev: On<ValueChange<f32>>, mut ui_settings: ResMut<crate::UiSettings>| {
                        ui_settings.0.zoom = bevy_ui_core::look::clamp_zoom(ev.value / 100.0_f32);
                    },
                );
            });

            spawn_row(
                col,
                "Reduce motion",
                Some("Match system follows the accessibility setting."),
                |r| {
                    let e = UiSegmented::text_options(
                        "Reduce motion",
                        ["Match system", "On", "Off"],
                        motion_idx,
                    )
                    .spawn_in(r);
                    r.commands().entity(e).observe(
                        |ev: On<ValueChange<usize>>, mut ui_settings: ResMut<crate::UiSettings>| {
                            ui_settings.0.reduced_motion =
                                [None, Some(true), Some(false)][ev.value.min(2)];
                        },
                    );
                },
            );

            spawn_row(col, "Use the system accent colour", None, |r| {
                let e = UiToggle::switch("Use the system accent colour", follow_accent).spawn_in(r);
                r.commands().entity(e).observe(
                    |ev: On<ValueChange<bool>>, mut ui_settings: ResMut<crate::UiSettings>| {
                        ui_settings.0.follow_os_accent = ev.value;
                    },
                );
            });
        })
        .id()
}

// ---- the file ----

pub const FILE: &str = "appearance.json";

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

pub fn file_for(themes_dir: &Path) -> Option<PathBuf> {
    themes_dir.parent().map(|p| p.join(FILE))
}

pub fn load(path: &Path, base: &LookSettings) -> LookSettings {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .map_or_else(|| base.clone(), |v| from_json(&v, base))
}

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
            text_scale: 1.15_f32,
            zoom: 1.25_f32,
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
        assert_eq!(s.text_scale, 1.0_f32);
        assert_eq!(s.zoom, 1.0_f32);
        assert_eq!(s.reduced_motion, None);
        assert_eq!(s.accent, None);
    }

    #[test]
    fn a_saved_zoom_is_held_to_the_range_when_read() {
        let s = from_json(&json!({"zoom": 99.0}), &LookSettings::default());
        assert_eq!(s.zoom, bevy_ui_core::look::ZOOM_MAX);
        let s = from_json(&json!({"zoom": 1.1}), &LookSettings::default());
        assert_eq!(s.zoom, 1.1_f32);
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
    fn the_panel_spawns_headless_in_every_skin() {
        for skin in Skin::all() {
            let mut app = bevy_ui_kit::testing::TestUiApp::new();
            app.world_mut()
                .insert_resource(crate::UiSettings(LookSettings {
                    skin: SkinChoice::Fixed(skin),
                    ..Default::default()
                }));
            let s = LookSettings {
                skin: SkinChoice::Fixed(skin),
                ..Default::default()
            };
            let panel_e = app.spawn_ui(|p| spawn_panel(p, &s, &ThemeSet::new()));
            assert!(app.world().get_entity(panel_e).is_ok());
        }
    }
}
