//! Text services (task K5): markdown that cannot run or load anything, the highlighter's contrast, the diff parser and the
//! widgets' AccessKit nodes. Everything renders headless: an egui `Context` runs frames with no window and no GPU.

use bevy_ui_core::tokens::{Theme, Tokens, contrast};
use bevy_ui_kit::diff::{self, Change, DiffOptions, LineKind};
use bevy_ui_kit::egui::{
    self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, accesskit,
};
use bevy_ui_kit::highlight::{self, Lang, TokenKind};
use bevy_ui_kit::markdown::{self, Block};

fn all_tokens() -> Vec<Tokens> {
    Theme::all()
        .into_iter()
        .map(|t| Tokens::for_theme(t, false))
        .collect()
}

/// A headless context with AccessKit on, and a runner for one frame with the given events.
struct Harness {
    ctx: egui::Context,
    last: Option<accesskit::TreeUpdate>,
    opened_urls: usize,
}

impl Harness {
    fn new() -> Harness {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        Harness {
            ctx,
            last: None,
            opened_urls: 0,
        }
    }

    fn frame(&mut self, events: Vec<Event>, mut ui_fn: impl FnMut(&mut egui::Ui)) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 700.0))),
            events,
            ..RawInput::default()
        };
        let out = self.ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| ui_fn(ui));
        });
        self.opened_urls += out
            .platform_output
            .commands
            .iter()
            .filter(|c| matches!(c, egui::OutputCommand::OpenUrl(_)))
            .count();
        if out.platform_output.accesskit_update.is_some() {
            self.last = out.platform_output.accesskit_update;
        }
    }

    fn nodes(&self) -> Vec<&accesskit::Node> {
        self.last
            .as_ref()
            .map(|u| u.nodes.iter().map(|(_, n)| n).collect())
            .unwrap_or_default()
    }

    fn with_role(&self, role: accesskit::Role) -> Vec<&accesskit::Node> {
        self.nodes()
            .into_iter()
            .filter(|n| n.role() == role)
            .collect()
    }
}

fn click(at: Pos2) -> [Vec<Event>; 3] {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    [
        vec![Event::PointerMoved(at)],
        vec![button(true)],
        vec![button(false)],
    ]
}

// ---- markdown safety ----

const LINKS: &str =
    "[safe](https://example.com/a) and [evil](javascript:alert(1)) and [local](file:///etc/passwd)";

#[test]
fn only_allowed_links_are_clickable_and_only_through_the_callback() {
    let t = Tokens::for_theme(Theme::all()[0], false);
    let mut h = Harness::new();
    let mut hits = Vec::new();
    for _ in 0..2 {
        h.frame(vec![], |ui| {
            hits = markdown::show(ui, &t, LINKS, &mut |_| {}).links
        });
    }
    assert_eq!(hits.len(), 3, "{hits:?}");
    let clickable: Vec<_> = hits
        .iter()
        .filter(|l| l.clickable)
        .map(|l| l.url.as_str())
        .collect();
    assert_eq!(clickable, vec!["https://example.com/a"]);

    // Click every link; the host callback sees only the allowed one, and the widget opens nothing itself.
    let mut opened: Vec<String> = Vec::new();
    for link in &hits {
        for events in click(link.rect.center()) {
            h.frame(events, |ui| {
                markdown::show(ui, &t, LINKS, &mut |u| opened.push(u.to_string()));
            });
        }
    }
    assert_eq!(
        opened,
        vec!["https://example.com/a".to_string()],
        "javascript: and file: links never reach the host"
    );
    assert_eq!(
        h.opened_urls, 0,
        "the widget does not ask egui to open anything"
    );
}

/// Defect 8: a link that wraps onto a second line is one named `Link` node (egui's own link left an unnamed `Unknown` fragment per
/// extra line), and a press on either line opens it once.
#[test]
fn a_wrapped_link_is_one_named_node_and_both_lines_press() {
    let t = Tokens::for_theme(Theme::all()[0], false);
    let md = "Read the long release guide for the whole upgrade path [and the very long link text that wraps](https://example.com/guide) now.";
    let mut h = Harness::new();
    let mut hits = Vec::new();
    let mut opened: Vec<String> = Vec::new();
    let show = |h: &mut Harness,
                ev: Vec<Event>,
                hits: &mut Vec<markdown::LinkHit>,
                opened: &mut Vec<String>| {
        h.frame(ev, |ui| {
            // A panel's ui cannot be narrowed with `set_max_width`; a child ui with its own rect can.
            let rect = Rect::from_min_size(ui.min_rect().min, egui::vec2(260.0, 400.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                *hits = markdown::show(ui, &t, md, &mut |u| opened.push(u.to_string())).links;
            });
        });
    };
    for _ in 0..3 {
        show(&mut h, vec![], &mut hits, &mut opened);
    }

    let links = h.with_role(accesskit::Role::Link);
    assert_eq!(links.len(), 1, "one Link node, got {}", links.len());
    assert_eq!(
        links[0].label(),
        Some("and the very long link text that wraps")
    );
    let b = links[0].bounds().unwrap();
    assert!(b.y1 - b.y0 > 30.0, "the link spans two lines: {b:?}");
    let unnamed: Vec<_> = h
        .nodes()
        .into_iter()
        .filter(|n| {
            n.role() == accesskit::Role::Unknown
                && (n.supports_action(accesskit::Action::Click)
                    || n.supports_action(accesskit::Action::Focus))
        })
        .collect();
    assert!(
        unnamed.is_empty(),
        "unnamed pressable fragments: {}",
        unnamed.len()
    );
    // Press on the second line of the link (its bottom edge, left part).
    let second = egui::pos2(b.x0 as f32 + 20.0, b.y1 as f32 - 9.0);
    for ev in click(second) {
        show(&mut h, ev, &mut hits, &mut opened);
    }
    assert_eq!(opened, vec!["https://example.com/guide".to_string()]);
}

#[test]
fn an_image_is_drawn_as_text_and_loads_nothing() {
    let t = Tokens::for_theme(Theme::all()[0], false);
    let md = "![tracker](https://tracker.example/pixel.png) and ![](file:///etc/shadow)";
    let blocks = markdown::parse(md);
    let Block::Paragraph(spans) = &blocks[0] else {
        panic!("{blocks:?}")
    };
    assert!(spans.iter().any(|s| s.text == "[image: tracker]"));
    assert!(
        spans
            .iter()
            .any(|s| s.target && s.text.contains("tracker.example/pixel.png")),
        "the URL is shown"
    );
    assert!(spans.iter().all(|s| s.link.is_none()));

    let mut h = Harness::new();
    for _ in 0..2 {
        h.frame(vec![], |ui| {
            markdown::show(ui, &t, md, &mut |_| panic!("an image is not a link"));
        });
    }
    assert!(
        h.ctx.loaders().image.lock().is_empty(),
        "no loader was ever registered or asked"
    );
    let labels: Vec<_> = h
        .nodes()
        .iter()
        .filter_map(|n| n.label().map(str::to_string))
        .collect();
    assert!(
        labels.iter().any(|l| l.contains("[image: tracker]")),
        "{labels:?}"
    );
}

#[test]
fn html_is_inert_text() {
    let t = Tokens::for_theme(Theme::all()[0], false);
    let md = "<script>alert(1)</script>\n\nhi <a href=\"javascript:x()\">trap</a> <img src=\"https://t.example/p.png\">\n";
    let mut h = Harness::new();
    let mut hits = Vec::new();
    for _ in 0..2 {
        h.frame(vec![], |ui| {
            hits = markdown::show(ui, &t, md, &mut |_| panic!("html is not a link")).links
        });
    }
    assert!(hits.is_empty(), "no link came out of the html: {hits:?}");
    let labels: Vec<String> = h
        .nodes()
        .iter()
        .filter_map(|n| n.label().map(str::to_string))
        .collect();
    assert!(
        labels
            .iter()
            .any(|l| l.contains("<a href=\"javascript:x()\">")),
        "the tag text is shown: {labels:?}"
    );
    assert!(h.with_role(accesskit::Role::Link).is_empty());
}

// ---- diff parser (public API) ----

#[test]
fn parser_reads_rename_binary_no_newline_and_crlf_together() {
    let text = "diff --git a/old.rs b/new.rs\nsimilarity index 90%\nrename from old.rs\nrename to new.rs\n--- a/old.rs\n+++ b/new.rs\n@@ -1 +1 @@\n-a\n\\ No newline at end of file\n+b\n\\ No newline at end of file\ndiff --git a/i.png b/i.png\nBinary files a/i.png and b/i.png differ\ndiff --git a/w.txt b/w.txt\r\n--- a/w.txt\r\n+++ b/w.txt\r\n@@ -1 +1 @@\r\n-x\r\n+y\r\n";
    let f = diff::parse_unified(text);
    assert_eq!(f.len(), 3);
    assert_eq!(
        f[0].change,
        Change::Renamed {
            similarity: Some(90)
        }
    );
    assert_eq!(f[0].title(), "old.rs -> new.rs");
    assert!(f[0].hunks[0].lines.iter().all(|l| l.no_newline));
    assert!(f[1].binary);
    assert!(
        f[2].hunks[0]
            .lines
            .iter()
            .all(|l| l.crlf && !l.text.contains('\r'))
    );
    assert_eq!((f[2].added(), f[2].removed()), (1, 1));
}

// ---- highlighter contrast ----

#[test]
fn every_token_colour_reads_on_the_code_surface_in_all_five_themes() {
    for t in all_tokens() {
        for kind in TokenKind::ALL {
            let c = highlight::color(kind, &t);
            let r = contrast(c, t.code_bg);
            assert!(
                r >= 4.5,
                "{}: {kind:?} on code_bg is {r:.2}:1",
                t.theme.id()
            );
        }
    }
}

/// Item 7: every token kind of the light code palette (comments, strings, numbers, keywords, types, functions, constants, keys,
/// punctuation) reads on the light code surface in both light themes at 4.5:1, and with 5:1 for the italic comment (an italic
/// face has thinner strokes, so it keeps room for antialiasing).
#[test]
fn the_light_code_palette_reads_on_the_light_code_surface_for_every_kind() {
    use bevy_ui_core::tokens::Scheme;
    let mut light = 0;
    for t in all_tokens() {
        if t.scheme != Scheme::Light {
            continue;
        }
        light += 1;
        for kind in TokenKind::ALL {
            let r = contrast(highlight::color(kind, &t), t.code_bg);
            let floor = if kind == TokenKind::Comment { 5.0 } else { 4.5 };
            assert!(
                r >= floor,
                "{}: {kind:?} on the light code surface is {r:.2}:1 (floor {floor})",
                t.theme.id()
            );
        }
    }
    assert_eq!(light, 2, "both light themes");
}

#[test]
fn diff_colours_read_on_every_row_tint_in_all_five_themes() {
    for t in all_tokens() {
        for line_kind in [LineKind::Context, LineKind::Added, LineKind::Removed] {
            for (what, bg) in [
                ("row", diff::row_bg(line_kind, &t)),
                ("mark", diff::mark_bg(line_kind, &t)),
            ] {
                for kind in TokenKind::ALL {
                    let r = contrast(highlight::color(kind, &t), bg);
                    assert!(
                        r >= 4.5,
                        "{}: {kind:?} on {line_kind:?} {what} is {r:.2}:1",
                        t.theme.id()
                    );
                }
                for (name, fg) in [
                    ("code text", t.code_text),
                    ("marker", diff::marker_color(line_kind, &t)),
                    ("line number", t.code_ansi[8]),
                ] {
                    let r = contrast(fg, bg);
                    assert!(
                        r >= 4.5,
                        "{}: {name} on {line_kind:?} {what} is {r:.2}:1",
                        t.theme.id()
                    );
                }
            }
        }
        for bg in [t.card, t.hover] {
            for (name, fg) in [("text", t.text), ("dim_on", t.dim_on(bg))] {
                let r = contrast(fg, bg);
                assert!(
                    r >= 4.5,
                    "{}: {name} on a hunk header is {r:.2}:1",
                    t.theme.id()
                );
            }
        }
        // The two tints must be told apart without colour: the marker column does that, and the tints must differ too.
        assert_ne!(
            diff::row_bg(LineKind::Added, &t),
            diff::row_bg(LineKind::Removed, &t)
        );
    }
}

#[test]
fn the_ten_languages_produce_more_than_one_colour() {
    let samples: [(Lang, &str); 10] = [
        (Lang::Rust, "pub fn run() -> String { \"x\".into() } // c"),
        (Lang::Python, "def f(x): return \"a\" # c"),
        (Lang::Go, "func main() { fmt.Println(\"a\") } // c"),
        (Lang::Script, "const x = (y: number) => \"a\"; // c"),
        (Lang::Json, "{\"a\": [1, true]}"),
        (Lang::Toml, "name = \"x\" # c"),
        (Lang::Yaml, "key: \"v\" # c"),
        (Lang::Shell, "echo \"$HOME\" # c"),
        (Lang::Markdown, "# Title"),
        (Lang::Diff, "+added"),
    ];
    for (lang, src) in samples {
        let spans = highlight::highlight_line(lang, src, &mut Default::default());
        let kinds: std::collections::HashSet<_> = spans.iter().map(|s| s.kind).collect();
        let distinct = if lang == Lang::Markdown || lang == Lang::Diff {
            1
        } else {
            2
        };
        assert!(kinds.len() >= distinct, "{lang:?} gave {kinds:?}");
        assert!(
            kinds.iter().any(|k| *k != TokenKind::Plain),
            "{lang:?} coloured nothing"
        );
    }
}

trait TapSorted {
    fn tap_sorted(self) -> Self;
}

impl TapSorted for Vec<String> {
    fn tap_sorted(mut self) -> Self {
        self.sort();
        self
    }
}

// ---- AccessKit ----

#[test]
fn headings_have_a_level_and_code_blocks_name_their_language() {
    let t = Tokens::for_theme(Theme::all()[0], false);
    let md = "# One\n\n## Two\n\ntext\n\n```rust\nfn main() {}\n```\n\n```\nplain\n```\n";
    let mut h = Harness::new();
    for _ in 0..2 {
        h.frame(vec![], |ui| {
            markdown::show(ui, &t, md, &mut |_| {});
        });
    }
    let mut headings: Vec<_> = h
        .with_role(accesskit::Role::Heading)
        .iter()
        .map(|n| (n.level(), n.label().map(str::to_string)))
        .collect();
    headings.sort();
    assert_eq!(
        headings,
        vec![
            (Some(1), Some("One".to_string())),
            (Some(2), Some("Two".to_string()))
        ]
    );
    let mut code: Vec<_> = h
        .with_role(accesskit::Role::Pre)
        .iter()
        .map(|n| {
            (
                n.description().map(str::to_string),
                n.label().map(str::to_string),
            )
        })
        .collect();
    code.sort_by_key(|c| c.0.clone().unwrap_or_default().len());
    assert_eq!(
        code,
        vec![
            (Some("rust".to_string()), Some("fn main() {}".to_string())),
            (Some("plain text".to_string()), Some("plain".to_string())),
        ]
    );
}

const THREE_HUNKS: &str = "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,3 +1,3 @@\n a\n-b\n+c\n d\n@@ -20,3 +20,3 @@\n e\n-f\n+g\n h\n@@ -40,3 +40,4 @@ fn z()\n i\n+j\n k\n l\n";

fn show_diff(
    h: &mut Harness,
    events: Vec<Event>,
    files: &[diff::FileDiff],
    t: &Tokens,
    opts: &DiffOptions,
) -> diff::DiffResponse {
    let mut resp = diff::DiffResponse::default();
    h.frame(events, |ui| resp = diff::show(ui, "d", files, t, opts));
    resp
}

#[test]
fn diff_lines_are_announced_as_added_and_removed() {
    let t = Tokens::for_theme(Theme::all()[0], false);
    let files = diff::parse_unified(THREE_HUNKS);
    for wrap in [true, false] {
        let mut h = Harness::new();
        let opts = DiffOptions {
            wrap,
            ..Default::default()
        };
        for _ in 0..2 {
            show_diff(&mut h, vec![], &files, &t, &opts);
        }
        let mut added: Vec<_> = h
            .with_role(accesskit::Role::ContentInsertion)
            .iter()
            .filter_map(|n| n.label().map(str::to_string))
            .collect();
        let mut removed: Vec<_> = h
            .with_role(accesskit::Role::ContentDeletion)
            .iter()
            .filter_map(|n| n.label().map(str::to_string))
            .collect();
        added.sort();
        removed.sort();
        assert_eq!(
            added,
            vec!["added, line 2: c", "added, line 21: g", "added, line 41: j"]
                .into_iter()
                .map(String::from)
                .collect::<Vec<_>>()
                .tap_sorted(),
            "wrap={wrap}"
        );
        assert_eq!(
            removed,
            vec!["removed, line 2: b", "removed, line 21: f"]
                .into_iter()
                .map(String::from)
                .collect::<Vec<_>>()
                .tap_sorted(),
            "wrap={wrap}"
        );
        let mut heads: Vec<_> = h
            .with_role(accesskit::Role::Heading)
            .iter()
            .map(|n| (n.level(), n.label().unwrap_or("").to_string()))
            .collect();
        heads.sort();
        assert_eq!(heads.iter().filter(|h| h.0 == Some(2)).count(), 1);
        assert!(
            heads
                .iter()
                .any(|h| h.1.starts_with("src/lib.rs, modified, +3 -2")),
            "{heads:?}"
        );
        assert_eq!(heads.iter().filter(|h| h.0 == Some(3)).count(), 3);
        for n in 1..=3 {
            assert!(
                heads
                    .iter()
                    .any(|h| h.1.starts_with(&format!("Hunk {n} of 3"))),
                "{heads:?}"
            );
        }
    }
}

#[test]
fn every_theme_draws_a_diff() {
    let files = diff::parse_unified(THREE_HUNKS);
    for t in all_tokens() {
        let mut h = Harness::new();
        let mut painted = 0;
        for _ in 0..2 {
            painted = show_diff(&mut h, vec![], &files, &t, &DiffOptions::default()).rows_painted;
        }
        assert!(painted >= 15, "{}: {painted} rows", t.theme.id());
    }
}

#[test]
fn bracket_keys_move_focus_between_hunks_and_stop_at_the_ends() {
    let t = Tokens::for_theme(Theme::all()[0], false);
    let files = diff::parse_unified(THREE_HUNKS);
    let opts = DiffOptions::default();
    let mut h = Harness::new();
    let ids = show_diff(&mut h, vec![], &files, &t, &opts).hunk_ids;
    assert_eq!(ids.len(), 3);
    h.ctx.memory_mut(|m| m.request_focus(ids[0]));
    show_diff(&mut h, vec![], &files, &t, &opts);
    show_diff(&mut h, vec![], &files, &t, &opts);
    assert!(h.ctx.memory(|m| m.has_focus(ids[0])));

    let key = |k: Key| Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let focused = |h: &Harness| ids.iter().position(|id| h.ctx.memory(|m| m.has_focus(*id)));

    for expected in [1, 2, 2] {
        show_diff(&mut h, vec![key(Key::CloseBracket)], &files, &t, &opts);
        show_diff(&mut h, vec![], &files, &t, &opts);
        assert_eq!(focused(&h), Some(expected), "after ]");
    }
    for expected in [1, 0, 0] {
        show_diff(&mut h, vec![key(Key::OpenBracket)], &files, &t, &opts);
        show_diff(&mut h, vec![], &files, &t, &opts);
        assert_eq!(focused(&h), Some(expected), "after [");
    }
}

#[test]
fn brackets_do_nothing_when_focus_is_elsewhere() {
    let t = Tokens::for_theme(Theme::all()[0], false);
    let files = diff::parse_unified(THREE_HUNKS);
    let opts = DiffOptions::default();
    let mut h = Harness::new();
    let ids = show_diff(&mut h, vec![], &files, &t, &opts).hunk_ids;
    let key = Event::Key {
        key: Key::CloseBracket,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    show_diff(&mut h, vec![key], &files, &t, &opts);
    show_diff(&mut h, vec![], &files, &t, &opts);
    assert!(ids.iter().all(|id| !h.ctx.memory(|m| m.has_focus(*id))));
}

#[test]
fn long_context_folds_and_keeps_three_lines_each_side() {
    let t = Tokens::for_theme(Theme::all()[0], false);
    let mut text = String::from("diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,22 +1,22 @@\n");
    for i in 0..10 {
        text.push_str(&format!(" ctx{i}\n"));
    }
    text.push_str("-old\n+new\n");
    for i in 0..10 {
        text.push_str(&format!(" tail{i}\n"));
    }
    let files = diff::parse_unified(&text);
    let opts = DiffOptions {
        keep_context: 3,
        ..Default::default()
    };
    let mut h = Harness::new();
    for _ in 0..2 {
        show_diff(&mut h, vec![], &files, &t, &opts);
    }
    let buttons: Vec<_> = h
        .with_role(accesskit::Role::Button)
        .iter()
        .filter_map(|n| n.label().map(str::to_string))
        .collect();
    assert!(
        buttons.iter().any(|l| l == "Show 7 unchanged lines"),
        "{buttons:?}"
    );
    let unchanged = h
        .nodes()
        .iter()
        .filter(|n| n.label().is_some_and(|l| l.starts_with("unchanged")))
        .count();
    assert_eq!(unchanged, 6, "three kept on each side of the change");
}

// ---------------------------------------------------------------- code and diff surfaces (defects 1 and 2)

/// Every code block, in every theme, is on the code surface and every run of its text reads at 4.5:1 on it. The runs and the
/// surface come from `markdown::code_look`, the function the widget draws with, for the markdown fence and for the board's block.
#[test]
fn code_blocks_read_at_4_5_on_the_code_surface_in_every_theme() {
    let fence = "```rust\nfn main() { let s = \"x\"; // note\n    run(1, 2.5, true);\n}\n```\n";
    let blocks = markdown::parse(fence);
    let Some(Block::Code { info, text }) = blocks.first() else {
        panic!("{blocks:?}")
    };
    let samples = [
        (Lang::from_name(info), text.as_str()),
        (
            Some(Lang::Rust),
            "fn fleet(agents: &[Agent]) -> usize {\n    // count the ones waiting\n    agents.iter().count()\n}\n",
        ),
        (None, "plain text with no language"),
    ];
    for t in all_tokens() {
        for (lang, src) in samples {
            let look = markdown::code_look(&t, src, lang);
            assert_eq!(look.surface, t.code_bg, "{}", t.theme.id());
            assert!(!look.runs.is_empty());
            for r in &look.runs {
                if r.text.trim().is_empty() {
                    continue;
                }
                let c = contrast(r.color, look.surface);
                assert!(
                    c >= 4.5,
                    "{} {:?}: {:?} is {c:.2}:1 on the code surface",
                    t.theme.id(),
                    r.text,
                    r.color
                );
            }
        }
    }
}

/// The diff's chrome (file line, hunk and fold rows, rings) is one family with its body, in every theme: all of it on the code
/// surface lifted a few percent, with text at 4.5:1 and the ring at 3:1 on every fill, and the changed-line fills still read.
#[test]
fn the_diff_chrome_matches_the_body_surface_in_every_theme() {
    for t in all_tokens() {
        let c = diff::colors(&t);
        let id = t.theme.id();
        assert_eq!(c.body, t.code_bg, "{id}");
        for (what, fill) in [
            ("file", c.file_fill),
            ("note", c.note_fill),
            ("hover", c.note_hover),
        ] {
            assert!(
                contrast(fill, c.body) < 1.5,
                "{id}: the {what} fill is not on the body surface ({:.2}:1)",
                contrast(fill, c.body)
            );
            assert!(contrast(c.ring, fill) >= 3.0, "{id}: ring on {what}");
        }
        assert!(
            contrast(c.file_text, c.file_fill) >= 4.5,
            "{id}: file line text"
        );
        assert!(contrast(c.note_text, c.note_fill) >= 4.5, "{id}: hunk text");
        assert!(
            contrast(c.note_text, c.note_hover) >= 4.5,
            "{id}: hunk text, hovered"
        );
        for kind in [LineKind::Added, LineKind::Removed, LineKind::Context] {
            let bg = diff::row_bg(kind, &t);
            assert!(contrast(t.code_text, bg) >= 4.5, "{id} {kind:?}");
        }
    }
}

/// The text of every painted run (galley) of one frame of a diff drawn `width` wide.
fn painted_text(files: &[diff::FileDiff], width: f32) -> Vec<String> {
    let ctx = egui::Context::default();
    let t = Tokens::for_theme(Theme::Dark, false);
    let mut texts = Vec::new();
    for _ in 0..2 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 600.0))),
            ..RawInput::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                diff::show(ui, "d", files, &t, &DiffOptions::default());
            });
        });
        texts = out
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(ts) => Some(ts.galley.text().to_string()),
                _ => None,
            })
            .collect();
    }
    texts
}

#[test]
fn a_hunk_header_wider_than_the_diff_is_cut_with_an_ellipsis_at_the_column_edge() {
    let files = diff::parse_unified(
        "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@ fn a_function_with_a_name_that_is_far_too_long_to_fit_in_the_column()\n x\n-old\n+new\n",
    );
    let header = files[0].hunks[0].header();
    let wide = painted_text(&files, 900.0);
    assert!(
        wide.contains(&header),
        "a wide diff draws the whole header, got {wide:?}"
    );
    let narrow = painted_text(&files, 160.0);
    let cut = narrow
        .iter()
        .find(|s| s.starts_with("@@") && s.ends_with('\u{2026}'))
        .unwrap_or_else(|| {
            panic!("a narrow diff cuts the header with an ellipsis, got {narrow:?}")
        });
    assert!(
        cut.len() < header.len(),
        "{cut:?} is shorter than {header:?}"
    );
    assert!(
        !narrow.contains(&header),
        "the whole header is not drawn in a narrow diff"
    );
}
