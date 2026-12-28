//! Implicit treap. Subtree counts give ranks, sums give scroll offsets, and
//! parent links let us walk up from a key. Persistent maps share unchanged
//! branches with the mounted frame while the host edits the next one.
use imbl::{HashMap, OrdMap};
use std::borrow::Cow;
fn number(key: &str) -> Option<usize> {
    if key.starts_with('+') || (key.len() > 1 && key.starts_with('0')) {
        return None;
    }
    key.parse().ok()
}

use std::{
    hash::{BuildHasher, RandomState},
    sync::Arc,
};

type Link = Option<u64>;
#[derive(Clone, Debug)]
struct Node {
    key: Arc<str>,
    span: usize,
    priority: u64,
    parent: Link,
    left: Link,
    right: Link,
    count: usize,
    height: f64,
    sum: f64,
    epoch: u64,
}
#[derive(Clone, Debug)]
pub(super) struct RowKeys {
    root: Link,
    nodes: HashMap<u64, Node>,
    ranges: OrdMap<usize, u64>,
    ids: HashMap<Arc<str>, u64>,
    next: u64,
    random: RandomState,
    estimate: f64,
    epoch: u64,
}
impl RowKeys {
    pub fn new(estimate: f64) -> Self {
        Self {
            root: None,
            nodes: HashMap::new(),
            ranges: OrdMap::new(),
            ids: HashMap::new(),
            next: 0,
            random: RandomState::new(),
            estimate,
            epoch: 0,
        }
    }
    fn count(&self, p: Link) -> usize {
        p.map_or(0, |i| self.nodes[&i].count)
    }
    pub fn len(&self) -> usize {
        self.count(self.root)
    }
    fn sum(&self, p: Link) -> f64 {
        p.map_or(0., |i| {
            let n = &self.nodes[&i];
            if n.epoch == self.epoch {
                n.sum
            } else {
                self.estimate * n.count as f64
            }
        })
    }
    fn height(&self, i: u64) -> f64 {
        let n = &self.nodes[&i];
        if n.epoch == self.epoch {
            n.height
        } else {
            self.estimate
        }
    }
    pub fn invalidate(&mut self) {
        self.epoch += 1;
    }
    fn update(&mut self, i: u64, left: Link, right: Link, height: f64) {
        let span = self.nodes[&i].span;
        let count = span + self.count(left) + self.count(right);
        let sum = height * span as f64 + self.sum(left) + self.sum(right);
        let n = &mut self.nodes[&i];
        n.left = left;
        n.right = right;
        n.count = count;
        n.sum = sum;
        n.height = height;
        n.epoch = self.epoch;
        for child in [left, right].into_iter().flatten() {
            if self.nodes[&child].parent != Some(i) {
                self.nodes[&child].parent = Some(i);
            }
        }
    }
    fn split(&mut self, p: Link, k: usize) -> (Link, Link) {
        let Some(i) = p else { return (None, None) };
        let (l, r) = (self.nodes[&i].left, self.nodes[&i].right);
        let len = self.count(l);
        if k <= len {
            let (a, b) = self.split(l, k);
            self.update(i, b, r, self.height(i));
            (a, p)
        } else {
            let (a, b) = self.split(r, k - len - self.nodes[&i].span);
            self.update(i, l, a, self.height(i));
            (p, b)
        }
    }
    fn join(&mut self, a: Link, b: Link) -> Link {
        let (Some(i), Some(j)) = (a, b) else {
            return a.or(b);
        };
        if self.nodes[&i].priority > self.nodes[&j].priority {
            let r = self.join(self.nodes[&i].right, b);
            self.update(i, self.nodes[&i].left, r, self.height(i));
            a
        } else {
            let l = self.join(a, self.nodes[&j].left);
            self.update(j, l, self.nodes[&j].right, self.height(j));
            b
        }
    }
    fn set_root(&mut self, p: Link) {
        self.root = p;
        if let Some(i) = p {
            self.nodes[&i].parent = None;
        }
    }
    // Split an unmeasured numeric run before modifying a row. Both halves
    // rejoin at the root so a new random priority preserves the heap invariant.
    fn boundary(&mut self, index: usize) {
        let Some((i, offset)) = self.at(index) else {
            return;
        };
        if offset == 0 {
            return;
        }
        let Some(start) = number(&self.nodes[&i].key) else {
            return;
        };
        let span = self.nodes[&i].span;
        let (left, right) = self.split(self.root, index - offset + span);
        let (left, old) = self.split(left, index - offset);
        debug_assert_eq!(old, Some(i));
        self.nodes[&i].span = offset;
        self.update(i, None, None, self.estimate);
        let j = self.allocate((start + offset).to_string().into(), span - offset);
        let a = self.join(left, Some(i));
        let b = self.join(Some(j), right);
        let root = self.join(a, b);
        self.set_root(root);
    }
    fn attach(&mut self, index: usize, i: u64) {
        self.boundary(index);
        let (a, b) = self.split(self.root, index);
        let left = self.join(a, Some(i));
        let root = self.join(left, b);
        self.set_root(root);
    }
    fn detach(&mut self, index: usize) -> Link {
        self.boundary(index);
        self.boundary(index + 1);
        let (a, b) = self.split(self.root, index);
        let (item, c) = self.split(b, 1);
        let root = self.join(a, c);
        self.set_root(root);
        item
    }
    pub fn insert(&mut self, index: usize, key: Arc<str>) {
        assert!(index <= self.len());
        assert!(
            self.position(&key).is_none(),
            "duplicate virtual row key {key}"
        );
        let i = self.allocate(key, 1);
        self.attach(index, i);
    }
    fn allocate(&mut self, key: Arc<str>, span: usize) -> u64 {
        let i = self.next;
        self.next += 1;
        if let Some(start) = number(&key) {
            assert!(
                self.numeric(start).is_none()
                    && self
                        .ranges
                        .range(start..=start + (span - 1))
                        .next()
                        .is_none(),
                "duplicate virtual row key {key}"
            );
            self.ranges.insert(start, i);
        } else {
            assert!(
                self.ids.insert(key.clone(), i).is_none(),
                "duplicate virtual row key {key}"
            );
        }
        self.nodes.insert(
            i,
            Node {
                key,
                span,
                priority: self.random.hash_one(i),
                parent: None,
                left: None,
                right: None,
                count: span,
                height: self.estimate,
                sum: self.estimate * span as f64,
                epoch: self.epoch,
            },
        );
        i
    }
    pub fn indexed(&mut self, count: usize) {
        if count > 0 {
            let i = self.allocate("0".into(), count);
            self.set_root(Some(i));
        }
    }
    // Build the Cartesian tree in one pass. Each node enters and leaves the
    // right spine once, when both of its children are known.
    pub fn initialize(&mut self, keys: impl Iterator<Item = String>) {
        let mut spine: Vec<u64> = Vec::new();
        let mut keys = keys.peekable();
        while let Some(key) = keys.next() {
            let mut span = 1;
            if let Some(first) = number(&key) {
                while keys
                    .next_if(|next| {
                        first
                            .checked_add(span)
                            .is_some_and(|n| number(next) == Some(n))
                    })
                    .is_some()
                {
                    span += 1;
                }
            }
            let i = self.allocate(key.into(), span);
            let mut left = None;
            while let Some(&j) = spine.last() {
                if self.nodes[&j].priority > self.nodes[&i].priority {
                    break;
                }
                spine.pop();
                self.update(j, self.nodes[&j].left, left, self.estimate);
                left = Some(j);
            }
            self.nodes[&i].left = left;
            spine.push(i);
        }
        let mut right = None;
        while let Some(j) = spine.pop() {
            self.update(j, self.nodes[&j].left, right, self.estimate);
            right = Some(j);
        }
        self.set_root(right);
    }
    pub fn remove(&mut self, index: usize) {
        if let Some(id) = self.detach(index)
            && let Some(n) = self.nodes.remove(&id)
        {
            if let Some(k) = number(&n.key) {
                self.ranges.remove(&k);
            } else {
                self.ids.remove(&n.key);
            }
        }
    }
    pub fn move_row(&mut self, from: usize, to: usize) {
        assert!(from < self.len() && to < self.len());
        if let Some(i) = self.detach(from) {
            self.attach(to, i);
        }
    }
    fn at(&self, mut k: usize) -> Option<(u64, usize)> {
        let mut p = self.root;
        while let Some(i) = p {
            let n = &self.nodes[&i];
            let len = self.count(n.left);
            if k >= len && k < len + n.span {
                return Some((i, k - len));
            }
            if k < len {
                p = n.left
            } else {
                k -= len + n.span;
                p = n.right
            }
        }
        None
    }
    pub fn key(&self, index: usize) -> Option<Cow<'_, str>> {
        let (i, offset) = self.at(index)?;
        let key = &self.nodes[&i].key;
        if offset == 0 {
            Some(Cow::Borrowed(key))
        } else {
            Some(Cow::Owned((number(key)? + offset).to_string()))
        }
    }
    fn numeric(&self, k: usize) -> Option<(u64, usize)> {
        let (&first, &id) = self.ranges.get_prev(&k)?;
        (k - first < self.nodes[&id].span).then_some((id, k - first))
    }
    pub fn position(&self, key: &str) -> Option<usize> {
        let (mut i, offset) = if let Some(n) = number(key) {
            self.numeric(n)?
        } else {
            (*self.ids.get(key)?, 0)
        };
        let mut rank = offset + self.count(self.nodes[&i].left);
        while let Some(parent) = self.nodes[&i].parent {
            let n = &self.nodes[&parent];
            if n.right == Some(i) {
                rank += n.span + self.count(n.left)
            }
            i = parent;
        }
        Some(rank)
    }
    pub fn measure(&mut self, index: usize, mut height: f64) {
        self.boundary(index);
        self.boundary(index + 1);
        let mut p = self.at(index).map(|x| x.0);
        while let Some(i) = p {
            let n = &self.nodes[&i];
            p = n.parent;
            self.update(i, n.left, n.right, height);
            height = p.map_or(0., |j| self.height(j));
        }
    }
    pub fn row_height(&self, index: usize) -> f64 {
        self.at(index).map_or(0., |(i, _)| self.height(i))
    }
    pub fn prefix(&self, mut count: usize) -> f32 {
        let mut sum = 0.;
        let mut p = self.root;
        while let Some(i) = p {
            let n = &self.nodes[&i];
            let len = self.count(n.left);
            if count <= len {
                p = n.left
            } else {
                let take = n.span.min(count - len);
                sum += self.sum(n.left) + self.height(i) * take as f64;
                count -= len + take;
                p = n.right;
            }
        }
        sum as f32
    }
    pub fn index(&self, mut y: f64) -> usize {
        let mut rank = 0;
        let mut p = self.root;
        while let Some(i) = p {
            let n = &self.nodes[&i];
            let left = self.sum(n.left);
            if y < left {
                p = n.left
            } else {
                rank += self.count(n.left);
                y -= left;
                let height = self.height(i);
                if y < height * n.span as f64 {
                    rank += ((y / height) as usize).min(n.span - 1);
                    break;
                }
                rank += n.span;
                y -= height * n.span as f64;
                p = n.right;
            }
        }
        rank
    }
}
