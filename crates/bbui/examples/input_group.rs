//! Run with `cargo run -p bbui --example input_group`.
//! Tab into a field, type, then click × to clear it.

use bbui::prelude::*;
use bbui::widgets::InputGroup;
use bbui_layout::{Rect, UiEdges};
use bbui_render::{ClipRect, Primitive, UiPaint};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

#[cfg(test)]
#[path = "input_group/capture.rs"]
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
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 780.0, 440.0), 1.0),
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
        WidgetNode::label("INPUT GROUP  /  ONE SHARED FRAME"),
        WidgetNode::label("Search with a leading icon, clear action and shortcut hint."),
        WidgetNode::input_group(
            "bevy",
            "Search components…",
            InputGroup::search().with_shortcut("⌘ K"),
        )
        .with_accessible_name("Search components")
        .with_width(UiLength::Px(420.0)),
        WidgetNode::label("A plain field can use the same composition."),
        WidgetNode::input_group(
            "",
            "Project name…",
            InputGroup {
                leading_icon: None,
                clearable: true,
                clear_label: None,
                shortcut_hint: None,
            },
        )
        .with_accessible_name("Project name")
        .with_width(UiLength::Px(420.0)),
        WidgetNode::label("Tab into either field; the outer frame shows focus."),
    ]));
    if let Err(error) = tree.spawn(world, Some(root)) {
        error!("input group example: {error:?}");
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
