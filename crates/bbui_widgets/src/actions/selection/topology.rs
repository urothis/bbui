//! Both mounted and virtual endpoints refer to document bytes. Markdown
//! segments translate between the source and the shaped paragraph.
use super::*;
use crate::document::SourceMap;
use bbui_text::{AnchorBias, TextAnchor, TextDocument};

#[derive(Debug)]
pub(super) struct Bookmark {
    key: Option<String>,
    document: TextDocument,
    revision: u64,
    anchor: TextAnchor,
    mapped: bool,
}
impl Bookmark {
    pub(super) fn capture(
        world: &World,
        scope: Option<Entity>,
        leaves: &[Leaf],
        p: Point,
        start: bool,
    ) -> Option<Self> {
        let source = scope.and_then(|root| world.get::<RowSource>(root));
        let key = source.and_then(|s| s.key_at(p.0));
        let (label, map) =
            if let Some(leaf) = leaves.iter().find(|l| l.row == p.0 && l.index == p.1) {
                (
                    world.get::<TextDocument>(leaf.entity)?.clone(),
                    world.get::<SourceMap>(leaf.entity).cloned(),
                )
            } else {
                source?.document_at(p.0, p.1)?
            };
        let (document, offset, mapped) = if let Some(map) = map
            && let Some(at) = map.source_byte(p.2, start)
        {
            (map.source, at, true)
        } else {
            (label, p.2, false)
        };
        let anchor = document.create_anchor(
            offset,
            if start {
                AnchorBias::After
            } else {
                AnchorBias::Before
            },
        );
        Some(Self {
            key,
            anchor,
            mapped,
            revision: document.revision(),
            document,
        })
    }
    fn resolve(&self, doc: &TextDocument, map: Option<&SourceMap>, at: usize) -> Option<usize> {
        if self.mapped {
            let map = map?;
            if !self.document.same_source(&map.source) {
                return None;
            }
            map.display_byte(at)
        } else {
            self.document.same_source(doc).then_some(at)
        }
    }
}
impl SelectionModel {
    fn document_changed(&self) -> bool {
        self.bookmarks
            .iter()
            .flatten()
            .any(|b| b.document.revision() != b.revision)
    }
    fn rebase(
        &self,
        world: &World,
        current: &[Leaf],
        p: Point,
        bookmark: &Option<Bookmark>,
    ) -> Option<Point> {
        let b = bookmark.as_ref()?;
        let at = b.document.resolve_anchor(&b.anchor)?;
        let source = self.scope.and_then(|root| world.get::<RowSource>(root));
        let row = match source {
            Some(source) => source.locate(b.key.as_ref()?)?,
            None => p.0,
        };
        let old = self.leaves.iter().find(|l| l.row == p.0 && l.index == p.1);
        let mut mounted = false;
        for leaf in current.iter().filter(|leaf| leaf.row == row) {
            mounted = true;
            let eligible = if source.is_some() {
                leaf.index == p.1 || b.mapped
            } else if let Some(old) = old {
                if let Some((part, index)) = old.part {
                    leaf.part
                        .is_some_and(|(id, i)| id == part && (index == i || b.mapped))
                } else {
                    leaf.entity == old.entity || b.mapped
                }
            } else {
                false
            };
            if eligible
                && let Some(doc) = world.get::<TextDocument>(leaf.entity)
                && let Some(byte) = b.resolve(doc, world.get::<SourceMap>(leaf.entity), at)
            {
                return Some(leaf.point(byte));
            }
        }
        if mounted {
            return None;
        }
        let source = source?;
        let docs = source.documents(row);
        // An evicted fixed page keeps its logical bookmark while reloading.
        if docs.is_empty() && source.fragments(row).is_none() {
            return Some((row, p.1, p.2));
        }
        docs.into_iter()
            .enumerate()
            .find_map(|(index, (doc, map))| {
                if index != p.1 && !b.mapped {
                    return None;
                }
                Some((row, index, b.resolve(&doc, map.as_ref(), at)?))
            })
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
