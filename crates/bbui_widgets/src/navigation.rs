//! Host-controlled navigation shared by themed views.
use bevy_ecs::prelude::Component;
use std::{num::NonZeroUsize, ops::Range};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pages {
    total: usize,
    size: NonZeroUsize,
    index: usize,
}
impl Pages {
    /// Zero-based. An empty collection has one empty page.
    pub fn new(total: usize, size: NonZeroUsize, index: usize) -> Self {
        Self {
            total,
            size,
            index: index.min(total.saturating_sub(1) / size.get()),
        }
    }
    pub fn count(self) -> usize {
        self.total.div_ceil(self.size.get()).max(1)
    }
    pub fn index(self) -> usize {
        self.index
    }
    pub fn range(self) -> Range<usize> {
        let start = self.index * self.size.get();
        start..start.saturating_add(self.size.get()).min(self.total)
    }
    pub fn moved(self, step: PageStep) -> Self {
        let index = match step {
            PageStep::Previous => self.index.saturating_sub(1),
            PageStep::Next => self.index.saturating_add(1),
        };
        Self::new(self.total, self.size, index)
    }
}
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageStep {
    Previous,
    Next,
}

/// A horizontal slider with a thumb proportional to the visible interval.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[component(summary_tick)]
pub struct ScrollThumb(f32);
impl ScrollThumb {
    pub fn new(visible: usize, total: usize) -> Self {
        Self(if total == 0 {
            1.
        } else {
            visible.min(total) as f32 / total as f32
        })
    }
    pub(crate) fn track(self, x: f32, width: f32) -> (f32, f32) {
        let half = (width * self.0).max(12.).min(width) * 0.5;
        (x + half, x + width - half)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_boundaries_and_thumb_geometry() {
        let size = NonZeroUsize::new(5).unwrap();
        let empty = Pages::new(0, size, 9);
        assert_eq!(empty.moved(PageStep::Next).range(), 0..0);
        let last = Pages::new(11, size, 99);
        assert_eq!(last.range(), 10..11);
        assert_eq!(last.moved(PageStep::Previous).range(), 5..10);
        assert_eq!(ScrollThumb::new(5, 20).track(4., 80.), (14., 74.));
        assert_eq!(ScrollThumb::new(0, 0).track(4., 80.), (44., 44.));
    }
}
