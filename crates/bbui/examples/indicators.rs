//! Run with `cargo run -p bbui --example indicators`.

use bbui::prelude::*;
use bbui_layout::{Rect, UiEdges};
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::Rgba;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

#[cfg(test)]
#[path = "indicators/capture.rs"]
mod capture;

const WIDTH: u32 = 850;
const HEIGHT: u32 = 360;

fn install_gallery(world: &mut World) {
    let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    else {
        return;
    };
    let theme = world.resource::<Theme>().clone();
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(32.0),
                gap: 14.0,
                ..UiLayoutNode::default()
            },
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
                color: theme.background,
            }),
        ))
        .id();

    let row = |title: &str, children: Vec<WidgetNode>| {
        WidgetNode::row(
            std::iter::once(WidgetNode::label(title).with_width(UiLength::Px(150.0)))
                .chain(children),
        )
        .with_gap(10.0)
        .with_height(UiLength::Px(34.0))
    };
    let tree = WidgetTree::new(
        WidgetNode::column([
            WidgetNode::label("Tags, badges, and keyboard hints").with_height(UiLength::Px(38.0)),
            WidgetNode::label("Small indicators use the current theme and can take custom colors."),
            row(
                "Filled tags",
                vec![
                    WidgetNode::tag(Tag::new("Draft")),
                    WidgetNode::tag(Tag::new("Active").tone(IndicatorTone::Success)),
                    WidgetNode::tag(Tag::new("Warning").tone(IndicatorTone::Warning)),
                    WidgetNode::tag(Tag::new("Error").tone(IndicatorTone::Error)),
                ],
            ),
            row(
                "Outline tags",
                vec![
                    WidgetNode::tag(Tag::new("Review").tone(IndicatorTone::Accent).outline()),
                    WidgetNode::tag(Tag::new("Synced").tone(IndicatorTone::Success).outline()),
                    WidgetNode::tag(
                        Tag::new("Custom")
                            .color(Rgba(0.68, 0.42, 0.95, 1.0))
                            .outline(),
                    ),
                ],
            ),
            row(
                "Badges",
                vec![
                    WidgetNode::badge(Badge::dot().tone(IndicatorTone::Success)),
                    WidgetNode::badge(Badge::count(3)),
                    WidgetNode::badge(Badge::count(128)),
                    WidgetNode::badge(Badge::icon("!").tone(IndicatorTone::Warning)),
                ],
            ),
            row(
                "Shortcut hints",
                vec![
                    WidgetNode::keyboard_hint(KeyboardHint::new("Mod+K")),
                    WidgetNode::keyboard_hint(KeyboardHint::new("Mod+Shift+P")),
                    WidgetNode::keyboard_hint(KeyboardHint::new("Esc")),
                ],
            ),
            WidgetNode::label(
                "Compose these beside controls or in overlays; none take keyboard focus.",
            ),
        ])
        .with_gap(12.0),
    );
    if let Err(error) = tree.spawn(world, Some(root)) {
        eprintln!("indicator gallery: {error:?}");
    }
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    install_gallery(world);
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI indicators".into(),
                resolution: WindowResolution::new(WIDTH, HEIGHT),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .run();
}
