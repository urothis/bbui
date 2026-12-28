//! Windowed subtrees. WidgetPlugin measures and reconciles mounted lists automatically.
use crate::WidgetNode as N;
use bbui_core::{UiChildren, UiFocus, UiParent};
use bbui_layout::{
    UiLayoutResult,
    UiLength::{Fill, Px},
    UiScroll, UiScrollWindow,
};
use bevy_ecs::prelude::*;
use std::ops::Range;

#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Row(pub usize);

/// Keyboard navigation may jump to an unmounted row before the next sync.
#[derive(Component, Debug, Clone)]
pub(crate) enum RevealRow {
    End,
    Key(String),
}
impl RevealRow {
    pub fn new(key: Option<String>) -> Self {
        key.map_or(Self::End, Self::Key)
    }
    fn resolve(&self, keys: &RowKeys) -> Option<usize> {
        match self {
            Self::End => Some(usize::MAX),
            Self::Key(key) => keys.position(key),
        }
    }
}

use crate::document::{CodeLine, CodePanel, SelectableText, SelectionScope};
use std::sync::Arc;
mod order;
mod pages;
use order::RowKeys;
mod keyed;
pub use keyed::{ListItems, VirtualList};
// Recreate only the requested rows on copy. No offscreen entities or layout.
#[derive(Component, Clone)]
#[component(summary_tick)]
pub(crate) struct RowSource {
    pub count: usize,
    keys: Arc<RowKeys>,
    render: Render,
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
            && Arc::ptr_eq(&self.keys, &rhs.keys)
            && Arc::ptr_eq(&self.render, &rhs.render)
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
type RowDocument = (bbui_text::TextDocument, Option<crate::document::SourceMap>);
impl RowSource {
    pub fn key_at(&self, i: usize) -> Option<String> {
        self.keys.key(i).map(|v| v.into_owned())
    }
    pub fn locate(&self, key: &str) -> Option<usize> {
        self.keys.position(key)
    }
    pub fn document_at(&self, row: usize, leaf: usize) -> Option<RowDocument> {
        self.documents(row).into_iter().nth(leaf)
    }
    pub fn documents(&self, row: usize) -> Vec<RowDocument> {
        self.parts(row).into_iter().map(|(_, _, d)| d).collect()
    }
    // A loading row is distinct from a loaded row without selectable content.
    pub fn fragments(&self, row: usize) -> Option<Vec<(String, usize)>> {
        if row >= self.count {
            return None;
        }
        Some(
            Self::node_parts((self.render)(row)?)
                .into_iter()
                .map(|(text, breaks, _)| (text, breaks))
                .collect(),
        )
    }
    fn parts(&self, row: usize) -> Vec<(String, usize, RowDocument)> {
        if row >= self.count {
            return Vec::new();
        }
        let Some(node) = (self.render)(row) else {
            return Vec::new();
        };
        Self::node_parts(node)
    }
    fn node_parts(mut node: N) -> Vec<(String, usize, RowDocument)> {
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
                && let Some(document) = n.component::<bbui_text::TextDocument>()
            {
                let line = n.component::<CodeLine>().map(|c| (group, c.0));
                let breaks = match (previous, line) {
                    (Some((g, i)), Some((h, j))) if g == h && j >= i => j - i,
                    _ => 1,
                };
                fragments.push((
                    document.text(),
                    breaks,
                    (
                        document.clone(),
                        n.component::<crate::document::SourceMap>().cloned(),
                    ),
                ));
                previous = line;
            } else {
                stack.extend(n.children.iter().rev());
            }
        }
        fragments
    }
    #[cfg(test)]
    pub fn copy(&self, start: (usize, usize, usize), end: (usize, usize, usize)) -> String {
        let mut result = String::new();
        let mut cursor = start.0;
        while !self.copy_chunk(start, end, &mut cursor, &mut result) {}
        result
    }
    pub fn copy_chunk(
        &self,
        start: (usize, usize, usize),
        end: (usize, usize, usize),
        cursor: &mut usize,
        result: &mut String,
    ) -> bool {
        let limit = end.0.saturating_add(1).min(self.count);
        let initial = result.len();
        let begin = web_time::Instant::now();
        for row in *cursor..cursor.saturating_add(512).min(limit) {
            let Some(node) = (self.render)(row) else {
                return false;
            };
            for (index, (text, breaks, _)) in Self::node_parts(node).into_iter().enumerate() {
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
            *cursor = row + 1;
            if result.len() - initial >= 65536
                || begin.elapsed() >= std::time::Duration::from_millis(2)
            {
                break;
            }
        }
        *cursor >= limit
    }
}

#[derive(Debug)]
struct Layout {
    estimate: f64,
    overscan: f32,
    viewport: [f32; 2],
    origin: f64,
    offset: f64,
    follow: bool,
    jump: Option<RevealRow>,
    dirty: bool,
    focused: Option<usize>,
    pending_offset: Option<f64>,
    keys: Arc<RowKeys>,
}
impl Layout {
    fn new(estimate: f32) -> Self {
        let estimate = if estimate.is_finite() {
            estimate.max(1.)
        } else {
            32.
        };
        Self {
            estimate: estimate.into(),
            overscan: estimate * 3.,
            viewport: [0., 0.],
            origin: 0.,
            offset: 0.,
            follow: false,
            jump: None,
            dirty: true,
            focused: None,
            pending_offset: None,
            keys: Arc::new(RowKeys::new(estimate.into())),
        }
    }
    fn len(&self) -> usize {
        self.keys.len()
    }
    fn height(&self, i: usize) -> f64 {
        self.keys.row_height(i)
    }
    fn invalidate(&mut self) {
        Arc::make_mut(&mut self.keys).invalidate();
    }
    pub fn scroll_to(&mut self, index: usize) {
        self.jump = Some(RevealRow::new(self.keys.key(index).map(|v| v.into_owned())));
    }
    pub fn total_height(&self) -> f64 {
        self.prefix(self.len())
    }
    fn prefix(&self, count: usize) -> f64 {
        self.keys.prefix(count.min(self.len()))
    }
    fn index(&self, y: f64) -> usize {
        self.keys.index(y.max(0.))
    }
    fn measure(&mut self, index: usize, height: f32) -> bool {
        if !height.is_finite() || height <= 0. || index >= self.len() {
            return false;
        }
        let delta = f64::from(height) - self.height(index);
        if delta.abs() < 0.01 {
            return false;
        }
        Arc::make_mut(&mut self.keys).measure(index, height.into());
        true
    }
    pub fn visible(&self) -> Range<usize> {
        let top = self
            .offset
            .min((self.total_height() - f64::from(self.viewport[1])).max(0.));
        self.index(top - f64::from(self.overscan))
            ..(self.index(top + f64::from(self.viewport[1]) + f64::from(self.overscan)) + 1)
                .min(self.len())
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
        let prior_keys = world.get::<RowSource>(root).map(|s| s.keys.clone());
        let next_keys = self.keys.clone();
        let remap = |i| match &prior_keys {
            Some(old) => next_keys.position(&old.key(i)?),
            None => Some(i),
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
                if world.get::<crate::document::Projection>(node).is_some() {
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
        let target = self
            .pending_offset
            .take()
            .or_else(|| world.get::<UiScrollWindow>(root)?.pending)
            .unwrap_or(self.origin + f64::from(offset));
        let at_bottom = self.follow && target + f64::from(rect.height) >= self.total_height() - 1.;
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
        let max = (self.total_height() - f64::from(rect.height)).max(0.);
        self.offset = self
            .jump
            .take()
            .and_then(|target| target.resolve(&self.keys))
            .map(|i| self.prefix(i))
            .unwrap_or_else(|| {
                if at_bottom {
                    max
                } else {
                    self.prefix(anchor) + local.min(self.height(anchor))
                }
            })
            .clamp(0., max);
        // Keep layout and wheel deltas in a small local coordinate system.
        let local = self.offset - self.origin;
        if local > 32768. || (self.origin > 0. && local < 4096.) {
            self.origin = (self.offset - 16384.).max(0.);
            changed = true;
        }
        let window = UiScrollWindow {
            origin: self.origin,
            maximum: max,
            pending: None,
        };
        if world.get::<UiScrollWindow>(root) != Some(&window) {
            world.entity_mut(root).insert(window);
        }
        let physical = (self.offset - self.origin) as f32;
        if (offset - physical).abs() > 0.01
            && let Some(mut scroll) = world.get_mut::<UiScroll>(root)
        {
            scroll.offset[1] = physical;
        }
        std::mem::take(&mut self.dirty)
            || changed
            || prior_keys.is_some_and(|old| !Arc::ptr_eq(&old, &self.keys))
            || previous != self.visible()
            || old_focus.is_some_and(|i| Some(i) != focused && !previous.contains(&i))
    }
    fn plan(&self, render: Render) -> N {
        let source = RowSource {
            count: self.len(),
            keys: self.keys.clone(),
            render,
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
        let mut placed = 0.;
        let mut cursor = 0;
        let physical =
            |i| (self.prefix(i) - self.origin).clamp(0., 65536. + f64::from(self.viewport[1]));
        let spacer = |key: &str, h: f32| N::column([]).with_key(key).with_height(Px(h.max(0.)));
        for i in indices {
            let Some(key) = source.key_at(i) else {
                continue;
            };
            if children.is_empty() || i > cursor {
                children.push(spacer(
                    if children.is_empty() {
                        "virtual-top"
                    } else {
                        "virtual-gap"
                    },
                    (physical(i) - placed) as f32,
                ));
            }

            let identity = format!("virtual-key-{key}");
            children.push(
                N::column([])
                    .with_key(identity)
                    .with_component(Row(i))
                    .with_component(bbui_core::UiRetainFocus)
                    .with_gap(0.)
                    .with_width(Fill(1.)),
            );
            placed = physical(i) + self.height(i);
            cursor = i + 1;
        }
        children.push(spacer(
            "virtual-bottom",
            (physical(self.len()) - placed) as f32,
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
struct ListHandle(Arc<Mutex<Layout>>);
type Render = Arc<dyn Fn(usize) -> Option<N> + Send + Sync>;
type Factory = Arc<dyn Fn(&Layout) -> Render + Send + Sync>;
#[derive(Component, Clone)]
struct Binding(ListHandle, Factory);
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
            let render = (self.1)(&layout);
            (layout.plan(render.clone()), render)
        };
        for wrapper in &mut plan.children {
            if let Some(Row(i)) = wrapper.component::<Row>() {
                let mut node = render(*i).unwrap_or_else(|| {
                    N::column([]).with_height(Px(self.0.state().estimate as f32))
                });
                prepare(&mut node);
                wrapper.children.push(node);
            }
        }
        plan.with_component(self.clone())
    }
}
impl ListHandle {
    fn state(&self) -> MutexGuard<'_, Layout> {
        lock(&self.0)
    }
    fn new(estimate: f32) -> Self {
        Self(Arc::new(Mutex::new(Layout::new(estimate))))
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
        self.state().total_height() as f32
    }
    fn bind(&self, factory: Factory) -> N {
        Binding(self.clone(), factory).build()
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
        if let Err(error) = crate::declarative::refresh_children(world, root, &plan) {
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
    fn indexed(count: usize, estimate: f32) -> VirtualList<usize> {
        VirtualList::items(0..count, estimate).with_key(|i| *i)
    }

    #[test]
    fn indexed_pages_resolve_offscreen_selection_without_loading_the_gap() {
        use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let mut list = VirtualList::indexed(10_000_000, 24., move |i| {
            counter.fetch_add(1, Relaxed);
            Arc::new(i)
        });
        assert_eq!(calls.load(Relaxed), 0);
        assert_eq!(list.position("9999999"), Some(9_999_999));
        assert_eq!(list.position("0001"), None);
        assert!(list.get(list.len()).is_none());
        list.list.state().viewport = [500., 240.];
        let node = list.view(|row| N::label(format!("row {row}")));
        assert!(calls.load(Relaxed) < 20);
        let source = node.component::<RowSource>().unwrap();
        let before = calls.load(Relaxed);
        assert_eq!(
            source.copy((999_999, 0, 4), (1_000_001, 0, 11)),
            "999999\nrow 1000000\nrow 1000001"
        );
        assert_eq!(calls.load(Relaxed) - before, 3);
        assert!(!list.move_row(0, 1));
        assert_eq!(list.total_height(), 240_000_000.);
    }
    #[test]
    fn precise_jump_and_pixel_scroll_near_ten_million() {
        let mut list = VirtualList::indexed(10_000_000, 12., Arc::new).overscan(0.);
        let mut world = World::new();
        let root = world.spawn(UiScroll::default()).id();
        world.entity_mut(root).insert(UiLayoutResult {
            window: root,
            rect: bbui_layout::Rect::new(0., 0., 320., 48.),
            clip: None,
            z: 0,
            content_size: [320., 65536.],
            dpi_scale: 1.,
        });
        list.scroll_to(9_999_991);
        list.list.state().sync(&mut world, root);
        assert_eq!(list.visible().start, 9_999_991);
        world.get_mut::<UiScroll>(root).unwrap().offset[1] += 1.;
        list.list.state().sync(&mut world, root);
        assert_eq!(list.list.state().offset, 119_999_893.);
    }
    #[test]
    fn paged_copy_waits_and_resumes_at_page_boundaries() {
        let list = VirtualList::paged(
            145,
            20.,
            70,
            |range| async move { range.collect::<Vec<_>>() },
        );
        let node = list.view(|i| N::label(i.to_string()));
        let source = node.component::<RowSource>().unwrap();
        let mut cursor = 0;
        let mut text = String::new();
        let start = std::time::Instant::now();
        loop {
            let before = cursor;
            let done = source.copy_chunk((0, 0, 0), (144, 0, 3), &mut cursor, &mut text);
            assert!(cursor - before <= 512);
            if done {
                break;
            }
            assert!(start.elapsed().as_secs() < 5);
            std::thread::yield_now();
        }
        assert_eq!(
            text,
            (0..145)
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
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
        let mut list = indexed(100, 20.).overscan(0.);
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
        assert!(list.list.state().sync(&mut world, root));
        assert_eq!(list.visible().start, 5);
        assert_eq!(world.get::<UiScroll>(root).unwrap().offset[1], 140.);
        assert!(!list.list.state().sync(&mut world, root));
        list.scroll_to(99);
        assert!(list.list.state().sync(&mut world, root));
        assert_eq!(list.visible().end, 100);
    }
    #[test]
    fn explicit_jump_wins_over_bottom_follow_during_reflow() {
        let mut list = indexed(10000, 20.).anchor_bottom().overscan(0.);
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
        list.list.state().sync(&mut world, root);
        assert_eq!(list.visible().end, 10000);
        for i in 10000..11000 {
            list.insert(i, i);
        }
        list.list.state().sync(&mut world, root);
        assert_eq!(list.visible().end, 11000);
        list.scroll_to(420);
        world.get_mut::<UiLayoutResult>(root).unwrap().rect.width = 210.;
        list.list.state().sync(&mut world, root);
        assert_eq!(list.visible().start, 420);
        for i in 11000..12000 {
            list.insert(i, i);
        }
        list.list.state().sync(&mut world, root);
        assert_eq!(list.visible().start, 420);
    }
    #[test]
    fn million_rows_keep_bounded_mounts_and_stable_prefixes() {
        let list = indexed(1_000_000, 12.).overscan(80.);
        list.list.state().viewport = [800., 400.];
        for i in (0..1_000_000).step_by(997) {
            list.list.state().measure(i, 36.);
            let y = list.list.state().prefix(i);
            list.list.state().offset = y;
            assert_eq!(list.list.state().index(y), i);
            assert!(list.visible().len() < 52);
        }
        assert_eq!(list.total_height(), 12_000_000. + 24. * 1004.);
        let list = indexed(20, 12.);
        assert!(list.visible().end <= 20);
    }
    #[test]
    fn copy_reconstructs_only_requested_rows_and_preserves_unicode() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let list = indexed(100_000, 20.);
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
        let view = indexed(2, 30.).view(|_| {
            N::column([
                crate::document::Markdown::new("Title\n\n```rust\nfirst\n\nlast\n```").view(450.),
                indexed(1, 30.).view(|_| N::label("another selection")),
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
        let mut list = indexed(100_000, 28.);
        let tree = |list: &VirtualList<usize>| {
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
        assert!(list.list.state().sync(&mut world, root));
        tree(&list).reconcile(&mut world, root).unwrap();
        assert!(world.get::<crate::TextField>(editor).is_some());
        assert!(world.get::<UiChildren>(root).unwrap().0.len() < 25);
        world.resource_mut::<UiFocus>().state_mut(window).focused = None;
        assert!(list.list.state().sync(&mut world, root));
        tree(&list).reconcile(&mut world, root).unwrap();
        assert!(world.get_entity(editor).is_err());
    }
    #[test]
    fn prefix_and_viewport_follow_changed_heights() {
        let list = indexed(100000, 20.).overscan(0.);
        list.list.state().viewport = [320., 100.];
        list.list.state().offset = 500.;
        assert_eq!(list.visible(), 25..31);
        list.list.state().measure(0, 60.);
        assert_eq!(list.visible(), 23..29);
        assert_eq!(list.total_height(), 2000040.);
        assert_eq!(list.view(|i| N::label(i.to_string())).children.len(), 8);
        let list = indexed(0, 20.);
        assert_eq!(list.visible(), 0..0);
    }
}
