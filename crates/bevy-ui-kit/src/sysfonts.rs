//! The font reference resolver of the theming system (`docs/design/bevy/theming-system.md`, section 6a).
//!
//! A theme names fonts, it never carries them. A list of references (`system-ui`, `system-mono`, `system-serif`, or a family name)
//! is tried in order against the installed fonts and the answer is a list of faces: every reference that resolved, in order, and
//! the bundled face of the slot last (always, so a list never ends empty). Every reference that did not resolve becomes a
//! substitution with a one-line notice, for example `UI font: "SF Pro Text" not found, using Inter`.
//!
//! Rules:
//! - A system font is never bundled, copied or written anywhere. A resolved face holds a path and a face index; the bytes are read
//!   on demand with [`ResolvedFace::read_bytes`] (capped at [`MAX_FACE_BYTES`]) into process memory only.
//! - The installed fonts come from a [`FontCatalog`] (the real one is [`FontDbCatalog`], built on `fontdb`; a test passes an empty
//!   or a fake one). `BEVY_UI_FONT_DIRS` (a list of directories, `:` on Unix and `;` on Windows) replaces the scanned
//!   directories, for tests and for people. Collections (`.ttc`) are allowed: the face index travels with the path.
//! - The symbolic names come from a [`SymbolicFonts`] (the real one is [`OsSymbolicFonts`]). On Linux it asks the settings portal,
//!   then `gsettings`, then `fc-match`, each as a child process with a short timeout; so call [`resolve`] from a worker thread or
//!   off-frame, never from the UI frame. Every function that can wait takes a [`Deadline`] and returns what it has when it passes.
//! - A slot that needs a monospace face (`Mono`, `Terminal`) skips a proportional one with a notice, so cell metrics stay valid.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The environment variable that replaces the scanned font directories.
pub const FONT_DIRS_ENV: &str = "BEVY_UI_FONT_DIRS";
/// The largest face file read into memory (20 MB, spec section 6a).
pub const MAX_FACE_BYTES: u64 = 20 * 1024 * 1024;
/// Entries read from one list; further entries are dropped with a notice.
pub const MAX_REFS: usize = 6;
/// Characters read from one entry.
pub const MAX_REF_CHARS: usize = 80;
/// How long one helper process (gdbus, gsettings, fc-match) may run.
const HELPER_TIMEOUT: Duration = Duration::from_millis(400);

/// A point in time after which a lookup stops waiting and answers with what it has.
#[derive(Clone, Copy, Debug)]
pub struct Deadline(Instant);

impl Deadline {
    pub fn after(d: Duration) -> Self {
        Self(Instant::now() + d)
    }

    pub fn remaining(&self) -> Duration {
        self.0.saturating_duration_since(Instant::now())
    }

    pub fn expired(&self) -> bool {
        self.remaining().is_zero()
    }
}

/// Where a resolved face comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontSource {
    /// Installed on this machine; read at runtime.
    System,
    /// Compiled into the app (the bundled face of the slot).
    Bundled,
}

/// The font lists of a theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Ui,
    UiSemibold,
    Mono,
    Serif,
    Terminal,
}

impl Slot {
    /// The label a notice starts with.
    pub fn label(self) -> &'static str {
        match self {
            Slot::Ui => "UI font",
            Slot::UiSemibold => "UI semibold font",
            Slot::Mono => "Mono font",
            Slot::Serif => "Serif font",
            Slot::Terminal => "Terminal font",
        }
    }

    /// True for the slots whose faces must be monospace.
    pub fn needs_monospace(self) -> bool {
        matches!(self, Slot::Mono | Slot::Terminal)
    }
}

/// The three symbolic names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbolic {
    Ui,
    Mono,
    Serif,
}

impl Symbolic {
    /// `system-ui`, `system-mono` or `system-serif` (case-insensitive); anything else is a family name.
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "system-ui" => Some(Symbolic::Ui),
            "system-mono" => Some(Symbolic::Mono),
            "system-serif" => Some(Symbolic::Serif),
            _ => None,
        }
    }
}

/// One thing a symbolic name can stand for on this OS: an installed family or a file at a known path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Candidate {
    Family(String),
    File(PathBuf),
}

/// A face found in the installed fonts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogFace {
    pub family: String,
    pub path: PathBuf,
    /// The face index inside the file (non-zero only in a `.ttc` collection).
    pub index: u32,
    /// The fixed-pitch flag of the face, as the catalog knows it.
    pub monospace: bool,
}

/// The installed fonts. Injectable: [`FontDbCatalog`] is the real one, a test passes [`EmptyCatalog`] or its own.
pub trait FontCatalog {
    /// The regular face of a family (names compare case-insensitively).
    fn find_family(&self, family: &str) -> Option<CatalogFace>;
    /// The first face of a font file at a known path.
    fn find_file(&self, path: &Path) -> Option<CatalogFace>;
    /// Whether `face` is monospace. The default trusts the flag; the real catalog also measures advances.
    fn is_monospace(&self, face: &CatalogFace) -> bool {
        face.monospace
    }
    fn is_empty(&self) -> bool;
}

/// The symbolic names of this OS. Injectable the same way.
pub trait SymbolicFonts {
    /// The candidates for `which`, best first. May run helper processes, bounded by `deadline`.
    fn candidates(&self, which: Symbolic, deadline: Deadline) -> Vec<Candidate>;
}

/// A catalog with no fonts (the headless and the "emptied database" case).
pub struct EmptyCatalog;

impl FontCatalog for EmptyCatalog {
    fn find_family(&self, _: &str) -> Option<CatalogFace> {
        None
    }
    fn find_file(&self, _: &Path) -> Option<CatalogFace> {
        None
    }
    fn is_empty(&self) -> bool {
        true
    }
}

/// A resolved face. The bytes are not held: call [`ResolvedFace::read_bytes`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedFace {
    pub family: String,
    /// The font file (`None` for the bundled face; the kit holds its bytes).
    pub path: Option<PathBuf>,
    pub index: u32,
    pub source: FontSource,
    pub monospace: bool,
}

impl ResolvedFace {
    /// Reads the file into memory, at most `cap` bytes. `None` for a bundled face, a missing file or a file over the cap.
    pub fn read_bytes(&self, cap: u64) -> Option<Vec<u8>> {
        let path = self.path.as_ref()?;
        let len = std::fs::metadata(path).ok()?.len();
        if len > cap {
            return None;
        }
        std::fs::read(path).ok()
    }
}

/// Why a reference was not used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    NotFound,
    NotMonospace,
    /// The deadline passed before this entry was tried.
    Deadline,
    /// The list was longer than [`MAX_REFS`].
    TooMany,
}

/// One reference that was not used: what was asked, what the slot uses instead, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Substitution {
    pub slot: Slot,
    pub wanted: String,
    pub got: String,
    pub why: Why,
}

impl Substitution {
    /// The one-line notice, for example `UI font: "SF Pro Text" not found, using Inter`.
    pub fn notice(&self) -> String {
        let label = self.slot.label();
        let (w, g) = (&self.wanted, &self.got);
        match self.why {
            Why::NotFound => format!("{label}: \"{w}\" not found, using {g}"),
            Why::NotMonospace => format!("{label}: \"{w}\" is not monospace, skipped, using {g}"),
            Why::Deadline => format!("{label}: \"{w}\" skipped (lookup timed out), using {g}"),
            Why::TooMany => {
                format!("{label}: \"{w}\" skipped (at most {MAX_REFS} entries), using {g}")
            }
        }
    }
}

/// The result for one slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedFonts {
    pub slot: Slot,
    /// The faces in order; the last one is always the bundled face.
    pub faces: Vec<ResolvedFace>,
    pub substitutions: Vec<Substitution>,
}

impl ResolvedFonts {
    pub fn notices(&self) -> Vec<String> {
        self.substitutions
            .iter()
            .map(Substitution::notice)
            .collect()
    }

    /// The first face (what the slot draws with).
    pub fn first(&self) -> &ResolvedFace {
        &self.faces[0]
    }
}

enum Outcome {
    System(ResolvedFace),
    Bundled,
    Miss(String, Why),
}

/// Resolves `refs` for `slot`. `bundled` is the family of the face compiled into the app for this slot (`"Inter"`, `"JetBrains
/// Mono"`); a reference equal to it names that bundled face. Never fails and never panics: the worst answer is the bundled face
/// alone with a notice per reference. A reference after a bundled one is still tried and sits before it, because the bundled face
/// is always last.
pub fn resolve<S: AsRef<str>>(
    slot: Slot,
    refs: &[S],
    bundled: &str,
    catalog: &dyn FontCatalog,
    symbols: &dyn SymbolicFonts,
    deadline: Deadline,
) -> ResolvedFonts {
    let mut outcomes: Vec<Outcome> = Vec::new();
    for (i, r) in refs.iter().enumerate() {
        let text: String = r.as_ref().trim().chars().take(MAX_REF_CHARS).collect();
        if text.is_empty() {
            continue;
        }
        if i >= MAX_REFS {
            outcomes.push(Outcome::Miss(text, Why::TooMany));
            continue;
        }
        if deadline.expired() {
            outcomes.push(Outcome::Miss(text, Why::Deadline));
            continue;
        }
        if text.eq_ignore_ascii_case(bundled) {
            outcomes.push(Outcome::Bundled);
            continue;
        }
        let (found, saw_proportional) = match Symbolic::parse(&text) {
            Some(which) => {
                let mut saw = false;
                let mut found = None;
                for c in symbols.candidates(which, deadline) {
                    let face = match &c {
                        Candidate::Family(f) => catalog.find_family(f),
                        Candidate::File(p) => catalog.find_file(p),
                    };
                    if let Some(face) = face {
                        if slot.needs_monospace() && !catalog.is_monospace(&face) {
                            saw = true;
                            continue;
                        }
                        found = Some(face);
                        break;
                    }
                }
                (found, saw)
            }
            None => match catalog.find_family(&text) {
                Some(face) if slot.needs_monospace() && !catalog.is_monospace(&face) => {
                    (None, true)
                }
                other => (other, false),
            },
        };
        match found {
            Some(face) => {
                let monospace = catalog.is_monospace(&face);
                outcomes.push(Outcome::System(ResolvedFace {
                    family: face.family,
                    path: Some(face.path),
                    index: face.index,
                    source: FontSource::System,
                    monospace,
                }));
            }
            None => outcomes.push(Outcome::Miss(
                text,
                if saw_proportional {
                    Why::NotMonospace
                } else {
                    Why::NotFound
                },
            )),
        }
    }

    let bundled_face = ResolvedFace {
        family: bundled.to_string(),
        path: None,
        index: 0,
        source: FontSource::Bundled,
        monospace: slot.needs_monospace(),
    };
    let mut faces: Vec<ResolvedFace> = Vec::new();
    let mut substitutions = Vec::new();
    for (i, o) in outcomes.iter().enumerate() {
        match o {
            Outcome::System(f) => {
                if !faces.iter().any(|g| g.path == f.path && g.index == f.index) {
                    faces.push(f.clone());
                }
            }
            Outcome::Bundled => {}
            Outcome::Miss(wanted, why) => {
                // What the slot falls to: the next reference that resolved, else the bundled face.
                let got = outcomes[i + 1..]
                    .iter()
                    .find_map(|n| match n {
                        Outcome::System(f) => Some(f.family.clone()),
                        Outcome::Bundled => Some(bundled.to_string()),
                        Outcome::Miss(..) => None,
                    })
                    .unwrap_or_else(|| bundled.to_string());
                substitutions.push(Substitution {
                    slot,
                    wanted: wanted.clone(),
                    got,
                    why: *why,
                });
            }
        }
    }
    faces.push(bundled_face);
    ResolvedFonts {
        slot,
        faces,
        substitutions,
    }
}

// ---------------------------------------------------------------------------------------------------------------------------
// The real catalog, on fontdb.

/// The installed fonts as `fontdb` scans them.
pub struct FontDbCatalog {
    db: fontdb::Database,
}

impl FontDbCatalog {
    /// A catalog of exactly these directories (an empty list gives an empty catalog). Collections are included.
    pub fn from_dirs(dirs: &[PathBuf]) -> Self {
        let mut db = fontdb::Database::new();
        for d in dirs {
            db.load_fonts_dir(d);
        }
        Self { db }
    }

    /// The machine's fonts, or the directories of `BEVY_UI_FONT_DIRS` when that variable is set (an empty value is an empty
    /// catalog). Scans the disk: call it off the frame.
    pub fn from_env_or_system() -> Self {
        match std::env::var(FONT_DIRS_ENV) {
            Ok(v) => Self::from_dirs(&dirs_from_value(&v)),
            Err(_) => {
                let mut db = fontdb::Database::new();
                db.load_system_fonts();
                Self { db }
            }
        }
    }

    pub fn len(&self) -> usize {
        self.db.len()
    }

    pub fn is_empty(&self) -> bool {
        self.db.is_empty()
    }

    fn to_face(info: &fontdb::FaceInfo) -> Option<CatalogFace> {
        let path = match &info.source {
            fontdb::Source::File(p) => p.clone(),
            _ => return None,
        };
        let family = info.families.first().map(|(n, _)| n.clone())?;
        Some(CatalogFace {
            family,
            path,
            index: info.index,
            monospace: info.monospaced,
        })
    }

    /// The best regular face among those of `family`: upright, normal width, weight nearest 400.
    fn best<'a>(
        &'a self,
        faces: impl Iterator<Item = &'a fontdb::FaceInfo>,
    ) -> Option<CatalogFace> {
        faces
            .filter(|f| matches!(f.source, fontdb::Source::File(_)))
            .min_by_key(|f| {
                (
                    f.style != fontdb::Style::Normal,
                    f.stretch != fontdb::Stretch::Normal,
                    (i32::from(f.weight.0) - 400).abs(),
                )
            })
            .and_then(Self::to_face)
    }
}

impl FontCatalog for FontDbCatalog {
    fn find_family(&self, family: &str) -> Option<CatalogFace> {
        self.best(self.db.faces().filter(|f| {
            f.families
                .iter()
                .any(|(n, _)| n.eq_ignore_ascii_case(family))
        }))
    }

    fn find_file(&self, path: &Path) -> Option<CatalogFace> {
        let mut db = fontdb::Database::new();
        db.load_font_file(path).ok()?;
        self.best(db.faces())
    }

    fn is_monospace(&self, face: &CatalogFace) -> bool {
        if face.monospace {
            return true;
        }
        match std::fs::metadata(&face.path) {
            Ok(m) if m.len() <= MAX_FACE_BYTES => {}
            _ => return false,
        }
        std::fs::read(&face.path)
            .ok()
            .is_some_and(|bytes| advances_match(&bytes, face.index))
    }

    fn is_empty(&self) -> bool {
        self.db.is_empty()
    }
}

/// The directories of a `BEVY_UI_FONT_DIRS` value (`:` separated on Unix, `;` on Windows; empty parts dropped).
pub fn dirs_from_value(value: &str) -> Vec<PathBuf> {
    std::env::split_paths(value)
        .filter(|p| !p.as_os_str().is_empty())
        .collect()
}

/// The measure of the spec: a face is monospace when the advance of `i` equals the advance of `M`.
pub fn advances_match(bytes: &[u8], index: u32) -> bool {
    let Ok(face) = ttf_parser::Face::parse(bytes, index) else {
        return false;
    };
    let adv = |c: char| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g));
    match (adv('i'), adv('M')) {
        (Some(i), Some(m)) => i == m,
        _ => false,
    }
}

// ---------------------------------------------------------------------------------------------------------------------------
// The real symbolic names, per OS.

/// The symbolic names of the OS this binary runs on.
pub struct OsSymbolicFonts;

impl SymbolicFonts for OsSymbolicFonts {
    fn candidates(&self, which: Symbolic, deadline: Deadline) -> Vec<Candidate> {
        if cfg!(target_os = "macos") {
            mac_candidates(which)
        } else if cfg!(target_os = "windows") {
            let windir = std::env::var_os("WINDIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("C:\\Windows"));
            windows_candidates(which, &windir)
        } else {
            linux_candidates(which, &linux_answers(which, deadline))
        }
    }
}

fn fam(s: &str) -> Candidate {
    Candidate::Family(s.to_string())
}

/// macOS: SF Pro (the family names, then the files `system_face_paths` already uses), SF Mono then Menlo, New York then Georgia.
pub fn mac_candidates(which: Symbolic) -> Vec<Candidate> {
    let dir = Path::new("/System/Library/Fonts");
    match which {
        Symbolic::Ui => vec![
            fam("SF Pro Text"),
            fam("SF Pro"),
            Candidate::File(dir.join("SFNS.ttf")),
            Candidate::File(dir.join("SFNSText.ttf")),
            fam("Helvetica Neue"),
        ],
        Symbolic::Mono => vec![
            fam("SF Mono"),
            Candidate::File(dir.join("SFNSMono.ttf")),
            fam("Menlo"),
        ],
        Symbolic::Serif => vec![fam("New York"), fam("Georgia"), fam("Times New Roman")],
    }
}

/// Windows: Segoe UI Variable then Segoe UI, Cascadia Mono then Consolas, Cambria then Georgia (`windir` is `%WINDIR%`).
pub fn windows_candidates(which: Symbolic, windir: &Path) -> Vec<Candidate> {
    let fonts = windir.join("Fonts");
    match which {
        Symbolic::Ui => vec![
            fam("Segoe UI Variable"),
            fam("Segoe UI Variable Text"),
            Candidate::File(fonts.join("SegUIVar.ttf")),
            fam("Segoe UI"),
            Candidate::File(fonts.join("segoeui.ttf")),
        ],
        Symbolic::Mono => vec![fam("Cascadia Mono"), fam("Consolas")],
        Symbolic::Serif => vec![fam("Cambria"), fam("Georgia"), fam("Times New Roman")],
    }
}

/// Linux: what the desktop answered (`answers`, best first, already parsed), then fixed defaults, so a bare system still resolves.
pub fn linux_candidates(which: Symbolic, answers: &[String]) -> Vec<Candidate> {
    let defaults: &[&str] = match which {
        Symbolic::Ui => &["Cantarell", "Noto Sans", "DejaVu Sans", "Liberation Sans"],
        Symbolic::Mono => &["DejaVu Sans Mono", "Liberation Mono", "Noto Sans Mono"],
        Symbolic::Serif => &["DejaVu Serif", "Noto Serif", "Liberation Serif"],
    };
    answers
        .iter()
        .map(String::as_str)
        .chain(defaults.iter().copied())
        .map(fam)
        .collect()
}

/// The text inside the outermost single quotes of a `gsettings` or portal answer: `'Ubuntu Sans 11'` and `(<<'Ubuntu Sans 11'>>,)`.
pub fn parse_quoted(s: &str) -> Option<String> {
    let start = s.find('\'')? + 1;
    let end = s.rfind('\'')?;
    (end > start).then(|| s[start..end].to_string())
}

/// Family candidates of a GNOME font string `"Noto Sans Medium 10"`: the size is dropped, then trailing words one at a time
/// (`Noto Sans Medium`, `Noto Sans`, `Noto`), so a style word does not hide the family.
pub fn font_name_candidates(s: &str) -> Vec<String> {
    let mut words: Vec<&str> = s.split_whitespace().collect();
    if words.last().is_some_and(|w| w.parse::<f32>().is_ok()) {
        words.pop();
    }
    (1..=words.len())
        .rev()
        .map(|n| words[..n].join(" "))
        .collect()
}

/// The first line of a fontconfig `%{family}` answer: `"Noto Sans"`, or the first of `"A,B"`.
pub fn parse_fc_family(s: &str) -> Option<String> {
    let line = s.lines().next()?.split(',').next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// The desktop's answer for `which`, as family candidates: settings portal, else `gsettings`, else `fc-match`. Serif has no
/// desktop key; only `fc-match` answers it.
fn linux_answers(which: Symbolic, deadline: Deadline) -> Vec<String> {
    let key = match which {
        Symbolic::Ui => Some("font-name"),
        Symbolic::Mono => Some("monospace-font-name"),
        Symbolic::Serif => None,
    };
    if let Some(key) = key {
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
                "org.gnome.desktop.interface",
                key,
            ],
            deadline,
        )
        .and_then(|o| parse_quoted(&o));
        let name = portal.or_else(|| {
            run_helper(
                "gsettings",
                &["get", "org.gnome.desktop.interface", key],
                deadline,
            )
            .and_then(|o| parse_quoted(&o))
        });
        if let Some(name) = name {
            return font_name_candidates(&name);
        }
    }
    let pattern = match which {
        Symbolic::Ui => "sans-serif",
        Symbolic::Mono => "monospace",
        Symbolic::Serif => "serif",
    };
    run_helper("fc-match", &["-f", "%{family}", pattern], deadline)
        .and_then(|o| parse_fc_family(&o))
        .into_iter()
        .collect()
}

/// Runs a helper with no stdin, captures stdout, and kills it at the earlier of [`HELPER_TIMEOUT`] and the deadline. `None` on a
/// spawn error, a timeout or a non-zero exit. Never blocks past the timeout.
pub fn run_helper(program: &str, args: &[&str], deadline: Deadline) -> Option<String> {
    let limit = HELPER_TIMEOUT.min(deadline.remaining());
    if limit.is_zero() {
        return None;
    }
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                let mut out = String::new();
                child
                    .stdout
                    .take()?
                    .take(64 * 1024)
                    .read_to_string(&mut out)
                    .ok()?;
                return Some(out);
            }
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(4)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A catalog built from a table: family (lower case) to (path, monospace).
    struct Fake(HashMap<String, CatalogFace>);

    impl Fake {
        fn new(items: &[(&str, &str, bool)]) -> Self {
            Self(
                items
                    .iter()
                    .map(|(f, p, m)| {
                        (
                            f.to_ascii_lowercase(),
                            CatalogFace {
                                family: f.to_string(),
                                path: PathBuf::from(p),
                                index: 0,
                                monospace: *m,
                            },
                        )
                    })
                    .collect(),
            )
        }
    }

    impl FontCatalog for Fake {
        fn find_family(&self, f: &str) -> Option<CatalogFace> {
            self.0.get(&f.to_ascii_lowercase()).cloned()
        }
        fn find_file(&self, _: &Path) -> Option<CatalogFace> {
            None
        }
        fn is_empty(&self) -> bool {
            self.0.is_empty()
        }
    }

    struct FakeSymbols(Vec<Candidate>);

    impl SymbolicFonts for FakeSymbols {
        fn candidates(&self, _: Symbolic, _: Deadline) -> Vec<Candidate> {
            self.0.clone()
        }
    }

    fn later() -> Deadline {
        Deadline::after(Duration::from_secs(5))
    }

    /// A directory that exists and holds no fonts.
    fn empty_dir() -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("bevy-ui-sysfonts-empty-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn unknown_then_bundled_name_gives_inter_and_the_exact_notice() {
        let r = resolve(
            Slot::Ui,
            &["No Such Sans", "Inter"],
            "Inter",
            &EmptyCatalog,
            &FakeSymbols(vec![]),
            later(),
        );
        assert_eq!(r.faces.len(), 1);
        assert_eq!(r.first().family, "Inter");
        assert_eq!(r.first().source, FontSource::Bundled);
        assert_eq!(r.substitutions.len(), 1);
        assert_eq!(r.substitutions[0].wanted, "No Such Sans");
        assert_eq!(r.substitutions[0].got, "Inter");
        assert_eq!(
            r.notices(),
            vec![r#"UI font: "No Such Sans" not found, using Inter"#.to_string()]
        );
    }

    #[test]
    fn the_task_example_notice_text() {
        let r = resolve(
            Slot::Ui,
            &["SF Pro Text"],
            "Inter",
            &EmptyCatalog,
            &FakeSymbols(vec![]),
            later(),
        );
        assert_eq!(
            r.notices(),
            vec![r#"UI font: "SF Pro Text" not found, using Inter"#.to_string()]
        );
    }

    #[test]
    fn empty_database_falls_back_to_bundled_without_panic() {
        // A real fontdb catalog over an empty directory, and over no directory at all.
        for cat in [
            FontDbCatalog::from_dirs(&[empty_dir()]),
            FontDbCatalog::from_dirs(&[]),
        ] {
            assert!(cat.is_empty());
            let symbols = FakeSymbols(vec![fam("DejaVu Sans")]);
            let r = resolve(Slot::Ui, &["system-ui"], "Inter", &cat, &symbols, later());
            assert_eq!(r.faces.len(), 1);
            assert_eq!(r.first().source, FontSource::Bundled);
            assert_eq!(r.first().family, "Inter");
            assert_eq!(
                r.notices(),
                vec![r#"UI font: "system-ui" not found, using Inter"#.to_string()]
            );
        }
    }

    #[test]
    fn an_empty_list_is_just_the_bundled_face_and_no_notice() {
        let none: [&str; 0] = [];
        let r = resolve(
            Slot::Mono,
            &none,
            "JetBrains Mono",
            &EmptyCatalog,
            &FakeSymbols(vec![]),
            later(),
        );
        assert_eq!(r.faces.len(), 1);
        assert!(r.first().monospace);
        assert!(r.substitutions.is_empty());
    }

    #[test]
    fn order_is_kept_and_bundled_is_last() {
        let cat = Fake::new(&[("Alpha", "/f/a.ttf", false), ("Beta", "/f/b.ttf", false)]);
        let r = resolve(
            Slot::Ui,
            &["beta", "Missing", "ALPHA"],
            "Inter",
            &cat,
            &FakeSymbols(vec![]),
            later(),
        );
        let names: Vec<_> = r.faces.iter().map(|f| f.family.as_str()).collect();
        assert_eq!(names, ["Beta", "Alpha", "Inter"]);
        assert_eq!(r.faces[0].source, FontSource::System);
        // The miss falls to the next resolved reference, not to the bundled face.
        assert_eq!(
            r.notices(),
            vec![r#"UI font: "Missing" not found, using Alpha"#.to_string()]
        );
    }

    #[test]
    fn a_proportional_face_for_the_terminal_is_skipped_with_a_notice() {
        let cat = Fake::new(&[
            ("Prop Sans", "/f/p.ttf", false),
            ("Fixed Mono", "/f/m.ttf", true),
        ]);
        let r = resolve(
            Slot::Terminal,
            &["Prop Sans", "Fixed Mono"],
            "JetBrains Mono",
            &cat,
            &FakeSymbols(vec![]),
            later(),
        );
        let names: Vec<_> = r.faces.iter().map(|f| f.family.as_str()).collect();
        assert_eq!(names, ["Fixed Mono", "JetBrains Mono"]);
        assert_eq!(
            r.notices(),
            vec![
                r#"Terminal font: "Prop Sans" is not monospace, skipped, using Fixed Mono"#
                    .to_string()
            ]
        );
        // The same face in a UI slot is fine.
        let ui = resolve(
            Slot::Ui,
            &["Prop Sans"],
            "Inter",
            &cat,
            &FakeSymbols(vec![]),
            later(),
        );
        assert_eq!(ui.first().family, "Prop Sans");
        assert!(ui.substitutions.is_empty());
    }

    #[test]
    fn system_ui_in_the_terminal_slot_skips_a_proportional_answer_and_takes_the_next_candidate() {
        let cat = Fake::new(&[
            ("Prop Sans", "/f/p.ttf", false),
            ("Fixed Mono", "/f/m.ttf", true),
        ]);
        let symbols = FakeSymbols(vec![fam("Prop Sans"), fam("Fixed Mono")]);
        let r = resolve(
            Slot::Terminal,
            &["system-ui"],
            "JetBrains Mono",
            &cat,
            &symbols,
            later(),
        );
        assert_eq!(r.first().family, "Fixed Mono");
        assert!(r.substitutions.is_empty());
        let only_prop = FakeSymbols(vec![fam("Prop Sans")]);
        let r = resolve(
            Slot::Terminal,
            &["system-ui"],
            "JetBrains Mono",
            &cat,
            &only_prop,
            later(),
        );
        assert_eq!(r.first().source, FontSource::Bundled);
        assert_eq!(r.substitutions[0].why, Why::NotMonospace);
    }

    #[test]
    fn entries_over_six_and_an_expired_deadline_are_skipped_with_notices() {
        let names = ["a", "b", "c", "d", "e", "f", "g"];
        let r = resolve(
            Slot::Ui,
            &names,
            "Inter",
            &EmptyCatalog,
            &FakeSymbols(vec![]),
            later(),
        );
        assert_eq!(
            r.substitutions
                .iter()
                .filter(|s| s.why == Why::TooMany)
                .count(),
            1
        );
        let gone = Deadline::after(Duration::ZERO);
        let r = resolve(
            Slot::Ui,
            &["x"],
            "Inter",
            &EmptyCatalog,
            &FakeSymbols(vec![]),
            gone,
        );
        assert_eq!(r.substitutions[0].why, Why::Deadline);
        assert_eq!(r.first().source, FontSource::Bundled);
    }

    #[test]
    fn system_ui_resolves_to_a_real_face_on_this_machine() {
        let cat = FontDbCatalog::from_env_or_system();
        if cat.is_empty() {
            eprintln!("no fonts installed on this machine; skipped");
            return;
        }
        let r = resolve(
            Slot::Ui,
            &["system-ui"],
            "Inter",
            &cat,
            &OsSymbolicFonts,
            Deadline::after(Duration::from_secs(5)),
        );
        let face = r.first();
        if face.source == FontSource::Bundled {
            // Only acceptable when no UI default exists at all: every default candidate and the desktop answer are absent.
            let any = ["DejaVu Sans", "Noto Sans", "Liberation Sans", "Cantarell"]
                .iter()
                .any(|f| cat.find_family(f).is_some());
            assert!(
                !any,
                "system-ui fell back to Inter although {:?} is installed",
                r.notices()
            );
            return;
        }
        assert_eq!(face.source, FontSource::System);
        let path = face.path.as_ref().expect("a system face has a path");
        assert!(path.exists(), "{path:?} does not exist");
        let bytes = face.read_bytes(MAX_FACE_BYTES).expect("the face reads");
        assert!(
            ttf_parser::Face::parse(&bytes, face.index).is_ok(),
            "{path:?} does not parse as a font"
        );
        assert_eq!(r.faces.last().unwrap().source, FontSource::Bundled);
    }

    #[test]
    fn the_real_catalog_finds_a_monospace_face_by_flag_or_measure() {
        let cat = FontDbCatalog::from_env_or_system();
        let Some(face) = cat.find_family("DejaVu Sans Mono") else {
            return;
        };
        assert!(cat.is_monospace(&face));
        let bytes = face
            .path
            .exists()
            .then(|| std::fs::read(&face.path).unwrap())
            .unwrap();
        assert!(advances_match(&bytes, face.index));
        if let Some(prop) = cat.find_family("DejaVu Sans") {
            assert!(!cat.is_monospace(&prop));
        }
    }

    #[test]
    fn font_dirs_value_splits_and_drops_empties() {
        let sep = if cfg!(windows) { ';' } else { ':' };
        let v = format!("/a{sep}{sep}/b");
        assert_eq!(
            dirs_from_value(&v),
            vec![PathBuf::from("/a"), PathBuf::from("/b")]
        );
        assert!(dirs_from_value("").is_empty());
    }

    #[test]
    fn answers_parse() {
        assert_eq!(
            parse_quoted("'Ubuntu Sans 11'\n").as_deref(),
            Some("Ubuntu Sans 11")
        );
        assert_eq!(
            parse_quoted("(<<'Noto Sans Medium 10'>>,)\n").as_deref(),
            Some("Noto Sans Medium 10")
        );
        assert_eq!(parse_quoted("nothing"), None);
        assert_eq!(
            font_name_candidates("Noto Sans Medium 10"),
            ["Noto Sans Medium", "Noto Sans", "Noto"]
        );
        assert_eq!(font_name_candidates("Cantarell"), ["Cantarell"]);
        assert_eq!(
            parse_fc_family("Noto Sans,Noto Sans Display\n").as_deref(),
            Some("Noto Sans")
        );
        assert_eq!(parse_fc_family(""), None);
    }

    #[test]
    fn per_os_candidates_name_the_spec_faces() {
        assert_eq!(mac_candidates(Symbolic::Ui)[0], fam("SF Pro Text"));
        assert_eq!(mac_candidates(Symbolic::Mono)[0], fam("SF Mono"));
        assert_eq!(
            windows_candidates(Symbolic::Ui, Path::new("C:\\Windows"))[0],
            fam("Segoe UI Variable")
        );
        assert_eq!(
            windows_candidates(Symbolic::Mono, Path::new("C:\\Windows"))[0],
            fam("Cascadia Mono")
        );
        let l = linux_candidates(Symbolic::Mono, &["Ubuntu Sans Mono".to_string()]);
        assert_eq!(l[0], fam("Ubuntu Sans Mono"));
        assert!(l.len() > 1, "defaults follow the desktop answer");
    }

    #[test]
    fn a_helper_that_hangs_is_killed_at_the_timeout() {
        if !cfg!(unix) {
            return;
        }
        let t = Instant::now();
        let out = run_helper("sleep", &["5"], Deadline::after(Duration::from_secs(5)));
        assert!(out.is_none());
        assert!(
            t.elapsed() < Duration::from_secs(2),
            "took {:?}",
            t.elapsed()
        );
        assert!(run_helper("sleep", &["5"], Deadline::after(Duration::ZERO)).is_none());
    }
}
