//! Native 3D Topographic Map in Original, Modern, and Mono presets.

use bbui::prelude::*;
use bbui_eva::{
    EvaPreset, EvaTheme,
    topography::{
        EvaTopoMap, Landform, LayerKind, ProceduralTerrain, TopoInteraction, TopoLayer, TopoMarker,
        TopoReadout, TopoScanPulse, TopoScanPulseStyle, TopoScene, TopoSpike, TopoStyle, TopoTone,
        TopoView, TopoZone, ZoneShape,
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
struct GalleryPulses([Option<TopoScanPulse>; 3]);

#[derive(Resource, Default)]
struct GalleryLayers(Vec<(Entity, Vec<Entity>, Option<bool>)>);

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
    world.init_resource::<GalleryLayers>();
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
            let show_layers = std::env::var("BBUI_EVA_TOPO_VIEW").is_ok_and(|view| view == "stack");
            let mut heatmap = TopoLayer::new("thermal-field", LayerKind::Heatmap);
            heatmap.offset_y = Some(3.0);
            heatmap.relief = 0.15;
            heatmap.scale = 0.9;
            heatmap.density = 64;
            heatmap.opacity = 0.35;
            heatmap.tone = TopoTone::Blue;
            let mut grid = TopoLayer::new("sensor-grid", LayerKind::Grid);
            grid.offset_y = Some(5.0);
            grid.tilt_degrees = 12.0;
            grid.scale = 0.9;
            grid.opacity = 0.32;
            scene
                .set_layers(world, &surface, &style, &[heatmap, grid])
                .expect("layer");
            let layers = scene.layer_entities().to_vec();
            for &layer in &layers {
                world.entity_mut(layer).insert(if show_layers {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                });
            }
            world
                .resource_mut::<GalleryLayers>()
                .0
                .push((scene.camera, layers, Some(show_layers)));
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
    if let Ok(name) = std::env::var("BBUI_EVA_TOPO_VIEW") {
        let view = match name.as_str() {
            "top" => Some(TopoView::Top),
            "low" => Some(TopoView::Low),
            "stack" => Some(TopoView::Stack),
            _ => None,
        };
        if let Some(view) = view {
            let maps: Vec<_> = world
                .query::<(Entity, &EvaTopoMap)>()
                .iter(world)
                .map(|(entity, map)| (entity, map.camera))
                .collect();
            for (entity, camera) in maps {
                if let Some(mut state) = world.get_mut::<TopoInteraction>(entity) {
                    state.set_view(view);
                    let transform = state.transform();
                    if let Some(mut camera) = world.get_mut::<Transform>(camera) {
                        *camera = transform;
                    }
                }
            }
        }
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

fn animate(world: &mut World, frame: usize) {
    let seconds = frame as f32 / 60.0;
    let phase = (frame % 120) as f32 / 119.0;
    let maps: Vec<_> = world
        .query::<(Entity, &EvaTopoMap)>()
        .iter(world)
        .map(|(entity, map)| (entity, map.camera))
        .collect();
    for &(entity, camera) in &maps {
        let yaw = 0.4 + seconds * 4.0_f32.to_radians();
        let transform = if let Some(mut interaction) = world.get_mut::<TopoInteraction>(entity) {
            interaction.yaw = if interaction.view == TopoView::Top {
                0.0
            } else {
                yaw
            };
            interaction.transform()
        } else {
            continue;
        };
        if let Some(mut camera) = world.get_mut::<Transform>(camera) {
            *camera = transform;
        }
    }
    let layer_updates: Vec<_> = {
        let layers = world.resource::<GalleryLayers>();
        layers
            .0
            .iter()
            .filter_map(|(camera, entities, shown)| {
                let view = maps.iter().find(|(_, current)| current == camera)?.0;
                let show = world.get::<TopoInteraction>(view)?.view == TopoView::Stack;
                (*shown != Some(show)).then(|| (*camera, entities.clone(), show))
            })
            .collect()
    };
    for (camera, entities, show) in layer_updates {
        for entity in entities {
            world.entity_mut(entity).insert(if show {
                Visibility::Visible
            } else {
                Visibility::Hidden
            });
        }
        if let Some((_, _, last)) = world
            .resource_mut::<GalleryLayers>()
            .0
            .iter_mut()
            .find(|(current, _, _)| *current == camera)
        {
            *last = Some(show);
        }
    }
    let pulses = world.resource::<GalleryPulses>().0;
    for pulse in pulses.into_iter().flatten() {
        let _ = pulse.set_phase(world, phase);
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

#[cfg(test)]
#[test]
#[ignore = "requires a Vulkan render adapter"]
fn terrain_scan_shader_renders_surface() {
    let (mut app, target) = capture::new_app(ThemeKind::Dark);
    for _ in 0..10 {
        app.update();
    }
    animate(app.world_mut(), 60);
    app.update();
    app.update();
    let pixels = capture::read_frame(&mut app, &target, 997);
    let stride = ((WIDTH as usize * 4).div_ceil(256)) * 256;
    let mut green = 0usize;
    for y in 430..460 {
        for x in 130..280 {
            green += pixels[y * stride + x * 4 + 1] as usize;
        }
    }
    let mean = green / ((460 - 430) * (280 - 130));
    assert!(
        mean > 100,
        "terrain shader missing; green region mean was {mean}"
    );
    let pulse = app.world().resource::<GalleryPulses>().0[0].expect("original scan pulse");
    let mut bright_regions = Vec::new();
    for (index, phase) in [40.0 / 119.0, 100.0 / 119.0].into_iter().enumerate() {
        pulse
            .set_phase(app.world_mut(), phase)
            .expect("valid phase");
        app.update();
        app.update();
        let pixels = capture::read_frame(&mut app, &target, 998 + index);
        let bright_count = |x0: usize, x1: usize, y0: usize, y1: usize| {
            (y0..y1)
                .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    let offset = y * stride + x * 4;
                    pixels[offset] > 165 && pixels[offset + 1] > 210 && pixels[offset + 2] > 130
                })
                .count()
        };
        bright_regions.push((
            bright_count(320, 380, 365, 415),
            bright_count(230, 380, 520, 610),
        ));
    }
    assert!(
        bright_regions[0].0 > bright_regions[1].0 + 150
            && bright_regions[1].1 > bright_regions[0].1 + 300,
        "scan must light the peak before the basin: {bright_regions:?}"
    );
}
