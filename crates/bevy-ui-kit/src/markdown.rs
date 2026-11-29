//! Markdown rendering that cannot run or load anything (task K5).
//!
//! The text comes from a hub or an agent, so it is untrusted. Three rules, each checked by a test:
//! 1. A link opens only through the callback the host passes to `show`, and only for http, https and mailto (the same list as
//!    `external_link_allowed` in the app service). Any other scheme (`javascript:`, `file:`, `data:`, relative) is shown as
//!    text with its target and is not clickable. The target of every link is printed, so the reader sees where it goes.
//! 2. An image is never fetched. It is drawn as `[image: alt]` followed by its URL. No egui image loader is touched.
//! 3. Raw HTML is shown as literal text. Nothing is parsed from it, so a `<script>` or `<img>` does nothing.
//!
//! `parse` makes the block model (no egui, easy to test); `show` draws it.

use bevy_egui::egui::{
    self, Color32, FontFamily, FontId, Id, Label, Rect, RichText, Sense, TextFormat, Ui, accesskit,
    text::LayoutJob,
};
use bevy_ui_core::tokens::{Rgb, Tokens, type_scale};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::highlight::{self, Lang};

/// Whether a link from untrusted text may be handed to the system browser: only web and mail addresses qualify; local files, scripts and
/// custom schemes do not, and a control character anywhere refuses the link.
pub fn link_allowed(url: &str) -> bool {
    let lower = url.trim_start().to_ascii_lowercase();
    !url.chars().any(char::is_control)
        && (lower.starts_with("https://")
            || lower.starts_with("http://")
            || lower.starts_with("mailto:"))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub url: String,
    /// The host may be asked to open it. False for every scheme but http, https and mailto.
    pub allowed: bool,
}

/// A run of inline text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub style: Style,
    pub link: Option<Link>,
    /// The printed address after a link or image, drawn dim.
    pub target: bool,
}

impl Span {
    fn plain(text: impl Into<String>, style: Style) -> Span {
        Span {
            text: text.into(),
            style,
            link: None,
            target: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Some for a task list item.
    pub checked: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: u8,
        spans: Vec<Span>,
    },
    Paragraph(Vec<Span>),
    /// A fenced or indented code block. `info` is the fence's info string ("rust", "ts title=x"), empty when there is none.
    Code {
        info: String,
        text: String,
    },
    List {
        start: Option<u64>,
        items: Vec<Item>,
    },
    Quote(Vec<Block>),
    Table {
        align: Vec<Align>,
        head: Vec<Vec<Span>>,
        rows: Vec<Vec<Vec<Span>>>,
    },
    /// Raw HTML, kept as the literal text it was written as.
    Html(String),
    Rule,
}

/// The plain text of spans, for names and tests.
pub fn plain_text(spans: &[Span]) -> String {
    spans
        .iter()
        .filter(|s| !s.target)
        .map(|s| s.text.as_str())
        .collect()
}

enum Frame {
    Root(Vec<Block>),
    Quote(Vec<Block>),
    Item(Vec<Block>, Option<bool>),
    List(Option<u64>, Vec<Item>),
}

struct Builder {
    frames: Vec<Frame>,
    spans: Vec<Span>,
    bold: u32,
    italic: u32,
    strike: u32,
    link: Option<(String, String)>,
    image: Option<(String, String)>,
    code: Option<(String, String)>,
    html: Option<String>,
    heading: Option<u8>,
    table: Option<TableBuild>,
}

/// A table being built: column alignments, the header cells, the finished rows and the row in progress.
type TableBuild = (
    Vec<Align>,
    Vec<Vec<Span>>,
    Vec<Vec<Vec<Span>>>,
    Vec<Vec<Span>>,
);

impl Builder {
    fn style(&self) -> Style {
        Style {
            bold: self.bold > 0,
            italic: self.italic > 0,
            strike: self.strike > 0,
            code: false,
        }
    }

    fn blocks(&mut self) -> &mut Vec<Block> {
        // `List` frames hold items, never blocks; an Item always sits above its List, so the top frame with blocks is found.
        for f in self.frames.iter_mut().rev() {
            match f {
                Frame::Root(b) | Frame::Quote(b) | Frame::Item(b, _) => return b,
                Frame::List(..) => continue,
            }
        }
        unreachable!("the root frame is never popped")
    }

    fn push(&mut self, b: Block) {
        self.blocks().push(b);
    }

    /// Close the pending inline text as a paragraph. Inside a heading or a table cell the text is kept for its end tag.
    fn flush(&mut self) {
        if self.heading.is_some() || self.table.is_some() || self.spans.is_empty() {
            return;
        }
        let mut spans = std::mem::take(&mut self.spans);
        if let Some(last) = spans.last_mut() {
            let t = last.text.trim_end_matches('\n').len();
            last.text.truncate(t);
        }
        spans.retain(|s| !s.text.is_empty());
        if !spans.is_empty() {
            self.push(Block::Paragraph(spans));
        }
    }

    fn text(&mut self, t: &str) {
        if let Some((_, buf)) = self.code.as_mut() {
            buf.push_str(t);
        } else if let Some((_, alt)) = self.image.as_mut() {
            alt.push_str(t);
        } else {
            if let Some((_, text)) = self.link.as_mut() {
                text.push_str(t);
            }
            let link = self.link.as_ref().map(|(u, _)| Link {
                url: u.clone(),
                allowed: link_allowed(u),
            });
            let mut span = Span::plain(t, self.style());
            span.link = link;
            self.spans.push(span);
        }
    }

    fn inline_code(&mut self, t: &str) {
        let mut st = self.style();
        st.code = true;
        let link = self.link.as_ref().map(|(u, _)| Link {
            url: u.clone(),
            allowed: link_allowed(u),
        });
        if let Some((_, text)) = self.link.as_mut() {
            text.push_str(t);
        }
        self.spans.push(Span {
            text: t.to_string(),
            style: st,
            link,
            target: false,
        });
    }
}

/// Parse CommonMark with tables, strikethrough and task lists into blocks. Nothing here touches the network or the disk.
pub fn parse(source: &str) -> Vec<Block> {
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut b = Builder {
        frames: vec![Frame::Root(Vec::new())],
        spans: Vec::new(),
        bold: 0,
        italic: 0,
        strike: 0,
        link: None,
        image: None,
        code: None,
        html: None,
        heading: None,
        table: None,
    };
    for ev in Parser::new_ext(source, opts) {
        match ev {
            Event::Start(tag) => match tag {
                Tag::Paragraph => b.flush(),
                Tag::Heading { level, .. } => {
                    b.flush();
                    b.heading = Some(heading_number(level));
                }
                Tag::BlockQuote(_) => {
                    b.flush();
                    b.frames.push(Frame::Quote(Vec::new()));
                }
                Tag::CodeBlock(kind) => {
                    b.flush();
                    let info = match kind {
                        CodeBlockKind::Fenced(i) => i.to_string(),
                        CodeBlockKind::Indented => String::new(),
                    };
                    b.code = Some((info, String::new()));
                }
                Tag::HtmlBlock => {
                    b.flush();
                    b.html = Some(String::new());
                }
                Tag::List(start) => {
                    b.flush();
                    b.frames.push(Frame::List(start, Vec::new()));
                }
                Tag::Item => {
                    b.flush();
                    b.frames.push(Frame::Item(Vec::new(), None));
                }
                Tag::Emphasis => b.italic += 1,
                Tag::Strong => b.bold += 1,
                Tag::Strikethrough => b.strike += 1,
                Tag::Link { dest_url, .. } => b.link = Some((dest_url.to_string(), String::new())),
                Tag::Image { dest_url, .. } => {
                    b.image = Some((dest_url.to_string(), String::new()))
                }
                Tag::Table(al) => {
                    b.flush();
                    let align = al
                        .iter()
                        .map(|a| match a {
                            pulldown_cmark::Alignment::Center => Align::Center,
                            pulldown_cmark::Alignment::Right => Align::Right,
                            _ => Align::Left,
                        })
                        .collect();
                    b.table = Some((align, Vec::new(), Vec::new(), Vec::new()));
                }
                Tag::TableHead | Tag::TableRow => {
                    if let Some(t) = b.table.as_mut() {
                        t.3.clear();
                    }
                }
                Tag::TableCell => b.spans.clear(),
                _ => {}
            },
            Event::End(end) => match end {
                TagEnd::Paragraph => b.flush(),
                TagEnd::Heading(_) => {
                    if let Some(level) = b.heading.take() {
                        let spans = std::mem::take(&mut b.spans);
                        b.push(Block::Heading { level, spans });
                    }
                }
                TagEnd::BlockQuote(_) => {
                    b.flush();
                    if let Some(Frame::Quote(blocks)) = b.frames.pop() {
                        b.push(Block::Quote(blocks));
                    }
                }
                TagEnd::CodeBlock => {
                    if let Some((info, mut text)) = b.code.take() {
                        if text.ends_with('\n') {
                            text.pop();
                        }
                        b.push(Block::Code { info, text });
                    }
                }
                TagEnd::HtmlBlock => {
                    if let Some(h) = b.html.take() {
                        b.push(Block::Html(h.trim_end_matches('\n').to_string()));
                    }
                }
                TagEnd::List(_) => {
                    if let Some(Frame::List(start, items)) = b.frames.pop() {
                        b.push(Block::List { start, items });
                    }
                }
                TagEnd::Item => {
                    b.flush();
                    if let Some(Frame::Item(blocks, checked)) = b.frames.pop()
                        && let Some(Frame::List(_, items)) = b.frames.last_mut()
                    {
                        items.push(Item { checked, blocks });
                    }
                }
                TagEnd::Emphasis => b.italic = b.italic.saturating_sub(1),
                TagEnd::Strong => b.bold = b.bold.saturating_sub(1),
                TagEnd::Strikethrough => b.strike = b.strike.saturating_sub(1),
                TagEnd::Link => {
                    if let Some((url, text)) = b.link.take()
                        && text != url
                    {
                        let st = b.style();
                        b.spans.push(Span {
                            text: format!(" ({url})"),
                            style: st,
                            link: None,
                            target: true,
                        });
                    }
                }
                TagEnd::Image => {
                    if let Some((url, alt)) = b.image.take() {
                        let mut st = b.style();
                        st.italic = true;
                        let label = if alt.is_empty() {
                            "[image]".to_string()
                        } else {
                            format!("[image: {alt}]")
                        };
                        b.spans.push(Span::plain(label, st));
                        b.spans.push(Span {
                            text: format!(" ({url})"),
                            style: b.style(),
                            link: None,
                            target: true,
                        });
                    }
                }
                TagEnd::TableCell => {
                    let cell = std::mem::take(&mut b.spans);
                    if let Some(t) = b.table.as_mut() {
                        t.3.push(cell);
                    }
                }
                TagEnd::TableHead => {
                    if let Some(t) = b.table.as_mut() {
                        t.1 = std::mem::take(&mut t.3);
                    }
                }
                TagEnd::TableRow => {
                    if let Some(t) = b.table.as_mut() {
                        let row = std::mem::take(&mut t.3);
                        t.2.push(row);
                    }
                }
                TagEnd::Table => {
                    if let Some((align, head, rows, _)) = b.table.take() {
                        b.push(Block::Table { align, head, rows });
                    }
                }
                _ => {}
            },
            Event::Text(t) => b.text(&t),
            Event::Code(t) => b.inline_code(&t),
            Event::Html(t) => match b.html.as_mut() {
                Some(h) => h.push_str(&t),
                None => b.text(&t),
            },
            Event::InlineHtml(t) => {
                let mut st = b.style();
                st.code = true;
                b.spans.push(Span::plain(t.to_string(), st));
            }
            Event::SoftBreak => b.text(" "),
            Event::HardBreak => b.text("\n"),
            Event::Rule => {
                b.flush();
                b.push(Block::Rule);
            }
            Event::TaskListMarker(done) => {
                if let Some(Frame::Item(_, checked)) = b.frames.last_mut() {
                    *checked = Some(done);
                }
            }
            Event::FootnoteReference(n) => b.text(&format!("[^{n}]")),
            _ => {}
        }
    }
    b.flush();
    match b.frames.into_iter().next() {
        Some(Frame::Root(blocks)) => blocks,
        _ => Vec::new(),
    }
}

fn heading_number(l: HeadingLevel) -> u8 {
    match l {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

// ---- drawing ----

fn c32(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// A link as drawn: where it is and where it goes. Tests click `rect`; hosts can use the list for their own bookkeeping.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkHit {
    pub rect: Rect,
    pub url: String,
    pub clickable: bool,
}

#[derive(Debug, Clone, Default)]
pub struct MarkdownResponse {
    pub links: Vec<LinkHit>,
}

/// Draw markdown. `on_link` is called with the URL when the person activates a link, and only for an allowed one. The host
/// decides what to do (the app opens the system browser); this function opens nothing itself.
pub fn show(
    ui: &mut Ui,
    t: &Tokens,
    source: &str,
    on_link: &mut dyn FnMut(&str),
) -> MarkdownResponse {
    let blocks = parse(source);
    show_blocks(ui, t, &blocks, on_link)
}

pub fn show_blocks(
    ui: &mut Ui,
    t: &Tokens,
    blocks: &[Block],
    on_link: &mut dyn FnMut(&str),
) -> MarkdownResponse {
    let mut out = MarkdownResponse::default();
    blocks_ui(ui, t, blocks, on_link, &mut out);
    out
}

fn blocks_ui(
    ui: &mut Ui,
    t: &Tokens,
    blocks: &[Block],
    on_link: &mut dyn FnMut(&str),
    out: &mut MarkdownResponse,
) {
    for (i, b) in blocks.iter().enumerate() {
        if i > 0 {
            ui.add_space(8.0);
        }
        ui.push_id(i, |ui| block_ui(ui, t, b, on_link, out));
    }
}

fn block_ui(
    ui: &mut Ui,
    t: &Tokens,
    block: &Block,
    on_link: &mut dyn FnMut(&str),
    out: &mut MarkdownResponse,
) {
    match block {
        Block::Heading { level, spans } => {
            let z = crate::theme::sizes(ui.ctx());
            let size = match level {
                1 => z.display,
                2 => z.heading,
                3 => z.title,
                _ => z.body,
            };
            let text = plain_text(spans);
            // h1 to h3 are semibold (the weight tier); h4 and below stay in the body weight.
            let weight = (*level <= 3).then(|| crate::theme::semibold_font(ui.ctx(), size));
            let mut job = spans_job(spans, t, size, true, ui.available_width());
            if let Some(f) = weight {
                for sec in &mut job.sections {
                    if !sec.format.font_id.family.eq(&FontFamily::Monospace) {
                        sec.format.font_id = f.clone();
                    }
                }
            }
            job.wrap.max_width = ui.available_width();
            let r = ui.add(Label::new(job));
            let lvl = *level as usize;
            crate::a11y::heading(ui.ctx(), r.id, lvl, &text);
        }
        Block::Paragraph(spans) => inline_ui(ui, t, spans, on_link, out),
        Block::Code { info, text } => code_ui(ui, t, info, text),
        Block::Html(text) => {
            egui::Frame::new()
                .fill(c32(t.input))
                .inner_margin(6.0)
                .corner_radius(t.r_control)
                .show(ui, |ui| {
                    ui.add(Label::new(RichText::new(text).monospace().color(c32(t.text))).wrap());
                });
        }
        Block::Rule => {
            ui.separator();
        }
        Block::Quote(inner) => {
            ui.horizontal_top(|ui| {
                let (bar, _) = ui.allocate_exact_size(egui::vec2(3.0, 0.0), Sense::hover());
                ui.vertical(|ui| {
                    blocks_ui(ui, t, inner, on_link, out);
                });
                let r = ui.min_rect();
                ui.painter().rect_filled(
                    Rect::from_min_max(
                        egui::pos2(bar.left(), r.top()),
                        egui::pos2(bar.left() + 3.0, r.bottom()),
                    ),
                    1.5,
                    c32(t.border),
                );
            });
        }
        Block::List { start, items } => {
            for (n, item) in items.iter().enumerate() {
                let marker = match (item.checked, start) {
                    (Some(true), _) => "[x]".to_string(),
                    (Some(false), _) => "[ ]".to_string(),
                    (None, Some(s)) => format!("{}.", s + n as u64),
                    (None, None) => "\u{2022}".to_string(),
                };
                ui.push_id(n, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.add(Label::new(
                            RichText::new(marker).color(c32(t.dim_on(t.panel_top))),
                        ));
                        ui.vertical(|ui| blocks_ui(ui, t, &item.blocks, on_link, out));
                    });
                });
            }
        }
        Block::Table { align, head, rows } => {
            egui::Grid::new("table")
                .striped(false)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    for (c, cell) in head.iter().enumerate() {
                        cell_ui(ui, t, cell, align.get(c).copied(), true, on_link, out);
                    }
                    ui.end_row();
                    for row in rows {
                        for (c, cell) in row.iter().enumerate() {
                            cell_ui(ui, t, cell, align.get(c).copied(), false, on_link, out);
                        }
                        ui.end_row();
                    }
                });
        }
    }
}

fn cell_ui(
    ui: &mut Ui,
    t: &Tokens,
    cell: &[Span],
    align: Option<Align>,
    head: bool,
    on_link: &mut dyn FnMut(&str),
    out: &mut MarkdownResponse,
) {
    let layout = match align {
        Some(Align::Right) => egui::Layout::top_down(egui::Align::Max),
        Some(Align::Center) => egui::Layout::top_down(egui::Align::Center),
        _ => egui::Layout::top_down(egui::Align::Min),
    };
    ui.with_layout(layout, |ui| {
        if head {
            let spans: Vec<Span> = cell
                .iter()
                .cloned()
                .map(|mut s| {
                    s.style.bold = true;
                    s
                })
                .collect();
            inline_ui(ui, t, &spans, on_link, out);
        } else {
            inline_ui(ui, t, cell, on_link, out);
        }
    });
}

fn code_ui(ui: &mut Ui, t: &Tokens, info: &str, text: &str) {
    let lang = Lang::from_name(info);
    let description = {
        let first = info.split_whitespace().next().unwrap_or("");
        if first.is_empty() {
            "plain text".to_string()
        } else {
            first.to_string()
        }
    };
    code_block(ui, t, text, lang, &description);
}

/// What a code block is drawn with: the surface and the runs of text on it. `code_block` draws exactly this, so a test that reads
/// it reads the colours the widget used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeLook {
    /// The code surface (`Tokens::code_bg`): the highlighter's palette (`code_ansi`) is tuned for it and reads at 4.5:1 on it.
    pub surface: Rgb,
    pub runs: Vec<highlight::Run>,
}

/// How far the neutral code surface of the macOS glass pair sits from the pane: white 6 percent in the dark theme, black 4 percent in
/// the light one (white would not show on a white pane). No hue: the teal and blue code backgrounds of the other themes are not used.
pub const GLASS_CODE_TINT_DARK: f32 = 0.06;
pub const GLASS_CODE_TINT_LIGHT: f32 = 0.04;
/// The tint under a changed diff line of the glass pair (white 4 percent in the dark theme, black 4 percent in the light one) and the
/// status colour laid over it.
pub const GLASS_DIFF_NEUTRAL: f32 = 0.04;
pub const GLASS_DIFF_STATUS: f32 = 0.10;
/// The width of the status-coloured gutter bar of a changed diff line in the glass pair.
pub const GLASS_DIFF_GUTTER_W: f32 = 3.0;

/// The neutral grey of the glass code surface laid over the content pane.
pub fn glass_code_surface(t: &Tokens) -> Rgb {
    if t.scheme == bevy_ui_core::tokens::Scheme::Dark {
        crate::button::lerp(t.panel_top, [255; 3], GLASS_CODE_TINT_DARK)
    } else {
        crate::button::lerp(t.panel_top, [0; 3], GLASS_CODE_TINT_LIGHT)
    }
}

/// The code surface of `t`: `Tokens::code_bg`, or in the macOS glass pair a neutral grey over the pane (`glass_code_surface`).
pub fn code_surface(t: &Tokens) -> Rgb {
    if t.macos_glass {
        glass_code_surface(t)
    } else {
        t.code_bg
    }
}

/// The surface and runs of a code block.
pub fn code_look(t: &Tokens, text: &str, lang: Option<Lang>) -> CodeLook {
    CodeLook {
        surface: code_surface(t),
        runs: highlight::runs(text, lang, t),
    }
}

/// The padding inside a code block, on the spacing scale.
pub const CODE_PAD: f32 = bevy_ui_core::tokens::SPACING[1];

/// The one code block frame: markdown fences and the board both draw through it, so the surface, padding and corner are the
/// same everywhere. The text is a `Pre` node described by `description` (the language, or "plain text").
pub fn code_block(ui: &mut Ui, t: &Tokens, text: &str, lang: Option<Lang>, description: &str) {
    let look = code_look(t, text, lang);
    let font = FontId::monospace(type_scale::BODY);
    let mut job = highlight::layout_job(text, lang, t, font);
    // Long lines wrap anywhere (a block is never cut off), so there is no sideways scroll area: its bar is an unnamed pressable
    // node in the tree, and a hidden part of the code is a part a reader cannot see.
    job.wrap.max_width = (ui.available_width() - 2.0 * CODE_PAD).max(40.0);
    job.wrap.break_anywhere = true;
    let lines = text.trim_end_matches('\n').split('\n').count();
    let framed = egui::Frame::new()
        .fill(c32(look.surface))
        .stroke(egui::Stroke::new(1.0, c32(highlight::outline(t))))
        .inner_margin(CODE_PAD)
        .corner_radius(highlight::block_radius(t, lines))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let r = ui.add(Label::new(job).wrap());
            crate::a11y::publish(ui.ctx(), r.id, accesskit::Role::Pre, text, |n| {
                n.set_description(description);
            });
        });
    crate::button::record_control(ui.ctx(), "code-block", framed.response.rect);
}

fn span_format(s: &Span, t: &Tokens, size: f32, strong: bool) -> TextFormat {
    let mut color = if s.target {
        t.dim_on(t.panel_top)
    } else {
        t.text
    };
    if s.link.as_ref().is_some_and(|l| l.allowed) {
        color = t.accent;
    }
    let font = if s.style.code {
        FontId::monospace(size * 0.95)
    } else {
        FontId::proportional(size)
    };
    let mut f = TextFormat::simple(font, c32(color));
    f.italics = s.style.italic;
    if s.style.bold || strong {
        // egui ships one weight; the strong colour is the visible cue until the bundled semi-bold face arrives.
        f.color = c32(color);
    }
    if s.style.strike {
        f.strikethrough = egui::Stroke::new(1.0, c32(color));
    }
    if s.link.as_ref().is_some_and(|l| l.allowed) {
        f.underline = egui::Stroke::new(1.0, c32(color));
    }
    // An inline code run's well is painted by `paint_code_wells` (a rounded rectangle from `r_control`), not by the text format:
    // egui fills a text background with a square rectangle.
    f
}

/// The wells behind the inline code runs of `spans`, laid out in `galley` whose top left is `origin`: one rounded rectangle per
/// line of each run, on the recessed `input`.
fn paint_code_wells(
    painter: &egui::Painter,
    t: &Tokens,
    spans: &[Span],
    galley: &egui::Galley,
    origin: egui::Pos2,
) {
    let radius = highlight::inline_radius(t).round() as u8;
    let mut start = 0usize;
    for s in spans {
        let len = s.text.chars().count();
        let range = start..start + len;
        start += len;
        if !s.style.code {
            continue;
        }
        for r in char_range_rects(galley, origin, range) {
            painter.rect_filled(
                r.expand2(egui::vec2(2.0, 0.0)),
                egui::CornerRadius::same(radius),
                c32(t.input),
            );
        }
    }
}

fn spans_job(spans: &[Span], t: &Tokens, size: f32, strong: bool, wrap: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    for s in spans {
        job.append(&s.text, 0.0, span_format(s, t, size, strong));
    }
    job
}

/// A paragraph. It is one wrapped galley (one AccessKit paragraph node). Each allowed link is one `Link` widget however many
/// lines it wraps onto: the widget covers the link's lines, a press counts only on the link's own text, and no fragment node is
/// left behind (a link per line, as egui's `Link` widget makes, left an unnamed node on the second line).
fn inline_ui(
    ui: &mut Ui,
    t: &Tokens,
    spans: &[Span],
    on_link: &mut dyn FnMut(&str),
    out: &mut MarkdownResponse,
) {
    let any_link = spans.iter().any(|s| s.link.is_some());
    let size = type_scale::BODY;
    let job = spans_job(spans, t, size, false, ui.available_width());
    let text = plain_text(spans);
    let any_code = spans.iter().any(|s| s.style.code);
    if !any_link && !any_code {
        let r = ui.add(Label::new(job).wrap());
        crate::a11y::publish(ui.ctx(), r.id, accesskit::Role::Paragraph, &text, |_| {});
        return;
    }
    let galley = ui.painter().layout_job(job);
    let (rect, para) = ui.allocate_exact_size(galley.size(), Sense::hover());
    paint_code_wells(ui.painter(), t, spans, &galley, rect.min);
    ui.painter().galley(rect.min, galley.clone(), c32(t.text));
    crate::a11y::publish_at(
        ui.ctx(),
        para.id,
        rect,
        false,
        accesskit::Role::Paragraph,
        &text,
        |_| {},
    );
    let mut start = 0usize;
    for (i, s) in spans.iter().enumerate() {
        let len = s.text.chars().count();
        let range = start..start + len;
        start += len;
        let Some(l) = &s.link else { continue };
        let text_lines = char_range_rects(&galley, rect.min, range);
        // The press area of each line is at least the kit's 24 px target, centred on the text (a line of text is about 18 px).
        let lines: Vec<Rect> = text_lines.iter().map(|r| min_target(*r)).collect();
        let Some(first) = lines.first().copied() else {
            continue;
        };
        out.links.push(LinkHit {
            rect: first,
            url: l.url.clone(),
            clickable: l.allowed,
        });
        if !l.allowed {
            // Not an allowed scheme: plain text, no pointer, no click. The target follows in the next span.
            continue;
        }
        let whole = lines.iter().fold(first, |a, r| a.union(*r));
        let id = ui.id().with(("link", i));
        let r = ui.interact(whole, id, Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, true, &s.text));
        crate::a11y::describe(ui.ctx(), r.id, &l.url);
        let over = r
            .hover_pos()
            .is_some_and(|p| lines.iter().any(|l| l.contains(p)));
        if over {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if r.has_focus() {
            for line in &text_lines {
                if t.macos_glass {
                    crate::button::paint_ring_on(
                        ui.painter(),
                        line.expand(1.0),
                        t,
                        egui::CornerRadius::same(t.r_control.min(4.0).round() as u8),
                    );
                } else {
                    ui.painter().rect_stroke(
                        line.expand(1.0),
                        t.r_control.min(4.0),
                        egui::Stroke::new(2.0, c32(t.accent)),
                        egui::StrokeKind::Outside,
                    );
                }
            }
        }
        let by_pointer = r.interact_pointer_pos();
        let pressed_on_text = by_pointer.is_none_or(|p| lines.iter().any(|l| l.contains(p)));
        if r.clicked() && pressed_on_text {
            on_link(&l.url);
        }
    }
}

/// `r` grown about its centre to at least the 24 px target in each direction.
fn min_target(r: Rect) -> Rect {
    let m = crate::button::MIN_TARGET;
    Rect::from_center_size(r.center(), egui::vec2(r.width().max(m), r.height().max(m)))
}

/// The rect of each line the characters `range` of a galley's text fall on, in screen space (`origin` is the galley's corner).
fn char_range_rects(
    g: &egui::Galley,
    origin: egui::Pos2,
    range: std::ops::Range<usize>,
) -> Vec<Rect> {
    let mut out = Vec::new();
    let mut at = 0usize;
    for row in &g.rows {
        let n = row.row.glyphs.len();
        let (from, to) = (range.start.max(at), range.end.min(at + n));
        if from < to {
            let glyphs = &row.row.glyphs[from - at..to - at];
            let (x0, x1) = (glyphs[0].pos.x, glyphs[glyphs.len() - 1].max_x());
            let r = row.rect();
            out.push(Rect::from_min_max(
                origin + egui::vec2(x0, r.top()),
                origin + egui::vec2(x1, r.bottom()),
            ));
        }
        at += row.row.char_count_including_newline();
    }
    out
}

/// The id used for headless tests that need to find a drawn block.
pub fn block_id(ui: &Ui, index: usize) -> Id {
    ui.id().with(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spans_of(b: &Block) -> &[Span] {
        match b {
            Block::Paragraph(s) | Block::Heading { spans: s, .. } => s,
            other => panic!("not inline: {other:?}"),
        }
    }

    #[test]
    fn link_allow_list_matches_the_app() {
        for ok in [
            "https://example.com",
            "http://example.com/a?b=1",
            "mailto:a@b.c",
            "  https://x.y",
            "HTTPS://EXAMPLE.COM",
        ] {
            assert!(link_allowed(ok), "{ok}");
        }
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "JaVaScRiPt:alert(1)",
            "data:text/html,x",
            "/relative",
            "#frag",
            "vscode://x",
            "https://exa\nmple.com",
            "https://x.y\u{0}",
            "ftp://example.com",
            "",
        ] {
            assert!(!link_allowed(bad), "{bad:?}");
        }
    }

    #[test]
    fn parses_the_common_blocks() {
        let md = "# Title\n\nA *soft* and **hard** `code` line.\n\n- one\n- two\n\n1. first\n2. second\n\n> quoted\n\n```rust\nfn main() {}\n```\n\n---\n\n| a | b |\n|---|--:|\n| 1 | 2 |\n\n- [x] done\n- [ ] todo\n";
        let b = parse(md);
        assert!(matches!(&b[0], Block::Heading { level: 1, .. }));
        let p = spans_of(&b[1]);
        assert!(p.iter().any(|s| s.text == "soft" && s.style.italic));
        assert!(p.iter().any(|s| s.text == "hard" && s.style.bold));
        assert!(p.iter().any(|s| s.text == "code" && s.style.code));
        let Block::List { start: None, items } = &b[2] else {
            panic!("{:?}", b[2])
        };
        assert_eq!(items.len(), 2);
        assert_eq!(plain_text(spans_of(&items[1].blocks[0])), "two");
        let Block::List { start: Some(1), .. } = &b[3] else {
            panic!("{:?}", b[3])
        };
        assert!(matches!(&b[4], Block::Quote(q) if matches!(&q[0], Block::Paragraph(_))));
        assert_eq!(
            b[5],
            Block::Code {
                info: "rust".into(),
                text: "fn main() {}".into()
            }
        );
        assert_eq!(b[6], Block::Rule);
        let Block::Table { align, head, rows } = &b[7] else {
            panic!("{:?}", b[7])
        };
        assert_eq!(align, &vec![Align::Left, Align::Right]);
        assert_eq!((head.len(), rows.len(), rows[0].len()), (2, 1, 2));
        let Block::List { items, .. } = &b[8] else {
            panic!()
        };
        assert_eq!(
            (items[0].checked, items[1].checked),
            (Some(true), Some(false))
        );
    }

    #[test]
    fn a_link_prints_its_target_and_flags_its_scheme() {
        let b = parse(
            "[docs](https://example.com/x) and [mail](mailto:a@b.c) and https://bare.example",
        );
        let s = spans_of(&b[0]);
        let docs = s.iter().find(|s| s.text == "docs").unwrap();
        assert_eq!(
            docs.link,
            Some(Link {
                url: "https://example.com/x".into(),
                allowed: true
            })
        );
        assert!(
            s.iter()
                .any(|s| s.target && s.text == " (https://example.com/x)")
        );
        assert!(
            s.iter()
                .find(|s| s.text == "mail")
                .unwrap()
                .link
                .as_ref()
                .unwrap()
                .allowed
        );
    }

    #[test]
    fn a_link_with_a_dangerous_scheme_is_not_allowed() {
        for url in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/html;base64,AAAA",
            "vscode://open",
            "/etc/passwd",
            "ftp://h/x",
        ] {
            let b = parse(&format!("[click me]({url})"));
            let s = spans_of(&b[0]);
            let link = s
                .iter()
                .find(|s| s.text == "click me")
                .unwrap()
                .link
                .as_ref()
                .unwrap();
            assert!(!link.allowed, "{url}");
            assert!(
                s.iter().any(|s| s.target && s.text.contains(url)),
                "the target of {url} is printed"
            );
        }
    }

    #[test]
    fn an_image_is_text_with_its_url_and_never_a_load() {
        let b = parse("![a cat](https://example.com/cat.png) and ![](file:///etc/passwd)");
        let s = spans_of(&b[0]);
        assert!(s.iter().any(|s| s.text == "[image: a cat]"));
        assert!(
            s.iter()
                .any(|s| s.target && s.text == " (https://example.com/cat.png)")
        );
        assert!(s.iter().any(|s| s.text == "[image]"));
        assert!(s.iter().all(|s| s.link.is_none()), "an image is not a link");
    }

    #[test]
    fn html_is_literal_text() {
        let b = parse(
            "<script>alert(1)</script>\n\nhello <img src=x onerror=alert(1)> world\n\n<div onclick=\"x()\">\nblock\n</div>\n",
        );
        assert!(
            matches!(&b[0], Block::Html(h) if h == "<script>alert(1)</script>"),
            "{:?}",
            b[0]
        );
        let p = spans_of(&b[1]);
        assert!(
            p.iter()
                .any(|s| s.text == "<img src=x onerror=alert(1)>" && s.style.code)
        );
        assert!(p.iter().all(|s| s.link.is_none()));
        assert!(matches!(&b[2], Block::Html(h) if h.contains("onclick") && h.contains("block")));
    }

    #[test]
    fn hostile_input_never_panics() {
        for md in [
            "",
            "[",
            "![",
            "[a](",
            "```",
            "| a |\n|",
            "> > > >",
            "- - - -",
            "\u{0}\u{1b}[31m",
            "[a]: <>\n[a]",
        ] {
            let _ = parse(md);
        }
    }
}
