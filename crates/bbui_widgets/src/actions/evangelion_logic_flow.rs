use super::*;
use crate::actions::paint::evangelion_logic_flow::{
    flow_element_rect, flow_frame, flow_node_position,
};
use crate::evangelion::flow::{EvangelionLogicFlow, FLOW_LISTING_LINE, FlowNode};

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
pub(super) struct FlowGestures(HashMap<Entity, FlowGesture>);

fn annotated_down(
    world: &World,
    window: Entity,
    target: Entity,
    button: UiPointerButton,
    position: [f32; 2],
) -> bool {
    world.get_resource::<UiRoutedEvents>().is_some_and(|events|events.events.iter().any(|event|matches!(event,UiRoutedEvent::PointerDownWithModifiers {window:w,target:t,button:b,position:p,..} if *w==window && *t==target && *b==button && *p==position)))
}
fn flow_hit(flow: &EvangelionLogicFlow, rect: ClipRect, point: [f32; 2]) -> Option<FlowDrag> {
    let frame = flow_frame(flow, rect);
    let local = frame.inverse(point);
    for node in flow.graph.nodes().iter().rev() {
        let pos = flow_node_position(flow, node);
        let size = node.size();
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
fn fit(flow: &mut EvangelionLogicFlow, rect: ClipRect) {
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for node in flow.graph.nodes() {
        let p = flow_node_position(flow, node);
        let s = node.size();
        for a in 0..2 {
            min[a] = min[a].min(p[a]);
            max[a] = max[a].max(p[a] + s[a]);
        }
    }
    if !min[0].is_finite() {
        return;
    }
    let span = [(max[0] - min[0]).max(1.0), (max[1] - min[1]).max(1.0)];
    let zoom = ((rect.width - 50.0) / span[0])
        .min((rect.height - 100.0) / span[1])
        .clamp(0.25, 4.0);
    flow.zoom = zoom;
    flow.pan = [
        -(min[0] + max[0]) * 0.5 * zoom,
        (rect.height - 42.0 - span[1] * zoom) * 0.5 - min[1] * zoom,
    ];
}
fn control_click(flow: &mut EvangelionLogicFlow, rect: ClipRect, point: [f32; 2]) -> bool {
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
pub(super) fn toggle_cell(
    world: &mut World,
    target: Entity,
    id: &str,
    emitted: &mut Vec<WidgetEvent>,
) {
    let Some(mut flow) = world.get_mut::<EvangelionLogicFlow>(target) else {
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
    emitted.push(WidgetEvent::LogicFlowBreached {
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
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    let Some(rect) = world
        .get::<UiLayoutResult>(target)
        .map(|layout| ClipRect::from(layout.rect))
    else {
        return false;
    };
    let Some(flow) = world.get::<EvangelionLogicFlow>(target) else {
        return false;
    };
    if !flow.interactive {
        return false;
    }
    let effective = flow_frame(flow, rect);
    let mode = flow_hit(flow, rect, position).unwrap_or(FlowDrag::Pan);
    if let Some(mut flow) = world.get_mut::<EvangelionLogicFlow>(target)
        && (flow.pan != effective.pan || flow.zoom != effective.zoom)
    {
        flow.pan = effective.pan;
        flow.zoom = effective.zoom;
    }
    if let Some(mut flow) = world.get_mut::<EvangelionLogicFlow>(target)
        && control_click(&mut flow, rect, position)
    {
        emitted.push(WidgetEvent::LogicFlowViewportChanged {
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
        && let Some(mut flow) = world.get_mut::<EvangelionLogicFlow>(target)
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
    emitted: &mut Vec<WidgetEvent>,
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
            if let Some(mut flow) = world.get_mut::<EvangelionLogicFlow>(target) {
                flow.selected = Some(id.clone());
                emitted.push(WidgetEvent::LogicFlowSelected { target, id });
            }
        }
        FlowDrag::Node(id) if gesture.moved => {
            if let Some(flow) = world.get::<EvangelionLogicFlow>(target)
                && let Some(position) = flow.positions.get(&id)
            {
                emitted.push(WidgetEvent::LogicFlowNodeMoved {
                    target,
                    id,
                    position: *position,
                });
            }
        }
        FlowDrag::Pan if gesture.moved => {
            if let Some(flow) = world.get::<EvangelionLogicFlow>(target) {
                emitted.push(WidgetEvent::LogicFlowViewportChanged {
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
    emitted: &mut Vec<WidgetEvent>,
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
    let Some(mut flow) = world.get_mut::<EvangelionLogicFlow>(target) else {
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
    emitted.push(WidgetEvent::LogicFlowViewportChanged {
        target,
        pan: flow.pan,
        zoom: flow.zoom,
    });
    true
}

pub(super) fn process_logic_flow_event(
    world: &mut World,
    event: &UiRoutedEvent,
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    match event {
        UiRoutedEvent::PointerDown {
            window,
            target,
            button: UiPointerButton::Primary,
            position,
        } if world.get::<EvangelionLogicFlow>(*target).is_some() => {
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
        } if world.get::<EvangelionLogicFlow>(*target).is_some() => {
            begin(world, *window, *target, *position, emitted)
        }
        UiRoutedEvent::PointerMoved {
            window,
            target,
            position,
            dragging: true,
            ..
        } if world.get::<EvangelionLogicFlow>(*target).is_some() => {
            move_gesture(world, *window, *target, *position)
        }
        UiRoutedEvent::PointerUp {
            window,
            target,
            button: UiPointerButton::Primary,
            cancelled,
            ..
        } if world.get::<EvangelionLogicFlow>(*target).is_some() => {
            end(world, *window, *target, *cancelled, emitted)
        }
        UiRoutedEvent::PointerCancel { window, target }
            if world.get::<EvangelionLogicFlow>(*target).is_some() =>
        {
            end(world, *window, *target, true, emitted)
        }
        UiRoutedEvent::Click { target, .. } | UiRoutedEvent::ClickWithModifiers { target, .. }
            if world.get::<EvangelionLogicFlow>(*target).is_some() =>
        {
            true
        }
        UiRoutedEvent::Wheel {
            target,
            position,
            delta,
            modifiers,
            ..
        } if world.get::<EvangelionLogicFlow>(*target).is_some() => {
            wheel(world, *target, *position, *delta, *modifiers, emitted)
        }
        UiRoutedEvent::Key {
            target,
            key,
            pressed: true,
            ..
        } if world.get::<EvangelionLogicFlow>(*target).is_some() => {
            let Some(mut flow) = world.get_mut::<EvangelionLogicFlow>(*target) else {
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
                        emitted.push(WidgetEvent::LogicFlowBreached {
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
                        && let Some(mut flow) = world.get_mut::<EvangelionLogicFlow>(*target)
                    {
                        fit(&mut flow, rect);
                        emitted.push(WidgetEvent::LogicFlowViewportChanged {
                            target: *target,
                            pan: flow.pan,
                            zoom: flow.zoom,
                        });
                    }
                    true
                }
                UiKeyCode::ArrowLeft => {
                    flow.pan[0] += 24.0;
                    emitted.push(WidgetEvent::LogicFlowViewportChanged {
                        target: *target,
                        pan: flow.pan,
                        zoom: flow.zoom,
                    });
                    true
                }
                UiKeyCode::ArrowRight => {
                    flow.pan[0] -= 24.0;
                    emitted.push(WidgetEvent::LogicFlowViewportChanged {
                        target: *target,
                        pan: flow.pan,
                        zoom: flow.zoom,
                    });
                    true
                }
                UiKeyCode::ArrowUp => {
                    flow.pan[1] += 24.0;
                    emitted.push(WidgetEvent::LogicFlowViewportChanged {
                        target: *target,
                        pan: flow.pan,
                        zoom: flow.zoom,
                    });
                    true
                }
                UiKeyCode::ArrowDown => {
                    flow.pan[1] -= 24.0;
                    emitted.push(WidgetEvent::LogicFlowViewportChanged {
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
    use crate::evangelion::{
        EvangelionPreset, EvangelionTheme,
        flow::{FlowCell, FlowGraph, FlowNode, FlowStack},
    };
    use bbui_layout::Rect;
    use bbui_style::ThemeKind;
    use std::sync::Arc;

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
        let mut flow = EvangelionLogicFlow::new(
            EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark),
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
        assert!(begin(
            &mut world,
            window,
            target,
            [450.0, 48.0],
            &mut emitted
        ));
        assert!(end(&mut world, window, target, false, &mut emitted));
        assert!(
            world
                .get::<EvangelionLogicFlow>(target)
                .is_some_and(|flow| flow.breached.contains("a0"))
        );
        assert!(
            matches!(emitted.as_slice(),[WidgetEvent::LogicFlowBreached {id,breached:true,..}] if id=="a0")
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
                .get::<EvangelionLogicFlow>(target)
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
                .get::<EvangelionLogicFlow>(target)
                .is_some_and(|flow| flow.selected.as_deref() == Some("a"))
        );
        assert!(
            emitted.iter().any(
                |event| matches!(event, WidgetEvent::LogicFlowSelected { id, .. } if id == "a")
            )
        );
    }
}
