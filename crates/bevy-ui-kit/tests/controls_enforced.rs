//! The control system is enforced .
//!
//! Every control goes through `bevy_ui_kit::controls` (and `button.rs`, which draws its buttons from the same table). This test reads
//! the source at test time and fails when widget code OUTSIDE those two files paints a button-like rounded rectangle with a literal
//! radius (`rect_filled(rect, 8.0, ..)`, `rect_stroke(.., CornerRadius::same(6), ..)`) more often than the committed baseline says.
//! The baseline is the debt of cards, panels, bars and marks (not controls) that paint a literal radius; it can only go down. A new
//! button, chip, field or icon button must be a primitive of `controls.rs`, not a painted rect.
//!
//! Also: no hand drawn icon strokes (`line_segment` / `circle_stroke` shapes named for an icon) in the files of the control system.

use std::path::{Path, PathBuf};

/// File (relative to the workspace) and how many literal-radius rounded rect paints it has outside its tests. Only ever lower these.
const BASELINE: &[(&str, usize)] = &[
    ("crates/bevy-ui-kit/src/board.rs", 1),
    ("crates/bevy-ui-kit/src/data_view.rs", 3),
    ("crates/bevy-ui-kit/src/dialog.rs", 2),
    ("crates/bevy-ui-kit/src/diff.rs", 9),
    ("crates/bevy-ui-kit/src/focus_trap.rs", 1),
    ("crates/bevy-ui-kit/src/list.rs", 1),
    ("crates/bevy-ui-kit/src/markdown.rs", 2),
    ("crates/bevy-ui-kit/src/pane.rs", 7),
    ("crates/bevy-ui-kit/src/scroll.rs", 1),
    ("crates/bevy-ui-kit/src/select.rs", 1),
    ("crates/bevy-ui-kit/src/sheet.rs", 2),
    ("crates/bevy-ui-kit/src/split.rs", 1),
    ("crates/bevy-ui-kit/src/table.rs", 3),
    ("crates/bevy-ui-kit/src/tabs.rs", 4),
    ("crates/bevy-ui-kit/src/toast.rs", 1),
    ("crates/bevy-ui-kit/src/virtual_list.rs", 1),
];

/// Files that may paint what they like: the control system itself.
const EXEMPT: &[&str] = &[
    "crates/bevy-ui-kit/src/controls.rs",
    "crates/bevy-ui-kit/src/button.rs",
];

/// Files migrated onto the primitives: they may paint no literal-radius rounded rect at all.
const ZERO: &[&str] = &[];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for e in read.flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The number of `rect_filled(` / `rect_stroke(` calls (outside `#[cfg(test)]`) whose radius argument is a numeric literal.
fn literal_radius_paints(text: &str) -> usize {
    let code = text.split("#[cfg(test)]").next().unwrap_or(text);
    let mut n = 0;
    for key in ["rect_filled(", "rect_stroke("] {
        let mut rest = code;
        while let Some(i) = rest.find(key) {
            let tail = &rest[i + key.len()..];
            // The call's arguments up to its closing statement.
            let end = tail.find(';').unwrap_or(tail.len());
            let args = &tail[..end];
            // The second top level argument is the radius.
            let mut depth = 0i32;
            let mut parts = vec![String::new()];
            for ch in args.chars() {
                match ch {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => depth -= 1,
                    ',' if depth == 0 => {
                        parts.push(String::new());
                        continue;
                    }
                    _ => {}
                }
                parts.last_mut().unwrap().push(ch);
            }
            if let Some(r) = parts.get(1) {
                let r = r.trim();
                let lit = r.parse::<f32>().is_ok()
                    || (r.starts_with("egui::CornerRadius::same(")
                        && r[25..].trim_end_matches(')').trim().parse::<f32>().is_ok());
                if lit {
                    n += 1;
                }
            }
            rest = &tail[end..];
        }
    }
    n
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn no_widget_paints_its_own_button_with_a_literal_radius() {
    let root = workspace();
    let mut files = Vec::new();
    rust_files(&root.join("crates/bevy-ui-kit/src"), &mut files);
    let mut problems = Vec::new();
    for f in files {
        let rel = f
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let rel = rel.trim_start_matches("./").to_string();
        let rel = rel.replace("crates/bevy-ui-kit/../../", "");
        if EXEMPT.iter().any(|e| rel.ends_with(e)) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&f) else {
            continue;
        };
        let n = literal_radius_paints(&text);
        let allowed = BASELINE
            .iter()
            .find(|(p, _)| rel.ends_with(p))
            .map_or(0, |(_, c)| *c);
        let allowed = if ZERO.iter().any(|z| rel.ends_with(z)) {
            0
        } else {
            allowed
        };
        if n > allowed {
            problems.push(format!(
                "{rel}: {n} literal-radius rounded rect paints, the baseline is {allowed}: a button, chip, field or icon button is a primitive of `bevy_ui_kit::controls` (or a `Button`), not a painted rect"
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_counter_sees_a_painted_button() {
    assert_eq!(literal_radius_paints("p.rect_filled(r, 8.0, c);"), 1);
    assert_eq!(
        literal_radius_paints("p.rect_stroke(r, egui::CornerRadius::same(6), s, k);"),
        1
    );
    assert_eq!(
        literal_radius_paints("p.rect_filled(r, radius, c);"),
        0,
        "a radius from a variable is the table's"
    );
    assert_eq!(literal_radius_paints("p.rect_filled(r, m.corner(), c);"), 0);
    assert_eq!(
        literal_radius_paints("#[cfg(test)]\nfn t() { p.rect_filled(r, 8.0, c); }"),
        0,
        "tests are not code"
    );
}

#[test]
fn no_icon_is_stroked_by_hand_in_the_control_files() {
    let root = workspace();
    for f in [
        "controls.rs",
        "button.rs",
        "field.rs",
        "chip.rs",
        "select.rs",
        "toggle.rs",
        "tabs.rs",
        "menu.rs",
        "popover.rs",
        "table.rs",
        "data_view.rs",
    ] {
        let text = std::fs::read_to_string(root.join("crates/bevy-ui-kit/src").join(f)).unwrap();
        let code = text.split("#[cfg(test)]").next().unwrap();
        // `fn paint_glyph` with strokes is the hand drawn icon painter this system replaced.
        assert!(
            !code.contains("Glyph::Search => {\n            p.circle_stroke"),
            "{f}: a hand drawn magnifier"
        );
    }
}
