//! A controlled anchored panel that can contain any declarative BBUI subtree.

use bbui_core::{UiChildren, UiEnabled, UiVisible};
use bbui_layout::{Rect, UiLayoutNode, UiLayoutResult, UiLayoutRoot};
use bbui_motion::MotionCurve;
use bbui_render::UiVisualScale;
use bbui_style::{
    UiAnimationSpec, UiComputedStyle, UiInlineStyle, UiReducedMotion, UiStyleProperty, UiStyleValue,
};
use bevy_ecs::prelude::{Changed, Component, Entity, Or, Resource, With, World};
use bevy_time::Time;
use std::collections::{HashMap, HashSet};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PopoverPanelMotion {
    pub duration: Duration,
    pub curve: MotionCurve,
    pub scale: f32,
}

use crate::menus::{PopupSide, PopupState};
use crate::overlay_motion::{animate_visual_scale, collect_subtree_opacity, set_subtree_opacity};

/// Geometry and host-owned open state for a content popover.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PopoverPanelOptions {
    pub open: bool,
    pub trigger_size: [u16; 2],
    pub content_size: [u16; 2],
    pub side_offset: u16,
    pub motion: Option<PopoverPanelMotion>,
}

impl Default for PopoverPanelOptions {
    fn default() -> Self {
        Self {
            open: false,
            trigger_size: [160, 32],
            content_size: [280, 120],
            side_offset: 8,
            motion: None,
        }
    }
}

#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[component(summary_tick)]
pub struct PopoverPanel {
    pub options: PopoverPanelOptions,
}

impl PopoverPanel {
    pub fn new(options: PopoverPanelOptions) -> Self {
        Self { options }
    }
}

#[derive(Resource, Default)]
pub(crate) struct PopoverPlacementPending(HashSet<Entity>);

#[derive(Resource, Default)]
pub(crate) struct PopoverMotionStates(HashMap<Entity, PopoverMotionState>);

struct PopoverMotionState {
    nodes: Vec<(Entity, f32)>,
    enabled: bool,
    phase: PopoverMotionPhase,
}

enum PopoverMotionPhase {
    Primed,
    Opening(Duration),
    Closing(Duration),
}

fn set_content_enabled(world: &mut World, content: Entity, enabled: bool) {
    if world
        .get::<UiEnabled>(content)
        .is_some_and(|current| current.0 == enabled)
    {
        return;
    }
    world.entity_mut(content).insert(UiEnabled(enabled));
}

fn advance_popover_motion(
    world: &mut World,
    owner: Entity,
    content: Entity,
    open: bool,
    placed: bool,
    motion: Option<PopoverPanelMotion>,
    now: Duration,
) -> bool {
    let mut state = world.resource_mut::<PopoverMotionStates>().0.remove(&owner);
    let visible = world
        .get::<UiVisible>(content)
        .is_some_and(|visible| visible.0);
    let Some(motion) = motion else {
        if let Some(state) = state {
            set_subtree_opacity(world, &state.nodes, 1.0, None);
            set_content_enabled(world, content, state.enabled);
        }
        if world.get::<UiVisualScale>(content).is_some() {
            world.entity_mut(content).insert(UiVisualScale(1.0));
        }
        return open && placed;
    };
    if !placed && state.is_none() {
        return false;
    }
    if state.is_none() {
        if open && visible {
            return true;
        }
        if !open && !visible {
            return false;
        }
        let mut nodes = Vec::new();
        collect_subtree_opacity(world, content, &mut nodes);
        let enabled = world
            .get::<UiEnabled>(content)
            .is_none_or(|enabled| enabled.0);
        if open {
            world
                .entity_mut(content)
                .insert(UiVisualScale(motion.scale));
            set_subtree_opacity(world, &nodes, 0.0, None);
            state = Some(PopoverMotionState {
                nodes,
                enabled,
                phase: PopoverMotionPhase::Primed,
            });
        } else {
            world.entity_mut(content).insert(UiVisualScale(1.0));
            animate_visual_scale(world, content, motion.scale, motion.duration, motion.curve);
            set_subtree_opacity(
                world,
                &nodes,
                0.0,
                Some(UiAnimationSpec::new(motion.duration).curve(motion.curve)),
            );
            set_content_enabled(world, content, false);
            state = Some(PopoverMotionState {
                nodes,
                enabled,
                phase: PopoverMotionPhase::Closing(now + motion.duration),
            });
        }
    } else if let Some(active) = state.as_mut() {
        match active.phase {
            PopoverMotionPhase::Primed if open => {
                animate_visual_scale(world, content, 1.0, motion.duration, motion.curve);
                set_subtree_opacity(
                    world,
                    &active.nodes,
                    1.0,
                    Some(UiAnimationSpec::new(motion.duration).curve(motion.curve)),
                );
                active.phase = PopoverMotionPhase::Opening(now + motion.duration);
            }
            PopoverMotionPhase::Primed => {
                world.entity_mut(content).insert(UiVisualScale(1.0));
                set_subtree_opacity(world, &active.nodes, 1.0, None);
                state = None;
            }
            PopoverMotionPhase::Opening(_) if !open => {
                animate_visual_scale(world, content, motion.scale, motion.duration, motion.curve);
                set_subtree_opacity(
                    world,
                    &active.nodes,
                    0.0,
                    Some(UiAnimationSpec::new(motion.duration).curve(motion.curve)),
                );
                set_content_enabled(world, content, false);
                active.phase = PopoverMotionPhase::Closing(now + motion.duration);
            }
            PopoverMotionPhase::Opening(until) if now >= until => {
                state = None;
            }
            PopoverMotionPhase::Closing(_) if open => {
                animate_visual_scale(world, content, 1.0, motion.duration, motion.curve);
                set_content_enabled(world, content, active.enabled);
                set_subtree_opacity(
                    world,
                    &active.nodes,
                    1.0,
                    Some(UiAnimationSpec::new(motion.duration).curve(motion.curve)),
                );
                active.phase = PopoverMotionPhase::Opening(now + motion.duration);
            }
            PopoverMotionPhase::Closing(until) if now >= until => {
                world.entity_mut(content).insert(UiVisualScale(1.0));
                set_subtree_opacity(world, &active.nodes, 1.0, None);
                set_content_enabled(world, content, active.enabled);
                state = None;
            }
            _ => {}
        }
    }
    let show = open
        || state
            .as_ref()
            .is_some_and(|state| matches!(state.phase, PopoverMotionPhase::Closing(_)));
    if let Some(state) = state {
        world
            .resource_mut::<PopoverMotionStates>()
            .0
            .insert(owner, state);
    }
    show
}

/// Place only panels whose state, anchor, or viewport changed. A settled panel
/// neither mutates its layout nor rebuilds its paint fragment.
pub(crate) fn sync_anchored_popovers(world: &mut World) {
    let mut changed = world.query_filtered::<Entity, (
        With<PopoverPanel>,
        Or<(
            Changed<PopoverPanel>,
            Changed<UiLayoutResult>,
            Changed<UiChildren>,
        )>,
    )>();
    let mut candidates: HashSet<Entity> = changed.iter(world).collect();
    candidates.extend(
        world
            .resource::<PopoverPlacementPending>()
            .0
            .iter()
            .copied(),
    );
    candidates.extend(world.resource::<PopoverMotionStates>().0.keys().copied());
    let mut changed_roots = world.query_filtered::<&UiLayoutRoot, Changed<UiLayoutRoot>>();
    let changed_windows: HashSet<Entity> =
        changed_roots.iter(world).map(|root| root.window).collect();
    if !changed_windows.is_empty() {
        let mut panels = world.query::<(Entity, &PopoverPanel, &UiLayoutResult)>();
        candidates.extend(panels.iter(world).filter_map(|(entity, _, layout)| {
            changed_windows.contains(&layout.window).then_some(entity)
        }));
    }
    if candidates.is_empty() {
        return;
    }
    let mut roots = world.query::<&UiLayoutRoot>();
    let viewports: HashMap<Entity, Rect> = roots
        .iter(world)
        .map(|root| (root.window, root.viewport))
        .collect();
    for owner in candidates {
        let Some(panel) = world.get::<PopoverPanel>(owner).copied() else {
            world.resource_mut::<PopoverMotionStates>().0.remove(&owner);
            world
                .resource_mut::<PopoverPlacementPending>()
                .0
                .remove(&owner);
            continue;
        };
        let Some(children) = world.get::<UiChildren>(owner) else {
            world
                .resource_mut::<PopoverPlacementPending>()
                .0
                .remove(&owner);
            continue;
        };
        let [trigger, content] = children.0.as_slice() else {
            world
                .resource_mut::<PopoverPlacementPending>()
                .0
                .remove(&owner);
            continue;
        };
        let (trigger, content) = (*trigger, *content);
        let Some(anchor) = world
            .get::<UiLayoutResult>(trigger)
            .map(|layout| layout.rect)
        else {
            world
                .resource_mut::<PopoverPlacementPending>()
                .0
                .remove(&owner);
            continue;
        };
        let Some(owner_layout) = world.get::<UiLayoutResult>(owner).copied() else {
            world
                .resource_mut::<PopoverPlacementPending>()
                .0
                .remove(&owner);
            continue;
        };
        let Some(viewport) = viewports.get(&owner_layout.window).copied() else {
            world
                .resource_mut::<PopoverPlacementPending>()
                .0
                .remove(&owner);
            continue;
        };
        let size = [
            f32::from(panel.options.content_size[0]),
            f32::from(panel.options.content_size[1]),
        ];
        let gap = f32::from(panel.options.side_offset);
        let mut popup = PopupState::new(anchor);
        let below = viewport.y + viewport.height - (anchor.y + anchor.height);
        let above = anchor.y - viewport.y;
        let preferred = if below < size[1] + gap && above >= size[1] + gap {
            PopupSide::Above
        } else {
            PopupSide::Below
        };
        let mut bounds = popup.place(viewport, size, preferred, 8.0);
        bounds.y = (bounds.y
            + if popup.side == PopupSide::Above {
                -gap
            } else {
                gap
            })
        .clamp(
            viewport.y + 8.0,
            (viewport.y + viewport.height - 8.0 - bounds.height).max(viewport.y + 8.0),
        );
        let offset = [
            bounds.x - owner_layout.rect.x,
            bounds.y - owner_layout.rect.y,
        ];
        let layout_matches = world.get::<UiLayoutNode>(content).is_some_and(|layout| {
            layout
                .translation
                .iter()
                .zip(offset)
                .all(|(actual, expected)| (actual - expected).abs() < 0.01)
        });
        if !layout_matches {
            // Styled nodes derive layout from their computed style. Write the
            // placement to that input or style resolution would restore the
            // original translation on every update.
            if world.get::<UiComputedStyle>(content).is_some() {
                let mut style = world
                    .get::<UiInlineStyle>(content)
                    .cloned()
                    .unwrap_or_default();
                let x = UiStyleValue::Scalar(offset[0]);
                let y = UiStyleValue::Scalar(offset[1]);
                if style.0.get(&UiStyleProperty::TranslateX) != Some(&x)
                    || style.0.get(&UiStyleProperty::TranslateY) != Some(&y)
                {
                    style.set(UiStyleProperty::TranslateX, x);
                    style.set(UiStyleProperty::TranslateY, y);
                    world.entity_mut(content).insert(style);
                }
            } else if let Some(mut layout) = world.get_mut::<UiLayoutNode>(content) {
                layout.translation = offset;
            }
        }
        if layout_matches {
            world
                .resource_mut::<PopoverPlacementPending>()
                .0
                .remove(&owner);
        } else {
            world
                .resource_mut::<PopoverPlacementPending>()
                .0
                .insert(owner);
        }
        let now = world
            .get_resource::<Time>()
            .map(Time::elapsed)
            .unwrap_or_default();
        let motion = panel.options.motion.filter(|motion| {
            motion.scale.is_finite()
                && motion.scale > 0.0
                && !motion.duration.is_zero()
                && world.contains_resource::<Time>()
                && !world
                    .get_resource::<UiReducedMotion>()
                    .is_some_and(|reduced| reduced.0)
        });
        let show = advance_popover_motion(
            world,
            owner,
            content,
            panel.options.open,
            layout_matches,
            motion,
            now,
        );
        if let Some(mut visible) = world.get_mut::<UiVisible>(content)
            && visible.0 != show
        {
            visible.0 = show;
        }
    }
}
