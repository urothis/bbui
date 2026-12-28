//! Index the loaded pages and their recency separately. In-flight requests
//! are coalesced and cannot repopulate an invalidated cache.
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};
pub(super) struct Pages<T> {
    generation: u64,
    clock: u64,
    pending: HashSet<usize>,
    recency: BTreeSet<(u64, usize)>,
    ready: HashMap<usize, (u64, Vec<Arc<T>>)>,
}
impl<T> Pages<T> {
    pub fn new() -> Self {
        Self {
            generation: 0,
            clock: 0,
            pending: HashSet::new(),
            recency: BTreeSet::new(),
            ready: HashMap::new(),
        }
    }
    pub fn clear(&mut self) {
        let generation = self.generation.wrapping_add(1);
        *self = Self::new();
        self.generation = generation;
    }
    pub fn get(&mut self, first: usize, index: usize) -> Option<Arc<T>> {
        let (stamp, rows) = self.ready.get_mut(&first)?;
        self.recency.remove(&(*stamp, first));
        self.clock += 1;
        *stamp = self.clock;
        self.recency.insert((*stamp, first));
        rows.get(index).cloned()
    }
    pub fn request(&mut self, first: usize, bound: usize) -> Option<u64> {
        if self.pending.len() >= 8 || !self.pending.insert(first) {
            return None;
        }
        while self.ready.len() + self.pending.len() > bound {
            let (_, old) = self.recency.pop_first()?;
            self.ready.remove(&old);
        }
        Some(self.generation)
    }
    pub fn complete(&mut self, generation: u64, first: usize, len: usize, rows: Vec<T>) -> bool {
        if self.generation != generation || !self.pending.remove(&first) {
            return false;
        }
        if rows.len() == len {
            self.clock += 1;
            self.recency.insert((self.clock, first));
            self.ready.insert(
                first,
                (self.clock, rows.into_iter().map(Arc::new).collect()),
            );
        }
        true
    }
}
#[test]
fn invalidation_and_recency() {
    let mut pages = Pages::new();
    let old = pages.request(0, 2).unwrap();
    assert!(pages.request(0, 2).is_none());
    pages.clear();
    for key in 0..2 {
        let rev = pages.request(key, 2).unwrap();
        assert!(!pages.complete(old, key, 1, vec![77]));
        assert!(pages.complete(rev, key, 1, vec![key]));
    }
    assert_eq!(*pages.get(0, 0).unwrap(), 0);
    assert!(pages.request(2, 2).is_some());
    assert!(pages.get(1, 0).is_none());
    assert!(pages.get(0, 0).is_some());
}
