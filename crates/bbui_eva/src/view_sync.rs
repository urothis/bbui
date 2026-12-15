//! Change aware helpers for package owned semantic and retained child views.

use bbui_core::{UiComponentSummaryCache, UiEnabled, UiNode, UiVisible};
use bbui_layout::UiLayoutResult;
use bevy_ecs::prelude::*;
use bevy_ecs::{change_detection::Tick, component::ComponentId};
use std::collections::HashMap;

#[derive(Resource, Default)]
pub(crate) struct ViewSyncGate(HashMap<&'static str, (Tick, UiComponentSummaryCache)>);

/// Skip full owner scans while neither the model nor its layout changed.
/// Each retained child view has its own clock because several views can share a model.
pub(crate) fn view_inputs_changed<T: Component>(world: &mut World, view: &'static str) -> bool {
    world.init_resource::<ViewSyncGate>();
    let model: ComponentId = world.register_component::<T>();
    let layout: ComponentId = world.register_component::<UiLayoutResult>();
    let node: ComponentId = world.register_component::<UiNode>();
    world.resource_scope(|world, mut gate: Mut<ViewSyncGate>| {
        let first = !gate.0.contains_key(view);
        let entry = gate
            .0
            .entry(view)
            .or_insert_with(|| (world.read_change_tick(), UiComponentSummaryCache::default()));
        let changed = first
            || entry.1.changed_since(world, &[model, layout], entry.0)
            || world.removed_with_id(model).next().is_some()
            || world.removed_with_id(layout).next().is_some()
            || world.removed_with_id(node).next().is_some();
        entry.0 = world.read_change_tick();
        changed
    })
}

pub(crate) fn component_changed_tick<T: Component>(world: &World, entity: Entity) -> Option<u32> {
    let component_id = world.components().component_id::<T>()?;
    world
        .get_entity(entity)
        .ok()?
        .get_change_ticks_by_id(component_id)
        .map(|ticks| ticks.changed.get())
}

pub(crate) fn set_enabled(world: &mut World, entity: Entity, enabled: bool) {
    if world
        .get::<UiEnabled>(entity)
        .is_some_and(|state| state.0 == enabled)
    {
        return;
    }
    world.entity_mut(entity).insert(UiEnabled(enabled));
}

pub(crate) fn set_visible(world: &mut World, entity: Entity, visible: bool) {
    if world
        .get::<UiVisible>(entity)
        .is_some_and(|state| state.0 == visible)
    {
        return;
    }
    world.entity_mut(entity).insert(UiVisible(visible));
}

pub(crate) fn set_layout_result(world: &mut World, entity: Entity, layout: UiLayoutResult) {
    if world.get::<UiLayoutResult>(entity) != Some(&layout) {
        world.entity_mut(entity).insert(layout);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Component)]
    #[component(summary_tick)]
    struct Model(u8);

    #[test]
    fn view_gate_skips_idle_and_detects_mutation_and_removal() {
        let mut world = World::new();
        let entity = world.spawn(Model(0)).id();
        assert!(view_inputs_changed::<Model>(&mut world, "test"));
        world.increment_change_tick();
        assert!(!view_inputs_changed::<Model>(&mut world, "test"));
        world.increment_change_tick();
        world.get_mut::<Model>(entity).unwrap().0 = 1;
        assert!(view_inputs_changed::<Model>(&mut world, "test"));
        world.increment_change_tick();
        assert!(!view_inputs_changed::<Model>(&mut world, "test"));
        world.increment_change_tick();
        world.entity_mut(entity).remove::<Model>();
        assert!(view_inputs_changed::<Model>(&mut world, "test"));
    }
}
