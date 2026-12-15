//! Change aware helpers for package owned semantic and retained child views.

use bbui_core::{UiEnabled, UiVisible};
use bbui_layout::UiLayoutResult;
use bevy_ecs::prelude::*;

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
