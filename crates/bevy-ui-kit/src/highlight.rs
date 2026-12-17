//! Syntax highlighting widget (task K5).
//!
//! A small hand-written tokenizer, not `syntect`: `syntect` brings a regex engine and a bundled syntax set (megabytes of binary
//! and a long compile) to colour ten languages that Changes and replies show. The scanner here is one table-driven lexer plus
//! small line rules for JSON, TOML, YAML, Markdown and diff. It never runs or loads anything: input is text, output is spans.
//!
//! Colours come from the theme's ANSI palette, drawn on the terminal surface (dark in every theme), where every entry used
//! here reads at 4.5:1 or better (the tests check all five themes, plain and under the diff tints).

use std::ops::Range;

use bevy::prelude::*;
use bevy::text::{TextColor, TextFont, TextSpan};
use bevy_ui_core::tokens::{Rgb, Tokens};

use crate::theme::{SurfaceKind, UiFonts, rgb, surface_node};

/// The languages the highlighter knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    Rust,
    Python,
    Go,
    /// TypeScript, JavaScript, JSX and TSX share one lexer.
    Script,
    Json,
    Toml,
    Yaml,
    Shell,
    Markdown,
    Diff,
}

impl Lang {
    pub const ALL: [Lang; 10] = [
        Lang::Rust,
        Lang::Python,
        Lang::Go,
        Lang::Script,
        Lang::Json,
        Lang::Toml,
        Lang::Yaml,
        Lang::Shell,
        Lang::Markdown,
        Lang::Diff,
    ];

    /// The language of a fence info string or a name such as `ts`. Unknown names give None (plain text).
    pub fn from_name(name: &str) -> Option<Lang> {
        let n = name.trim().to_ascii_lowercase();
        Some(match n.split([' ', ',', '{']).next().unwrap_or("") {
            "rust" | "rs" => Lang::Rust,
            "python" | "py" | "python3" => Lang::Python,
            "go" | "golang" => Lang::Go,
            "typescript" | "ts" | "tsx" | "javascript" | "js" | "jsx" | "mjs" | "cjs" => {
                Lang::Script
            }
            "json" | "jsonc" | "json5" => Lang::Json,
            "toml" => Lang::Toml,
            "yaml" | "yml" => Lang::Yaml,
            "shell" | "sh" | "bash" | "zsh" | "console" | "shellscript" => Lang::Shell,
            "markdown" | "md" => Lang::Markdown,
            "diff" | "patch" => Lang::Diff,
            _ => return None,
        })
    }

    /// The language of a file path by its extension (or well-known file name).
    pub fn from_path(path: &str) -> Option<Lang> {
        let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
        match file {
            "Cargo.lock" => return Some(Lang::Toml),
            "Dockerfile" | "Makefile" => return Some(Lang::Shell),
            _ => {}
        }
        let ext = file.rsplit_once('.')?.1;
        Lang::from_name(ext)
    }

    pub fn label(self) -> &'static str {
        match self {
            Lang::Rust => "rust",
            Lang::Python => "python",
            Lang::Go => "go",
            Lang::Script => "typescript",
            Lang::Json => "json",
            Lang::Toml => "toml",
            Lang::Yaml => "yaml",
            Lang::Shell => "shell",
            Lang::Markdown => "markdown",
            Lang::Diff => "diff",
        }
    }
}

/// What a span of source is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    Plain,
    Keyword,
    Type,
    String,
    Number,
    Comment,
    Function,
    Constant,
    Key,
    Punct,
    Added,
    Removed,
}

impl TokenKind {
    pub const ALL: [TokenKind; 12] = [
        TokenKind::Plain,
        TokenKind::Keyword,
        TokenKind::Type,
        TokenKind::String,
        TokenKind::Number,
        TokenKind::Comment,
        TokenKind::Function,
        TokenKind::Constant,
        TokenKind::Key,
        TokenKind::Punct,
        TokenKind::Added,
        TokenKind::Removed,
    ];
}

/// The colour of a token kind: an entry of the theme's code palette (`code_ansi`), or the code text colour.
pub fn color(kind: TokenKind, t: &Tokens) -> Rgb {
    match kind {
        TokenKind::Plain => t.code_text,
        TokenKind::Keyword => t.code_ansi[13],
        TokenKind::Type => t.code_ansi[14],
        TokenKind::String => t.code_ansi[10],
        TokenKind::Number => t.code_ansi[11],
        TokenKind::Comment => t.code_ansi[8],
        TokenKind::Function => t.code_ansi[12],
        TokenKind::Constant => t.code_ansi[9],
        TokenKind::Key => t.code_ansi[4],
        TokenKind::Punct => t.code_ansi[7],
        TokenKind::Added => t.code_ansi[10],
        TokenKind::Removed => t.code_ansi[9],
    }
}

/// The 1 px outline of a code block and of the diff: the hairline `line`, and `border` in High Contrast where a surface edge must
/// read on its own.
pub fn outline(t: &Tokens) -> Rgb {
    if t.theme == bevy_ui_core::tokens::Theme::HighContrast {
        t.border
    } else {
        t.line
    }
}

/// The most a one-line block's corner may be: a fixed small radius, so a line of code is a rounded rectangle and never a capsule
/// (a corner of `min(r_control, height / 2)` is a pill on a short block).
pub const ONE_LINE_MAX_RADIUS: f32 = 8.0;
/// The most an inline code run's corner may be (a run is one text line, about 17 px high).
pub const INLINE_MAX_RADIUS: f32 = 4.0;

/// The corner radius of a code block or the diff container: the card radius, and for a block of one line `r_control` held to
/// `ONE_LINE_MAX_RADIUS` (a card corner on a 24 px line eats the text, and a control corner on it would be a capsule).
pub fn block_radius(t: &Tokens, lines: usize) -> f32 {
    if lines <= 1 {
        t.r_control.min(ONE_LINE_MAX_RADIUS)
    } else {
        t.r_card
    }
}

/// The corner radius of an inline code run: `r_control` held to `INLINE_MAX_RADIUS`.
pub fn inline_radius(t: &Tokens) -> f32 {
    t.r_control.min(INLINE_MAX_RADIUS)
}

/// A coloured byte range of one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub kind: TokenKind,
}

/// What carries from one line to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Normal,
    BlockComment,
    /// Inside a multi-line string or fence that ends at this delimiter.
    Multi(&'static str),
}

/// Highlight a whole text, one span list per line (split on `\n`; a trailing `\r` stays in the last span).
pub fn highlight(lang: Lang, src: &str) -> Vec<Vec<Span>> {
    let mut state = State::Normal;
    src.split('\n')
        .map(|line| highlight_line(lang, line, &mut state))
        .collect()
}

/// Highlight one line. The spans cover the line exactly, in order, with no gaps.
pub fn highlight_line(lang: Lang, line: &str, state: &mut State) -> Vec<Span> {
    let raw = match lang {
        Lang::Rust => lex(&RUST, line, state),
        Lang::Python => lex(&PYTHON, line, state),
        Lang::Go => lex(&GO, line, state),
        Lang::Script => lex(&SCRIPT, line, state),
        Lang::Json => json_keys(line, lex(&JSON, line, state)),
        Lang::Toml => toml_line(line, state),
        Lang::Yaml => yaml_line(line, state),
        Lang::Shell => lex(&SHELL, line, state),
        Lang::Markdown => markdown_line(line, state),
        Lang::Diff => diff_line(line),
    };
    normalize(line, raw)
}

/// Fill gaps with Plain, merge neighbours of one kind, and clamp to the line.
fn normalize(line: &str, raw: Vec<Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::with_capacity(raw.len());
    let mut at = 0;
    let mut push = |range: Range<usize>, kind: TokenKind| {
        if range.is_empty() {
            return;
        }
        match out.last_mut() {
            Some(last) if last.kind == kind && last.range.end == range.start => {
                last.range.end = range.end
            }
            _ => out.push(Span { range, kind }),
        }
    };
    for s in raw {
        let start = s.range.start.max(at).min(line.len());
        let end = s.range.end.min(line.len());
        if start > at {
            push(at..start, TokenKind::Plain);
        }
        if end > start {
            push(start..end, s.kind);
            at = end;
        }
    }
    if at < line.len() {
        push(at..line.len(), TokenKind::Plain);
    }
    out
}

// ---- the table-driven lexer ----

struct Lexer {
    line_comments: &'static [&'static str],
    /// A line comment counts only at the start of a word (shell, YAML, TOML).
    comment_after_space: bool,
    block: Option<(&'static str, &'static str)>,
    quotes: &'static [char],
    /// Delimiters of strings that run over lines.
    multi: &'static [&'static str],
    keywords: &'static [&'static str],
    constants: &'static [&'static str],
    /// A capitalised word is a type.
    capital_types: bool,
    /// A word before `(` is a function.
    calls: bool,
    /// Rust `name!` macro calls and `'a` lifetimes versus `'x'` char literals.
    rust: bool,
    /// `$name` and `${name}` are constants (shell).
    dollar: bool,
    /// `@name` decorators and `#[attr]` are types.
    attrs: bool,
    /// `$` and `-` may sit inside words (`$el`, JS) or flags (`--flag`, shell).
    dollar_ident: bool,
}

const BASE: Lexer = Lexer {
    line_comments: &[],
    comment_after_space: false,
    block: None,
    quotes: &['"'],
    multi: &[],
    keywords: &[],
    constants: &[],
    capital_types: false,
    calls: true,
    rust: false,
    dollar: false,
    attrs: false,
    dollar_ident: false,
};

const RUST: Lexer = Lexer {
    line_comments: &["//"],
    block: Some(("/*", "*/")),
    keywords: &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
        "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "type",
        "unsafe", "use", "where", "while",
    ],
    constants: &["true", "false", "None", "Some", "Ok", "Err"],
    capital_types: true,
    rust: true,
    attrs: true,
    ..BASE
};

const PYTHON: Lexer = Lexer {
    line_comments: &["#"],
    quotes: &['"', '\''],
    multi: &["\"\"\"", "'''"],
    keywords: &[
        "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
        "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is",
        "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with",
        "yield",
    ],
    constants: &["True", "False", "None", "self", "cls"],
    capital_types: true,
    attrs: true,
    ..BASE
};

const GO: Lexer = Lexer {
    line_comments: &["//"],
    block: Some(("/*", "*/")),
    quotes: &['"', '\''],
    multi: &["`"],
    keywords: &[
        "break",
        "case",
        "chan",
        "const",
        "continue",
        "default",
        "defer",
        "else",
        "fallthrough",
        "for",
        "func",
        "go",
        "goto",
        "if",
        "import",
        "interface",
        "map",
        "package",
        "range",
        "return",
        "select",
        "struct",
        "switch",
        "type",
        "var",
    ],
    constants: &["true", "false", "nil", "iota"],
    capital_types: true,
    ..BASE
};

const SCRIPT: Lexer = Lexer {
    line_comments: &["//"],
    block: Some(("/*", "*/")),
    quotes: &['"', '\''],
    multi: &["`"],
    keywords: &[
        "abstract",
        "as",
        "async",
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "default",
        "delete",
        "do",
        "else",
        "enum",
        "export",
        "extends",
        "finally",
        "for",
        "from",
        "function",
        "if",
        "implements",
        "import",
        "in",
        "instanceof",
        "interface",
        "let",
        "new",
        "of",
        "private",
        "protected",
        "public",
        "readonly",
        "return",
        "static",
        "switch",
        "throw",
        "try",
        "type",
        "typeof",
        "var",
        "void",
        "while",
        "yield",
    ],
    constants: &["true", "false", "null", "undefined", "this", "NaN"],
    capital_types: true,
    attrs: true,
    dollar_ident: true,
    ..BASE
};

const JSON: Lexer = Lexer {
    line_comments: &["//"],
    constants: &["true", "false", "null"],
    calls: false,
    ..BASE
};

const SHELL: Lexer = Lexer {
    line_comments: &["#"],
    comment_after_space: true,
    quotes: &['"', '\''],
    keywords: &[
        "if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac",
        "in", "function", "return", "exit", "export", "local", "readonly", "set", "unset",
        "source", "alias", "cd", "echo",
    ],
    constants: &["true", "false"],
    calls: false,
    dollar: true,
    dollar_ident: true,
    ..BASE
};

/// Used for the value part of TOML and YAML lines.
const VALUE: Lexer = Lexer {
    line_comments: &["#"],
    comment_after_space: true,
    quotes: &['"', '\''],
    constants: &["true", "false", "null", "yes", "no", "on", "off", "~"],
    calls: false,
    ..BASE
};

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident(c: char, lx: &Lexer) -> bool {
    c.is_alphanumeric() || c == '_' || (lx.dollar_ident && c == '$')
}

fn lex(lx: &Lexer, line: &str, state: &mut State) -> Vec<Span> {
    let mut out = Vec::new();
    let mut i = 0;
    let bytes = line.as_bytes();

    // Carry-over from a previous line.
    match *state {
        State::BlockComment => {
            let end = lx.block.map(|b| b.1).unwrap_or("*/");
            match line.find(end) {
                Some(p) => {
                    i = p + end.len();
                    out.push(Span {
                        range: 0..i,
                        kind: TokenKind::Comment,
                    });
                    *state = State::Normal;
                }
                None => {
                    return vec![Span {
                        range: 0..line.len(),
                        kind: TokenKind::Comment,
                    }];
                }
            }
        }
        State::Multi(delim) => match line.find(delim) {
            Some(p) => {
                i = p + delim.len();
                out.push(Span {
                    range: 0..i,
                    kind: TokenKind::String,
                });
                *state = State::Normal;
            }
            None => {
                return vec![Span {
                    range: 0..line.len(),
                    kind: TokenKind::String,
                }];
            }
        },
        State::Normal => {}
    }

    while i < line.len() {
        let rest = &line[i..];
        let c = rest.chars().next().unwrap_or(' ');
        let clen = c.len_utf8();

        if c.is_whitespace() {
            i += clen;
            continue;
        }

        // Comments.
        let at_word_start = i == 0 || bytes[i - 1].is_ascii_whitespace();
        if let Some(lc) = lx.line_comments.iter().find(|lc| rest.starts_with(**lc)) {
            let _ = lc;
            if !lx.comment_after_space || at_word_start {
                out.push(Span {
                    range: i..line.len(),
                    kind: TokenKind::Comment,
                });
                break;
            }
        }
        if let Some((open, close)) = lx.block
            && rest.starts_with(open)
        {
            match line[i + open.len()..].find(close) {
                Some(p) => {
                    let end = i + open.len() + p + close.len();
                    out.push(Span {
                        range: i..end,
                        kind: TokenKind::Comment,
                    });
                    i = end;
                }
                None => {
                    out.push(Span {
                        range: i..line.len(),
                        kind: TokenKind::Comment,
                    });
                    *state = State::BlockComment;
                    i = line.len();
                }
            }
            continue;
        }

        // Multi-line strings.
        if let Some(delim) = lx.multi.iter().find(|d| rest.starts_with(**d)) {
            match line[i + delim.len()..].find(delim) {
                Some(p) => {
                    let end = i + delim.len() + p + delim.len();
                    out.push(Span {
                        range: i..end,
                        kind: TokenKind::String,
                    });
                    i = end;
                }
                None => {
                    out.push(Span {
                        range: i..line.len(),
                        kind: TokenKind::String,
                    });
                    *state = State::Multi(delim);
                    i = line.len();
                }
            }
            continue;
        }

        // Rust: char literals versus lifetimes, raw strings, attributes.
        if lx.rust && c == '\'' {
            let end = rust_char_literal(rest);
            match end {
                Some(n) => {
                    out.push(Span {
                        range: i..i + n,
                        kind: TokenKind::String,
                    });
                    i += n;
                }
                None => {
                    // A lifetime: the quote and its name.
                    let name: usize = rest[1..]
                        .chars()
                        .take_while(|c| is_ident(*c, lx))
                        .map(char::len_utf8)
                        .sum();
                    out.push(Span {
                        range: i..i + 1 + name,
                        kind: TokenKind::Type,
                    });
                    i += 1 + name;
                }
            }
            continue;
        }
        if lx.rust && (c == 'r') && (rest.starts_with("r\"") || rest.starts_with("r#")) {
            let hashes = rest[1..].chars().take_while(|c| *c == '#').count();
            if rest[1 + hashes..].starts_with('"') {
                let close = format!("\"{}", "#".repeat(hashes));
                let body = 2 + hashes;
                match rest[body..].find(&close) {
                    Some(p) => {
                        let n = body + p + close.len();
                        out.push(Span {
                            range: i..i + n,
                            kind: TokenKind::String,
                        });
                        i += n;
                    }
                    None => {
                        out.push(Span {
                            range: i..line.len(),
                            kind: TokenKind::String,
                        });
                        i = line.len();
                    }
                }
                continue;
            }
        }
        if lx.attrs && lx.rust && c == '#' && (rest.starts_with("#[") || rest.starts_with("#![")) {
            let n = rest.find(']').map(|p| p + 1).unwrap_or(rest.len());
            out.push(Span {
                range: i..i + n,
                kind: TokenKind::Type,
            });
            i += n;
            continue;
        }
        if lx.attrs && !lx.rust && c == '@' {
            let name: usize = rest[1..]
                .chars()
                .take_while(|c| is_ident(*c, lx) || *c == '.')
                .map(char::len_utf8)
                .sum();
            if name > 0 {
                out.push(Span {
                    range: i..i + 1 + name,
                    kind: TokenKind::Type,
                });
                i += 1 + name;
                continue;
            }
        }

        // Strings.
        if lx.quotes.contains(&c) {
            let mut j = i + clen;
            let mut escaped = false;
            let mut closed = false;
            for (off, ch) in line[j..].char_indices() {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == c {
                    j += off + ch.len_utf8();
                    closed = true;
                    break;
                }
            }
            if !closed {
                j = line.len();
            }
            out.push(Span {
                range: i..j,
                kind: TokenKind::String,
            });
            i = j;
            continue;
        }

        // Shell variables.
        if lx.dollar && c == '$' {
            let n = if rest[1..].starts_with('{') {
                rest.find('}').map(|p| p + 1).unwrap_or(rest.len())
            } else {
                1 + rest[1..]
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_' || "@*#?!$".contains(*c))
                    .map(char::len_utf8)
                    .sum::<usize>()
            };
            out.push(Span {
                range: i..i + n,
                kind: TokenKind::Constant,
            });
            i += n;
            continue;
        }

        // Numbers.
        if c.is_ascii_digit() || (c == '.' && rest[1..].starts_with(|d: char| d.is_ascii_digit())) {
            let mut n = clen;
            let mut prev = c;
            for ch in rest[clen..].chars() {
                let ok = ch.is_ascii_alphanumeric()
                    || ch == '_'
                    || (ch == '.' && !rest[n + 1..].starts_with('.'))
                    || ((ch == '-' || ch == '+')
                        && matches!(prev, 'e' | 'E')
                        && !rest.starts_with("0x"));
                if !ok {
                    break;
                }
                prev = ch;
                n += ch.len_utf8();
            }
            out.push(Span {
                range: i..i + n,
                kind: TokenKind::Number,
            });
            i += n;
            continue;
        }

        // Words.
        if is_ident_start(c) || (lx.dollar_ident && c == '$') {
            let n: usize = rest
                .chars()
                .take_while(|c| is_ident(*c, lx))
                .map(char::len_utf8)
                .sum();
            let word = &rest[..n];
            let after = rest[n..].trim_start_matches([' ', '\t']);
            let kind = if lx.keywords.contains(&word) {
                TokenKind::Keyword
            } else if lx.constants.contains(&word) {
                TokenKind::Constant
            } else if lx.calls
                && (after.starts_with('(') || (lx.rust && rest[n..].starts_with('!')))
            {
                TokenKind::Function
            } else if lx.capital_types && word.chars().next().is_some_and(char::is_uppercase) {
                TokenKind::Type
            } else {
                TokenKind::Plain
            };
            out.push(Span {
                range: i..i + n,
                kind,
            });
            i += n;
            continue;
        }

        // Shell flags: `-x`, `--long`.
        if lx.dollar
            && c == '-'
            && at_word_start
            && rest[1..].starts_with(|d: char| d.is_alphanumeric() || d == '-')
        {
            let n: usize = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
                .map(char::len_utf8)
                .sum();
            out.push(Span {
                range: i..i + n,
                kind: TokenKind::Key,
            });
            i += n;
            continue;
        }

        out.push(Span {
            range: i..i + clen,
            kind: TokenKind::Punct,
        });
        i += clen;
    }
    out
}

/// The byte length of a Rust char literal at the start of `s` (`'x'`, `'\n'`, `'\u{1f}'`), or None for a lifetime.
fn rust_char_literal(s: &str) -> Option<usize> {
    let mut chars = s.char_indices();
    chars.next()?; // the opening quote
    let (_, first) = chars.next()?;
    if first == '\\' {
        let close = s[2..].find('\'')?;
        return Some(2 + close + 1);
    }
    let (off, next) = chars.next()?;
    (next == '\'').then_some(off + 1)
}

/// A JSON string followed by a colon is a key.
fn json_keys(line: &str, spans: Vec<Span>) -> Vec<Span> {
    spans
        .into_iter()
        .map(|mut s| {
            if s.kind == TokenKind::String && line[s.range.end..].trim_start().starts_with(':') {
                s.kind = TokenKind::Key;
            }
            s
        })
        .collect()
}

fn shift(spans: Vec<Span>, by: usize) -> impl Iterator<Item = Span> {
    spans.into_iter().map(move |s| Span {
        range: s.range.start + by..s.range.end + by,
        kind: s.kind,
    })
}

fn toml_line(line: &str, state: &mut State) -> Vec<Span> {
    if matches!(state, State::Multi(_)) {
        return lex(&TOML_VALUE, line, state);
    }
    let trimmed = line.trim_start();
    let lead = line.len() - trimmed.len();
    if trimmed.starts_with('[') {
        let end = if trimmed.starts_with("[[") {
            trimmed.find("]]").map(|p| p + 2)
        } else {
            trimmed.find(']').map(|p| p + 1)
        }
        .unwrap_or(trimmed.len());
        let mut out = vec![Span {
            range: lead..lead + end,
            kind: TokenKind::Type,
        }];
        out.extend(shift(
            lex(&VALUE, &line[lead + end..], &mut State::Normal),
            lead + end,
        ));
        return out;
    }
    let mut out = Vec::new();
    let mut value_at = 0;
    if let Some(eq) = trimmed.find('=') {
        let key = trimmed[..eq].trim_end();
        if !key.is_empty() && !key.starts_with('#') {
            out.push(Span {
                range: lead..lead + key.len(),
                kind: TokenKind::Key,
            });
            out.push(Span {
                range: lead + eq..lead + eq + 1,
                kind: TokenKind::Punct,
            });
            value_at = lead + eq + 1;
        }
    }
    out.extend(shift(lex(&TOML_VALUE, &line[value_at..], state), value_at));
    out
}

const TOML_VALUE: Lexer = Lexer {
    multi: &["\"\"\"", "'''"],
    ..VALUE
};

fn yaml_line(line: &str, state: &mut State) -> Vec<Span> {
    let trimmed = line.trim_start();
    let lead = line.len() - trimmed.len();
    if trimmed.starts_with("---") || trimmed.starts_with("...") {
        return vec![Span {
            range: lead..line.len(),
            kind: TokenKind::Punct,
        }];
    }
    let mut at = lead;
    let mut out = Vec::new();
    // Sequence dashes.
    let mut body = trimmed;
    while let Some(r) = body.strip_prefix("- ") {
        out.push(Span {
            range: at..at + 1,
            kind: TokenKind::Punct,
        });
        let skipped = body.len() - r.trim_start().len();
        at += skipped;
        body = r.trim_start();
    }
    // `key:` where the colon ends the word or is followed by a space.
    if !body.starts_with(['#', '"', '\'']) {
        let mut colon = None;
        for (p, ch) in body.char_indices() {
            if ch == ':' && (body[p + 1..].starts_with([' ', '\t']) || p + 1 == body.len()) {
                colon = Some(p);
                break;
            }
            if ch == '#' && body[..p].ends_with(' ') {
                break;
            }
        }
        if let Some(p) = colon {
            out.push(Span {
                range: at..at + p,
                kind: TokenKind::Key,
            });
            out.push(Span {
                range: at + p..at + p + 1,
                kind: TokenKind::Punct,
            });
            at += p + 1;
            body = &line[at..];
        }
    }
    // Anchors, aliases and tags.
    let value = body.trim_start();
    let value_at = at + (body.len() - value.len());
    if value.starts_with(['&', '*', '!']) {
        let n = value.find(char::is_whitespace).unwrap_or(value.len());
        out.push(Span {
            range: value_at..value_at + n,
            kind: TokenKind::Type,
        });
        out.extend(shift(
            lex(&VALUE, &line[value_at + n..], &mut State::Normal),
            value_at + n,
        ));
    } else {
        let _ = state;
        out.extend(shift(lex(&VALUE, &line[at..], &mut State::Normal), at));
    }
    out
}

fn markdown_line(line: &str, state: &mut State) -> Vec<Span> {
    let trimmed = line.trim_start();
    let lead = line.len() - trimmed.len();
    if let State::Multi(delim) = *state {
        if trimmed.starts_with(delim) {
            *state = State::Normal;
            return vec![Span {
                range: 0..line.len(),
                kind: TokenKind::Comment,
            }];
        }
        return vec![Span {
            range: 0..line.len(),
            kind: TokenKind::String,
        }];
    }
    for delim in ["```", "~~~"] {
        if trimmed.starts_with(delim) {
            *state = State::Multi(delim);
            return vec![Span {
                range: 0..line.len(),
                kind: TokenKind::Comment,
            }];
        }
    }
    if trimmed.starts_with('#') && trimmed.trim_start_matches('#').starts_with(' ') {
        return vec![Span {
            range: lead..line.len(),
            kind: TokenKind::Keyword,
        }];
    }
    if trimmed.starts_with('>') {
        return vec![Span {
            range: lead..line.len(),
            kind: TokenKind::Comment,
        }];
    }
    let mut out = Vec::new();
    let mut i = 0;
    // List marker.
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    let marker =
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
            Some(1)
        } else if digits > 0 && trimmed[digits..].starts_with(". ") {
            Some(digits + 1)
        } else {
            None
        };
    if let Some(m) = marker {
        out.push(Span {
            range: lead..lead + m,
            kind: TokenKind::Punct,
        });
        i = lead + m;
    }
    // Inline code, bold and links.
    while i < line.len() {
        let rest = &line[i..];
        if rest.starts_with('`')
            && let Some(p) = rest[1..].find('`')
        {
            out.push(Span {
                range: i..i + p + 2,
                kind: TokenKind::String,
            });
            i += p + 2;
            continue;
        }
        if rest.starts_with("**")
            && let Some(p) = rest[2..].find("**")
        {
            out.push(Span {
                range: i..i + p + 4,
                kind: TokenKind::Type,
            });
            i += p + 4;
            continue;
        }
        if rest.starts_with('[')
            && let Some(p) = rest.find("](")
            && let Some(q) = rest[p..].find(')')
        {
            out.push(Span {
                range: i..i + p + 1,
                kind: TokenKind::Function,
            });
            out.push(Span {
                range: i + p + 1..i + p + q + 1,
                kind: TokenKind::Comment,
            });
            i += p + q + 1;
            continue;
        }
        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    out
}

fn diff_line(line: &str) -> Vec<Span> {
    let kind = if line.starts_with("+++")
        || line.starts_with("---")
        || line.starts_with("diff ")
        || line.starts_with("index ")
    {
        TokenKind::Type
    } else if line.starts_with("@@") {
        TokenKind::Function
    } else if line.starts_with('+') {
        TokenKind::Added
    } else if line.starts_with('-') {
        TokenKind::Removed
    } else {
        TokenKind::Plain
    };
    vec![Span {
        range: 0..line.len(),
        kind,
    }]
}

// ---- native Bevy UI ----

/// One run of text and the colour it is drawn in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub color: Rgb,
    pub italic: bool,
}

/// The runs rendered for `src` under `t`. Line breaks are runs in the code text colour.
pub fn runs(src: &str, lang: Option<Lang>, t: &Tokens) -> Vec<Run> {
    let lines: Vec<Vec<Span>> = match lang {
        Some(l) => highlight(l, src),
        None => src
            .split('\n')
            .map(|l| {
                vec![Span {
                    range: 0..l.len(),
                    kind: TokenKind::Plain,
                }]
            })
            .collect(),
    };
    let mut out = Vec::new();
    for (n, (line, spans)) in src.split('\n').zip(lines).enumerate() {
        if n > 0 {
            out.push(Run {
                text: "\n".to_string(),
                color: t.code_text,
                italic: false,
            });
        }
        for s in spans {
            out.push(Run {
                text: line[s.range].to_string(),
                color: color(s.kind, t),
                italic: s.kind == TokenKind::Comment,
            });
        }
    }
    out
}

/// Spawn a syntax-highlighted code block using native Bevy [`Text`] + [`TextSpan`] nodes.
pub fn spawn_code_block(
    parent: &mut ChildSpawnerCommands,
    src: &str,
    lang: Option<Lang>,
    t: &Tokens,
    fonts: &UiFonts,
    font_size: f32,
) -> Entity {
    let spans = runs(src, lang, t);
    let mono = fonts.mono.clone();
    parent
        .spawn(surface_node(
            SurfaceKind::Code,
            Node {
                width: Val::Percent(100.0_f32),
                padding: UiRect::all(Val::Px(10.0_f32)),
                border: UiRect::all(Val::Px(1.0_f32)),
                overflow: Overflow::clip(),
                ..default()
            },
        ))
        .with_children(|p| {
            let mut txt = p.spawn((
                Text::default(),
                TextFont {
                    font: mono.clone(),
                    font_size,
                    ..default()
                },
                TextColor(rgb(t.code_text)),
            ));
            txt.with_children(|sp| {
                for r in spans {
                    sp.spawn((
                        TextSpan::new(r.text),
                        TextFont {
                            font: mono.clone(),
                            font_size,
                            ..default()
                        },
                        TextColor(rgb(r.color)),
                    ));
                }
            });
        })
        .id()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(lang: Lang, line: &str) -> Vec<(String, TokenKind)> {
        highlight_line(lang, line, &mut State::Normal)
            .into_iter()
            .map(|s| (line[s.range].to_string(), s.kind))
            .collect()
    }

    #[test]
    fn spans_cover_every_line_exactly() {
        let samples: [(Lang, &str); 10] = [
            (
                Lang::Rust,
                "pub fn main() { let x: &'a str = r#\"hi\"#; // c\n#[derive(Debug)] 'x' 0xFF_u8 1.5e-3 vec![1]",
            ),
            (
                Lang::Python,
                "@dec\ndef f(a): return \"\"\"doc\nmore\"\"\" # c",
            ),
            (Lang::Go, "func (s *S) Run() { `raw\nstring` /* c */ }"),
            (
                Lang::Script,
                "const $el = `a${b}`; // c\nclass Foo extends Bar { @Input() x = 1; }",
            ),
            (Lang::Json, "{\"a\": [1, 2.5e3, true, null], \"b\": \"x\"}"),
            (
                Lang::Toml,
                "[package]\nname = \"x\" # c\nn = 1\n\"quoted key\" = true",
            ),
            (Lang::Yaml, "- name: a\n  b: &x \"q\" # c\n---\nk: [1, 2]"),
            (
                Lang::Shell,
                "if [ -f \"$HOME/x\" ]; then echo ${A} --flag; fi # c",
            ),
            (
                Lang::Markdown,
                "# Title\n- item with `code` and **bold** [t](u)\n```rs\nlet x;\n```",
            ),
            (Lang::Diff, "diff --git a b\n@@ -1 +1 @@\n-old\n+new\n ctx"),
        ];
        for (lang, src) in samples {
            for (line, spans) in src.split('\n').zip(highlight(lang, src)) {
                let joined: String = spans.iter().map(|s| &line[s.range.clone()]).collect();
                assert_eq!(joined, line, "{lang:?}");
                for w in spans.windows(2) {
                    assert_eq!(w[0].range.end, w[1].range.start, "{lang:?} {line}");
                }
            }
        }
    }

    #[test]
    fn rust_tokens() {
        let k = kinds(Lang::Rust, "pub fn run(x: Vec<u8>) { // go");
        assert!(k.contains(&("pub".into(), TokenKind::Keyword)));
        assert!(k.contains(&("run".into(), TokenKind::Function)));
        assert!(k.contains(&("Vec".into(), TokenKind::Type)));
        assert_eq!(
            k.last().unwrap(),
            &("// go".to_string(), TokenKind::Comment)
        );
        let lt = kinds(Lang::Rust, "fn a<'a>(c: char) -> char { 'x' }");
        assert!(lt.contains(&("'a".into(), TokenKind::Type)), "{lt:?}");
        assert!(lt.contains(&("'x'".into(), TokenKind::String)), "{lt:?}");
    }

    #[test]
    fn block_comments_and_multiline_strings_carry_over() {
        let h = highlight(Lang::Go, "a /* start\nmiddle\nend */ b\n`raw\nstill`\nc");
        assert_eq!(
            h[1],
            vec![Span {
                range: 0..6,
                kind: TokenKind::Comment
            }]
        );
        assert_eq!(h[2][0].kind, TokenKind::Comment);
        assert_eq!(h[4][0].kind, TokenKind::String);
        assert_eq!(h[5][0].kind, TokenKind::Plain);
        let py = highlight(Lang::Python, "x = \"\"\"a\nb\"\"\"\ny");
        assert_eq!(py[1][0].kind, TokenKind::String);
        assert_eq!(py[2][0].kind, TokenKind::Plain);
    }

    #[test]
    fn data_languages() {
        let j = kinds(Lang::Json, "{\"k\": \"v\", \"n\": 12}");
        assert!(j.contains(&("\"k\"".into(), TokenKind::Key)));
        assert!(j.contains(&("\"v\"".into(), TokenKind::String)));
        assert!(j.contains(&("12".into(), TokenKind::Number)));
        let t = kinds(Lang::Toml, "name = \"x\" # c");
        assert_eq!(t[0], ("name".into(), TokenKind::Key));
        assert!(t.contains(&("\"x\"".into(), TokenKind::String)));
        assert_eq!(t.last().unwrap().1, TokenKind::Comment);
        assert_eq!(kinds(Lang::Toml, "[dependencies]")[0].1, TokenKind::Type);
        let y = kinds(Lang::Yaml, "  - name: true");
        assert!(y.contains(&("name".into(), TokenKind::Key)));
        assert!(y.contains(&("true".into(), TokenKind::Constant)));
        let s = kinds(Lang::Shell, "echo \"$HOME\" --flag # note");
        assert!(s.contains(&("echo".into(), TokenKind::Keyword)));
        assert!(s.contains(&("--flag".into(), TokenKind::Key)));
        assert_eq!(s.last().unwrap().1, TokenKind::Comment);
    }

    #[test]
    fn names_and_paths_pick_a_language() {
        assert_eq!(Lang::from_name("tsx"), Some(Lang::Script));
        assert_eq!(Lang::from_name("rust,no_run"), Some(Lang::Rust));
        assert_eq!(Lang::from_name("klingon"), None);
        assert_eq!(Lang::from_path("crates/a/src/lib.rs"), Some(Lang::Rust));
        assert_eq!(Lang::from_path("Cargo.lock"), Some(Lang::Toml));
        assert_eq!(Lang::from_path("README"), None);
        for l in Lang::ALL {
            assert_eq!(Lang::from_name(l.label()), Some(l));
        }
    }

    #[test]
    fn arbitrary_text_never_panics() {
        let nasty = "é\u{1F600}'\"`/*#[\\r#\"$\u{0}  \t\r";
        for lang in Lang::ALL {
            let mut st = State::Normal;
            for end in 0..=nasty.len() {
                if nasty.is_char_boundary(end) {
                    let line = &nasty[..end];
                    let spans = highlight_line(lang, line, &mut st);
                    let joined: usize = spans.iter().map(|s| s.range.len()).sum();
                    assert_eq!(joined, line.len(), "{lang:?}");
                }
            }
        }
    }
}
