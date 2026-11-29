//! `docs/theming.md` names every token and metric: a field added to `Tokens` or `SkinMetrics` fails here until the page says whether
//! a theme may set it.

use bevy_ui_core::skin::SkinMetrics;
use bevy_ui_core::tokens::Tokens;

fn doc() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/theming.md");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn docs_name_every_field() {
    let doc = doc();
    let mut missing = Vec::new();
    for (what, names) in [
        ("Tokens", Tokens::FIELD_NAMES),
        ("SkinMetrics", SkinMetrics::FIELD_NAMES),
    ] {
        for name in names {
            if !doc.contains(&format!("`{name}`")) {
                missing.push(format!("{what}::{name}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "docs/theming.md does not name: {}",
        missing.join(", ")
    );
}

#[test]
fn the_doc_names_no_field_that_does_not_exist() {
    let doc = doc();
    // The first column of the colour and metric tables: a back-ticked name that starts a table row.
    let known: Vec<&str> = Tokens::FIELD_NAMES
        .iter()
        .chain(SkinMetrics::FIELD_NAMES)
        .copied()
        .collect();
    let mut stale = Vec::new();
    let mut in_ref = false;
    let mut section = String::new();
    for line in doc.lines() {
        if line.contains("<!-- ref:start -->") {
            in_ref = true;
        }
        if line.contains("<!-- ref:end -->") {
            in_ref = false;
        }
        if !in_ref {
            continue;
        }
        if line.starts_with('#') {
            section = line.to_string();
            continue;
        }
        // Only the tables of fields: colours, terminal colours and metrics (not aliases or the whole-look keys).
        if !(section.contains("Colours")
            || section.contains("Metrics")
            || section.contains("Terminal colours"))
        {
            continue;
        }
        if let Some(rest) = line.strip_prefix("| `") {
            if let Some(name) = rest.split('`').next() {
                if !known.contains(&name) && !name.contains('.') {
                    stale.push(name.to_string());
                }
            }
        }
    }
    assert!(
        stale.is_empty(),
        "docs/theming.md names fields that no longer exist: {stale:?}"
    );
}
