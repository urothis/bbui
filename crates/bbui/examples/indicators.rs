//! Run with `cargo run -p bbui --example indicators`.

use bbui::prelude::*;
use bbui::widgets::{
    UiBorderEffect, UiEdgeGlow, UiVisualEffects, border_phase_binding, edge_glow_phase_binding,
};
use bbui_layout::{Rect, UiEdges};
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::Rgba;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};
use std::time::Duration;

#[cfg(test)]
#[path = "indicators/capture.rs"]
mod capture;

const WIDTH: u32 = 850;
const HEIGHT: u32 = 460;
const GRADIENT: [Rgba; 4] = [
    Rgba(0.28, 0.68, 1.0, 1.0),
    Rgba(0.66, 0.42, 1.0, 1.0),
    Rgba(1.0, 0.37, 0.7, 1.0),
    Rgba(0.27, 0.91, 0.88, 1.0),
];

fn animated_effects(radius: f32) -> UiVisualEffects {
    UiVisualEffects::default()
        .with_border(UiBorderEffect::gradient(GRADIENT, 2.0, radius))
        .with_edge_glow(UiEdgeGlow::gradient(
            GRADIENT.map(|color| color.with_alpha(0.18)),
            5.0,
            0.0,
        ))
}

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
            row(
                "Animated effects",
                vec![
                    WidgetNode::tag(Tag::new("Gradient"))
                        .with_key("animated-tag")
                        .with_visual_effects(animated_effects(4.0)),
                    WidgetNode::badge(Badge::count(8))
                        .with_key("animated-badge")
                        .with_visual_effects(animated_effects(9.0)),
                    WidgetNode::keyboard_hint(KeyboardHint::new("Mod+K"))
                        .with_key("animated-hint")
                        .with_visual_effects(animated_effects(5.0)),
                ],
            ),
            row(
                "Animated fills",
                vec![
                    WidgetNode::tag(Tag::new("Gradient fill").with_fill_gradient(GRADIENT))
                        .with_key("fill-tag")
                        .with_visual_effects(animated_effects(4.0)),
                    WidgetNode::badge(Badge::count(8).with_fill_gradient(GRADIENT))
                        .with_key("fill-badge")
                        .with_visual_effects(animated_effects(9.0)),
                    WidgetNode::keyboard_hint(
                        KeyboardHint::new("Mod+K").with_fill_gradient(GRADIENT),
                    )
                    .with_key("fill-hint")
                    .with_visual_effects(animated_effects(5.0)),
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
        return;
    }
    for key in [
        "animated-tag",
        "animated-badge",
        "animated-hint",
        "fill-tag",
        "fill-badge",
        "fill-hint",
    ] {
        let entity = world.iter_entities().find_map(|entry| {
            entry
                .get::<UiKey>()
                .is_some_and(|value| value.0 == key)
                .then_some(entry.id())
        });
        let Some(entity) = entity else { continue };
        let Ok(frames) = KeyframeTrack::new([
            Keyframe::at(Duration::ZERO, 0.0),
            Keyframe::at(Duration::from_secs(2), 1.0),
        ]) else {
            continue;
        };
        let mut clip = MotionClip::new()
            .track(border_phase_binding(), frames.clone())
            .track(edge_glow_phase_binding(), frames.clone());
        if key.starts_with("fill-") {
            clip = clip.track(indicator_fill_phase_binding(), frames);
        }
        let mut player = world.resource_mut::<MotionPlayer>();
        if let Some(handle) = player.play(entity, clip, MotionPriority::Explicit) {
            player.set_repeats(handle, None);
        }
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
