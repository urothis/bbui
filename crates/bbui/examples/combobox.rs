//! Run with `cargo run -p bbui --example combobox`.
//! Type to filter; arrows/Enter select, Escape closes, and multi-select stays open.

use bbui::prelude::*;
use bbui_layout::{Rect, UiEdges};
use bbui_render::{ClipRect, Primitive, UiPaint};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

#[cfg(test)]
#[path = "combobox/capture.rs"]
mod capture;

fn install(world: &mut World) {
    let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    else {
        return;
    };
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(36.0),
                gap: 12.0,
                ..UiLayoutNode::default()
            },
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 780.0, 550.0), 1.0),
            UiPaint(Primitive::RoundedRect {
                rect: ClipRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                },
                radius: 0.0,
                color: world.resource::<Theme>().background,
            }),
        ))
        .id();
    let tree = WidgetTree::new(WidgetNode::column([
        WidgetNode::label("COMBOBOX  /  SEARCH AND SELECT"),
        WidgetNode::label("Single selection"),
        WidgetNode::combobox(Combobox::new(["System", "Dark", "Light"]).with_selected([1]))
            .with_accessible_name("Theme")
            .with_width(UiLength::Px(360.0)),
        WidgetNode::label("Multiple selection"),
        WidgetNode::combobox(
            Combobox::new(["Rust", "Bevy", "WebGPU", "WASM"])
                .multiple()
                .with_selected([0, 1]),
        )
        .with_key("multi-targets")
        .with_accessible_name("Targets")
        .with_width(UiLength::Px(360.0)),
        WidgetNode::label("Search results · type to narrow the list"),
        WidgetNode::combobox(
            Combobox::new(["Red", "Green", "Blue", "Amber", "Violet"])
                .with_placeholder("Find a color…"),
        )
        .with_key("color-search")
        .with_accessible_name("Color")
        .with_width(UiLength::Px(360.0)),
    ]));
    if let Err(error) = tree.spawn(world, Some(root)) {
        error!("combobox example: {error:?}");
        return;
    }
    let search = world
        .query::<(Entity, &UiKey)>()
        .iter(world)
        .find_map(|(entity, key)| (key.0 == "color-search").then_some(entity));
    if let Some(search) = search {
        if let Some(mut buffer) = world.get_mut::<TextBuffer>(search) {
            buffer.insert_text("re");
        }
        if let Some(mut dropdown) = world.get_mut::<Dropdown>(search) {
            dropdown.open();
        }
    }
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    install(world);
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .run();
}
