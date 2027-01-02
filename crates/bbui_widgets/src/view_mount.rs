//! Shared ownership boundary for declarative trees on any host.
use crate::{WidgetEvent, WidgetEventQueue, WidgetTree, WidgetTreeError};
use bbui_core::{UiChildren, UiKey, UiParent};
use bevy_ecs::prelude::*;
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewRoot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewMount(pub Entity);

#[derive(Component, Default)]
struct Readers(std::collections::HashMap<std::any::TypeId, crate::actions::EventCursor>);

impl ViewMount {
    /// For exclusive systems which can run repeatedly between schedule updates.
    /// Each named handler has its own position, released with the mount.
    pub fn read_for<F: 'static>(self, world: &mut World, _handler: F) -> Vec<WidgetEvent> {
        if world.get::<ViewRoot>(self.0).is_none() {
            return Vec::new();
        }
        let id = std::any::TypeId::of::<F>();
        let mut cursor = world
            .get::<Readers>(self.0)
            .and_then(|readers| readers.0.get(&id))
            .copied()
            .unwrap_or_default();
        let events = cursor
            .unread(world.resource::<WidgetEventQueue>())
            .iter()
            .filter_map(|event| event.scoped(|target| Self::owner(world, target) == Some(self)))
            .collect();
        world
            .entity_mut(self.0)
            .entry::<Readers>()
            .or_default()
            .get_mut()
            .0
            .insert(id, cursor);
        events
    }

    /// Attach a tree to a window. Window layout synchronization tracks subsequent resizes.
    pub fn window(
        world: &mut World,
        tree: WidgetTree,
        window: Entity,
    ) -> Result<Self, WidgetTreeError> {
        let mount = Self::mount(world, tree, None)?;
        world
            .entity_mut(mount.0)
            .insert(bbui_layout::UiLayoutRoot::new(
                window,
                bbui_layout::Rect::default(),
                1.,
            ));
        Ok(mount)
    }

    /// Mount on an existing host-owned camera and fixed render target.
    pub fn surface(
        world: &mut World,
        tree: WidgetTree,
        camera: Entity,
        bounds: bbui_layout::Rect,
    ) -> Result<Self, WidgetTreeError> {
        let mount = Self::mount(world, tree, None)?;
        world.entity_mut(mount.0).insert((
            bbui_layout::UiLayoutRoot::new(camera, bounds, 1.),
            bbui_layout::UiFixedLayoutRoot,
        ));
        Ok(mount)
    }
    pub fn mount(
        world: &mut World,
        tree: WidgetTree,
        parent: Option<Entity>,
    ) -> Result<Self, WidgetTreeError> {
        tree.spawn(world, parent).map(Self)
    }
    pub fn owner(world: &World, mut target: Entity) -> Option<Self> {
        loop {
            if world.get::<ViewRoot>(target).is_some() {
                return Some(Self(target));
            }
            target = world.get::<UiParent>(target)?.0;
        }
    }
    /// Resolve a key within this mount, skipping nested mounts. Keys repeated
    /// across sibling groups resolve to the first declaration in tree order.
    pub fn keyed(self, world: &World, key: &str) -> Option<Entity> {
        let mut stack = vec![self.0];
        while let Some(e) = stack.pop() {
            if e != self.0 && world.get::<ViewRoot>(e).is_some() {
                continue;
            }
            if world.get::<UiKey>(e).is_some_and(|k| k.0 == key) {
                return Some(e);
            }
            if let Some(children) = world.get::<UiChildren>(e) {
                stack.extend(children.0.iter().rev().copied())
            }
        }
        None
    }
    pub fn events(self, world: &World) -> Vec<WidgetEvent> {
        world
            .resource::<WidgetEventQueue>()
            .0
            .iter()
            .filter_map(|event| event.scoped(|target| Self::owner(world, target) == Some(self)))
            .collect()
    }
    pub fn move_to(
        self,
        world: &mut World,
        parent: Entity,
    ) -> Result<(), bbui_core::UiHierarchyError> {
        bbui_core::set_parent(world, self.0, parent)?;
        world
            .entity_mut(self.0)
            .remove::<(bbui_layout::UiLayoutRoot, bbui_layout::UiFixedLayoutRoot)>();
        Ok(())
    }
    pub fn close(self, world: &mut World) {
        if world.get::<ViewRoot>(self.0).is_some() {
            WidgetTree::unmount(world, self.0)
        }
    }
}
