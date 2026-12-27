//! Typed Bevy UI materials published through BBUI's ordered paint fragments.

use std::any::{Any, type_name};
use std::fmt;
use std::hash::Hash;
use std::sync::Arc;

use bevy::asset::Handle;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::prelude::{App, Entity, Node};
use bevy::render::RenderApp;
use bevy::ui_render::prelude::{MaterialNode, UiMaterial, UiMaterialPlugin};

use crate::spawn::spawn_item_node;

trait ErasedMaterial: Send + Sync {
    fn as_any(&self) -> &dyn Any;
    fn eq(&self, other: &dyn ErasedMaterial) -> bool;
    fn name(&self) -> &'static str;
    fn spawn(
        &self,
        parent: &mut ChildSpawnerCommands<'_>,
        node: Node,
        z: i32,
        local_z: i32,
    ) -> Entity;
}

struct TypedMaterial<T: UiMaterial>(Handle<T>);

impl<T: UiMaterial> ErasedMaterial for TypedMaterial<T> {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn eq(&self, other: &dyn ErasedMaterial) -> bool {
        other
            .as_any()
            .downcast_ref::<Self>()
            .is_some_and(|other| self.0 == other.0)
    }

    fn name(&self) -> &'static str {
        type_name::<T>()
    }

    fn spawn(
        &self,
        parent: &mut ChildSpawnerCommands<'_>,
        node: Node,
        z: i32,
        local_z: i32,
    ) -> Entity {
        spawn_item_node(
            parent,
            (node, MaterialNode(self.0.clone())),
            z,
            local_z,
            true,
        )
    }
}

/// A type-safe UI material handle usable in any ordered BBUI paint fragment.
///
/// The owning widget plugin creates and updates the asset. BBUI retains the
/// draw node until this handle or its geometry changes. Animated material
/// parameters can update through Bevy's asset system without rebuilding the
/// fragment or uploading layout/text data.
#[derive(Clone)]
pub struct CustomMaterial(Arc<dyn ErasedMaterial>);

impl CustomMaterial {
    pub fn new<T: UiMaterial>(handle: Handle<T>) -> Self {
        Self(Arc::new(TypedMaterial(handle)))
    }

    pub(crate) fn spawn(
        &self,
        parent: &mut ChildSpawnerCommands<'_>,
        node: Node,
        z: i32,
        local_z: i32,
    ) -> Entity {
        self.0.spawn(parent, node, z, local_z)
    }
}

impl PartialEq for CustomMaterial {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq(&*other.0)
    }
}

impl fmt::Debug for CustomMaterial {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("CustomMaterial")
            .field(&self.0.name())
            .finish()
    }
}

/// Register an external Bevy UI material when a renderer is available.
/// Call this once from the widget package's plugin, then publish its handles
/// with `Primitive::CustomMaterial`.
pub fn register_ui_paint_material<T: UiMaterial>(app: &mut App)
where
    T::Data: PartialEq + Eq + Hash + Clone,
{
    if app.get_sub_app(RenderApp).is_some() {
        app.add_plugins(UiMaterialPlugin::<T>::default());
    }
}

trait ErasedDeferred: Send + Sync {
    fn as_any(&self) -> &dyn Any;
    fn eq(&self, other: &dyn ErasedDeferred) -> bool;
    fn name(&self) -> &'static str;
}

struct TypedDeferred<T: Any + PartialEq + Send + Sync>(T);

impl<T: Any + PartialEq + Send + Sync> ErasedDeferred for TypedDeferred<T> {
    fn as_any(&self) -> &dyn Any {
        &self.0
    }

    fn eq(&self, other: &dyn ErasedDeferred) -> bool {
        other
            .as_any()
            .downcast_ref::<T>()
            .is_some_and(|other| self.0 == *other)
    }

    fn name(&self) -> &'static str {
        type_name::<T>()
    }
}

/// Typed paint data owned by an extension package. The package converts it to
/// `CustomMaterial` before render sync; the generic renderer never interprets it.
#[derive(Clone)]
pub struct DeferredMaterial(Arc<dyn ErasedDeferred>);

impl DeferredMaterial {
    pub fn new<T: Any + PartialEq + Send + Sync>(value: T) -> Self {
        Self(Arc::new(TypedDeferred(value)))
    }

    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        self.0.as_any().downcast_ref::<T>()
    }
}

impl PartialEq for DeferredMaterial {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq(&*other.0)
    }
}

impl fmt::Debug for DeferredMaterial {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("DeferredMaterial")
            .field(&self.0.name())
            .finish()
    }
}
