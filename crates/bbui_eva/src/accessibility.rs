//! AccessKit semantics supplied by the Eva package through BBUI's typed provider registry.

use accesskit::{Action, Node, Role, Toggled};
use bbui_widgets::actions::{WidgetAction, WidgetActionKind, WidgetActionQueue};
use bbui_widgets::eva::{
    connectors::{CONNECTORS_TOTAL, ConnectorLinkControl},
    flow::FlowCellControl,
    system_map::{MapStatus, SystemMapNodeControl},
};
use bevy::prelude::{App, Entity, MessageReader, Query, ResMut, World};

pub fn register(app: &mut App) {
    bbui_core::register_accessibility_node_provider::<ConnectorLinkControl>(app, connector_node);
    bbui_core::register_accessibility_node_provider::<SystemMapNodeControl>(app, system_map_node);
    bbui_core::register_accessibility_node_provider::<FlowCellControl>(app, flow_cell_node);
}

fn button_actions(node: &mut Node, enabled: bool) {
    if enabled {
        node.add_action(Action::Focus);
        node.add_action(Action::Click);
    } else {
        node.set_disabled();
    }
}

fn connector_node(world: &World, entity: Entity) -> Option<Node> {
    let link = world.get::<ConnectorLinkControl>(entity)?;
    let mut node = Node::new(Role::Button);
    node.set_label(format!(
        "{} {}",
        link.code,
        if link.seated { "seated" } else { "severed" }
    ));
    node.set_toggled(if link.seated {
        Toggled::True
    } else {
        Toggled::False
    });
    node.set_position_in_set(link.index.saturating_add(1));
    node.set_size_of_set(CONNECTORS_TOTAL);
    button_actions(&mut node, link.enabled);
    Some(node)
}

fn system_map_node(world: &World, entity: Entity) -> Option<Node> {
    let map_node = world.get::<SystemMapNodeControl>(entity)?;
    let status = match map_node.status {
        MapStatus::Ok => "ok",
        MapStatus::Warn => "warning",
        MapStatus::Fail => "failed",
        MapStatus::Offline => "offline",
        MapStatus::Idle => "idle",
    };
    let mut node = Node::new(Role::Button);
    node.set_label(format!("{}: {}", map_node.label, status));
    node.set_toggled(if map_node.selected {
        Toggled::True
    } else {
        Toggled::False
    });
    node.set_position_in_set(map_node.index.saturating_add(1));
    node.set_size_of_set(map_node.count);
    button_actions(&mut node, map_node.enabled);
    Some(node)
}

fn flow_cell_node(world: &World, entity: Entity) -> Option<Node> {
    let cell = world.get::<FlowCellControl>(entity)?;
    let mut node = Node::new(Role::Switch);
    node.set_label(format!(
        "{}: {}",
        cell.label,
        if cell.breached { "breach" } else { "ok" }
    ));
    node.set_toggled(if cell.breached {
        Toggled::True
    } else {
        Toggled::False
    });
    node.set_selected(cell.selected);
    node.set_position_in_set(cell.index.saturating_add(1));
    node.set_size_of_set(cell.count);
    button_actions(&mut node, cell.enabled);
    Some(node)
}

pub fn process_proxy_actions(
    mut events: MessageReader<bbui_core::AccessibleProxyAction>,
    links: Query<&ConnectorLinkControl>,
    nodes: Query<&SystemMapNodeControl>,
    cells: Query<&FlowCellControl>,
    mut actions: ResMut<WidgetActionQueue>,
) {
    for event in events.read() {
        match event.action {
            Action::Focus => {
                if let Ok(link) = links.get(event.target)
                    && link.owner == event.owner
                    && link.enabled
                {
                    actions.push(WidgetAction::new(
                        link.owner,
                        WidgetActionKind::ConnectorFocus(link.index),
                    ));
                }
            }
            Action::Click | Action::ShowContextMenu => {
                if let Ok(link) = links.get(event.target)
                    && link.owner == event.owner
                    && link.enabled
                {
                    actions.push(WidgetAction::new(
                        link.owner,
                        WidgetActionKind::ConnectorToggle(link.index),
                    ));
                } else if let Ok(node) = nodes.get(event.target)
                    && node.owner == event.owner
                    && node.enabled
                {
                    actions.push(WidgetAction::new(
                        node.owner,
                        WidgetActionKind::SystemMapSelect(node.index),
                    ));
                } else if let Ok(cell) = cells.get(event.target)
                    && cell.owner == event.owner
                    && cell.enabled
                {
                    actions.push(WidgetAction::new(
                        cell.owner,
                        WidgetActionKind::LogicFlowToggleCell(cell.id.clone()),
                    ));
                }
            }
            _ => {}
        }
    }
}
