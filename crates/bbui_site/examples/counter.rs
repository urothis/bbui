use bbui::{
    prelude::*,
    widgets::{WidgetEvent, WidgetEventQueue},
};
use bevy::{prelude::*, window::PrimaryWindow};

#[derive(Resource)]
struct Counter {
    value: u32,
    root: Entity,
}

fn view(value: u32) -> WidgetTree {
    WidgetTree::new(
        WidgetNode::row([
            WidgetNode::button("Add 1").with_key("increment"),
            WidgetNode::button("Reset").with_key("reset"),
            WidgetNode::label(value.to_string()),
        ])
        .with_gap(12.)
        .with_padding(UiEdges::all(16.)),
    )
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    else {
        return;
    };
    let Ok(root) = view(0).spawn(world, None) else {
        return;
    };
    world.entity_mut(root).insert(UiLayoutRoot::new(
        window,
        bbui::prelude::Rect::new(0., 0., 480., 80.),
        1.,
    ));
    world.insert_resource(Counter { value: 0, root });
}

fn update(world: &mut World) {
    for event in world.resource_mut::<WidgetEventQueue>().take() {
        let WidgetEvent::Activated { target } = event else {
            continue;
        };
        let Some(key) = world.get::<UiKey>(target) else {
            continue;
        };
        let Counter { value, root } = *world.resource::<Counter>();
        let value = match key.0.as_str() {
            "increment" => value + 1,
            "reset" => 0,
            _ => continue,
        };
        world.resource_mut::<Counter>().value = value;
        if let Err(error) = view(value).reconcile(world, root) {
            error!("Cannot update counter: {error:?}");
        }
    }
}
fn main() {
    App::new()
        .add_plugins((DefaultPlugins, BbuiPlugin))
        .add_systems(Startup, setup)
        .add_systems(Update, update.after(UiSystems::Widgets))
        .run();
}
