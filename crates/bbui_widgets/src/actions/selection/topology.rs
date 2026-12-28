//! Rebase logical endpoints when reconciliation changes the mounted text.
use super::*;

/// A short text context disambiguates endpoints when a streaming part
/// becomes several formatted leaves. Never match across part IDs.
#[derive(Debug)]
pub(super) struct Bookmark {
    part: u64,
    local: usize,
    offset: usize,
    before: String,
    after: String,
}
impl Bookmark {
    pub(super) fn capture(world: &World, leaves: &[Leaf], p: Point) -> Option<Self> {
        let leaf = leaves.iter().find(|l| l.row == p.0 && l.index == p.1)?;
        let (part, local) = leaf.part?;
        let text = world.get::<TextBuffer>(leaf.entity)?.as_str();
        let offset = text.floor_char_boundary(p.2.min(text.len()));
        Some(Self {
            part,
            local,
            offset,
            before: text[text.ceil_char_boundary(offset.saturating_sub(32))..offset].to_owned(),
            after: text[offset..text.floor_char_boundary((offset + 32).min(text.len()))].to_owned(),
        })
    }
    fn resolve(&self, world: &World, leaves: &[Leaf]) -> Option<Point> {
        let mut best = None;
        for leaf in leaves {
            let Some((id, local)) = leaf.part else {
                continue;
            };
            if id != self.part {
                continue;
            }
            let text = world.get::<TextBuffer>(leaf.entity)?.as_str();
            let left = self.before.as_str();
            let right = self.after.as_str();
            if local == self.local
                && text.get(..self.offset).is_some_and(|s| s.ends_with(left))
                && text[self.offset..].starts_with(right)
            {
                return Some(leaf.point(self.offset));
            }
            let candidates = left
                .char_indices()
                .rev()
                .take(12)
                .last()
                .map(|(i, _)| &left[i..])
                .unwrap_or("");
            let suffix = &right[..right.char_indices().nth(12).map_or(right.len(), |v| v.0)];
            for (pattern, advance) in [(candidates, candidates.len()), (suffix, 0)] {
                if pattern.is_empty() {
                    continue;
                }
                for (i, _) in text.match_indices(pattern) {
                    let at = i + advance;
                    let score = usize::from(!left.is_empty() && text[..at].ends_with(left))
                        + usize::from(!right.is_empty() && text[at..].starts_with(right));
                    let rank = (
                        score,
                        pattern.len(),
                        std::cmp::Reverse(local.abs_diff(self.local)),
                        std::cmp::Reverse(at.abs_diff(self.offset)),
                    );
                    if best.is_none_or(|(prev, _)| rank > prev) {
                        best = Some((rank, leaf.point(at)));
                    }
                }
            }
        }
        best.map(|(_, p)| p)
    }
}

impl SelectionModel {
    fn rebase(
        &self,
        world: &World,
        current: &[Leaf],
        p: Point,
        bookmark: &Option<Bookmark>,
    ) -> Option<Point> {
        let leaf = if let Some(source) = self.scope.and_then(|root| world.get::<RowSource>(root)) {
            let row = match (&self.keys, &source.keys) {
                (Some(old), Some(new)) => new.position(old.id(p.0)?)?,
                (None, None) if p.0 < source.count => p.0,
                _ => return None,
            };
            let Some(leaf) = current.iter().find(|l| l.row == row && l.index == p.1) else {
                // The endpoint need not be mounted.
                return Some((row, p.1, p.2));
            };
            leaf
        } else {
            if let Some(b) = bookmark
                && let Some(point) = b.resolve(world, current)
            {
                return Some(point);
            }
            let old = self
                .leaves
                .iter()
                .find(|l| l.row == p.0 && l.index == p.1)?;
            current
                .iter()
                .find(|l| l.entity == old.entity && l.part.map(|v| v.0) == old.part.map(|v| v.0))
                .or_else(|| {
                    current
                        .iter()
                        .find(|l| old.part.is_some() && old.part == l.part)
                })?
        };
        let text = world.get::<TextBuffer>(leaf.entity)?.as_str();
        Some(leaf.point(text.floor_char_boundary(p.2.min(text.len()))))
    }

    pub(super) fn refresh_model(&mut self, world: &mut World, w: Entity) -> bool {
        let changed = self.cache.changed_since(world, &self.columns, self.last);
        self.last = world.read_change_tick();
        let lost = world.get::<SelectableText>(self.owner).is_none();
        if !changed && !lost {
            return true;
        }
        if self.scope.is_none() && lost {
            return false;
        }
        let current = collect(world, self.scope, self.owner);
        let (Some(anchor), Some(end)) = (
            self.rebase(world, &current, self.anchor, &self.bookmarks[0]),
            self.rebase(world, &current, self.end, &self.bookmarks[1]),
        ) else {
            return false;
        };
        if lost {
            let Some(replacement) = current
                .iter()
                .find(|l| l.row == anchor.0 && l.index == anchor.1)
            else {
                return false;
            };
            self.owner = replacement.entity;
            if let Some(mut focus) = world.get_resource_mut::<bbui_core::UiFocus>() {
                let state = focus.state_mut(w);
                if state.focused.is_none() {
                    state.focused = Some(self.owner);
                }
            }
        }
        if current != self.leaves {
            self.clear(world);
            self.leaves = current;
        }
        self.keys = self
            .scope
            .and_then(|root| world.get::<RowSource>(root))
            .and_then(|s| s.keys.clone());
        self.anchor = anchor;
        self.extend(world, end);
        true
    }
}

pub(in crate::actions) fn refresh(world: &mut World) {
    let windows: Vec<_> = world
        .resource::<WidgetInteractionState>()
        .selections
        .iter()
        .filter_map(|(&w, s)| {
            (s.cache.changed_since_readonly(world, s.last)
                || world.get::<SelectableText>(s.owner).is_none())
            .then_some(w)
        })
        .collect();
    for w in windows {
        if let Some(mut model) = take(world, w) {
            if model.refresh_model(world, w) {
                put(world, w, model)
            } else {
                model.clear(world);
            }
        }
    }
}
