//! Typed extension contract for package-owned AccessKit nodes and virtual actions.

use accesskit::{Action, Node};
use bevy_app::App;
use bevy_ecs::{change_detection::Tick, component::ComponentId, prelude::*};

struct NodeProvider {
    component: ComponentId,
    build: fn(&World, Entity) -> Option<Node>,
    changed: fn(&mut World, Tick, Tick, &mut Vec<Entity>),
}

/// Type-indexed node builders installed by independent widget packages.
#[derive(Resource, Default)]
pub struct AccessibilityNodeProviders(Vec<NodeProvider>);

impl AccessibilityNodeProviders {
    pub fn build(&self, world: &World, entity: Entity) -> Option<Node> {
        let entry = world.get_entity(entity).ok()?;
        self.0.iter().find_map(|provider| {
            entry
                .contains_id(provider.component)
                .then(|| (provider.build)(world, entity))
                .flatten()
        })
    }

    pub fn component_ids(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.0.iter().map(|provider| provider.component)
    }

    pub fn changed_entities(&self, world: &mut World, last: Tick, now: Tick) -> Vec<Entity> {
        let mut changed = Vec::new();
        for provider in &self.0 {
            (provider.changed)(world, last, now, &mut changed);
        }
        changed
    }
}

fn collect_changed<T: Component>(world: &mut World, last: Tick, now: Tick, out: &mut Vec<Entity>) {
    let component = world
        .components()
        .component_id::<T>()
        .expect("registered provider component");
    let mut query = world.query_filtered::<Entity, With<T>>();
    for entity in query.iter(world) {
        if world
            .get_entity(entity)
            .ok()
            .and_then(|entry| entry.get_change_ticks_by_id(component))
            .is_some_and(|ticks| ticks.is_changed(last, now))
        {
            out.push(entity);
        }
    }
}

/// Register AccessKit semantics for an external widget component.
pub fn register_accessibility_node_provider<T: Component>(
    app: &mut App,
    build: fn(&World, Entity) -> Option<Node>,
) {
    let component = app.world_mut().register_component::<T>();
    app.world_mut()
        .init_resource::<AccessibilityNodeProviders>();
    app.world_mut()
        .resource_mut::<AccessibilityNodeProviders>()
        .0
        .push(NodeProvider {
            component,
            build,
            changed: collect_changed::<T>,
        });
}

/// Screen-reader action delivered to a package-owned virtual control.
#[derive(Message, Debug, Clone, Copy)]
pub struct AccessibleProxyAction {
    pub target: Entity,
    pub owner: Entity,
    pub action: Action,
}
