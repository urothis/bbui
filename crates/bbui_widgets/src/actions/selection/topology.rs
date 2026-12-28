//! Resolve endpoints by row identity and buffer edit history, never substring matching.
use super::*;
use bbui_text::{AnchorBias, TextAnchor};
use bevy_ecs::change_detection::DetectChangesMut;

#[derive(Debug)]
pub(super) struct Bookmark {
    pub(super) key: Option<String>,
    anchor: Option<TextAnchor>,
    entity: Option<Entity>,
    // A remounted row has a fresh buffer. Accept its offset only if its
    // entire leaf is identical to the selected version.
    detached: Option<String>,
}
impl Bookmark {
    pub(super) fn capture(
        world: &mut World,
        scope: Option<Entity>,
        leaves: &[Leaf],
        p: Point,
        start: bool,
    ) -> Option<Self> {
        let source = scope.and_then(|root| world.get::<RowSource>(root));
        let key = source.and_then(|s| s.key_at(p.0));
        let entity = leaves
            .iter()
            .find(|l| l.row == p.0 && l.index == p.1)
            .map(|l| l.entity);
        let detached = if scope.is_some() {
            if let Some(e) = entity {
                Some(world.get::<TextBuffer>(e)?.as_str().to_owned())
            } else {
                source?.fragments(p.0).into_iter().nth(p.1).map(|v| v.0)
            }
        } else {
            None
        };
        let bias = if start {
            AnchorBias::After
        } else {
            AnchorBias::Before
        };
        let anchor = entity
            .and_then(|e| world.get_mut::<TextBuffer>(e))
            .map(|mut buf| buf.bypass_change_detection().create_anchor(p.2, bias));
        Some(Self {
            key,
            entity,
            anchor,
            detached,
        })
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
        let b = bookmark.as_ref()?;
        let leaf = if let Some(source) = self.scope.and_then(|root| world.get::<RowSource>(root)) {
            let row = if let Some(key) = &b.key {
                source.locate(key, p.0)?
            } else {
                match (&self.keys, &source.keys) {
                    (Some(old), Some(new)) => new.position(old.id(p.0)?)?,
                    (None, None) if p.0 < source.count => p.0,
                    _ => return None,
                }
            };
            let Some(leaf) = current.iter().find(|l| l.row == row && l.index == p.1) else {
                let text = source.fragments(row).into_iter().nth(p.1)?.0;
                return (Some(&text) == b.detached.as_ref()).then_some((row, p.1, p.2));
            };
            leaf
        } else {
            let old = self
                .leaves
                .iter()
                .find(|l| l.row == p.0 && l.index == p.1)?;
            current
                .iter()
                .find(|l| l.entity == old.entity && l.part == old.part)
                .or_else(|| {
                    current
                        .iter()
                        .find(|l| old.part.is_some() && old.part == l.part)
                })?
        };
        let buf = world.get::<TextBuffer>(leaf.entity)?;
        if b.entity == Some(leaf.entity) {
            return Some(leaf.point(buf.resolve_anchor(b.anchor.as_ref()?)?));
        }
        (b.detached.as_deref() == Some(buf.as_str())).then_some(leaf.point(p.2))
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
