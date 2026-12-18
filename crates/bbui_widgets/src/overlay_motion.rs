//! Shared opacity transition support for retained overlay subtrees.

use bbui_core::UiChildren;
use bbui_motion::{
    Keyframe, KeyframeTrack, MotionBinding, MotionClip, MotionCurve, MotionPlayer, MotionPriority,
};
use bbui_render::UiVisualScale;
use bbui_style::{UiAnimationSpec, UiAutoAnimations, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy_ecs::prelude::{Entity, World};
use std::time::Duration;

/// Animate a rendered subtree's scale without invalidating its layout or paint.
pub fn animate_visual_scale(
    world: &mut World,
    scope: Entity,
    target: f32,
    duration: Duration,
    curve: MotionCurve,
) {
    let from = world
        .get::<UiVisualScale>(scope)
        .map_or(1.0, |scale| scale.0);
    if !from.is_finite() || !target.is_finite() || from <= 0.0 || target <= 0.0 {
        return;
    }
    let binding = MotionBinding::with_id(
        250,
        |world, entity| world.get::<UiVisualScale>(entity).map(|scale| scale.0),
        |world, entity, value| {
            if let Ok(mut entity) = world.get_entity_mut(entity) {
                entity.insert(UiVisualScale(value));
            }
        },
    );
    let Ok(track) = KeyframeTrack::new([
        Keyframe::at(Duration::ZERO, from).curve(curve),
        Keyframe::at(duration, target),
    ]) else {
        return;
    };
    if let Some(mut player) = world.get_resource_mut::<MotionPlayer>() {
        player.play_deferred(
            scope,
            MotionClip::new().track(binding, track),
            MotionPriority::Automatic,
        );
    } else if let Ok(mut entity) = world.get_entity_mut(scope) {
        entity.insert(UiVisualScale(target));
    }
}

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
