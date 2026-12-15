//! Typed extension contract for package-owned AccessKit nodes and virtual actions.

use accesskit::{Action, Node};
use bevy_app::App;
use bevy_ecs::{component::ComponentId, prelude::*};

struct NodeProvider {
    component: ComponentId,
    build: fn(&World, Entity) -> Option<Node>,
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
        .push(NodeProvider { component, build });
}

/// Screen-reader action delivered to a package-owned virtual control.
#[derive(Message, Debug, Clone, Copy)]
pub struct AccessibleProxyAction {
    pub target: Entity,
    pub owner: Entity,
    pub action: Action,
}
