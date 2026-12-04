//! Reusable loading placeholders with a repeating two-second pulse.
//! Run with `cargo run -p bbui --example skeleton_gallery`.

use bbui::prelude::*;
use bbui::widgets::Skeleton;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::UiRole;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

#[cfg(test)]
#[allow(clippy::expect_used)]
#[path = "skeleton_gallery/capture.rs"]
mod capture;

const WIDTH: u32 = 1000;
const HEIGHT: u32 = 640;
#[cfg(test)]
const CAPTURE_STEM: &str = "skeleton-gallery";

fn card(title: &str, body: WidgetNode) -> WidgetNode {
    WidgetNode::boxed([
        WidgetNode::label(title).with_height(UiLength::Px(30.0)),
        body,
    ])
    .with_width(UiLength::Px(450.0))
    .with_height(UiLength::Px(370.0))
    .with_padding(UiEdges::all(20.0))
    .with_gap(18.0)
}

fn install_ui(world: &mut World, window: Entity) {
    let background = world.resource::<Theme>().background;
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode::default(),
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32),
                1.0,
            ),
            UiPaint(Primitive::RoundedRect {
                rect: ClipRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                },
                radius: 0.0,
                color: background,
            }),
        ))
        .id();
    let row = WidgetNode::column([
        WidgetNode::row([
            Skeleton::circle(48.0).view(),
            Skeleton::text([220.0, 160.0]).view(),
        ])
        .with_gap(16.0)
        .with_height(UiLength::Px(56.0)),
        Skeleton::rectangle(395.0, 170.0).view(),
        Skeleton::text([360.0, 290.0]).secondary().view(),
    ])
    .with_key("skeleton:card")
    .with_gap(16.0);
    let list = WidgetNode::column((0..4).map(|index| {
        WidgetNode::row([
            Skeleton::circle(36.0).view(),
            Skeleton::text([260.0, 170.0]).view(),
        ])
        .with_key(format!("skeleton:row:{index}"))
        .with_gap(14.0)
        .with_height(UiLength::Px(58.0))
    }))
    .with_gap(13.0);
    let tree = WidgetTree::new(
        WidgetNode::column([
            WidgetNode::label("SKELETONS  /  LIVE PREVIEW").with_height(UiLength::Px(32.0)),
            WidgetNode::label("Placeholder shapes preserve the final content layout")
                .with_height(UiLength::Px(45.0)),
            WidgetNode::row([card("Document card", row), card("Loading list", list)])
                .with_gap(20.0),
        ])
        .with_padding(UiEdges::all(25.0))
        .with_gap(16.0),
    );
    if let Err(error) = tree.spawn(world, Some(root)) {
        eprintln!("skeleton gallery: {error:?}");
    }
    let skeletons: Vec<_> = world
        .iter_entities()
        .filter_map(|entity| {
            let role = entity.get::<UiRole>()?;
            if role.0 == "skeleton-text" {
                return Some(entity.id());
            }
            (role.0 == "skeleton"
                && !entity
                    .get::<bbui_core::UiParent>()
                    .and_then(|parent| world.get::<UiRole>(parent.0))
                    .is_some_and(|parent| parent.0 == "skeleton-text"))
            .then_some(entity.id())
        })
        .collect();
    for entity in skeletons {
        if let Err(error) = Skeleton::start_pulse(world, entity) {
            eprintln!("skeleton pulse: {error:?}");
        }
    }
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    else {
        eprintln!("skeleton gallery: missing primary window");
        return;
    };
    install_ui(world, window);
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI skeletons".into(),
                resolution: WindowResolution::new(WIDTH, HEIGHT),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .run();
}
