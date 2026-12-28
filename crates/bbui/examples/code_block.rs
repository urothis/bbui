//! Run with cargo run -p bbui --example code_block.
use bbui::prelude::*;
use bevy::{prelude::*, window::PrimaryWindow};

fn setup(world: &mut World) -> Result {
    world.spawn(Camera2d);
    let window = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)?;
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode::column(16.),
            UiLayoutRoot::new(window, bbui::prelude::Rect::new(0., 0., 760., 500.), 1.),
        ))
        .id();
    let rust = WidgetNode::code_block(
        "rust",
        r#"fn main() {
    let name = "BBUI";
    println!("Hello, {name}!");
}"#,
        720.,
    );
    let config = CodeBlock::new("toml", "[window]\nwidth = 760\nheight = 500")
        .with_palette(CodeBlockPalette::light())
        .with_line_numbers(true)
        .view(720.);
    WidgetTree::new(
        WidgetNode::column([rust, config])
            .with_gap(16.)
            .with_padding(UiEdges::all(20.)),
    )
    .spawn(world, Some(root))
    .map_err(|err| format!("{err:?}"))?;
    Ok(())
}

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, BbuiPlugin))
        .add_systems(Startup, setup)
        .add_systems(
            Last,
            |mut events: ResMut<bbui::widgets::WidgetEventQueue>| {
                events.take();
            },
        )
        .run();
}
