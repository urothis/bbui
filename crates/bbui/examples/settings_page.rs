//! A roomy settings surface using reusable BBUI row and switch patterns.
//! Run with `cargo run -p bbui --example settings_page`; press F6 to change theme.

use bbui::prelude::*;
use bbui::widgets::WidgetEvent;
use bbui_layout::{Rect, UiEdges};
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::Rgba;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};
use std::time::Duration;

const WIDTH: f32 = 960.0;
const HEIGHT: f32 = 620.0;
// Match the palette used by the visual_effects gradient border example.
const SWITCH_GRADIENT: [Rgba; 4] = [
    Rgba(0.28, 0.68, 1.0, 1.0),
    Rgba(0.66, 0.42, 1.0, 1.0),
    Rgba(1.0, 0.37, 0.7, 1.0),
    Rgba(0.27, 0.91, 0.88, 1.0),
];

#[cfg(test)]
#[path = "settings_page/capture.rs"]
mod capture;

fn install_ui(world: &mut World) {
    let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    else {
        return;
    };
    let background = world.resource::<Theme>().background;
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(20.0),
                ..default()
            },
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, WIDTH, HEIGHT), 1.0),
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

    let navigation = WidgetNode::boxed([
        WidgetNode::sidebar_heading("SETTINGS"),
        WidgetNode::row([
            WidgetNode::text_field_with_placeholder("Search settings", "")
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Px(30.0)),
        ])
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(30.0))
        .with_padding(UiEdges::horizontal_vertical(1.0, 0.0)),
        WidgetNode::sidebar_heading("WORKSPACE"),
        WidgetNode::sidebar_label("General", false),
        WidgetNode::sidebar_label("Appearance", false),
        WidgetNode::sidebar_label("Panels & Tools", true),
        WidgetNode::sidebar_label("Editor", false),
        WidgetNode::sidebar_label("Keyboard", false),
    ])
    .with_width(UiLength::Px(224.0))
    .with_height(UiLength::Fill(1.0))
    .with_gap(3.0)
    .with_padding(UiEdges::all(14.0));

    let outlined_switch = SwitchVisuals::default()
        .with_track_gradient(SwitchGradient::on(SWITCH_GRADIENT))
        .with_track_outline(SwitchOutline::gradient(
            SwitchGradient::both([ThemeColorToken::Border; 4], SWITCH_GRADIENT),
            2.0,
        ));
    let luminous_switch = SwitchVisuals::default()
        .with_track_outline(SwitchOutline::new(
            SwitchStateColors::on(ThemeColorToken::Focus),
            2.0,
        ))
        .with_track_glow(
            SwitchGlow::new(SwitchStateColors::on(ThemeColorToken::Accent), 10.0, 2.0)
                .with_strength(0.7),
        );
    let content = WidgetNode::column([
        WidgetNode::row([
            WidgetNode::label("Panels & Tools")
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Px(35.0)),
            WidgetNode::button("Switch theme  F6")
                .with_key("theme-switch")
                .with_width(UiLength::Px(145.0))
                .with_height(UiLength::Px(28.0)),
        ])
        .with_gap(12.0)
        .with_height(UiLength::Px(56.0)),
        WidgetNode::settings_section(
            "PROJECT PANEL",
            [
                WidgetNode::settings_row(
                    "Project panel button",
                    "Show the project panel shortcut in the status bar.",
                    WidgetNode::switch("Project panel button", true)
                        .with_switch_visuals(outlined_switch)
                        .with_key("project-panel-button"),
                ),
                WidgetNode::settings_row(
                    "Panel dock",
                    "Choose where the project panel opens.",
                    WidgetNode::dropdown("", ["Left", "Right", "Bottom"], Some(0))
                        .with_key("panel-dock")
                        .with_width(UiLength::Px(170.0))
                        .with_height(UiLength::Px(27.0)),
                ),
                WidgetNode::settings_row(
                    "Default width",
                    "Width of the panel when it first opens.",
                    WidgetNode::stepper("Default width", 320.0, 180.0, 800.0, 10.0)
                        .with_key("panel-width-stepper"),
                ),
            ],
        ),
        WidgetNode::settings_section(
            "EDITOR",
            [
                WidgetNode::settings_row(
                    "Line numbers",
                    "Show line numbers beside the text buffer.",
                    WidgetNode::switch_square("Line numbers", true)
                        .with_switch_visuals(luminous_switch)
                        .with_key("line-numbers"),
                ),
                WidgetNode::settings_row(
                    "Soft wrap",
                    "Wrap long lines at the edge of the editor.",
                    WidgetNode::switch("Soft wrap", false).with_key("soft-wrap"),
                ),
            ],
        ),
    ])
    .with_gap(18.0)
    .with_width(UiLength::Fill(1.0))
    .with_height(UiLength::Fill(1.0));

    let tree = WidgetTree::new(
        WidgetNode::row([navigation, content])
            .with_gap(24.0)
            .with_width(UiLength::Fill(1.0))
            .with_height(UiLength::Fill(1.0)),
    );
    if let Err(error) = tree.spawn(world, Some(root)) {
        eprintln!("settings page setup failed: {error:?}");
        return;
    }
    let gradient_switch = world.iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|key| key.0 == "project-panel-button")
            .then_some(entry.id())
    });
    if let Some(entity) = gradient_switch {
        let _ = start_gradient_motion(world, entity);
    }
}

fn start_gradient_motion(world: &mut World, entity: Entity) -> Option<MotionHandle> {
    let Ok(frames) = KeyframeTrack::new([
        Keyframe::at(Duration::ZERO, 0.0),
        Keyframe::at(Duration::from_secs(2), 1.0),
    ]) else {
        return None;
    };
    let binding = switch_gradient_phase_binding();
    let mut player = world.resource_mut::<MotionPlayer>();
    player.cancel_binding(entity, binding.id());
    let clip = MotionClip::new().track(binding, frames);
    let handle = player.play(entity, clip, MotionPriority::Explicit)?;
    player.set_repeats(handle, None);
    Some(handle)
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    install_ui(world);
}

fn handle_events(world: &mut World) {
    let events = world
        .resource_mut::<bbui::widgets::WidgetEventQueue>()
        .take();
    let mut theme_switch = false;
    for event in events {
        let WidgetEvent::Activated { target } = event else {
            continue;
        };
        if world
            .get::<UiKey>(target)
            .is_some_and(|key| key.0 == "theme-switch")
        {
            theme_switch = true;
        }
    }
    if theme_switch
        || world
            .resource::<ButtonInput<KeyCode>>()
            .just_pressed(KeyCode::F6)
    {
        let next = match world.resource::<Theme>().kind {
            ThemeKind::Dark => ThemeKind::Light,
            ThemeKind::Light => ThemeKind::Dark,
        };
        let theme = Theme::new(next);
        let background = theme.background;
        *world.resource_mut::<Theme>() = theme;
        let mut roots = world.query_filtered::<&mut UiPaint, With<UiLayoutRoot>>();
        for mut paint in roots.iter_mut(world) {
            if let Primitive::RoundedRect { color, .. } = &mut paint.0 {
                *color = background;
            }
        }
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Settings Page".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, handle_events.after(UiSystems::Widgets))
        .run();
}
