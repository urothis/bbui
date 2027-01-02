use bbui::{prelude::*, widgets::WidgetEvent};
use bevy::{prelude::*, window::PrimaryWindow};

#[derive(Component, Default, Debug, PartialEq)]
struct Counter(u32);

#[derive(Component, Clone, Debug, PartialEq)]
enum Action {
    Add,
    Reset,
}

impl ViewModel for Counter {
    type Action = Action;
    fn view(&self) -> WidgetNode {
        WidgetNode::row([
            WidgetNode::button("Add 1").with_component(Action::Add),
            WidgetNode::button("Reset").with_component(Action::Reset),
            WidgetNode::label(self.0.to_string()),
        ])
        .with_gap(12.)
        .with_padding(UiEdges::all(16.))
    }
    fn update(&mut self, action: &Action, event: &WidgetEvent) {
        if matches!(event, WidgetEvent::Activated { .. }) {
            self.0 = match action {
                Action::Add => self.0 + 1,
                Action::Reset => 0,
            };
        }
    }
}

fn setup(world: &mut World) -> Result {
    world.spawn(Camera2d);
    let window = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)?;
    let model = world.spawn(Counter::default()).id();
    ViewMount::window(
        world,
        WidgetTree::new(bound_view::<Counter>(world, model).ok_or("missing counter")?),
        window,
    )
    .map_err(|e| format!("{e:?}"))?;
    Ok(())
}
fn main() {
    App::new()
        .add_plugins((DefaultPlugins, BbuiPlugin))
        .register_view::<Counter>()
        .add_systems(Startup, setup)
        .run();
}
