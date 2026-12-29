//! Position-ordered treap. A splice shifts a whole suffix by tagging its
//! root. Only anchors in the replacement need individual affinity decisions.
use super::{AnchorBias, TextRange, transform};
use std::{
    collections::HashMap,
    hash::{BuildHasher, RandomState},
};
type Link = Option<usize>;
#[derive(Debug)]
struct Node {
    at: usize,
    bias: AnchorBias,
    priority: u64,
    parent: Link,
    left: Link,
    right: Link,
    delta: isize,
}
#[derive(Debug, Default)]
pub(super) struct Positions {
    root: Link,
    nodes: HashMap<usize, Node>,
    random: RandomState,
}
impl Positions {
    fn shift(&mut self, root: Link, delta: isize) {
        if let Some(i) = root
            && let Some(node) = self.nodes.get_mut(&i)
        {
            node.at = node.at.saturating_add_signed(delta);
            node.delta += delta;
        }
    }
    fn push(&mut self, i: usize) {
        let n = &self.nodes[&i];
        let (a, b, d) = (n.left, n.right, n.delta);
        if d != 0 {
            self.shift(a, d);
            self.shift(b, d);
            if let Some(node) = self.nodes.get_mut(&i) {
                node.delta = 0;
            }
        }
    }
    fn link(&mut self, i: usize, left: bool, child: Link) {
        if let Some(n) = self.nodes.get_mut(&i) {
            if left {
                n.left = child;
            } else {
                n.right = child;
            }
        }
        if let Some(j) = child
            && let Some(n) = self.nodes.get_mut(&j)
        {
            n.parent = Some(i);
        }
    }
    fn root(&mut self, p: Link) {
        self.root = p;
        if let Some(i) = p
            && let Some(n) = self.nodes.get_mut(&i)
        {
            n.parent = None;
        }
    }
    fn split(&mut self, p: Link, key: (usize, usize)) -> (Link, Link) {
        let Some(i) = p else { return (None, None) };
        self.push(i);
        let node = &self.nodes[&i];
        if (node.at, i) < key {
            let (l, r) = self.split(node.right, key);
            self.link(i, false, l);
            (p, r)
        } else {
            let (l, r) = self.split(node.left, key);
            self.link(i, true, r);
            (l, p)
        }
    }
    fn join(&mut self, l: Link, r: Link) -> Link {
        let (Some(i), Some(j)) = (l, r) else {
            return l.or(r);
        };
        if self.nodes[&i].priority > self.nodes[&j].priority {
            self.push(i);
            let t = self.join(self.nodes[&i].right, r);
            self.link(i, false, t);
            l
        } else {
            self.push(j);
            let t = self.join(l, self.nodes[&j].left);
            self.link(j, true, t);
            r
        }
    }
    pub(super) fn insert(&mut self, id: usize, (at, bias): (usize, AnchorBias)) {
        let (l, r) = self.split(self.root, (at, id));
        self.nodes.insert(
            id,
            Node {
                at,
                bias,
                priority: self.random.hash_one(id),
                left: None,
                right: None,
                parent: None,
                delta: 0,
            },
        );
        let a = self.join(l, Some(id));
        let root = self.join(a, r);
        self.root(root);
    }
    pub(super) fn position(&self, id: usize) -> Option<usize> {
        let n = self.nodes.get(&id)?;
        let (mut parent, mut delta) = (n.parent, 0isize);
        while let Some(i) = parent {
            let p = &self.nodes[&i];
            delta += p.delta;
            parent = p.parent;
        }
        n.at.checked_add_signed(delta)
    }
    pub(super) fn remove(&mut self, id: usize) {
        let Some(at) = self.position(id) else { return };
        let (l, r) = self.split(self.root, (at, id));
        let (_, r) = self.split(r, (at, id + 1));
        self.nodes.remove(&id);
        let root = self.join(l, r);
        self.root(root);
    }
    pub(super) fn splice(&mut self, range: TextRange, inserted: usize, text: &str) {
        // Combining sequences, emoji joiners and regional-indicator parity can
        // propagate past the seam. An ASCII starter breaks that dependency.
        let tail = &text[range.start + inserted..];
        let extra: usize = tail
            .chars()
            .take_while(|c| !c.is_ascii())
            .map(char::len_utf8)
            .sum();
        let (l, r) = self.split(self.root, (range.start, 0));
        let (middle, r) = self.split(r, (range.end + extra, usize::MAX));
        self.shift(r, inserted as isize - range.len() as isize);
        let root = self.join(l, r);
        self.root(root);
        let mut stack = Vec::new();
        stack.extend(middle);
        while let Some(i) = stack.pop() {
            self.push(i);
            if let Some(n) = self.nodes.remove(&i) {
                stack.extend(n.left);
                stack.extend(n.right);
                self.insert(i, (transform(n.at, n.bias, range, inserted, text), n.bias));
            }
        }
    }
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.nodes.len()
    }
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}
