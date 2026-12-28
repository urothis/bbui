//! Windowed arbitrary subtrees. The host keeps this state across reconciliations.
use crate::WidgetNode as N;
use bbui_core::UiChildren;
use bbui_layout::{
    UiLayoutResult,
    UiLength::{Fill, Px},
    UiScroll,
};
use bevy_ecs::prelude::*;
use std::ops::Range;

#[derive(Component, Clone, Debug, PartialEq)]
struct Row(usize);

/// Fenwick prefix sums support measurement changes and pixel lookup in logarithmic time.
#[derive(Debug, Clone)]
pub struct VirtualList {
    heights: Vec<f64>,
    sums: Vec<f64>,
    estimate: f64,
    overscan: f32,
    viewport: [f32; 2],
    offset: f32,
    follow: bool,
    jump: Option<f32>,
}
impl VirtualList {
    pub fn new(count: usize, estimate: f32) -> Self {
        let estimate = if estimate.is_finite() {
            estimate.max(1.)
        } else {
            32.
        };
        let mut list = Self {
            heights: vec![],
            sums: vec![],
            estimate: estimate.into(),
            overscan: estimate * 3.,
            viewport: [0., 0.],
            offset: 0.,
            follow: false,
            jump: None,
        };
        list.resize(count);
        list
    }
    pub fn overscan(mut self, pixels: f32) -> Self {
        self.overscan = pixels.max(0.);
        self
    }
    pub fn anchor_bottom(mut self) -> Self {
        self.follow = true;
        self.jump = Some(f32::MAX);
        self
    }
    pub fn resize(&mut self, count: usize) {
        let was_end = self.offset + self.viewport[1] >= self.total_height() - 1.;
        self.heights.resize(count, self.estimate);
        self.sums.clear();
        self.sums.push(0.);
        self.sums.extend_from_slice(&self.heights);
        for i in 1..=count {
            let j = i + i.isolate_lowest_one();
            if j <= count {
                self.sums[j] += self.sums[i];
            }
        }
        if self.follow && was_end {
            self.jump = Some(f32::MAX);
        }
    }
    pub fn invalidate(&mut self) {
        self.heights.fill(self.estimate);
        self.resize(self.heights.len());
    }
    pub fn scroll_to(&mut self, index: usize) {
        self.jump = Some(self.prefix(index));
    }
    pub fn total_height(&self) -> f32 {
        self.prefix(self.heights.len())
    }
    fn prefix(&self, count: usize) -> f32 {
        let mut i = count.min(self.heights.len());
        let mut sum = 0.;
        while i > 0 {
            sum += self.sums[i];
            i &= i - 1;
        }
        sum as f32
    }
    fn index(&self, y: f32) -> usize {
        let mut left = y.max(0.) as f64;
        let mut i = 0;
        let mut step = self.heights.len().next_power_of_two();
        while step > 0 {
            let j = i + step;
            if j < self.sums.len() && self.sums[j] <= left {
                left -= self.sums[j];
                i = j;
            }
            step >>= 1;
        }
        i
    }
    fn measure(&mut self, index: usize, height: f32) -> bool {
        if !height.is_finite() || height <= 0. || index >= self.heights.len() {
            return false;
        }
        let delta = f64::from(height) - self.heights[index];
        if delta.abs() < 0.01 {
            return false;
        }
        self.heights[index] += delta;
        let mut i = index + 1;
        while i < self.sums.len() {
            self.sums[i] += delta;
            i += i.isolate_lowest_one();
        }
        true
    }
    pub fn visible(&self) -> Range<usize> {
        let top = self
            .offset
            .min((self.total_height() - self.viewport[1]).max(0.));
        self.index(top - self.overscan)
            ..(self.index(top + self.viewport[1] + self.overscan) + 1).min(self.heights.len())
    }
    /// Observe the mounted scroll node after layout. Reconcile when this returns true.
    pub fn sync(&mut self, world: &mut World, root: Entity) -> bool {
        let Some(rect) = world.get::<UiLayoutResult>(root).map(|l| l.rect) else {
            return false;
        };
        let Some(offset) = world.get::<UiScroll>(root).map(|s| s.offset[1]) else {
            return false;
        };
        let previous = self.visible();
        let at_bottom = self.follow && offset + rect.height >= self.total_height() - 1.;
        let anchor = self.index(offset);
        let local = offset - self.prefix(anchor);
        let mut changed = self.viewport[0] != rect.width;
        if changed && self.viewport[0] > 0. {
            self.invalidate();
        }
        self.viewport = [rect.width, rect.height];
        if let Some(children) = world.get::<UiChildren>(root) {
            for &child in &children.0 {
                if let (Some(Row(index)), Some(layout)) =
                    (world.get::<Row>(child), world.get::<UiLayoutResult>(child))
                {
                    changed |= self.measure(*index, layout.rect.height);
                }
            }
        }
        let max = (self.total_height() - rect.height).max(0.);
        self.offset = self
            .jump
            .take()
            .unwrap_or_else(|| {
                if at_bottom {
                    max
                } else {
                    self.prefix(anchor) + local
                }
            })
            .clamp(0., max);
        if (offset - self.offset).abs() > 0.01
            && let Some(mut scroll) = world.get_mut::<UiScroll>(root)
        {
            scroll.offset[1] = self.offset;
        }
        changed || previous != self.visible()
    }
    pub fn view(&self, mut render: impl FnMut(usize) -> N) -> N {
        let range = self.visible();
        let mut children = vec![
            N::column([])
                .with_key("virtual-top")
                .with_height(Px(self.prefix(range.start))),
        ];
        for i in range.clone() {
            children.push(
                N::column([render(i)])
                    .with_key(format!("virtual-{i}"))
                    .with_component(Row(i))
                    .with_gap(0.)
                    .with_width(Fill(1.)),
            );
        }
        children.push(
            N::column([])
                .with_key("virtual-bottom")
                .with_height(Px((self.total_height() - self.prefix(range.end)).max(0.))),
        );
        N::scroll(children)
            .with_width(Fill(1.))
            .with_height(Fill(1.))
            .with_gap(0.)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn measured_overscan_preserves_first_visible_row() {
        let mut list = VirtualList::new(100, 20.).overscan(0.);
        let mut world = World::new();
        let layout = UiLayoutResult {
            window: Entity::PLACEHOLDER,
            rect: bbui_layout::Rect::new(0., 0., 320., 60.),
            clip: None,
            z: 0,
            content_size: [0.; 2],
            dpi_scale: 1.,
        };
        let row = world.spawn((Row(2), layout)).id();
        let root = world
            .spawn((
                layout,
                UiChildren(vec![row]),
                UiScroll {
                    offset: [0., 100.],
                    ..Default::default()
                },
            ))
            .id();
        assert!(list.sync(&mut world, root));
        assert_eq!(list.visible().start, 5);
        assert_eq!(world.get::<UiScroll>(root).unwrap().offset[1], 140.);
        assert!(!list.sync(&mut world, root));
        list.scroll_to(99);
        assert!(list.sync(&mut world, root));
        assert_eq!(list.visible().end, 100);
    }
    #[test]
    fn prefix_and_viewport_follow_changed_heights() {
        let mut list = VirtualList::new(100000, 20.).overscan(0.);
        list.viewport = [320., 100.];
        list.offset = 500.;
        assert_eq!(list.visible(), 25..31);
        list.measure(0, 60.);
        assert_eq!(list.visible(), 23..29);
        assert_eq!(list.total_height(), 2000040.);
        assert_eq!(list.view(|i| N::label(i.to_string())).children.len(), 8);
        list.resize(0);
        assert_eq!(list.visible(), 0..0);
    }
}
