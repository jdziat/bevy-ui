//! Fitting text into the room a row has: ellipsis in the right place, and a line made of several parts that shrinks the least
//! important one first.
//!
//! The rules (the ones native lists follow):
//! - a name is cut at its end (`feature/retry-down…`); a path or branch is cut in the middle (`feature/…downloader`), because both
//!   its start and its end say what it is;
//! - a line of parts (title, project, state) gives every part its natural width when the room allows; when it does not, the part with
//!   the lowest priority shrinks first, down to a minimum, and a part that still cannot fit is left out rather than drawn over its
//!   neighbour;
//! - what a person must always see (a state such as "Blocked") has the highest priority and never shrinks.
//!
//! Everything here is pure: text is measured through a closure, so the rules are tested without a window.

use crate::egui::{self, Color32, FontId, Painter};

pub const ELLIPSIS: char = '\u{2026}';

/// Where an ellipsis goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trunc {
    /// `feature/retry-dow…`: names, titles.
    End,
    /// `feature/…downloader`: paths and branches.
    Middle,
    /// `…/src/lib.rs`: a long path where the file matters most.
    Start,
}

/// `text` cut with an ellipsis so that `measure` says it is at most `room` wide. Text that fits is returned unchanged; room for nothing
/// gives an empty string (not a lone ellipsis wider than the room).
pub fn ellipsize(measure: &dyn Fn(&str) -> f32, text: &str, room: f32, mode: Trunc) -> String {
    if measure(text) <= room {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let ell = ELLIPSIS.to_string();
    if measure(&ell) > room {
        return String::new();
    }
    // The longest kept length that fits, by bisection (the width grows with the kept length).
    let build = |keep: usize| -> String {
        match mode {
            Trunc::End => chars[..keep].iter().collect::<String>() + &ell,
            Trunc::Start => ell.clone() + &chars[chars.len() - keep..].iter().collect::<String>(),
            Trunc::Middle => {
                let head = keep.div_ceil(2);
                let tail = keep - head;
                chars[..head].iter().collect::<String>()
                    + &ell
                    + &chars[chars.len() - tail..].iter().collect::<String>()
            }
        }
    };
    let (mut lo, mut hi) = (0usize, chars.len().saturating_sub(1));
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if measure(&build(mid)) <= room {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    build(lo)
}

/// `ellipsize` for a painter and a font.
pub fn fit(p: &Painter, text: &str, font: &FontId, room: f32, mode: Trunc) -> String {
    let measure = |s: &str| {
        p.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    ellipsize(&measure, text, room, mode)
}

/// One part of a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// The width it wants.
    pub natural: f32,
    /// The least it is worth showing (a part narrower than this is left out). Equal to `natural` for a part that must not shrink.
    pub min: f32,
    /// Higher keeps its width longer. Equal priorities share the shrinking.
    pub priority: u8,
}

/// The width each part is given in `room`, with `gap` between shown parts. A width of 0 means the part is left out.
///
/// 1. everyone at their natural width if that fits;
/// 2. otherwise the lowest priority shrinks toward its minimum, then the next, and so on;
/// 3. if even the minimums do not fit, the lowest priority is left out and it is tried again.
pub fn allot(parts: &[Part], room: f32, gap: f32) -> Vec<f32> {
    let mut shown: Vec<bool> = vec![true; parts.len()];
    loop {
        let n = shown.iter().filter(|s| **s).count();
        let gaps = gap * n.saturating_sub(1) as f32;
        let mins: f32 = parts
            .iter()
            .zip(&shown)
            .filter(|(_, s)| **s)
            .map(|(p, _)| p.min)
            .sum();
        if mins + gaps <= room + 1e-3 || n == 0 {
            break;
        }
        // Drop the lowest-priority part that is still shown (the last one on a tie: later parts matter less).
        let drop = parts
            .iter()
            .enumerate()
            .filter(|(i, _)| shown[*i])
            .min_by_key(|(i, p)| (p.priority, std::cmp::Reverse(*i)))
            .map(|(i, _)| i);
        match drop {
            Some(i) => shown[i] = false,
            None => break,
        }
    }
    let n = shown.iter().filter(|s| **s).count();
    let mut w: Vec<f32> = parts
        .iter()
        .zip(&shown)
        .map(|(p, s)| if *s { p.natural } else { 0.0 })
        .collect();
    let mut excess = w.iter().sum::<f32>() + gap * n.saturating_sub(1) as f32 - room;
    // Shrink by priority, lowest first; a priority level shares what it must give equally, never below a part's minimum.
    let mut levels: Vec<u8> = parts
        .iter()
        .zip(&shown)
        .filter(|(_, s)| **s)
        .map(|(p, _)| p.priority)
        .collect();
    levels.sort_unstable();
    levels.dedup();
    for level in levels {
        if excess <= 1e-3 {
            break;
        }
        let idx: Vec<usize> = (0..parts.len())
            .filter(|i| shown[*i] && parts[*i].priority == level)
            .collect();
        // Water-filling: parts that hit their minimum stop giving, the others give more.
        let mut active = idx.clone();
        while excess > 1e-3 && !active.is_empty() {
            let share = excess / active.len() as f32;
            let mut gave = 0.0;
            let mut still = Vec::new();
            for &i in &active {
                let can = (w[i] - parts[i].min).max(0.0);
                let give = share.min(can);
                w[i] -= give;
                gave += give;
                if can > share + 1e-4 {
                    still.push(i);
                }
            }
            excess -= gave;
            if gave <= 1e-4 {
                break;
            }
            active = still;
        }
    }
    w
}

#[allow(dead_code)]
fn _egui(_: &egui::Context) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fixed-pitch measure: 7 px a character, the ellipsis one character.
    fn m(s: &str) -> f32 {
        s.chars().count() as f32 * 7.0
    }

    #[test]
    fn text_that_fits_is_left_alone_and_a_cut_always_fits() {
        assert_eq!(ellipsize(&m, "main", 100.0, Trunc::End), "main");
        for mode in [Trunc::End, Trunc::Middle, Trunc::Start] {
            for room in [14.0, 30.0, 55.0, 90.0, 140.0] {
                let out = ellipsize(&m, "feature/retry-downloader-with-a-long-tail", room, mode);
                assert!(m(&out) <= room, "{mode:?} {room}: {out:?} is {}", m(&out));
                assert!(
                    out.contains(ELLIPSIS)
                        || out.is_empty()
                        || m("feature/retry-downloader-with-a-long-tail") <= room
                );
            }
        }
    }

    #[test]
    fn the_ellipsis_goes_where_the_mode_says_and_keeps_as_much_as_fits() {
        // 12 characters of room: 11 kept plus the ellipsis.
        assert_eq!(
            ellipsize(&m, "feature/retry-downloader", 84.0, Trunc::End),
            "feature/ret\u{2026}"
        );
        assert_eq!(
            ellipsize(&m, "feature/retry-downloader", 84.0, Trunc::Start),
            "\u{2026}-downloader"
        );
        let mid = ellipsize(&m, "feature/retry-downloader", 84.0, Trunc::Middle);
        assert_eq!(mid, "featur\u{2026}oader");
        assert_eq!(m(&mid), 84.0, "a middle cut also uses all the room: {mid}");
        // Both ends of a branch survive a middle cut.
        assert!(mid.starts_with('f') && mid.ends_with('r'));
    }

    #[test]
    fn no_room_is_nothing_not_a_lone_ellipsis_that_overflows() {
        assert_eq!(ellipsize(&m, "feature", 3.0, Trunc::End), "");
        assert_eq!(ellipsize(&m, "feature", 7.0, Trunc::End), "\u{2026}");
        assert_eq!(ellipsize(&m, "", 0.0, Trunc::End), "");
    }

    #[test]
    fn unicode_is_cut_on_characters_not_bytes() {
        let out = ellipsize(&m, "日本語のブランチ名前", 42.0, Trunc::End);
        assert!(m(&out) <= 42.0 && out.ends_with(ELLIPSIS), "{out}");
        let out = ellipsize(&m, "naïve-café-branch", 56.0, Trunc::Middle);
        assert!(m(&out) <= 56.0, "{out}");
    }

    fn p(natural: f32, min: f32, priority: u8) -> Part {
        Part {
            natural,
            min,
            priority,
        }
    }

    #[test]
    fn everything_at_its_natural_width_when_it_fits() {
        let parts = [p(80.0, 20.0, 2), p(60.0, 20.0, 1), p(40.0, 40.0, 9)];
        assert_eq!(allot(&parts, 200.0, 8.0), vec![80.0, 60.0, 40.0]);
    }

    #[test]
    fn the_lowest_priority_shrinks_first_and_the_state_never_does() {
        // title (2), project (1), state (9, fixed): 100 of room for 80 + 60 + 40 + 2 gaps of 8 = 196.
        let parts = [p(80.0, 20.0, 2), p(60.0, 20.0, 1), p(40.0, 40.0, 9)];
        let w = allot(&parts, 140.0, 8.0);
        assert_eq!(w[2], 40.0, "the state keeps its width");
        // 140 - 16 gaps - 40 state = 84 for title and project: the project gives first (60 -> 20 is 40 of give), the title then 16.
        assert!(
            (w[1] - 20.0).abs() < 0.01,
            "the project went to its minimum: {w:?}"
        );
        assert!(
            (w[0] - 64.0).abs() < 0.01,
            "the title gave only what was left to give: {w:?}"
        );
        assert!(w.iter().sum::<f32>() + 16.0 <= 140.0 + 0.01);
    }

    #[test]
    fn a_part_that_cannot_fit_even_at_its_minimum_is_left_out_not_overlapped() {
        let parts = [p(80.0, 30.0, 2), p(60.0, 30.0, 1), p(40.0, 40.0, 9)];
        // 40 + 30 + 30 + 16 = 116 > 100: the lowest priority (the project) goes.
        let w = allot(&parts, 100.0, 8.0);
        assert_eq!(w[1], 0.0, "{w:?}");
        assert_eq!(w[2], 40.0);
        let shown = w.iter().filter(|x| **x > 0.0).count();
        assert!(
            w.iter().sum::<f32>() + 8.0 * (shown - 1) as f32 <= 100.0 + 0.01,
            "{w:?}"
        );
        // With almost no room only the highest priority is left, and if even that does not fit it is still given its width: it is the one
        // thing that must show.
        let w = allot(&parts, 45.0, 8.0);
        assert_eq!((w[0], w[1]), (0.0, 0.0), "{w:?}");
    }

    #[test]
    fn equal_priorities_share_the_shrinking_evenly() {
        let parts = [p(100.0, 10.0, 1), p(100.0, 10.0, 1)];
        let w = allot(&parts, 130.0, 10.0);
        assert!(
            (w[0] - 60.0).abs() < 0.01 && (w[1] - 60.0).abs() < 0.01,
            "{w:?}"
        );
    }

    #[test]
    fn whatever_the_room_the_result_never_overflows_while_a_part_can_still_be_dropped() {
        let parts = [
            p(90.0, 24.0, 3),
            p(70.0, 24.0, 2),
            p(50.0, 24.0, 1),
            p(36.0, 36.0, 9),
        ];
        for room in (0..=260).step_by(5) {
            let room = room as f32;
            let w = allot(&parts, room, 6.0);
            let shown = w.iter().filter(|x| **x > 0.0).count();
            let used = w.iter().sum::<f32>() + 6.0 * shown.saturating_sub(1) as f32;
            assert!(
                used <= room + 0.01 || shown <= 1,
                "room {room}: {w:?} uses {used}"
            );
            for (i, x) in w.iter().enumerate() {
                assert!(
                    *x == 0.0 || *x >= parts[i].min - 0.01,
                    "room {room}: part {i} is {x}, under its minimum"
                );
            }
        }
    }
}
