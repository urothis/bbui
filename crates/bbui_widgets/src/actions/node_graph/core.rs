use super::*;
use bbui_core::UiGesturePhase;

#[derive(Component)]
struct NodeGraphSurfaceGesture {
    before: String,
}

pub(in crate::actions) fn edit_node_graph(
    world: &mut World,
    target: Entity,
    emitted: &mut Vec<WidgetEvent>,
    edit: impl FnOnce(&mut NodeGraph) -> bool,
) {
    let Some(owner) = node_graph_owner(world, target) else {
        return;
    };
    let Some(before) = world
        .get::<NodeGraph>(owner)
        .and_then(|graph| graph.to_json().ok())
    else {
        return;
    };
    let changed = world
        .get_mut::<NodeGraph>(owner)
        .is_some_and(|mut graph| edit(&mut graph));
    if !changed {
        return;
    }
    let Some(after) = world
        .get::<NodeGraph>(owner)
        .and_then(|graph| graph.to_json().ok())
    else {
        return;
    };
    emit_node_graph_commit(owner, before, after, emitted);
}

pub(in crate::actions) fn edit_node_graph_result(
    world: &mut World,
    target: Entity,
    emitted: &mut Vec<WidgetEvent>,
    edit: impl FnOnce(&mut NodeGraph) -> Result<bool, NodeGraphError>,
) {
    let Some(owner) = node_graph_owner(world, target) else {
        return;
    };
    let Some(before) = world
        .get::<NodeGraph>(owner)
        .and_then(|graph| graph.to_json().ok())
    else {
        return;
    };
    let result = world
        .get_mut::<NodeGraph>(owner)
        .map(|mut graph| edit(&mut graph));
    match result {
        Some(Ok(true)) => {
            if let Some(after) = world
                .get::<NodeGraph>(owner)
                .and_then(|graph| graph.to_json().ok())
            {
                emit_node_graph_commit(owner, before, after, emitted);
            }
        }
        Some(Err(error)) => emitted.push(WidgetEvent::NodeGraphLinkFailed {
            target: owner,
            error,
        }),
        Some(Ok(false)) | None => {}
    }
}

pub(in crate::actions) fn emit_node_graph_commit(
    target: Entity,
    before: String,
    after: String,
    emitted: &mut Vec<WidgetEvent>,
) {
    if before != after {
        emitted.push(WidgetEvent::NodeGraphCommitted {
            target,
            before,
            after,
        });
    }
}

pub(in crate::actions) fn has_annotated_node_graph_down(
    world: &World,
    window: Entity,
    target: Entity,
    button: UiPointerButton,
    position: [f32; 2],
) -> bool {
    world
        .get_resource::<UiRoutedEvents>()
        .is_some_and(|events| {
            events.events.iter().any(|event| {
                matches!(event, UiRoutedEvent::PointerDownWithModifiers {
                    window: annotated_window,
                    target: annotated_target,
                    button: annotated_button,
                    position: annotated_position,
                    ..
                } if *annotated_window == window
                    && *annotated_target == target
                    && *annotated_button == button
                    && *annotated_position == position)
            })
        })
}

fn begin_node_graph_surface_gesture(world: &mut World, owner: Entity) {
    if world.get::<NodeGraphSurfaceGesture>(owner).is_some() {
        return;
    }
    let before = world
        .get::<NodeGraph>(owner)
        .and_then(|graph| graph.to_json().ok());
    if let Some(before) = before {
        world
            .entity_mut(owner)
            .insert(NodeGraphSurfaceGesture { before });
    }
}

fn update_node_graph_surface_gesture(
    world: &mut World,
    owner: Entity,
    center: [f32; 2],
    delta: [f32; 2],
    scale: f32,
) {
    if !center.into_iter().chain(delta).all(f32::is_finite) || !scale.is_finite() || scale <= 0.0 {
        return;
    }
    let Some(rect) = world.get::<UiLayoutResult>(owner).map(|layout| layout.rect) else {
        return;
    };
    let theme = world.get_resource::<Theme>().cloned().unwrap_or_default();
    let spacing = &theme.spacing.node_graph;
    let Some(graph) = world.get::<NodeGraph>(owner) else {
        return;
    };
    let previous_center = [center[0] - delta[0], center[1] - delta[1]];
    let anchor = node_graph_data_position(graph, rect, previous_center, spacing);
    let zoom = (graph.zoom * scale).clamp(0.1, 10.0);
    let pan = [
        center[0] - rect.x - anchor[0] * zoom,
        center[1] - rect.y - spacing.header_height - anchor[1] * zoom,
    ];
    if pan.into_iter().all(f32::is_finite)
        && (zoom != graph.zoom || pan != graph.pan)
        && let Some(mut graph) = world.get_mut::<NodeGraph>(owner)
    {
        graph.zoom = zoom;
        graph.pan = pan;
    }
}

fn finish_node_graph_surface_gesture(
    world: &mut World,
    owner: Entity,
    cancelled: bool,
    emitted: &mut Vec<WidgetEvent>,
) {
    let before = world
        .get::<NodeGraphSurfaceGesture>(owner)
        .map(|gesture| gesture.before.clone());
    let Some(before) = before else {
        return;
    };
    world.entity_mut(owner).remove::<NodeGraphSurfaceGesture>();
    if cancelled {
        if let Ok(graph) = NodeGraph::from_json(&before)
            && let Some(mut current) = world.get_mut::<NodeGraph>(owner)
        {
            *current = graph;
        }
    } else if let Some(after) = world
        .get::<NodeGraph>(owner)
        .and_then(|graph| graph.to_json().ok())
    {
        emit_node_graph_commit(owner, before, after, emitted);
    }
}

pub(in crate::actions) fn process_node_graph_event(
    world: &mut World,
    event: &UiRoutedEvent,
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    match event {
        UiRoutedEvent::SurfaceGesture {
            target,
            phase,
            center,
            delta,
            scale,
            ..
        } if let Some(owner) = node_graph_owner(world, *target) => {
            match phase {
                UiGesturePhase::Started => begin_node_graph_surface_gesture(world, owner),
                UiGesturePhase::Updated => {
                    begin_node_graph_surface_gesture(world, owner);
                    update_node_graph_surface_gesture(world, owner, *center, *delta, *scale);
                }
                UiGesturePhase::Ended | UiGesturePhase::Cancelled => {
                    finish_node_graph_surface_gesture(
                        world,
                        owner,
                        *phase == UiGesturePhase::Cancelled,
                        emitted,
                    );
                }
            }
            true
        }
        UiRoutedEvent::PointerDown {
            window,
            target,
            button,
            position,
        } if let Some(owner) = node_graph_owner(world, *target) => {
            if !has_annotated_node_graph_down(world, *window, *target, *button, *position) {
                begin_node_graph_gesture(world, *window, owner, *button, *position, None, emitted);
            }
            true
        }
        UiRoutedEvent::PointerDownWithModifiers {
            window,
            target,
            button,
            position,
            modifiers,
        } if let Some(owner) = node_graph_owner(world, *target) => {
            begin_node_graph_gesture(
                world,
                *window,
                owner,
                *button,
                *position,
                Some(*modifiers),
                emitted,
            );
            true
        }
        UiRoutedEvent::PointerMoved {
            target,
            position,
            dragging: true,
            ..
        } if let Some(owner) = node_graph_owner(world, *target) => {
            update_node_graph_gesture(world, owner, *position);
            true
        }
        UiRoutedEvent::PointerUp {
            target,
            position,
            cancelled,
            ..
        } if let Some(owner) = node_graph_owner(world, *target) => {
            finish_node_graph_gesture(world, owner, *position, *cancelled, emitted);
            true
        }
        UiRoutedEvent::PointerCancel { target, .. }
            if let Some(owner) = node_graph_owner(world, *target) =>
        {
            finish_node_graph_gesture(world, owner, [0.0, 0.0], true, emitted);
            true
        }
        UiRoutedEvent::Click { target, .. } if node_graph_owner(world, *target).is_some() => true,
        UiRoutedEvent::ClickWithModifiers { target, .. }
            if node_graph_owner(world, *target).is_some() =>
        {
            true
        }
        UiRoutedEvent::Wheel {
            target,
            position,
            delta,
            unit,
            modifiers,
            ..
        } if let Some(owner) = node_graph_owner(world, *target) => {
            node_graph_wheel(world, owner, *position, *delta, *unit, *modifiers, emitted);
            true
        }
        UiRoutedEvent::Key {
            target,
            key,
            pressed: true,
            modifiers,
            ..
        } if let Some(owner) = node_graph_owner(world, *target) => {
            node_graph_key(world, owner, *key, *modifiers, emitted);
            true
        }
        _ => false,
    }
}
