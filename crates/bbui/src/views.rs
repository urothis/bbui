//! One lifecycle for Bevy component models, including resources.
pub use bbui_widgets::{ViewMount, ViewRoot};
use bbui_widgets::{WidgetEvent, WidgetEventQueue, WidgetNode, WidgetTree, WidgetTreeError};
use bevy::prelude::*;

#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct ModalBody(pub(crate) Entity);

/// Input to a mounted model. The same model can back several independent roots.
pub struct ViewFrame<'w, M> {
    pub world: &'w mut World,
    pub model: Entity,
    pub mount: ViewMount,
    pub events: Vec<WidgetEvent>,
    marker: std::marker::PhantomData<fn() -> M>,
}

impl<'w, M: ViewModel> ViewFrame<'w, M> {
    fn new(
        world: &'w mut World,
        model: Entity,
        mount: ViewMount,
        events: Vec<WidgetEvent>,
    ) -> Self {
        Self {
            world,
            model,
            mount,
            events,
            marker: std::marker::PhantomData,
        }
    }

    /// Dispatch the typed tags attached to controls in this mount only.
    pub fn actions<A: Component + Clone>(self, mut apply: impl FnMut(&mut M, &A, &WidgetEvent)) {
        for event in &self.events {
            event.for_each_target(|target| {
                if let Some(tag) = self.world.get::<A>(target).cloned()
                    && let Some(mut state) = self.world.get_mut::<M>(self.model)
                {
                    apply(&mut state, &tag, event);
                }
            });
        }
    }
}

impl<M: ViewModel + Resource> ViewFrame<'_, M> {
    /// Borrow a resource model alongside its world. Internal animation state
    /// can advance without invalidating the tree. Return true to rebuild it.
    pub fn scope<R>(self, f: impl FnOnce(&mut M, &mut World, Vec<WidgetEvent>) -> R) -> R {
        self.world.resource_scope(|world, mut state: Mut<M>| {
            f(state.bypass_change_detection(), world, self.events)
        })
    }
}

pub trait ViewModel: Sized + Component<Mutability = bevy::ecs::component::Mutable> {
    /// Bind this model to a mounted root. Bevy resources reuse their unique
    /// entity. Use the returned entity with bound_view to share this model.
    fn bind(self, world: &mut World, mount: ViewMount) -> Entity {
        let model = if let Some(id) = world
            .component_id::<Self>()
            .and_then(|id| world.resource_entities().get(id))
        {
            world.entity_mut(id).insert(self);
            id
        } else {
            world.spawn(self).id()
        };
        world
            .entity_mut(mount.0)
            .insert(ModelBinding::<Self>(model, std::marker::PhantomData));
        model
    }
    /// Opt into frame callbacks for time, resize or external streams.
    const CONTINUOUS: bool = false;
    fn view(&self) -> WidgetNode;
    /// Component writes invalidate automatically. Return true for explicit invalidation.
    fn update(frame: ViewFrame<Self>) -> bool;
    fn refresh(frame: ViewFrame<Self>) -> Result<(), WidgetTreeError> {
        let root = frame.mount.0;
        let Some(state) = frame.world.get::<Self>(frame.model) else {
            return Ok(());
        };
        let mut body = state.view();
        if let Some(modal) = frame.world.get::<ModalBody>(root).cloned() {
            body = body.with_component(modal);
            crate::modal::raise_modal_content(&mut body);
        }
        // A nested declaration owns its attachments. Direct mounts keep their
        // binding on the entity, outside the declaration being reconciled.
        if frame.world.get::<DeclaredBinding>(root).is_some() {
            body = attach::<Self>(body, frame.model);
        }
        WidgetTree::new(body).reconcile(frame.world, root)?;
        Ok(())
    }
    fn after_frame(_frame: ViewFrame<Self>) {}
}
#[derive(Component, Clone, Debug, PartialEq)]
struct DeclaredBinding;
#[derive(Component)]
struct ModelBinding<M: ViewModel>(Entity, std::marker::PhantomData<fn() -> M>);
impl<M: ViewModel> std::fmt::Debug for ModelBinding<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ModelBinding").field(&self.0).finish()
    }
}
impl<M: ViewModel> PartialEq for ModelBinding<M> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl<M: ViewModel> Clone for ModelBinding<M> {
    fn clone(&self) -> Self {
        Self(self.0, std::marker::PhantomData)
    }
}

fn attach<M: ViewModel>(body: WidgetNode, model: Entity) -> WidgetNode {
    body.with_component(ViewRoot)
        .with_component(DeclaredBinding)
        .with_component(ModelBinding::<M>(model, std::marker::PhantomData))
}
pub fn bound_view<M: ViewModel>(world: &World, model: Entity) -> Option<WidgetNode> {
    Some(attach::<M>(world.get::<M>(model)?.view(), model))
}
pub trait ViewAppExt {
    fn register_view<M: ViewModel>(&mut self) -> &mut Self;
}
impl ViewAppExt for App {
    fn register_view<M: ViewModel>(&mut self) -> &mut Self {
        self.add_systems(Last, run::<M>)
    }
}

fn run<M: ViewModel>(
    world: &mut World,
    roots: &mut QueryState<(Entity, &ModelBinding<M>)>,
    mut work: Local<Vec<(Entity, Entity)>>,
) {
    work.clear();
    let input = !world.resource::<WidgetEventQueue>().is_empty();
    for (root, binding) in roots.iter(world) {
        work.push((root, binding.0));
    }
    if input || M::CONTINUOUS {
        for &(root, model) in work.iter() {
            if world.get::<M>(model).is_none()
                || world
                    .get::<ModelBinding<M>>(root)
                    .is_none_or(|binding| binding.0 != model)
            {
                continue;
            }
            let mount = ViewMount(root);
            let events = if input {
                mount.events(world)
            } else {
                Vec::new()
            };
            if (M::CONTINUOUS || !events.is_empty())
                && M::update(ViewFrame::new(world, model, mount, events))
                && let Some(mut state) = world.get_mut::<M>(model)
            {
                state.set_changed();
            }
        }
    }
    for &(root, model) in work.iter() {
        let mount = ViewMount(root);
        let Some(binding) = world
            .get_entity(root)
            .ok()
            .and_then(|e| e.get_ref::<ModelBinding<M>>())
        else {
            continue;
        };
        if binding.0 != model {
            continue;
        }
        let Some(state) = world.get_entity(model).ok().and_then(|e| e.get_ref::<M>()) else {
            if let Some(ModalBody(window)) = world.get::<ModalBody>(root).cloned() {
                crate::modal::dismiss_dialog(world, window);
            } else {
                mount.close(world);
            }
            continue;
        };
        if (binding.is_changed() || state.is_changed())
            && let Err(error) = M::refresh(ViewFrame::new(world, model, mount, Vec::new()))
        {
            error!("View reconciliation failed for {root:?}: {error:?}");
            continue;
        }
        if M::CONTINUOUS
            && world
                .get::<ModelBinding<M>>(root)
                .is_some_and(|b| b.0 == model)
            && world.get::<M>(model).is_some()
        {
            M::after_frame(ViewFrame::new(world, model, mount, Vec::new()));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static BUILDS: AtomicUsize = AtomicUsize::new(0);
    #[derive(Component, Clone, Debug, PartialEq)]
    struct Add;
    #[derive(Component, Debug, PartialEq)]
    struct Count(usize);
    impl ViewModel for Count {
        fn view(&self) -> WidgetNode {
            BUILDS.fetch_add(1, Ordering::Relaxed);
            WidgetNode::row([
                WidgetNode::button("+").with_component(Add).with_key("add"),
                WidgetNode::label(self.0.to_string()).with_key("value"),
            ])
        }
        fn update(frame: ViewFrame<Self>) -> bool {
            frame.actions::<Add>(|state, _, event| {
                if matches!(event, WidgetEvent::Activated { .. }) {
                    state.0 += 1
                }
            });
            false
        }
    }
    fn mount(world: &mut World, model: Entity) -> ViewMount {
        let tree = WidgetTree::new(bound_view::<Count>(world, model).unwrap());
        ViewMount::mount(world, tree, None).unwrap()
    }
    #[test]
    fn resource_model_refreshes_for_external_changes_once_and_ignores_other_owners() {
        #[derive(Resource)]
        struct State {
            refreshes: usize,
            value: u32,
        }
        impl ViewModel for State {
            fn view(&self) -> WidgetNode {
                WidgetNode::column([WidgetNode::button("Press").with_key("button")])
            }
            fn update(frame: ViewFrame<Self>) -> bool {
                frame.scope(|state, _, events| {
                    state.value += events.len() as u32;
                    !events.is_empty()
                })
            }
            fn refresh(frame: ViewFrame<Self>) -> Result<(), WidgetTreeError> {
                frame.scope(|state, _, _| state.refreshes += 1);
                Ok(())
            }
        }
        let mut app = App::new();
        app.add_plugins(bbui_widgets::WidgetPlugin)
            .register_view::<State>();
        let w = app.world_mut();
        let tree = WidgetTree::new(WidgetNode::column([
            WidgetNode::button("Press").with_key("button")
        ]));
        let root = ViewMount::mount(w, tree.clone(), None).unwrap();
        let child = ViewMount::mount(w, tree, Some(root.0)).unwrap();
        let target = root.keyed(w, "button").unwrap();
        let other = child.keyed(w, "button").unwrap();
        let model = State {
            refreshes: 0,
            value: 0,
        }
        .bind(w, root);
        assert_eq!(w.resource_entity::<State>(), Some(model));
        assert_eq!(
            State {
                refreshes: 0,
                value: 0
            }
            .bind(w, root),
            model
        );
        app.update();
        let before = app.world().resource::<State>().refreshes;
        app.update();
        assert_eq!(app.world().resource::<State>().refreshes, before);
        app.world_mut().resource_mut::<State>().value = 42;
        app.update();
        assert_eq!(app.world().resource::<State>().refreshes, before + 1);
        app.world_mut()
            .resource_mut::<WidgetEventQueue>()
            .0
            .extend([target, other, target].map(|target| WidgetEvent::Activated { target }));
        app.update();
        app.update();
        assert_eq!(app.world().resource::<State>().value, 44);
        assert_eq!(app.world().resource::<State>().refreshes, before + 2);
    }

    #[test]
    fn isolated_instances_shared_models_and_external_updates() {
        let mut app = App::new();
        app.add_plugins((
            bbui_core::CorePlugin,
            bbui_style::StylePlugin,
            bbui_layout::LayoutPlugin,
            bbui_text::TextPlugin,
            bbui_widgets::WidgetPlugin,
        ))
        .register_view::<Count>();
        let world = app.world_mut();
        let instances: Vec<_> = (0..10)
            .map(|_| {
                let model = world.spawn(Count(0)).id();
                (model, mount(world, model))
            })
            .collect();
        let (model, first) = instances[0];
        let mirror = mount(world, model);
        let target = first.keyed(world, "add").unwrap();
        app.update();
        BUILDS.store(0, Ordering::Relaxed);
        app.update();
        assert_eq!(BUILDS.load(Ordering::Relaxed), 0);
        let world = app.world_mut();
        for _ in 0..3 {
            world
                .resource_mut::<WidgetEventQueue>()
                .0
                .push(WidgetEvent::Activated { target });
        }
        assert_eq!(first.events(world).len(), 3);
        assert_eq!(first.events(world).len(), 3);
        assert!(mirror.events(world).is_empty());
        app.update();
        assert_eq!(BUILDS.load(Ordering::Relaxed), 2);
        let world = app.world_mut();
        for (id, instance) in &instances {
            assert_eq!(
                world.get::<Count>(*id).unwrap().0,
                if *instance == first { 3 } else { 0 }
            );
        }
        let label = mirror.keyed(world, "value").unwrap();
        assert_eq!(world.get::<bbui_widgets::Label>(label).unwrap().text, "3");
        world.get_mut::<Count>(model).unwrap().0 = 42;
        world
            .resource_mut::<WidgetEventQueue>()
            .0
            .push(WidgetEvent::Activated { target });
        let window = world.spawn_empty().id();
        let focus = world
            .resource_mut::<bbui_core::UiFocus>()
            .into_inner()
            .state_mut(window);
        focus.focused = Some(target);
        focus.captured = Some(target);
        let host = world.spawn(bbui_core::UiNode).id();
        first.move_to(world, host).unwrap();
        assert_eq!(first.keyed(world, "add"), Some(target));
        first.close(world);
        let focus = world
            .resource::<bbui_core::UiFocus>()
            .state(window)
            .unwrap();
        assert_eq!(focus.captured, None);
        assert_eq!(focus.focused, None);
        assert!(
            world
                .get::<bbui_core::UiChildren>(host)
                .is_none_or(|c| c.0.is_empty())
        );
        app.update();
        assert_eq!(
            app.world().get::<bbui_widgets::Label>(label).unwrap().text,
            "42"
        );
        app.world_mut().despawn(model);
        app.update();
        assert!(app.world().get_entity(mirror.0).is_err());
    }
}
