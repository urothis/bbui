use super::*;

fn place_graph_widget_tree(node: &mut crate::WidgetNode, z: i32) {
    let mut layout = node
        .layout
        .unwrap_or_else(|| crate::declarative::default_widget_layout(node));
    layout.z_index = layout.z_index.saturating_add(z);
    node.layout = Some(layout);
    for child in &mut node.children {
        place_graph_widget_tree(child, z);
    }
}

fn mark_graph_clip_tree(world: &mut World, entity: Entity, root: Entity) {
    if world.get::<GraphBodyClipOwner>(entity).map(|owner| owner.0) != Some(root) {
        world.entity_mut(entity).insert(GraphBodyClipOwner(root));
    }
    let children = world
        .get::<UiChildren>(entity)
        .map_or_else(Vec::new, |children| children.0.clone());
    for child in children {
        mark_graph_clip_tree(world, child, root);
    }
}

fn clip_graph_widget_tree(world: &mut World, entity: Entity, clip: Rect) {
    if let Some(mut layout) = world.get_mut::<UiLayoutResult>(entity) {
        let clipped = layout
            .clip
            .unwrap_or(clip)
            .intersection(clip)
            .unwrap_or_default();
        if layout.clip != Some(clipped) {
            layout.clip = Some(clipped);
        }
    }
    if let Some(mut hit_box) = world.get_mut::<UiHitBox>(entity) {
        let clipped = hit_box
            .clip
            .unwrap_or(clip)
            .intersection(clip)
            .unwrap_or_default();
        if hit_box.clip != Some(clipped) {
            hit_box.clip = Some(clipped);
        }
    }
    let children = world
        .get::<UiChildren>(entity)
        .map_or_else(Vec::new, |children| children.0.clone());
    for child in children {
        clip_graph_widget_tree(world, child, clip);
    }
}

fn graph_body_stamp(
    layout: UiLayoutResult,
    registry_changed: Option<u32>,
    theme_changed: Option<u32>,
) -> GraphBodySyncStamp {
    GraphBodySyncStamp {
        node_clip: layout.clip,
        node_z: layout.z,
        registry_changed,
        theme_changed,
    }
}

fn graph_roots_with_changed_layout(world: &mut World) -> HashSet<Entity> {
    let mut dirty_roots = std::mem::take(&mut world.resource_mut::<GraphBodySyncGate>().clip_dirty);
    dirty_roots.retain(|root| world.get_entity(*root).is_ok());
    let last = world.resource::<GraphBodySyncGate>().clip_last;
    let now = world.read_change_tick();
    let mut changed = world
        .query_filtered::<(&GraphBodyClipOwner, Ref<UiLayoutResult>), Changed<UiLayoutResult>>();
    for (owner, layout) in changed.iter(world) {
        if layout.last_changed().is_newer_than(last, now) {
            dirty_roots.insert(owner.0);
        }
    }
    dirty_roots
}

fn graph_bodies_need_sync(world: &mut World) -> bool {
    // Check table summaries and removals before visiting any mounted node.
    world.init_resource::<GraphBodySyncGate>();
    let registry_changed = world
        .get_resource_change_ticks::<NodeGraphTypeRegistry>()
        .map(|ticks| ticks.changed.get());
    let theme_changed = world
        .get_resource_change_ticks::<Theme>()
        .map(|ticks| ticks.changed.get());
    let changed = world.resource_scope(|world, mut gate: Mut<GraphBodySyncGate>| {
        if !gate.initialized {
            gate.components = vec![
                world.register_component::<NodeGraph>(),
                world.register_component::<NodeGraphNodeControl>(),
                world.register_component::<UiLayoutRoot>(),
            ];
            gate.layout_changes =
                Some(world.query_filtered::<Entity, With<NodeGraphNodeControl>>());
            gate.initialized = true;
            gate.removed = false;
            gate.last = world.read_change_tick();
            gate.registry_changed = registry_changed;
            gate.theme_changed = theme_changed;
            return true;
        }
        let removed = std::mem::take(&mut gate.removed);
        let last = gate.last;
        let layout_changed = gate
            .layout_changes
            .as_mut()
            .is_some_and(|query| widget_owner_layout_changed(world, query, last));
        let changed = ui_components_changed_since(world, &gate.components, gate.last)
            || layout_changed
            || gate
                .components
                .iter()
                .any(|component| world.removed_with_id(*component).next().is_some())
            || removed
            || !gate.clip_dirty.is_empty()
            || gate.registry_changed != registry_changed
            || gate.theme_changed != theme_changed;
        gate.last = world.read_change_tick();
        gate.registry_changed = registry_changed;
        gate.theme_changed = theme_changed;
        changed
    });
    world.increment_change_tick();
    changed
}

/// Copy edits from mounted socket controls into the graph model before declarations
/// are reconciled. Custom editors supply their own event-to-value decoder.
pub fn sync_node_graph_socket_values(world: &mut World) {
    let Some(queue) = world.get_resource::<WidgetEventQueue>() else {
        return;
    };
    let (generation, count) = (queue.generation(), queue.0.len());
    let (start, events) = {
        let state = world.resource::<WidgetNodeGraphBodies>();
        let start = if state.event_generation == generation {
            state.event_count.min(count)
        } else {
            0
        };
        (start, queue.0[start..].to_vec())
    };
    if start == count {
        return;
    }
    for event in &events {
        // Pointer gestures commit a batch. Give each bound editor the same
        // boolean change it receives from keyboard activation.
        if let WidgetEvent::CheckboxPaintCommitted { changes } = event {
            for change in changes {
                sync_graph_editor_event(
                    world,
                    &WidgetEvent::ValueChanged {
                        target: change.entity,
                        before: WidgetValue::Bool(change.before == CheckboxValue::On),
                        after: WidgetValue::Bool(change.after == CheckboxValue::On),
                    },
                );
            }
        } else if let WidgetEvent::NumericCommitted {
            target,
            before,
            after,
        } = event
        {
            sync_graph_editor_event(
                world,
                &WidgetEvent::ValueChanged {
                    target: *target,
                    before: (*before).into(),
                    after: (*after).into(),
                },
            );
        } else {
            sync_graph_editor_event(world, event);
        }
    }
    let mut state = world.resource_mut::<WidgetNodeGraphBodies>();
    state.event_generation = generation;
    state.event_count = count;
}

fn sync_graph_editor_event(world: &mut World, event: &WidgetEvent) {
    let target = match event {
        WidgetEvent::ValueChanged { target, .. }
        | WidgetEvent::TextChanged { target, .. }
        | WidgetEvent::HsvColorCommitted { target, .. }
        | WidgetEvent::ColorRampCommitted { target, .. } => *target,
        _ => return,
    };
    let mut current = Some(target);
    let mut binding = None;
    let mut body_owner = None;
    while let Some(entity) = current {
        if let Some(found) = world.get::<NodeGraphSocketEditorBinding>(entity) {
            binding = Some(*found);
            break;
        }
        if let Some(node_entity) = world
            .resource::<WidgetNodeGraphBodies>()
            .bodies
            .iter()
            .find_map(|(node_entity, root)| (*root == entity).then_some(*node_entity))
        {
            body_owner = world.get::<NodeGraphNodeControl>(node_entity).cloned();
            break;
        }
        current = world.get::<UiParent>(entity).map(|parent| parent.0);
    }
    if let Some(control) = body_owner {
        let node = world
            .get::<NodeGraph>(control.owner)
            .and_then(|graph| graph.nodes.iter().find(|node| node.id == control.node_id))
            .cloned();
        if let Some(node) = node {
            let data = world
                .get_resource::<NodeGraphTypeRegistry>()
                .and_then(|registry| registry.node(node.type_id.as_deref()?))
                .and_then(|definition| definition.handle_event(world, event, &node));
            if let Some(data) = data
                && let Some(mut graph) = world.get_mut::<NodeGraph>(control.owner)
                && let Some(node) = graph
                    .nodes
                    .iter_mut()
                    .find(|node| node.id == control.node_id)
            {
                node.data = data;
            }
        }
        return;
    }
    let Some(binding) = binding else {
        return;
    };
    let Some(socket_type) = world
        .get::<NodeGraph>(binding.owner)
        .and_then(|graph| graph.nodes.iter().find(|node| node.id == binding.node_id))
        .and_then(|node| {
            node.sockets
                .iter()
                .find(|socket| socket.id == binding.socket_id)
        })
        .map(|socket| socket.socket_type.clone())
    else {
        return;
    };
    let value = world
        .get_resource::<NodeGraphTypeRegistry>()
        .and_then(|registry| registry.editor(&socket_type))
        .and_then(|editor| editor.read(world, event));
    if let Some(value) = value
        && let Some(mut graph) = world.get_mut::<NodeGraph>(binding.owner)
        && let Some(node) = graph
            .nodes
            .iter_mut()
            .find(|node| node.id == binding.node_id)
        && let Some(socket) = node
            .sockets
            .iter_mut()
            .find(|socket| socket.id == binding.socket_id)
        && socket.direction == SocketDirection::Input
    {
        socket.value = Some(value);
    }
}

/// Mount registered node bodies as ordinary BBUI widget trees. Each body has its own
/// viewport, so its controls retain normal layout, focus, and input behavior while
/// the graph pans or nodes move.
pub fn sync_node_graph_bodies(world: &mut World) {
    if !graph_bodies_need_sync(world) {
        return;
    }
    let dirty_clip_roots = graph_roots_with_changed_layout(world);
    let spacing = world
        .get_resource::<Theme>()
        .cloned()
        .unwrap_or_default()
        .spacing
        .node_graph;
    let registry_changed = world
        .get_resource_change_ticks::<NodeGraphTypeRegistry>()
        .map(|ticks| ticks.changed.get());
    let theme_changed = world
        .get_resource_change_ticks::<Theme>()
        .map(|ticks| ticks.changed.get());
    let mut query = world.query::<(Entity, &NodeGraphNodeControl, &UiLayoutResult)>();
    let declarations = query
        .iter(world)
        .filter_map(|(entity, control, layout)| {
            let graph = world.get::<NodeGraph>(control.owner)?;
            let node = graph.nodes.iter().find(|node| node.id == control.node_id)?;
            if node.collapsed {
                return None;
            }
            let definition = world
                .get_resource::<NodeGraphTypeRegistry>()?
                .node(node.type_id.as_deref()?)?;
            let rows = node
                .sockets
                .iter()
                .filter(|socket| {
                    socket.placement == SocketPlacement::Auto
                        && socket.direction == SocketDirection::Input
                })
                .count()
                .max(
                    node.sockets
                        .iter()
                        .filter(|socket| {
                            socket.placement == SocketPlacement::Auto
                                && socket.direction == SocketDirection::Output
                        })
                        .count(),
                );
            let inset = 10.0 * graph.zoom;
            let top = layout.rect.y
                + (spacing.header_height + rows as f32 * spacing.socket_spacing + 4.0) * graph.zoom;
            let bottom = layout.rect.y + layout.rect.height
                - if node
                    .sockets
                    .iter()
                    .any(|socket| socket.placement != SocketPlacement::Auto)
                {
                    spacing.socket_spacing * graph.zoom
                } else {
                    inset
                };
            let viewport = Rect::new(
                layout.rect.x + inset,
                top,
                (layout.rect.width - 2.0 * inset).max(0.0),
                (bottom - top).max(0.0),
            );
            if viewport.width < 1.0 || viewport.height < 1.0 {
                return None;
            }
            let cache = world.resource::<WidgetNodeGraphBodies>();
            let rebuild = cache.models.get(&entity) != Some(node)
                || cache.stamps.get(&entity).is_none_or(|stamp| {
                    stamp.registry_changed != registry_changed
                        || stamp.theme_changed != theme_changed
                        || stamp.node_z != layout.z
                })
                || cache
                    .bodies
                    .get(&entity)
                    .is_none_or(|root| world.get_entity(*root).is_err());
            let tree = rebuild.then(|| {
                let mut body = definition.build_body(node);
                place_graph_widget_tree(&mut body, layout.z.saturating_add(9));
                WidgetTree::new(body)
            });
            Some((
                entity,
                rebuild.then(|| node.clone()),
                tree,
                *layout,
                UiLayoutRoot::new(layout.window, viewport, layout.dpi_scale),
            ))
        })
        .collect::<Vec<_>>();
    let mut mounted = std::mem::take(&mut world.resource_mut::<WidgetNodeGraphBodies>().bodies);
    let live = declarations
        .iter()
        .map(|(entity, _, _, _, _)| *entity)
        .collect::<HashSet<_>>();
    let mut models = std::mem::take(&mut world.resource_mut::<WidgetNodeGraphBodies>().models);
    for (node_entity, model, tree, node_layout, root_layout) in declarations {
        let needs_clip = model.is_some()
            || world
                .resource::<WidgetNodeGraphBodies>()
                .stamps
                .get(&node_entity)
                .is_none_or(|stamp| stamp.node_clip != node_layout.clip)
            || mounted
                .get(&node_entity)
                .is_none_or(|root| world.get::<UiLayoutRoot>(*root) != Some(&root_layout))
            || mounted
                .get(&node_entity)
                .is_some_and(|root| dirty_clip_roots.contains(root));
        let root = mounted
            .get(&node_entity)
            .copied()
            .filter(|entity| world.get_entity(*entity).is_ok());
        let result = if let Some(tree) = tree {
            if let Some(root) = root {
                tree.reconcile(world, root)
                    .or_else(|_| {
                        crate::declarative::remove_widget_subtree(world, root);
                        tree.spawn(world, None)
                    })
                    .ok()
            } else {
                tree.spawn(world, None).ok()
            }
        } else {
            root
        };
        if let Some(root) = result {
            if model.is_some() {
                mark_graph_clip_tree(world, root, root);
            }
            if world.get::<UiLayoutRoot>(root) != Some(&root_layout) {
                world.entity_mut(root).insert(root_layout);
            }
            if world.get::<UiFixedLayoutRoot>(root).is_none() {
                world.entity_mut(root).insert(UiFixedLayoutRoot);
            }
            if needs_clip
                && let Some(clip) = node_layout.clip
                && let Some(clip) = clip.intersection(root_layout.viewport)
            {
                #[cfg(test)]
                {
                    world.resource_mut::<GraphBodySyncGate>().clip_roots += 1;
                }
                clip_graph_widget_tree(world, root, clip);
            }
            mounted.insert(node_entity, root);
            if let Some(model) = model {
                models.insert(node_entity, model);
            }
        }
    }
    for (node_entity, root) in mounted
        .iter()
        .filter(|(entity, _)| !live.contains(entity))
        .map(|(entity, root)| (*entity, *root))
        .collect::<Vec<_>>()
    {
        if world.get_entity(root).is_ok() {
            crate::declarative::remove_widget_subtree(world, root);
        }
        mounted.remove(&node_entity);
        models.remove(&node_entity);
    }
    {
        let mut cache = world.resource_mut::<WidgetNodeGraphBodies>();
        cache.bodies = mounted;
        cache.models = models;
    }

    let mut query = world.query::<(Entity, &NodeGraphNodeControl, &UiLayoutResult)>();
    let editors = query
        .iter(world)
        .flat_map(|(node_entity, control, node_layout)| {
            let Some(graph) = world.get::<NodeGraph>(control.owner) else {
                return Vec::new();
            };
            let Some(node) = graph
                .nodes
                .iter()
                .find(|node| node.id == control.node_id && !node.collapsed)
            else {
                return Vec::new();
            };
            let Some(owner_layout) = world.get::<UiLayoutResult>(control.owner) else {
                return Vec::new();
            };
            let Some(registry) = world.get_resource::<NodeGraphTypeRegistry>() else {
                return Vec::new();
            };
            node.sockets
                .iter()
                .enumerate()
                .filter_map(|(index, socket)| {
                    if socket.direction != SocketDirection::Input
                        || socket.value.is_none()
                        || graph
                            .links
                            .iter()
                            .any(|link| link.to_node == node.id && link.to_socket_id == socket.id)
                    {
                        return None;
                    }
                    let editor = registry.editor(&socket.socket_type)?;
                    let center = node_graph_socket_position(
                        graph,
                        owner_layout.rect,
                        node,
                        index,
                        &spacing,
                    )?;
                    let inset = 9.0 * graph.zoom;
                    let width = (node_layout.rect.width - 2.0 * inset).max(1.0);
                    let (x, y) = match socket.placement {
                        SocketPlacement::Auto => (
                            node_layout.rect.x + node_layout.rect.width - width - inset,
                            center[1] - 10.0 * graph.zoom,
                        ),
                        SocketPlacement::BottomLeft => {
                            (node_layout.rect.x + inset, center[1] - 35.0 * graph.zoom)
                        }
                        SocketPlacement::BottomRight => (
                            node_layout.rect.x + node_layout.rect.width - width - inset,
                            center[1] - 35.0 * graph.zoom,
                        ),
                    };
                    let viewport = Rect::new(x, y, width, 21.0 * graph.zoom);
                    let cache = world.resource::<WidgetNodeGraphBodies>();
                    let key = (node_entity, socket.id);
                    let rebuild = cache.socket_models.get(&key) != Some(socket)
                        || cache.stamps.get(&node_entity).is_none_or(|stamp| {
                            stamp.registry_changed != registry_changed
                                || stamp.theme_changed != theme_changed
                                || stamp.node_z != node_layout.z
                        })
                        || cache
                            .editors
                            .get(&key)
                            .is_none_or(|root| world.get_entity(*root).is_err());
                    let tree = rebuild.then(|| {
                        let mut declaration = editor.build(socket);
                        place_graph_widget_tree(&mut declaration, node_layout.z.saturating_add(10));
                        WidgetTree::new(declaration)
                    });
                    Some((
                        key,
                        rebuild.then(|| socket.clone()),
                        *node_layout,
                        NodeGraphSocketEditorBinding {
                            owner: control.owner,
                            node_id: node.id,
                            socket_id: socket.id,
                        },
                        tree,
                        UiLayoutRoot::new(node_layout.window, viewport, node_layout.dpi_scale),
                    ))
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let live = editors
        .iter()
        .map(|(key, _, _, _, _, _)| *key)
        .collect::<HashSet<_>>();
    let mut mounted = std::mem::take(&mut world.resource_mut::<WidgetNodeGraphBodies>().editors);
    let mut socket_models =
        std::mem::take(&mut world.resource_mut::<WidgetNodeGraphBodies>().socket_models);
    for (key, socket_model, node_layout, binding, tree, root_layout) in editors {
        let needs_clip = socket_model.is_some()
            || world
                .resource::<WidgetNodeGraphBodies>()
                .stamps
                .get(&key.0)
                .is_none_or(|stamp| stamp.node_clip != node_layout.clip)
            || mounted
                .get(&key)
                .is_none_or(|root| world.get::<UiLayoutRoot>(*root) != Some(&root_layout))
            || mounted
                .get(&key)
                .is_some_and(|root| dirty_clip_roots.contains(root));
        let root = mounted
            .get(&key)
            .copied()
            .filter(|entity| world.get_entity(*entity).is_ok());
        let result = if let Some(tree) = tree {
            if let Some(root) = root {
                tree.reconcile(world, root)
                    .or_else(|_| {
                        crate::declarative::remove_widget_subtree(world, root);
                        tree.spawn(world, None)
                    })
                    .ok()
            } else {
                tree.spawn(world, None).ok()
            }
        } else {
            root
        };
        if let Some(root) = result {
            if socket_model.is_some() {
                mark_graph_clip_tree(world, root, root);
            }
            if world.get::<UiLayoutRoot>(root) != Some(&root_layout) {
                world.entity_mut(root).insert(root_layout);
            }
            if world.get::<UiFixedLayoutRoot>(root).is_none() {
                world.entity_mut(root).insert(UiFixedLayoutRoot);
            }
            if world.get::<NodeGraphSocketEditorBinding>(root).copied() != Some(binding) {
                world.entity_mut(root).insert(binding);
            }
            if needs_clip
                && let Some(clip) = node_layout.clip
                && let Some(clip) = clip.intersection(root_layout.viewport)
            {
                #[cfg(test)]
                {
                    world.resource_mut::<GraphBodySyncGate>().clip_roots += 1;
                }
                clip_graph_widget_tree(world, root, clip);
            }
            mounted.insert(key, root);
            if let Some(socket_model) = socket_model {
                socket_models.insert(key, socket_model);
            }
        }
    }
    for (key, root) in mounted
        .iter()
        .filter(|(key, _)| !live.contains(key))
        .map(|(key, root)| (*key, *root))
        .collect::<Vec<_>>()
    {
        if world.get_entity(root).is_ok() {
            crate::declarative::remove_widget_subtree(world, root);
        }
        mounted.remove(&key);
        socket_models.remove(&key);
    }
    {
        let mut cache = world.resource_mut::<WidgetNodeGraphBodies>();
        cache.editors = mounted;
        cache.socket_models = socket_models;
    }

    let registry_changed = world
        .get_resource_change_ticks::<NodeGraphTypeRegistry>()
        .map(|ticks| ticks.changed.get());
    let theme_changed = world
        .get_resource_change_ticks::<Theme>()
        .map(|ticks| ticks.changed.get());
    let mut query = world.query::<(Entity, &NodeGraphNodeControl, &UiLayoutResult)>();
    let mut owners = HashSet::new();
    let stamps = query
        .iter(world)
        .map(|(entity, control, layout)| {
            owners.insert(control.owner);
            (
                entity,
                graph_body_stamp(*layout, registry_changed, theme_changed),
            )
        })
        .collect();
    {
        let mut cache = world.resource_mut::<WidgetNodeGraphBodies>();
        cache.stamps = stamps;
        cache.roots = cache
            .bodies
            .values()
            .chain(cache.editors.values())
            .copied()
            .collect();
        cache.owners = owners;
    }
    let clip_last = world.read_change_tick();
    world.resource_mut::<GraphBodySyncGate>().clip_last = clip_last;
    world.increment_change_tick();
}
