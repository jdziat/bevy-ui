//! Variable-height virtualized list geometry and O(visible) windowed scrolling for 100,000+ rows.

use std::ops::Range;

/// Prefix-sum index for O(log N) visible-range lookup over arbitrarily large row lists.
#[derive(Clone, Debug, Default)]
pub struct VirtualMetrics {
    offsets: Vec<f32>,
    total_height: f32,
}

impl VirtualMetrics {
    pub fn from_heights(heights: &[f32]) -> Self {
        let mut offsets = Vec::with_capacity(heights.len() + 1);
        let mut y = 0.0_f32;
        offsets.push(0.0_f32);
        for &h in heights {
            y += h.max(0.0_f32);
            offsets.push(y);
        }
        Self {
            offsets,
            total_height: y,
        }
    }

    pub fn len(&self) -> usize {
        self.offsets.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn total_height(&self) -> f32 {
        self.total_height
    }

    pub fn row_top(&self, index: usize) -> f32 {
        self.offsets
            .get(index)
            .copied()
            .unwrap_or(self.total_height)
    }

    pub fn row_height(&self, index: usize) -> f32 {
        if index + 1 >= self.offsets.len() {
            return 0.0_f32;
        }
        self.offsets[index + 1] - self.offsets[index]
    }

    /// Compute the half-open range of visible rows intersecting `[scroll_y, scroll_y + viewport_h]`,
    /// padded by `overscan` rows on each side.
    pub fn visible_range(&self, scroll_y: f32, viewport_h: f32, overscan: usize) -> Range<usize> {
        let n = self.len();
        if n == 0 || viewport_h <= 0.0_f32 {
            return 0..0;
        }
        let top = scroll_y.max(0.0_f32);
        let bottom = top + viewport_h;
        let first = self
            .offsets
            .partition_point(|&off| off <= top)
            .saturating_sub(1)
            .min(n);
        let last = self.offsets.partition_point(|&off| off < bottom).min(n);
        let start = first.saturating_sub(overscan);
        let end = (last + overscan).min(n);
        start..end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_100k_rows_in_log_time() {
        let heights = vec![36.0_f32; 100_000];
        let m = VirtualMetrics::from_heights(&heights);
        assert_eq!(m.len(), 100_000);
        assert!((m.total_height() - 3_600_000.0_f32).abs() < 1.0_f32);
        let r = m.visible_range(1_800_000.0_f32, 600.0_f32, 4);
        assert!(r.start <= 50_000 && r.end >= 50_016);
        assert!(r.len() <= 26, "only visible + overscan: {r:?}");
    }
}
