use super::{Arc, Entity, N, RowKeys, VirtualList, World};
use super::{Content, Mutex, Render, lock};
use imbl::HashMap;
type Records<T> = Arc<Mutex<HashMap<Arc<str>, Arc<T>>>>;

/// Records awaiting a stable identity declaration.
pub struct ListItems<T> {
    pub(super) items: Vec<T>,
    pub(super) estimate: f32,
}
type Extract<T> = Arc<dyn Fn(&T) -> String + Send + Sync>;
/// A virtual list that owns its records and index. Mutations preserve the
/// first visible record and the offset within it unless following the end.
pub struct KeyedList<T> {
    list: VirtualList,
    records: Records<T>,
    extract: Extract<T>,
}
impl<T> ListItems<T> {
    /// Keys must be unique and stable. The extractor also runs on insertion
    /// and replacement. Rendering never invokes it.
    pub fn with_key<K: ToString>(
        self,
        key: impl Fn(&T) -> K + Send + Sync + 'static,
    ) -> KeyedList<T> {
        let list = VirtualList::new(0, self.estimate);
        let mut order = RowKeys::new(list.state().estimate);
        let mut records = HashMap::new();
        order.initialize(self.items.into_iter().map(|item| {
            let id: Arc<str> = key(&item).to_string().into();
            assert!(
                records.insert(id.clone(), Arc::new(item)).is_none(),
                "duplicate virtual row key {id}"
            );
            id
        }));
        list.state().keys = Some(Arc::new(order));
        KeyedList {
            list,
            records: Arc::new(Mutex::new(records)),
            extract: Arc::new(move |item| key(item).to_string()),
        }
    }
}
impl<T> KeyedList<T> {
    fn order(&self) -> Option<Arc<RowKeys>> {
        self.list.state().keys.clone()
    }
    pub fn len(&self) -> usize {
        self.list.state().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn position(&self, key: &str) -> Option<usize> {
        self.order()?.position(key)
    }
    pub fn get(&self, index: usize) -> Option<Arc<T>> {
        let order = self.order()?;
        lock(&self.records).get(order.key(index)?).cloned()
    }
    pub fn overscan(mut self, pixels: f32) -> Self {
        self.list = self.list.overscan(pixels);
        self
    }
    pub fn anchor_bottom(mut self) -> Self {
        self.list = self.list.anchor_bottom();
        self
    }
    pub fn invalidate(&mut self) {
        self.list.invalidate()
    }
    pub fn scroll_to(&mut self, index: usize) {
        self.list.scroll_to(index)
    }
    pub fn visible(&self) -> std::ops::Range<usize> {
        self.list.visible()
    }
    pub fn total_height(&self) -> f32 {
        self.list.total_height()
    }
    pub fn sync(&mut self, world: &mut World, root: Entity) -> bool {
        self.list.sync(world, root)
    }
    // Hold layout and records in the same order used by the render factory.
    // A mounted view can only snapshot a complete edit.
    fn edit(&mut self, change: impl FnOnce(&mut RowKeys, &mut HashMap<Arc<str>, Arc<T>>)) {
        let mut list = self.list.state();
        let i = list.index(list.offset);
        let local = list.offset - list.prefix(i);
        let bottom = list.follow && list.offset + list.viewport[1] >= list.total_height() - 1.;
        let focused = list.focused;
        let Some(keys) = list.keys.as_mut() else {
            return;
        };
        let anchor = keys.key(i).map(str::to_owned);
        let focus = focused.and_then(|i| keys.key(i)).map(str::to_owned);
        change(Arc::make_mut(keys), &mut lock(&self.records));
        let next_focus = focus.and_then(|k| keys.position(&k));
        let target = anchor.and_then(|k| keys.position(&k)).unwrap_or(i);
        list.focused = next_focus;
        list.dirty = true;
        let max = (list.total_height() - list.viewport[1]).max(0.);
        list.offset = if bottom {
            max
        } else {
            (list.prefix(target) + local).clamp(0., max)
        };
        list.pending_offset = Some(list.offset);
    }
    /// Return false for a duplicate identity or invalid insertion point.
    pub fn insert(&mut self, index: usize, item: T) -> bool {
        let key: Arc<str> = (self.extract)(&item).into();
        if index > self.len() || lock(&self.records).contains_key(&key) {
            return false;
        }
        self.edit(|order, records| {
            order.insert(index, key.clone());
            records.insert(key, Arc::new(item));
        });
        true
    }
    pub fn remove(&mut self, index: usize) -> Option<Arc<T>> {
        let key = self.order()?.key(index)?.to_owned();
        let mut prev = None;
        self.edit(|order, records| {
            order.remove(index);
            prev = records.remove(key.as_str());
        });
        prev
    }
    /// Move to the final zero-based index, retaining the measured height.
    pub fn move_row(&mut self, from: usize, to: usize) -> bool {
        if from >= self.len() || to >= self.len() {
            return false;
        }
        if from != to {
            self.edit(|order, _| order.move_row(from, to));
        }
        true
    }
    pub fn replace(&mut self, index: usize, item: T) -> Option<Arc<T>> {
        let old = self.order()?.key(index)?.to_owned();
        let key: Arc<str> = (self.extract)(&item).into();
        if old != *key && lock(&self.records).contains_key(&key) {
            return None;
        }
        let estimate = self.list.state().estimate;
        let mut prev = None;
        self.edit(|order, records| {
            if old == *key {
                order.measure(index, estimate)
            } else {
                order.remove(index);
                order.insert(index, key.clone())
            }
            prev = records.remove(old.as_str());
            records.insert(key, Arc::new(item));
        });
        prev
    }
}
impl<T: Send + Sync + 'static> KeyedList<T> {
    pub fn view(&self, render: impl Fn(&T) -> N + Send + Sync + 'static) -> N {
        self.bind(Arc::new(render), None)
    }
    pub fn view_with_text(
        &self,
        render: impl Fn(&T) -> N + Send + Sync + 'static,
        text: impl Fn(&T) -> Vec<String> + Send + Sync + 'static,
    ) -> N {
        self.bind(Arc::new(render), Some(Arc::new(text)))
    }
    fn bind(&self, render: RowBuilder<T>, text: Option<RowText<T>>) -> N {
        let records = self.records.clone();
        self.list.bind(Arc::new(move |layout| {
            let order = layout.keys.clone();
            let snapshot = lock(&records).clone();
            let get = Arc::new(move |i| snapshot.get(order.as_ref()?.key(i)?).cloned());
            let build = render.clone();
            let row = get.clone();
            let visual: Render =
                Arc::new(move |i| row(i).as_deref().map_or_else(|| N::column([]), &*build));
            let content = if let Some(text) = text.clone() {
                Content::Text(Arc::new(move |i| {
                    get(i).as_deref().map_or_else(Vec::new, &*text)
                }))
            } else {
                Content::Automatic(visual.clone())
            };
            (visual, content)
        }))
    }
}
type RowBuilder<T> = Arc<dyn Fn(&T) -> N + Send + Sync>;
type RowText<T> = Arc<dyn Fn(&T) -> Vec<String> + Send + Sync>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    #[test]
    fn invalid_edits_leave_identity_and_order_unchanged() {
        let mut rows = VirtualList::items(["one", "two"], 20.).with_key(|id| *id);
        assert!(!rows.insert(1, "one"));
        assert!(!rows.insert(3, "three"));
        assert!(rows.remove(2).is_none());
        assert!(rows.replace(1, "one").is_none());
        assert!(!rows.move_row(2, 0));
        assert_eq!(rows.position("one"), Some(0));
        assert_eq!(rows.position("two"), Some(1));
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn long_moves_never_probe_offscreen_builders_or_reextract_identity() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let mut rows = VirtualList::items(0..100_000, 20.).with_key(move |id| {
            counter.fetch_add(1, Relaxed);
            *id
        });
        let original = rows.order().unwrap();
        rows.list.state().focused = Some(2);
        rows.list.state().measure(2, 55.);
        rows.move_row(2, 99_999);
        assert_eq!(original.position("2"), Some(2));
        assert_eq!(rows.position("2"), Some(99_999));
        assert_eq!(rows.list.state().focused, Some(99_999));
        assert_eq!(rows.list.state().height(99_999), 55.);
        assert_eq!(rows.list.state().prefix(99_999), 1_999_980.);
        let renders = Arc::new(AtomicUsize::new(0));
        let count = renders.clone();
        let view = rows.view_with_text(
            move |id| {
                count.fetch_add(1, Relaxed);
                N::label(id.to_string())
            },
            |id| vec![id.to_string()],
        );
        let source = view.component::<super::super::RowSource>().unwrap();
        assert_eq!(source.locate("2"), Some(99_999));
        assert_eq!(source.locate("missing"), None);
        assert_eq!(renders.load(Relaxed), rows.visible().len() + 1);
        assert_eq!(calls.load(Relaxed), 100_000);
    }

    #[test]
    fn mixed_edits_preserve_prefix_sums_and_rank() {
        let mut rows = VirtualList::items(0..32, 20.).with_key(|id| *id);
        let mut expected: Vec<_> = (0..32).map(|i| (i, 20.)).collect();
        for step in 0..250 {
            let i = step * 17 % expected.len();
            let j = step * 13 % expected.len();
            match step % 6 {
                0 => {
                    rows.move_row(i, j);
                    let row = expected.remove(i);
                    expected.insert(j, row);
                }
                1 => {
                    rows.insert(i, 100 + step);
                    expected.insert(i, (100 + step, 20.));
                }
                2 => {
                    rows.list.state().measure(i, 46.);
                    expected[i].1 = 46.;
                }
                3 => {
                    rows.replace(i, 100 + step);
                    expected[i] = (100 + step, 20.);
                }
                4 => {
                    rows.remove(i);
                    expected.remove(i);
                }
                _ if step % 5 == 0 => {
                    rows.invalidate();
                    for e in &mut expected {
                        e.1 = 20.;
                    }
                }
                _ => {
                    rows.list.state().measure(j, 28.);
                    expected[j].1 = 28.;
                }
            }
            let mut y = 0.;
            for (i, (id, h)) in expected.iter().enumerate() {
                assert_eq!(rows.position(&id.to_string()), Some(i));
                assert_eq!(rows.get(i).as_deref(), Some(id));
                assert_eq!(rows.list.state().prefix(i), y);
                assert_eq!(rows.list.state().index(y), i);
                y += h;
            }
            assert_eq!(rows.total_height(), y);
        }
    }

    #[test]
    fn inserts_and_moves_preserve_the_first_visible_record() {
        let mut rows = VirtualList::items(0..100, 20.).with_key(|id| *id);
        rows.list.state().viewport = [400., 80.];
        rows.list.state().offset = 105.;
        rows.insert(0, 100);
        assert_eq!(rows.list.state().offset, 125.);
        rows.move_row(6, 75);
        assert_eq!(rows.list.state().offset, 1505.);
        rows.remove(2);
        assert_eq!(rows.list.state().offset, 1485.);
    }
}
