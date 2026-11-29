//! The theme author's tool.
//!
//! ```text
//! cargo run -p bevy-ui-app --example theme -- dump dark [skin] > mine.json
//! cargo run -p bevy-ui-app --example theme -- check mine.json [skin]
//! cargo run -p bevy-ui-app --example theme -- list
//! ```
//!
//! `dump` writes a complete theme file for a built-in theme (`dark`, `light`, `high-contrast`, `liquid-glass-dark`,
//! `liquid-glass-light`) to start from. `check` parses a file, resolves its `extends` chain, and prints every problem: a bad colour,
//! a key that does nothing, a value that was clamped, a contrast pair that is hard to read. Exit code 0 means the theme loads.
//! `skin` is `macos`, `windows`, `gnome` or `kde`; it defaults to the skin of this machine.

use std::process::ExitCode;

use bevy_ui_app::core::skin::{Skin, SkinChoice};
use bevy_ui_app::core::tokens::{Theme, Tokens};
use bevy_ui_app::core::usertheme::{self, Severity, ThemeSet};

fn skin_arg(arg: Option<&String>) -> Skin {
    arg.and_then(|s| Skin::by_id(s))
        .unwrap_or_else(|| SkinChoice::Auto.resolve(Skin::host()))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // What this OS says about dark mode, accent, contrast and motion: the real reads (`defaults`, `reg query`, the portal), for CI on
        // a real macOS or Windows machine.
        Some("os") => {
            use bevy_ui_app::os::{OsValueSource, RealOsValues};
            let v = RealOsValues.read(bevy_ui_app::os::Deadline::after(
                std::time::Duration::from_secs(10),
            ));
            println!("prefers_dark={:?}", v.prefers_dark);
            println!("accent={:?}", v.accent);
            println!("reduced_motion={:?}", v.reduced_motion);
            println!("high_contrast={:?}", v.high_contrast);
            ExitCode::SUCCESS
        }
        Some("list") => {
            for t in Theme::all() {
                println!("{:<20} {}", t.id(), t.label());
            }
            ExitCode::SUCCESS
        }
        Some("dump") => {
            let Some(theme) = args.get(1).and_then(|n| Theme::by_name(n)) else {
                eprintln!(
                    "usage: theme dump <dark|light|high-contrast|liquid-glass-dark|liquid-glass-light> [skin]"
                );
                return ExitCode::from(2);
            };
            let skin = skin_arg(args.get(2));
            let tokens = Tokens::for_look(theme, false, skin);
            let metrics = skin.metrics();
            let json = usertheme::dump(
                None,
                &tokens,
                &metrics,
                &format!("{}-copy", theme.id()),
                &format!("{} copy", theme.label()),
            );
            println!("{}", serde_json_pretty(&json));
            ExitCode::SUCCESS
        }
        Some("check") => {
            let Some(path) = args.get(1) else {
                eprintln!("usage: theme check <file.json> [skin]");
                return ExitCode::from(2);
            };
            let bytes = match std::fs::read(path) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("{path}: {e}");
                    return ExitCode::from(2);
                }
            };
            let skin = skin_arg(args.get(2));
            check(path, bytes, skin)
        }
        _ => {
            eprintln!("usage: theme <dump|check|list> ...");
            ExitCode::from(2)
        }
    }
}

fn check(path: &str, bytes: Vec<u8>, skin: Skin) -> ExitCode {
    let set = ThemeSet::from_files(&[(path.to_string(), bytes)]);
    let mut errors = 0;
    for b in &set.broken {
        println!("error   {}", b.notice);
        errors += 1;
    }
    for n in &set.notices {
        println!("warning {n}");
    }
    for t in &set.themes {
        match set.resolve(&t.id) {
            Ok(r) => {
                for n in r
                    .notices
                    .iter()
                    .chain(r.contrast_report(false, skin).iter())
                {
                    let tag = match n.severity {
                        Severity::Error => "error  ",
                        Severity::Warning => "warning",
                        Severity::Info => "note   ",
                    };
                    println!("{tag} {n}");
                    if n.severity == Severity::Error {
                        errors += 1;
                    }
                }
                println!(
                    "ok      \"{}\" ({}) on the {} theme, {:?} skin",
                    r.name,
                    r.id,
                    r.base_theme.id(),
                    skin
                );
            }
            Err(n) => {
                println!("error   {n}");
                errors += 1;
            }
        }
    }
    if set.themes.is_empty() && errors == 0 {
        println!("error   {path}: no theme in this file");
        errors += 1;
    }
    if errors == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn serde_json_pretty(v: &impl std::fmt::Display) -> String {
    // `Value`'s alternate Display is pretty-printed JSON.
    format!("{v:#}")
}
