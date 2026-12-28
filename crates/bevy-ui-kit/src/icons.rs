//! Vector icon glyphs from the bundled 9 KB Phosphor subset (`BevyUiIcons.ttf`).

use bevy::prelude::*;

use crate::theme::{FontRole, TextRole, TextSizeRole, TokenColor};

/// Bundled Phosphor icon subset TTF bytes.
pub const FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/BevyUiIcons.ttf");

/// Standard icon sizes (logical px).
pub const EM: f32 = 18.0_f32;
pub const EM_CAPSULE: f32 = 18.0_f32;
pub const EM_ROUND: f32 = 16.0_f32;
pub const EM_SMALL: f32 = 14.0_f32;

/// An icon glyph from `BevyUiIcons.ttf`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Plus,
    Close,
    CaretDown,
    CaretRight,
    CaretLeft,
    CaretUp,
    Dots,
    Trash,
    FolderPlus,
    Link,
    Sidebar,
    Columns,
    Rows,
    Funnel,
    Sliders,
    List,
    Bell,
    Broom,
    Network,
    NetworkSlash,
    Search,
    Gear,
    Check,
    Play,
    Branch,
    ArrowUp,
    ArrowDown,
    Star,
    DotsCircle,
    Download,
    Menu,
    Terminal,
    Export,
    Sort,
    Refresh,
    First,
    Last,
    Minus,
    CaretUpDown,
}

impl Icon {
    pub const ALL: [Icon; 39] = [
        Icon::Plus,
        Icon::Close,
        Icon::CaretDown,
        Icon::CaretRight,
        Icon::CaretLeft,
        Icon::CaretUp,
        Icon::Dots,
        Icon::Trash,
        Icon::FolderPlus,
        Icon::Link,
        Icon::Sidebar,
        Icon::Columns,
        Icon::Rows,
        Icon::Funnel,
        Icon::Sliders,
        Icon::List,
        Icon::Bell,
        Icon::Broom,
        Icon::Network,
        Icon::NetworkSlash,
        Icon::Search,
        Icon::Gear,
        Icon::Check,
        Icon::Play,
        Icon::Branch,
        Icon::ArrowUp,
        Icon::ArrowDown,
        Icon::Star,
        Icon::DotsCircle,
        Icon::Download,
        Icon::Menu,
        Icon::Terminal,
        Icon::Export,
        Icon::Sort,
        Icon::Refresh,
        Icon::First,
        Icon::Last,
        Icon::Minus,
        Icon::CaretUpDown,
    ];

    /// Unicode Private Use Area codepoint in `BevyUiIcons.ttf`.
    pub const fn ch(self) -> char {
        match self {
            Icon::Plus => '\u{e3d4}',
            Icon::Close => '\u{e4f6}',
            Icon::CaretDown => '\u{e136}',
            Icon::CaretRight => '\u{e13a}',
            Icon::CaretLeft => '\u{e138}',
            Icon::CaretUp => '\u{e13c}',
            Icon::Dots => '\u{e1fe}',
            Icon::Trash => '\u{e4a6}',
            Icon::FolderPlus => '\u{e258}',
            Icon::Link => '\u{e2e2}',
            Icon::Sidebar => '\u{ec24}',
            Icon::Columns => '\u{e546}',
            Icon::Rows => '\u{e5a2}',
            Icon::Funnel => '\u{e266}',
            Icon::Sliders => '\u{e434}',
            Icon::List => '\u{e2f2}',
            Icon::Bell => '\u{e0ce}',
            Icon::Broom => '\u{ec54}',
            Icon::Network => '\u{edde}',
            Icon::NetworkSlash => '\u{eddc}',
            Icon::Search => '\u{e30c}',
            Icon::Gear => '\u{e270}',
            Icon::Check => '\u{e182}',
            Icon::Play => '\u{e3d0}',
            Icon::Branch => '\u{e278}',
            Icon::ArrowUp => '\u{e08e}',
            Icon::ArrowDown => '\u{e03e}',
            Icon::Star => '\u{e46a}',
            Icon::DotsCircle => '\u{e200}',
            Icon::Download => '\u{e20c}',
            Icon::Menu => '\u{e2f0}',
            Icon::Terminal => '\u{eae8}',
            Icon::Export => '\u{eaf0}',
            Icon::Sort => '\u{e098}',
            Icon::Refresh => '\u{e036}',
            Icon::First => '\u{e128}',
            Icon::Last => '\u{e12a}',
            Icon::Minus => '\u{e32a}',
            Icon::CaretUpDown => '\u{e140}',
        }
    }
}

/// Marker component for an icon glyph node.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiIcon(pub Icon);

/// Spawnable native Bevy text bundle rendering `icon` with `BevyUiIcons.ttf` and reactive theme tint.
pub fn icon_node(icon: Icon, size: f32, color: TokenColor) -> impl Bundle {
    (
        UiIcon(icon),
        Text::new(icon.ch().to_string()),
        TextFont {
            font_size: size,
            ..default()
        },
        TextColor::WHITE,
        TextRole {
            color,
            size: TextSizeRole::Fixed(size),
            font: FontRole::Icons,
        },
    )
}
