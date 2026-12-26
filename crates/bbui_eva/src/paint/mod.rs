//! Package-owned retained painters.

use bbui_core::{UiChildren, UiNode, UiParent, UiVisible};
use bbui_layout::Rect;
use bbui_render::{ClipRect, DisplayList, DrawItem, Primitive};
use bbui_style::Rgba;
use bbui_widgets::actions::widget_paint_context;
use bevy_ecs::prelude::*;

pub(crate) struct PaintEntityContext<'a> {
    pub(crate) world: &'a mut World,
    pub(crate) entity: Entity,
    pub(crate) rect: Rect,
    pub(crate) clip: ClipRect,
    pub(crate) z: i32,
    pub(crate) output: &'a mut Vec<DrawItem>,
}

fn item(clip: ClipRect, z: i32, primitive: Primitive) -> DrawItem {
    DrawItem { clip, z, primitive }
}

mod sync;
pub(crate) use sync::paint_eva_sync_view;

mod intrusion;
pub(crate) use intrusion::paint_eva_partition_display;

mod hex_field;
pub(crate) use hex_field::paint_eva_hex_field;

mod show_card;
pub(crate) use show_card::paint_show_card;

mod disclosure;
pub(crate) use disclosure::paint_eva_disclosure;

mod chart;
pub(crate) use chart::ChartHeaderMeasureCache;
pub(crate) use chart::paint_eva_chart;

mod connectors;
pub(crate) use connectors::{paint_eva_connector_wiring, paint_eva_connectors};

pub(crate) mod logic_flow;
pub(crate) use logic_flow::{paint_eva_logic_flow_base, paint_eva_logic_flow_packets};

pub(crate) mod system_map;
pub(crate) use system_map::{paint_eva_system_map_base, paint_eva_system_map_packets};

mod level_bars;
pub(crate) use level_bars::paint_eva_level_bars;

mod seven_segment;
pub(crate) use seven_segment::paint_eva_seven_segment;

fn is_visible(world: &World, entity: Entity) -> bool {
    let mut current = Some(entity);
    let mut remaining = world.entities().len();
    while let Some(at) = current {
        if remaining == 0 || world.get::<UiNode>(at).is_none() {
            return false;
        }
        remaining -= 1;
        if world.get::<UiVisible>(at).is_some_and(|visible| !visible.0) {
            return false;
        }
        current = world.get::<UiParent>(at).map(|parent| parent.0);
    }
    true
}

pub(crate) fn paint_changed<T: Component>(
    world: &mut World,
    painter: fn(&mut PaintEntityContext<'_>),
    changed: &[Entity],
    hierarchy: &[Entity],
    full: bool,
) {
    if !full && hierarchy.is_empty() {
        for &entity in changed {
            paint_one(world, entity, painter);
        }
        return;
    }
    let mut dirty: std::collections::HashSet<Entity> = changed.iter().copied().collect();
    if full {
        let mut all = world.query_filtered::<Entity, With<T>>();
        dirty.extend(all.iter(world));
    }
    for &root in hierarchy {
        let mut pending = vec![root];
        while let Some(entity) = pending.pop() {
            if world.get::<T>(entity).is_some() {
                dirty.insert(entity);
            }
            if let Some(children) = world.get::<UiChildren>(entity) {
                pending.extend(children.0.iter().copied());
            }
        }
    }
    for entity in dirty {
        paint_one(world, entity, painter);
    }
}

fn paint_one(world: &mut World, entity: Entity, painter: fn(&mut PaintEntityContext<'_>)) {
    let Some(paint_context) = widget_paint_context(world, entity) else {
        crate::gpu::retire_fragment(world, entity);
        world
            .resource_mut::<DisplayList>()
            .remove_widget_fragment(entity);
        return;
    };
    if !is_visible(world, entity) {
        crate::gpu::retire_fragment(world, entity);
        world
            .resource_mut::<DisplayList>()
            .remove_widget_fragment(entity);
        return;
    }
    let mut items = Vec::new();
    let mut context = PaintEntityContext {
        world,
        entity,
        rect: paint_context.rect,
        clip: paint_context.clip,
        z: paint_context.z,
        output: &mut items,
    };
    painter(&mut context);
    if items.is_empty() {
        crate::gpu::retire_fragment(world, entity);
        world
            .resource_mut::<DisplayList>()
            .remove_widget_fragment(entity);
    } else {
        crate::gpu::resolve_fragment_items(world, entity, &mut items);
        world
            .resource_mut::<DisplayList>()
            .upsert_widget_fragment(paint_context.fragment(entity, items));
    }
}

mod solenoid;
pub(crate) use solenoid::paint_eva_solenoid;

mod waveform;
pub(crate) use waveform::paint_eva_waveform;

mod topography;
pub(crate) use topography::paint_eva_topo_map;
