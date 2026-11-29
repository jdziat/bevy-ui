//! User theme files on disk: where the folder is, how it is read, and how a change is noticed.
//!
//! A theme is one JSON file (`docs/theming.md` of the format lives in `bevy_ui_core::usertheme`). This module finds the folder,
//! reads at most [`MAX_FILES`] files of at most `MAX_FILE_BYTES` each, and watches the folder's `(name, mtime, len)` list so an
//! edit shows within a second or two. A file that stops parsing after an edit keeps its previous good bytes, so a half-typed
//! save never drops the look.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bevy_ui_core::usertheme::{MAX_FILE_BYTES, Parsed, ThemeSet, parse_theme};

/// Files read from the folder at most, so a folder of thousands cannot stall the worker.
pub const MAX_FILES: usize = 256;

/// The folder of an app's themes: `<config dir>/<app>/themes`. The config dir is, in order, `BEVY_UI_CONFIG_DIR`, then
/// `$XDG_CONFIG_HOME` (both only when absolute), then the OS default (`~/.config` on Linux and macOS, `%APPDATA%` on Windows).
pub fn themes_dir(app: &str) -> Option<PathBuf> {
    config_dir(
        std::env::var_os("BEVY_UI_CONFIG_DIR"),
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
        std::env::var_os("APPDATA"),
    )
    .map(|d| d.join(app).join("themes"))
}

/// `themes_dir`'s rule with the environment injected.
pub fn config_dir(
    override_dir: Option<std::ffi::OsString>,
    xdg: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
    appdata: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    let abs = |v: Option<std::ffi::OsString>| v.map(PathBuf::from).filter(|p| p.is_absolute());
    if let Some(d) = abs(override_dir) {
        return Some(d);
    }
    if cfg!(windows)
        && let Some(d) = abs(appdata)
    {
        return Some(d);
    }
    if let Some(d) = abs(xdg) {
        return Some(d);
    }
    abs(home).map(|h| h.join(".config"))
}

/// One file as the folder listed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub mtime: Option<SystemTime>,
    pub len: u64,
}

/// What a folder looks like right now: the `*.json` files and their stamps, sorted by name.
pub fn list(dir: &Path) -> BTreeMap<String, Stamp> {
    let mut out = BTreeMap::new();
    let Ok(read) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in read.flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        out.insert(
            name.to_string(),
            Stamp {
                mtime: meta.modified().ok(),
                len: meta.len(),
            },
        );
        if out.len() >= MAX_FILES {
            break;
        }
    }
    out
}

/// Keeps the folder's parsed set up to date.
#[derive(Debug, Default)]
pub struct Watcher {
    dir: Option<PathBuf>,
    seen: BTreeMap<String, Stamp>,
    /// The last bytes of each file that parsed to a theme.
    good: BTreeMap<String, Vec<u8>>,
    /// A warning per file whose newest bytes were refused while an older version is still in use.
    pub warnings: BTreeMap<String, String>,
    primed: bool,
}

impl Watcher {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            ..Self::default()
        }
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Look at the folder. `Some(set)` when anything changed since the last call (always on the first), else `None`.
    pub fn poll(&mut self) -> Option<ThemeSet> {
        let dir = self.dir.clone()?;
        let now = list(&dir);
        if self.primed && now == self.seen {
            return None;
        }
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        for (name, stamp) in &now {
            let changed = self.seen.get(name) != Some(stamp);
            let path = dir.join(name);
            let bytes = if changed || !self.good.contains_key(name) {
                match std::fs::read(&path) {
                    Ok(b) if b.len() <= MAX_FILE_BYTES => Some(b),
                    _ => None,
                }
            } else {
                None
            };
            match bytes {
                Some(b) if matches!(parse_theme(name, &b), Parsed::Theme(..)) => {
                    self.warnings.remove(name);
                    self.good.insert(name.clone(), b.clone());
                    files.push((name.clone(), b));
                }
                Some(_) | None if changed => {
                    // The new bytes are refused: keep the last good ones and say so.
                    if let Some(prev) = self.good.get(name) {
                        self.warnings.insert(
                            name.clone(),
                            "The newest save was refused; the last good version is still in use."
                                .into(),
                        );
                        files.push((name.clone(), prev.clone()));
                    } else if let Some(b) = std::fs::read(&path)
                        .ok()
                        .filter(|b| b.len() <= MAX_FILE_BYTES)
                    {
                        // Never good: hand it over so the set reports it as broken.
                        files.push((name.clone(), b));
                    }
                }
                _ => {
                    if let Some(prev) = self.good.get(name) {
                        files.push((name.clone(), prev.clone()));
                    }
                }
            }
        }
        self.good.retain(|k, _| now.contains_key(k));
        self.warnings.retain(|k, _| now.contains_key(k));
        self.seen = now;
        self.primed = true;
        Some(ThemeSet::from_files(&files))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bevy-ui-themes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const OCEAN: &str =
        r##"{"format":1,"id":"ocean","extends":"dark","colors":{"accent":"#7dd3fc"}}"##;

    #[test]
    fn the_config_dir_rule() {
        let abs = |s: &str| Some(std::ffi::OsString::from(s));
        let (xdg, home) = if cfg!(windows) {
            ("C:\\x", "C:\\home")
        } else {
            ("/x", "/home/u")
        };
        assert_eq!(
            config_dir(abs(xdg), abs(xdg), abs(home), None),
            Some(PathBuf::from(xdg))
        );
        assert_eq!(
            config_dir(None, abs(xdg), abs(home), None),
            Some(PathBuf::from(xdg))
        );
        assert_eq!(
            config_dir(None, None, abs(home), None),
            Some(PathBuf::from(home).join(".config"))
        );
        assert_eq!(config_dir(abs("relative"), abs("rel2"), None, None), None);
    }

    #[test]
    fn a_missing_folder_is_an_empty_set_and_never_an_error() {
        let mut w = Watcher::new(Some(PathBuf::from("/definitely/not/here")));
        let set = w.poll().expect("the first poll answers");
        assert!(set.is_empty());
        assert!(w.poll().is_none(), "nothing changed");
    }

    #[test]
    fn a_new_file_shows_and_an_edit_replaces_it() {
        let d = temp("edit");
        std::fs::write(d.join("ocean.json"), OCEAN).unwrap();
        let mut w = Watcher::new(Some(d.clone()));
        let set = w.poll().unwrap();
        assert!(set.get("ocean").is_some());
        assert!(w.poll().is_none());
        // A longer file is a different length even inside one mtime tick.
        std::fs::write(
            d.join("ocean.json"),
            OCEAN
                .replace("7dd3fc", "ff0000")
                .replace("ocean", "ocean-two"),
        )
        .unwrap();
        let set = w.poll().unwrap();
        assert!(set.get("ocean-two").is_some());
        assert!(set.get("ocean").is_none());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_bad_save_keeps_the_last_good_version_and_warns() {
        let d = temp("bad");
        std::fs::write(d.join("ocean.json"), OCEAN).unwrap();
        let mut w = Watcher::new(Some(d.clone()));
        w.poll().unwrap();
        std::fs::write(
            d.join("ocean.json"),
            "{ not json at all, and longer than before",
        )
        .unwrap();
        let set = w.poll().unwrap();
        assert!(set.get("ocean").is_some(), "the good version stays");
        assert!(w.warnings.contains_key("ocean.json"));
        std::fs::write(d.join("ocean.json"), OCEAN.replace("7dd3fc", "7dd3fd")).unwrap();
        w.poll().unwrap();
        assert!(w.warnings.is_empty(), "a good save clears the warning");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_removed_file_leaves_the_set() {
        let d = temp("rm");
        std::fs::write(d.join("ocean.json"), OCEAN).unwrap();
        let mut w = Watcher::new(Some(d.clone()));
        w.poll().unwrap();
        std::fs::remove_file(d.join("ocean.json")).unwrap();
        assert!(w.poll().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn only_json_files_count() {
        let d = temp("ext");
        std::fs::write(d.join("notes.txt"), "x").unwrap();
        std::fs::write(d.join("ocean.json"), OCEAN).unwrap();
        assert_eq!(list(&d).keys().collect::<Vec<_>>(), vec!["ocean.json"]);
        let _ = std::fs::remove_dir_all(d);
    }
}
