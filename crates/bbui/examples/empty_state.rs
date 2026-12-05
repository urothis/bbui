//! Composable empty states for search, files, and compact panels.
//! Run with `cargo run -p bbui --example empty_state`.

use bbui::prelude::*;
use bbui::widgets::{EmptyAlignment, EmptyState, EmptySurface};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

#[cfg(test)]
#[allow(clippy::expect_used)]
#[path = "empty_state/capture.rs"]
mod capture;

const WIDTH: u32 = 1000;
const HEIGHT: u32 = 640;
#[cfg(test)]
const CAPTURE_STEM: &str = "empty-state";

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
    let search = EmptyState::new(
        "No matching files in this folder or any of its subfolders right now",
        "Try a different name, clear the filters, or browse another folder for matching files.",
    )
    .id("search")
    .media(WidgetNode::label("SEARCH").with_height(UiLength::Px(46.0)))
    .action(WidgetNode::button("Clear filters"))
    .surface(EmptySurface::Outlined)
    .view()
    .with_height(UiLength::Px(280.0));
    let files = EmptyState::new(
        "Drop a file here",
        "Images, documents, and archives are welcome",
    )
    .id("files")
    .media(WidgetNode::label("◇").with_height(UiLength::Px(46.0)))
    .action(WidgetNode::button("Browse files"))
    .surface(EmptySurface::Filled)
    .view()
    .with_height(UiLength::Px(280.0));
    let compact = EmptyState::new(
        "No recent items",
        "Open a project or import a workspace to see recently used items here.",
    )
    .id("recent")
    .alignment(EmptyAlignment::Leading)
    .compact()
    .view()
    .with_width(UiLength::Px(440.0));
    let tree = WidgetTree::new(
        WidgetNode::column([
            WidgetNode::label("EMPTY STATES  /  LIVE PREVIEW").with_height(UiLength::Px(32.0)),
            WidgetNode::label("Reusable content, media, and actions")
                .with_height(UiLength::Px(40.0)),
            WidgetNode::row([
                search.with_width(UiLength::Px(460.0)),
                files.with_width(UiLength::Px(460.0)),
            ])
            .with_gap(20.0)
            .with_height(UiLength::Px(300.0)),
            WidgetNode::boxed([compact])
                .with_width(UiLength::Px(440.0))
                .with_padding(UiEdges::all(0.0)),
        ])
        .with_padding(UiEdges::all(25.0))
        .with_gap(14.0),
    );
    if let Err(error) = tree.spawn(world, Some(root)) {
        eprintln!("empty state gallery: {error:?}");
    }
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    else {
        eprintln!("empty state gallery: missing primary window");
        return;
    };
    install_ui(world, window);
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI empty states".into(),
                resolution: WindowResolution::new(WIDTH, HEIGHT),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .run();
}
