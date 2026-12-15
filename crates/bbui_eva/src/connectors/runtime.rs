use super::*;
use bbui_core::{
    UiEnabled, UiKeyCode, UiNode, UiPointerButton, UiRoutedEvent, UiRoutedEvents, UiVisible,
    detach_from_parent, set_parent,
};
use bbui_layout::{Rect, UiLayoutResult};
use bbui_style::UiRole;
use bbui_widgets::WidgetPaintOwner;
use bevy::prelude::*;
use std::collections::HashMap;

#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct ConnectorChanged {
    pub target: Entity,
    pub id: String,
    pub seated: bool,
}

#[doc(hidden)]
#[derive(Resource, Default)]
pub struct ConnectorProxyActions(pub Vec<(Entity, usize, bool)>);

#[doc(hidden)]
pub fn process_connector_proxy_actions(world: &mut World) {
    let actions = std::mem::take(&mut world.resource_mut::<ConnectorProxyActions>().0);
    for (target, index, toggle) in actions {
        if toggle {
            let mut emitted = Vec::new();
            toggle_connector_index(world, target, index, &mut emitted);
            world.write_message_batch(emitted);
        } else {
            focus_connector_index(world, target, index);
        }
    }
}

pub(crate) fn process_connector_input(world: &mut World) {
    let events = world.resource::<UiRoutedEvents>().events.clone();
    let mut emitted = Vec::new();
    for event in events {
        match event {
            UiRoutedEvent::Click {
                target,
                button: UiPointerButton::Primary,
                position,
                ..
            } => {
                click_connector(world, target, position, &mut emitted);
            }
            UiRoutedEvent::Key {
                target,
                key,
                pressed: true,
                ..
            } => {
                key_connector(world, target, key, &mut emitted);
            }
            _ => {}
        }
    }
    world.write_message_batch(emitted);
}

fn entity_component_changed_tick<T: Component>(world: &World, entity: Entity) -> Option<u32> {
    let component_id = world.components().component_id::<T>()?;
    world
        .get_entity(entity)
        .ok()?
        .get_change_ticks_by_id(component_id)
        .map(|ticks| ticks.changed.get())
}

fn set_enabled(world: &mut World, entity: Entity, enabled: bool) {
    if world
        .get::<UiEnabled>(entity)
        .is_some_and(|state| state.0 == enabled)
    {
        return;
    }
    world.entity_mut(entity).insert(UiEnabled(enabled));
}

fn set_layout_result(world: &mut World, entity: Entity, layout: UiLayoutResult) {
    if world.get::<UiLayoutResult>(entity) != Some(&layout) {
        world.entity_mut(entity).insert(layout);
    }
}

#[derive(Component)]
pub(crate) struct ConnectorAnimating;

/// Advance only clicked coupling links that still have active native motion.
/// Host-provided samples remain under host control unless a click starts this marker.
pub(crate) fn advance_connector_motion(
    mut commands: Commands,
    time: Option<Res<Time>>,
    reduced: Option<Res<bbui_style::UiReducedMotion>>,
    mut walls: Query<(Entity, &mut EvaConnectors), With<ConnectorAnimating>>,
) {
    let delta_ms = time
        .as_ref()
        .map_or(16, |time| (time.delta_secs() * 1000.0).round() as u32);
    let snap = reduced.as_ref().is_some_and(|state| state.0);
    for (entity, mut wall) in &mut walls {
        if snap || wall.reduced_motion || wall.variant != ConnectorVariant::Coupling {
            wall.coupling_motion.clear();
        } else {
            let seating = wall.seating;
            wall.coupling_motion.retain_mut(|motion| {
                motion.elapsed_ms = motion.elapsed_ms.saturating_add(delta_ms);
                let duration = if seating.is_seated(motion.index) {
                    390
                } else {
                    160
                };
                motion.elapsed_ms < duration
            });
        }
        if wall.coupling_motion.is_empty() {
            commands.entity(entity).remove::<ConnectorAnimating>();
        }
    }
}

#[derive(Resource, Default)]
pub(crate) struct ConnectorWiringItems {
    owners: HashMap<Entity, ConnectorWiringOwner>,
}

struct ConnectorWiringOwner {
    entity: Entity,
    model_changed: Option<u32>,
    layout_changed: Option<u32>,
}

/// Give fixed paths their own retained paint fragment. A sweep changes the
/// wall fragment, while this child remains untouched until style or layout
/// actually changes.
pub(crate) fn sync_connector_wiring_views(world: &mut World) {
    world.init_resource::<ConnectorWiringItems>();
    let mut query = world.query::<(Entity, &EvaConnectors, &UiLayoutResult)>();
    let pending: Vec<_> = query
        .iter(world)
        .filter_map(|(owner, wall, layout)| {
            let model_changed = entity_component_changed_tick::<EvaConnectors>(world, owner);
            let layout_changed = entity_component_changed_tick::<UiLayoutResult>(world, owner);
            if world
                .resource::<ConnectorWiringItems>()
                .owners
                .get(&owner)
                .is_some_and(|previous| {
                    previous.model_changed == model_changed
                        && previous.layout_changed == layout_changed
                        && world.get_entity(previous.entity).is_ok()
                })
            {
                return None;
            }
            let snapshot = ConnectorWiringPaint {
                colors: wall.colors,
                preset: wall.theme.preset,
                traces: wall.traces,
                absolute_lines: wall.absolute_lines,
                labels: wall.labels,
                number_color: wall.theme.palette.text,
                style: wall.style,
                font_scale: wall.theme.font_scale,
                font: wall
                    .theme
                    .typography
                    .face(if wall.theme.preset == crate::EvaPreset::Original {
                        crate::EvaFontRole::Display
                    } else {
                        crate::EvaFontRole::Wide
                    })
                    .clone(),
            };
            let previous = world
                .resource::<ConnectorWiringItems>()
                .owners
                .get(&owner)
                .map(|previous| previous.entity);
            let stale = previous.is_none_or(|child| {
                world.get::<ConnectorWiringPaint>(child) != Some(&snapshot)
                    || world.get::<UiLayoutResult>(child) != Some(layout)
            });
            Some((
                owner,
                *layout,
                stale.then_some(snapshot),
                model_changed,
                layout_changed,
            ))
        })
        .collect();
    let removed: Vec<_> = world
        .resource::<ConnectorWiringItems>()
        .owners
        .keys()
        .copied()
        .filter(|owner| {
            world.get::<EvaConnectors>(*owner).is_none()
                || world.get::<UiLayoutResult>(*owner).is_none()
        })
        .collect();
    if pending.is_empty() && removed.is_empty() {
        return;
    }
    let mut items = world
        .remove_resource::<ConnectorWiringItems>()
        .unwrap_or_default();
    for owner in removed {
        if let Some(previous) = items.owners.remove(&owner)
            && world.get_entity(previous.entity).is_ok()
        {
            detach_from_parent(world, previous.entity);
            world.despawn(previous.entity);
        }
    }
    for (owner, layout, snapshot, model_changed, layout_changed) in pending {
        let child = match items.owners.get(&owner).map(|previous| previous.entity) {
            Some(child) if world.get_entity(child).is_ok() => child,
            _ => {
                let child = world
                    .spawn((
                        UiNode,
                        UiVisible(true),
                        WidgetPaintOwner(std::any::TypeId::of::<ConnectorWiringPaint>()),
                    ))
                    .id();
                let _ = set_parent(world, child, owner);
                child
            }
        };
        if let Some(snapshot) = snapshot {
            if world.get::<ConnectorWiringPaint>(child) != Some(&snapshot) {
                world.entity_mut(child).insert(snapshot);
            }
            set_layout_result(world, child, layout);
        }
        items.owners.insert(
            owner,
            ConnectorWiringOwner {
                entity: child,
                model_changed,
                layout_changed,
            },
        );
    }
    world.insert_resource(items);
}

#[derive(Default)]
struct ConnectorLinkOwner {
    entities: Vec<Entity>,
    preset: Option<crate::EvaPreset>,
    layout_changed: Option<u32>,
    seating: ConnectorSeating,
    interactive: bool,
    bar_thickness: f32,
    viewport_padding: f32,
}

#[derive(Resource, Default)]
pub(crate) struct ConnectorLinkItems {
    owners: HashMap<Entity, ConnectorLinkOwner>,
}

/// Keep semantic children stable while the host changes seating or viewport.
/// They have bounds for AccessKit but no pointer hit boxes; native wall input
/// continues to use the same painted geometry and roving keyboard target.
pub(crate) fn sync_connector_link_views(world: &mut World) {
    if !world.contains_resource::<ConnectorLinkAccessibility>() {
        return;
    }
    world.init_resource::<ConnectorLinkItems>();
    let mut query = world.query::<(Entity, &EvaConnectors, &UiLayoutResult)>();
    let mut changed = Vec::new();
    for (owner, wall, layout) in query.iter(world) {
        let layout_changed = entity_component_changed_tick::<UiLayoutResult>(world, owner);
        let frame = connector_frame_with_padding(
            [
                layout.rect.x,
                layout.rect.y,
                layout.rect.width,
                layout.rect.height,
            ],
            wall.style.viewport_padding,
        );
        let expected_count = if frame.is_some() {
            connector_order().len()
        } else {
            0
        };
        let stale = world
            .resource::<ConnectorLinkItems>()
            .owners
            .get(&owner)
            .is_none_or(|items| {
                items.preset != Some(wall.theme.preset)
                    || items.layout_changed != layout_changed
                    || items.seating != wall.seating
                    || items.interactive != wall.interactive
                    || items.bar_thickness != wall.style.bar_thickness
                    || items.viewport_padding != wall.style.viewport_padding
                    || items.entities.len() != expected_count
            });
        if stale {
            changed.push((owner, wall.clone(), *layout, frame, layout_changed));
        }
    }
    let stale_owners: Vec<_> = world
        .resource::<ConnectorLinkItems>()
        .owners
        .keys()
        .copied()
        .filter(|owner| {
            world.get::<EvaConnectors>(*owner).is_none()
                || world.get::<UiLayoutResult>(*owner).is_none()
        })
        .collect();
    if changed.is_empty() && stale_owners.is_empty() {
        return;
    }
    let mut items = world
        .remove_resource::<ConnectorLinkItems>()
        .unwrap_or_default();
    for owner in stale_owners {
        if let Some(previous) = items.owners.remove(&owner) {
            for entity in previous.entities {
                if world.get_entity(entity).is_ok() {
                    detach_from_parent(world, entity);
                    world.despawn(entity);
                }
            }
        }
    }
    for (owner, wall, layout, frame, layout_changed) in changed {
        let previous = items.owners.entry(owner).or_default();
        let Some(frame) = frame else {
            for entity in previous.entities.drain(..) {
                if world.get_entity(entity).is_ok() {
                    detach_from_parent(world, entity);
                    world.despawn(entity);
                }
            }
            previous.preset = Some(wall.theme.preset);
            previous.layout_changed = layout_changed;
            previous.seating = wall.seating;
            previous.interactive = wall.interactive;
            previous.bar_thickness = wall.style.bar_thickness;
            previous.viewport_padding = wall.style.viewport_padding;
            continue;
        };
        while previous.entities.len() < connector_order().len() {
            let entity = world
                .spawn((
                    UiNode,
                    UiVisible(true),
                    UiEnabled(wall.interactive),
                    UiRole::new("connector-link"),
                ))
                .id();
            let _ = set_parent(world, entity, owner);
            previous.entities.push(entity);
        }
        for (index, entity) in previous.entities.iter().copied().enumerate() {
            let bar = &connector_order()[index];
            let state = ConnectorLinkControl {
                owner,
                index,
                code: bar.code.clone(),
                seated: wall.seating.is_seated(index),
                enabled: wall.interactive,
            };
            if world.get::<ConnectorLinkControl>(entity) != Some(&state) {
                world.entity_mut(entity).insert(state);
            }
            let proxy = bbui_core::UiAccessibleProxy {
                owner,
                enabled: wall.interactive,
            };
            if world.get::<bbui_core::UiAccessibleProxy>(entity) != Some(&proxy) {
                world.entity_mut(entity).insert(proxy);
            }
            set_enabled(world, entity, wall.interactive);
            let bounds = connector_link_bounds(
                frame,
                bar,
                if wall.theme.preset == crate::EvaPreset::Original {
                    26.0 * wall.style.bar_thickness
                } else {
                    23.0 * wall.style.bar_thickness
                },
            );
            set_layout_result(
                world,
                entity,
                UiLayoutResult {
                    window: layout.window,
                    rect: Rect::new(bounds[0], bounds[1], bounds[2], bounds[3]),
                    clip: layout.clip,
                    z: layout.z.saturating_add(1),
                    content_size: [bounds[2], bounds[3]],
                    dpi_scale: layout.dpi_scale,
                },
            );
        }
        previous.preset = Some(wall.theme.preset);
        previous.layout_changed = layout_changed;
        previous.seating = wall.seating;
        previous.interactive = wall.interactive;
        previous.bar_thickness = wall.style.bar_thickness;
        previous.viewport_padding = wall.style.viewport_padding;
    }
    world.insert_resource(items);
}

pub(crate) fn focus_connector_index(world: &mut World, target: Entity, index: usize) -> bool {
    let Some(mut wall) = world.get_mut::<EvaConnectors>(target) else {
        return false;
    };
    if !wall.interactive || index >= connector_order().len() {
        return false;
    }
    if wall.focused_index != index {
        wall.focused_index = index;
    }
    true
}

pub(crate) fn toggle_connector_index(
    world: &mut World,
    target: Entity,
    index: usize,
    emitted: &mut Vec<ConnectorChanged>,
) -> bool {
    let Some(bar) = connector_order().get(index) else {
        return false;
    };
    let reduced = world
        .get_resource::<bbui_style::UiReducedMotion>()
        .is_some_and(|state| state.0);
    let Some(mut wall) = world.get_mut::<EvaConnectors>(target) else {
        return false;
    };
    if !wall.interactive {
        return false;
    }
    let seated = !wall.seating.is_seated(index);
    let from_join = wall.link_sample(index, bar, reduced).join;
    wall.focused_index = index;
    wall.seating.set_index(index, seated);
    if wall.sweep_front.is_some() {
        wall.sweep_touched.set_index(index, true);
    }
    let animate = wall.variant == ConnectorVariant::Coupling && !reduced && !wall.reduced_motion;
    if animate {
        let _ = wall.set_coupling_motion(ConnectorCouplingMotion {
            index,
            elapsed_ms: 0,
            from_join,
        });
    } else {
        wall.clear_coupling_motion(index);
    }
    if animate {
        world.entity_mut(target).insert(ConnectorAnimating);
    }
    emitted.push(ConnectorChanged {
        target,
        id: bar.id.clone(),
        seated,
    });
    true
}

pub(super) fn click_connector(
    world: &mut World,
    target: Entity,
    position: [f32; 2],
    emitted: &mut Vec<ConnectorChanged>,
) -> bool {
    let Some(wall) = world.get::<EvaConnectors>(target) else {
        return false;
    };
    if !wall.interactive {
        return false;
    }
    let Some(layout) = world.get::<UiLayoutResult>(target) else {
        return false;
    };
    let rect = layout.rect;
    let Some(frame) = connector_frame_with_padding(
        [rect.x, rect.y, rect.width, rect.height],
        wall.style.viewport_padding,
    ) else {
        return false;
    };
    let Some(index) = connector_at_with_height(
        frame,
        position,
        if wall.theme.preset == crate::EvaPreset::Original {
            26.0
        } else {
            23.0
        } * wall.style.bar_thickness,
    ) else {
        return false;
    };
    toggle_connector_index(world, target, index, emitted)
}

pub(super) fn key_connector(
    world: &mut World,
    target: Entity,
    key: UiKeyCode,
    emitted: &mut Vec<ConnectorChanged>,
) -> bool {
    let Some(mut wall) = world.get_mut::<EvaConnectors>(target) else {
        return false;
    };
    if !wall.interactive {
        return false;
    }
    let previous = wall.focused_index.min(connector_order().len() - 1);
    let next = match key {
        UiKeyCode::ArrowRight | UiKeyCode::ArrowDown => {
            Some((previous + 1) % connector_order().len())
        }
        UiKeyCode::ArrowLeft | UiKeyCode::ArrowUp => {
            Some((previous + connector_order().len() - 1) % connector_order().len())
        }
        UiKeyCode::Home => Some(0),
        UiKeyCode::End => Some(connector_order().len() - 1),
        _ => None,
    };
    if let Some(next) = next {
        if next != wall.focused_index {
            wall.focused_index = next;
        }
        return true;
    }
    if !matches!(key, UiKeyCode::Space | UiKeyCode::Enter) {
        return false;
    }
    toggle_connector_index(world, target, previous, emitted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EvaPreset, EvaTheme};
    use Time;
    use bbui_core::{UiChildren, UiHitBox};
    use bbui_layout::Rect;
    use bbui_layout::{UiLayoutNode, UiLayoutRoot};
    use bbui_render::{DisplayList, Primitive};
    use bbui_style::ThemeKind;
    use bbui_widgets::WidgetTree;
    use std::time::Duration;

    #[test]
    fn coupling_click_reverses_from_current_position_and_stops_scheduling() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.add_systems(Update, advance_connector_motion);
        let mut wall = EvaConnectors::new(EvaTheme::default());
        wall.variant = ConnectorVariant::Coupling;
        wall.seating = ConnectorSeating::empty();
        let owner = app.world_mut().spawn(wall).id();
        let bar = &connector_order()[0];
        let mut emitted = Vec::new();
        assert!(toggle_connector_index(
            app.world_mut(),
            owner,
            0,
            &mut emitted
        ));
        assert!(app.world().get::<ConnectorAnimating>(owner).is_some());
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(120));
        app.update();
        let joining = app
            .world()
            .get::<EvaConnectors>(owner)
            .unwrap()
            .link_sample(0, bar, false);
        assert!(joining.join > 0.0);
        assert!(!joining.seated_color);
        assert!(toggle_connector_index(
            app.world_mut(),
            owner,
            0,
            &mut emitted
        ));
        let reversed = app
            .world()
            .get::<EvaConnectors>(owner)
            .unwrap()
            .link_sample(0, bar, false);
        assert_eq!(reversed.join, joining.join);
        assert!(!reversed.seated_color);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(160));
        app.update();
        assert!(app.world().get::<ConnectorAnimating>(owner).is_none());
        assert!(
            app.world()
                .get::<EvaConnectors>(owner)
                .unwrap()
                .coupling_motion
                .is_empty()
        );
        assert_eq!(emitted.len(), 2);
        app.world_mut()
            .insert_resource(bbui_style::UiReducedMotion(true));
        assert!(toggle_connector_index(
            app.world_mut(),
            owner,
            0,
            &mut emitted
        ));
        assert!(app.world().get::<ConnectorAnimating>(owner).is_none());
        assert_eq!(
            app.world()
                .get::<EvaConnectors>(owner)
                .unwrap()
                .link_sample(0, bar, true)
                .join,
            1.0
        );
        let late = connector_order()
            .iter()
            .position(|bar| bar.step >= 3)
            .unwrap();
        {
            let mut wall = app.world_mut().get_mut::<EvaConnectors>(owner).unwrap();
            wall.start_sweep(ConnectorSeating::empty());
            wall.sweep_front = Some(0.1);
        }
        assert!(toggle_connector_index(
            app.world_mut(),
            owner,
            late,
            &mut emitted
        ));
        let wall = app.world().get::<EvaConnectors>(owner).unwrap();
        assert!(wall.sweep_touched.is_seated(late));
        assert_eq!(
            wall.link_sample(late, &connector_order()[late], true).join,
            1.0
        );
        app.world_mut()
            .get_mut::<EvaConnectors>(owner)
            .unwrap()
            .start_sweep(ConnectorSeating::empty());
        assert!(
            !app.world()
                .get::<EvaConnectors>(owner)
                .unwrap()
                .sweep_touched
                .is_seated(late)
        );
    }

    #[test]
    fn click_toggles_only_hit_connector() {
        let mut world = World::new();
        let wall = EvaConnectors::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
        let before = wall.seating;
        let entity = world
            .spawn((
                wall,
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: Rect::new(0.0, 0.0, 1060.0, 520.0),
                    clip: None,
                    z: 1,
                    content_size: [1060.0, 520.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        let mut emitted = Vec::new();
        assert!(!click_connector(
            &mut world,
            entity,
            [200.0, 480.0],
            &mut emitted
        ));
        assert!(click_connector(
            &mut world,
            entity,
            [160.0, 38.0],
            &mut emitted
        ));
        assert!(
            matches!(emitted.as_slice(), [ConnectorChanged { target, id, .. }]
            if *target == entity && id == "b0")
        );
        let after = world.get::<EvaConnectors>(entity).map(|wall| wall.seating);
        assert!(
            after.is_some_and(|after| after.is_seated(13) != before.is_seated(13)
                && after.count().abs_diff(before.count()) == 1)
        );
    }

    #[test]
    fn keyboard_roves_source_order_and_toggles_selected_connector() {
        let mut world = World::new();
        let entity = world
            .spawn(EvaConnectors::new(EvaTheme::new(
                EvaPreset::Original,
                ThemeKind::Dark,
            )))
            .id();
        let mut emitted = Vec::new();
        assert!(key_connector(
            &mut world,
            entity,
            UiKeyCode::ArrowLeft,
            &mut emitted
        ));
        assert_eq!(
            world.get::<EvaConnectors>(entity).unwrap().focused_index,
            94
        );
        assert!(key_connector(
            &mut world,
            entity,
            UiKeyCode::Space,
            &mut emitted
        ));
        assert!(matches!(emitted.last(), Some(ConnectorChanged { id, .. }) if id == "k11"));
        assert!(key_connector(
            &mut world,
            entity,
            UiKeyCode::Home,
            &mut emitted
        ));
        assert_eq!(world.get::<EvaConnectors>(entity).unwrap().focused_index, 0);
        assert!(key_connector(
            &mut world,
            entity,
            UiKeyCode::Enter,
            &mut emitted
        ));
        assert!(matches!(emitted.last(), Some(ConnectorChanged { id, .. }) if id == "a0"));
    }

    #[test]
    fn semantic_links_keep_stable_entities_and_follow_wall_state() {
        let mut world = World::new();
        world.init_resource::<ConnectorLinkAccessibility>();
        let owner = world
            .spawn((
                UiNode,
                EvaConnectors::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark)),
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: Rect::new(0.0, 0.0, 1060.0, 520.0),
                    clip: None,
                    z: 1,
                    content_size: [1060.0, 520.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        sync_connector_link_views(&mut world);
        let children = world
            .get::<UiChildren>(owner)
            .map(|children| children.0.clone())
            .unwrap_or_default();
        assert_eq!(children.len(), connector_order().len());
        assert!(
            children
                .iter()
                .all(|child| world.get::<UiHitBox>(*child).is_none())
        );
        let first = children[0];
        assert_eq!(
            world
                .get::<ConnectorLinkControl>(first)
                .map(|link| link.index),
            Some(0)
        );
        let first_layout = world.get::<UiLayoutResult>(first).copied();
        assert!(first_layout.is_some_and(|layout| layout.rect.width > 0.0));
        sync_connector_link_views(&mut world);
        assert_eq!(
            world
                .get::<UiChildren>(owner)
                .map(|children| children.0.as_slice()),
            Some(children.as_slice())
        );
        let mut emitted = Vec::new();
        assert!(toggle_connector_index(&mut world, owner, 0, &mut emitted));
        sync_connector_link_views(&mut world);
        assert_eq!(
            world
                .get::<ConnectorLinkControl>(first)
                .map(|link| link.seated),
            world
                .get::<EvaConnectors>(owner)
                .map(|wall| wall.seating.is_seated(0))
        );
        assert_eq!(world.get::<UiLayoutResult>(first).copied(), first_layout);
        if let Some(mut wall) = world.get_mut::<EvaConnectors>(owner) {
            wall.interactive = false;
        }
        sync_connector_link_views(&mut world);
        assert_eq!(
            world
                .get::<ConnectorLinkControl>(first)
                .map(|link| link.enabled),
            Some(false)
        );
        world.despawn(owner);
        sync_connector_link_views(&mut world);
        assert!(world.get_entity(first).is_err());
    }

    #[test]
    fn source_wiring_paints_once_and_stays_retained_during_sweep() {
        let mut app = App::new();
        app.add_plugins((
            bbui_core::CorePlugin,
            bbui_style::StylePlugin,
            bbui_layout::LayoutPlugin,
            bbui_text::TextPlugin,
            bbui_widgets::WidgetPlugin,
            crate::EvaPlugin,
        ));
        app.insert_resource(Time::<()>::default());
        let window = app.world_mut().spawn_empty().id();
        let root = app
            .world_mut()
            .spawn((
                UiNode,
                UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1060.0, 520.0), 1.0),
                UiLayoutNode::column(0.0),
            ))
            .id();
        let owner = WidgetTree::new(
            EvaConnectors::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark))
                .view()
                .with_height(bbui_layout::UiLength::Px(520.0)),
        )
        .spawn(app.world_mut(), Some(root))
        .unwrap();
        for _ in 0..3 {
            app.update();
        }
        let layer = app
            .world()
            .get::<UiChildren>(owner)
            .unwrap()
            .0
            .iter()
            .copied()
            .find(|child| app.world().get::<ConnectorWiringPaint>(*child).is_some())
            .unwrap();
        let before = app
            .world()
            .resource::<DisplayList>()
            .widget_fragments()
            .get(&layer)
            .cloned()
            .unwrap();
        assert!(
            before
                .items
                .iter()
                .filter(|item| matches!(item.primitive, Primitive::Bezier { .. }))
                .count()
                > 40
        );
        assert_eq!(
            before
                .items
                .iter()
                .filter(|item| matches!(item.primitive, Primitive::TextWrapped { .. }))
                .count(),
            73,
            "all source wiring labels belong to the retained layer"
        );
        if let Some(mut wall) = app.world_mut().get_mut::<EvaConnectors>(owner) {
            wall.seating = ConnectorSeating::empty();
            wall.sweep_front = Some(0.5);
        }
        app.update();
        assert_eq!(
            app.world()
                .resource::<DisplayList>()
                .widget_fragments()
                .get(&layer),
            Some(&before)
        );
        if let Some(mut wall) = app.world_mut().get_mut::<EvaConnectors>(owner) {
            wall.traces = false;
            wall.absolute_lines = false;
        }
        app.update();
        let without_paths = app
            .world()
            .resource::<DisplayList>()
            .widget_fragments()
            .get(&layer)
            .unwrap();
        assert!(
            without_paths
                .items
                .iter()
                .all(|item| !matches!(item.primitive, Primitive::Line { .. }))
        );
        assert!(
            without_paths
                .items
                .iter()
                .any(|item| matches!(item.primitive, Primitive::TextWrapped { .. }))
        );
        app.world_mut().despawn(owner);
        app.update();
        assert!(app.world().get_entity(layer).is_err());
    }
}
