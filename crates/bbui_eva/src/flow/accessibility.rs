use super::*;
use crate::paint::logic_flow::{flow_element_rect, flow_frame};
use crate::view_sync::{
    component_changed_tick as entity_component_changed_tick, set_enabled, set_layout_result,
    set_visible, view_inputs_changed,
};
use bbui_core::{UiNode, UiVisible, detach_from_parent, set_parent};
use bbui_layout::{Rect, UiLayoutResult};
use bbui_render::ClipRect;
use bbui_style::UiRole;
use bevy::prelude::*;
use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
};

#[derive(Default)]
struct FlowCellOwner {
    entities: HashMap<String, Entity>,
    graph: Option<Arc<FlowGraph>>,
    breached: BTreeSet<String>,
    selected: Option<String>,
    positions: HashMap<String, [f32; 2]>,
    pan: [f32; 2],
    zoom: f32,
    fit_view: bool,
    phone_fit: bool,
    banner_scale: f32,
    interactive: bool,
    model_changed: Option<u32>,
    layout_changed: Option<u32>,
}

impl FlowCellOwner {
    fn same_geometry(&self, flow: &EvaLogicFlow) -> bool {
        self.graph
            .as_ref()
            .is_some_and(|graph| Arc::ptr_eq(graph, &flow.graph))
            && self.positions == flow.positions
            && self.pan == flow.pan
            && self.zoom == flow.zoom
            && self.fit_view == flow.fit_view
            && self.phone_fit == flow.phone_fit
            && self.banner_scale == flow.style.banner_scale
            && self.interactive == flow.interactive
    }

    fn same_semantics(&self, flow: &EvaLogicFlow) -> bool {
        self.same_geometry(flow) && self.breached == flow.breached && self.selected == flow.selected
    }

    fn clear(&mut self, world: &mut World) {
        for entity in self.entities.drain().map(|(_, entity)| entity) {
            if world.get_entity(entity).is_ok() {
                detach_from_parent(world, entity);
                world.despawn(entity);
            }
        }
    }
}

#[derive(Resource, Default)]
struct FlowCellItems(HashMap<Entity, FlowCellOwner>);

enum FlowCellUpdate {
    None,
    State(EvaLogicFlow, Vec<String>),
    Full(EvaLogicFlow, UiLayoutResult),
}

/// Semantic children follow the same geometry and cell IDs as painting and
/// pointer hit testing. Packet-only updates leave the children untouched.
pub(crate) fn sync_flow_cell_views(world: &mut World) {
    if !world.contains_resource::<FlowCellAccessibility>() {
        return;
    }
    if !view_inputs_changed::<EvaLogicFlow>(world, "flow_cells") {
        return;
    }
    world.init_resource::<FlowCellItems>();
    let mut query = world.query::<(Entity, &EvaLogicFlow, &UiLayoutResult)>();
    let mut changed = Vec::new();
    for (owner, flow, layout) in query.iter(world) {
        let model_changed = entity_component_changed_tick::<EvaLogicFlow>(world, owner);
        let layout_changed = entity_component_changed_tick::<UiLayoutResult>(world, owner);
        let previous = world.resource::<FlowCellItems>().0.get(&owner);
        if previous.is_some_and(|previous| {
            previous.model_changed == model_changed && previous.layout_changed == layout_changed
        }) {
            continue;
        }
        if previous.is_some_and(|previous| {
            previous.layout_changed == layout_changed && previous.same_semantics(flow)
        }) {
            changed.push((owner, FlowCellUpdate::None, model_changed, layout_changed));
        } else if let Some(previous) = previous.filter(|previous| {
            previous.layout_changed == layout_changed && previous.same_geometry(flow)
        }) {
            let mut ids: BTreeSet<String> = previous
                .breached
                .symmetric_difference(&flow.breached)
                .cloned()
                .collect();
            ids.extend(previous.selected.iter().cloned());
            ids.extend(flow.selected.iter().cloned());
            changed.push((
                owner,
                FlowCellUpdate::State(flow.clone(), ids.into_iter().collect()),
                model_changed,
                layout_changed,
            ));
        } else {
            changed.push((
                owner,
                FlowCellUpdate::Full(flow.clone(), *layout),
                model_changed,
                layout_changed,
            ));
        }
    }
    let removed: Vec<_> = world
        .resource::<FlowCellItems>()
        .0
        .keys()
        .copied()
        .filter(|owner| {
            world.get::<EvaLogicFlow>(*owner).is_none()
                || world.get::<UiLayoutResult>(*owner).is_none()
        })
        .collect();
    if changed.is_empty() && removed.is_empty() {
        return;
    }
    let mut items = world.remove_resource::<FlowCellItems>().unwrap_or_default();
    for owner in removed {
        if let Some(mut previous) = items.0.remove(&owner) {
            previous.clear(world);
        }
    }
    for (owner, snapshot, model_changed, layout_changed) in changed {
        let previous = items.0.entry(owner).or_default();
        match snapshot {
            FlowCellUpdate::None => {}
            FlowCellUpdate::State(flow, ids) => {
                for id in ids {
                    let Some(&entity) = previous.entities.get(&id) else {
                        continue;
                    };
                    if let Some(mut control) = world.get::<FlowCellControl>(entity).cloned() {
                        control.breached = flow.is_breached(&id);
                        control.selected = flow.selected.as_deref() == Some(&id);
                        if world.get::<FlowCellControl>(entity) != Some(&control) {
                            world.entity_mut(entity).insert(control);
                        }
                        let proxy = bbui_core::UiAccessibleProxy {
                            owner,
                            enabled: flow.interactive,
                        };
                        if world.get::<bbui_core::UiAccessibleProxy>(entity) != Some(&proxy) {
                            world.entity_mut(entity).insert(proxy);
                        }
                    }
                }
                previous.breached = flow.breached;
                previous.selected = flow.selected;
            }
            FlowCellUpdate::Full(flow, layout) => {
                if flow.validate().is_err() {
                    previous.clear(world);
                    *previous = FlowCellOwner::default();
                    previous.model_changed = model_changed;
                    previous.layout_changed = layout_changed;
                    continue;
                }
                let frame = flow_frame(&flow, ClipRect::from(layout.rect));
                let clip = layout
                    .clip
                    .and_then(|clip| clip.intersection(layout.rect))
                    .unwrap_or(layout.rect);
                let count = flow
                    .graph
                    .nodes()
                    .iter()
                    .map(|node| {
                        (0..node.len())
                            .filter(|&row| node.element_id(row).is_some())
                            .count()
                    })
                    .sum::<usize>();
                let mut seen = HashSet::with_capacity(count);
                let mut index = 0;
                for node in flow.graph.nodes() {
                    for row in 0..node.len() {
                        let Some(id) = node.element_id(row) else {
                            continue;
                        };
                        let label = match node {
                            FlowNode::Stack(stack) => stack.cells[row].label.trim(),
                            FlowNode::Listing(listing) => listing.lines[row].trim(),
                        };
                        let entity = *previous.entities.entry(id.to_owned()).or_insert_with(|| {
                            let entity = world
                                .spawn((UiNode, UiVisible(true), UiRole::new("logic-flow-cell")))
                                .id();
                            let _ = set_parent(world, entity, owner);
                            entity
                        });
                        seen.insert(id.to_owned());
                        let control = FlowCellControl {
                            owner,
                            id: id.to_owned(),
                            label: if label.is_empty() { id } else { label }.to_owned(),
                            index,
                            count,
                            breached: flow.is_breached(id),
                            selected: flow.selected.as_deref() == Some(id),
                            enabled: flow.interactive,
                        };
                        if world.get::<FlowCellControl>(entity) != Some(&control) {
                            world.entity_mut(entity).insert(control);
                        }
                        set_enabled(world, entity, flow.interactive);
                        let proxy = bbui_core::UiAccessibleProxy {
                            owner,
                            enabled: flow.interactive,
                        };
                        if world.get::<bbui_core::UiAccessibleProxy>(entity) != Some(&proxy) {
                            world.entity_mut(entity).insert(proxy);
                        }
                        if let Some(bounds) = flow_element_rect(&flow, frame, id) {
                            let rect = Rect::new(bounds.x, bounds.y, bounds.width, bounds.height);
                            set_visible(world, entity, rect.intersection(clip).is_some());
                            set_layout_result(
                                world,
                                entity,
                                UiLayoutResult {
                                    window: layout.window,
                                    rect,
                                    clip: Some(clip),
                                    z: layout.z.saturating_add(1),
                                    content_size: [bounds.width, bounds.height],
                                    dpi_scale: layout.dpi_scale,
                                },
                            );
                        }
                        index += 1;
                    }
                }
                let stale: Vec<_> = previous
                    .entities
                    .keys()
                    .filter(|id| !seen.contains(*id))
                    .cloned()
                    .collect();
                for id in stale {
                    if let Some(entity) = previous.entities.remove(&id)
                        && world.get_entity(entity).is_ok()
                    {
                        detach_from_parent(world, entity);
                        world.despawn(entity);
                    }
                }
                previous.graph = Some(flow.graph);
                previous.breached = flow.breached;
                previous.selected = flow.selected;
                previous.positions = flow.positions;
                previous.pan = flow.pan;
                previous.zoom = flow.zoom;
                previous.fit_view = flow.fit_view;
                previous.phone_fit = flow.phone_fit;
                previous.banner_scale = flow.style.banner_scale;
                previous.interactive = flow.interactive;
            }
        }
        previous.model_changed = model_changed;
        previous.layout_changed = layout_changed;
    }
    world.insert_resource(items);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        EvaTheme,
        flow::{FlowBanner, FlowCell, FlowListing, FlowNode, FlowPort, FlowStack},
    };

    #[test]
    fn banner_scale_repositions_semantic_cells_with_the_fitted_camera() {
        let mut stack = FlowStack::new("stack", "STACK", [0.0, 0.0], vec![FlowCell::new("a", "A")]);
        stack.banner = Some(FlowBanner {
            text: "EVA".into(),
            sub: Vec::new(),
        });
        let graph = Arc::new(FlowGraph::new(vec![FlowNode::Stack(stack)], vec![]).unwrap());
        let mut world = World::new();
        world.init_resource::<FlowCellAccessibility>();
        let owner = world
            .spawn((
                UiNode,
                EvaLogicFlow::new(EvaTheme::default(), graph),
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: Rect::new(0.0, 0.0, 700.0, 300.0),
                    clip: None,
                    z: 0,
                    content_size: [700.0, 300.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        sync_flow_cell_views(&mut world);
        let cell = world.resource::<FlowCellItems>().0[&owner].entities["a"];
        let before = world.get::<UiLayoutResult>(cell).unwrap().rect;

        world.increment_change_tick();
        world
            .get_mut::<EvaLogicFlow>(owner)
            .unwrap()
            .style
            .banner_scale = 1.5;
        sync_flow_cell_views(&mut world);
        let after = world.get::<UiLayoutResult>(cell).unwrap().rect;
        assert_ne!(before, after);
        let flow = world.get::<EvaLogicFlow>(owner).unwrap();
        let frame = flow_frame(
            flow,
            ClipRect::from(world.get::<UiLayoutResult>(owner).unwrap().rect),
        );
        let expected = flow_element_rect(flow, frame, "a").unwrap();
        assert_eq!(
            after,
            Rect::new(expected.x, expected.y, expected.width, expected.height)
        );
    }

    #[test]
    fn cells_keep_stable_semantics_through_packets_pan_and_graph_replacement() {
        let graph = Arc::new(
            FlowGraph::new(
                vec![
                    FlowNode::Stack(FlowStack::new(
                        "stack",
                        "STACK",
                        [0.0, 0.0],
                        vec![FlowCell::new("a", "ALPHA"), FlowCell::new("b", "BETA")],
                    )),
                    FlowNode::Listing(FlowListing {
                        ports: vec![FlowPort {
                            id: "port".into(),
                            at: 0,
                        }],
                        ..FlowListing::new(
                            "listing",
                            "LISTING",
                            [180.0, 0.0],
                            vec!["mov r0, r1".into()],
                        )
                    }),
                ],
                vec![],
            )
            .unwrap(),
        );
        let mut world = World::new();
        world.init_resource::<FlowCellAccessibility>();
        let mut flow = EvaLogicFlow::new(EvaTheme::default(), graph);
        flow.fit_view = false;
        let owner = world
            .spawn((
                UiNode,
                flow,
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: Rect::new(0.0, 0.0, 600.0, 300.0),
                    clip: None,
                    z: 0,
                    content_size: [600.0, 300.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        sync_flow_cell_views(&mut world);
        let ids = |world: &World| -> HashMap<String, Entity> {
            world
                .iter_entities()
                .filter_map(|entry| {
                    entry
                        .get::<FlowCellControl>()
                        .filter(|cell| cell.owner == owner)
                        .map(|cell| (cell.id.clone(), entry.id()))
                })
                .collect()
        };
        let before = ids(&world);
        assert_eq!(before.len(), 3);
        let alpha = before["a"];
        let prior_bounds = world.get::<UiLayoutResult>(alpha).unwrap().rect;
        let prior_tick = entity_component_changed_tick::<FlowCellControl>(&world, alpha);
        world.increment_change_tick();
        {
            let mut flow = world.get_mut::<EvaLogicFlow>(owner).unwrap();
            flow.pulses.insert("pulse".into(), 0.5);
            flow.strike_motion_ms.insert("a".into(), 25);
        }
        sync_flow_cell_views(&mut world);
        assert_eq!(ids(&world), before);
        assert_eq!(
            entity_component_changed_tick::<FlowCellControl>(&world, alpha),
            prior_tick
        );

        world.increment_change_tick();
        {
            let mut flow = world.get_mut::<EvaLogicFlow>(owner).unwrap();
            flow.breached.insert("a".into());
            flow.selected = Some("a".into());
            flow.pan[0] = 24.0;
        }
        sync_flow_cell_views(&mut world);
        assert_eq!(ids(&world), before);
        let control = world.get::<FlowCellControl>(alpha).unwrap();
        assert!(control.breached && control.selected);
        assert_eq!(
            world.get::<UiLayoutResult>(alpha).unwrap().rect.x,
            prior_bounds.x + 24.0
        );
        assert!(!world.get::<FlowCellControl>(before["b"]).unwrap().breached);

        world.increment_change_tick();
        world.get_mut::<EvaLogicFlow>(owner).unwrap().pan[0] = -2000.0;
        sync_flow_cell_views(&mut world);
        assert!(!world.get::<UiVisible>(alpha).unwrap().0);

        let replacement = Arc::new(
            FlowGraph::new(
                vec![FlowNode::Stack(FlowStack::new(
                    "stack",
                    "STACK",
                    [0.0, 0.0],
                    vec![FlowCell::new("a", "ALPHA"), FlowCell::new("c", "GAMMA")],
                ))],
                vec![],
            )
            .unwrap(),
        );
        world.increment_change_tick();
        world
            .get_mut::<EvaLogicFlow>(owner)
            .unwrap()
            .set_graph(replacement);
        sync_flow_cell_views(&mut world);
        let after = ids(&world);
        assert_eq!(after.len(), 2);
        assert_eq!(after["a"], alpha);
        assert!(!after.contains_key("b"));
        assert!(after.contains_key("c"));
        world.increment_change_tick();
        world.get_mut::<EvaLogicFlow>(owner).unwrap().pan[0] = f32::NAN;
        sync_flow_cell_views(&mut world);
        assert!(ids(&world).is_empty());
        world.increment_change_tick();
        world.get_mut::<EvaLogicFlow>(owner).unwrap().pan[0] = 0.0;
        sync_flow_cell_views(&mut world);
        assert_eq!(ids(&world).len(), 2);
        world.despawn(owner);
        sync_flow_cell_views(&mut world);
        assert!(ids(&world).is_empty());
    }
}
