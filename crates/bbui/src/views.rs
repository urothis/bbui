//! Bind application components to retained views.
use bbui_core::UiSystems;
pub use bbui_widgets::{ViewMount, ViewRoot};
use bbui_widgets::{WidgetEvent, WidgetEventQueue, WidgetNode, WidgetTree};
use bevy::prelude::*;

/// A host that also runs a frame loop (e.g. streaming media or window resize).
/// Use as a Bevy system with `drive_view::<MyController>`. Its resource is
/// application-owned and may survive closing or replacing the mounted tree.
pub trait ViewController: Resource<Mutability = bevy::ecs::component::Mutable> {
    fn mount(&self) -> ViewMount;
    /// Return true to request one refresh after processing this frame's input.
    fn update(&mut self, world: &mut World, events: Vec<WidgetEvent>) -> bool;
    fn refresh(&mut self, world: &mut World) -> Result<(), bbui_widgets::WidgetTreeError>;
    fn after_frame(&mut self, _world: &mut World) {}
}

/// Dispatch only events owned by this controller. External resource writes
/// invalidate the view even when the frame itself has no interaction.
pub fn drive_view<C: ViewController>(world: &mut World) {
    let Some(controller) = world.get_resource::<C>() else {
        return;
    };
    let mount = controller.mount();
    if world.get::<ViewRoot>(mount.0).is_none() {
        return;
    }
    let events = mount.events(world);
    world.resource_scope(|world, mut state: Mut<C>| {
        let external = state.is_changed();
        let controller = state.bypass_change_detection();
        let refresh = controller.update(world, events);
        if world.get::<ViewRoot>(mount.0).is_none() {
            return;
        }
        if (external || refresh)
            && let Err(err) = controller.refresh(world)
        {
            error!("Mounted view {:?} failed to refresh: {err:?}", mount.0);
            return;
        }
        controller.after_frame(world);
    });
}

#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct ModalBody(pub(crate) Entity);

/// Bind a typed application action to a node. The original event preserves edit phases.
pub trait ViewModel: Component<Mutability = bevy::ecs::component::Mutable> {
    type Action: Component + Clone + PartialEq + std::fmt::Debug;
    fn view(&self) -> WidgetNode;
    fn update(&mut self, action: &Self::Action, event: &WidgetEvent);
}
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

pub fn bound_view<M: ViewModel>(world: &World, model: Entity) -> Option<WidgetNode> {
    Some(
        world
            .get::<M>(model)?
            .view()
            .with_component(ViewRoot)
            .with_component(ModelBinding::<M>(model, std::marker::PhantomData)),
    )
}

pub trait ViewAppExt {
    fn register_view<M: ViewModel>(&mut self) -> &mut Self;
}
impl ViewAppExt for App {
    fn register_view<M: ViewModel>(&mut self) -> &mut Self {
        self.add_systems(
            Update,
            dispatch::<M>
                .after(UiSystems::Widgets)
                .before(UiSystems::Render),
        )
        .add_systems(PostUpdate, sync::<M>)
    }
}

fn dispatch<M: ViewModel>(world: &mut World) {
    let mut actions = Vec::new();
    for event in &world.resource::<WidgetEventQueue>().0 {
        event.for_each_target(|target| {
            if let Some(action) = world.get::<M::Action>(target)
                && let Some(root) = ViewMount::owner(world, target)
                && let Some(binding) = world.get::<ModelBinding<M>>(root.0)
                && let Some(local) = event.scoped(|e| e == target)
            {
                actions.push((binding.0, action.clone(), local));
            }
        });
    }
    for (model, action, event) in actions {
        if let Some(mut state) = world.get_mut::<M>(model) {
            state.update(&action, &event)
        }
    }
}
fn sync<M: ViewModel>(
    roots: Query<(Entity, Ref<ModelBinding<M>>)>,
    models: Query<Ref<M>>,
    mut commands: Commands,
) {
    for (root, binding) in &roots {
        let Ok(state) = models.get(binding.0) else {
            commands.queue(move |world: &mut World| {
                if let Some(ModalBody(window)) = world.get::<ModalBody>(root).cloned() {
                    crate::modal::dismiss_dialog(world, window);
                } else {
                    ViewMount(root).close(world);
                }
            });
            continue;
        };
        if !state.is_changed() && !binding.is_changed() {
            continue;
        }
        let mut body = state
            .view()
            .with_component(ViewRoot)
            .with_component((*binding).clone());
        let model = binding.0;
        commands.queue(move |world: &mut World| {
            if world
                .get::<ModelBinding<M>>(root)
                .is_none_or(|current| current.0 != model)
            {
                return;
            }
            if let Some(modal) = world.get::<ModalBody>(root).cloned() {
                body = body.with_component(modal);
                crate::modal::raise_modal_content(&mut body);
            }
            if let Err(e) = WidgetTree::new(body).reconcile(world, root) {
                error!("View reconciliation failed for {root:?}: {e:?}");
            }
        });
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
        type Action = Add;
        fn view(&self) -> WidgetNode {
            BUILDS.fetch_add(1, Ordering::Relaxed);
            WidgetNode::row([
                WidgetNode::button("+").with_component(Add).with_key("add"),
                WidgetNode::label(self.0.to_string()).with_key("value"),
            ])
        }
        fn update(&mut self, _: &Add, event: &WidgetEvent) {
            if matches!(event, WidgetEvent::Activated { .. }) {
                self.0 += 1
            }
        }
    }
    fn mount(world: &mut World, model: Entity) -> ViewMount {
        let tree = WidgetTree::new(bound_view::<Count>(world, model).unwrap());
        ViewMount::mount(world, tree, None).unwrap()
    }
    #[test]
    fn view_controller_refreshes_for_external_changes_once_and_ignores_other_owners() {
        #[derive(Resource)]
        struct State {
            root: ViewMount,
            refreshes: usize,
            value: u32,
        }
        impl ViewController for State {
            fn mount(&self) -> ViewMount {
                self.root
            }
            fn update(&mut self, _: &mut World, events: Vec<WidgetEvent>) -> bool {
                self.value += events.len() as u32;
                !events.is_empty()
            }
            fn refresh(&mut self, _: &mut World) -> Result<(), bbui_widgets::WidgetTreeError> {
                self.refreshes += 1;
                Ok(())
            }
        }
        let mut app = App::new();
        app.add_plugins(bbui_widgets::WidgetPlugin)
            .add_systems(Last, drive_view::<State>);
        let w = app.world_mut();
        let tree = WidgetTree::new(WidgetNode::column([
            WidgetNode::button("Press").with_key("button")
        ]));
        let root = ViewMount::mount(w, tree.clone(), None).unwrap();
        let child = ViewMount::mount(w, tree, Some(root.0)).unwrap();
        let target = root.keyed(w, "button").unwrap();
        let other = child.keyed(w, "button").unwrap();
        w.insert_resource(State {
            root,
            refreshes: 0,
            value: 0,
        });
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
