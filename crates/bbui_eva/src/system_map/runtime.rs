use super::*;
use crate::paint::system_map::{map_frame, map_hit};
use crate::system_map::{
    MapBasePaint, MapStatus, MapTopology, SystemMapNodeAccessibility, SystemMapNodeControl,
};
use crate::view_sync::{
    component_changed_tick as entity_component_changed_tick, set_enabled, set_layout_result,
    view_inputs_changed,
};
use bbui_core::{
    UiKeyCode, UiNode, UiPointerButton, UiRoutedEvent, UiRoutedEvents, UiVisible,
    detach_from_parent, set_parent,
};
use bbui_layout::{Rect, UiLayoutResult};
use bbui_render::ClipRect;
use bbui_style::UiRole;
use bbui_widgets::WidgetPaintOwner;
use bevy::prelude::*;
use std::sync::Arc;

#[derive(Message, Debug, Clone, PartialEq)]
pub enum SystemMapEvent {
    Selected { target: Entity, id: Option<String> },
}

#[doc(hidden)]
#[derive(Resource, Default)]
pub struct SystemMapProxyActions(pub Vec<(Entity, usize)>);

pub fn process_system_map_proxy_actions(world: &mut World) {
    let actions = std::mem::take(&mut world.resource_mut::<SystemMapProxyActions>().0);
    let mut emitted = Vec::new();
    for (target, index) in actions {
        select_system_map_index(world, target, index, &mut emitted);
    }
    world.write_message_batch(emitted);
}

pub(crate) fn process_system_map_input(world: &mut World) {
    let events = world.resource::<UiRoutedEvents>().events.clone();
    let mut emitted = Vec::new();
    for event in &events {
        process_system_map_event(world, event, &mut emitted);
    }
    world.write_message_batch(emitted);
}

#[derive(Resource, Default)]
struct MapBaseItems(HashMap<Entity, MapBaseOwner>);

struct MapBaseOwner {
    child: Entity,
    model_changed: Option<u32>,
    layout_changed: Option<u32>,
}

#[cfg(test)]
mod retained_tests {
    use super::*;
    use crate::system_map::{MapLayout, system_map_fleet};
    use crate::{EvaPreset, EvaTheme};
    use bbui_layout::Rect;
    use bbui_style::ThemeKind;

    #[test]
    fn packet_motion_keeps_static_map_fragment() {
        let (topology, _) = system_map_fleet(&[], None).expect("fleet fixture");
        let mut world = World::new();
        let owner = world
            .spawn((
                UiNode,
                EvaSystemMap::new(
                    EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
                    topology,
                    MapLayout::Clusters,
                    false,
                ),
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: Rect::new(0.0, 0.0, 1200.0, 800.0),
                    clip: None,
                    z: 1,
                    content_size: [1200.0, 800.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        sync_map_base_views(&mut world);
        let child = world.resource::<MapBaseItems>().0[&owner].child;
        let first = entity_component_changed_tick::<MapBasePaint>(&world, child);
        world.increment_change_tick();
        world
            .get_mut::<EvaSystemMap>(owner)
            .unwrap()
            .state
            .packet_phase = Some(0.4);
        sync_map_base_views(&mut world);
        assert_eq!(
            entity_component_changed_tick::<MapBasePaint>(&world, child),
            first
        );
        assert!(
            world
                .get::<MapBasePaint>(child)
                .unwrap()
                .0
                .state
                .packet_phase
                .is_none()
        );
        world.increment_change_tick();
        world.get_mut::<EvaSystemMap>(owner).unwrap().state.statuses[0] = MapStatus::Fail;
        sync_map_base_views(&mut world);
        assert_ne!(
            entity_component_changed_tick::<MapBasePaint>(&world, child),
            first
        );
    }
}

/// Packet-only changes leave nodes, links, labels, and frames in a retained fragment.
pub(crate) fn sync_map_base_views(world: &mut World) {
    if !view_inputs_changed::<EvaSystemMap>(world, "map_base") {
        return;
    }
    world.init_resource::<MapBaseItems>();
    let mut query = world.query::<(Entity, &EvaSystemMap, &UiLayoutResult)>();
    let pending: Vec<_> = query
        .iter(world)
        .filter_map(|(owner, map, layout)| {
            let model_changed = entity_component_changed_tick::<EvaSystemMap>(world, owner);
            let layout_changed = entity_component_changed_tick::<UiLayoutResult>(world, owner);
            let previous = world.resource::<MapBaseItems>().0.get(&owner);
            if previous.is_some_and(|previous| {
                previous.model_changed == model_changed
                    && previous.layout_changed == layout_changed
                    && world.get_entity(previous.child).is_ok()
            }) {
                return None;
            }
            let snapshot = if previous
                .and_then(|previous| world.get::<MapBasePaint>(previous.child))
                .is_some_and(|base| base.matches(map))
            {
                None
            } else {
                let mut base = map.clone();
                base.state.packet_phase = None;
                base.state.packet_step = None;
                Some(MapBasePaint(base))
            };
            Some((owner, snapshot, *layout, model_changed, layout_changed))
        })
        .collect();
    let removed: Vec<_> = world
        .resource::<MapBaseItems>()
        .0
        .keys()
        .copied()
        .filter(|owner| {
            world.get::<EvaSystemMap>(*owner).is_none()
                || world.get::<UiLayoutResult>(*owner).is_none()
        })
        .collect();
    if pending.is_empty() && removed.is_empty() {
        return;
    }
    // Direct component theme updates bypass WidgetDefinition::insert. Register
    // faces only when the retained base fragment actually changes.
    for (_, snapshot, _, _, _) in &pending {
        if let Some(MapBasePaint(map)) = snapshot {
            for face in [
                &map.theme.typography.action,
                &map.theme.typography.mincho,
                &map.theme.typography.mono,
                &map.theme.typography.serif,
            ] {
                bbui_text::register_ui_font_face_if_used(world, face);
            }
        }
    }
    let mut items = world.remove_resource::<MapBaseItems>().unwrap_or_default();
    for owner in removed {
        if let Some(previous) = items.0.remove(&owner)
            && world.get_entity(previous.child).is_ok()
        {
            detach_from_parent(world, previous.child);
            world.despawn(previous.child);
        }
    }
    for (owner, snapshot, layout, model_changed, layout_changed) in pending {
        let child = match items.0.get(&owner).map(|previous| previous.child) {
            Some(child) if world.get_entity(child).is_ok() => child,
            _ => {
                let child = world
                    .spawn((
                        UiNode,
                        UiVisible(true),
                        WidgetPaintOwner(std::any::TypeId::of::<MapBasePaint>()),
                    ))
                    .id();
                let _ = set_parent(world, child, owner);
                child
            }
        };
        if let Some(snapshot) = snapshot {
            world.entity_mut(child).insert(snapshot);
        }
        if world.get::<UiLayoutResult>(child) != Some(&layout) {
            set_layout_result(world, child, layout);
        }
        items.0.insert(
            owner,
            MapBaseOwner {
                child,
                model_changed,
                layout_changed,
            },
        );
    }
    world.insert_resource(items);
}

#[derive(Default)]
struct SystemMapNodeOwner {
    entities: Vec<Entity>,
    topology: Option<Arc<MapTopology>>,
    statuses: Vec<MapStatus>,
    selected: Option<usize>,
    interactive: bool,
    geometry: Option<(crate::system_map::MapLayout, bool, u32)>,
    model_changed: Option<u32>,
    layout_changed: Option<u32>,
}

#[derive(Resource, Default)]
struct SystemMapNodeItems {
    owners: HashMap<Entity, SystemMapNodeOwner>,
}

/// Update AccessKit nodes only when the painted map geometry or semantic state
/// changes. Packet and flicker motion cannot churn the semantic child tree.
pub(crate) fn sync_system_map_node_views(world: &mut World) {
    if !world.contains_resource::<SystemMapNodeAccessibility>() {
        return;
    }
    if !view_inputs_changed::<EvaSystemMap>(world, "map_nodes") {
        return;
    }
    world.init_resource::<SystemMapNodeItems>();
    let mut query = world.query::<(Entity, &EvaSystemMap, &UiLayoutResult)>();
    let mut changed = Vec::new();
    for (owner, map, layout) in query.iter(world) {
        let model_changed = entity_component_changed_tick::<EvaSystemMap>(world, owner);
        let layout_changed = entity_component_changed_tick::<UiLayoutResult>(world, owner);
        let previous = world.resource::<SystemMapNodeItems>().owners.get(&owner);
        if previous.is_some_and(|previous| {
            previous.model_changed == model_changed && previous.layout_changed == layout_changed
        }) {
            continue;
        }
        let geometry = (map.layout(), map.compact, map.min_scale.to_bits());
        if previous.is_some_and(|previous| {
            previous.layout_changed == layout_changed
                && previous.geometry == Some(geometry)
                && previous.interactive == map.interactive
                && previous.selected == map.state.selected
                && previous.statuses == map.state.statuses
                && previous
                    .topology
                    .as_ref()
                    .is_some_and(|topology| Arc::ptr_eq(topology, &map.topology))
                && previous.entities.len() == map.topology.nodes().len()
        }) {
            changed.push((owner, None, model_changed, layout_changed));
        } else {
            changed.push((
                owner,
                Some((map.clone(), *layout)),
                model_changed,
                layout_changed,
            ));
        }
    }
    let removed: Vec<_> = world
        .resource::<SystemMapNodeItems>()
        .owners
        .keys()
        .copied()
        .filter(|owner| {
            world.get::<EvaSystemMap>(*owner).is_none()
                || world.get::<UiLayoutResult>(*owner).is_none()
        })
        .collect();
    if changed.is_empty() && removed.is_empty() {
        return;
    }
    let mut items = world
        .remove_resource::<SystemMapNodeItems>()
        .unwrap_or_default();
    for owner in removed {
        if let Some(previous) = items.owners.remove(&owner) {
            for entity in previous.entities {
                if world.get_entity(entity).is_ok() {
                    detach_from_parent(world, entity);
                    world.despawn(entity);
                }
            }
        }
    }
    for (owner, snapshot, model_changed, layout_changed) in changed {
        let previous = items.owners.entry(owner).or_default();
        if let Some((map, layout)) = snapshot {
            if map.validate().is_err() {
                for entity in previous.entities.drain(..) {
                    if world.get_entity(entity).is_ok() {
                        detach_from_parent(world, entity);
                        world.despawn(entity);
                    }
                }
                previous.model_changed = model_changed;
                previous.layout_changed = layout_changed;
                continue;
            }
            let count = map.topology.nodes().len();
            while previous.entities.len() > count {
                if let Some(entity) = previous.entities.pop()
                    && world.get_entity(entity).is_ok()
                {
                    detach_from_parent(world, entity);
                    world.despawn(entity);
                }
            }
            while previous.entities.len() < count {
                let entity = world
                    .spawn((UiNode, UiVisible(true), UiRole::new("system-map-node")))
                    .id();
                let _ = set_parent(world, entity, owner);
                previous.entities.push(entity);
            }
            let frame = map_frame(&map, ClipRect::from(layout.rect));
            for (index, entity) in previous.entities.iter().copied().enumerate() {
                let node = &map.topology.nodes()[index];
                let control = SystemMapNodeControl {
                    owner,
                    index,
                    count,
                    label: node.label.clone(),
                    status: map
                        .state
                        .statuses
                        .get(index)
                        .copied()
                        .unwrap_or(node.status),
                    selected: map.state.selected == Some(index),
                    enabled: map.interactive,
                };
                if world.get::<SystemMapNodeControl>(entity) != Some(&control) {
                    world.entity_mut(entity).insert(control);
                }
                let proxy = bbui_core::UiAccessibleProxy {
                    owner,
                    enabled: map.interactive,
                };
                if world.get::<bbui_core::UiAccessibleProxy>(entity) != Some(&proxy) {
                    world.entity_mut(entity).insert(proxy);
                }
                set_enabled(world, entity, map.interactive);
                if let Some(placed) = map.geometry().placed_node(index) {
                    let bounds = frame.box_at(placed.center, placed.size);
                    set_layout_result(
                        world,
                        entity,
                        UiLayoutResult {
                            window: layout.window,
                            rect: Rect::new(bounds.x, bounds.y, bounds.width, bounds.height),
                            clip: layout.clip,
                            z: layout.z.saturating_add(1),
                            content_size: [bounds.width, bounds.height],
                            dpi_scale: layout.dpi_scale,
                        },
                    );
                }
            }
            previous.topology = Some(map.topology.clone());
            previous.statuses.clone_from(&map.state.statuses);
            previous.selected = map.state.selected;
            previous.interactive = map.interactive;
            previous.geometry = Some((map.layout(), map.compact, map.min_scale.to_bits()));
        }
        previous.model_changed = model_changed;
        previous.layout_changed = layout_changed;
    }
    world.insert_resource(items);
}

fn select_system_map(
    world: &mut World,
    target: Entity,
    position: Option<[f32; 2]>,
    key: Option<UiKeyCode>,
    emitted: &mut Vec<SystemMapEvent>,
) -> bool {
    let Some(map) = world.get::<EvaSystemMap>(target) else {
        return false;
    };
    if !map.interactive {
        return false;
    }
    let toggle = position.is_some() || matches!(key, Some(UiKeyCode::Enter | UiKeyCode::Space));
    let next = if let Some(position) = position {
        let Some(layout) = world.get::<UiLayoutResult>(target) else {
            return false;
        };
        map_hit(map, ClipRect::from(layout.rect), position)
    } else if let Some(key) = key {
        let count = map.topology.nodes().len();
        if count == 0 {
            return true;
        }
        match key {
            UiKeyCode::Enter | UiKeyCode::Space => map.state.selected,
            UiKeyCode::Home => Some(0),
            UiKeyCode::End => Some(count - 1),
            UiKeyCode::ArrowLeft | UiKeyCode::ArrowUp => {
                Some(map.state.selected.map_or(0, |at| at.saturating_sub(1)))
            }
            UiKeyCode::ArrowRight | UiKeyCode::ArrowDown => {
                Some(map.state.selected.map_or(0, |at| (at + 1).min(count - 1)))
            }
            _ => return false,
        }
    } else {
        return false;
    };
    apply_system_map_selection(world, target, next, toggle, emitted)
}

pub(crate) fn select_system_map_index(
    world: &mut World,
    target: Entity,
    index: usize,
    emitted: &mut Vec<SystemMapEvent>,
) -> bool {
    if !world
        .get::<EvaSystemMap>(target)
        .is_some_and(|map| map.interactive && index < map.topology.nodes().len())
    {
        return false;
    }
    apply_system_map_selection(world, target, Some(index), true, emitted)
}

fn apply_system_map_selection(
    world: &mut World,
    target: Entity,
    next: Option<usize>,
    toggle: bool,
    emitted: &mut Vec<SystemMapEvent>,
) -> bool {
    let Some(mut map) = world.get_mut::<EvaSystemMap>(target) else {
        return false;
    };
    let before = map.state.selected;
    if !toggle && before == next {
        return true;
    }
    let id = next
        .and_then(|at| map.topology.nodes().get(at))
        .map(|node| node.id.clone());
    let topology = map.topology.clone();
    let chosen = map.state.select(&topology, id.as_deref());
    if let Ok(chosen) = chosen
        && before != map.state.selected
    {
        emitted.push(SystemMapEvent::Selected { target, id: chosen });
    }
    true
}

pub(crate) fn process_system_map_event(
    world: &mut World,
    event: &UiRoutedEvent,
    emitted: &mut Vec<SystemMapEvent>,
) -> bool {
    match event {
        UiRoutedEvent::Click {
            target,
            button: UiPointerButton::Primary,
            position,
            ..
        } if world.get::<EvaSystemMap>(*target).is_some() => {
            select_system_map(world, *target, Some(*position), None, emitted)
        }
        UiRoutedEvent::ClickWithModifiers {
            target,
            button: UiPointerButton::Primary,
            ..
        } if world.get::<EvaSystemMap>(*target).is_some() => true,
        UiRoutedEvent::Key {
            target,
            key,
            pressed: true,
            ..
        } if world.get::<EvaSystemMap>(*target).is_some() => {
            select_system_map(world, *target, None, Some(*key), emitted)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        EvaPreset, EvaTheme,
        system_map::{MapAlert, MapLayout, MapNode, MapPlate, MapTopology, system_map_triad},
    };
    use bbui_layout::Rect;
    use bbui_style::ThemeKind;
    use std::sync::Arc;
    #[test]
    fn click_selects_and_second_click_clears() {
        let Ok(topology) = MapTopology::new(
            vec![MapNode::new("a", "A")],
            vec![],
            vec![],
            None,
            MapPlate::default(),
        ) else {
            panic!("valid fixture");
        };
        let mut world = World::new();
        let map = EvaSystemMap::new(
            EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
            Arc::new(topology),
            MapLayout::Ring,
            false,
        );
        let entity = world
            .spawn((
                map,
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: Rect::new(0.0, 0.0, 720.0, 400.0),
                    clip: None,
                    z: 1,
                    content_size: [720.0, 400.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        let bounds = world
            .get::<EvaSystemMap>(entity)
            .map(|map| map.geometry().placed[0].center);
        let Some(center) = bounds else {
            panic!("placed fixture");
        };
        let Some(map) = world.get::<EvaSystemMap>(entity) else {
            panic!("mounted fixture");
        };
        let frame = crate::paint::system_map::map_frame(
            map,
            ClipRect {
                x: 0.0,
                y: 0.0,
                width: 720.0,
                height: 400.0,
            },
        );
        let point = frame.point(center);
        let mut emitted = Vec::new();
        assert!(select_system_map(
            &mut world,
            entity,
            Some(point),
            None,
            &mut emitted
        ));
        assert!(
            world
                .get::<EvaSystemMap>(entity)
                .is_some_and(|map| map.state.selected == Some(0))
        );
        assert!(select_system_map(
            &mut world,
            entity,
            Some(point),
            None,
            &mut emitted
        ));
        assert!(
            world
                .get::<EvaSystemMap>(entity)
                .is_some_and(|map| map.state.selected.is_none())
        );
        assert_eq!(emitted.len(), 2);
        assert!(select_system_map(
            &mut world,
            entity,
            None,
            Some(UiKeyCode::Home),
            &mut emitted
        ));
        assert!(select_system_map(
            &mut world,
            entity,
            None,
            Some(UiKeyCode::ArrowLeft),
            &mut emitted
        ));
        assert!(
            world
                .get::<EvaSystemMap>(entity)
                .is_some_and(|map| map.state.selected == Some(0))
        );
        assert_eq!(emitted.len(), 3);
    }

    #[test]
    fn semantic_nodes_keep_ids_and_bounds_through_map_state_changes() {
        use crate::system_map::{MapStatus, SystemMapNodeAccessibility, SystemMapNodeControl};
        let (topology, state) = system_map_triad(MapAlert::Contact, &[]).unwrap();
        let mut world = World::new();
        world.init_resource::<SystemMapNodeAccessibility>();
        let window = world.spawn_empty().id();
        let mut map = EvaSystemMap::new(
            EvaTheme::default(),
            topology.clone(),
            MapLayout::Triad,
            false,
        );
        map.state = state;
        let owner = world
            .spawn((
                map,
                UiLayoutResult {
                    window,
                    rect: Rect::new(0.0, 0.0, 720.0, 400.0),
                    clip: None,
                    z: 1,
                    content_size: [720.0, 400.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        sync_system_map_node_views(&mut world);
        let nodes = world
            .resource::<SystemMapNodeItems>()
            .owners
            .get(&owner)
            .unwrap()
            .entities
            .clone();
        assert_eq!(nodes.len(), topology.nodes().len());
        for (index, entity) in nodes.iter().copied().enumerate() {
            let control = world.get::<SystemMapNodeControl>(entity).unwrap();
            assert_eq!(control.index, index);
            assert_eq!(control.label, topology.nodes()[index].label);
            let bounds = world.get::<UiLayoutResult>(entity).unwrap().rect;
            assert!(bounds.width > 0.0 && bounds.height > 0.0);
        }
        let mut emitted = Vec::new();
        world.increment_change_tick();
        assert!(select_system_map_index(&mut world, owner, 1, &mut emitted));
        world
            .get_mut::<EvaSystemMap>(owner)
            .unwrap()
            .state
            .set_status(1, MapStatus::Fail);
        sync_system_map_node_views(&mut world);
        assert_eq!(
            world
                .resource::<SystemMapNodeItems>()
                .owners
                .get(&owner)
                .unwrap()
                .entities,
            nodes
        );
        let selected = world.get::<SystemMapNodeControl>(nodes[1]).unwrap();
        assert!(selected.selected);
        assert_eq!(selected.status, MapStatus::Fail);
        assert_eq!(emitted.len(), 1);
        world.increment_change_tick();
        world
            .get_mut::<EvaSystemMap>(owner)
            .unwrap()
            .state
            .packet_phase = Some(0.5);
        sync_system_map_node_views(&mut world);
        assert_eq!(
            world
                .resource::<SystemMapNodeItems>()
                .owners
                .get(&owner)
                .unwrap()
                .entities,
            nodes
        );
        world.increment_change_tick();
        world
            .get_mut::<EvaSystemMap>(owner)
            .unwrap()
            .state
            .statuses
            .clear();
        sync_system_map_node_views(&mut world);
        assert!(
            nodes
                .iter()
                .all(|entity| world.get_entity(*entity).is_err())
        );
        world.increment_change_tick();
        world.get_mut::<EvaSystemMap>(owner).unwrap().state.statuses =
            topology.nodes().iter().map(|node| node.status).collect();
        sync_system_map_node_views(&mut world);
        let restored = world
            .resource::<SystemMapNodeItems>()
            .owners
            .get(&owner)
            .unwrap()
            .entities
            .clone();
        assert_eq!(restored.len(), topology.nodes().len());
        world.despawn(owner);
        sync_system_map_node_views(&mut world);
        assert!(
            restored
                .iter()
                .all(|entity| world.get_entity(*entity).is_err())
        );
    }
}
