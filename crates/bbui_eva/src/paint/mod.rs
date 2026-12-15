//! Package-owned retained painters.

use bbui_core::{UiChildren, UiNode, UiParent, UiVisible};
use bbui_layout::Rect;
use bbui_render::{ClipRect, DisplayList, DrawItem, Primitive};
use bbui_style::Rgba;
use bbui_style::UiThemeScope;
use bbui_widgets::widget_paint_context;
use bevy_ecs::prelude::*;

pub(crate) struct PaintEntityContext<'a> {
    pub(crate) world: &'a World,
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

mod hex_field;
pub(crate) use hex_field::paint_eva_hex_field;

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
    full: bool,
) {
    let mut changed = world.query_filtered::<Entity, (
        With<T>,
        Or<(Changed<T>, Changed<bbui_layout::UiLayoutResult>)>,
    )>();
    let mut dirty: std::collections::HashSet<Entity> = if full {
        let mut all = world.query_filtered::<Entity, With<T>>();
        all.iter(world).collect()
    } else {
        changed.iter(world).collect()
    };
    let mut hierarchy = world.query_filtered::<Entity, Or<(
        Changed<UiNode>,
        Changed<UiVisible>,
        Changed<UiParent>,
        Changed<UiChildren>,
        Changed<UiThemeScope>,
    )>>();
    for root in hierarchy.iter(world) {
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
        let Some(paint_context) = widget_paint_context(world, entity) else {
            world
                .resource_mut::<DisplayList>()
                .remove_widget_fragment(entity);
            continue;
        };
        if !is_visible(world, entity) {
            world
                .resource_mut::<DisplayList>()
                .remove_widget_fragment(entity);
            continue;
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
            world
                .resource_mut::<DisplayList>()
                .remove_widget_fragment(entity);
        } else {
            world
                .resource_mut::<DisplayList>()
                .upsert_widget_fragment(paint_context.fragment(entity, items));
        }
    }
}

mod solenoid;
pub(crate) use solenoid::paint_eva_solenoid;

mod waveform;
pub(crate) use waveform::paint_eva_waveform;
