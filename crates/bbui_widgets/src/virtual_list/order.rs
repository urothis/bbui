//! Implicit treap. Subtree counts give ranks, sums give scroll offsets, and
//! parent links let us walk up from a key. Persistent maps share unchanged
//! branches with the mounted frame while the host edits the next one.
use imbl::HashMap;
use std::{
    hash::{BuildHasher, RandomState},
    sync::Arc,
};

type Link = Option<u64>;
#[derive(Clone, Debug)]
struct Node {
    key: Arc<str>,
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
        self.nodes.len()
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
        let count = 1 + self.count(left) + self.count(right);
        let sum = height + self.sum(left) + self.sum(right);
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
            let (a, b) = self.split(r, k - len - 1);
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
    fn attach(&mut self, index: usize, i: u64) {
        let (a, b) = self.split(self.root, index);
        let left = self.join(a, Some(i));
        let root = self.join(left, b);
        self.set_root(root);
    }
    fn detach(&mut self, index: usize) -> Link {
        let (a, b) = self.split(self.root, index);
        let (item, c) = self.split(b, 1);
        let root = self.join(a, c);
        self.set_root(root);
        item
    }
    pub fn insert(&mut self, index: usize, key: Arc<str>) {
        assert!(index <= self.len());
        assert!(
            !self.ids.contains_key(&key),
            "duplicate virtual row key {key}"
        );
        let i = self.allocate(key);
        self.attach(index, i);
    }
    fn allocate(&mut self, key: Arc<str>) -> u64 {
        let i = self.next;
        self.next += 1;
        self.ids.insert(key.clone(), i);
        self.nodes.insert(
            i,
            Node {
                key,
                priority: self.random.hash_one(i),
                parent: None,
                left: None,
                right: None,
                count: 1,
                height: self.estimate,
                sum: self.estimate,
                epoch: self.epoch,
            },
        );
        i
    }
    // Build the Cartesian tree in one pass. Each node enters and leaves the
    // right spine once, when both of its children are known.
    pub fn initialize(&mut self, keys: impl Iterator<Item = Arc<str>>) {
        let mut spine: Vec<u64> = Vec::new();
        for key in keys {
            let i = self.allocate(key);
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
            self.ids.remove(&n.key);
        }
    }
    pub fn move_row(&mut self, from: usize, to: usize) {
        assert!(from < self.len() && to < self.len());
        if let Some(i) = self.detach(from) {
            self.attach(to, i);
        }
    }
    fn at(&self, mut k: usize) -> Link {
        let mut p = self.root;
        while let Some(i) = p {
            let n = &self.nodes[&i];
            let len = self.count(n.left);
            if k == len {
                return p;
            }
            if k < len {
                p = n.left
            } else {
                k -= len + 1;
                p = n.right
            }
        }
        None
    }
    pub fn key(&self, index: usize) -> Option<&str> {
        Some(&self.nodes[&self.at(index)?].key)
    }
    pub fn position(&self, key: &str) -> Option<usize> {
        let mut i = *self.ids.get(key)?;
        let mut rank = self.count(self.nodes[&i].left);
        while let Some(parent) = self.nodes[&i].parent {
            let n = &self.nodes[&parent];
            if n.right == Some(i) {
                rank += 1 + self.count(n.left)
            }
            i = parent;
        }
        Some(rank)
    }
    pub fn measure(&mut self, index: usize, mut height: f64) {
        let mut p = self.at(index);
        while let Some(i) = p {
            let n = &self.nodes[&i];
            p = n.parent;
            self.update(i, n.left, n.right, height);
            height = p.map_or(0., |j| self.height(j));
        }
    }
    pub fn row_height(&self, index: usize) -> f64 {
        self.at(index).map_or(0., |i| self.height(i))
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
                sum += self.sum(n.left) + self.height(i);
                count -= len + 1;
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
                if y < self.height(i) {
                    break;
                }
                rank += 1;
                y -= self.height(i);
                p = n.right;
            }
        }
        rank
    }
}
