//! Run with `cargo run -p bbui --example choice_tabs`.
//! Click a tab or use arrow/Home/End keys while focused.

use bbui::prelude::*;
use bbui_layout::{Rect, UiEdges};
use bbui_render::{ClipRect, Primitive, UiPaint};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

#[cfg(test)]
#[path = "choice_tabs/capture.rs"]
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
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 780.0, 500.0), 1.0),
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
    let options = ["Grid", "List", "Compact"];
    let tree = WidgetTree::new(WidgetNode::column([
        WidgetNode::label("CHOICE TABS  /  COMPACT VIEW MODES"),
        WidgetNode::label("Pill · rounded"),
        WidgetNode::choice_tabs(ChoiceTabs::new(options, 0))
            .with_accessible_name("Rounded view mode")
            .with_width(UiLength::Px(360.0)),
        WidgetNode::label("Pill · square"),
        WidgetNode::choice_tabs(
            ChoiceTabs::new(options, 1).with_corners(ChoiceTabsCorners::Square),
        )
        .with_accessible_name("Square view mode")
        .with_width(UiLength::Px(360.0)),
        WidgetNode::label("Outline · rounded"),
        WidgetNode::choice_tabs(
            ChoiceTabs::new(options, 2).with_variant(ChoiceTabsVariant::Outline),
        )
        .with_accessible_name("Outlined view mode")
        .with_width(UiLength::Px(360.0)),
        WidgetNode::label("Underline · square"),
        WidgetNode::choice_tabs(
            ChoiceTabs::new(options, 0)
                .with_variant(ChoiceTabsVariant::Underline)
                .with_corners(ChoiceTabsCorners::Square),
        )
        .with_accessible_name("Underlined view mode")
        .with_width(UiLength::Px(360.0)),
        WidgetNode::label("Click or use arrow keys; selection glides into place."),
    ]));
    if let Err(error) = tree.spawn(world, Some(root)) {
        error!("choice tabs example: {error:?}");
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
