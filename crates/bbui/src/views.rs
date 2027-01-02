//! Bind application components to retained views.
use bbui_core::UiSystems;
pub use bbui_widgets::{ViewMount, ViewRoot};
use bbui_widgets::{WidgetEvent, WidgetEventQueue, WidgetNode, WidgetTree};
use bevy::prelude::*;
/// Bind a typed application action to a node. The original event preserves edit phases.
pub trait ViewModel:
    std::fmt::Debug + PartialEq + Component<Mutability = bevy::ecs::component::Mutable>
{
    type Action: Component + Clone + PartialEq + std::fmt::Debug;
    fn view(&self) -> WidgetNode;
    fn update(&mut self, action: &Self::Action, event: &WidgetEvent);
}
#[derive(Component, Debug, PartialEq)]
pub struct ModelBinding<M: ViewModel>(Entity, std::marker::PhantomData<fn() -> M>);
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
            commands.queue(move |world: &mut World| ViewMount(root).close(world));
            continue;
        };
        if !state.is_changed() && !binding.is_changed() {
            continue;
        }
        let tree = WidgetTree::new(
            state
                .view()
                .with_component(ViewRoot)
                .with_component((*binding).clone()),
        );
        commands.queue(move |world: &mut World| {
            if world.get::<ModelBinding<M>>(root).is_some()
                && let Err(e) = tree.reconcile(world, root)
            {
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
        first.close(world);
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
