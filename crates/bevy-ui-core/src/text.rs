//! Small text helpers the widgets share.

/// "5s", "3m", "2h", "2d": the coarsest unit that is at least one, so a row changes at most once a second.
pub fn age(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else if secs < 86_400 {
        format!("{}h", secs / 3600)
    } else {
        format!("{}d", secs / 86_400)
    }
}

/// A character that hides or reorders text (control, zero-width, bidi override, isolate, BOM). The one set every surface that
/// paints untrusted text uses.
pub fn hidden(c: char) -> bool {
    matches!(c as u32,
        0x0..=0x8 | 0xB..=0x1F | 0x7F..=0x9F | 0xAD | 0x61C | 0x180E | 0x200B..=0x200F | 0x2028..=0x202E
        | 0x2060..=0x206F | 0xFEFF | 0xFFF9..=0xFFFB | 0xE0000..=0xE007F)
}

/// The text with each hidden or reordering character written out as `\u{202E}`, so a line reads as what it holds. Tab, newline
/// and every visible space are kept.
pub fn reveal_hidden(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if hidden(c) {
            out.push_str(&format!("\\u{{{:04X}}}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn age_uses_the_coarsest_unit() {
        assert_eq!(age(5), "5s");
        assert_eq!(age(190), "3m");
        assert_eq!(age(7300), "2h");
        assert_eq!(age(200_000), "2d");
    }

    #[test]
    fn bidi_override_is_revealed() {
        assert_eq!(reveal_hidden("a\u{202E}b\tc"), "a\\u{202E}b\tc");
    }
}
