//! Native 3D Topographic Map in Original, Modern, and Mono presets.

use bbui::prelude::*;
use bbui_eva::{
    EvaPreset, EvaTheme,
    topography::{
        EvaTopoMap, Landform, LayerKind, ProceduralTerrain, TopoInteraction, TopoLayer, TopoMarker,
        TopoReadout, TopoScanPulse, TopoScanPulseStyle, TopoScene, TopoSpike, TopoStyle, TopoTone,
        TopoZone, ZoneShape,
    },
};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1320.0;
const HEIGHT: f32 = 720.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "topography-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

#[derive(Resource, Default)]
struct GalleryPulses([Option<Entity>; 3]);

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut s = UiInlineStyle::default();
    s.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    s.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    s
}

#[expect(
    clippy::expect_used,
    reason = "fixed gallery data must validate and mount"
)]
fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    world.init_resource::<GalleryPulses>();
    let background = if kind == ThemeKind::Dark {
        Rgba(0.025, 0.025, 0.03, 1.0)
    } else {
        Rgba(0.88, 0.88, 0.86, 1.0)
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
    let mut columns = Vec::new();
    for (index, (name, preset, seed)) in [
        ("ORIGINAL", EvaPreset::Original, 3),
        ("MODERN", EvaPreset::Modern, 11),
        ("MONO", EvaPreset::Mono, 23),
    ]
    .into_iter()
    .enumerate()
    {
        let theme = EvaTheme::new(preset, kind);
        let surface = ProceduralTerrain {
            seed,
            features: vec![
                Landform::peak(-0.3, -0.2, 1180.0, 0.46),
                Landform::peak(0.6, -0.2, 1460.0, 0.38),
            ],
            ..Default::default()
        }
        .generate(196)
        .expect("valid terrain");
        let style = TopoStyle::new(theme.clone());
        let mut scene = TopoScene::spawn(world, &surface, &style).expect("valid scene");
        let pulse = scene
            .enable_scan_pulse(world, &style, TopoScanPulseStyle::default())
            .expect("valid scan pulse");
        world.resource_mut::<GalleryPulses>().0[index] = Some(pulse);
        let mut marker = TopoMarker::new("peak-a", "PEAK A", -0.3, -0.2);
        marker.tone = TopoTone::Yellow;
        scene
            .set_markers(world, &surface, &style, &[marker])
            .expect("marker");
        scene
            .set_spikes(
                world,
                &surface,
                &style,
                &[TopoSpike {
                    position: [0.6, -0.2],
                    amplitude: 1.1,
                    tone: TopoTone::Red,
                    ..Default::default()
                }],
            )
            .expect("spike");
        scene
            .set_zones(
                world,
                &surface,
                &style,
                &[TopoZone {
                    label: Some("SECTOR N".into()),
                    shape: ZoneShape::Circle {
                        center: [-0.48, 0.4],
                        radius: 0.35,
                    },
                    tone: TopoTone::Blue,
                    color: None,
                    opacity: 0.24,
                    contour_aware: true,
                }],
            )
            .expect("zone");
        if name == "MODERN" {
            let mut layer = TopoLayer::new("sensor-grid", LayerKind::Grid);
            layer.tilt_degrees = 16.0;
            layer.opacity = 0.22;
            scene
                .set_layers(world, &surface, &style, &[layer])
                .expect("layer");
        }
        let mut map = EvaTopoMap::new(theme.clone(), scene.camera);
        map.title = format!("{name} / TERRAIN");
        map.markers = scene.marker_anchors(&surface, &style);
        map.elevation_range = surface.range;
        if name == "ORIGINAL" {
            map.readouts = vec![
                TopoReadout {
                    label: "CORE".into(),
                    value: "81%".into(),
                    progress: Some(0.81),
                    tone: TopoTone::Mint,
                },
                TopoReadout {
                    label: "SIGNAL".into(),
                    value: "LIVE".into(),
                    progress: Some(0.68),
                    tone: TopoTone::Yellow,
                },
            ];
        } else if name == "MODERN" {
            map.elevation_ruler = true;
        } else {
            map.footer = Some("SECTOR 09 / SURVEY ACTIVE".into());
        }
        map.frame = true;
        map.telemetry = true;
        columns.push(
            WidgetNode::column([
                WidgetNode::label(name)
                    .with_style(text_style(theme.palette.live, 24.0))
                    .with_height(UiLength::Px(32.0)),
                WidgetNode::label("PROCEDURAL  /  SLOW ORBIT  /  CONTOUR SCAN")
                    .with_style(text_style(theme.palette.muted, 11.0))
                    .with_height(UiLength::Px(23.0)),
                map.view()
                    .with_key(format!("topo-{name}"))
                    .with_width(UiLength::Px(402.0))
                    .with_height(UiLength::Px(520.0)),
            ])
            .with_width(UiLength::Px(402.0))
            .with_gap(9.0),
        );
    }
    let gallery = WidgetNode::column([
        WidgetNode::label("EVA  /  TOPOGRAPHIC MAP")
            .with_style(text_style(
                if kind == ThemeKind::Dark {
                    Rgba(0.94, 0.89, 0.8, 1.0)
                } else {
                    Rgba(0.15, 0.15, 0.14, 1.0)
                },
                28.0,
            ))
            .with_height(UiLength::Px(44.0)),
        WidgetNode::row(columns).with_gap(16.0),
    ])
    .with_gap(12.0);
    WidgetTree::new(gallery)
        .spawn(world, Some(root))
        .expect("mount map gallery");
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

fn animate(world: &mut World, frame: usize) {
    let seconds = frame as f32 / 60.0;
    let phase = (frame % 120) as f32 / 119.0;
    let maps: Vec<_> = world
        .query::<(Entity, &EvaTopoMap)>()
        .iter(world)
        .map(|(entity, map)| (entity, map.camera))
        .collect();
    for (entity, camera) in maps {
        let yaw = 0.4 + seconds * 4.0_f32.to_radians();
        let transform = if let Some(mut interaction) = world.get_mut::<TopoInteraction>(entity) {
            interaction.yaw = yaw;
            interaction.transform()
        } else {
            continue;
        };
        if let Some(mut camera) = world.get_mut::<Transform>(camera) {
            *camera = transform;
        }
    }
    let pulses = world.resource::<GalleryPulses>().0;
    for pulse in pulses.into_iter().flatten() {
        let _ = TopoScanPulse::set_phase(world, pulse, phase);
    }
}

fn tick(world: &mut World) {
    let frame = (world.resource::<Time>().elapsed_secs() * 60.0) as usize;
    animate(world, frame);
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Eva Topographic Map Gallery".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_plugins(bbui_eva::EvaPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, tick)
        .run();
}

#[cfg(test)]
#[path = "capture.rs"]
mod capture;
