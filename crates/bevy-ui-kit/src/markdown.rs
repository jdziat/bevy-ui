//! CommonMark Markdown renderer using `pulldown-cmark` -> native Bevy `Node` + `Text` + `TextSpan`
//! with syntax-highlighted fenced code blocks.

use bevy::prelude::*;
use bevy::text::{TextColor, TextFont, TextSpan};
use bevy_ui_core::tokens::Tokens;
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::highlight::{Lang, spawn_code_block};
use crate::theme::{
    BgRole, BorderRole, FontRole, TextRole, TextSizeRole, TokenColor, UiFonts, lerp_rgb, rgb,
};
use bevy_ui_core::tokens::{Rgb, Scheme};

pub const GLASS_DIFF_NEUTRAL: f32 = 0.04_f32;
pub const GLASS_DIFF_STATUS: f32 = 0.10_f32;

/// Code-block / diff surface colour for `t`.
pub fn code_surface(t: &Tokens) -> Rgb {
    if t.macos_glass {
        let ink = if t.scheme == Scheme::Dark {
            [255, 255, 255]
        } else {
            [0, 0, 0]
        };
        lerp_rgb(t.panel_top, ink, GLASS_DIFF_NEUTRAL)
    } else {
        t.code_bg
    }
}

/// Parsed block of CommonMark ready for rendering or testing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MdBlock {
    Heading { level: u8, text: String },
    Paragraph(Vec<MdInline>),
    CodeBlock { lang: Option<String>, code: String },
    Quote(String),
    ListItem(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MdInline {
    Text(String),
    Strong(String),
    Code(String),
}

/// Parse CommonMark text into structured blocks (pure, no HTML execution, safe for untrusted output).
pub fn parse_markdown(src: &str) -> Vec<MdBlock> {
    let parser = Parser::new_ext(src, Options::ENABLE_STRIKETHROUGH);
    let mut blocks = Vec::new();
    let mut in_heading: Option<u8> = None;
    let mut in_code: Option<Option<String>> = None;
    let mut in_quote = false;
    let mut in_item = false;
    let mut in_strong = false;
    let mut buf = String::new();
    let mut inlines: Vec<MdInline> = Vec::new();

    for ev in parser {
        match ev {
            Event::Start(Tag::Heading { level, .. }) => {
                in_heading = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                });
                buf.clear();
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(level) = in_heading.take() {
                    blocks.push(MdBlock::Heading {
                        level,
                        text: std::mem::take(&mut buf),
                    });
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(info) if !info.is_empty() => Some(info.to_string()),
                    _ => None,
                };
                in_code = Some(lang);
                buf.clear();
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(lang) = in_code.take() {
                    let code = std::mem::take(&mut buf);
                    let trimmed = code.trim_end_matches('\n').to_string();
                    blocks.push(MdBlock::CodeBlock {
                        lang,
                        code: trimmed,
                    });
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                in_quote = true;
                buf.clear();
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                in_quote = false;
                if !buf.is_empty() {
                    blocks.push(MdBlock::Quote(std::mem::take(&mut buf)));
                }
            }
            Event::Start(Tag::Item) => {
                in_item = true;
                buf.clear();
            }
            Event::End(TagEnd::Item) => {
                in_item = false;
                if !buf.is_empty() {
                    blocks.push(MdBlock::ListItem(std::mem::take(&mut buf)));
                }
            }
            Event::Start(Tag::Paragraph) => {
                inlines.clear();
            }
            Event::End(TagEnd::Paragraph) => {
                if !in_quote && !in_item && !inlines.is_empty() {
                    blocks.push(MdBlock::Paragraph(std::mem::take(&mut inlines)));
                }
            }
            Event::Start(Tag::Strong) => in_strong = true,
            Event::End(TagEnd::Strong) => in_strong = false,
            Event::Text(t) | Event::Html(t) => {
                if in_heading.is_some() || in_code.is_some() || in_quote || in_item {
                    buf.push_str(&t);
                } else if in_strong {
                    inlines.push(MdInline::Strong(t.to_string()));
                } else {
                    inlines.push(MdInline::Text(t.to_string()));
                }
            }
            Event::Code(c) => {
                if in_heading.is_some() || in_quote || in_item {
                    buf.push_str(&c);
                } else {
                    inlines.push(MdInline::Code(c.to_string()));
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if in_quote || in_item {
                    buf.push(' ');
                } else if in_code.is_some() {
                    buf.push('\n');
                } else {
                    inlines.push(MdInline::Text(" ".to_string()));
                }
            }
            _ => {}
        }
    }
    blocks
}

/// Spawn rendered CommonMark blocks into `parent` using native Bevy UI nodes.
pub fn spawn_markdown(
    parent: &mut ChildSpawnerCommands,
    src: &str,
    t: &Tokens,
    fonts: &UiFonts,
) -> Entity {
    let blocks = parse_markdown(src);
    parent
        .spawn(Node {
            width: Val::Percent(100.0_f32),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.0_f32),
            ..default()
        })
        .with_children(|col| {
            for block in blocks {
                match block {
                    MdBlock::Heading { level, text } => {
                        let size = match level {
                            1 => TextSizeRole::Display,
                            2 => TextSizeRole::Heading,
                            _ => TextSizeRole::Title,
                        };
                        col.spawn((
                            Text::new(text),
                            TextFont::default(),
                            TextColor::WHITE,
                            TextRole {
                                color: TokenColor::Text,
                                size,
                                font: FontRole::Semibold,
                            },
                        ));
                    }
                    MdBlock::Paragraph(spans) => {
                        let mut p = col.spawn((
                            Text::default(),
                            TextFont {
                                font: fonts.ui.clone(),
                                font_size: 13.0_f32,
                                ..default()
                            },
                            TextColor(rgb(t.text)),
                        ));
                        p.with_children(|sp| {
                            for inline in spans {
                                match inline {
                                    MdInline::Text(s) => {
                                        sp.spawn((
                                            TextSpan::new(s),
                                            TextFont {
                                                font: fonts.ui.clone(),
                                                font_size: 13.0_f32,
                                                ..default()
                                            },
                                            TextColor(rgb(t.text)),
                                        ));
                                    }
                                    MdInline::Strong(s) => {
                                        sp.spawn((
                                            TextSpan::new(s),
                                            TextFont {
                                                font: fonts.ui_semibold.clone(),
                                                weight: fonts.semibold_weight,
                                                font_size: 13.0_f32,
                                                ..default()
                                            },
                                            TextColor(rgb(t.text)),
                                        ));
                                    }
                                    MdInline::Code(s) => {
                                        sp.spawn((
                                            TextSpan::new(s),
                                            TextFont {
                                                font: fonts.mono.clone(),
                                                font_size: 12.0_f32,
                                                ..default()
                                            },
                                            TextColor(rgb(t.accent)),
                                        ));
                                    }
                                }
                            }
                        });
                    }
                    MdBlock::CodeBlock { lang, code } => {
                        let l = lang.as_deref().and_then(Lang::from_name);
                        spawn_code_block(col, &code, l, t, fonts, 12.0_f32);
                    }
                    MdBlock::Quote(text) => {
                        col.spawn((
                            Node {
                                width: Val::Percent(100.0_f32),
                                padding: UiRect {
                                    left: Val::Px(12.0_f32),
                                    right: Val::Px(8.0_f32),
                                    top: Val::Px(6.0_f32),
                                    bottom: Val::Px(6.0_f32),
                                },
                                border: UiRect::left(Val::Px(3.0_f32)),
                                ..default()
                            },
                            BackgroundColor::default(),
                            BorderColor::default(),
                            BgRole(TokenColor::Input),
                            BorderRole(TokenColor::Accent),
                            children![(
                                Text::new(text),
                                TextFont::default(),
                                TextColor::WHITE,
                                TextRole::muted(),
                            )],
                        ));
                    }
                    MdBlock::ListItem(text) => {
                        col.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: Val::Px(8.0_f32),
                            padding: UiRect::left(Val::Px(8.0_f32)),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn((
                                Text::new("\u{2022}"),
                                TextFont::default(),
                                TextColor::WHITE,
                                TextRole::body().with_color(TokenColor::Accent),
                            ));
                            row.spawn((
                                Text::new(text),
                                TextFont::default(),
                                TextColor::WHITE,
                                TextRole::body(),
                            ));
                        });
                    }
                }
            }
        })
        .id()
}
