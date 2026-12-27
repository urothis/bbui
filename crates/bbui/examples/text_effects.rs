//! Animated gradient fill, letter outline, and light on display labels.
//! Run with `cargo run -p bbui --example text_effects`.

use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bbui_widgets::{UiTextEffects, WidgetNode};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: u32 = 1000;
const HEIGHT: u32 = 680;
const BLUE: Rgba = Rgba(0.28, 0.68, 1.0, 1.0);
const VIOLET: Rgba = Rgba(0.66, 0.42, 1.0, 1.0);
const PINK: Rgba = Rgba(1.0, 0.37, 0.7, 1.0);
const CYAN: Rgba = Rgba(0.27, 0.91, 0.88, 1.0);

fn display(text: &str, width: f32, size: f32, effect: UiTextEffects) -> WidgetNode {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    WidgetNode::wrapped_label(text)
        .with_width(UiLength::Px(width))
        .with_height(UiLength::Px(if width < 350.0 { 90.0 } else { 50.0 }))
        .with_style(style)
        .with_text_effects(effect)
}

fn install_ui(world: &mut World, window: Entity) {
    let background = world.resource::<Theme>().background;
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(42.0),
                ..default()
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
                color: background,
            }),
        ))
        .id();
    let gradient = || UiTextEffects::gradient([BLUE, VIOLET, PINK, CYAN]).with_cycle(2.0);
    let tree = WidgetTree::new(
        WidgetNode::column([
            WidgetNode::label("TEXT EFFECTS / LIVE GPU PREVIEW").with_height(UiLength::Px(30.0)),
            WidgetNode::label(
                "Opt-in display labels · four-color cycle · no per-frame text rebuild",
            )
            .with_height(UiLength::Px(38.0)),
            WidgetNode::label("GRADIENT FILL").with_height(UiLength::Px(24.0)),
            display("Letter-shaped color", 780.0, 32.0, gradient()),
            WidgetNode::label("OUTLINE AND FILL").with_height(UiLength::Px(24.0)),
            display(
                "Contours stay crisp",
                780.0,
                32.0,
                gradient().with_outline(1.0),
            ),
            WidgetNode::label("OUTLINE ONLY / NO FILL").with_height(UiLength::Px(24.0)),
            display(
                "Hollow lettering",
                780.0,
                32.0,
                gradient().with_fill(false).with_outline(1.5),
            ),
            WidgetNode::label("SOFT GLOW").with_height(UiLength::Px(24.0)),
            display(
                "Light follows every glyph",
                780.0,
                32.0,
                gradient().with_glow(6.0, 0.25),
            ),
            WidgetNode::label("WRAPPED LABEL").with_height(UiLength::Px(24.0)),
            display(
                "A continuous gradient across wrapped display text",
                315.0,
                25.0,
                gradient().with_outline(1.0),
            ),
        ])
        .with_gap(12.0),
    );
    if let Err(error) = tree.spawn(world, Some(root)) {
        eprintln!("text effects gallery setup: {error:?}");
    }
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    if let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    {
        install_ui(world, window);
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Text Effects".into(),
                resolution: WindowResolution::new(WIDTH, HEIGHT),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .run();
}

#[cfg(test)]
#[path = "text_effects/capture.rs"]
mod capture;
