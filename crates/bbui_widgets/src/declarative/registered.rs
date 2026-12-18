//! Type-erased declarations for widgets implemented outside the built-in catalog.

use std::any::{Any, TypeId, type_name};
use std::fmt;

use bbui_layout::UiLayoutNode;
use bbui_render::DisplayList;
use bevy_app::App;
use bevy_ecs::lifecycle::{Insert, Remove};
use bevy_ecs::observer::On;
use bevy_ecs::prelude::{Commands, Component, Entity, Query, ResMut, World};

/// Marks an entity whose paint fragment is published by its widget package.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[component(summary_tick)]
pub struct WidgetPaintOwner(pub TypeId);

/// The declarative adapter for a typed retained widget component.
///
/// A widget plugin installs its input and paint systems. Both a direct ECS
/// entity and a `WidgetNode::widget` declaration hold the same component.
pub trait WidgetDefinition: Component + Clone + PartialEq + fmt::Debug {
    fn default_layout(&self) -> UiLayoutNode;

    fn owns_paint() -> bool {
        false
    }

    fn validate(&self) -> Result<(), String> {
        Ok(())
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        world.entity_mut(entity).insert(self.clone());
    }
}

/// Install lifecycle cleanup for a typed widget component. A widget package
/// registers its own paint and input systems in the same plugin.
pub trait WidgetRegistrationExt {
    fn register_widget<T: WidgetDefinition>(&mut self) -> &mut Self;
}

impl WidgetRegistrationExt for App {
    fn register_widget<T: WidgetDefinition>(&mut self) -> &mut Self {
        if T::owns_paint() {
            self.add_observer(mark_widget_paint_owner::<T>);
        }
        self.add_observer(remove_widget_paint::<T>)
    }
}

fn mark_widget_paint_owner<T: WidgetDefinition>(added: On<Insert<T>>, mut commands: Commands) {
    commands
        .entity(added.entity)
        .insert(WidgetPaintOwner(TypeId::of::<T>()));
}

fn remove_widget_paint<T: WidgetDefinition>(
    removed: On<Remove<T>>,
    mut display_list: ResMut<DisplayList>,
    owners: Query<&WidgetPaintOwner>,
    mut commands: Commands,
) {
    display_list.remove_widget_fragment(removed.entity);
    if owners
        .get(removed.entity)
        .is_ok_and(|owner| owner.0 == TypeId::of::<T>())
    {
        commands.entity(removed.entity).remove::<WidgetPaintOwner>();
    }
}

trait ErasedDefinition: Send + Sync {
    fn clone_box(&self) -> Box<dyn ErasedDefinition>;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn type_id(&self) -> TypeId;
    fn type_name(&self) -> &'static str;
    fn default_layout(&self) -> UiLayoutNode;
    fn validate(&self) -> Result<(), String>;
    fn insert(&self, world: &mut World, entity: Entity);
    fn eq(&self, other: &dyn ErasedDefinition) -> bool;
}

impl<T: WidgetDefinition> ErasedDefinition for T {
    fn clone_box(&self) -> Box<dyn ErasedDefinition> {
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

    fn default_layout(&self) -> UiLayoutNode {
        WidgetDefinition::default_layout(self)
    }

    fn validate(&self) -> Result<(), String> {
        WidgetDefinition::validate(self)
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        WidgetDefinition::insert(self, world, entity);
    }

    fn eq(&self, other: &dyn ErasedDefinition) -> bool {
        other.as_any().downcast_ref::<T>() == Some(self)
    }
}

pub struct RegisteredWidget(Box<dyn ErasedDefinition>);

impl RegisteredWidget {
    pub fn new<T: WidgetDefinition>(definition: T) -> Self {
        Self(Box::new(definition))
    }

    pub fn type_id(&self) -> TypeId {
        ErasedDefinition::type_id(&*self.0)
    }

    pub fn type_name(&self) -> &'static str {
        self.0.type_name()
    }

    pub fn get<T: WidgetDefinition>(&self) -> Option<&T> {
        self.0.as_any().downcast_ref::<T>()
    }

    pub fn get_mut<T: WidgetDefinition>(&mut self) -> Option<&mut T> {
        self.0.as_any_mut().downcast_mut::<T>()
    }

    pub fn default_layout(&self) -> UiLayoutNode {
        self.0.default_layout()
    }

    pub fn validate(&self) -> Result<(), String> {
        self.0.validate()
    }

    pub fn insert(&self, world: &mut World, entity: Entity) {
        self.0.insert(world, entity);
    }
}

impl Clone for RegisteredWidget {
    fn clone(&self) -> Self {
        Self(self.0.clone_box())
    }
}

impl PartialEq for RegisteredWidget {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq(&*other.0)
    }
}

impl fmt::Debug for RegisteredWidget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("RegisteredWidget")
            .field(&self.type_name())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WidgetNode, WidgetTree, WidgetTreeError};
    use bbui_layout::UiLength;

    #[derive(Component, Clone, Debug, PartialEq)]
    struct Counter(i32);

    impl WidgetDefinition for Counter {
        fn default_layout(&self) -> UiLayoutNode {
            UiLayoutNode::leaf(UiLength::Px(64.0), UiLength::Px(20.0))
        }

        fn validate(&self) -> Result<(), String> {
            (self.0 >= 0)
                .then_some(())
                .ok_or_else(|| "negative count".into())
        }
    }

    #[derive(Component, Clone, Debug, PartialEq)]
    struct Other;

    impl WidgetDefinition for Other {
        fn default_layout(&self) -> UiLayoutNode {
            UiLayoutNode::leaf(UiLength::Px(20.0), UiLength::Px(20.0))
        }
    }

    #[test]
    fn typed_declaration_preserves_live_state_until_its_spec_changes() {
        let mut world = World::new();
        let tree = WidgetTree::new(WidgetNode::widget(Counter(1)));
        let root = tree
            .spawn(&mut world, None)
            .expect("valid registered widget");
        assert_eq!(world.get::<Counter>(root), Some(&Counter(1)));
        assert_eq!(
            world.get::<UiLayoutNode>(root).map(|node| node.size.width),
            Some(UiLength::Px(64.0))
        );

        world.entity_mut(root).insert(Counter(7));
        tree.reconcile(&mut world, root)
            .expect("unchanged declaration");
        assert_eq!(world.get::<Counter>(root), Some(&Counter(7)));

        WidgetTree::new(WidgetNode::widget(Counter(2)))
            .reconcile(&mut world, root)
            .expect("changed declaration");
        assert_eq!(world.get::<Counter>(root), Some(&Counter(2)));
    }

    #[test]
    fn registered_widget_validation_and_type_identity_are_checked() {
        let mut world = World::new();
        assert!(matches!(
            WidgetTree::new(WidgetNode::widget(Counter(-1))).spawn(&mut world, None),
            Err(WidgetTreeError::InvalidRegisteredWidget { .. })
        ));
        let root = WidgetTree::new(WidgetNode::widget(Counter(1)))
            .spawn(&mut world, None)
            .expect("valid widget");
        assert_eq!(
            WidgetTree::new(WidgetNode::widget(Other)).reconcile(&mut world, root),
            Err(WidgetTreeError::RootTypeChanged)
        );
    }
}
