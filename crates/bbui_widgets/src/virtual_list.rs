//! Windowed subtrees. WidgetPlugin measures and reconciles mounted lists automatically.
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
#[derive(Component, Debug, Clone)]
pub(crate) enum RevealRow {
    Index(usize),
    Key(String),
}
impl RevealRow {
    pub fn new(index: usize, key: Option<String>) -> Self {
        key.map_or(Self::Index(index), Self::Key)
    }
    fn resolve(&self, keys: Option<&RowKeys>) -> Option<usize> {
        match self {
            Self::Index(i) => Some(*i),
            Self::Key(key) => keys?.position(key),
        }
    }
}

use crate::document::{CodeLine, CodePanel, SelectableText, SelectionScope};
use std::sync::Arc;
mod order;
use order::RowKeys;
mod keyed;
pub use keyed::{KeyedList, ListItems};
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
    keys: Option<Arc<RowKeys>>,
    content: Content,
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
        self.keys.as_ref()?.key(i).map(str::to_owned)
    }
    pub fn locate(&self, key: &str) -> Option<usize> {
        self.keys.as_ref()?.position(key)
    }
    pub fn positional(&self) -> bool {
        self.keys.is_none()
    }
    pub fn document_at(&self, row: usize, leaf: usize) -> Option<bbui_text::TextDocument> {
        if matches!(self.content, Content::Text(_)) {
            return None;
        }
        self.parts(row).into_iter().nth(leaf)?.2
    }
    pub fn fragments(&self, row: usize) -> Vec<(String, usize)> {
        self.parts(row)
            .into_iter()
            .map(|(text, breaks, _)| (text, breaks))
            .collect()
    }
    fn parts(&self, row: usize) -> Vec<(String, usize, Option<bbui_text::TextDocument>)> {
        if row >= self.count {
            return Vec::new();
        }
        let render = match &self.content {
            Content::Text(text) => {
                return text(row)
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .map(|s| (s, 1, None))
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
                fragments.push((
                    text.clone(),
                    breaks,
                    n.component::<bbui_text::TextDocument>().cloned(),
                ));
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
struct Layout {
    heights: Vec<f64>,
    sums: Vec<f64>,
    estimate: f64,
    overscan: f32,
    viewport: [f32; 2],
    offset: f32,
    follow: bool,
    jump: Option<RevealRow>,
    dirty: bool,
    focused: Option<usize>,
    pending_offset: Option<f32>,
    keys: Option<Arc<RowKeys>>,
}
impl Layout {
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
            dirty: true,
            focused: None,
            pending_offset: None,
            keys: None,
        };
        list.resize(count);
        list
    }
    fn len(&self) -> usize {
        self.keys.as_ref().map_or(self.heights.len(), |k| k.len())
    }
    fn height(&self, i: usize) -> f64 {
        self.keys.as_ref().map_or_else(
            || self.heights.get(i).copied().unwrap_or_default(),
            |k| k.row_height(i),
        )
    }
    pub fn resize(&mut self, count: usize) {
        if self.len() != count {
            self.keys = None;
            self.focused = self.focused.filter(|&i| i < count);
        }
        let was_end = self.offset + self.viewport[1] >= self.total_height() - 1.;
        self.heights.resize(count, self.estimate);
        self.rebuild_sums(was_end);
    }
    fn rebuild_sums(&mut self, was_end: bool) {
        let count = self.len();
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
            self.jump = Some(RevealRow::Index(usize::MAX));
        }
    }
    pub fn invalidate(&mut self) {
        if let Some(keys) = &mut self.keys {
            Arc::make_mut(keys).invalidate();
            return;
        }
        self.heights.fill(self.estimate);
        self.resize(self.len());
    }
    pub fn scroll_to(&mut self, index: usize) {
        self.jump = Some(RevealRow::new(
            index,
            self.keys
                .as_ref()
                .and_then(|k| k.key(index))
                .map(str::to_owned),
        ));
    }
    pub fn total_height(&self) -> f32 {
        self.prefix(self.len())
    }
    fn prefix(&self, count: usize) -> f32 {
        if let Some(keys) = &self.keys {
            return keys.prefix(count);
        }
        let mut i = count.min(self.len());
        let mut sum = 0.;
        while i > 0 {
            sum += self.sums[i];
            i &= i - 1;
        }
        sum as f32
    }
    fn index(&self, y: f32) -> usize {
        let mut left = y.max(0.) as f64;
        if let Some(keys) = &self.keys {
            return keys.index(left);
        }
        let mut i = 0;
        let mut step = self.len().next_power_of_two();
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
        if !height.is_finite() || height <= 0. || index >= self.len() {
            return false;
        }
        let delta = f64::from(height) - self.height(index);
        if delta.abs() < 0.01 {
            return false;
        }
        if let Some(keys) = &mut self.keys {
            Arc::make_mut(keys).measure(index, height.into());
            return true;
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
            ..(self.index(top + self.viewport[1] + self.overscan) + 1).min(self.len())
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
        if let Some(target) = world.entity_mut(root).take::<RevealRow>() {
            self.jump = Some(target);
        }
        let prior_keys = world.get::<RowSource>(root).and_then(|s| s.keys.clone());
        let next_keys = self.keys.clone();
        let remap = |i: usize| match (&prior_keys, &next_keys) {
            (Some(old), Some(new)) => new.position(old.key(i)?),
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
                // Document endpoints can outlive labels. Editors still need a mounted subtree.
                if world.get::<bbui_text::TextDocument>(node).is_some() {
                    return None;
                }
                for _ in 0..world.entities().len() {
                    let parent = world.get::<UiParent>(node)?.0;
                    if parent == root {
                        return remap(world.get::<Row>(node)?.0);
                    }
                    node = parent;
                }
                None
            })
            .filter(|&i| i < self.len());
        let old_focus = std::mem::replace(&mut self.focused, focused);
        let target = self.pending_offset.take().unwrap_or(offset);
        let at_bottom = self.follow && target + rect.height >= self.total_height() - 1.;
        let anchor = self.index(target);
        let local = target - self.prefix(anchor);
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
            .and_then(|target| target.resolve(self.keys.as_deref()))
            .map(|i| self.prefix(i))
            .unwrap_or_else(|| {
                if at_bottom {
                    max
                } else {
                    self.prefix(anchor) + local.min(self.height(anchor) as f32)
                }
            })
            .clamp(0., max);
        if (offset - self.offset).abs() > 0.01
            && let Some(mut scroll) = world.get_mut::<UiScroll>(root)
        {
            scroll.offset[1] = self.offset;
        }
        std::mem::take(&mut self.dirty)
            || changed
            || match (&prior_keys, &self.keys) {
                (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                (None, None) => false,
                _ => true,
            }
            || previous != self.visible()
            || old_focus.is_some_and(|i| Some(i) != focused && !previous.contains(&i))
    }
    fn plan(&self, content: Content) -> N {
        let source = RowSource {
            count: self.len(),
            keys: self.keys.clone(),
            content,
        };
        let range = self.visible();
        let extra = self
            .focused
            .filter(|&i| i < self.len() && !range.contains(&i));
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

            let identity = source.key_at(i).map_or_else(
                || format!("virtual-{i}"),
                |key| format!("virtual-key-{key}"),
            );
            children.push(
                N::column([])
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
            .with_component(bbui_core::UiFocusable)
            .with_component(bbui_core::UiTabIndex(-1))
            .with_component(source)
            .with_width(Fill(1.))
            .with_height(Fill(1.))
            .with_gap(0.)
    }
}

use std::sync::{Mutex, MutexGuard};
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Persistent list handle. Keep one handle per independently scrolling viewport.
#[derive(Clone, Debug)]
pub struct VirtualList(Arc<Mutex<Layout>>);
type Render = Arc<dyn Fn(usize) -> N + Send + Sync>;
type Factory = Arc<dyn Fn(&Layout) -> (Render, Content) + Send + Sync>;
#[derive(Component, Clone)]
struct Binding(VirtualList, Factory);
impl std::fmt::Debug for Binding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VirtualList")
    }
}
impl PartialEq for Binding {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0.0, &other.0.0) && Arc::ptr_eq(&self.1, &other.1)
    }
}
impl Binding {
    fn build(&self) -> N {
        // Never invoke application row builders under the layout lock.
        let (mut plan, render) = {
            let layout = self.0.state();
            let (render, content) = (self.1)(&layout);
            (layout.plan(content), render)
        };
        for wrapper in &mut plan.children {
            if let Some(Row(i)) = wrapper.component::<Row>() {
                let mut node = render(*i);
                prepare(&mut node);
                wrapper.children.push(node);
            }
        }
        plan.with_component(self.clone())
    }
}
impl VirtualList {
    fn state(&self) -> MutexGuard<'_, Layout> {
        lock(&self.0)
    }
    pub fn new(count: usize, estimate: f32) -> Self {
        Self(Arc::new(Mutex::new(Layout::new(count, estimate))))
    }
    /// Declare record identity once with ListItems::with_key.
    pub fn items<T>(items: impl IntoIterator<Item = T>, estimate: f32) -> ListItems<T> {
        ListItems {
            items: items.into_iter().collect(),
            estimate,
        }
    }

    pub fn overscan(self, pixels: f32) -> Self {
        self.state().overscan = pixels.max(0.);
        self
    }
    pub fn anchor_bottom(self) -> Self {
        let mut s = self.state();
        s.follow = true;
        s.scroll_to(usize::MAX);
        drop(s);
        self
    }
    pub fn resize(&mut self, count: usize) {
        let mut s = self.state();
        s.resize(count);
        s.dirty = true;
    }
    pub fn invalidate(&mut self) {
        let mut s = self.state();
        s.invalidate();
        s.dirty = true;
    }
    pub fn scroll_to(&mut self, index: usize) {
        self.state().scroll_to(index)
    }
    pub fn visible(&self) -> Range<usize> {
        self.state().visible()
    }
    pub fn total_height(&self) -> f32 {
        self.state().total_height()
    }
    /// Only needed in bare ECS worlds without WidgetPlugin.
    pub fn sync(&mut self, world: &mut World, root: Entity) -> bool {
        self.state().sync(world, root)
    }
    fn bind(&self, factory: Factory) -> N {
        Binding(self.clone(), factory).build()
    }
    pub fn view(&self, render: impl Fn(usize) -> N + Send + Sync + 'static) -> N {
        let render: Render = Arc::new(render);
        self.bind(Arc::new(move |_| {
            (render.clone(), Content::Automatic(render.clone()))
        }))
    }
    pub fn view_with_text(
        &self,
        render: impl Fn(usize) -> N + Send + Sync + 'static,
        text: impl Fn(usize) -> Vec<String> + Send + Sync + 'static,
    ) -> N {
        let render: Render = Arc::new(render);
        let content = Content::Text(Arc::new(text));
        self.bind(Arc::new(move |_| (render.clone(), content.clone())))
    }
}
pub(crate) fn sync_lists(world: &mut World) {
    let roots: Vec<_> = world
        .query_filtered::<Entity, With<Binding>>()
        .iter(world)
        .collect();
    for root in roots {
        let Some(binding) = world.get::<Binding>(root).cloned() else {
            continue;
        };
        if !binding.0.state().sync(world, root) {
            continue;
        }
        let plan = binding.build();
        if let Err(error) = crate::declarative::refresh_rows(world, root, &plan) {
            eprintln!("BBUI virtual row reconciliation failed {error:?}");
            continue;
        }
        // Keep the cached declaration in step with the live source. Otherwise
        // WidgetProps retains removed records until the next host redraw.
        if let Some(source) = plan
            .attachments
            .iter()
            .find(|a| a.get::<RowSource>().is_some())
        {
            if let Some(mut props) = world.get_mut::<crate::declarative::WidgetProps>(root)
                && let Some(slot) = props
                    .attachments
                    .iter_mut()
                    .find(|a| a.get::<RowSource>().is_some())
            {
                *slot = source.clone();
            }
            if let Some(rows) = source.get::<RowSource>() {
                world.entity_mut(root).insert(rows.clone());
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_refresh_releases_snapshots_and_skips_idle_builds() {
        use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
        let mut world = World::new();
        let mut list = VirtualList::items(0..100, 20.).with_key(|id| *id);
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let record = Arc::downgrade(&list.get(0).unwrap());
        let root = crate::WidgetTree::new(list.view(move |id| {
            counter.fetch_add(1, Relaxed);
            N::label(id.to_string())
        }))
        .spawn(&mut world, None)
        .unwrap();
        world.entity_mut(root).insert(UiLayoutResult {
            window: root,
            rect: bbui_layout::Rect::new(0., 0., 320., 80.),
            clip: None,
            z: 0,
            content_size: [320., 2000.],
            dpi_scale: 1.,
        });
        sync_lists(&mut world);
        list.remove(0);
        sync_lists(&mut world);
        assert!(record.upgrade().is_none());
        let before = calls.load(Relaxed);
        for _ in 0..100 {
            sync_lists(&mut world);
        }
        assert_eq!(calls.load(Relaxed), before);
    }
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
        list.state().viewport = [800., 400.];
        for i in (0..1_000_000).step_by(997) {
            list.state().measure(i, 36.);
            let y = list.state().prefix(i);
            list.state().offset = y;
            assert_eq!(list.state().index(y), i);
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
        list.state().viewport = [320., 100.];
        list.state().offset = 500.;
        assert_eq!(list.visible(), 25..31);
        list.state().measure(0, 60.);
        assert_eq!(list.visible(), 23..29);
        assert_eq!(list.total_height(), 2000040.);
        assert_eq!(list.view(|i| N::label(i.to_string())).children.len(), 8);
        list.resize(0);
        assert_eq!(list.visible(), 0..0);
    }
}
