//! Resolve endpoints by row identity and buffer edit history, never substring matching.
use super::*;
use bbui_text::{AnchorBias, TextAnchor};
use bevy_ecs::change_detection::DetectChangesMut;

#[derive(Debug)]
pub(super) struct Bookmark {
    key: Option<String>,
    anchor: Option<TextAnchor>,
    document: Option<(bbui_text::TextDocument, u64)>,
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
        let document = match entity {
            Some(e) => world.get::<bbui_text::TextDocument>(e).cloned(),
            None => source.and_then(|s| s.document_at(p.0, p.1)),
        };
        let detached = if document.is_none() && scope.is_some() {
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
        let anchor = if let Some(doc) = &document {
            Some(doc.create_anchor(p.2, bias))
        } else {
            entity
                .and_then(|e| world.get_mut::<TextBuffer>(e))
                .map(|mut buf| buf.bypass_change_detection().create_anchor(p.2, bias))
        };
        Some(Self {
            key,
            document: document.map(|doc| {
                let revision = doc.revision();
                (doc, revision)
            }),
            entity,
            anchor,
            detached,
        })
    }
}

impl SelectionModel {
    fn document_changed(&self) -> bool {
        self.bookmarks.iter().flatten().any(|b| {
            b.document
                .as_ref()
                .is_some_and(|(doc, rev)| doc.revision() != *rev)
        })
    }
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
                source.locate(key)?
            } else {
                if !source.positional() || p.0 >= source.count {
                    return None;
                }
                p.0
            };
            let Some(leaf) = current.iter().find(|l| l.row == row && l.index == p.1) else {
                if let Some((doc, _)) = &b.document {
                    if source.document_at(row, p.1).as_ref() != Some(doc) {
                        return None;
                    }
                    return Some((row, p.1, doc.resolve_anchor(b.anchor.as_ref()?)?));
                }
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
        let projected = world.get::<bbui_text::TextDocument>(leaf.entity);
        if let Some((doc, _)) = &b.document {
            if projected != Some(doc) {
                // A finished Assistant part may switch to Markdown. Preserve
                // the range only when the same part still displays the exact text.
                if projected.is_some()
                    || leaf.part.is_none()
                    || world.get::<TextBuffer>(leaf.entity)?.as_str() != doc.text()
                {
                    return None;
                }
            }
            return Some(leaf.point(doc.resolve_anchor(b.anchor.as_ref()?)?));
        }
        let buf = world.get::<TextBuffer>(leaf.entity)?;
        if b.entity == Some(leaf.entity) {
            return Some(leaf.point(buf.resolve_anchor(b.anchor.as_ref()?)?));
        }
        (b.detached.as_deref() == Some(buf.as_str())).then_some(leaf.point(p.2))
    }

    pub(super) fn refresh_model(&mut self, world: &mut World, w: Entity) -> bool {
        let changed =
            self.document_changed() || self.cache.changed_since(world, &self.columns, self.last);
        self.last = world.read_change_tick();
        let lost = world.get::<SelectableText>(self.owner).is_none()
            && world.get::<RowSource>(self.owner).is_none();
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
        if lost || self.scope == Some(self.owner) {
            let previous = self.owner;
            let replacement = current
                .iter()
                .find(|l| l.row == anchor.0 && l.index == anchor.1)
                .map(|l| l.entity)
                .or_else(|| {
                    self.scope
                        .filter(|&root| world.get::<RowSource>(root).is_some())
                });
            let Some(owner) = replacement else {
                return false;
            };
            self.owner = owner;
            if let Some(mut focus) = world.get_resource_mut::<bbui_core::UiFocus>() {
                let state = focus.state_mut(w);
                if state.focused.is_none() || state.focused == Some(previous) {
                    state.focused = Some(owner);
                }
            }
        }
        if current != self.leaves {
            self.clear(world);
            self.leaves = current;
        }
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
            (s.document_changed()
                || s.cache.changed_since_readonly(world, s.last)
                || (world.get::<SelectableText>(s.owner).is_none()
                    && world.get::<RowSource>(s.owner).is_none()))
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
