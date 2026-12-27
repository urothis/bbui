//! Typed component attachments on declarative nodes.

use bevy_ecs::prelude::{Component, Entity, World};
use std::{
    any::{Any, TypeId, type_name},
    fmt,
};

trait ErasedAttachment: Send + Sync {
    fn clone_box(&self) -> Box<dyn ErasedAttachment>;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn type_id(&self) -> TypeId;
    fn type_name(&self) -> &'static str;
    fn eq(&self, other: &dyn ErasedAttachment) -> bool;
    fn insert(&self, world: &mut World, entity: Entity);
    fn remove(&self, world: &mut World, entity: Entity);
}

impl<T: Component + Clone + PartialEq + fmt::Debug> ErasedAttachment for T {
    fn clone_box(&self) -> Box<dyn ErasedAttachment> {
        Box::new(self.clone())
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn type_id(&self) -> TypeId {
        TypeId::of::<T>()
    }
    fn type_name(&self) -> &'static str {
        type_name::<T>()
    }
    fn eq(&self, other: &dyn ErasedAttachment) -> bool {
        other.as_any().downcast_ref::<T>() == Some(self)
    }
    fn insert(&self, world: &mut World, entity: Entity) {
        world.entity_mut(entity).insert(self.clone());
    }
    fn remove(&self, world: &mut World, entity: Entity) {
        world.entity_mut(entity).remove::<T>();
    }
}

/// A component owned by a declarative node, including components from
/// independently developed widget and theme packages.
pub struct WidgetAttachment(Box<dyn ErasedAttachment>);

impl WidgetAttachment {
    pub fn new<T: Component + Clone + PartialEq + fmt::Debug>(component: T) -> Self {
        Self(Box::new(component))
    }
    pub fn type_id(&self) -> TypeId {
        ErasedAttachment::type_id(&*self.0)
    }
    pub fn type_name(&self) -> &'static str {
        self.0.type_name()
    }
    pub fn get<T: Component + 'static>(&self) -> Option<&T> {
        self.0.as_any().downcast_ref::<T>()
    }
    pub fn get_mut<T: Component + 'static>(&mut self) -> Option<&mut T> {
        self.0.as_any_mut().downcast_mut::<T>()
    }
    pub fn insert(&self, world: &mut World, entity: Entity) {
        self.0.insert(world, entity)
    }
    pub fn remove(&self, world: &mut World, entity: Entity) {
        self.0.remove(world, entity)
    }
}

impl Clone for WidgetAttachment {
    fn clone(&self) -> Self {
        Self(self.0.clone_box())
    }
}

impl PartialEq for WidgetAttachment {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq(&*other.0)
    }
}

impl fmt::Debug for WidgetAttachment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("WidgetAttachment")
            .field(&self.type_name())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WidgetNode, WidgetTree};

    #[derive(Component, Clone, Debug, PartialEq)]
    struct Counter(u32);

    #[test]
    fn attachment_reconcile_preserves_live_state_and_removes_old_type() {
        let mut world = World::new();
        let declaration = WidgetTree::new(WidgetNode::label("value").with_component(Counter(1)));
        let entity = declaration.spawn(&mut world, None).unwrap();
        assert_eq!(world.get::<Counter>(entity), Some(&Counter(1)));
        world.entity_mut(entity).insert(Counter(8));
        declaration.reconcile(&mut world, entity).unwrap();
        assert_eq!(world.get::<Counter>(entity), Some(&Counter(8)));
        WidgetTree::new(WidgetNode::label("value").with_component(Counter(2)))
            .reconcile(&mut world, entity)
            .unwrap();
        assert_eq!(world.get::<Counter>(entity), Some(&Counter(2)));
        WidgetTree::new(WidgetNode::label("value"))
            .reconcile(&mut world, entity)
            .unwrap();
        assert!(world.get::<Counter>(entity).is_none());
    }
    #[test]
    fn conflicting_properties_fail_before_mutation() {
        use bbui_core::UiEnabled;
        let mut world = World::new();
        let initial_entities = world.entities().len();
        let invalid = WidgetTree::new(WidgetNode::label("value").with_component(UiEnabled(true)));
        assert!(matches!(
            invalid.spawn(&mut world, None),
            Err(crate::WidgetTreeError::ConflictingAttachment { .. })
        ));
        assert_eq!(world.entities().len(), initial_entities);
        let entity = WidgetTree::new(WidgetNode::label("value").with_enabled(false))
            .spawn(&mut world, None)
            .unwrap();
        assert!(invalid.reconcile(&mut world, entity).is_err());
        assert!(!world.get::<UiEnabled>(entity).unwrap().0);
        let mut duplicate = WidgetNode::label("value").with_component(Counter(1));
        duplicate
            .attachments
            .push(WidgetAttachment::new(Counter(2)));
        assert!(
            WidgetTree::new(duplicate)
                .reconcile(&mut world, entity)
                .is_err()
        );
        assert!(world.get::<Counter>(entity).is_none());
    }

    #[test]
    fn switch_field_and_typed_access_share_one_declaration() {
        use crate::SwitchVisuals;
        let mut world = World::new();
        let mut node = WidgetNode::label("value").with_component(SwitchVisuals::default());
        node.component_mut::<SwitchVisuals>()
            .unwrap()
            .gradient_phase = 0.5;
        assert_eq!(node.switch_visuals.as_ref().unwrap().gradient_phase, 0.5);
        let entity = WidgetTree::new(node.clone())
            .spawn(&mut world, None)
            .unwrap();
        assert_eq!(
            world.get::<SwitchVisuals>(entity),
            node.switch_visuals.as_ref()
        );
        node.switch_visuals = None;
        WidgetTree::new(node).reconcile(&mut world, entity).unwrap();
        assert!(world.get::<SwitchVisuals>(entity).is_none());
    }
}
