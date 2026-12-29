use super::{Arc, ListHandle, N, RowKeys};
use super::{Mutex, lock};
use imbl::Vector;

type Fetch<T> = Arc<dyn Fn(usize) -> Option<Arc<T>> + Send + Sync>;

/// Records awaiting a stable identity declaration.
pub struct ListItems<T> {
    pub(super) items: Vec<T>,
    pub(super) estimate: f32,
}
type Extract<T> = Arc<dyn Fn(&T) -> String + Send + Sync>;
/// A virtual list that owns its records and index. Mutations preserve the
/// first visible record and the offset within it unless following the end.
pub struct VirtualList<T> {
    pub(super) list: ListHandle,
    data: Arc<Data<T>>,
}
enum Data<T> {
    Owned {
        records: Mutex<Vector<Arc<T>>>,
        extract: Extract<T>,
    },
    External {
        fetch: Fetch<T>,
        invalidate: Option<Box<dyn Fn() + Send + Sync>>,
    },
}
impl<T> ListItems<T> {
    /// Keys must be unique and stable. The extractor also runs on insertion
    /// and replacement. Rendering never invokes it.
    pub fn with_key<K: ToString>(
        self,
        key: impl Fn(&T) -> K + Send + Sync + 'static,
    ) -> VirtualList<T> {
        let list = ListHandle::new(self.estimate);
        let mut order = RowKeys::new(list.state().estimate);
        let mut records = Vector::new();
        order.initialize(self.items.into_iter().map(|item| {
            let id = key(&item).to_string();
            records.push_back(Arc::new(item));
            id
        }));
        list.state().keys = Arc::new(order);
        VirtualList {
            list,
            data: Arc::new(Data::Owned {
                records: Mutex::new(records),
                extract: Arc::new(move |item| key(item).to_string()),
            }),
        }
    }
}
impl<T> VirtualList<T> {
    /// Declare record identity once with ListItems::with_key.
    pub fn items(items: impl IntoIterator<Item = T>, estimate: f32) -> ListItems<T> {
        ListItems {
            items: items.into_iter().collect(),
            estimate,
        }
    }

    /// A fixed, externally indexed collection. The stable zero-based index
    /// identifies each record. The reader can resolve from a page cache or
    /// generate a record. It must also serve offscreen selection requests.
    /// Call invalidate after changing page contents. Structural edits are
    /// available only on collections created with items.
    pub fn indexed(
        count: usize,
        estimate: f32,
        fetch: impl Fn(usize) -> Arc<T> + Send + Sync + 'static,
    ) -> Self {
        let list = ListHandle::new(estimate);
        Arc::make_mut(&mut list.state().keys).indexed(count);
        Self {
            list,
            data: Arc::new(Data::External {
                fetch: Arc::new(move |i| Some(fetch(i))),
                invalidate: None,
            }),
        }
    }
    /// Fetch fixed, index-identified pages on demand. Each request must
    /// return one record per index in order. A missing page reserves space
    /// at the estimated height until the loader completes.
    pub fn paged<F>(
        count: usize,
        estimate: f32,
        page_size: usize,
        load: impl Fn(std::ops::Range<usize>) -> F + Send + Sync + 'static,
    ) -> Self
    where
        T: Send + Sync + 'static,
        F: Future<Output = Vec<T>> + Send + 'static,
    {
        let list = ListHandle::new(estimate);
        Arc::make_mut(&mut list.state().keys).indexed(count);
        let owner = Arc::downgrade(&list.0);
        let size = page_size.max(1);
        let load = Arc::new(load);
        let cache = Arc::new(Mutex::new(super::pages::Pages::new()));
        let reset = cache.clone();
        let fetch = move |index: usize| {
            let first = index - index % size;
            let owner = owner.upgrade()?;
            let bound = 32 + lock(&owner).visible().len().div_ceil(size);
            let generation = {
                let mut pages = lock(&cache);
                if let Some(row) = pages.get(first, index - first) {
                    return Some(row);
                }
                pages.request(first, bound)?
            };
            let cache = cache.clone();
            let load = load.clone();
            let range = first..first.saturating_add(size).min(count);
            bevy_tasks::IoTaskPool::get_or_init(bevy_tasks::TaskPool::new)
                .spawn(async move {
                    let len = range.len();
                    let rows = load(range).await;
                    if lock(&cache).complete(generation, first, len, rows) {
                        lock(&owner).dirty = true;
                    }
                })
                .detach();
            None
        };
        Self {
            list,
            data: Arc::new(Data::External {
                fetch: Arc::new(fetch),
                invalidate: Some(Box::new(move || lock(&reset).clear())),
            }),
        }
    }
    fn order(&self) -> Arc<RowKeys> {
        self.list.state().keys.clone()
    }
    pub fn len(&self) -> usize {
        self.list.state().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn position(&self, key: &str) -> Option<usize> {
        self.order().position(key)
    }
    pub fn get(&self, index: usize) -> Option<Arc<T>> {
        match self.data.as_ref() {
            Data::External { fetch, .. } => (index < self.len()).then(|| fetch(index)).flatten(),
            Data::Owned { records, .. } => lock(records).get(index).cloned(),
        }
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
        if let Data::External {
            invalidate: Some(clear),
            ..
        } = self.data.as_ref()
        {
            clear();
        }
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
    // Hold layout and records in the same order used by the render factory.
    // A mounted view can only snapshot a complete edit.
    fn edit(&mut self, change: impl FnOnce(&mut RowKeys, &mut Vector<Arc<T>>)) {
        let mut list = self.list.state();
        let i = list.index(list.offset);
        let local = list.offset - list.prefix(i);
        let bottom =
            list.follow && list.offset + f64::from(list.viewport[1]) >= list.total_height() - 1.;
        let focused = list.focused;
        let keys = &mut list.keys;
        let anchor = keys.key(i).map(|v| v.into_owned());
        let focus = focused.and_then(|i| keys.key(i)).map(|v| v.into_owned());
        let Data::Owned { records, .. } = self.data.as_ref() else {
            return;
        };
        change(Arc::make_mut(keys), &mut lock(records));
        let next_focus = focus.and_then(|k| keys.position(&k));
        let target = anchor.and_then(|k| keys.position(&k)).unwrap_or(i);
        list.focused = next_focus;
        list.dirty = true;
        let max = (list.total_height() - f64::from(list.viewport[1])).max(0.);
        list.offset = if bottom {
            max
        } else {
            (list.prefix(target) + local).clamp(0., max)
        };
        list.pending_offset = Some(list.offset);
    }
    /// Return false for a duplicate identity or invalid insertion point.
    pub fn insert(&mut self, index: usize, item: T) -> bool {
        let Data::Owned { extract, .. } = self.data.as_ref() else {
            return false;
        };
        let key: Arc<str> = extract(&item).into();
        if index > self.len() || self.position(&key).is_some() {
            return false;
        }
        self.edit(|order, records| {
            order.insert(index, key);
            records.insert(index, Arc::new(item));
        });
        true
    }
    pub fn remove(&mut self, index: usize) -> Option<Arc<T>> {
        if matches!(self.data.as_ref(), Data::External { .. }) || index >= self.len() {
            return None;
        }
        let mut prev = None;
        self.edit(|order, records| {
            order.remove(index);
            prev = Some(records.remove(index));
        });
        prev
    }
    /// Move to the final zero-based index, retaining the measured height.
    pub fn move_row(&mut self, from: usize, to: usize) -> bool {
        if matches!(self.data.as_ref(), Data::External { .. })
            || from >= self.len()
            || to >= self.len()
        {
            return false;
        }
        if from != to {
            self.edit(|order, records| {
                order.move_row(from, to);
                let item = records.remove(from);
                records.insert(to, item);
            });
        }
        true
    }
    pub fn replace(&mut self, index: usize, item: T) -> Option<Arc<T>> {
        let old = self.order().key(index)?.into_owned();
        let Data::Owned { extract, .. } = self.data.as_ref() else {
            return None;
        };
        let key: Arc<str> = extract(&item).into();
        if old != *key && self.position(&key).is_some() {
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
            prev = Some(records.set(index, Arc::new(item)));
        });
        prev
    }
}
impl<T: Send + Sync + 'static> VirtualList<T> {
    pub fn view(&self, render: impl Fn(&T) -> N + Send + Sync + 'static) -> N {
        let data = self.data.clone();
        let render = Arc::new(render);
        self.list.bind(Arc::new(move |_| {
            let fetch: Fetch<T> = match data.as_ref() {
                Data::Owned { records, .. } => {
                    let snapshot = lock(records).clone();
                    Arc::new(move |i| snapshot.get(i).cloned())
                }
                Data::External { fetch, .. } => fetch.clone(),
            };
            let render = render.clone();
            Arc::new(move |i| fetch(i).map(|row| render(&row)))
        }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    #[test]
    fn numeric_runs_split_without_aliasing_string_keys() {
        let mut list = VirtualList::items(
            ["01", "1", "2", "3", "4", "+1", "end"].map(String::from),
            20.,
        )
        .with_key(Clone::clone);
        list.list.state().measure(2, 50.);
        assert_eq!(list.total_height(), 170.);
        assert!(list.move_row(2, 5));
        assert_eq!(list.remove(2).as_deref().map(String::as_str), Some("3"));
        assert!(list.insert(1, "3".into()));
        assert!(!list.insert(3, "2".into()));
        for (i, k) in ["01", "3", "1", "4", "+1", "2", "end"].iter().enumerate() {
            assert_eq!(list.position(k), Some(i));
            assert_eq!(list.get(i).unwrap().as_str(), *k);
        }
        assert_eq!(list.list.state().height(5), 50.);
    }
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
        let original = rows.order();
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
        let view = rows.view(move |id| {
            count.fetch_add(1, Relaxed);
            N::label(id.to_string())
        });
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
            assert_eq!(rows.total_height() as f64, y);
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
