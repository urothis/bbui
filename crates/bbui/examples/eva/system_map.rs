//! Triad, cluster, and fleet layouts with host-clocked packets and failure cascade.
use bbui::prelude::*;
#[cfg(test)]
use bbui_eva::system_map::{MapCascade, SYSTEM_MAP_STEP_MS};
use bbui_eva::{
    EvaPreset, EvaTheme,
    system_map::{
        EvaSystemMap, MapAlert, MapLayout, system_map_fleet, system_map_kubernetes,
        system_map_magi, system_map_triad,
    },
};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};
#[cfg(test)]
use std::sync::{Arc, OnceLock};
const WIDTH: f32 = 1320.0;
const HEIGHT: f32 = 1720.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "system-map-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";
fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}
fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let (
        Ok((magi, magi_state)),
        Ok((berserk, berserk_state)),
        Ok((k8s, k8s_state)),
        Ok((fleet, fleet_state)),
    ) = (
        system_map_magi(),
        system_map_triad(MapAlert::Berserk, &[]),
        system_map_kubernetes(&["node-c"]),
        system_map_fleet(&["relay-east"], None),
    )
    else {
        eprintln!("system map gallery fixtures invalid");
        return;
    };
    let mut original = EvaSystemMap::new(
        EvaTheme::new(EvaPreset::Original, kind),
        magi,
        MapLayout::Triad,
        false,
    );
    original.state = magi_state;
    if kind == ThemeKind::Dark {
        original.colors.route_ok = Rgba(0.96, 0.42, 0.04, 1.0);
        original.colors.packet = Rgba(0.96, 0.42, 0.04, 1.0);
        original.colors.approval = Rgba(0.94, 0.68, 0.08, 1.0);
    }
    let mut modern = EvaSystemMap::new(
        EvaTheme::new(EvaPreset::Modern, kind),
        berserk,
        MapLayout::Triad,
        false,
    );
    modern.state = berserk_state;
    let mut mono = EvaSystemMap::new(
        EvaTheme::new(EvaPreset::Mono, kind),
        k8s,
        MapLayout::Clusters,
        false,
    );
    mono.state = k8s_state;
    mono.min_scale = 0.35;
    let mut fleet_map = EvaSystemMap::new(
        EvaTheme::new(EvaPreset::Original, kind),
        fleet,
        MapLayout::Clusters,
        false,
    );
    fleet_map.state = fleet_state;
    fleet_map.min_scale = 0.35;
    let background = if kind == ThemeKind::Dark {
        Rgba(0.035, 0.04, 0.04, 1.0)
    } else {
        Rgba(0.88, 0.88, 0.85, 1.0)
    };
    let heading = if kind == ThemeKind::Dark {
        Rgba(0.94, 0.93, 0.86, 1.0)
    } else {
        Rgba(0.12, 0.14, 0.12, 1.0)
    };
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(28.0),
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
    let gallery = WidgetNode::column([
        WidgetNode::label("EVA  /  SYSTEM MAP")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(42.0)),
        WidgetNode::label(
            "Triad decisions  /  cluster health  /  fleet radio  /  host-owned stepped failure",
        )
        .with_style(text_style(heading, 14.0))
        .with_height(UiLength::Px(28.0)),
        WidgetNode::row([
            WidgetNode::column([
                WidgetNode::label("ORIGINAL   /   MAGI DECISION / EPISODE 13")
                    .with_style(text_style(original.theme().palette.live, 16.0))
                    .with_height(UiLength::Px(28.0)),
                original
                    .view()
                    .with_key("map-magi")
                    .with_width(UiLength::Px(610.0))
                    .with_height(UiLength::Px(380.0)),
            ])
            .with_width(UiLength::Px(610.0))
            .with_gap(4.0),
            WidgetNode::column([
                WidgetNode::label("MODERN   /   TRIAD BERSERK")
                    .with_style(text_style(modern.theme().palette.live, 16.0))
                    .with_height(UiLength::Px(28.0)),
                modern
                    .view()
                    .with_key("map-berserk")
                    .with_width(UiLength::Px(610.0))
                    .with_height(UiLength::Px(380.0)),
            ])
            .with_width(UiLength::Px(610.0))
            .with_gap(4.0),
        ])
        .with_gap(20.0)
        .with_height(UiLength::Px(420.0)),
        WidgetNode::label("MONO   /   KUBERNETES  /  NODE-C LOST")
            .with_style(text_style(mono.theme().palette.live, 16.0))
            .with_height(UiLength::Px(26.0)),
        mono.view()
            .with_key("map-k8s")
            .with_width(UiLength::Px(1264.0))
            .with_height(UiLength::Px(475.0)),
        WidgetNode::label("ORIGINAL   /   FLEET  /  EAST RELAY LOST")
            .with_style(text_style(fleet_map.theme().palette.live, 16.0))
            .with_height(UiLength::Px(26.0)),
        fleet_map
            .view()
            .with_key("map-fleet")
            .with_width(UiLength::Px(1264.0))
            .with_height(UiLength::Px(590.0)),
    ])
    .with_gap(12.0);
    if let Err(error) = WidgetTree::new(gallery).spawn(world, Some(root)) {
        eprintln!("system map gallery setup: {error:?}");
    }
}
fn setup(world: &mut World) {
    world.spawn(Camera2d);
    if let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    {
        install_ui(world, window, ThemeKind::Dark);
    }
}
fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Eva System Map Gallery".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_plugins(bbui_eva::EvaPlugin)
        .add_systems(Startup, setup)
        .run();
}
#[cfg(test)]
fn animate(world: &mut World, frame: usize) {
    static K8S: OnceLock<Option<MapCascade>> = OnceLock::new();
    static FLEET: OnceLock<Option<MapCascade>> = OnceLock::new();
    let progress = frame as f32 / 119.0;
    for key in ["map-magi", "map-berserk", "map-k8s", "map-fleet"] {
        if let Some(entity) = capture::keyed(world, key)
            && let Some(mut map) = world.get_mut::<EvaSystemMap>(entity)
        {
            let cascade = match key {
                "map-k8s" => K8S
                    .get_or_init(|| MapCascade::new(&map.topology, Some("node-c"), 2000, 300).ok()),
                "map-fleet" => FLEET.get_or_init(|| {
                    MapCascade::new(&map.topology, Some("relay-east"), 2000, 300).ok()
                }),
                _ => &None,
            };
            if let Some(cascade) = cascade {
                let elapsed = (progress * cascade.duration_ms() as f32) as u32;
                let previous = (((frame.saturating_sub(1) as f32 / 119.0)
                    * cascade.duration_ms() as f32) as u32)
                    / SYSTEM_MAP_STEP_MS;
                if frame == 0 || elapsed / SYSTEM_MAP_STEP_MS != previous {
                    let selected = map.state.selected;
                    map.state = cascade.snapshot(&map.topology, elapsed);
                    map.state.selected = selected;
                }
            }
            map.state.packet_phase = Some(progress);
            if key == "map-magi" {
                let topology = Arc::clone(&map.topology);
                let _ = map
                    .state
                    .set_intrusion(&topology, "balthasar", 0.45 + progress * 0.5);
            }
        }
    }
}
#[cfg(test)]
#[path = "capture.rs"]
mod capture;
