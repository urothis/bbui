//! Shared change journal for work that can be limited to affected UI entities.

use std::collections::HashSet;

use bevy_ecs::{
    change_detection::Tick, component::ComponentId, entity::Entity, resource::Resource,
    storage::TableId, world::World,
};

/// Caches the table columns relevant to a fixed set of component IDs.
/// New archetype tables are indexed once when they appear; idle checks touch
/// only columns that can contain the tracked components.
#[derive(Debug, Default)]
pub struct UiComponentSummaryCache {
    table_count: usize,
    columns: Vec<(TableId, ComponentId)>,
}

impl UiComponentSummaryCache {
    pub fn changed_since(&mut self, world: &World, components: &[ComponentId], last: Tick) -> bool {
        let tables = &world.storages().tables;
        for index in self.table_count..tables.len() {
            let id = TableId::from_usize(index);
            if let Some(table) = tables.get(id) {
                self.columns.extend(
                    components
                        .iter()
                        .copied()
                        .filter(|component| table.has_column(*component))
                        .map(|component| (id, component)),
                );
            }
        }
        self.table_count = tables.len();
        self.changed_since_readonly(world, last)
    }

    /// Read the existing index without mutation. A newly created table is
    /// conservatively treated as changed until the next mutable refresh.
    pub fn changed_since_readonly(&self, world: &World, last: Tick) -> bool {
        let tables = &world.storages().tables;
        if tables.len() != self.table_count {
            return true;
        }
        let now = world.read_change_tick();
        self.columns.iter().any(|(id, component)| {
            tables.get(*id).is_some_and(|table| {
                table
                    .get_summary_tick(*component)
                    .is_none_or(|summary| summary.get().is_newer_than(last, now))
            })
        })
    }
}

/// Checks table summary ticks without visiting unchanged component instances.
/// Returns true for a tracked column without a summary tick so callers remain correct.
pub fn ui_components_changed_since(world: &World, components: &[ComponentId], last: Tick) -> bool {
    let now = world.read_change_tick();
    world.storages().tables.iter().any(|table| {
        components.iter().any(|component| {
            table.has_column(*component)
                && table
                    .get_summary_tick(*component)
                    .is_none_or(|summary| summary.get().is_newer_than(last, now))
        })
    })
}

/// A subsystem that consumes UI invalidations independently of other subsystems.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiDirtyDomain {
    Style,
    Layout,
    TextMeasure,
    TextLayout,
    TextSync,
    Paint,
    Render,
    HitTest,
    Accessibility,
    Preview,
}

#[derive(Debug, Default)]
struct DirtySet {
    all: bool,
    entities: HashSet<Entity>,
    generation: u64,
}

/// Changes pending for one subsystem. `all` means its complete view must be rebuilt.
#[derive(Debug, Default)]
pub struct UiDirtyBatch {
    pub all: bool,
    pub entities: HashSet<Entity>,
    pub generation: u64,
}

impl UiDirtyBatch {
    pub fn is_empty(&self) -> bool {
        !self.all && self.entities.is_empty()
    }
}

/// Central change journal. A subsystem drains only its own domain, so one
/// consumer cannot hide a change from another.
///
/// Producers should mark the entity at the point of mutation. Systems that
/// accept direct public ECS component writes also collect Bevy change ticks
/// into this journal before consuming it.
#[derive(Resource, Debug, Default)]
pub struct UiDirty {
    watch: Option<Entity>,
    recent: std::collections::VecDeque<Invalidation>,
    style: DirtySet,
    layout: DirtySet,
    text_measure: DirtySet,
    text_layout: DirtySet,
    text_sync: DirtySet,
    paint: DirtySet,
    render: DirtySet,
    hit_test: DirtySet,
    accessibility: DirtySet,
    preview: DirtySet,
}

#[derive(Clone, Copy, Debug)]
pub struct Invalidation {
    pub domain: UiDirtyDomain,
    pub global: bool,
    pub caller: &'static std::panic::Location<'static>,
}

impl UiDirty {
    /// Track only the inspected entity and global invalidations. Draining a domain
    /// does not consume this small, independent diagnostic history.
    pub fn watch(&mut self, entity: Option<Entity>) {
        if self.watch != entity {
            self.watch = entity;
            self.recent.clear();
        }
    }
    pub fn recent(&self, entity: Entity) -> impl Iterator<Item = &Invalidation> {
        self.recent
            .iter()
            .filter(move |_| self.watch == Some(entity))
    }
    #[track_caller]
    fn trace(&mut self, domain: UiDirtyDomain, global: bool) {
        let caller = std::panic::Location::caller();
        if self.recent.front().is_some_and(|entry| {
            entry.domain == domain && entry.caller == caller && entry.global == global
        }) {
            return;
        }
        self.recent.truncate(7);
        self.recent.push_front(Invalidation {
            domain,
            global,
            caller,
        });
    }

    fn set_mut(&mut self, domain: UiDirtyDomain) -> &mut DirtySet {
        match domain {
            UiDirtyDomain::Style => &mut self.style,
            UiDirtyDomain::Layout => &mut self.layout,
            UiDirtyDomain::TextMeasure => &mut self.text_measure,
            UiDirtyDomain::TextLayout => &mut self.text_layout,
            UiDirtyDomain::TextSync => &mut self.text_sync,
            UiDirtyDomain::Paint => &mut self.paint,
            UiDirtyDomain::Render => &mut self.render,
            UiDirtyDomain::HitTest => &mut self.hit_test,
            UiDirtyDomain::Accessibility => &mut self.accessibility,
            UiDirtyDomain::Preview => &mut self.preview,
        }
    }

    #[track_caller]
    pub fn mark(&mut self, domain: UiDirtyDomain, entity: Entity) {
        if self.watch == Some(entity) {
            self.trace(domain, false);
        }
        let set = self.set_mut(domain);
        if !set.all && set.entities.insert(entity) {
            set.generation = set.generation.wrapping_add(1);
        }
    }

    #[track_caller]
    pub fn mark_all(&mut self, domain: UiDirtyDomain) {
        if self.watch.is_some() {
            self.trace(domain, true);
        }
        let set = self.set_mut(domain);
        if !set.all {
            set.all = true;
            set.entities.clear();
            set.generation = set.generation.wrapping_add(1);
        }
    }

    pub fn generation(&self, domain: UiDirtyDomain) -> u64 {
        match domain {
            UiDirtyDomain::Style => self.style.generation,
            UiDirtyDomain::Layout => self.layout.generation,
            UiDirtyDomain::TextMeasure => self.text_measure.generation,
            UiDirtyDomain::TextLayout => self.text_layout.generation,
            UiDirtyDomain::TextSync => self.text_sync.generation,
            UiDirtyDomain::Paint => self.paint.generation,
            UiDirtyDomain::Render => self.render.generation,
            UiDirtyDomain::HitTest => self.hit_test.generation,
            UiDirtyDomain::Accessibility => self.accessibility.generation,
            UiDirtyDomain::Preview => self.preview.generation,
        }
    }

    /// Whether a domain already needs this entity or a complete refresh.
    pub fn is_marked(&self, domain: UiDirtyDomain, entity: Entity) -> bool {
        let set = match domain {
            UiDirtyDomain::Style => &self.style,
            UiDirtyDomain::Layout => &self.layout,
            UiDirtyDomain::TextMeasure => &self.text_measure,
            UiDirtyDomain::TextLayout => &self.text_layout,
            UiDirtyDomain::TextSync => &self.text_sync,
            UiDirtyDomain::Paint => &self.paint,
            UiDirtyDomain::Render => &self.render,
            UiDirtyDomain::HitTest => &self.hit_test,
            UiDirtyDomain::Accessibility => &self.accessibility,
            UiDirtyDomain::Preview => &self.preview,
        };
        set.all || set.entities.contains(&entity)
    }

    pub fn take(&mut self, domain: UiDirtyDomain) -> UiDirtyBatch {
        let set = self.set_mut(domain);
        UiDirtyBatch {
            all: std::mem::take(&mut set.all),
            entities: std::mem::take(&mut set.entities),
            generation: set.generation,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::component::Component;

    #[derive(Component)]
    #[component(summary_tick)]
    struct Tracked(u8);

    #[derive(Component)]
    struct Extra;

    #[test]
    fn cached_summary_detects_changes_in_new_tables() {
        let mut world = World::new();
        let component = world.register_component::<Tracked>();
        let mut cache = UiComponentSummaryCache::default();
        let before_spawn = world.read_change_tick();
        world.increment_change_tick();
        let first = world.spawn(Tracked(0)).id();
        assert!(cache.changed_since(&world, &[component], before_spawn));
        let idle = world.read_change_tick();
        world.increment_change_tick();
        assert!(!cache.changed_since(&world, &[component], idle));
        world.get_mut::<Tracked>(first).unwrap().0 = 1;
        assert!(cache.changed_since(&world, &[component], idle));
        let before_new_table = world.read_change_tick();
        world.increment_change_tick();
        world.spawn((Tracked(2), Extra));
        assert!(cache.changed_since(&world, &[component], before_new_table));
    }

    #[test]
    fn consumers_do_not_steal_each_others_changes() {
        let mut dirty = UiDirty::default();
        let entity = Entity::from_bits(1);
        dirty.mark(UiDirtyDomain::Style, entity);
        dirty.mark(UiDirtyDomain::Paint, entity);
        dirty.mark(UiDirtyDomain::Preview, entity);
        assert_eq!(dirty.take(UiDirtyDomain::Style).entities.len(), 1);
        assert_eq!(dirty.take(UiDirtyDomain::Paint).entities.len(), 1);
        assert_eq!(dirty.take(UiDirtyDomain::Preview).entities.len(), 1);
        assert!(dirty.take(UiDirtyDomain::Style).is_empty());
    }

    #[test]
    fn global_change_subsumes_entity_changes() {
        let mut dirty = UiDirty::default();
        dirty.mark(UiDirtyDomain::Style, Entity::from_bits(1));
        dirty.mark_all(UiDirtyDomain::Style);
        let batch = dirty.take(UiDirtyDomain::Style);
        assert!(batch.all);
        assert!(batch.entities.is_empty());
    }
}

#[test]
fn inspector_history_is_scoped_and_survives_consumption() {
    let mut dirty = UiDirty::default();
    let a = Entity::from_bits(1);
    let b = Entity::from_bits(2);
    dirty.watch(Some(a));
    dirty.mark(UiDirtyDomain::Paint, b);
    dirty.mark(UiDirtyDomain::Layout, a);
    dirty.mark_all(UiDirtyDomain::Paint);
    let _ = dirty.take(UiDirtyDomain::Layout);
    assert_eq!(
        dirty.recent(a).map(|v| v.global).collect::<Vec<_>>(),
        vec![true, false]
    );
    dirty.watch(Some(b));
    assert_eq!(dirty.recent(b).count(), 0);
}
