//! The pure model behind bevy-ui: design tokens, OS skins, user themes and geometry. No Bevy, no egui, no IO.

/// Wraps a struct definition so its field names are listed in `FIELD_NAMES`, generated from the same tokens as the fields
/// themselves. `usertheme`'s drift test compares that list with its overridable and read-only tables, so a field added to
/// `Tokens` or `SkinMetrics` fails a test until someone decides whether a theme may set it.
macro_rules! field_struct {
    (
        $(#[$sm:meta])*
        pub struct $name:ident {
            $( $(#[$fm:meta])* pub $f:ident : $t:ty ),* $(,)?
        }
    ) => {
        $(#[$sm])*
        pub struct $name {
            $( $(#[$fm])* pub $f : $t ),*
        }

        impl $name {
            /// Every field of the struct, in declaration order (generated with the struct).
            pub const FIELD_NAMES: &'static [&'static str] = &[ $( stringify!($f) ),* ];
        }
    };
}

#[allow(dead_code)]
pub mod datalist;
pub mod keys;
pub mod layout;
pub mod look;
pub mod skin;
#[allow(dead_code)]
pub mod status;
pub mod text;
pub mod tokens;
pub mod usertheme;
