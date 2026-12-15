use super::*;
use crate::paint::logic_flow::{
    flow_element_rect, flow_frame, flow_node_position, flow_node_size, flow_top_inset,
};
use crate::view_sync::{
    component_changed_tick as entity_component_changed_tick, set_layout_result, view_inputs_changed,
};
use bbui_core::{
    UiKeyCode, UiModifiers, UiNode, UiPointerButton, UiRoutedEvent, UiRoutedEvents, UiVisible,
    detach_from_parent, set_parent,
};
use bbui_layout::UiLayoutResult;
use bbui_render::ClipRect;
use bbui_widgets::WidgetPaintOwner;
use bevy::prelude::*;

#[derive(Message, Debug, Clone, PartialEq)]
pub enum FlowEvent {
    Breached {
        target: Entity,
        id: String,
        breached: bool,
    },
    Selected {
        target: Entity,
        id: String,
    },
    NodeMoved {
        target: Entity,
        id: String,
        position: [f32; 2],
    },
    ViewportChanged {
        target: Entity,
        pan: [f32; 2],
        zoom: f32,
    },
}

#[doc(hidden)]
#[derive(Resource, Default)]
pub struct FlowProxyActions(pub Vec<(Entity, String)>);

pub(crate) fn process_flow_proxy_actions(world: &mut World) {
    let actions = std::mem::take(&mut world.resource_mut::<FlowProxyActions>().0);
    let mut emitted = Vec::new();
    for (target, id) in actions {
        toggle_cell(world, target, &id, &mut emitted);
    }
    world.write_message_batch(emitted);
}

pub(crate) fn process_flow_input(world: &mut World) {
    let events = world.resource::<UiRoutedEvents>().events.clone();
    let mut emitted = Vec::new();
    for event in &events {
        process_logic_flow_event(world, event, &mut emitted);
    }
    world.write_message_batch(emitted);
}

#[derive(Resource, Default)]
pub(crate) struct FlowBaseItems(HashMap<Entity, FlowBaseOwner>);

struct FlowBaseOwner {
    child: Entity,
    model_changed: Option<u32>,
    layout_changed: Option<u32>,
}

/// Keep graph geometry and text in a retained fragment. A packet update only
/// repaints the parent overlay; graph changes replace this snapshot.
pub(crate) fn sync_flow_base_views(world: &mut World) {
    if !view_inputs_changed::<EvaLogicFlow>(world, "flow_base") {
        return;
    }
    world.init_resource::<FlowBaseItems>();
    let mut query = world.query::<(Entity, &EvaLogicFlow, &UiLayoutResult)>();
    let pending: Vec<_> = query
        .iter(world)
        .filter_map(|(owner, flow, layout)| {
            let model_changed = entity_component_changed_tick::<EvaLogicFlow>(world, owner);
            let layout_changed = entity_component_changed_tick::<UiLayoutResult>(world, owner);
            if world
                .resource::<FlowBaseItems>()
                .0
                .get(&owner)
                .is_some_and(|previous| {
                    previous.model_changed == model_changed
                        && previous.layout_changed == layout_changed
                        && world.get_entity(previous.child).is_ok()
                })
            {
                return None;
            }
            let previous = world.resource::<FlowBaseItems>().0.get(&owner);
            let snapshot = if previous
                .and_then(|previous| world.get::<FlowBasePaint>(previous.child))
                .is_some_and(|base| base.matches(flow))
            {
                None
            } else {
                let mut base = flow.clone();
                base.pulses.clear();
                Some(FlowBasePaint(base))
            };
            Some((owner, snapshot, *layout, model_changed, layout_changed))
        })
        .collect();
    let removed: Vec<_> = world
        .resource::<FlowBaseItems>()
        .0
        .keys()
        .copied()
        .filter(|owner| {
            world.get::<EvaLogicFlow>(*owner).is_none()
                || world.get::<UiLayoutResult>(*owner).is_none()
        })
        .collect();
    if pending.is_empty() && removed.is_empty() {
        return;
    }
    let mut items = world.remove_resource::<FlowBaseItems>().unwrap_or_default();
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
                        WidgetPaintOwner(std::any::TypeId::of::<FlowBasePaint>()),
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
            FlowBaseOwner {
                child,
                model_changed,
                layout_changed,
            },
        );
    }
    world.insert_resource(items);
}

#[derive(Clone)]
enum FlowDrag {
    Pan,
    Node(String),
    Cell(String),
}
#[derive(Clone)]
struct FlowGesture {
    target: Entity,
    start: [f32; 2],
    last: [f32; 2],
    mode: FlowDrag,
    moved: bool,
}
#[derive(Resource, Default)]
pub(crate) struct FlowGestures(HashMap<Entity, FlowGesture>);

fn annotated_down(
    world: &World,
    window: Entity,
    target: Entity,
    button: UiPointerButton,
    position: [f32; 2],
) -> bool {
    world.get_resource::<UiRoutedEvents>().is_some_and(|events|events.events.iter().any(|event|matches!(event,UiRoutedEvent::PointerDownWithModifiers {window:w,target:t,button:b,position:p,..} if *w==window && *t==target && *b==button && *p==position)))
}
fn flow_hit(flow: &EvaLogicFlow, rect: ClipRect, point: [f32; 2]) -> Option<FlowDrag> {
    let frame = flow_frame(flow, rect);
    let local = frame.inverse(point);
    for node in flow.graph.nodes().iter().rev() {
        let pos = flow_node_position(flow, node);
        let size = flow_node_size(flow, node);
        if local[0] < pos[0]
            || local[0] > pos[0] + size[0]
            || local[1] < pos[1]
            || local[1] > pos[1] + size[1]
        {
            continue;
        }
        let row = match node {
            FlowNode::Stack(stack) => {
                let y = local[1] - pos[1] - stack.body_y();
                (y >= 0.0).then_some((y / stack.pitch()).floor() as usize)
            }
            FlowNode::Listing(listing) => {
                let y = local[1] - pos[1] - listing.body_y() - 4.0;
                (y >= 0.0).then_some((y / FLOW_LISTING_LINE).floor() as usize)
            }
        };
        if let Some(row) = row
            && let Some(cell) = node.element_id(row)
            && let Some(cell_rect) = flow_element_rect(flow, frame, cell)
            && point[0] >= cell_rect.x
            && point[0] <= cell_rect.x + cell_rect.width
            && point[1] >= cell_rect.y
            && point[1] <= cell_rect.y + cell_rect.height
        {
            return Some(FlowDrag::Cell(cell.to_owned()));
        }
        return Some(FlowDrag::Node(node.id().to_owned()));
    }
    None
}
fn fit(flow: &mut EvaLogicFlow, rect: ClipRect) {
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for node in flow.graph.nodes() {
        let p = flow_node_position(flow, node);
        let s = flow_node_size(flow, node);
        for a in 0..2 {
            min[a] = min[a].min(p[a]);
            max[a] = max[a].max(p[a] + s[a]);
        }
    }
    if !min[0].is_finite() {
        return;
    }
    let span = [(max[0] - min[0]).max(1.0), (max[1] - min[1]).max(1.0)];
    let top_inset = flow_top_inset(rect.height);
    let zoom = ((rect.width - 50.0) / span[0])
        .min((rect.height - 2.0 * top_inset) / span[1])
        .clamp(0.25, 4.0);
    flow.zoom = zoom;
    flow.pan = [
        -(min[0] + max[0]) * 0.5 * zoom,
        rect.height * 0.5 - top_inset - (min[1] + max[1]) * 0.5 * zoom,
    ];
}
fn control_click(flow: &mut EvaLogicFlow, rect: ClipRect, point: [f32; 2]) -> bool {
    if !flow.controls
        || point[0] < rect.x + rect.width - 40.0
        || point[0] > rect.x + rect.width - 12.0
    {
        return false;
    }
    let row = ((point[1] - rect.y - 12.0) / 31.0).floor() as i32;
    if !(0..=2).contains(&row) || (point[1] - rect.y - 12.0).rem_euclid(31.0) > 28.0 {
        return false;
    }
    match row {
        0 => flow.zoom = (flow.zoom * 1.2).min(4.0),
        1 => flow.zoom = (flow.zoom / 1.2).max(0.25),
        _ => fit(flow, rect),
    }
    true
}
pub(crate) fn toggle_cell(
    world: &mut World,
    target: Entity,
    id: &str,
    emitted: &mut Vec<FlowEvent>,
) {
    let Some(mut flow) = world.get_mut::<EvaLogicFlow>(target) else {
        return;
    };
    if !flow.interactive || !flow.graph.contains_element(id) {
        return;
    }
    let breached = if flow.breached.remove(id) {
        false
    } else {
        flow.breached.insert(id.to_owned());
        true
    };
    flow.selected = Some(id.to_owned());
    emitted.push(FlowEvent::Breached {
        target,
        id: id.to_owned(),
        breached,
    });
}
fn begin(
    world: &mut World,
    window: Entity,
    target: Entity,
    position: [f32; 2],
    emitted: &mut Vec<FlowEvent>,
) -> bool {
    let Some(rect) = world
        .get::<UiLayoutResult>(target)
        .map(|layout| ClipRect::from(layout.rect))
    else {
        return false;
    };
    let Some(flow) = world.get::<EvaLogicFlow>(target) else {
        return false;
    };
    if !flow.interactive {
        return false;
    }
    let effective = flow_frame(flow, rect);
    let mode = flow_hit(flow, rect, position).unwrap_or(FlowDrag::Pan);
    if let Some(mut flow) = world.get_mut::<EvaLogicFlow>(target)
        && (flow.pan != effective.pan || flow.zoom != effective.zoom)
    {
        flow.pan = effective.pan;
        flow.zoom = effective.zoom;
    }
    if let Some(mut flow) = world.get_mut::<EvaLogicFlow>(target)
        && control_click(&mut flow, rect, position)
    {
        emitted.push(FlowEvent::ViewportChanged {
            target,
            pan: flow.pan,
            zoom: flow.zoom,
        });
        return true;
    }
    world.resource_mut::<FlowGestures>().0.insert(
        window,
        FlowGesture {
            target,
            start: position,
            last: position,
            mode,
            moved: false,
        },
    );
    true
}
fn move_gesture(world: &mut World, window: Entity, target: Entity, position: [f32; 2]) -> bool {
    let Some(mut gesture) = world.resource_mut::<FlowGestures>().0.get(&window).cloned() else {
        return false;
    };
    if gesture.target != target {
        return false;
    }
    let dx = position[0] - gesture.last[0];
    let dy = position[1] - gesture.last[1];
    gesture.moved |= (position[0] - gesture.start[0]).abs() > 3.0
        || (position[1] - gesture.start[1]).abs() > 3.0;
    if gesture.moved
        && let Some(mut flow) = world.get_mut::<EvaLogicFlow>(target)
    {
        match &gesture.mode {
            FlowDrag::Pan => {
                flow.pan[0] += dx;
                flow.pan[1] += dy;
            }
            FlowDrag::Node(id) => {
                if let Some(node) = flow.graph.node(id) {
                    let before = flow
                        .positions
                        .get(id)
                        .copied()
                        .unwrap_or_else(|| node.position());
                    let zoom = flow.zoom;
                    flow.positions
                        .insert(id.clone(), [before[0] + dx / zoom, before[1] + dy / zoom]);
                }
            }
            FlowDrag::Cell(_) => {}
        }
    }
    gesture.last = position;
    world
        .resource_mut::<FlowGestures>()
        .0
        .insert(window, gesture);
    true
}
fn end(
    world: &mut World,
    window: Entity,
    target: Entity,
    cancelled: bool,
    emitted: &mut Vec<FlowEvent>,
) -> bool {
    let Some(gesture) = world.resource_mut::<FlowGestures>().0.remove(&window) else {
        return false;
    };
    if gesture.target != target {
        return false;
    }
    if cancelled {
        return true;
    }
    match gesture.mode {
        FlowDrag::Cell(id) if !gesture.moved => toggle_cell(world, target, &id, emitted),
        FlowDrag::Node(id) if !gesture.moved => {
            if let Some(mut flow) = world.get_mut::<EvaLogicFlow>(target) {
                flow.selected = Some(id.clone());
                emitted.push(FlowEvent::Selected { target, id });
            }
        }
        FlowDrag::Node(id) if gesture.moved => {
            if let Some(flow) = world.get::<EvaLogicFlow>(target)
                && let Some(position) = flow.positions.get(&id)
            {
                emitted.push(FlowEvent::NodeMoved {
                    target,
                    id,
                    position: *position,
                });
            }
        }
        FlowDrag::Pan if gesture.moved => {
            if let Some(flow) = world.get::<EvaLogicFlow>(target) {
                emitted.push(FlowEvent::ViewportChanged {
                    target,
                    pan: flow.pan,
                    zoom: flow.zoom,
                });
            }
        }
        _ => {}
    }
    true
}
fn wheel(
    world: &mut World,
    target: Entity,
    position: [f32; 2],
    delta: [f32; 2],
    modifiers: UiModifiers,
    emitted: &mut Vec<FlowEvent>,
) -> bool {
    if !modifiers.control && !modifiers.super_key {
        return false;
    }
    let Some(rect) = world
        .get::<UiLayoutResult>(target)
        .map(|layout| ClipRect::from(layout.rect))
    else {
        return false;
    };
    let Some(mut flow) = world.get_mut::<EvaLogicFlow>(target) else {
        return false;
    };
    if !flow.interactive {
        return false;
    }
    let local = flow_frame(&flow, rect).inverse(position);
    let factor = (delta[1] * 0.08).exp().clamp(0.5, 2.0);
    let next = (flow.zoom * factor).clamp(0.25, 4.0);
    if (next - flow.zoom).abs() < f32::EPSILON {
        return true;
    }
    flow.zoom = next;
    flow.pan = [
        position[0] - rect.x - rect.width * 0.5 - local[0] * next,
        position[1] - rect.y - 42.0 - local[1] * next,
    ];
    emitted.push(FlowEvent::ViewportChanged {
        target,
        pan: flow.pan,
        zoom: flow.zoom,
    });
    true
}

pub(crate) fn process_logic_flow_event(
    world: &mut World,
    event: &UiRoutedEvent,
    emitted: &mut Vec<FlowEvent>,
) -> bool {
    match event {
        UiRoutedEvent::PointerDown {
            window,
            target,
            button: UiPointerButton::Primary,
            position,
        } if world.get::<EvaLogicFlow>(*target).is_some() => {
            if annotated_down(world, *window, *target, UiPointerButton::Primary, *position) {
                true
            } else {
                begin(world, *window, *target, *position, emitted)
            }
        }
        UiRoutedEvent::PointerDownWithModifiers {
            window,
            target,
            button: UiPointerButton::Primary,
            position,
            ..
        } if world.get::<EvaLogicFlow>(*target).is_some() => {
            begin(world, *window, *target, *position, emitted)
        }
        UiRoutedEvent::PointerMoved {
            window,
            target,
            position,
            dragging: true,
            ..
        } if world.get::<EvaLogicFlow>(*target).is_some() => {
            move_gesture(world, *window, *target, *position)
        }
        UiRoutedEvent::PointerUp {
            window,
            target,
            button: UiPointerButton::Primary,
            cancelled,
            ..
        } if world.get::<EvaLogicFlow>(*target).is_some() => {
            end(world, *window, *target, *cancelled, emitted)
        }
        UiRoutedEvent::PointerCancel { window, target }
            if world.get::<EvaLogicFlow>(*target).is_some() =>
        {
            end(world, *window, *target, true, emitted)
        }
        UiRoutedEvent::Click { target, .. } | UiRoutedEvent::ClickWithModifiers { target, .. }
            if world.get::<EvaLogicFlow>(*target).is_some() =>
        {
            true
        }
        UiRoutedEvent::Wheel {
            target,
            position,
            delta,
            modifiers,
            ..
        } if world.get::<EvaLogicFlow>(*target).is_some() => {
            wheel(world, *target, *position, *delta, *modifiers, emitted)
        }
        UiRoutedEvent::Key {
            target,
            key,
            pressed: true,
            ..
        } if world.get::<EvaLogicFlow>(*target).is_some() => {
            let Some(mut flow) = world.get_mut::<EvaLogicFlow>(*target) else {
                return false;
            };
            if !flow.interactive {
                return false;
            }
            match key {
                UiKeyCode::Space | UiKeyCode::Enter => {
                    if let Some(id) = flow.selected.clone() {
                        let breached = if flow.breached.remove(&id) {
                            false
                        } else {
                            flow.breached.insert(id.clone());
                            true
                        };
                        emitted.push(FlowEvent::Breached {
                            target: *target,
                            id,
                            breached,
                        });
                    }
                    true
                }
                UiKeyCode::Home => {
                    if let Some(rect) = world
                        .get::<UiLayoutResult>(*target)
                        .map(|layout| ClipRect::from(layout.rect))
                        && let Some(mut flow) = world.get_mut::<EvaLogicFlow>(*target)
                    {
                        fit(&mut flow, rect);
                        emitted.push(FlowEvent::ViewportChanged {
                            target: *target,
                            pan: flow.pan,
                            zoom: flow.zoom,
                        });
                    }
                    true
                }
                UiKeyCode::ArrowLeft => {
                    flow.pan[0] += 24.0;
                    emitted.push(FlowEvent::ViewportChanged {
                        target: *target,
                        pan: flow.pan,
                        zoom: flow.zoom,
                    });
                    true
                }
                UiKeyCode::ArrowRight => {
                    flow.pan[0] -= 24.0;
                    emitted.push(FlowEvent::ViewportChanged {
                        target: *target,
                        pan: flow.pan,
                        zoom: flow.zoom,
                    });
                    true
                }
                UiKeyCode::ArrowUp => {
                    flow.pan[1] += 24.0;
                    emitted.push(FlowEvent::ViewportChanged {
                        target: *target,
                        pan: flow.pan,
                        zoom: flow.zoom,
                    });
                    true
                }
                UiKeyCode::ArrowDown => {
                    flow.pan[1] -= 24.0;
                    emitted.push(FlowEvent::ViewportChanged {
                        target: *target,
                        pan: flow.pan,
                        zoom: flow.zoom,
                    });
                    true
                }
                _ => false,
            }
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        EvaPreset, EvaTheme,
        flow::{FlowCell, FlowGraph, FlowNode, FlowStack},
    };
    use bbui_layout::Rect;
    use bbui_style::ThemeKind;
    use std::sync::Arc;

    #[test]
    fn packets_leave_the_retained_graph_unchanged() {
        let graph = FlowGraph::new(
            vec![
                FlowNode::Stack(FlowStack::new(
                    "a",
                    "A",
                    [0.0, 0.0],
                    vec![FlowCell::new("a0", "read")],
                )),
                FlowNode::Stack(FlowStack::new(
                    "b",
                    "B",
                    [260.0, 0.0],
                    vec![FlowCell::new("b0", "write")],
                )),
            ],
            vec![crate::flow::FlowLink::new(
                "a-b",
                crate::flow::FlowEndpoint::new("a", "a0"),
                crate::flow::FlowEndpoint::new("b", "b0"),
            )],
        )
        .expect("valid graph");
        let mut world = World::new();
        let owner = world
            .spawn((
                UiNode,
                EvaLogicFlow::new(
                    EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
                    Arc::new(graph),
                ),
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: Rect::new(0.0, 0.0, 800.0, 400.0),
                    clip: None,
                    z: 1,
                    content_size: [800.0, 400.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        sync_flow_base_views(&mut world);
        let child = world.resource::<FlowBaseItems>().0[&owner].child;
        let first_tick = entity_component_changed_tick::<FlowBasePaint>(&world, child);
        world.increment_change_tick();
        world
            .get_mut::<EvaLogicFlow>(owner)
            .expect("flow")
            .pulses
            .insert("a-b".into(), 0.5);
        sync_flow_base_views(&mut world);
        assert_eq!(
            entity_component_changed_tick::<FlowBasePaint>(&world, child),
            first_tick
        );
        assert!(
            world
                .get::<FlowBasePaint>(child)
                .expect("base")
                .0
                .pulses
                .is_empty()
        );
        world.increment_change_tick();
        world
            .get_mut::<EvaLogicFlow>(owner)
            .expect("flow")
            .breached
            .insert("a0".into());
        sync_flow_base_views(&mut world);
        assert_ne!(
            entity_component_changed_tick::<FlowBasePaint>(&world, child),
            first_tick
        );
        assert!(
            world
                .get::<FlowBasePaint>(child)
                .expect("base")
                .0
                .breached
                .contains("a0")
        );
    }

    #[test]
    fn cells_toggle_and_graph_pans_without_moving_nodes() {
        let Ok(graph) = FlowGraph::new(
            vec![FlowNode::Stack(FlowStack::new(
                "a",
                "SYS",
                [0.0, 0.0],
                vec![FlowCell::new("a0", "load")],
            ))],
            vec![],
        ) else {
            panic!("valid fixture");
        };
        let mut world = World::new();
        world.init_resource::<FlowGestures>();
        let mut flow = EvaLogicFlow::new(
            EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
            Arc::new(graph),
        );
        flow.fit_view = false;
        let target = world
            .spawn((
                flow,
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: Rect::new(0.0, 0.0, 800.0, 400.0),
                    clip: None,
                    z: 1,
                    content_size: [800.0, 400.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        let window = Entity::PLACEHOLDER;
        let mut emitted = Vec::new();
        let cell_click = {
            let flow = world.get::<EvaLogicFlow>(target).expect("flow");
            let frame = flow_frame(
                flow,
                ClipRect::from(world.get::<UiLayoutResult>(target).expect("layout").rect),
            );
            let rect = flow_element_rect(flow, frame, "a0").expect("cell");
            [rect.x + rect.width * 0.5, rect.y + rect.height * 0.5]
        };
        assert!(begin(&mut world, window, target, cell_click, &mut emitted));
        assert!(end(&mut world, window, target, false, &mut emitted));
        assert!(
            world
                .get::<EvaLogicFlow>(target)
                .is_some_and(|flow| flow.breached.contains("a0"))
        );
        assert!(
            matches!(emitted.as_slice(),[FlowEvent::Breached {id,breached:true,..}] if id=="a0")
        );
        assert!(begin(
            &mut world,
            window,
            target,
            [100.0, 100.0],
            &mut emitted
        ));
        assert!(move_gesture(&mut world, window, target, [150.0, 130.0]));
        assert!(end(&mut world, window, target, false, &mut emitted));
        assert!(
            world
                .get::<EvaLogicFlow>(target)
                .is_some_and(|flow| flow.pan == [50.0, 30.0] && flow.positions.is_empty())
        );
        assert!(begin(
            &mut world,
            window,
            target,
            [460.0, 82.0],
            &mut emitted
        ));
        assert!(end(&mut world, window, target, false, &mut emitted));
        assert!(
            world
                .get::<EvaLogicFlow>(target)
                .is_some_and(|flow| flow.selected.as_deref() == Some("a"))
        );
        assert!(
            emitted
                .iter()
                .any(|event| matches!(event, FlowEvent::Selected { id, .. } if id == "a"))
        );
    }
}
