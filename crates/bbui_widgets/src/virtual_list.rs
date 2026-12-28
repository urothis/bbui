//! Windowed arbitrary subtrees. The host keeps this state across reconciliations.
use crate::WidgetNode as N;
use bbui_core::{UiChildren, UiFocus, UiParent};
use bbui_layout::{
    UiLayoutResult,
    UiLength::{Fill, Px},
    UiScroll,
};
use bevy_ecs::prelude::*;
use std::ops::Range;

#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Row(pub usize);

/// Keyboard navigation may jump to an unmounted row before the next sync.
#[derive(Component)]
pub(crate) struct RevealRow(pub usize);

use crate::document::{CodeLine, CodePanel, SelectableText, SelectionScope};
use std::collections::HashMap;
use std::sync::Arc;
#[derive(Debug)]
pub(crate) struct RowKeys {
    ids: Vec<u64>,
    positions: HashMap<u64, usize>,
}
impl RowKeys {
    pub fn id(&self, i: usize) -> Option<u64> {
        self.ids.get(i).copied()
    }
    pub fn position(&self, id: u64) -> Option<usize> {
        self.positions.get(&id).copied()
    }
}
#[derive(Clone)]
enum Content {
    Automatic(Arc<dyn Fn(usize) -> N + Send + Sync>),
    Text(Arc<dyn Fn(usize) -> Vec<String> + Send + Sync>),
}

// Recreate only the requested rows on copy. No offscreen entities or layout.
#[derive(Component, Clone)]
#[component(summary_tick)]
pub(crate) struct RowSource {
    pub count: usize,
    pub keys: Option<Arc<RowKeys>>,
    content: Content,
    // Keys of mounted rows plus any offscreen selection endpoints.
    observed: HashMap<usize, String>,
}
impl std::fmt::Debug for RowSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RowSource")
            .field("count", &self.count)
            .finish_non_exhaustive()
    }
}
impl PartialEq for RowSource {
    fn eq(&self, rhs: &Self) -> bool {
        self.count == rhs.count
            && self.observed == rhs.observed
            && match (&self.keys, &rhs.keys) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
            && match (&self.content, &rhs.content) {
                (Content::Automatic(a), Content::Automatic(b)) => Arc::ptr_eq(a, b),
                (Content::Text(a), Content::Text(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

fn prepare(node: &mut N) {
    if node.component::<SelectionScope>().is_some()
        || node.component::<CodePanel>().is_some()
        || !node.enabled
        || node.hit_test_exclude
    {
        return;
    }
    match &node.spec {
        crate::WidgetSpec::Label { text, .. }
            if !text.is_empty() && node.component::<SelectableText>().is_none() =>
        {
            *node = crate::document::selectable_label(node.clone());
        }
        crate::WidgetSpec::Container { .. } => {
            for child in &mut node.children {
                prepare(child)
            }
        }
        _ => {}
    }
}
impl RowSource {
    pub fn key_at(&self, i: usize) -> Option<String> {
        if i >= self.count {
            return None;
        }
        if let Some(key) = self.observed.get(&i) {
            return Some(key.clone());
        }
        match &self.content {
            Content::Automatic(render) => render(i).key,
            Content::Text(_) => None,
        }
    }
    pub fn locate(&self, key: &str, old: usize) -> Option<usize> {
        if self.observed.get(&old).is_some_and(|k| k == key) {
            return Some(old);
        }
        if let Some((&i, _)) = self.observed.iter().find(|(_, k)| k.as_str() == key) {
            return Some(i);
        }
        if let Content::Automatic(render) = &self.content {
            if old < self.count && render(old).key.as_deref() == Some(key) {
                return Some(old);
            }
            return (0..self.count).find(|&i| render(i).key.as_deref() == Some(key));
        }
        None
    }

    pub fn fragments(&self, row: usize) -> Vec<(String, usize)> {
        if row >= self.count {
            return Vec::new();
        }
        let render = match &self.content {
            Content::Text(text) => {
                return text(row)
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .map(|s| (s, 1))
                    .collect();
            }
            Content::Automatic(render) => render,
        };
        let mut node = render(row);
        prepare(&mut node);
        let mut fragments = Vec::new();
        let mut stack = vec![&node];

        let mut previous = None;
        let mut group = 0;
        while let Some(n) = stack.pop() {
            if n.component::<SelectionScope>().is_some() {
                continue;
            }
            if n.component::<CodePanel>().is_some() {
                group += 1;
            }
            if n.component::<SelectableText>().is_some()
                && let crate::WidgetSpec::Label { text, .. } = &n.spec
            {
                let line = n.component::<CodeLine>().map(|c| (group, c.0));
                let breaks = match (previous, line) {
                    (Some((g, i)), Some((h, j))) if g == h && j >= i => j - i,
                    _ => 1,
                };
                fragments.push((text.clone(), breaks));
                previous = line;
            } else {
                stack.extend(n.children.iter().rev());
            }
        }
        fragments
    }
    pub fn copy(&self, start: (usize, usize, usize), end: (usize, usize, usize)) -> String {
        let mut result = String::new();
        for row in start.0..end.0.saturating_add(1).min(self.count) {
            for (index, (text, breaks)) in self.fragments(row).into_iter().enumerate() {
                let key = (row, index);
                if key < (start.0, start.1) || key > (end.0, end.1) {
                    continue;
                }
                let a = if key == (start.0, start.1) {
                    start.2
                } else {
                    0
                };
                let b = if key == (end.0, end.1) {
                    end.2.min(text.len())
                } else {
                    text.len()
                };
                if let Some(slice) = text.get(a..b).filter(|s| !s.is_empty()) {
                    if !result.is_empty() {
                        result.extend(std::iter::repeat_n('\n', breaks));
                    }
                    result.push_str(slice);
                }
            }
        }
        result
    }
}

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
    jump: Option<usize>,
    focused: Option<usize>,
    focused_key: Option<String>,
    tracked: Vec<(usize, String)>,
    keys: Option<Arc<RowKeys>>,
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
            focused: None,
            focused_key: None,
            tracked: Vec::new(),
            keys: None,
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
        self.jump = Some(usize::MAX);
        self
    }
    /// Replace the row order with unique stable IDs. Preserve measured heights,
    /// focused rows and selection across insertions and moves.
    pub fn set_keys(&mut self, ids: Vec<u64>) {
        let positions: HashMap<_, _> = ids
            .iter()
            .copied()
            .enumerate()
            .map(|(i, id)| (id, i))
            .collect();
        assert_eq!(positions.len(), ids.len(), "virtual row IDs must be unique");
        let old = self.keys.take();
        self.focused = self
            .focused
            .and_then(|i| positions.get(&old.as_ref()?.id(i)?).copied());
        let heights = ids
            .iter()
            .map(|&id| {
                old.as_ref()
                    .and_then(|k| k.position(id))
                    .and_then(|i| self.heights.get(i))
                    .copied()
                    .unwrap_or(self.estimate)
            })
            .collect();
        let was_end = self.offset + self.viewport[1] >= self.total_height() - 1.;
        self.heights = heights;
        self.rebuild_sums(was_end);
        self.keys = Some(Arc::new(RowKeys { ids, positions }));
    }
    pub fn resize(&mut self, count: usize) {
        if self.heights.len() != count {
            self.keys = None;
            self.focused = self.focused.filter(|&i| i < count);
        }
        let was_end = self.offset + self.viewport[1] >= self.total_height() - 1.;
        self.heights.resize(count, self.estimate);
        self.rebuild_sums(was_end);
    }
    fn rebuild_sums(&mut self, was_end: bool) {
        let count = self.heights.len();
        self.sums.clear();
        self.sums.push(0.);
        self.sums.extend_from_slice(&self.heights);
        for i in 1..=count {
            let j = i + i.isolate_lowest_one();
            if j <= count {
                self.sums[j] += self.sums[i];
            }
        }
        if self.follow && was_end && self.jump.is_none() {
            self.jump = Some(usize::MAX);
        }
    }
    pub fn invalidate(&mut self) {
        self.heights.fill(self.estimate);
        self.resize(self.heights.len());
    }
    pub fn scroll_to(&mut self, index: usize) {
        self.jump = Some(index);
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
        if let Some(RevealRow(i)) = world.entity_mut(root).take::<RevealRow>() {
            self.scroll_to(i);
        }
        let prior_keys = world.get::<RowSource>(root).and_then(|s| s.keys.clone());
        let next_keys = self.keys.clone();
        let remap = |i: usize| match (&prior_keys, &next_keys) {
            (Some(old), Some(new)) => new.position(old.id(i)?),
            (None, None) => Some(i),
            _ => None,
        };
        // Preserve one offscreen keyed subtree, even when the focused control is nested.
        let focused = world
            .get_resource::<UiFocus>()
            .and_then(|focus| {
                focus
                    .state(world.get::<UiLayoutResult>(root)?.window)?
                    .focused
            })
            .and_then(|mut node| {
                for _ in 0..world.entities().len() {
                    let parent = world.get::<UiParent>(node)?.0;
                    if parent == root {
                        return remap(world.get::<Row>(node)?.0);
                    }
                    node = parent;
                }
                None
            })
            .filter(|&i| i < self.heights.len());
        self.focused_key =
            focused.and_then(|i| world.get::<RowSource>(root)?.observed.get(&i).cloned());
        self.tracked = crate::actions::selection::tracked_rows(world, root);
        let old_focus = std::mem::replace(&mut self.focused, focused);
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
                    && let Some(i) = remap(*index)
                {
                    changed |= self.measure(i, layout.rect.height);
                }
            }
        }
        let max = (self.total_height() - rect.height).max(0.);
        self.offset = self
            .jump
            .take()
            .map(|i| self.prefix(i))
            .unwrap_or_else(|| {
                if at_bottom {
                    max
                } else {
                    self.prefix(anchor)
                        + local.min(self.heights.get(anchor).copied().unwrap_or_default() as f32)
                }
            })
            .clamp(0., max);
        if (offset - self.offset).abs() > 0.01
            && let Some(mut scroll) = world.get_mut::<UiScroll>(root)
        {
            scroll.offset[1] = self.offset;
        }
        changed
            || match (&prior_keys, &self.keys) {
                (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                (None, None) => false,
                _ => true,
            }
            || previous != self.visible()
            || old_focus.is_some_and(|i| Some(i) != focused && !previous.contains(&i))
    }
    /// Render rows on demand. The callback must be repeatable, including for
    /// unmounted rows requested by Copy. Capture owned data or an Arc.
    pub fn view(&self, render: impl Fn(usize) -> N + Send + Sync + 'static) -> N {
        let render = Arc::new(render);
        self.build(|i| render(i), Content::Automatic(render.clone()))
    }
    /// Supply selectable label strings in display order, excluding controls.
    /// Only the text provider is retained. The visual builder may borrow local state.
    pub fn view_with_text(
        &self,
        render: impl FnMut(usize) -> N,
        text: impl Fn(usize) -> Vec<String> + Send + Sync + 'static,
    ) -> N {
        self.build(render, Content::Text(Arc::new(text)))
    }
    fn build(&self, mut render: impl FnMut(usize) -> N, content: Content) -> N {
        let mut source = RowSource {
            count: self.heights.len(),
            keys: self.keys.clone(),
            content,
            observed: HashMap::new(),
        };
        let range = self.visible();
        // Borrowing builders are not retained, so resolve tracked identities
        // here. Cache visible nodes to avoid constructing them twice.
        let mut nodes: HashMap<_, _> = range.clone().map(|i| (i, render(i))).collect();
        for (&i, node) in &nodes {
            if let Some(key) = &node.key {
                source.observed.insert(i, key.clone());
            }
        }
        let mut focused = self.focused;
        let focus = self.focused.zip(self.focused_key.as_ref());
        for (old, key) in focus
            .into_iter()
            .chain(self.tracked.iter().map(|(i, k)| (*i, k)))
        {
            let visible = source
                .observed
                .iter()
                .find_map(|(&i, k)| (k == key).then_some(i));
            let found = visible.or_else(|| {
                std::iter::once(old)
                    .chain(0..source.count)
                    .filter(|&i| i < source.count && !range.contains(&i))
                    .find(|&i| {
                        let node = render(i);
                        if node.key.as_ref() != Some(key) {
                            return false;
                        }
                        if self.focused_key.as_ref() == Some(key) {
                            nodes.insert(i, node);
                        }
                        true
                    })
            });
            if let Some(i) = found {
                source.observed.insert(i, key.clone());
            }
            if self.focused_key.as_ref() == Some(key) {
                focused = found;
            }
        }
        let extra = focused.filter(|&i| i < self.heights.len() && !range.contains(&i));
        let mut indices: Vec<_> = range.collect();
        if let Some(i) = extra {
            indices.push(i);
            indices.sort_unstable();
        }
        let mut children = Vec::with_capacity(indices.len() + 3);
        let mut cursor = 0;
        let spacer = |key: &str, h: f32| N::column([]).with_key(key).with_height(Px(h.max(0.)));
        for i in indices {
            if children.is_empty() || i > cursor {
                children.push(spacer(
                    if children.is_empty() {
                        "virtual-top"
                    } else {
                        "virtual-gap"
                    },
                    self.prefix(i) - self.prefix(cursor),
                ));
            }
            let mut node = nodes.remove(&i).unwrap_or_else(|| render(i));
            prepare(&mut node);
            let identity = if let Some(key) = &node.key {
                source.observed.insert(i, key.clone());
                format!("virtual-key-{key}")
            } else {
                self.keys
                    .as_ref()
                    .and_then(|k| k.id(i))
                    .map_or_else(|| format!("virtual-{i}"), |id| format!("virtual-id-{id}"))
            };
            children.push(
                N::column([node])
                    .with_key(identity)
                    .with_component(Row(i))
                    .with_component(bbui_core::UiRetainFocus)
                    .with_gap(0.)
                    .with_width(Fill(1.)),
            );
            cursor = i + 1;
        }
        children.push(spacer(
            "virtual-bottom",
            self.total_height() - self.prefix(cursor),
        ));
        N::scroll(children)
            .with_component(SelectionScope)
            .with_component(source)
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
                UiScroll { offset: [0., 100.] },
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
    fn explicit_jump_wins_over_bottom_follow_during_reflow() {
        let mut list = VirtualList::new(10000, 20.).anchor_bottom().overscan(0.);
        let mut world = World::new();
        let root = world
            .spawn((
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: bbui_layout::Rect::new(0., 0., 320., 60.),
                    clip: None,
                    z: 0,
                    content_size: [0.; 2],
                    dpi_scale: 1.,
                },
                UiScroll::default(),
            ))
            .id();
        list.sync(&mut world, root);
        assert_eq!(list.visible().end, 10000);
        list.resize(11000);
        list.sync(&mut world, root);
        assert_eq!(list.visible().end, 11000);
        list.scroll_to(420);
        world.get_mut::<UiLayoutResult>(root).unwrap().rect.width = 210.;
        list.sync(&mut world, root);
        assert_eq!(list.visible().start, 420);
        list.resize(12000);
        list.sync(&mut world, root);
        assert_eq!(list.visible().start, 420);
    }
    #[test]
    fn million_rows_keep_bounded_mounts_and_stable_prefixes() {
        let mut list = VirtualList::new(1_000_000, 12.).overscan(80.);
        list.viewport = [800., 400.];
        for i in (0..1_000_000).step_by(997) {
            list.measure(i, 36.);
            list.offset = list.prefix(i);
            assert_eq!(list.index(list.offset), i);
            assert!(list.visible().len() < 52);
        }
        assert_eq!(list.total_height(), 12_000_000. + 24. * 1004.);
        list.resize(20);
        assert!(list.visible().end <= 20);
    }
    #[test]
    fn copy_reconstructs_only_requested_rows_and_preserves_unicode() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let list = VirtualList::new(100_000, 20.);
        let view = list.view(move |i| {
            counter.fetch_add(1, Ordering::Relaxed);
            N::column([
                N::label(format!("{i} café")),
                N::button("Skip"),
                N::text_field("Editor", "private"),
                N::wrapped_label("βeta"),
            ])
        });
        let source = view.component::<RowSource>().unwrap();
        calls.store(0, Ordering::Relaxed);
        assert_eq!(
            source.copy((90000, 0, 6), (90002, 1, 2)),
            "café\nβeta\n90001 café\nβeta\n90002 café\nβ"
        );
        assert_eq!(calls.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn virtual_code_copy_excludes_gutters_and_nested_lists() {
        let view = VirtualList::new(2, 30.).view(|_| {
            N::column([
                crate::document::Markdown::new("Title\n\n```rust\nfirst\n\nlast\n```").view(450.),
                VirtualList::new(1, 30.).view(|_| N::label("another selection")),
            ])
        });
        let source = view.component::<RowSource>().unwrap();
        assert_eq!(
            source.copy((0, 0, 0), (1, usize::MAX, usize::MAX)),
            "Title\nfirst\n\nlast\nTitle\nfirst\n\nlast"
        );
    }

    #[test]
    fn retained_editor_survives_a_long_jump_and_is_released_on_blur() {
        use crate::WidgetTree;
        let mut world = World::new();
        world.init_resource::<UiFocus>();
        let window = world.spawn_empty().id();
        let mut list = VirtualList::new(100_000, 28.);
        let tree = |list: &VirtualList| {
            WidgetTree::new(list.view(|i| N::text_field("Row", i.to_string())))
        };
        let root = tree(&list).spawn(&mut world, None).unwrap();
        world.entity_mut(root).insert(UiLayoutResult {
            window,
            rect: bbui_layout::Rect::new(0., 0., 400., 240.),
            z: 0,
            clip: None,
            content_size: [400., 2_800_000.],
            dpi_scale: 1.,
        });
        let row = world.get::<UiChildren>(root).unwrap().0[1];
        let editor = world.get::<UiChildren>(row).unwrap().0[0];
        world.resource_mut::<UiFocus>().state_mut(window).focused = Some(editor);
        list.scroll_to(95_000);
        assert!(list.sync(&mut world, root));
        tree(&list).reconcile(&mut world, root).unwrap();
        assert!(world.get::<crate::TextField>(editor).is_some());
        assert!(world.get::<UiChildren>(root).unwrap().0.len() < 25);
        world.resource_mut::<UiFocus>().state_mut(window).focused = None;
        assert!(list.sync(&mut world, root));
        tree(&list).reconcile(&mut world, root).unwrap();
        assert!(world.get_entity(editor).is_err());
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
