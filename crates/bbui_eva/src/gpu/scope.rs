//! One retained GPU material per Scope trace. The shader evaluates the
//! published 240-sample polyline without per-frame CPU tessellation.

use std::collections::HashMap;

use bbui_render::{CustomMaterial, Primitive, register_ui_paint_material};
use bbui_style::Rgba;
use bevy::{
    asset::{Asset, Assets, Handle},
    math::Vec4,
    prelude::{App, Entity, Resource, World},
    reflect::TypePath,
    render::{RenderApp, render_resource::AsBindGroup},
    shader::ShaderRef,
    ui_render::prelude::UiMaterial,
};

#[derive(Asset, AsBindGroup, Clone, Debug, PartialEq, TypePath)]
pub(crate) struct ScopeTraceMaterial {
    #[uniform(0)]
    wave: Vec4,
    #[uniform(1)]
    motion: Vec4,
    #[uniform(2)]
    start_color: Vec4,
    #[uniform(3)]
    end_color: Vec4,
}

impl UiMaterial for ScopeTraceMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://bbui_eva/gpu/scope_trace.wesl".into()
    }
}

fn color(color: Rgba) -> Vec4 {
    Vec4::new(color.0, color.1, color.2, color.3)
}

impl ScopeTraceMaterial {
    pub(crate) fn vertical(mut self) -> Self {
        // Keep the same retained material and use a disjoint shader mode.
        self.motion.z += 100.0;
        self
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "source wave, motion, and color are independent uniforms"
    )]
    pub(crate) fn new(
        offset_radians: f32,
        frequency_ratio: f32,
        amplitude: f32,
        loss: f32,
        loss_phase: f32,
        noise_time: f32,
        channel_index: usize,
        jitter: f32,
        start_color: Rgba,
        end_color: Rgba,
    ) -> Self {
        Self {
            wave: Vec4::new(offset_radians, frequency_ratio, amplitude, loss),
            motion: Vec4::new(loss_phase, noise_time, channel_index as f32, jitter),
            start_color: color(start_color),
            end_color: color(end_color),
        }
    }
}

#[derive(Resource, Default)]
struct ScopeMaterialCache(HashMap<Entity, HashMap<usize, Handle<ScopeTraceMaterial>>>);

pub(super) fn register(app: &mut App) {
    app.init_resource::<Assets<ScopeTraceMaterial>>()
        .init_resource::<ScopeMaterialCache>();
    if app.get_sub_app(RenderApp).is_some() {
        bevy::asset::embedded_asset!(app, "scope_trace.wesl");
        register_ui_paint_material::<ScopeTraceMaterial>(app);
    }
}

pub(super) fn material_primitive(
    world: &mut World,
    owner: Entity,
    slot: usize,
    source: &Primitive,
) -> Option<Primitive> {
    let Primitive::DeferredMaterial { rect, payload } = source else {
        return None;
    };
    let next = payload.downcast_ref::<ScopeTraceMaterial>()?.clone();
    let existing = world
        .resource::<ScopeMaterialCache>()
        .0
        .get(&owner)
        .and_then(|slots| slots.get(&slot))
        .cloned();
    let handle = if let Some(handle) = existing
        && world
            .resource::<Assets<ScopeTraceMaterial>>()
            .get(&handle)
            .is_some()
    {
        if world.resource::<Assets<ScopeTraceMaterial>>().get(&handle) != Some(&next)
            && let Some(mut material) = world
                .resource_mut::<Assets<ScopeTraceMaterial>>()
                .get_mut(&handle)
        {
            *material = next;
        }
        handle
    } else {
        let handle = world.resource_mut::<Assets<ScopeTraceMaterial>>().add(next);
        world
            .resource_mut::<ScopeMaterialCache>()
            .0
            .entry(owner)
            .or_default()
            .insert(slot, handle.clone());
        handle
    };
    Some(Primitive::CustomMaterial {
        rect: *rect,
        material: CustomMaterial::new(handle),
    })
}

pub(super) fn retire_unused(world: &mut World, owner: Entity, active: &[usize]) {
    let retired = {
        let mut cache = world.resource_mut::<ScopeMaterialCache>();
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
            .resource_mut::<Assets<ScopeTraceMaterial>>()
            .remove(handle.id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_render::DeferredMaterial;

    #[test]
    fn scope_material_updates_in_place_and_retires_after_trace_removal() {
        let mut world = World::new();
        world.init_resource::<Assets<ScopeTraceMaterial>>();
        world.init_resource::<ScopeMaterialCache>();
        let owner = world.spawn_empty().id();
        let rect = bbui_render::ClipRect {
            x: 10.0,
            y: 20.0,
            width: 320.0,
            height: 190.0,
        };
        let source = |amplitude| Primitive::DeferredMaterial {
            rect,
            payload: DeferredMaterial::new(ScopeTraceMaterial::new(
                0.0,
                1.0,
                amplitude,
                0.0,
                0.0,
                0.0,
                0,
                0.0,
                Rgba(1.0, 0.5, 0.0, 1.0),
                Rgba(1.0, 0.5, 0.0, 1.0),
            )),
        };
        let first = material_primitive(&mut world, owner, 3, &source(1.0)).unwrap();
        let second = material_primitive(&mut world, owner, 3, &source(0.8)).unwrap();
        assert_eq!(first, second, "the draw item retains its material handle");
        assert_eq!(world.resource::<Assets<ScopeTraceMaterial>>().len(), 1);
        let handle = world.resource::<ScopeMaterialCache>().0[&owner][&3].clone();
        assert_eq!(
            world
                .resource::<Assets<ScopeTraceMaterial>>()
                .get(&handle)
                .unwrap()
                .wave
                .z,
            0.8
        );
        retire_unused(&mut world, owner, &[]);
        assert_eq!(world.resource::<Assets<ScopeTraceMaterial>>().len(), 0);
    }
}
