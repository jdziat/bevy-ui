//! Key map ported from keys.ts and cc/keymap.ts (task R4).
//!
//! A `Chord` is a key name plus four modifiers, independent of any UI crate. A `KeyEvent` is what the
//! window reports for a press: the typed `key` and the physical `code` (web names such as `Digit3`, `KeyJ`,
//! `Comma`), so a layout where Shift or Option changes the typed character still finds the right chord.
//!
//! The file holds four things:
//! - the platform rules for the app chord (Ctrl+Shift on Windows and Linux, Cmd on macOS), the palette key,
//!   the agent jump (Alt+digit, Option on macOS), and how each is written for a person;
//! - `APP_CHORDS`, the one table from an app chord key to a menu action id;
//! - the command view key table (`COMMAND_KEYS`) with its clash, hint and dispatch rules;
//! - `shortcuts`, the table of every shortcut with its action id and where it is active, which the key sheet
//!   and the Settings Shortcuts tab are drawn from.

use std::collections::BTreeSet;

/// The two key conventions the app has: Cmd on macOS, Ctrl+Shift everywhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Other,
}

impl Platform {
    /// `boot.platform` is "macos" on a Mac; any other value is the Ctrl+Shift convention.
    pub fn from_name(name: &str) -> Platform {
        if name == "macos" {
            Platform::MacOs
        } else {
            Platform::Other
        }
    }
}

/// A key and the modifiers held with it. `key` is canonical: lower case, `space` and `esc` for the named keys.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Chord {
    pub key: String,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

fn canonical(k: &str) -> String {
    let l = k.to_lowercase();
    match l.as_str() {
        " " => "space".to_string(),
        "escape" => "esc".to_string(),
        _ => l,
    }
}

impl Chord {
    /// A chord of this key with no modifier.
    pub fn plain(key: &str) -> Chord {
        Chord {
            key: canonical(key),
            shift: false,
            ctrl: false,
            alt: false,
            meta: false,
        }
    }

    /// Parse "Shift+A" into a chord. The key part is compared case-insensitively; a trailing "+" is the plus key.
    pub fn parse(keys: &str) -> Chord {
        let parts: Vec<&str> = keys.split('+').collect();
        let last = parts[parts.len() - 1];
        let key = if last.is_empty() { "+" } else { last };
        let mods = &parts[..parts.len() - 1];
        let has = |m: &str| mods.contains(&m);
        Chord {
            key: canonical(key),
            shift: has("Shift"),
            ctrl: has("Ctrl"),
            alt: has("Alt"),
            meta: has("Meta"),
        }
    }

    /// The one rule for "same chord", shared by matching and by the clash check. A punctuation key such as
    /// "?" or "/" already carries Shift in its character on many layouts, so Shift is not compared for it.
    /// Letters and named keys (Space, Enter, Esc) compare Shift exactly.
    pub fn same_as(&self, other: &Chord) -> bool {
        let symbol =
            self.key.chars().count() == 1 && !self.key.chars().all(|c| c.is_ascii_lowercase());
        self.key == other.key
            && (symbol || self.shift == other.shift)
            && self.ctrl == other.ctrl
            && self.alt == other.alt
            && self.meta == other.meta
    }

    /// How the chord is written for a person: `Ctrl+Shift+J` or `Alt+2`, and `⌘J` or `⌥2` on macOS.
    pub fn display(&self, platform: Platform) -> String {
        let key = display_key(&self.key);
        match platform {
            Platform::MacOs => {
                let mut out = String::new();
                if self.ctrl {
                    out.push('⌃');
                }
                if self.alt {
                    out.push('⌥');
                }
                if self.shift {
                    out.push('⇧');
                }
                if self.meta {
                    out.push('⌘');
                }
                out + &key
            }
            Platform::Other => {
                let mut parts: Vec<&str> = Vec::new();
                if self.ctrl {
                    parts.push("Ctrl");
                }
                if self.alt {
                    parts.push("Alt");
                }
                if self.shift {
                    parts.push("Shift");
                }
                if self.meta {
                    parts.push("Meta");
                }
                parts.push(&key);
                parts.join("+")
            }
        }
    }
}

fn display_key(key: &str) -> String {
    match key {
        "space" => "Space".into(),
        "esc" => "Esc".into(),
        "enter" => "Enter".into(),
        "arrowup" => "Up".into(),
        "arrowdown" => "Down".into(),
        "arrowleft" => "Left".into(),
        "arrowright" => "Right".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "tab" => "Tab".into(),
        k if k.len() >= 2 && k.starts_with('f') && k[1..].chars().all(|c| c.is_ascii_digit()) => {
            k.to_uppercase()
        }
        k if k.chars().count() == 1 => k.to_uppercase(),
        k => k.to_string(),
    }
}

/// One key press as the window reports it. `key` is the typed character or name; `code` is the physical key
/// ("Digit3", "KeyJ", "Comma") and may be empty.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyEvent {
    pub key: String,
    pub code: String,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

impl KeyEvent {
    pub fn new(key: &str) -> KeyEvent {
        KeyEvent {
            key: key.to_string(),
            ..KeyEvent::default()
        }
    }
    pub fn code(mut self, code: &str) -> KeyEvent {
        self.code = code.to_string();
        self
    }
    pub fn shift(mut self) -> KeyEvent {
        self.shift = true;
        self
    }
    pub fn ctrl(mut self) -> KeyEvent {
        self.ctrl = true;
        self
    }
    pub fn alt(mut self) -> KeyEvent {
        self.alt = true;
        self
    }
    pub fn meta(mut self) -> KeyEvent {
        self.meta = true;
        self
    }
    /// The chord this press is, with the key canonical.
    pub fn chord(&self) -> Chord {
        Chord {
            key: canonical(&self.key),
            shift: self.shift,
            ctrl: self.ctrl,
            alt: self.alt,
            meta: self.meta,
        }
    }
}

// ---------- keys.ts ----------

/// How a shortcut is written for this platform: Ctrl+Shift+J, or ⌘J on macOS.
pub fn shortcut(platform: Platform, key: &str) -> String {
    match platform {
        Platform::MacOs => format!("⌘{key}"),
        Platform::Other => format!("Ctrl+Shift+{key}"),
    }
}

/// How a text size chord is written: Ctrl+Alt+Shift+= on Windows and Linux, ⌥⌘= on macOS (the app chord with Alt added).
pub fn alt_shortcut(platform: Platform, key: &str) -> String {
    let mut c = Chord {
        alt: true,
        ..Chord::plain(key)
    };
    match platform {
        Platform::MacOs => c.meta = true,
        Platform::Other => {
            c.ctrl = true;
            c.shift = true;
        }
    }
    c.display(platform)
}

/// How the agent jump is written. It is Alt+digit on every platform; Option on macOS. `n` is the digit as
/// typed (1 to 9), while `jump_index` returns the 0-based index (n - 1). A tenth agent gets no hint at all.
pub fn jump_shortcut(platform: Platform, n: i64) -> Option<String> {
    if !(1..=9).contains(&n) {
        return None;
    }
    Some(match platform {
        Platform::MacOs => format!("⌥{n}"),
        Platform::Other => format!("Alt+{n}"),
    })
}

fn one_digit_1_to_9(s: &str) -> Option<usize> {
    let mut it = s.chars();
    match (it.next(), it.next()) {
        (Some(c @ '1'..='9'), None) => Some(c as usize - '0' as usize),
        _ => None,
    }
}

/// The agent index (0 to 8) an Alt+digit chord jumps to. Matching the physical key matters on macOS, where
/// Option+1 reports "¡" in `key` but its `code` is still Digit1. With Shift held, only a key that types a
/// digit counts: AZERTY needs Shift for its digits, while Option+Shift+8 types "°".
pub fn jump_index(e: &KeyEvent) -> Option<usize> {
    if !e.alt || e.ctrl || e.meta {
        return None;
    }
    let n = if e.shift {
        one_digit_1_to_9(&e.key)
    } else {
        e.code
            .strip_prefix("Digit")
            .and_then(one_digit_1_to_9)
            .or_else(|| one_digit_1_to_9(&e.key))
    };
    n.map(|n| n - 1)
}

/// The palette key: Cmd+K on macOS, Ctrl+Shift+P elsewhere.
pub fn palette_key(platform: Platform) -> char {
    match platform {
        Platform::MacOs => 'k',
        Platform::Other => 'p',
    }
}

/// True when the event is the app chord: Cmd on macOS, Ctrl+Shift elsewhere.
pub fn is_app_chord(platform: Platform, e: &KeyEvent) -> bool {
    match platform {
        Platform::MacOs => e.meta && !e.ctrl && !e.alt,
        Platform::Other => e.ctrl && e.shift && !e.alt && !e.meta,
    }
}

/// Whether the press is the app chord with Alt added (Ctrl+Shift+Alt, or Cmd+Option on macOS): the text size chords.
pub fn is_app_alt_chord(platform: Platform, e: &KeyEvent) -> bool {
    match platform {
        Platform::MacOs => e.meta && e.alt && !e.ctrl,
        Platform::Other => e.ctrl && e.shift && e.alt && !e.meta,
    }
}

/// Every key the app chord maps to an action: the menu ids `Menu::run` understands. Both the window shortcut
/// layer and the terminal's key handler read this one table, so a chord either runs an action everywhere or
/// falls through to the shell everywhere, never "blocked but unhandled".
pub const APP_CHORDS: &[(&str, &str)] = &[
    ("k", "palette"),
    ("p", "palette"),
    ("j", "next-up"),
    ("f", "find"),
    ("d", "split-right"),
    ("e", "split-down"),
    ("b", "toggle-sidebar"),
    ("n", "new-agent"),
    ("t", "new-tab"),
    ("w", "close-tab"),
    ("x", "close-agent"),
    ("4", "add-pane"),
    (",", "settings"),
    ("=", "app-zoom-in"),
    ("+", "app-zoom-in"),
    ("-", "app-zoom-out"),
    ("_", "app-zoom-out"),
    ("0", "app-zoom-reset"),
];

/// The text size chords: the zoom keys with Alt added, so Ctrl+Shift+Alt+= on Windows and Linux and Cmd+Option+= on macOS.
/// They are a second table because `is_app_chord` refuses Alt; `app_alt_chord_action` reads this one. Plain Ctrl+Shift+= stays
/// the interface zoom, and Alt+digit stays the agent jump (neither holds Ctrl or Cmd).
pub const APP_ALT_CHORDS: &[(&str, &str)] = &[
    ("=", "app-text-bigger"),
    ("+", "app-text-bigger"),
    ("-", "app-text-smaller"),
    ("_", "app-text-smaller"),
    ("0", "app-text-reset"),
];

/// The pane chords: Alt+Shift with an arrow key moves the keyboard to the neighbouring pane (key, then the action id). They are
/// not in `APP_CHORDS`, which is the Ctrl+Shift (or Cmd) table; `pane_chord_action` reads this one. Alt+Shift+arrow is the same
/// on every platform.
pub const FOCUS_PANE_CHORDS: &[(&str, &str)] = &[
    ("arrowleft", "focus-pane-left"),
    ("arrowright", "focus-pane-right"),
    ("arrowup", "focus-pane-up"),
    ("arrowdown", "focus-pane-down"),
];

/// The pane chord action this event is (Alt+Shift+arrow, nothing else held), or None.
pub fn pane_chord_action(e: &KeyEvent) -> Option<&'static str> {
    if !e.alt || !e.shift || e.ctrl || e.meta {
        return None;
    }
    let key = canonical(&e.key);
    FOCUS_PANE_CHORDS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, a)| *a)
}

fn app_chord_lookup(key: &str) -> Option<&'static str> {
    APP_CHORDS.iter().find(|(k, _)| *k == key).map(|(_, a)| *a)
}

fn app_alt_chord_lookup(key: &str) -> Option<&'static str> {
    APP_ALT_CHORDS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, a)| *a)
}

fn code_letter(code: &str) -> Option<char> {
    let rest = code.strip_prefix("Key")?;
    let mut it = rest.chars();
    match (it.next(), it.next()) {
        (Some(c), None) if c.is_ascii_uppercase() => Some(c.to_ascii_lowercase()),
        _ => None,
    }
}

/// The logical key for an event, independent of what Shift does to `key`. Shift+4 reports "$" but its `code`
/// is still Digit4, and Shift+Comma reports "<" rather than ","; matching on the physical code keeps the
/// documented Ctrl/Cmd+Shift+4 and , chords working on every layout. Letters follow the layout (AZERTY's w is
/// on KeyZ); only digits and punctuation, where Shift changes the character, fall back to the physical key.
pub fn chord_key(e: &KeyEvent) -> String {
    let code = e.code.as_str();
    if let Some(letter) = code_letter(code) {
        let mut it = e.key.chars();
        if let (Some(c), None) = (it.next(), it.next())
            && c.is_ascii_alphabetic()
        {
            return c.to_ascii_lowercase().to_string();
        }
        return letter.to_string();
    }
    if let Some(d) = code.strip_prefix("Digit")
        && d.len() == 1
        && d.chars().all(|c| c.is_ascii_digit())
    {
        return d.to_string();
    }
    match code {
        "Comma" => ",".into(),
        "Period" => ".".into(),
        "Slash" => "/".into(),
        _ => e.key.to_lowercase(),
    }
}

/// Who runs an app chord in the window. The table is the one place that says where each `APP_CHORDS` action goes, so a chord
/// that nothing runs is a line here with a reason, not a silent key (task D6, K-002).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordOwner {
    /// The foundation's `model::update` runs it.
    Core,
    /// A U4 module of the window runs it (the module's file name, for the report and the tests).
    Module(&'static str),
    /// Nothing runs it yet; the string says what is missing and who builds it.
    Unowned(&'static str),
}

/// The owner of every action in `APP_CHORDS` and `FOCUS_PANE_CHORDS` (the test below fails on an action with no line, and on a
/// line with no action).
pub const CHORD_OWNERS: &[(&str, ChordOwner)] = &[
    ("palette", ChordOwner::Module("palette_view")),
    ("next-up", ChordOwner::Module("attention")),
    ("find", ChordOwner::Module("focus_view")),
    ("split-right", ChordOwner::Core),
    ("split-down", ChordOwner::Core),
    ("toggle-sidebar", ChordOwner::Core),
    ("new-agent", ChordOwner::Core),
    ("new-tab", ChordOwner::Module("focus_view")),
    ("close-tab", ChordOwner::Core),
    ("close-agent", ChordOwner::Core),
    ("add-pane", ChordOwner::Core),
    ("settings", ChordOwner::Core),
    ("app-zoom-in", ChordOwner::Module("toolbar")),
    ("app-zoom-out", ChordOwner::Module("toolbar")),
    ("app-zoom-reset", ChordOwner::Module("toolbar")),
    ("app-text-bigger", ChordOwner::Module("toolbar")),
    ("app-text-smaller", ChordOwner::Module("toolbar")),
    ("app-text-reset", ChordOwner::Module("toolbar")),
    ("focus-pane-left", ChordOwner::Core),
    ("focus-pane-right", ChordOwner::Core),
    ("focus-pane-up", ChordOwner::Core),
    ("focus-pane-down", ChordOwner::Core),
];

/// The owner of an action, or None for an action the table does not list.
pub fn chord_owner(action: &str) -> Option<ChordOwner> {
    CHORD_OWNERS
        .iter()
        .find(|(a, _)| *a == action)
        .map(|(_, o)| *o)
}

/// Whether the key press opens the key sheet: a plain `?` (with or without Shift, as the command view's table matches it),
/// when nothing that types owns the keyboard. Ctrl, Alt and Meta never open it, so an app chord and the terminal's own
/// chords are left alone (K-016).
pub fn opens_key_sheet(e: &KeyEvent, typing: bool) -> bool {
    !typing && !e.ctrl && !e.alt && !e.meta && e.key == "?"
}

/// The action this event should run, or None when the chord is unbound and belongs to the shell.
pub fn app_chord_action(platform: Platform, e: &KeyEvent) -> Option<&'static str> {
    if is_app_alt_chord(platform, e) {
        return app_alt_chord_lookup(&chord_key(e));
    }
    if !is_app_chord(platform, e) {
        return None;
    }
    app_chord_lookup(&chord_key(e))
}

/// The action for the app chord this event carries, for the window shortcut layer.
pub fn app_chord_id(e: &KeyEvent) -> Option<&'static str> {
    if e.alt {
        return app_alt_chord_lookup(&chord_key(e));
    }
    app_chord_lookup(&chord_key(e))
}

// ---------- cc/keymap.ts ----------

/// One row of a key table. The key sheet, the footer hints and the key handler all read the same table, so a
/// hint cannot exist without a binding and a binding cannot exist without a hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEntry {
    /// Stable id, also the handler name.
    pub id: String,
    /// How the key is written: "J", "Shift+A", "Space", "Enter", "Esc", "?".
    pub keys: String,
    pub label: String,
    pub description: String,
    pub group: String,
    /// Shown in the footer strip as well as the key sheet.
    pub footer: bool,
}

impl KeyEntry {
    pub fn new(
        id: &str,
        keys: &str,
        label: &str,
        description: &str,
        group: &str,
        footer: bool,
    ) -> KeyEntry {
        KeyEntry {
            id: id.into(),
            keys: keys.into(),
            label: label.into(),
            description: description.into(),
            group: group.into(),
            footer,
        }
    }
}

pub type KeyTable = Vec<KeyEntry>;

/// The ids that have a handler. The view supplies them, so a test can pass any set.
pub type Handlers = BTreeSet<String>;

/// The attention queue and fleet, called the command view. The agent jump (Alt+digit, Option+digit on macOS)
/// is not in this table: `jump_index` matches the physical key, because Option+digit reports a symbol in
/// `key` on macOS.
pub fn command_keys() -> KeyTable {
    vec![
        KeyEntry::new("next", "J", "Next", "Select the next item", "Move", true),
        KeyEntry::new(
            "prev",
            "K",
            "Previous",
            "Select the previous item",
            "Move",
            true,
        ),
        KeyEntry::new(
            "peek",
            "Space",
            "Peek",
            "Show or hide the peek panel",
            "Move",
            true,
        ),
        KeyEntry::new(
            "open",
            "Enter",
            "Open",
            "Open the selected item in its own view",
            "Move",
            true,
        ),
        KeyEntry::new(
            "undo",
            "Z",
            "Undo",
            "Undo a held action before it is released",
            "Act",
            true,
        ),
        KeyEntry::new("search", "/", "Search", "Search the fleet", "Move", false),
        KeyEntry::new("jobs", "B", "Jobs", "Open the Jobs tab", "Anywhere", false),
        KeyEntry::new(
            "overseer",
            "O",
            "Overseer",
            "Open the Overseer tab",
            "Anywhere",
            false,
        ),
        KeyEntry::new(
            "peers",
            "P",
            "Peers",
            "Open the Peers tab",
            "Anywhere",
            false,
        ),
        KeyEntry::new(
            "retry",
            "R",
            "Read again",
            "Read the queue and the hub again",
            "Anywhere",
            false,
        ),
        KeyEntry::new(
            "sheet",
            "?",
            "All keys",
            "Show every key for this view",
            "Anywhere",
            true,
        ),
    ]
}

/// What each key of the command view does. The view maps an op to its action, so the wiring from a key to its
/// action is plain data that a test can drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandOp {
    /// Move the current row by one.
    Move(i8),
    TogglePeek,
    Open,
    /// Undo the held action before it is released.
    Undo,
    FocusSearch,
    Retry,
    OpenOverseer,
    OpenPeers,
    OpenJobs,
    ToggleSheet,
}

/// The op of one row of `command_keys`, or None for an id that is not a row.
pub fn command_op(id: &str) -> Option<CommandOp> {
    Some(match id {
        "next" => CommandOp::Move(1),
        "prev" => CommandOp::Move(-1),
        "peek" => CommandOp::TogglePeek,
        "open" => CommandOp::Open,
        "undo" => CommandOp::Undo,
        "search" => CommandOp::FocusSearch,
        "retry" => CommandOp::Retry,
        "overseer" => CommandOp::OpenOverseer,
        "peers" => CommandOp::OpenPeers,
        "jobs" => CommandOp::OpenJobs,
        "sheet" => CommandOp::ToggleSheet,
        _ => return None,
    })
}

/// One handler for each row of `command_keys`.
pub fn command_handlers() -> Handlers {
    command_keys()
        .iter()
        .filter(|k| command_op(&k.id).is_some())
        .map(|k| k.id.clone())
        .collect()
}

/// True when the event is exactly this entry's chord. Modifiers must match, so A is not Shift+A.
pub fn matches(entry: &KeyEntry, e: &KeyEvent) -> bool {
    Chord::parse(&entry.keys).same_as(&e.chord())
}

/// Ids in the table that have no handler. A key like that would be a hint with nothing behind it.
pub fn unbound(table: &[KeyEntry], handlers: &Handlers) -> Vec<String> {
    table
        .iter()
        .filter(|k| !handlers.contains(&k.id))
        .map(|k| k.id.clone())
        .collect()
}

/// Handlers that have no row in the table. Every key must be written down where people can find it.
pub fn unlisted(table: &[KeyEntry], handlers: &Handlers) -> Vec<String> {
    let ids: BTreeSet<&str> = table.iter().map(|k| k.id.as_str()).collect();
    handlers
        .iter()
        .filter(|id| !ids.contains(id.as_str()))
        .cloned()
        .collect()
}

/// Two entries on one chord would make one of them unreachable. Returns the clashing pairs.
pub fn clashes(table: &[KeyEntry]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for i in 0..table.len() {
        for j in (i + 1)..table.len() {
            if Chord::parse(&table[i].keys).same_as(&Chord::parse(&table[j].keys)) {
                out.push((table[i].id.clone(), table[j].id.clone()));
            }
        }
    }
    out
}

/// One footer hint: the keys and the label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FooterHint {
    pub keys: String,
    pub label: String,
}

/// The footer strip, generated from the table.
pub fn footer_hints(table: &[KeyEntry]) -> Vec<FooterHint> {
    table
        .iter()
        .filter(|k| k.footer)
        .map(|k| FooterHint {
            keys: k.keys.clone(),
            label: k.label.clone(),
        })
        .collect()
}

/// The key sheet: entries grouped in table order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetGroup {
    pub group: String,
    pub entries: Vec<KeyEntry>,
}

pub fn sheet_groups(table: &[KeyEntry]) -> Vec<SheetGroup> {
    let mut groups: Vec<SheetGroup> = Vec::new();
    for k in table {
        match groups.iter_mut().find(|g| g.group == k.group) {
            Some(g) => g.entries.push(k.clone()),
            None => groups.push(SheetGroup {
                group: k.group.clone(),
                entries: vec![k.clone()],
            }),
        }
    }
    groups
}

/// Find the handler for this event, if the table binds it. Returns the id handled, and the caller prevents the
/// default action exactly when this is Some, so an unbound key falls through.
pub fn dispatch(table: &[KeyEntry], handlers: &Handlers, e: &KeyEvent) -> Option<String> {
    let hit = table.iter().find(|k| matches(k, e))?;
    handlers.contains(&hit.id).then(|| hit.id.clone())
}

// ---------- the table of every shortcut ----------

/// Where a shortcut is live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Active {
    /// The window shortcut layer: runs from anywhere, even the terminal's hidden text input. Typing in a real
    /// field blocks all of these except the palette chord.
    Window,
    /// Only when focus is not in a terminal (F4 adds a pane).
    OutsideTerminal,
    /// Only while the find bar is open.
    FindOpen,
    /// Only in the command view (the attention queue and fleet).
    CommandView,
    /// Only with focus on the Deck rail.
    DeckRail,
    /// Only while the command palette is open.
    Palette,
    /// Only in the focused terminal (plain Ctrl with = - 0 scales terminal text).
    Terminal,
}

/// One row of the table of every shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    /// Stable row id.
    pub id: String,
    /// The menu action id the shortcut runs, or a view action id for the rows that are not menu actions.
    pub action: String,
    /// The chord that runs it on this platform. A range such as Alt+1 to 9 holds its first chord.
    pub chord: Chord,
    /// How it is written on this platform.
    pub display: String,
    pub label: String,
    pub group: String,
    pub active: Active,
}

struct Spec {
    id: &'static str,
    action: &'static str,
    /// The chord without the app modifiers.
    keys: &'static str,
    /// Add the app chord (Ctrl+Shift, or Cmd on macOS).
    app: bool,
    label: &'static str,
    group: &'static str,
    active: Active,
}

const fn spec(
    id: &'static str,
    action: &'static str,
    keys: &'static str,
    app: bool,
    label: &'static str,
    group: &'static str,
    active: Active,
) -> Spec {
    Spec {
        id,
        action,
        keys,
        app,
        label,
        group,
        active,
    }
}

const SPECS: &[Spec] = &[
    spec(
        "palette",
        "palette",
        "",
        true,
        "Command palette",
        "Window",
        Active::Window,
    ),
    spec(
        "next-up",
        "next-up",
        "J",
        true,
        "Next agent that needs you",
        "Agents",
        Active::Window,
    ),
    spec(
        "new-agent",
        "new-agent",
        "N",
        true,
        "New agent",
        "Agents",
        Active::Window,
    ),
    spec(
        "close-agent",
        "close-agent",
        "X",
        true,
        "Close agent",
        "Agents",
        Active::Window,
    ),
    spec(
        "find",
        "find",
        "F",
        true,
        "Find in scrollback",
        "Terminal",
        Active::Window,
    ),
    spec(
        "new-tab",
        "new-tab",
        "T",
        true,
        "New shell tab",
        "Terminal",
        Active::Window,
    ),
    spec(
        "close-tab",
        "close-tab",
        "W",
        true,
        "Close tab",
        "Terminal",
        Active::Window,
    ),
    spec(
        "split-right",
        "split-right",
        "D",
        true,
        "Split right",
        "Panes",
        Active::Window,
    ),
    spec(
        "split-down",
        "split-down",
        "E",
        true,
        "Split down",
        "Panes",
        Active::Window,
    ),
    spec(
        "add-pane",
        "add-pane",
        "4",
        true,
        "Add pane",
        "Panes",
        Active::Window,
    ),
    spec(
        "add-pane-f4",
        "add-pane",
        "F4",
        false,
        "Add pane",
        "Panes",
        Active::OutsideTerminal,
    ),
    spec(
        "toggle-sidebar",
        "toggle-sidebar",
        "B",
        true,
        "Toggle sidebar",
        "Window",
        Active::Window,
    ),
    spec(
        "settings",
        "settings",
        ",",
        true,
        "Settings",
        "Window",
        Active::Window,
    ),
    spec(
        "app-zoom-in",
        "app-zoom-in",
        "=",
        true,
        "Scale interface up",
        "Window",
        Active::Window,
    ),
    spec(
        "app-zoom-out",
        "app-zoom-out",
        "-",
        true,
        "Scale interface down",
        "Window",
        Active::Window,
    ),
    spec(
        "app-zoom-reset",
        "app-zoom-reset",
        "0",
        true,
        "Reset interface scale",
        "Window",
        Active::Window,
    ),
    spec(
        "app-text-bigger",
        "app-text-bigger",
        "Alt+=",
        true,
        "Increase text size",
        "Window",
        Active::Window,
    ),
    spec(
        "app-text-smaller",
        "app-text-smaller",
        "Alt+-",
        true,
        "Decrease text size",
        "Window",
        Active::Window,
    ),
    spec(
        "app-text-reset",
        "app-text-reset",
        "Alt+0",
        true,
        "Reset text size",
        "Window",
        Active::Window,
    ),
    spec(
        "zoom-in",
        "zoom-in",
        "Ctrl+=",
        false,
        "Larger terminal text",
        "Terminal",
        Active::Terminal,
    ),
    spec(
        "zoom-out",
        "zoom-out",
        "Ctrl+-",
        false,
        "Smaller terminal text",
        "Terminal",
        Active::Terminal,
    ),
    spec(
        "zoom-reset",
        "zoom-reset",
        "Ctrl+0",
        false,
        "Reset terminal text",
        "Terminal",
        Active::Terminal,
    ),
    spec(
        "find-close",
        "find",
        "Esc",
        false,
        "Close find",
        "Terminal",
        Active::FindOpen,
    ),
    spec(
        "focus-next",
        "focus-next",
        "F6",
        false,
        "Next region",
        "Focus",
        Active::Window,
    ),
    spec(
        "focus-prev",
        "focus-prev",
        "Shift+F6",
        false,
        "Previous region",
        "Focus",
        Active::Window,
    ),
    spec(
        "focus-pane-left",
        "focus-pane-left",
        "Alt+Shift+ArrowLeft",
        false,
        "Pane to the left",
        "Focus",
        Active::Window,
    ),
    spec(
        "focus-pane-right",
        "focus-pane-right",
        "Alt+Shift+ArrowRight",
        false,
        "Pane to the right",
        "Focus",
        Active::Window,
    ),
    spec(
        "focus-pane-up",
        "focus-pane-up",
        "Alt+Shift+ArrowUp",
        false,
        "Pane above",
        "Focus",
        Active::Window,
    ),
    spec(
        "focus-pane-down",
        "focus-pane-down",
        "Alt+Shift+ArrowDown",
        false,
        "Pane below",
        "Focus",
        Active::Window,
    ),
    spec(
        "deck-up",
        "deck-up",
        "ArrowUp",
        false,
        "Previous row",
        "Deck",
        Active::DeckRail,
    ),
    spec(
        "deck-down",
        "deck-down",
        "ArrowDown",
        false,
        "Next row",
        "Deck",
        Active::DeckRail,
    ),
    spec(
        "deck-home",
        "deck-home",
        "Home",
        false,
        "First row",
        "Deck",
        Active::DeckRail,
    ),
    spec(
        "deck-end",
        "deck-end",
        "End",
        false,
        "Last row",
        "Deck",
        Active::DeckRail,
    ),
    spec(
        "palette-up",
        "palette-up",
        "ArrowUp",
        false,
        "Previous result",
        "Palette",
        Active::Palette,
    ),
    spec(
        "palette-down",
        "palette-down",
        "ArrowDown",
        false,
        "Next result",
        "Palette",
        Active::Palette,
    ),
    spec(
        "palette-run",
        "palette-run",
        "Enter",
        false,
        "Run the result",
        "Palette",
        Active::Palette,
    ),
    spec(
        "palette-close",
        "palette-close",
        "Esc",
        false,
        "Close the palette",
        "Palette",
        Active::Palette,
    ),
    spec(
        "palette-undo",
        "undo",
        "Z",
        false,
        "Undo a held action (empty query)",
        "Palette",
        Active::Palette,
    ),
];

fn chord_of(platform: Platform, s: &Spec) -> Chord {
    let key = if s.id == "palette" {
        palette_key(platform).to_string()
    } else {
        s.keys.to_string()
    };
    let mut c =
        if s.keys.contains("Ctrl+") || s.keys.starts_with("Shift+") || s.keys.starts_with("Alt+") {
            Chord::parse(&key)
        } else {
            Chord::plain(&key)
        };
    if s.app {
        match platform {
            Platform::MacOs => c.meta = true,
            Platform::Other => {
                c.ctrl = true;
                c.shift = true;
            }
        }
    }
    c
}

/// Every shortcut of the window on this platform: the app chords, terminal zoom, F4, F6, the Deck rail, the
/// palette, the agent jump and the command view keys. The key sheet and the Settings Shortcuts tab are drawn
/// from this table. Rows are in a fixed order.
pub fn shortcuts(platform: Platform) -> Vec<Shortcut> {
    let mut out: Vec<Shortcut> = SPECS
        .iter()
        .map(|s| {
            let chord = chord_of(platform, s);
            Shortcut {
                id: s.id.into(),
                action: s.action.into(),
                display: chord.display(platform),
                chord,
                label: s.label.into(),
                group: s.group.into(),
                active: s.active,
            }
        })
        .collect();
    let first = jump_shortcut(platform, 1).unwrap_or_default();
    out.push(Shortcut {
        id: "jump-agent".into(),
        action: "jump-agent".into(),
        chord: Chord {
            alt: true,
            ..Chord::plain("1")
        },
        display: format!("{first} to 9"),
        label: "Jump to agent 1 to 9".into(),
        group: "Agents".into(),
        active: Active::Window,
    });
    for k in command_keys() {
        let chord = Chord::parse(&k.keys);
        out.push(Shortcut {
            id: format!("command-{}", k.id),
            action: k.id.clone(),
            display: chord.display(platform),
            chord,
            label: k.description.clone(),
            group: format!("Command view: {}", k.group),
            active: Active::CommandView,
        });
    }
    out
}

/// A group of the key sheet or the Settings Shortcuts tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutGroup {
    pub group: String,
    pub rows: Vec<Shortcut>,
}

/// The shortcuts grouped in table order. The palette's key sheet model reads this.
pub fn shortcut_groups(platform: Platform) -> Vec<ShortcutGroup> {
    let mut groups: Vec<ShortcutGroup> = Vec::new();
    for s in shortcuts(platform) {
        match groups.iter_mut().find(|g| g.group == s.group) {
            Some(g) => g.rows.push(s),
            None => groups.push(ShortcutGroup {
                group: s.group.clone(),
                rows: vec![s],
            }),
        }
    }
    groups
}

/// The key sheet filtered by what the person typed: a group stays with the rows whose label, keys or group name contain every
/// word of the query (case blind, any order); a group with no row left goes. An empty query is every group.
pub fn filter_shortcut_groups(groups: &[ShortcutGroup], query: &str) -> Vec<ShortcutGroup> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return groups.to_vec();
    }
    groups
        .iter()
        .filter_map(|g| {
            let rows: Vec<Shortcut> = g
                .rows
                .iter()
                .filter(|r| {
                    let hay = format!("{} {} {}", r.label, r.display, g.group).to_lowercase();
                    words.iter().all(|w| hay.contains(w.as_str()))
                })
                .cloned()
                .collect();
            (!rows.is_empty()).then(|| ShortcutGroup {
                group: g.group.clone(),
                rows,
            })
        })
        .collect()
}

/// Two shortcuts that are live in the same place on one chord would make one unreachable. Returns the pairs.
/// Shift is compared exactly: plain Ctrl+= zooms terminal text and Ctrl+Shift+= scales the interface.
pub fn shortcut_clashes(platform: Platform) -> Vec<(String, String)> {
    let rows = shortcuts(platform);
    let mut out = Vec::new();
    for i in 0..rows.len() {
        for j in (i + 1)..rows.len() {
            let same_place = rows[i].active == rows[j].active
                || rows[i].active == Active::Window
                || rows[j].active == Active::Window;
            if same_place && rows[i].action != rows[j].action && rows[i].chord == rows[j].chord {
                out.push((rows[i].id.clone(), rows[j].id.clone()));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINUX: Platform = Platform::Other;
    const MAC: Platform = Platform::MacOs;

    fn ev(key: &str) -> KeyEvent {
        KeyEvent::new(key)
    }
    fn entry(table: &[KeyEntry], id: &str) -> KeyEntry {
        table.iter().find(|k| k.id == id).unwrap().clone()
    }
    fn row(id: &str, keys: &str) -> KeyEntry {
        KeyEntry::new(id, keys, id, id, "x", false)
    }
    fn pair(a: &str, b: &str) -> (String, String) {
        (a.to_string(), b.to_string())
    }

    // ----- cc/keymap.test.ts "key table" -----

    #[test]
    fn has_a_handler_for_every_entry_and_a_row_for_every_handler() {
        let t = command_keys();
        assert_eq!(unbound(&t, &command_handlers()), Vec::<String>::new());
        assert_eq!(unlisted(&t, &command_handlers()), Vec::<String>::new());
    }

    #[test]
    fn reports_a_hint_with_no_handler_and_a_handler_with_no_hint() {
        let t = command_keys();
        let mut h = command_handlers();
        h.remove("deny");
        h.insert("secret".into());
        assert_eq!(unbound(&t, &h), Vec::<String>::new());
        assert_eq!(unlisted(&t, &h), vec!["secret".to_string()]);
        // The other direction: a row whose handler is gone is reported.
        h.remove("next");
        assert_eq!(unbound(&t, &h), vec!["next".to_string()]);
    }

    #[test]
    fn never_puts_two_entries_on_one_chord() {
        let mut t = command_keys();
        assert_eq!(clashes(&t), Vec::<(String, String)>::new());
        t.push(KeyEntry::new("dup", "j", "x", "x", "x", false));
        assert_eq!(clashes(&t), vec![pair("next", "dup")]);
    }

    #[test]
    fn matches_a_question_mark_with_or_without_shift_and_keeps_letters_exact() {
        let t = command_keys();
        let sheet = entry(&t, "sheet");
        assert!(matches(&sheet, &ev("?")));
        assert!(matches(&sheet, &ev("?").shift()));
        let next = entry(&t, "next");
        assert!(!matches(&next, &ev("J").shift()));
    }

    #[test]
    fn treats_a_symbol_key_and_its_shift_form_as_one_chord() {
        assert_eq!(
            clashes(&[row("a", "?"), row("b", "Shift+?")]),
            vec![pair("a", "b")]
        );
        assert_eq!(
            clashes(&[row("a", "A"), row("b", "Shift+A")]),
            Vec::<(String, String)>::new()
        );
    }

    #[test]
    fn generates_the_footer_and_the_key_sheet_from_the_table() {
        let t = command_keys();
        let footer: Vec<String> = footer_hints(&t).into_iter().map(|h| h.keys).collect();
        assert_eq!(footer, vec!["J", "K", "Space", "Enter", "Z", "?"]);
        for h in footer_hints(&t) {
            assert!(t.iter().any(|k| k.keys == h.keys));
        }
        let groups = sheet_groups(&t);
        let names: Vec<&str> = groups.iter().map(|g| g.group.as_str()).collect();
        assert_eq!(names, vec!["Move", "Act", "Anywhere"]);
        assert_eq!(
            groups.iter().map(|g| g.entries.len()).sum::<usize>(),
            t.len()
        );
    }

    // ----- cc/keymap.test.ts "key matching" -----

    #[test]
    fn parses_chords() {
        let a = Chord::parse("Shift+A");
        assert_eq!((a.key.as_str(), a.shift), ("a", true));
        let j = Chord::parse("J");
        assert_eq!((j.key.as_str(), j.shift), ("j", false));
        // A trailing plus is the plus key, and Escape and a space are the named keys.
        assert_eq!(Chord::parse("Ctrl+Shift++").key, "+");
        assert_eq!(Chord::plain(" ").key, "space");
        assert_eq!(Chord::plain("Escape").key, "esc");
    }

    #[test]
    fn does_not_match_with_ctrl_alt_or_meta_held_so_app_chords_fall_through() {
        let t = command_keys();
        let j = entry(&t, "next");
        assert!(!matches(&j, &ev("j").ctrl()));
        assert!(!matches(&j, &ev("j").alt()));
        assert!(!matches(&j, &ev("j").meta()));
    }

    #[test]
    fn matches_named_and_symbol_keys() {
        let t = command_keys();
        assert!(matches(&entry(&t, "peek"), &ev(" ")));
        assert!(matches(&entry(&t, "open"), &ev("Enter")));
        assert!(matches(&entry(&t, "sheet"), &ev("?").shift()));
        assert!(matches(&entry(&t, "search"), &ev("/")));
    }

    #[test]
    fn dispatches_to_the_bound_handler_and_prevents_the_default_or_reports_it_was_not_handled() {
        let t = command_keys();
        let handlers = command_handlers();
        // Some(id) is the "handled, prevent the default" answer; None lets the key through.
        assert_eq!(dispatch(&t, &handlers, &ev("j")), Some("next".to_string()));
        assert_eq!(command_op("next"), Some(CommandOp::Move(1)));
        assert_eq!(dispatch(&t, &handlers, &ev("q")), None);
        // A row whose handler is missing is not handled either.
        let mut fewer = handlers.clone();
        fewer.remove("next");
        assert_eq!(dispatch(&t, &fewer, &ev("j")), None);
    }

    // ----- shortcuts-hints.test.ts "agent jump shortcut" -----

    fn press(code: &str, key: &str) -> KeyEvent {
        KeyEvent::new(key).code(code)
    }

    #[test]
    fn jumps_with_alt_digit_including_on_macos_where_option_changes_the_typed_character() {
        assert_eq!(jump_index(&press("Digit3", "3").alt()), Some(2));
        assert_eq!(jump_index(&press("Digit1", "¡").alt()), Some(0));
        assert_eq!(jump_index(&press("Digit9", "9").alt()), Some(8));
    }

    #[test]
    fn hints_only_the_digits_that_can_be_pressed() {
        assert!(jump_shortcut(LINUX, 9).unwrap().ends_with('9'));
        assert!(jump_shortcut(MAC, 9).unwrap().ends_with('9'));
        assert_eq!(jump_shortcut(LINUX, 10), None);
        assert_eq!(jump_shortcut(LINUX, 0), None);
        assert_eq!(jump_shortcut(LINUX, -1), None);
    }

    #[test]
    fn ignores_digit_0_plain_digits_and_chords_with_ctrl_or_meta() {
        assert_eq!(jump_index(&press("Digit0", "0").alt()), None);
        assert_eq!(jump_index(&press("Digit3", "3")), None);
        assert_eq!(jump_index(&press("Digit3", "3").alt().ctrl()), None);
        assert_eq!(jump_index(&press("Digit3", "3").alt().meta()), None);
    }

    #[test]
    fn with_shift_held_jumps_only_when_the_key_types_a_digit() {
        // Option+Shift+8 types a degree sign on macOS: typing it must not jump.
        assert_eq!(jump_index(&press("Digit8", "°").alt().shift()), None);
        // AZERTY needs Shift for its digit row, and then the key is the digit.
        assert_eq!(jump_index(&press("Digit2", "2").alt().shift()), Some(1));
    }

    // ----- shortcuts-hints.test.ts "shortcut hints match bindings" -----

    #[test]
    fn writes_the_jump_chord_the_same_way_the_palette_agent_rows_show_it_on_both_platforms() {
        assert_eq!(jump_shortcut(LINUX, 2).unwrap(), "Alt+2");
        assert_eq!(jump_shortcut(MAC, 2).unwrap(), "⌥2");
        // The hint for agent n is exactly the chord that jumps to agent n.
        for n in 1..=9usize {
            let e = press(&format!("Digit{n}"), &n.to_string()).alt();
            assert_eq!(jump_index(&e), Some(n - 1));
            assert!(jump_shortcut(LINUX, n as i64).is_some());
        }
    }

    #[test]
    fn never_shows_the_add_pane_chord_ctrl_shift_4_as_the_hint_for_agent_four() {
        assert_eq!(jump_shortcut(LINUX, 4).unwrap(), "Alt+4");
        assert_ne!(jump_shortcut(LINUX, 4).unwrap(), shortcut(LINUX, "4"));
        assert_eq!(shortcut(LINUX, "4"), "Ctrl+Shift+4");
        // And the two chords are different actions.
        let add = press("Digit4", "$").ctrl().shift();
        assert_eq!(app_chord_action(LINUX, &add), Some("add-pane"));
        assert_eq!(app_chord_action(LINUX, &press("Digit4", "4").alt()), None);
        assert_eq!(jump_index(&add), None);
    }

    #[test]
    fn writes_the_decks_next_up_hint_as_the_chord_that_runs_next_up_on_this_platform() {
        let linux = press("KeyJ", "j").ctrl().shift();
        let mac = press("KeyJ", "j").meta();
        assert_eq!(app_chord_action(LINUX, &linux), Some("next-up"));
        assert_eq!(shortcut(LINUX, "J"), "Ctrl+Shift+J");
        assert_eq!(app_chord_action(MAC, &mac), Some("next-up"));
        assert_eq!(shortcut(MAC, "J"), "⌘J");
        // The hint in the table is the same string.
        let hint = |p| {
            shortcuts(p)
                .into_iter()
                .find(|s| s.id == "next-up")
                .unwrap()
                .display
        };
        assert_eq!(hint(LINUX), "Ctrl+Shift+J");
        assert_eq!(hint(MAC), "⌘J");
        // A chord of the other platform does not run it.
        assert_eq!(app_chord_action(MAC, &linux), None);
        assert_eq!(app_chord_action(LINUX, &mac), None);
    }

    #[test]
    fn puts_no_alt_digit_hint_on_a_launch_button_because_that_chord_only_jumps() {
        // The chord table has no action that starts an agent from Alt+digit: only the jump row owns it.
        for p in [LINUX, MAC] {
            let alt_digit: Vec<String> = shortcuts(p)
                .into_iter()
                .filter(|s| {
                    s.chord.alt
                        && !s.chord.ctrl
                        && !s.chord.meta
                        && s.chord.key.chars().all(|c| c.is_ascii_digit())
                })
                .map(|s| s.action)
                .collect();
            assert_eq!(alt_digit, vec!["jump-agent".to_string()]);
        }
    }

    // ----- deck-keys.test.ts "the Deck rail keys" -----

    #[test]
    fn the_deck_rail_ignores_digits_with_or_without_alt_and_moves_by_arrow_keys() {
        let rows: Vec<Shortcut> = shortcuts(LINUX)
            .into_iter()
            .filter(|s| s.active == Active::DeckRail)
            .collect();
        let keys: Vec<&str> = rows.iter().map(|s| s.chord.key.as_str()).collect();
        assert_eq!(keys, vec!["arrowup", "arrowdown", "home", "end"]);
        // No digit opens a repository: no Deck row has a digit key, with or without Alt.
        assert!(
            rows.iter()
                .all(|s| !s.chord.key.chars().all(|c| c.is_ascii_digit()))
        );
        for d in "123456789".chars() {
            let plain = ev(&d.to_string()).code(&format!("Digit{d}"));
            assert!(!rows.iter().any(|s| s.chord.same_as(&plain.chord())));
            assert!(
                !rows
                    .iter()
                    .any(|s| s.chord.same_as(&plain.clone().alt().chord()))
            );
        }
    }

    // ----- keys.ts rules the ledger names (K-001 to K-003) -----

    #[test]
    fn the_app_chord_is_ctrl_shift_off_a_mac_and_cmd_on_a_mac() {
        assert!(is_app_chord(LINUX, &ev("j").ctrl().shift()));
        assert!(!is_app_chord(LINUX, &ev("j").ctrl()));
        assert!(!is_app_chord(LINUX, &ev("j").ctrl().shift().alt()));
        assert!(!is_app_chord(LINUX, &ev("j").ctrl().shift().meta()));
        assert!(is_app_chord(MAC, &ev("j").meta()));
        assert!(!is_app_chord(MAC, &ev("j").meta().ctrl()));
        assert!(!is_app_chord(MAC, &ev("j").meta().alt()));
        assert_eq!(palette_key(MAC), 'k');
        assert_eq!(palette_key(LINUX), 'p');
        assert_eq!(
            app_chord_action(LINUX, &press("KeyP", "P").ctrl().shift()),
            Some("palette")
        );
        assert_eq!(
            app_chord_action(MAC, &press("KeyK", "k").meta()),
            Some("palette")
        );
    }

    #[test]
    fn the_chord_table_maps_each_key_to_its_action() {
        let want = [
            ("k", "palette"),
            ("p", "palette"),
            ("j", "next-up"),
            ("f", "find"),
            ("d", "split-right"),
            ("e", "split-down"),
            ("b", "toggle-sidebar"),
            ("n", "new-agent"),
            ("t", "new-tab"),
            ("w", "close-tab"),
            ("x", "close-agent"),
            ("4", "add-pane"),
            (",", "settings"),
            ("=", "app-zoom-in"),
            ("+", "app-zoom-in"),
            ("-", "app-zoom-out"),
            ("_", "app-zoom-out"),
            ("0", "app-zoom-reset"),
        ];
        assert_eq!(APP_CHORDS, &want);
    }

    #[test]
    fn chord_keys_follow_the_physical_key_for_digits_and_punctuation_and_the_layout_for_letters() {
        // Shift+4 reports "$" and Shift+Comma reports "<", but the chords stay 4 and comma.
        assert_eq!(chord_key(&press("Digit4", "$").shift()), "4");
        assert_eq!(chord_key(&press("Comma", "<").shift()), ",");
        assert_eq!(chord_key(&press("Period", ">")), ".");
        assert_eq!(chord_key(&press("Slash", "?")), "/");
        // AZERTY: the layout letter wins on a letter key, and a non-letter on a letter key falls back to the code.
        assert_eq!(chord_key(&press("KeyZ", "w")), "w");
        assert_eq!(chord_key(&press("KeyZ", "W")), "w");
        assert_eq!(chord_key(&press("KeyQ", "Dead")), "q");
        // No code: the key lower-cased.
        assert_eq!(chord_key(&ev("J")), "j");
        assert_eq!(
            app_chord_id(&press("Comma", "<").ctrl().shift()),
            Some("settings")
        );
        assert_eq!(
            app_chord_action(LINUX, &press("Comma", "<").ctrl().shift()),
            Some("settings")
        );
        assert_eq!(
            app_chord_action(LINUX, &press("KeyQ", "q").ctrl().shift()),
            None
        );
    }

    #[test]
    fn writes_a_chord_for_each_platform() {
        let c = Chord {
            ctrl: true,
            shift: true,
            ..Chord::plain("j")
        };
        assert_eq!(c.display(LINUX), "Ctrl+Shift+J");
        let m = Chord {
            meta: true,
            ..Chord::plain("j")
        };
        assert_eq!(m.display(MAC), "⌘J");
        assert_eq!(Chord::parse("Space").display(LINUX), "Space");
        assert_eq!(Chord::parse("Shift+F6").display(LINUX), "Shift+F6");
        assert_eq!(Chord::parse("Shift+F6").display(MAC), "⇧F6");
        assert_eq!(Platform::from_name("macos"), MAC);
        assert_eq!(Platform::from_name("linux"), LINUX);
    }

    // ----- the table of every shortcut -----

    #[test]
    fn lists_every_app_chord_action_once_with_where_it_is_active() {
        for p in [LINUX, MAC] {
            let rows = shortcuts(p);
            for (_, action) in APP_CHORDS.iter().chain(APP_ALT_CHORDS) {
                assert!(
                    rows.iter().any(|s| s.action == *action),
                    "{action} has no row"
                );
            }
            let f4 = rows.iter().find(|s| s.id == "add-pane-f4").unwrap();
            assert_eq!(f4.active, Active::OutsideTerminal);
            assert_eq!(f4.display, "F4");
            let esc = rows.iter().find(|s| s.id == "find-close").unwrap();
            assert_eq!(esc.active, Active::FindOpen);
            let ids: BTreeSet<&str> = rows.iter().map(|s| s.id.as_str()).collect();
            assert_eq!(ids.len(), rows.len(), "row ids are unique");
        }
        let palette = |p| {
            shortcuts(p)
                .into_iter()
                .find(|s| s.id == "palette")
                .unwrap()
                .display
        };
        assert_eq!(palette(LINUX), "Ctrl+Shift+P");
        assert_eq!(palette(MAC), "⌘K");
    }

    #[test]
    fn every_app_chord_row_runs_the_action_the_chord_table_names() {
        let rows = shortcuts(LINUX);
        for s in rows.iter().filter(|s| s.chord.ctrl && s.chord.shift) {
            let e = KeyEvent {
                key: s.chord.key.clone(),
                ctrl: true,
                shift: true,
                alt: s.chord.alt,
                ..KeyEvent::default()
            };
            assert_eq!(
                app_chord_action(LINUX, &e),
                Some(s.action.as_str()),
                "row {}",
                s.id
            );
        }
    }

    #[test]
    fn no_two_shortcuts_live_in_one_place_on_one_chord() {
        assert_eq!(shortcut_clashes(LINUX), Vec::<(String, String)>::new());
        assert_eq!(shortcut_clashes(MAC), Vec::<(String, String)>::new());
    }

    #[test]
    fn every_app_chord_action_has_an_owner_and_every_owner_line_names_an_action() {
        for (_, action) in APP_CHORDS.iter().chain(APP_ALT_CHORDS) {
            assert!(chord_owner(action).is_some(), "{action} has no owner line");
        }
        let mut seen = BTreeSet::new();
        for (action, _) in CHORD_OWNERS {
            assert!(seen.insert(*action), "{action} is listed twice");
            assert!(
                APP_CHORDS.iter().any(|(_, a)| a == action)
                    || APP_ALT_CHORDS.iter().any(|(_, a)| a == action)
                    || FOCUS_PANE_CHORDS.iter().any(|(_, a)| a == action),
                "{action} is not an app chord action"
            );
        }
        for (_, action) in FOCUS_PANE_CHORDS {
            assert!(chord_owner(action).is_some(), "{action} has no owner line");
        }
        assert_eq!(chord_owner("nope"), None);
        assert_eq!(chord_owner("settings"), Some(ChordOwner::Core));
    }

    #[test]
    fn the_text_size_chords_resolve_on_each_platform_and_leave_the_zoom_chords_alone() {
        let press = |k: &str| KeyEvent::new(k);
        let linux = |k: &str| press(k).ctrl().shift().alt();
        let mac = |k: &str| press(k).meta().alt();
        for (key, action) in APP_ALT_CHORDS {
            assert_eq!(app_chord_action(LINUX, &linux(key)), Some(*action));
            assert_eq!(app_chord_action(MAC, &mac(key)), Some(*action));
            assert_eq!(app_chord_id(&linux(key)), Some(*action));
        }
        assert_eq!(
            app_chord_action(LINUX, &linux("=")),
            Some("app-text-bigger")
        );
        assert_eq!(app_chord_action(MAC, &mac("-")), Some("app-text-smaller"));
        assert_eq!(app_chord_action(MAC, &mac("0")), Some("app-text-reset"));
        // Without Alt the same keys are the interface zoom, and a missing or extra modifier is the shell's.
        assert_eq!(
            app_chord_action(LINUX, &press("=").ctrl().shift()),
            Some("app-zoom-in")
        );
        assert_eq!(
            app_chord_action(MAC, &press("=").meta()),
            Some("app-zoom-in")
        );
        assert_eq!(app_chord_action(LINUX, &press("=").ctrl().alt()), None);
        assert_eq!(app_chord_action(LINUX, &press("=").shift().alt()), None);
        assert_eq!(app_chord_action(LINUX, &linux("=").meta()), None);
        assert_eq!(app_chord_action(MAC, &mac("=").ctrl()), None);
        assert_eq!(app_chord_action(MAC, &press("=").alt()), None);
        assert_eq!(app_chord_action(LINUX, &linux("q")), None);
        // Alt+digit stays the agent jump: it holds neither Ctrl nor Cmd.
        assert_eq!(app_chord_action(LINUX, &press("0").alt()), None);
    }

    #[test]
    fn the_key_sheet_shows_each_text_size_chord_with_the_glyphs_of_the_platform() {
        let want = [
            ("app-text-bigger", "Ctrl+Alt+Shift+=", "⌥⌘="),
            ("app-text-smaller", "Ctrl+Alt+Shift+-", "⌥⌘-"),
            ("app-text-reset", "Ctrl+Alt+Shift+0", "⌥⌘0"),
        ];
        for (id, linux, mac) in want {
            let on = |p| {
                shortcuts(p)
                    .into_iter()
                    .find(|r| r.id == id)
                    .unwrap_or_else(|| panic!("{id} has no row"))
            };
            assert_eq!(on(LINUX).display, linux);
            assert_eq!(on(MAC).display, mac);
            assert_eq!(on(LINUX).group, "Window");
        }
        assert_eq!(alt_shortcut(LINUX, "="), "Ctrl+Alt+Shift+=");
        assert_eq!(alt_shortcut(MAC, "0"), "⌥⌘0");
    }

    #[test]
    fn no_two_chords_collide_in_any_table() {
        // Within the tables: one key names one action.
        for table in [APP_CHORDS, APP_ALT_CHORDS, FOCUS_PANE_CHORDS] {
            let mut seen = BTreeSet::new();
            for (key, _) in table {
                assert!(seen.insert(*key), "{key} is listed twice in one table");
            }
        }
        // Across the sheet: a window chord is live everywhere, so no other row may hold it for another action (the
        // overlay-local rows such as Esc and the arrows share keys only with each other, which `shortcut_clashes` checks).
        for p in [LINUX, MAC] {
            let rows = shortcuts(p);
            for a in rows.iter().filter(|r| r.active == Active::Window) {
                for b in rows.iter().filter(|b| b.id != a.id) {
                    assert!(
                        a.chord != b.chord || a.action == b.action,
                        "{} and {} share {}",
                        a.id,
                        b.id,
                        a.display
                    );
                }
            }
            assert_eq!(shortcut_clashes(p), Vec::<(String, String)>::new());
        }
    }

    #[test]
    fn alt_shift_arrows_are_the_pane_chords_and_nothing_else_is() {
        let arrow = |k: &str| KeyEvent::new(k).alt().shift();
        assert_eq!(
            pane_chord_action(&arrow("ArrowLeft")),
            Some("focus-pane-left")
        );
        assert_eq!(
            pane_chord_action(&arrow("ArrowRight")),
            Some("focus-pane-right")
        );
        assert_eq!(pane_chord_action(&arrow("ArrowUp")), Some("focus-pane-up"));
        assert_eq!(
            pane_chord_action(&arrow("ArrowDown")),
            Some("focus-pane-down")
        );
        // Plain arrows, Alt alone, Shift alone and a third modifier are the shell's.
        assert_eq!(pane_chord_action(&ev("ArrowLeft")), None);
        assert_eq!(pane_chord_action(&ev("ArrowLeft").alt()), None);
        assert_eq!(pane_chord_action(&ev("ArrowLeft").shift()), None);
        assert_eq!(pane_chord_action(&arrow("ArrowLeft").ctrl()), None);
        assert_eq!(pane_chord_action(&arrow("ArrowLeft").meta()), None);
        assert_eq!(pane_chord_action(&arrow("a")), None);
        // The sheet lists them, with the keys a person presses, on both platforms.
        for p in [LINUX, MAC] {
            let rows = shortcuts(p);
            for (key, action) in FOCUS_PANE_CHORDS {
                let row = rows.iter().find(|r| r.action == *action).unwrap();
                assert!(row.chord.alt && row.chord.shift && !row.chord.ctrl);
                assert_eq!(row.chord.key, *key);
            }
        }
        let left = shortcuts(LINUX)
            .into_iter()
            .find(|r| r.id == "focus-pane-left")
            .unwrap();
        assert_eq!(left.display, "Alt+Shift+Left");
    }

    #[test]
    fn a_question_mark_opens_the_key_sheet_unless_typing_or_a_modifier_owns_it() {
        let q = KeyEvent::new("?");
        assert!(opens_key_sheet(&q, false));
        assert!(opens_key_sheet(&q.clone().shift(), false), "with Shift too");
        assert!(!opens_key_sheet(&q, true), "a field owns the key");
        assert!(!opens_key_sheet(&q.clone().ctrl(), false));
        assert!(!opens_key_sheet(&q.clone().alt(), false));
        assert!(!opens_key_sheet(&q.clone().meta(), false));
        assert!(!opens_key_sheet(&KeyEvent::new("/"), false));
    }

    #[test]
    fn the_key_sheet_search_keeps_the_rows_that_hold_every_word_and_drops_empty_groups() {
        let groups = shortcut_groups(LINUX);
        assert_eq!(filter_shortcut_groups(&groups, "  "), groups);
        let hit = filter_shortcut_groups(&groups, "palette");
        assert!(!hit.is_empty() && hit.len() < groups.len());
        assert!(hit.iter().all(|g| !g.rows.is_empty()));
        assert!(
            hit.iter().flat_map(|g| &g.rows).any(|r| r.id == "palette"),
            "the palette row is found by its label"
        );
        // By keys, in any case and any order of words.
        let by_keys = filter_shortcut_groups(&groups, "ctrl+shift+j NEXT");
        assert!(
            by_keys
                .iter()
                .flat_map(|g| &g.rows)
                .any(|r| r.id == "next-up")
        );
        assert!(filter_shortcut_groups(&groups, "zzzz nothing").is_empty());
    }

    #[test]
    fn groups_the_shortcuts_in_table_order_for_the_key_sheet() {
        let groups = shortcut_groups(LINUX);
        let total: usize = groups.iter().map(|g| g.rows.len()).sum();
        assert_eq!(total, shortcuts(LINUX).len());
        assert_eq!(groups[0].group, "Window");
        assert!(groups.iter().any(|g| g.group == "Focus"));
        let jump = shortcuts(LINUX)
            .into_iter()
            .find(|s| s.id == "jump-agent")
            .unwrap();
        assert_eq!(jump.display, "Alt+1 to 9");
        assert_eq!(
            shortcuts(MAC)
                .into_iter()
                .find(|s| s.id == "jump-agent")
                .unwrap()
                .display,
            "⌥1 to 9"
        );
    }
}
