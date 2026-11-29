//! A scrolling list of rows of different heights that builds only the rows in view, however many there are.
//!
//! A sidebar is not a list of equal rows: it has section headers, repositories and two-line worktrees. `virtual_list` needs one row
//! height; this takes a height per row and finds the visible range by bisection on their running total, so a list of a million rows
//! costs the same per frame as one of fifty (the running total is the only work that grows, and it is one addition per row).
//!
//! The caller owns the data and the selection. The list owns the scroll position (egui's) and the range arithmetic ([`visible`]).

use crate::egui::{self, Pos2, Rect, ScrollArea, Ui, Vec2};
use std::ops::Range;

/// The offsets of the tops of `heights` rows: `offsets[i]` is where row `i` starts, and the last entry is the total height.
pub fn offsets(heights: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(heights.len() + 1);
    let mut y = 0.0;
    out.push(y);
    for h in heights {
        y += h.max(0.0);
        out.push(y);
    }
    out
}

/// The rows to build for a viewport from `top` to `bottom`: every row that touches it, plus `overscan` rows each side so a fast scroll
/// never shows a gap. `offsets` is `offsets(heights)`.
pub fn visible(offsets: &[f32], top: f32, bottom: f32, overscan: usize) -> Range<usize> {
    let rows = offsets.len().saturating_sub(1);
    if rows == 0 || bottom < top {
        return 0..0;
    }
    // The first row whose bottom edge is below `top`.
    let first = offsets[1..].partition_point(|end| *end <= top);
    // One past the last row whose top edge is above `bottom`.
    let last = offsets[..rows].partition_point(|start| *start < bottom);
    first.saturating_sub(overscan)..(last + overscan).min(rows)
}

/// The row under `y` (a point in the list's own coordinates), if any.
pub fn row_at(offsets: &[f32], y: f32) -> Option<usize> {
    let rows = offsets.len().saturating_sub(1);
    if y < 0.0 || rows == 0 || y >= offsets[rows] {
        return None;
    }
    Some(offsets[1..].partition_point(|end| *end <= y))
}

/// What a frame of the list did.
#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    /// The rows that were built.
    pub built: Range<usize>,
    /// The total height of all rows.
    pub content_height: f32,
}

/// Scroll to bring row `index` into view next frame: a request the list reads (`reveal`).
pub fn reveal(ctx: &egui::Context, id: egui::Id, index: usize) {
    ctx.data_mut(|d| d.insert_temp(id.with("reveal"), index));
}

/// Draw the rows. `draw` paints row `i` in `rect` (the full width of the list, the row's own height). Only the visible rows are built.
pub fn show(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    heights: &[f32],
    overscan: usize,
    mut draw: impl FnMut(&mut Ui, usize, Rect),
) -> Out {
    let id = ui.id().with(id);
    let offs = offsets(heights);
    let total = *offs.last().unwrap_or(&0.0);
    let mut area = ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false]);
    if let Some(i) = ui
        .ctx()
        .data_mut(|d| d.remove_temp::<usize>(id.with("reveal")))
    {
        if let Some(top) = offs.get(i) {
            area = area.vertical_scroll_offset((*top - 8.0).max(0.0));
        }
    }
    let mut built = 0..0;
    area.show_viewport(ui, |ui, viewport| {
        ui.set_height(total);
        let width = ui.available_width();
        let origin = ui.min_rect().left_top();
        built = visible(&offs, viewport.top(), viewport.bottom(), overscan);
        for i in built.clone() {
            let rect = Rect::from_min_size(
                Pos2::new(origin.x, origin.y + offs[i]),
                Vec2::new(width, heights[i]),
            );
            draw(ui, i, rect);
        }
    });
    Out {
        built,
        content_height: total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_are_running_totals_with_the_total_last() {
        assert_eq!(offsets(&[10.0, 20.0, 5.0]), vec![0.0, 10.0, 30.0, 35.0]);
        assert_eq!(offsets(&[]), vec![0.0]);
        assert_eq!(
            offsets(&[-4.0, 6.0]),
            vec![0.0, 0.0, 6.0],
            "a negative height counts as none"
        );
    }

    #[test]
    fn the_visible_range_is_every_row_that_touches_the_viewport() {
        let o = offsets(&[10.0; 10]); // rows at 0..10, 10..20, ... 90..100
        assert_eq!(visible(&o, 0.0, 25.0, 0), 0..3);
        assert_eq!(
            visible(&o, 10.0, 20.0, 0),
            1..2,
            "an edge touching is not showing"
        );
        assert_eq!(visible(&o, 15.0, 55.0, 0), 1..6);
        assert_eq!(visible(&o, 0.0, 1000.0, 0), 0..10);
        assert_eq!(visible(&o, 95.0, 1000.0, 0), 9..10);
        assert_eq!(
            visible(&o, 200.0, 300.0, 0),
            10..10,
            "scrolled past the end: nothing"
        );
        assert_eq!(visible(&[0.0], 0.0, 100.0, 0), 0..0);
    }

    #[test]
    fn overscan_widens_the_range_and_stops_at_the_ends() {
        let o = offsets(&[10.0; 10]);
        assert_eq!(visible(&o, 40.0, 60.0, 2), 2..8);
        assert_eq!(visible(&o, 0.0, 20.0, 5), 0..7);
        assert_eq!(visible(&o, 80.0, 100.0, 5), 3..10);
    }

    #[test]
    fn mixed_heights_find_the_right_rows() {
        // header 24, repo 28, worktree 44, worktree 44, header 24
        let o = offsets(&[24.0, 28.0, 44.0, 44.0, 24.0]);
        assert_eq!(visible(&o, 30.0, 60.0, 0), 1..3);
        assert_eq!(row_at(&o, 0.0), Some(0));
        assert_eq!(row_at(&o, 23.9), Some(0));
        assert_eq!(row_at(&o, 24.0), Some(1));
        assert_eq!(row_at(&o, 100.0), Some(3));
        assert_eq!(row_at(&o, 164.0), None, "past the last row");
        assert_eq!(row_at(&o, -1.0), None);
    }

    #[test]
    fn a_million_rows_build_only_what_is_in_view() {
        let heights = vec![28.0; 1_000_000];
        let o = offsets(&heights);
        let r = visible(&o, 14_000_000.0, 14_000_600.0, 3);
        assert!(
            r.len() <= 30,
            "{} rows built for a 600 px viewport",
            r.len()
        );
        assert!(r.contains(&500_000));
        assert_eq!(*o.last().unwrap(), 28_000_000.0);
    }

    #[test]
    fn the_widget_calls_draw_for_the_visible_rows_only_and_reports_them() {
        let ctx = egui::Context::default();
        let heights = vec![30.0; 200_000];
        let mut drawn = Vec::new();
        let mut out = None;
        for _ in 0..2 {
            drawn.clear();
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(300.0, 400.0))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        out = Some(show(ui, "big", &heights, 2, |_, i, _| drawn.push(i)));
                    });
                },
            );
        }
        let out = out.unwrap();
        assert_eq!(out.content_height, 6_000_000.0);
        assert!(
            !drawn.is_empty() && drawn.len() < 40,
            "{} rows drawn of 200000",
            drawn.len()
        );
        assert_eq!(drawn.first(), Some(&out.built.start));
    }
}
