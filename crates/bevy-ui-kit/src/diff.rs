//! Diff widget for Changes and Approvals (task K5).
//!
//! Two halves: `parse_unified` turns `git diff` text into `FileDiff`s with hunks, and `show` draws them. Added and removed
//! lines carry a `+` or `-` marker in their own column as well as a tint, and an AccessKit label that starts with "added" or
//! "removed", so colour is never the only cue. Hunk headers take focus: Tab walks them, `]` and `[` (or `n` and `p`) jump
//! to the next and previous one.
//!
//! One surface rule: the whole diff sits on the code surface (`Tokens::code_bg`: dark in the dark themes, a step under the panel in
//! the light ones), like a code block, inside a 1 px outline. The body rows are that surface tinted for a change; the file line,
//! the hunk headers and the fold rows are the same surface lifted a few percent towards the code text colour (`colors`), so the
//! header never turns light while the body stays dark. Their text is the code text colour (file line) or the palette grey (hunk
//! and fold rows), and the focus ring is the code text
//! colour, because the theme accent can be dark and would vanish on this surface. `colors` is the single source: the drawing
//! code and the contrast tests read it.

use std::collections::HashMap;
use std::ops::Range;

use bevy_egui::egui::{
    self, Align, Align2, Color32, FontId, Id, Key, Modifiers, Pos2, Rect, Sense, Stroke,
    TextFormat, Ui, Vec2, WidgetInfo, WidgetType, accesskit, text::LayoutJob,
};
use bevy_ui_core::text::hidden;
use bevy_ui_core::tokens::{Rgb, Tokens, type_scale};

use crate::highlight::{self, Lang, State, TokenKind};

// ---- model ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Context,
    Added,
    Removed,
}

impl LineKind {
    /// The word a screen reader speaks, and the one tests look for.
    pub fn word(self) -> &'static str {
        match self {
            LineKind::Context => "unchanged",
            LineKind::Added => "added",
            LineKind::Removed => "removed",
        }
    }

    pub fn marker(self) -> char {
        match self {
            LineKind::Context => ' ',
            LineKind::Added => '+',
            LineKind::Removed => '-',
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    /// The line number in the old file (not on an added line) and in the new file (not on a removed line).
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    pub text: String,
    /// The file has no newline after this line (`\ No newline at end of file`).
    pub no_newline: bool,
    /// The line ended in CRLF in the diff text; the CR is not part of `text`.
    pub crlf: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    pub old_start: u32,
    pub old_len: u32,
    pub new_start: u32,
    pub new_len: u32,
    /// The text after the second `@@` (git puts the enclosing function there).
    pub section: String,
    pub lines: Vec<DiffLine>,
}

impl Hunk {
    pub fn header(&self) -> String {
        let range = |s: u32, l: u32| {
            if l == 1 {
                s.to_string()
            } else {
                format!("{s},{l}")
            }
        };
        let mut h = format!(
            "@@ -{} +{} @@",
            range(self.old_start, self.old_len),
            range(self.new_start, self.new_len)
        );
        if !self.section.is_empty() {
            h.push(' ');
            h.push_str(&self.section);
        }
        h
    }

    pub fn added(&self) -> usize {
        self.lines
            .iter()
            .filter(|l| l.kind == LineKind::Added)
            .count()
    }

    pub fn removed(&self) -> usize {
        self.lines
            .iter()
            .filter(|l| l.kind == LineKind::Removed)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Modified,
    Added,
    Deleted,
    Renamed { similarity: Option<u8> },
    Copied { similarity: Option<u8> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    pub old_path: Option<String>,
    pub new_path: Option<String>,
    pub change: Change,
    pub binary: bool,
    /// `(old, new)` file modes when they changed (`100644`, `100755`).
    pub mode_change: Option<(String, String)>,
    pub hunks: Vec<Hunk>,
}

impl FileDiff {
    fn empty() -> FileDiff {
        FileDiff {
            old_path: None,
            new_path: None,
            change: Change::Modified,
            binary: false,
            mode_change: None,
            hunks: Vec::new(),
        }
    }

    /// The path to show: the new one, or the old one for a deleted file.
    pub fn path(&self) -> &str {
        self.new_path
            .as_deref()
            .or(self.old_path.as_deref())
            .unwrap_or("(unknown file)")
    }

    pub fn added(&self) -> usize {
        self.hunks.iter().map(Hunk::added).sum()
    }

    pub fn removed(&self) -> usize {
        self.hunks.iter().map(Hunk::removed).sum()
    }

    /// "src/a.rs", or "old.rs -> new.rs" for a rename or copy.
    pub fn title(&self) -> String {
        match (&self.change, &self.old_path, &self.new_path) {
            (Change::Renamed { .. } | Change::Copied { .. }, Some(o), Some(n)) => {
                format!("{o} -> {n}")
            }
            _ => self.path().to_string(),
        }
    }

    /// One line a reader can take in: "modified, +3 -1", "renamed (97%), +0 -0", "binary file".
    pub fn summary(&self) -> String {
        let what = match &self.change {
            Change::Modified => "modified".to_string(),
            Change::Added => "new file".to_string(),
            Change::Deleted => "deleted".to_string(),
            Change::Renamed {
                similarity: Some(s),
            } => format!("renamed ({s}%)"),
            Change::Renamed { similarity: None } => "renamed".to_string(),
            Change::Copied {
                similarity: Some(s),
            } => format!("copied ({s}%)"),
            Change::Copied { similarity: None } => "copied".to_string(),
        };
        let mut out = what;
        if self.binary {
            out.push_str(", binary file");
        } else {
            out.push_str(&format!(", +{} -{}", self.added(), self.removed()));
        }
        if let Some((o, n)) = &self.mode_change {
            out.push_str(&format!(", mode {o} to {n}"));
        }
        out
    }
}

// ---- parser ----

/// Parse the text of `git diff` (or a plain `diff -u`) into files. Text before the first file header is ignored. The parser
/// never panics and never trusts a hunk's counts past the end of the text.
pub fn parse_unified(text: &str) -> Vec<FileDiff> {
    let lines: Vec<&str> = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    let raw: Vec<&str> = text.split('\n').collect();
    let mut files: Vec<FileDiff> = Vec::new();
    let mut cur: Option<FileDiff> = None;
    let mut i = 0;
    // The last element of `split` after a final newline is a phantom empty line.
    let n = if text.ends_with('\n') {
        lines.len() - 1
    } else {
        lines.len()
    };

    let flush = |cur: &mut Option<FileDiff>, files: &mut Vec<FileDiff>| {
        if let Some(f) = cur.take() {
            files.push(f);
        }
    };

    while i < n {
        let line = lines[i];
        if let Some(rest) = line.strip_prefix("diff --git ") {
            flush(&mut cur, &mut files);
            let mut f = FileDiff::empty();
            if let Some((o, nw)) = split_git_header(rest) {
                f.old_path = Some(o);
                f.new_path = Some(nw);
            }
            cur = Some(f);
            i += 1;
            continue;
        }
        if line.starts_with("--- ")
            && i + 1 < n
            && lines[i + 1].starts_with("+++ ")
            && !in_header_only_before_hunk(&cur)
        {
            // A plain unified diff starts a file here.
            flush(&mut cur, &mut files);
            cur = Some(FileDiff::empty());
        }
        let Some(f) = cur.as_mut() else {
            i += 1;
            continue;
        };
        if let Some(rest) = line.strip_prefix("--- ")
            && i + 1 < n
            && lines[i + 1].starts_with("+++ ")
        {
            let new = lines[i + 1].strip_prefix("+++ ").unwrap_or("");
            set_paths(f, rest, new);
            i += 2;
            continue;
        }
        if line.starts_with("@@")
            && let Some((mut hunk, used)) = parse_hunk(&lines[i..n], &raw[i..n])
        {
            hunk.section = hunk.section.trim().to_string();
            f.hunks.push(hunk);
            i += used;
            continue;
        }
        if let Some(v) = line.strip_prefix("new file mode ") {
            f.change = Change::Added;
            let _ = v;
        } else if line.starts_with("deleted file mode ") {
            f.change = Change::Deleted;
        } else if let Some(v) = line.strip_prefix("old mode ") {
            let o = v.trim().to_string();
            f.mode_change = Some((o, f.mode_change.take().map(|m| m.1).unwrap_or_default()));
        } else if let Some(v) = line.strip_prefix("new mode ") {
            let nw = v.trim().to_string();
            f.mode_change = Some((f.mode_change.take().map(|m| m.0).unwrap_or_default(), nw));
        } else if let Some(v) = line.strip_prefix("similarity index ") {
            let s = v.trim().trim_end_matches('%').parse::<u8>().ok();
            match &mut f.change {
                Change::Renamed { similarity } | Change::Copied { similarity } => *similarity = s,
                _ => f.change = Change::Renamed { similarity: s },
            }
        } else if let Some(v) = line.strip_prefix("rename from ") {
            f.old_path = Some(unquote(v));
            if !matches!(f.change, Change::Renamed { .. }) {
                f.change = Change::Renamed { similarity: None };
            }
        } else if let Some(v) = line.strip_prefix("rename to ") {
            f.new_path = Some(unquote(v));
            if !matches!(f.change, Change::Renamed { .. }) {
                f.change = Change::Renamed { similarity: None };
            }
        } else if let Some(v) = line.strip_prefix("copy from ") {
            f.old_path = Some(unquote(v));
            if !matches!(f.change, Change::Copied { .. }) {
                f.change = Change::Copied { similarity: None };
            }
        } else if let Some(v) = line.strip_prefix("copy to ") {
            f.new_path = Some(unquote(v));
            if !matches!(f.change, Change::Copied { .. }) {
                f.change = Change::Copied { similarity: None };
            }
        } else if line.starts_with("Binary files ") && line.ends_with(" differ") {
            f.binary = true;
            if let Some((o, nw)) = binary_paths(line) {
                if o == "/dev/null" {
                    f.change = Change::Added;
                } else if nw == "/dev/null" {
                    f.change = Change::Deleted;
                }
                if f.old_path.is_none() && o != "/dev/null" {
                    f.old_path = Some(strip_prefix_ab(&o));
                }
                if f.new_path.is_none() && nw != "/dev/null" {
                    f.new_path = Some(strip_prefix_ab(&nw));
                }
            }
        } else if line.starts_with("GIT binary patch") {
            f.binary = true;
            // The literal and delta blocks that follow are base85 text, not diff lines: skip to the next file.
            i += 1;
            while i < n && !lines[i].starts_with("diff --git ") {
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    flush(&mut cur, &mut files);
    files
}

/// True while the current file has seen only header lines (so a `---` line is its own old-path line, not a new file).
fn in_header_only_before_hunk(cur: &Option<FileDiff>) -> bool {
    matches!(cur, Some(f) if f.hunks.is_empty() && !f.binary)
}

fn set_paths(f: &mut FileDiff, old: &str, new: &str) {
    let old = old.split('\t').next().unwrap_or(old);
    let new = new.split('\t').next().unwrap_or(new);
    let (old, new) = (unquote(old), unquote(new));
    if old == "/dev/null" {
        f.change = Change::Added;
        f.old_path = None;
    } else if f.old_path.is_none()
        || !matches!(f.change, Change::Renamed { .. } | Change::Copied { .. })
    {
        f.old_path = Some(strip_prefix_ab(&old));
    }
    if new == "/dev/null" {
        f.change = Change::Deleted;
        f.new_path = None;
    } else if f.new_path.is_none()
        || !matches!(f.change, Change::Renamed { .. } | Change::Copied { .. })
    {
        f.new_path = Some(strip_prefix_ab(&new));
    }
}

fn strip_prefix_ab(p: &str) -> String {
    for pre in ["a/", "b/"] {
        if let Some(r) = p.strip_prefix(pre) {
            return r.to_string();
        }
    }
    p.to_string()
}

/// Split the rest of a `diff --git` line into its two paths. Handles git's quoting and an unquoted path with spaces.
fn split_git_header(rest: &str) -> Option<(String, String)> {
    if rest.starts_with('"') {
        let end = quoted_end(rest)?;
        let first = unquote(&rest[..end]);
        let second = unquote(rest[end..].trim_start());
        return Some((strip_prefix_ab(&first), strip_prefix_ab(&second)));
    }
    // `a/P b/P` with the same P on both sides is the usual case, and it is unambiguous even when P holds spaces.
    if rest.len() % 2 == 1 {
        let mid = rest.len() / 2;
        if rest.is_char_boundary(mid) && rest.as_bytes()[mid] == b' ' {
            let (a, b) = (&rest[..mid], &rest[mid + 1..]);
            if a.strip_prefix("a/").is_some() && b.strip_prefix("b/").is_some() && a[2..] == b[2..]
            {
                return Some((a[2..].to_string(), b[2..].to_string()));
            }
        }
    }
    let p = rest.find(" b/")?;
    let (a, b) = (&rest[..p], &rest[p + 1..]);
    if rest.contains(" \"") {
        // `a/x "b/y"`
        let q = rest.find(" \"")?;
        return Some((
            strip_prefix_ab(&rest[..q]),
            strip_prefix_ab(&unquote(&rest[q + 1..])),
        ));
    }
    Some((strip_prefix_ab(a), strip_prefix_ab(b)))
}

/// The byte index just past the closing quote of a quoted string at the start of `s`.
fn quoted_end(s: &str) -> Option<usize> {
    let mut esc = false;
    for (i, c) in s.char_indices().skip(1) {
        if esc {
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '"' {
            return Some(i + 1);
        }
    }
    None
}

/// Undo git's C-style path quoting (`"a/caf\303\251"`). An unquoted path is returned as is.
fn unquote(s: &str) -> String {
    let s = s.trim_end();
    let Some(inner) = s.strip_prefix('"').and_then(|r| r.strip_suffix('"')) else {
        return s.to_string();
    };
    let mut bytes: Vec<u8> = Vec::with_capacity(inner.len());
    let b = inner.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' || i + 1 >= b.len() {
            bytes.push(b[i]);
            i += 1;
            continue;
        }
        i += 1;
        match b[i] {
            b'n' => bytes.push(b'\n'),
            b't' => bytes.push(b'\t'),
            b'r' => bytes.push(b'\r'),
            b'a' => bytes.push(7),
            b'b' => bytes.push(8),
            b'f' => bytes.push(12),
            b'v' => bytes.push(11),
            c @ b'0'..=b'7' => {
                let mut v = (c - b'0') as u32;
                let mut k = 0;
                while k < 2 && i + 1 < b.len() && (b'0'..=b'7').contains(&b[i + 1]) {
                    i += 1;
                    v = v * 8 + (b[i] - b'0') as u32;
                    k += 1;
                }
                bytes.push((v & 0xff) as u8);
            }
            c => bytes.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `Binary files a/x and b/y differ` gives ("a/x", "b/y").
fn binary_paths(line: &str) -> Option<(String, String)> {
    let mid = line
        .strip_prefix("Binary files ")?
        .strip_suffix(" differ")?;
    let p = mid.find(" and ")?;
    Some((mid[..p].to_string(), mid[p + 5..].to_string()))
}

/// `@@ -a,b +c,d @@ section`
fn parse_header(line: &str) -> Option<(u32, u32, u32, u32, String)> {
    let rest = line.strip_prefix("@@ -")?;
    let end = rest.find(" @@")?;
    let (ranges, section) = (&rest[..end], &rest[end + 3..]);
    let (old, new) = ranges.split_once(" +")?;
    let parse = |r: &str| -> Option<(u32, u32)> {
        match r.split_once(',') {
            Some((s, l)) => Some((s.parse().ok()?, l.parse().ok()?)),
            None => Some((r.parse().ok()?, 1)),
        }
    };
    let (os, ol) = parse(old)?;
    let (ns, nl) = parse(new)?;
    Some((os, ol, ns, nl, section.to_string()))
}

/// Read one hunk starting at its `@@` line. Returns the hunk and how many input lines it used. The header's counts say where
/// the body ends, so a removed line that starts with `-- ` or an added one that starts with `++ ` is not mistaken for a header.
fn parse_hunk(lines: &[&str], raw: &[&str]) -> Option<(Hunk, usize)> {
    let (os, ol, ns, nl, section) = parse_header(lines[0])?;
    let mut hunk = Hunk {
        old_start: os,
        old_len: ol,
        new_start: ns,
        new_len: nl,
        section,
        lines: Vec::new(),
    };
    let (mut old_left, mut new_left) = (ol, nl);
    let (mut old_no, mut new_no) = (os, ns);
    let mut i = 1;
    while i < lines.len() {
        let line = lines[i];
        if line.starts_with('\\') {
            if let Some(last) = hunk.lines.last_mut() {
                last.no_newline = true;
            }
            i += 1;
            continue;
        }
        if old_left == 0 && new_left == 0 {
            break;
        }
        let crlf = raw[i].ends_with('\r');
        let (kind, text) = match line.as_bytes().first() {
            Some(b'+') => (LineKind::Added, &line[1..]),
            Some(b'-') => (LineKind::Removed, &line[1..]),
            Some(b' ') => (LineKind::Context, &line[1..]),
            // A blank context line whose leading space was trimmed by an editor or a mail client.
            None => (LineKind::Context, ""),
            Some(_) => break,
        };
        let mut dl = DiffLine {
            kind,
            old_no: None,
            new_no: None,
            text: text.to_string(),
            no_newline: false,
            crlf,
        };
        match kind {
            LineKind::Context => {
                dl.old_no = Some(old_no);
                dl.new_no = Some(new_no);
                old_no += 1;
                new_no += 1;
                old_left = old_left.saturating_sub(1);
                new_left = new_left.saturating_sub(1);
            }
            LineKind::Added => {
                dl.new_no = Some(new_no);
                new_no += 1;
                new_left = new_left.saturating_sub(1);
            }
            LineKind::Removed => {
                dl.old_no = Some(old_no);
                old_no += 1;
                old_left = old_left.saturating_sub(1);
            }
        }
        hunk.lines.push(dl);
        i += 1;
    }
    // A "\ No newline" marker right after the last counted line still belongs to it.
    while i < lines.len() && lines[i].starts_with('\\') {
        if let Some(last) = hunk.lines.last_mut() {
            last.no_newline = true;
        }
        i += 1;
    }
    Some((hunk, i))
}

// ---- pure helpers for the view ----

/// Which context lines of a hunk fold away, keeping `keep` lines next to each change. A run folds only when it hides at least
/// two lines, so a fold row never costs more than it saves.
pub fn fold_ranges(lines: &[DiffLine], keep: usize) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    if lines.iter().all(|l| l.kind == LineKind::Context) {
        return out;
    }
    let mut i = 0;
    while i < lines.len() {
        if lines[i].kind != LineKind::Context {
            i += 1;
            continue;
        }
        let s = i;
        while i < lines.len() && lines[i].kind == LineKind::Context {
            i += 1;
        }
        let e = i;
        let (from, to) = match (s == 0, e == lines.len()) {
            (true, _) => (s, e.saturating_sub(keep)),
            (false, true) => ((s + keep).min(e), e),
            (false, false) => ((s + keep).min(e), e.saturating_sub(keep)),
        };
        if to >= from + 2 {
            out.push(from..to);
        }
    }
    out
}

/// The changed middle of a pair of lines: what is left after the common prefix and suffix. None when nothing is shared (the
/// whole line changed, so marking it adds nothing) or when the lines are equal.
pub fn intra_line_range(old: &str, new: &str) -> Option<(Range<usize>, Range<usize>)> {
    if old == new {
        return None;
    }
    let prefix: usize = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let max_suffix = old.len().min(new.len()) - prefix;
    let suffix: usize = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum::<usize>()
        .min(max_suffix);
    if prefix == 0 && suffix == 0 {
        return None;
    }
    Some((prefix..old.len() - suffix, prefix..new.len() - suffix))
}

/// For each removed run followed by an added run of the same length, pair the lines and give the changed range of each.
pub fn intra_marks(lines: &[DiffLine]) -> HashMap<usize, Range<usize>> {
    let mut out = HashMap::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].kind != LineKind::Removed {
            i += 1;
            continue;
        }
        let rs = i;
        while i < lines.len() && lines[i].kind == LineKind::Removed {
            i += 1;
        }
        let as_ = i;
        while i < lines.len() && lines[i].kind == LineKind::Added {
            i += 1;
        }
        if i - as_ == as_ - rs {
            for k in 0..as_ - rs {
                if let Some((a, b)) = intra_line_range(&lines[rs + k].text, &lines[as_ + k].text) {
                    out.insert(rs + k, a);
                    out.insert(as_ + k, b);
                }
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Next,
    Prev,
}

/// The hunk to move to from `current` (an index into `count` hunks). With none current, Next gives the first and Prev the
/// last. It stops at the ends and never wraps, so a held key does not loop.
pub fn hunk_step(current: Option<usize>, count: usize, step: Step) -> Option<usize> {
    if count == 0 {
        return None;
    }
    Some(match (current, step) {
        (None, Step::Next) => 0,
        (None, Step::Prev) => count - 1,
        (Some(c), Step::Next) => (c + 1).min(count - 1),
        (Some(c), Step::Prev) => c.saturating_sub(1),
    })
}

/// `text` cut with an ellipsis so that `measure` (the width of a string, in points) is at most `max_w`: whole characters only, the
/// ellipsis counted. Text that fits is returned as it is; no room for even the ellipsis gives it alone.
pub fn elide_to_width(text: &str, max_w: f32, measure: impl Fn(&str) -> f32) -> String {
    if measure(text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    // The longest prefix that fits with the ellipsis after it (width grows with the prefix, so bisect).
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let cut: String = chars[..mid].iter().collect::<String>() + "\u{2026}";
        if measure(&cut) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "\u{2026}"
}

/// Text safe to lay out: tabs become four spaces and other control characters their visible symbol (U+2400 block), and a
/// zero-width or bidi character is written out as `\u{202E}` (the set and the form of the approvals surface), so hub text
/// cannot move the cursor, hide content or reorder it.
pub fn display_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\t' => out.push_str("    "),
            c if (c as u32) < 0x20 => out.push(char::from_u32(0x2400 + c as u32).unwrap_or('?')),
            '\u{7f}' => out.push('\u{2421}'),
            c if hidden(c) => out.push_str(&format!("\\u{{{:04X}}}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

// ---- colours ----

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

/// The status colour of a changed line in the glass pair (the done green, the blocked red), `None` for context.
pub fn glass_status(kind: LineKind, t: &Tokens) -> Option<Rgb> {
    match kind {
        LineKind::Context => None,
        LineKind::Added => Some(t.done),
        LineKind::Removed => Some(t.blocked),
    }
}

/// The row fill of a line kind: the code surface, tinted green or red for a change. In the glass pair a changed row is the pane with
/// a neutral tint (white or black 4 percent) and the status colour at 10 percent over it.
pub fn row_bg(kind: LineKind, t: &Tokens) -> Rgb {
    if t.macos_glass {
        let ink = if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
            [255; 3]
        } else {
            [0; 3]
        };
        return match glass_status(kind, t) {
            None => crate::markdown::code_surface(t),
            Some(c) => mix(
                mix(t.panel_top, ink, crate::markdown::GLASS_DIFF_NEUTRAL),
                c,
                crate::markdown::GLASS_DIFF_STATUS,
            ),
        };
    }
    match kind {
        LineKind::Context => t.code_bg,
        LineKind::Added => mix(t.code_bg, t.code_ansi[2], 0.09),
        LineKind::Removed => mix(t.code_bg, t.code_ansi[1], 0.09),
    }
}

/// The stronger fill behind the changed part of a line.
pub fn mark_bg(kind: LineKind, t: &Tokens) -> Rgb {
    if t.macos_glass {
        return match glass_status(kind, t) {
            None => crate::markdown::code_surface(t),
            Some(c) => mix(row_bg(kind, t), c, 0.14),
        };
    }
    match kind {
        LineKind::Context => t.code_bg,
        LineKind::Added => mix(t.code_bg, t.code_ansi[2], 0.14),
        LineKind::Removed => mix(t.code_bg, t.code_ansi[1], 0.14),
    }
}

/// `c` (a syntax colour, a marker or a line number) as it is drawn on a changed line of `kind`: in the macOS glass pair the palette,
/// tuned for the teal and blue code backgrounds of the other themes, is moved towards white (dark) or black (light) only as far as
/// it takes to read at 4.5:1 on the row and on its changed-part fill. Everything else is `c`.
pub fn line_ink(c: Rgb, kind: LineKind, t: &Tokens) -> Rgb {
    if !t.macos_glass || kind == LineKind::Context {
        return c;
    }
    let to: Rgb = if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
        [255; 3]
    } else {
        [0; 3]
    };
    let fills = [row_bg(kind, t), mark_bg(kind, t)];
    (0..=100)
        .map(|i| mix(c, to, i as f32 * 0.01))
        .find(|x| {
            fills
                .iter()
                .all(|f| bevy_ui_core::tokens::contrast(*x, *f) >= 4.6)
        })
        .unwrap_or(to)
}

/// The colours of the diff's own chrome (everything but the changed lines, which `row_bg` and `mark_bg` give). All of them are
/// on the code surface; see the module docs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    /// The body: unchanged lines, "Binary file", "No newline".
    pub body: Rgb,
    /// The file line, with `file_text` on it.
    pub file_fill: Rgb,
    pub file_text: Rgb,
    /// A hunk header or a fold row at rest, with `note_text` on it.
    pub note_fill: Rgb,
    /// The same, under the pointer.
    pub note_hover: Rgb,
    pub note_text: Rgb,
    /// The hairline under the file line.
    pub rule: Rgb,
    /// The focus ring of a hunk header or fold row.
    pub ring: Rgb,
}

/// The diff chrome's colours for `t`.
pub fn colors(t: &Tokens) -> Colors {
    let bg = crate::markdown::code_surface(t);
    Colors {
        body: bg,
        file_fill: mix(bg, t.code_text, 0.14),
        file_text: t.code_text,
        note_fill: mix(bg, t.code_text, 0.06),
        note_hover: mix(bg, t.code_text, 0.12),
        note_text: t.code_ansi[7],
        rule: mix(bg, t.code_text, 0.28),
        ring: t.code_text,
    }
}

/// The colour of the `+` or `-` marker.
pub fn marker_color(kind: LineKind, t: &Tokens) -> Rgb {
    match kind {
        LineKind::Context => t.code_ansi[8],
        LineKind::Added => t.code_ansi[10],
        LineKind::Removed => t.code_ansi[9],
    }
}

fn c32(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

// ---- widget ----

#[derive(Debug, Clone)]
pub struct DiffOptions {
    /// Wrap long lines. Off: the diff scrolls sideways.
    pub wrap: bool,
    pub line_numbers: bool,
    /// Colour code by the language of the file's extension.
    pub highlight: bool,
    /// Mark the changed part of a replaced line.
    pub intra_line: bool,
    /// Context lines kept beside a change when a long run folds.
    pub keep_context: usize,
}

impl Default for DiffOptions {
    fn default() -> Self {
        DiffOptions {
            wrap: true,
            line_numbers: true,
            highlight: true,
            intra_line: true,
            keep_context: 3,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DiffResponse {
    /// The focusable header of each hunk, in order over all files.
    pub hunk_ids: Vec<Id>,
    /// The `(file, hunk)` that holds focus now.
    pub focused_hunk: Option<(usize, usize)>,
    /// Rows drawn this frame (rows outside the clip rect are laid out but not painted).
    pub rows_painted: usize,
}

enum Row {
    File(usize),
    Hunk(usize, usize),
    Line(usize, usize, usize),
    Fold(usize, usize, Range<usize>),
    Binary,
    NoNewline,
}

const ROW_PAD: f32 = 3.0;
/// The space between the diff's outline and its rows.
pub const CONTAINER_PAD: f32 = bevy_ui_core::tokens::SPACING[0];
const TARGET: f32 = 24.0;

/// Draw the diff. `id_salt` must differ between diffs on one screen.
pub fn show(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    files: &[FileDiff],
    t: &Tokens,
    opts: &DiffOptions,
) -> DiffResponse {
    let base = ui.make_persistent_id(id_salt);
    let ids_key = base.with("hunk-ids");
    let scroll_key = base.with("scroll-to");

    // The hunk ids of last frame say whether focus is in this diff, so `]` and `[` apply only here.
    let prev_ids: Vec<Id> = ui.data(|d| d.get_temp(ids_key)).unwrap_or_default();
    let focused = ui.memory(|m| m.focused());
    let current = focused.and_then(|f| prev_ids.iter().position(|id| *id == f));
    if current.is_some() {
        let step = ui.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::CloseBracket)
                || i.consume_key(Modifiers::NONE, Key::N)
            {
                Some(Step::Next)
            } else if i.consume_key(Modifiers::NONE, Key::OpenBracket)
                || i.consume_key(Modifiers::NONE, Key::P)
            {
                Some(Step::Prev)
            } else {
                None
            }
        });
        if let Some(step) = step
            && let Some(target) = hunk_step(current, prev_ids.len(), step)
        {
            ui.memory_mut(|m| m.request_focus(prev_ids[target]));
            ui.data_mut(|d| d.insert_temp(scroll_key, prev_ids[target]));
        }
    }

    let mut resp = DiffResponse::default();
    let body = |ui: &mut Ui, resp: &mut DiffResponse| draw(ui, base, files, t, opts, resp);
    // The container: the code surface in a 1 px outline (`highlight::outline`), the card radius, and a pad so no row's square
    // corner reaches the round one.
    let lines: usize = files
        .iter()
        .map(|f| f.hunks.iter().map(|h| h.lines.len()).sum::<usize>() + 1)
        .sum();
    egui::Frame::new()
        .fill(c32(crate::markdown::code_surface(t)))
        .stroke(Stroke::new(1.0, c32(highlight::outline(t))))
        .corner_radius(highlight::block_radius(t, lines))
        .inner_margin(CONTAINER_PAD)
        .show(ui, |ui| {
            if opts.wrap {
                body(ui, &mut resp);
            } else {
                egui::ScrollArea::horizontal()
                    .id_salt(base.with("x"))
                    .auto_shrink([false, true])
                    .show(ui, |ui| body(ui, &mut resp));
            }
        });
    ui.data_mut(|d| d.insert_temp(ids_key, resp.hunk_ids.clone()));
    resp
}

fn draw(
    ui: &mut Ui,
    base: Id,
    files: &[FileDiff],
    t: &Tokens,
    opts: &DiffOptions,
    resp: &mut DiffResponse,
) {
    let cols = colors(t);
    let font = FontId::monospace(type_scale::BODY);
    let small = FontId::monospace(type_scale::CAPTION);
    let char_w = ui
        .painter()
        .layout_no_wrap("0".into(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let max_no = files
        .iter()
        .flat_map(|f| f.hunks.iter())
        .flat_map(|h| [h.old_start + h.old_len, h.new_start + h.new_len])
        .max()
        .unwrap_or(0);
    let digits = max_no.max(99).to_string().len() as f32;
    let num_w = if opts.line_numbers {
        (digits + 1.0) * char_w
    } else {
        0.0
    };
    let gutter = num_w * 2.0 + char_w * 2.5;
    let avail = ui.available_width();

    // Plan the rows.
    let mut rows: Vec<Row> = Vec::new();
    for (fi, f) in files.iter().enumerate() {
        rows.push(Row::File(fi));
        if f.binary {
            rows.push(Row::Binary);
        }
        for (hi, h) in f.hunks.iter().enumerate() {
            rows.push(Row::Hunk(fi, hi));
            let folds = fold_ranges(&h.lines, opts.keep_context);
            let mut li = 0;
            while li < h.lines.len() {
                if let Some(r) = folds.iter().find(|r| r.start == li) {
                    let open = ui
                        .data(|d| d.get_temp::<bool>(base.with(("fold", fi, hi, r.start))))
                        .unwrap_or(false);
                    if open {
                        for k in r.clone() {
                            rows.push(Row::Line(fi, hi, k));
                        }
                    } else {
                        rows.push(Row::Fold(fi, hi, r.clone()));
                    }
                    li = r.end;
                    continue;
                }
                rows.push(Row::Line(fi, hi, li));
                if h.lines[li].no_newline {
                    rows.push(Row::NoNewline);
                }
                li += 1;
            }
        }
    }

    // Lay out line text once: the galleys give the heights, and in unwrapped mode the widest line sets the width.
    let text_w = if opts.wrap {
        (avail - gutter - 8.0).max(char_w * 8.0)
    } else {
        f32::INFINITY
    };
    let marks: HashMap<(usize, usize), HashMap<usize, Range<usize>>> = if opts.intra_line {
        files
            .iter()
            .enumerate()
            .flat_map(|(fi, f)| {
                f.hunks
                    .iter()
                    .enumerate()
                    .map(move |(hi, h)| ((fi, hi), intra_marks(&h.lines)))
            })
            .collect()
    } else {
        HashMap::new()
    };
    let langs: Vec<Option<Lang>> = files
        .iter()
        .map(|f| {
            if opts.highlight {
                Lang::from_path(f.path())
            } else {
                None
            }
        })
        .collect();

    let mut galleys: Vec<Option<std::sync::Arc<egui::Galley>>> = Vec::with_capacity(rows.len());
    let mut widest = 0.0f32;
    for row in &rows {
        let g = match row {
            Row::Line(fi, hi, li) => {
                let line = &files[*fi].hunks[*hi].lines[*li];
                let job = line_job(
                    line,
                    langs[*fi],
                    marks.get(&(*fi, *hi)).and_then(|m| m.get(li)),
                    t,
                    &font,
                    text_w,
                );
                let g = ui.painter().layout_job(job);
                widest = widest.max(g.size().x);
                Some(g)
            }
            _ => None,
        };
        galleys.push(g);
    }
    let width = if opts.wrap {
        avail
    } else {
        avail.max(gutter + widest + 16.0)
    };

    let scroll_key = base.with("scroll-to");
    let scroll_to: Option<Id> = ui.data(|d| d.get_temp(scroll_key));
    let clip = ui.clip_rect();
    // Every row gets its AccessKit node while the diff is small; a huge one only builds nodes for what is on screen.
    let everything = rows.len() <= 3000;
    let spacing = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut hunk_no = 0usize;
    let hunk_total: usize = files.iter().map(|f| f.hunks.len()).sum();

    for (row, galley) in rows.iter().zip(galleys) {
        match row {
            Row::File(fi) => {
                let f = &files[*fi];
                let title = display_text(&f.title());
                let summary = f.summary();
                let g = ui.painter().layout(
                    format!("{title}    {summary}"),
                    FontId::proportional(type_scale::BODY),
                    c32(cols.file_text),
                    if opts.wrap {
                        (width - 16.0).max(40.0)
                    } else {
                        f32::INFINITY
                    },
                );
                let h = (g.size().y + ROW_PAD * 4.0).max(TARGET);
                let (rect, r) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
                if ui.is_rect_visible(rect) {
                    ui.painter().rect_filled(rect, 0.0, c32(cols.file_fill));
                    ui.painter().galley(
                        Pos2::new(rect.left() + 8.0, rect.center().y - g.size().y / 2.0),
                        g,
                        c32(cols.file_text),
                    );
                    ui.painter().hline(
                        rect.x_range(),
                        rect.bottom(),
                        Stroke::new(1.0, c32(cols.rule)),
                    );
                    resp.rows_painted += 1;
                }
                set_node(
                    ui,
                    r.id,
                    accesskit::Role::Heading,
                    Some(2),
                    format!("{title}, {summary}"),
                );
            }
            Row::Binary => {
                let (rect, r) = ui.allocate_exact_size(Vec2::new(width, TARGET), Sense::hover());
                ui.painter().rect_filled(rect, 0.0, c32(cols.body));
                ui.painter().text(
                    Pos2::new(rect.left() + 8.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    "Binary file, not shown",
                    small.clone(),
                    c32(t.code_ansi[8]),
                );
                set_node(
                    ui,
                    r.id,
                    accesskit::Role::Label,
                    None,
                    "Binary file, not shown".into(),
                );
            }
            Row::NoNewline => {
                let (rect, r) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
                ui.painter()
                    .rect_filled(rect, 0.0, c32(crate::markdown::code_surface(t)));
                ui.painter().text(
                    Pos2::new(rect.left() + gutter, rect.center().y),
                    Align2::LEFT_CENTER,
                    "No newline at end of file",
                    small.clone(),
                    c32(t.code_ansi[8]),
                );
                set_node(
                    ui,
                    r.id,
                    accesskit::Role::Label,
                    None,
                    "No newline at end of file".into(),
                );
            }
            Row::Hunk(fi, hi) => {
                let h = &files[*fi].hunks[*hi];
                let id = base.with(("hunk", *fi, *hi));
                resp.hunk_ids.push(id);
                let text = display_text(&h.header());
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, TARGET), Sense::hover());
                // A header wider than the row is cut with an ellipsis at the column edge; the accessible name keeps all of it.
                let shown = {
                    let max_w = (rect.width() - 16.0).max(0.0);
                    let painter = ui.painter();
                    elide_to_width(&text, max_w, |s| {
                        painter
                            .layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
                            .size()
                            .x
                    })
                };
                let r = ui.interact(rect, id, Sense::click());
                if scroll_to == Some(id) {
                    r.scroll_to_me(Some(Align::Center));
                    ui.data_mut(|d| d.remove::<Id>(scroll_key));
                }
                if r.has_focus() {
                    resp.focused_hunk = Some((*fi, *hi));
                }
                let bg = if r.hovered() {
                    cols.note_hover
                } else {
                    cols.note_fill
                };
                if ui.is_rect_visible(rect) {
                    ui.painter().rect_filled(rect, 0.0, c32(bg));
                    ui.painter().text(
                        Pos2::new(rect.left() + 8.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        &shown,
                        font.clone(),
                        c32(cols.note_text),
                    );
                    if r.has_focus() {
                        if t.macos_glass {
                            crate::button::paint_ring_on(
                                ui.painter(),
                                rect.shrink(1.0),
                                t,
                                egui::CornerRadius::ZERO,
                            );
                        } else {
                            ui.painter().rect_stroke(
                                rect.shrink(1.0),
                                0.0,
                                Stroke::new(2.0, c32(cols.ring)),
                                egui::StrokeKind::Inside,
                            );
                        }
                    }
                    resp.rows_painted += 1;
                }
                hunk_no += 1;
                let label = format!(
                    "Hunk {hunk_no} of {hunk_total}, {text}, {} added, {} removed",
                    h.added(),
                    h.removed()
                );
                r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label.clone()));
                set_node(ui, id, accesskit::Role::Heading, Some(3), label);
            }
            Row::Fold(fi, hi, range) => {
                let n = range.len();
                let id = base.with(("fold", *fi, *hi, range.start));
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, TARGET), Sense::hover());
                let r = ui.interact(rect, id, Sense::click());
                let text = format!("{n} unchanged lines");
                let bg = if r.hovered() {
                    cols.note_hover
                } else {
                    cols.note_fill
                };
                ui.painter().rect_filled(rect, 0.0, c32(bg));
                ui.painter().text(
                    Pos2::new(rect.left() + gutter, rect.center().y),
                    Align2::LEFT_CENTER,
                    format!("{text}, show"),
                    small.clone(),
                    c32(cols.note_text),
                );
                if r.has_focus() {
                    if t.macos_glass {
                        crate::button::paint_ring_on(
                            ui.painter(),
                            rect.shrink(1.0),
                            t,
                            egui::CornerRadius::ZERO,
                        );
                    } else {
                        ui.painter().rect_stroke(
                            rect.shrink(1.0),
                            0.0,
                            Stroke::new(2.0, c32(cols.ring)),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
                r.widget_info(|| {
                    WidgetInfo::labeled(WidgetType::Button, true, format!("Show {text}"))
                });
                if r.clicked() || (r.has_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                    ui.data_mut(|d| d.insert_temp(id, true));
                    ui.ctx().request_repaint();
                }
                resp.rows_painted += 1;
            }
            Row::Line(fi, hi, li) => {
                let line = &files[*fi].hunks[*hi].lines[*li];
                let Some(g) = galley else { continue };
                let h = (g.size().y + ROW_PAD * 2.0).max(18.0);
                let id = base.with(("line", *fi, *hi, *li));
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
                let visible = rect.intersects(clip) || everything;
                if rect.intersects(clip) {
                    paint_line(
                        ui,
                        rect,
                        line,
                        g,
                        t,
                        &small,
                        num_w,
                        gutter,
                        opts.line_numbers,
                    );
                    resp.rows_painted += 1;
                }
                if visible {
                    let r = ui.interact(rect, id, Sense::hover());
                    let shown = display_text(&line.text);
                    let n = line.new_no.or(line.old_no).unwrap_or(0);
                    let body = if shown.is_empty() {
                        "blank line".to_string()
                    } else {
                        shown
                    };
                    let role = match line.kind {
                        LineKind::Added => accesskit::Role::ContentInsertion,
                        LineKind::Removed => accesskit::Role::ContentDeletion,
                        LineKind::Context => accesskit::Role::Label,
                    };
                    set_node(
                        ui,
                        r.id,
                        role,
                        None,
                        format!("{}, line {n}: {body}", line.kind.word()),
                    );
                }
            }
        }
    }
    ui.spacing_mut().item_spacing = spacing;
}

fn set_node(ui: &Ui, id: Id, role: accesskit::Role, level: Option<usize>, label: String) {
    crate::a11y::publish(ui.ctx(), id, role, &label, |n| {
        if let Some(l) = level {
            n.set_level(l);
        }
    });
}

fn line_job(
    line: &DiffLine,
    lang: Option<Lang>,
    mark: Option<&Range<usize>>,
    t: &Tokens,
    font: &FontId,
    wrap_w: f32,
) -> LayoutJob {
    let text = display_text(&line.text);
    // The mark range was computed on the raw text; map it through the same char-by-char substitution.
    let mark = mark.map(|m| {
        let map = |at: usize| display_text(&line.text[..at.min(line.text.len())]).len();
        map(m.start)..map(m.end)
    });
    let spans = match lang {
        Some(l) => highlight::highlight_line(l, &text, &mut State::Normal),
        None => vec![highlight::Span {
            range: 0..text.len(),
            kind: TokenKind::Plain,
        }],
    };
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_w;
    job.wrap.break_anywhere = true;
    let mark_fill = c32(mark_bg(line.kind, t));
    for s in spans {
        // Split a span at the edges of the mark.
        let mut cuts = vec![s.range.start, s.range.end];
        if let Some(m) = &mark {
            for p in [m.start, m.end] {
                if p > s.range.start && p < s.range.end && text.is_char_boundary(p) {
                    cuts.push(p);
                }
            }
        }
        cuts.sort_unstable();
        for w in cuts.windows(2) {
            if w[0] == w[1] {
                continue;
            }
            let mut fmt = TextFormat::simple(
                font.clone(),
                c32(line_ink(highlight::color(s.kind, t), line.kind, t)),
            );
            fmt.italics = s.kind == TokenKind::Comment;
            if mark
                .as_ref()
                .is_some_and(|m| w[0] >= m.start && w[1] <= m.end)
            {
                fmt.background = mark_fill;
            }
            job.append(&text[w[0]..w[1]], 0.0, fmt);
        }
    }
    if job.sections.is_empty() {
        job.append("", 0.0, TextFormat::simple(font.clone(), c32(t.code_text)));
    }
    job
}

#[allow(clippy::too_many_arguments)]
fn paint_line(
    ui: &Ui,
    rect: Rect,
    line: &DiffLine,
    galley: std::sync::Arc<egui::Galley>,
    t: &Tokens,
    small: &FontId,
    num_w: f32,
    gutter: f32,
    numbers: bool,
) {
    let p = ui.painter();
    p.rect_filled(rect, 0.0, c32(row_bg(line.kind, t)));
    if t.macos_glass
        && let Some(c) = glass_status(line.kind, t)
    {
        // A changed line wears a 3 px bar of its status colour on the left edge.
        let bar = Rect::from_min_size(
            rect.min,
            Vec2::new(crate::markdown::GLASS_DIFF_GUTTER_W, rect.height()),
        );
        p.rect_filled(bar, 0.0, c32(c));
        crate::button::record_control(ui.ctx(), "diff-gutter", bar);
    }
    let y = rect.top() + ROW_PAD;
    let dim = c32(line_ink(t.code_ansi[8], line.kind, t));
    if numbers {
        let right = |n: Option<u32>, x: f32| {
            if let Some(n) = n {
                p.text(
                    Pos2::new(x, rect.center().y),
                    Align2::RIGHT_CENTER,
                    n.to_string(),
                    small.clone(),
                    dim,
                );
            }
        };
        right(line.old_no, rect.left() + num_w - 4.0);
        right(line.new_no, rect.left() + num_w * 2.0 - 4.0);
    }
    p.text(
        Pos2::new(rect.left() + num_w * 2.0 + 2.0, y),
        Align2::LEFT_TOP,
        line.kind.marker(),
        FontId::monospace(type_scale::BODY),
        c32(line_ink(marker_color(line.kind, t), line.kind, t)),
    );
    p.galley(
        Pos2::new(rect.left() + gutter, y),
        galley,
        c32(line_ink(t.code_text, line.kind, t)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE: &str = "diff --git a/src/auth.rs b/src/auth.rs\nindex 1a2b3c4..5d6e7f8 100644\n--- a/src/auth.rs\n+++ b/src/auth.rs\n@@ -1,3 +1,3 @@ fn verify()\n keep\n-old\n+new\n tail\n";

    #[test]
    fn display_text_writes_out_bidi_and_zero_width_characters() {
        for c in [
            '\u{200B}', '\u{200F}', '\u{202A}', '\u{202E}', '\u{2066}', '\u{2069}', '\u{FEFF}',
        ] {
            let out = display_text(&format!("a{c}b"));
            assert_eq!(out, format!("a\\u{{{:04X}}}b", c as u32));
            assert!(!out.contains(c));
        }
        assert_eq!(display_text("plain \u{e9} text"), "plain \u{e9} text");
    }

    #[test]
    fn parses_a_simple_modification_with_line_numbers() {
        let f = parse_unified(SIMPLE);
        assert_eq!(f.len(), 1);
        let f = &f[0];
        assert_eq!(f.path(), "src/auth.rs");
        assert_eq!(f.change, Change::Modified);
        assert_eq!(f.hunks.len(), 1);
        let h = &f.hunks[0];
        assert_eq!(
            (h.old_start, h.old_len, h.new_start, h.new_len),
            (1, 3, 1, 3)
        );
        assert_eq!(h.section, "fn verify()");
        let l: Vec<_> = h
            .lines
            .iter()
            .map(|l| (l.kind, l.old_no, l.new_no, l.text.as_str()))
            .collect();
        assert_eq!(
            l,
            vec![
                (LineKind::Context, Some(1), Some(1), "keep"),
                (LineKind::Removed, Some(2), None, "old"),
                (LineKind::Added, None, Some(2), "new"),
                (LineKind::Context, Some(3), Some(3), "tail"),
            ]
        );
        assert_eq!((f.added(), f.removed()), (1, 1));
        assert_eq!(f.summary(), "modified, +1 -1");
    }

    #[test]
    fn parses_a_rename_with_and_without_edits() {
        let pure = "diff --git a/old.rs b/new.rs\nsimilarity index 100%\nrename from old.rs\nrename to new.rs\n";
        let f = &parse_unified(pure)[0];
        assert_eq!(
            f.change,
            Change::Renamed {
                similarity: Some(100)
            }
        );
        assert_eq!(
            (f.old_path.as_deref(), f.new_path.as_deref()),
            (Some("old.rs"), Some("new.rs"))
        );
        assert!(f.hunks.is_empty());
        assert_eq!(f.title(), "old.rs -> new.rs");
        assert_eq!(f.summary(), "renamed (100%), +0 -0");

        let edited = "diff --git a/a.rs b/b.rs\nsimilarity index 80%\nrename from a.rs\nrename to b.rs\nindex 1..2 100644\n--- a/a.rs\n+++ b/b.rs\n@@ -1 +1 @@\n-x\n+y\n";
        let f = &parse_unified(edited)[0];
        assert_eq!(
            f.change,
            Change::Renamed {
                similarity: Some(80)
            }
        );
        assert_eq!(
            (f.old_path.as_deref(), f.new_path.as_deref()),
            (Some("a.rs"), Some("b.rs"))
        );
        assert_eq!(f.hunks.len(), 1);
    }

    #[test]
    fn parses_new_deleted_and_mode_changes() {
        let t = "diff --git a/n.txt b/n.txt\nnew file mode 100644\nindex 0000000..e69de29\n--- /dev/null\n+++ b/n.txt\n@@ -0,0 +1 @@\n+hello\ndiff --git a/d.txt b/d.txt\ndeleted file mode 100644\n--- a/d.txt\n+++ /dev/null\n@@ -1 +0,0 @@\n-bye\ndiff --git a/run.sh b/run.sh\nold mode 100644\nnew mode 100755\n";
        let f = parse_unified(t);
        assert_eq!(f.len(), 3);
        assert_eq!((f[0].change.clone(), f[0].path()), (Change::Added, "n.txt"));
        assert_eq!(f[0].old_path, None);
        assert_eq!(
            (f[1].change.clone(), f[1].path()),
            (Change::Deleted, "d.txt")
        );
        assert_eq!(f[1].new_path, None);
        assert_eq!(f[2].mode_change, Some(("100644".into(), "100755".into())));
        assert!(f[2].summary().contains("mode 100644 to 100755"));
    }

    #[test]
    fn parses_binary_files() {
        let t = "diff --git a/img.png b/img.png\nindex 1..2 100644\nBinary files a/img.png and b/img.png differ\ndiff --git a/new.bin b/new.bin\nnew file mode 100644\nindex 0..3\nBinary files /dev/null and b/new.bin differ\ndiff --git a/p.bin b/p.bin\nindex 1..2\nGIT binary patch\nliteral 12\nzc$@(abc\n\nliteral 0\nHcmV?d00001\n\ndiff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b\n";
        let f = parse_unified(t);
        assert_eq!(f.len(), 4);
        assert!(f[0].binary && f[0].hunks.is_empty() && f[0].path() == "img.png");
        assert!(f[1].binary && f[1].change == Change::Added);
        assert!(f[2].binary && f[2].path() == "p.bin");
        assert!(
            !f[3].binary && f[3].hunks.len() == 1,
            "the patch blocks did not swallow the next file"
        );
        assert_eq!(f[0].summary(), "modified, binary file");
    }

    #[test]
    fn marks_a_line_with_no_newline_at_end_of_file() {
        let t = "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@\n a\n-b\n\\ No newline at end of file\n+c\n\\ No newline at end of file\n";
        let h = &parse_unified(t)[0].hunks[0];
        assert_eq!(h.lines.len(), 3);
        assert!(!h.lines[0].no_newline);
        assert!(h.lines[1].no_newline && h.lines[2].no_newline);
        assert_eq!(h.lines[2].text, "c");
    }

    #[test]
    fn strips_crlf_and_remembers_it() {
        let t = "diff --git a/w.txt b/w.txt\r\n--- a/w.txt\r\n+++ b/w.txt\r\n@@ -1,2 +1,2 @@\r\n same\r\n-old\r\n+new\r\n";
        let f = &parse_unified(t)[0];
        assert_eq!(f.path(), "w.txt");
        let h = &f.hunks[0];
        assert_eq!(h.lines.len(), 3);
        assert!(h.lines.iter().all(|l| l.crlf && !l.text.ends_with('\r')));
        assert_eq!(h.lines[1].text, "old");
    }

    #[test]
    fn counts_decide_where_a_hunk_ends() {
        // A removed line whose text starts with "-- " looks like a `--- ` header, and an added one like `+++ `.
        let t = "diff --git a/s.sql b/s.sql\n--- a/s.sql\n+++ b/s.sql\n@@ -1,2 +1,2 @@\n--- comment\n+++ comment\n same\n";
        let f = parse_unified(t);
        assert_eq!(f.len(), 1);
        let h = &f[0].hunks[0];
        assert_eq!(h.lines.len(), 3);
        assert_eq!(
            (h.lines[0].kind, h.lines[0].text.as_str()),
            (LineKind::Removed, "-- comment")
        );
        assert_eq!(
            (h.lines[1].kind, h.lines[1].text.as_str()),
            (LineKind::Added, "++ comment")
        );
    }

    #[test]
    fn reads_quoted_paths_and_spaces() {
        let t = "diff --git \"a/say \\\"hi\\\".txt\" \"b/say \\\"hi\\\".txt\"\n@@ -1 +1 @@\n-c\n+d\ndiff --git \"a/caf\\303\\251\\ttab.txt\" \"b/caf\\303\\251\\ttab.txt\"\n@@ -1 +1 @@\n-e\n+f\ndiff --git a/dir with space/b.txt b/dir with space/b.txt\nnew file mode 100644\n--- /dev/null\n+++ b/dir with space/b.txt\n@@ -0,0 +1 @@\n+hello\n";
        let f = parse_unified(t);
        let paths: Vec<_> = f.iter().map(|f| f.path().to_string()).collect();
        assert_eq!(
            paths,
            vec![
                "say \"hi\".txt",
                "caf\u{e9}\ttab.txt",
                "dir with space/b.txt"
            ]
        );
        assert_eq!(f[2].hunks[0].lines[0].text, "hello");
    }

    #[test]
    fn reads_a_plain_unified_diff_and_ignores_a_preamble() {
        let t = "commit abc\nAuthor: x\n\n    message\n\n--- a/x.txt\t2024-01-01\n+++ b/x.txt\t2024-01-02\n@@ -1 +1 @@\n-a\n+b\n--- a/y.txt\n+++ b/y.txt\n@@ -1 +1 @@\n-c\n+d\n";
        let f = parse_unified(t);
        assert_eq!(f.len(), 2);
        assert_eq!((f[0].path(), f[1].path()), ("x.txt", "y.txt"));
        assert_eq!(f[1].hunks[0].lines[1].text, "d");
    }

    #[test]
    fn elide_to_width_keeps_what_fits_and_cuts_the_rest_with_one_ellipsis() {
        // One point a character: the width is the character count.
        let m = |s: &str| s.chars().count() as f32;
        assert_eq!(elide_to_width("@@ -1 +1 @@", 11.0, m), "@@ -1 +1 @@");
        assert_eq!(elide_to_width("@@ -1 +1 @@", 100.0, m), "@@ -1 +1 @@");
        assert_eq!(elide_to_width("@@ -1 +1 @@", 8.0, m), "@@ -1 +\u{2026}");
        assert_eq!(elide_to_width("abcdef", 1.0, m), "\u{2026}");
        assert_eq!(
            elide_to_width("abcdef", 0.5, m),
            "\u{2026}",
            "no room: the ellipsis alone"
        );
        assert_eq!(elide_to_width("", 0.0, m), "");
        // Whole characters only, whatever their width in bytes.
        assert_eq!(
            elide_to_width("\u{e9}\u{e9}\u{e9}\u{e9}", 3.0, m),
            "\u{e9}\u{e9}\u{2026}"
        );
        for w in 0..14 {
            let out = elide_to_width("@@ -10,7 +10,8 @@", w as f32, m);
            assert!(out.chars().count() <= (w.max(1)) as usize, "{w}: {out:?}");
        }
    }

    #[test]
    fn hunk_header_forms_and_blank_context() {
        let t = "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -5,2 +5,3 @@\n x\n\n+y\n";
        let h = &parse_unified(t)[0].hunks[0];
        assert_eq!(
            (h.old_start, h.old_len, h.new_start, h.new_len),
            (5, 2, 5, 3)
        );
        assert_eq!(h.lines.len(), 3);
        assert_eq!(h.lines[1].kind, LineKind::Context);
        assert_eq!(h.header(), "@@ -5,2 +5,3 @@");
        let one = &parse_unified("diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -7 +7 @@\n-a\n+b\n")[0]
            .hunks[0];
        assert_eq!(one.header(), "@@ -7 +7 @@");
    }

    #[test]
    fn hostile_and_truncated_input_never_panics() {
        for t in [
            "",
            "\n\n",
            "diff --git ",
            "diff --git \"a/x",
            "@@ -1,5 +1,5 @@\n+x",
            "diff --git a/f b/f\n@@ -1,99999 +1,99999 @@\n x\n",
            "diff --git a/f b/f\n@@ nonsense @@\n+x\n",
            "--- a\n+++ b\n@@ -0,0 +0,0 @@\n\\ No newline",
            "diff --git a/\u{e9} b/\u{e9}\n--- a/\u{e9}\n",
        ] {
            let _ = parse_unified(t);
        }
    }

    #[test]
    fn folds_long_context_and_keeps_the_edges() {
        let ctx = |n: usize| DiffLine {
            kind: LineKind::Context,
            old_no: Some(n as u32),
            new_no: Some(n as u32),
            text: String::new(),
            no_newline: false,
            crlf: false,
        };
        let chg = |k| DiffLine {
            kind: k,
            old_no: None,
            new_no: None,
            text: String::new(),
            no_newline: false,
            crlf: false,
        };
        let mut lines: Vec<DiffLine> = (0..10).map(ctx).collect();
        lines.push(chg(LineKind::Added));
        lines.extend((0..12).map(ctx));
        lines.push(chg(LineKind::Removed));
        lines.extend((0..4).map(ctx));
        // leading run 0..10 keeps its last 3 (fold 0..7); middle 11..23 keeps 3 each side (fold 14..20); trailing run of 4 keeps 3, hides 1, so no fold.
        assert_eq!(fold_ranges(&lines, 3), vec![0..7, 14..20]);
        assert!(
            fold_ranges(&lines[..10], 3).is_empty(),
            "a hunk of only context never folds"
        );
        assert_eq!(fold_ranges(&lines, 100), Vec::<Range<usize>>::new());
    }

    #[test]
    fn marks_the_changed_middle_of_a_replaced_line() {
        let (a, b) = intra_line_range("let total = a + b;", "let total = a + c;").unwrap();
        assert_eq!(&"let total = a + b;"[a], "b");
        assert_eq!(&"let total = a + c;"[b], "c");
        assert!(intra_line_range("abc", "xyz").is_none());
        assert!(intra_line_range("same", "same").is_none());
        let (a, b) = intra_line_range("caf\u{e9} au lait", "caf\u{e8} au lait").unwrap();
        assert_eq!(
            (&"caf\u{e9} au lait"[a], &"caf\u{e8} au lait"[b]),
            ("\u{e9}", "\u{e8}")
        );
        let h = &parse_unified("diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@\n-x = 1\n-y = 2\n+x = 3\n+y = 2\n")[0].hunks[0];
        let m = intra_marks(&h.lines);
        assert_eq!(m.len(), 2, "only the pair that differs is marked");
        assert_eq!(&h.lines[0].text[m[&0].clone()], "1");
    }

    #[test]
    fn hunk_steps_stop_at_the_ends() {
        assert_eq!(hunk_step(None, 3, Step::Next), Some(0));
        assert_eq!(hunk_step(None, 3, Step::Prev), Some(2));
        assert_eq!(hunk_step(Some(0), 3, Step::Next), Some(1));
        assert_eq!(hunk_step(Some(2), 3, Step::Next), Some(2));
        assert_eq!(hunk_step(Some(0), 3, Step::Prev), Some(0));
        assert_eq!(hunk_step(Some(1), 0, Step::Next), None);
    }

    #[test]
    fn control_characters_are_made_visible() {
        assert_eq!(display_text("a\tb"), "a    b");
        assert_eq!(display_text("\u{1b}[31m"), "\u{241b}[31m");
        assert_eq!(display_text("x\u{7f}"), "x\u{2421}");
    }
}
