//! The font lists of a user theme, resolved against the fonts installed on this machine.
//!
//! A lookup scans the system fonts (once per process) and reads the faces it picks into memory. That is slow, so the plugin runs
//! it on a worker thread and the frame installs the answer with `theme::install_look_fonts_with`. Until the answer arrives the
//! skin's bundled faces stay, so a missing font never blocks a frame or breaks the text.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;
use std::time::Duration;

use bevy_ui_core::skin::Skin;
use bevy_ui_core::usertheme::{FontLists, FontSlot};
use bevy_ui_kit::sysfonts::{self, Deadline, FontCatalog, FontSource, SymbolicFonts};
use bevy_ui_kit::theme::{FontPlan, FontResolver, ResolvedFace as KitFace};

/// Faces read from disk at most per theme.
pub const MAX_FACES: usize = 6;
/// How long one lookup may take, helper processes included.
pub const FONT_DEADLINE: Duration = Duration::from_millis(2500);

fn sys_slot(s: FontSlot) -> sysfonts::Slot {
    match s {
        FontSlot::Ui => sysfonts::Slot::Ui,
        FontSlot::UiSemibold => sysfonts::Slot::UiSemibold,
        FontSlot::Mono => sysfonts::Slot::Mono,
        FontSlot::Serif => sysfonts::Slot::Serif,
        FontSlot::Terminal => sysfonts::Slot::Terminal,
    }
}

fn kit_slot(s: FontSlot) -> bevy_ui_kit::theme::FontSlot {
    use bevy_ui_kit::theme::FontSlot as K;
    match s {
        FontSlot::Ui => K::Ui,
        FontSlot::UiSemibold => K::UiSemibold,
        FontSlot::Mono => K::Mono,
        FontSlot::Serif => K::Serif,
        FontSlot::Terminal => K::Terminal,
    }
}

/// The family of the face compiled into the kit for a slot: what a list falls back to, always last.
pub fn bundled_family(slot: FontSlot, skin: Skin) -> &'static str {
    match slot {
        FontSlot::Ui | FontSlot::UiSemibold | FontSlot::Serif => {
            bevy_ui_kit::theme::bundled_face(skin).0
        }
        FontSlot::Mono | FontSlot::Terminal => "JetBrains Mono",
    }
}

/// A lookup to run: the lists of a theme and the skin whose bundled faces they fall back to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontRequest {
    pub key: u64,
    pub lists: FontLists,
    pub skin: Skin,
}

impl FontRequest {
    pub fn new(lists: FontLists, skin: Skin) -> Self {
        Self {
            key: font_key(&lists, skin),
            lists,
            skin,
        }
    }
}

/// The key of a request: the lists and the skin.
pub fn font_key(lists: &FontLists, skin: Skin) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    lists.hash(&mut h);
    skin.hash(&mut h);
    h.finish()
}

/// The faces a lookup read into memory, by slot and lower case family: the kit's `FontResolver` over bytes already here, so
/// installing fonts on the frame never reads a file.
#[derive(Default, Clone)]
pub struct Preloaded(HashMap<(String, String), KitFace>);

impl FontResolver for Preloaded {
    fn resolve(&self, reference: &str, slot: bevy_ui_kit::theme::FontSlot) -> Option<KitFace> {
        self.0
            .get(&(format!("{slot:?}"), reference.to_lowercase()))
            .cloned()
    }
}

/// The answer to a `FontRequest`.
#[derive(Clone)]
pub struct FontReply {
    pub key: u64,
    /// The families that resolved, per slot, in order (the bundled face is not listed: the kit adds it last).
    pub plan: FontPlan,
    pub faces: Preloaded,
    /// One line per entry that was skipped or substituted.
    pub notes: Vec<String>,
}

impl std::fmt::Debug for FontReply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontReply")
            .field("key", &self.key)
            .field("plan", &self.plan)
            .field("notes", &self.notes)
            .finish()
    }
}

/// Resolve every list of `req` against `catalog` and `symbols`, never past `deadline`, and read the faces that resolved into
/// memory. Never panics and never fails: the worst answer is an empty plan and a note per entry.
pub fn resolve_fonts(
    req: &FontRequest,
    catalog: &dyn FontCatalog,
    symbols: &dyn SymbolicFonts,
    deadline: Deadline,
) -> FontReply {
    let mut plan = FontPlan::default();
    let mut faces = Preloaded::default();
    let mut notes = Vec::new();
    let mut read = 0usize;
    for slot in FontSlot::ALL {
        let Some(list) = req.lists.get(slot) else {
            continue;
        };
        let refs: Vec<&str> = list.iter().map(|r| r.name()).collect();
        let bundled = bundled_family(slot, req.skin);
        let resolved =
            sysfonts::resolve(sys_slot(slot), &refs, bundled, catalog, symbols, deadline);
        notes.extend(resolved.notices());
        let entries = match slot {
            FontSlot::Ui => &mut plan.ui,
            FontSlot::UiSemibold => &mut plan.ui_semibold,
            FontSlot::Mono => &mut plan.mono,
            FontSlot::Serif => &mut plan.serif,
            FontSlot::Terminal => &mut plan.terminal,
        };
        for f in resolved
            .faces
            .iter()
            .filter(|f| f.source == FontSource::System)
        {
            if read >= MAX_FACES {
                notes.push(format!(
                    "{}: \"{}\" skipped (at most {MAX_FACES} faces per theme)",
                    slot.label(),
                    f.family
                ));
                continue;
            }
            let Some(bytes) = f.read_bytes(sysfonts::MAX_FACE_BYTES) else {
                notes.push(format!(
                    "{}: \"{}\" could not be read, skipped",
                    slot.label(),
                    f.family
                ));
                continue;
            };
            read += 1;
            entries.push(f.family.clone());
            faces.0.insert(
                (format!("{:?}", kit_slot(slot)), f.family.to_lowercase()),
                KitFace {
                    name: f.family.clone(),
                    bytes,
                    index: f.index,
                    fixed_pitch: f.monospace,
                },
            );
        }
    }
    FontReply {
        key: req.key,
        plan,
        faces,
        notes,
    }
}

/// Resolve `req` against the fonts of this machine (`BEVY_UI_FONT_DIRS` replaces the scanned folders). The scan runs once.
pub fn resolve_on_this_machine(req: &FontRequest) -> FontReply {
    static CATALOG: OnceLock<sysfonts::FontDbCatalog> = OnceLock::new();
    let catalog = CATALOG.get_or_init(sysfonts::FontDbCatalog::from_env_or_system);
    resolve_fonts(
        req,
        catalog,
        &sysfonts::OsSymbolicFonts,
        Deadline::after(FONT_DEADLINE),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ui_kit::sysfonts::EmptyCatalog;

    struct NoSymbols;
    impl SymbolicFonts for NoSymbols {
        fn candidates(&self, _: sysfonts::Symbolic, _: Deadline) -> Vec<sysfonts::Candidate> {
            Vec::new()
        }
    }

    #[test]
    fn an_empty_catalog_gives_an_empty_plan_and_a_note_per_missing_face() {
        let lists: FontLists = serde_json_lists(r#"{"ui": ["No Such Sans"]}"#);
        let req = FontRequest::new(lists, Skin::Gnome);
        let reply = resolve_fonts(
            &req,
            &EmptyCatalog,
            &NoSymbols,
            Deadline::after(Duration::from_secs(1)),
        );
        assert!(reply.plan.is_empty());
        assert!(!reply.notes.is_empty(), "the missing face is named");
        assert_eq!(reply.key, req.key);
    }

    #[test]
    fn the_key_follows_the_lists_and_the_skin() {
        let a = FontRequest::new(FontLists::default(), Skin::Gnome);
        let b = FontRequest::new(FontLists::default(), Skin::Windows);
        assert_ne!(a.key, b.key);
        assert_eq!(
            a.key,
            FontRequest::new(FontLists::default(), Skin::Gnome).key
        );
    }

    /// Font lists the way a theme file writes them, through the theme parser.
    fn serde_json_lists(fonts: &str) -> FontLists {
        let file = format!(r#"{{"format":1,"id":"t","extends":"dark","fonts":{fonts}}}"#);
        let set =
            bevy_ui_core::usertheme::ThemeSet::from_files(&[("t.json".into(), file.into_bytes())]);
        set.resolve("t").expect("the theme resolves").fonts
    }
}
