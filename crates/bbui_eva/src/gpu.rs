//! Eva's independently registered GPU material and retained asset cache.

use std::collections::HashMap;

use crate::gpu_paint::EvaDirectPaint;
use bbui_render::{
    ClipRect, CustomMaterial, DrawItem, Primitive, UiPaint, register_ui_paint_material,
};
use bevy::{
    asset::{Asset, Assets, Handle},
    math::Vec4,
    prelude::{App, Entity, Resource, World},
    reflect::TypePath,
    render::{RenderApp, render_resource::AsBindGroup},
    shader::ShaderRef,
    ui_render::prelude::UiMaterial,
};
use bevy_ecs::prelude::{Changed, Commands, Query, RemovedComponents, ResMut, With};

pub(crate) mod scope;

#[derive(Asset, AsBindGroup, Clone, Debug, PartialEq, TypePath)]
pub struct EvaGpuMaterial {
    #[uniform(0)]
    pub(crate) parameters: Vec4,
    #[uniform(1)]
    pub(crate) pointer: Vec4,
    #[uniform(2)]
    pub(crate) background: Vec4,
    #[uniform(3)]
    pub(crate) grid: Vec4,
    #[uniform(4)]
    pub(crate) active: Vec4,
    #[uniform(5)]
    pub(crate) accent: Vec4,
    #[uniform(6)]
    pub(crate) active_end: Vec4,
    #[uniform(7)]
    pub(crate) ripple: Vec4,
    #[uniform(8)]
    pub(crate) active_mid: Vec4,
    #[uniform(9)]
    pub(crate) palette_options: Vec4,
    #[uniform(10)]
    pub(crate) background_mid: Vec4,
    #[uniform(11)]
    pub(crate) background_end: Vec4,
}

impl UiMaterial for EvaGpuMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://bbui_eva/hex_field.wesl".into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct EvaGpuValues {
    pub rect: ClipRect,
    pub parameters: Vec4,
    pub pointer: Vec4,
    pub background: Vec4,
    pub grid: Vec4,
    pub active: Vec4,
    pub accent: Vec4,
    pub active_end: Vec4,
    pub ripple: Vec4,
    pub active_mid: Vec4,
    pub palette_options: Vec4,
    pub background_mid: Vec4,
    pub background_end: Vec4,
}

impl EvaGpuValues {
    fn material(self) -> EvaGpuMaterial {
        EvaGpuMaterial {
            parameters: self.parameters,
            pointer: self.pointer,
            background: self.background,
            grid: self.grid,
            active: self.active,
            accent: self.accent,
            active_end: self.active_end,
            ripple: self.ripple,
            active_mid: self.active_mid,
            palette_options: self.palette_options,
            background_mid: self.background_mid,
            background_end: self.background_end,
        }
    }
}

pub(super) fn valid_clip(rect: ClipRect) -> bool {
    [rect.x, rect.y, rect.width, rect.height]
        .into_iter()
        .all(f32::is_finite)
        && rect.width > 0.0
        && rect.height > 0.0
}

#[derive(Resource, Default)]
struct EvaMaterialCache(HashMap<Entity, HashMap<usize, Handle<EvaGpuMaterial>>>);

/// Declarative `UiPaint` is rendered directly by `bbui_render`, outside keyed
/// widget fragments, so it needs its own package-owned material cache.
#[derive(Resource, Default)]
struct EvaDirectPaintCache(HashMap<Entity, Handle<EvaGpuMaterial>>);

pub(crate) fn register(app: &mut App) {
    app.init_resource::<Assets<EvaGpuMaterial>>()
        .init_resource::<EvaMaterialCache>()
        .init_resource::<EvaDirectPaintCache>();
    if app.get_sub_app(RenderApp).is_some() {
        bevy::asset::embedded_asset!(app, "hex_field.wesl");
        register_ui_paint_material::<EvaGpuMaterial>(app);
    }
    scope::register(app);
}

/// Update the package-owned asset in place so animated uniforms do not rebuild UI nodes.
pub(crate) fn material_primitive(
    world: &mut World,
    owner: Entity,
    slot: usize,
    source: &Primitive,
) -> Option<Primitive> {
    let Primitive::DeferredMaterial { rect, payload } = source else {
        return None;
    };
    let paint = payload
        .downcast_ref::<super::gpu_paint::EvaGpuPaint>()?
        .clone()
        .with_rect(*rect);
    let values = super::gpu_values::gpu_values(&paint)?;
    let existing = world
        .resource::<EvaMaterialCache>()
        .0
        .get(&owner)
        .and_then(|slots| slots.get(&slot))
        .cloned();
    let next = values.material();
    let handle = if let Some(handle) = existing
        && world
            .resource::<Assets<EvaGpuMaterial>>()
            .get(&handle)
            .is_some()
    {
        if world.resource::<Assets<EvaGpuMaterial>>().get(&handle) != Some(&next)
            && let Some(mut material) = world
                .resource_mut::<Assets<EvaGpuMaterial>>()
                .get_mut(&handle)
        {
            *material = next;
        }
        handle
    } else {
        let handle = world.resource_mut::<Assets<EvaGpuMaterial>>().add(next);
        world
            .resource_mut::<EvaMaterialCache>()
            .0
            .entry(owner)
            .or_default()
            .insert(slot, handle.clone());
        handle
    };
    Some(Primitive::CustomMaterial {
        rect: values.rect,
        material: CustomMaterial::new(handle),
    })
}

pub(crate) fn retire_fragment(world: &mut World, owner: Entity) {
    retire_unused(world, owner, &[]);
    scope::retire_unused(world, owner, &[]);
}

fn retire_unused(world: &mut World, owner: Entity, active: &[usize]) {
    let retired = {
        let mut cache = world.resource_mut::<EvaMaterialCache>();
        let Some(slots) = cache.0.get_mut(&owner) else {
            return;
        };
        let mut retired = Vec::new();
        slots.retain(|slot, handle| {
            if active.contains(slot) {
                true
            } else {
                retired.push(handle.clone());
                false
            }
        });
        if slots.is_empty() {
            cache.0.remove(&owner);
        }
        retired
    };
    for handle in retired {
        world
            .resource_mut::<Assets<EvaGpuMaterial>>()
            .remove(handle.id());
    }
}

/// Resolve package GPU recipes while the changed fragment is still local to
/// its painter. Publishing the final primitives once avoids a second display
/// list mutation and a scan of unrelated pending fragments.
pub(crate) fn resolve_fragment_items(world: &mut World, owner: Entity, items: &mut [DrawItem]) {
    let mut active = Vec::new();
    let mut active_scope = Vec::new();
    for (slot, item) in items.iter_mut().enumerate() {
        if let Some(material) = scope::material_primitive(world, owner, slot, &item.primitive) {
            item.primitive = material;
            active_scope.push(slot);
        } else if let Some(material) = material_primitive(world, owner, slot, &item.primitive) {
            item.primitive = material;
            active.push(slot);
        } else if let Primitive::CustomMaterial { material, .. } = &item.primitive
            && world
                .resource::<EvaMaterialCache>()
                .0
                .get(&owner)
                .and_then(|slots| slots.get(&slot))
                .is_some_and(|handle| *material == CustomMaterial::new(handle.clone()))
        {
            active.push(slot);
        }
    }
    retire_unused(world, owner, &active);
    scope::retire_unused(world, owner, &active_scope);
}

#[expect(
    clippy::type_complexity,
    reason = "Bevy filters direct GPU paint by package marker and changed UiPaint"
)]
fn convert_changed_ui_paints(
    mut commands: Commands,
    paints: Query<(Entity, &UiPaint), (With<EvaDirectPaint>, Changed<UiPaint>)>,
    mut removed: RemovedComponents<UiPaint>,
    mut removed_markers: RemovedComponents<EvaDirectPaint>,
    mut cache: ResMut<EvaDirectPaintCache>,
    mut assets: ResMut<Assets<EvaGpuMaterial>>,
) {
    for entity in removed.read().chain(removed_markers.read()) {
        if let Some(handle) = cache.0.remove(&entity) {
            assets.remove(handle.id());
        }
    }
    for (entity, paint) in &paints {
        let Primitive::DeferredMaterial { rect, payload } = &paint.0 else {
            let retained = matches!(&paint.0, Primitive::CustomMaterial { material, .. }
                if cache.0.get(&entity).is_some_and(|handle| *material == CustomMaterial::new(handle.clone())));
            if !retained && let Some(handle) = cache.0.remove(&entity) {
                assets.remove(handle.id());
            }
            continue;
        };
        let Some(values) = payload
            .downcast_ref::<super::gpu_paint::EvaGpuPaint>()
            .cloned()
            .and_then(|source| super::gpu_values::gpu_values(&source.with_rect(*rect)))
        else {
            if let Some(handle) = cache.0.remove(&entity) {
                assets.remove(handle.id());
            }
            continue;
        };
        let next = values.material();
        let handle = match cache.0.get(&entity).cloned() {
            Some(handle) if assets.get(&handle).is_some() => {
                if assets.get(&handle) != Some(&next)
                    && let Some(mut material) = assets.get_mut(&handle)
                {
                    *material = next;
                }
                handle
            }
            _ => {
                let handle = assets.add(next);
                cache.0.insert(entity, handle.clone());
                handle
            }
        };
        commands
            .entity(entity)
            .insert(UiPaint(Primitive::CustomMaterial {
                rect: values.rect,
                material: CustomMaterial::new(handle),
            }));
    }
}

/// Resolve declarative package paint after it changes. Keyed package
/// fragments are resolved at publication and never enter this system.
#[expect(
    clippy::expect_used,
    reason = "EvaPlugin always initializes the direct paint system dependencies"
)]
pub(crate) fn convert_changed_direct_paints(world: &mut World) {
    let has_live_direct_paint = world
        .component_id::<EvaDirectPaint>()
        .and_then(|component| world.storages().sparse_sets.get(component))
        .is_some_and(|paints| !paints.is_empty());
    if has_live_direct_paint || !world.resource::<EvaDirectPaintCache>().0.is_empty() {
        world
            .run_system_cached(convert_changed_ui_paints)
            .expect("Eva direct paint conversion system must be registered");
    }
}

#[cfg(test)]
pub(crate) fn material_snapshots(world: &World, owner: Entity) -> Vec<EvaGpuMaterial> {
    let Some(slots) = world.resource::<EvaMaterialCache>().0.get(&owner) else {
        return Vec::new();
    };
    let mut entries: Vec<_> = slots.iter().collect();
    entries.sort_unstable_by_key(|(slot, _)| **slot);
    let assets = world.resource::<Assets<EvaGpuMaterial>>();
    entries
        .into_iter()
        .filter_map(|(_, handle)| assets.get(handle).cloned())
        .collect()
}

#[cfg(test)]
pub(crate) fn material_handles(world: &World, owner: Entity) -> Vec<Handle<EvaGpuMaterial>> {
    let Some(slots) = world.resource::<EvaMaterialCache>().0.get(&owner) else {
        return Vec::new();
    };
    let mut entries: Vec<_> = slots.iter().collect();
    entries.sort_unstable_by_key(|(slot, _)| **slot);
    entries
        .into_iter()
        .map(|(_, handle)| handle.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_style::Rgba;

    fn tile(fill: Rgba) -> UiPaint {
        UiPaint(super::super::gpu_paint::primitive(
            super::super::gpu_paint::EvaGpuPaint::HexTile {
                rect: ClipRect {
                    x: 0.0,
                    y: 0.0,
                    width: 112.0,
                    height: 97.0,
                },
                fill,
                fill_gradient: None,
                gradient_phase: None,
                outline: Rgba::TRANSPARENT,
                mark_fill: Rgba(0.1, 0.0, 0.0, 1.0),
                mark_outline: Rgba::TRANSPARENT,
                strike: fill,
                border_width: 0.0,
                grain: 0.0,
                bloom_strength: 0.0,
                strike_progress: 1.0,
            },
        ))
    }

    #[test]
    fn declarative_hex_tile_resolves_and_reuses_gpu_material() {
        let mut app = App::new();
        register(&mut app);
        let owner = app
            .world_mut()
            .spawn((tile(Rgba(1.0, 0.2, 0.1, 1.0)), EvaDirectPaint))
            .id();
        let unrelated = app.world_mut().spawn(tile(Rgba(0.2, 0.2, 1.0, 1.0))).id();
        convert_changed_direct_paints(app.world_mut());
        let handle = app.world().resource::<EvaDirectPaintCache>().0[&owner].clone();
        assert!(matches!(
            app.world().get::<UiPaint>(owner).map(|paint| &paint.0),
            Some(Primitive::CustomMaterial { .. })
        ));
        assert!(
            app.world()
                .resource::<Assets<EvaGpuMaterial>>()
                .get(&handle)
                .is_some()
        );
        assert!(matches!(
            app.world().get::<UiPaint>(unrelated).map(|paint| &paint.0),
            Some(Primitive::DeferredMaterial { .. })
        ));

        app.world_mut()
            .entity_mut(owner)
            .insert(tile(Rgba(0.2, 1.0, 0.1, 1.0)));
        convert_changed_direct_paints(app.world_mut());
        assert_eq!(
            app.world().resource::<EvaDirectPaintCache>().0[&owner],
            handle
        );
        assert_eq!(
            app.world()
                .resource::<Assets<EvaGpuMaterial>>()
                .get(&handle)
                .unwrap()
                .active,
            bevy::math::Vec4::new(0.2, 1.0, 0.1, 1.0)
        );

        app.world_mut().entity_mut(owner).remove::<UiPaint>();
        convert_changed_direct_paints(app.world_mut());
        assert!(
            !app.world()
                .resource::<EvaDirectPaintCache>()
                .0
                .contains_key(&owner)
        );
        assert!(
            app.world()
                .resource::<Assets<EvaGpuMaterial>>()
                .get(&handle)
                .is_none()
        );
    }
}
