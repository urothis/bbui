//! Shared opacity transition support for retained overlay subtrees.

use bbui_core::UiChildren;
use bbui_style::{UiAnimationSpec, UiAutoAnimations, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy_ecs::prelude::{Entity, World};

/// Capture each node's own opacity so a transition preserves custom alpha.
pub fn collect_subtree_opacity(world: &World, entity: Entity, out: &mut Vec<(Entity, f32)>) {
    let base = world
        .get::<UiInlineStyle>(entity)
        .and_then(|style| style.0.get(&UiStyleProperty::Opacity))
        .and_then(|value| match value {
            UiStyleValue::Scalar(value) if value.is_finite() => Some(*value),
            _ => None,
        })
        .unwrap_or(1.0);
    out.push((entity, base));
    if let Some(children) = world.get::<UiChildren>(entity) {
        for child in &children.0 {
            collect_subtree_opacity(world, *child, out);
        }
    }
}

/// Change only a transition boundary. The style motion player owns the frames.
pub fn set_subtree_opacity(
    world: &mut World,
    nodes: &[(Entity, f32)],
    fraction: f32,
    animation: Option<UiAnimationSpec>,
) {
    for &(entity, base) in nodes {
        if world.get_entity(entity).is_err() {
            continue;
        }
        let mut style = world
            .get::<UiInlineStyle>(entity)
            .cloned()
            .unwrap_or_default();
        style.set(
            UiStyleProperty::Opacity,
            UiStyleValue::Scalar(base * fraction),
        );
        world.entity_mut(entity).insert(style);
        let mut animations = world
            .get::<UiAutoAnimations>(entity)
            .cloned()
            .unwrap_or_default();
        if let Some(spec) = animation {
            animations.set(UiStyleProperty::Opacity, spec);
        } else {
            animations.remove(UiStyleProperty::Opacity);
        }
        world.entity_mut(entity).insert(animations);
    }
}
