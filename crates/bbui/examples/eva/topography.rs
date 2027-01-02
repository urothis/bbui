//! Native 3D Topographic Map in Original, Modern, and Mono presets.

use bbui::prelude::*;
use bbui_core::{UiAccessibleName, UiKey, UiVisible};
use bbui_eva::{
    EvaPreset, EvaTheme, EvaVisuals,
    controls::{self, ButtonVariant},
    topography::{
        ElevationGrid, EvaTopoMap, Landform, LayerKind, ProceduralTerrain, TopoCameraMotion,
        TopoInteraction, TopoLayer, TopoLayerLegendItem, TopoMarker, TopoReadout, TopoScanPulse,
        TopoScanPulseStyle, TopoScene, TopoSpike, TopoStyle, TopoTone, TopoView, TopoZone,
        ZoneShape,
    },
};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bbui_widgets::{Button, WidgetEvent, WidgetEventQueue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1320.0;
const HEIGHT: f32 = 720.0;
const KHUMBU_DEM: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/eva/khumbu-terrain-256.u16le"
));
#[cfg(test)]
const CAPTURE_PREFIX: &str = "topography-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

#[derive(Resource, Default)]
struct GalleryState {
    cards: Vec<GalleryCard>,
    header: Option<Entity>,
    expanded: Option<Entity>,
    last_frame: Option<usize>,
    surface: Option<ElevationGrid>,
    procedural_region: bool,
    step_mode: usize,
    overlays: bool,
    coordinates: bool,
}

struct GalleryCard {
    name: &'static str,
    scene: TopoScene,
    style: TopoStyle,
    map: Entity,
    camera: Entity,
    column: Entity,
    subtitle: Entity,
    pulse: TopoScanPulse,
    layers: Vec<Entity>,
    layer_labels: Vec<TopoLayerLegendItem>,
    layers_shown: bool,
    last_view: TopoView,
    last_expanded: bool,
    last_pose: Option<CameraPose>,
    auto_orbit: bool,
}

#[expect(clippy::expect_used, reason = "fixed gallery region must validate")]
fn procedural_surface() -> ElevationGrid {
    ProceduralTerrain {
        seed: 47,
        features: vec![
            Landform::peak(-0.2, -0.15, 0.72, 0.44),
            Landform::peak(0.48, 0.36, 0.48, 0.28),
        ],
        ..Default::default()
    }
    .generate(256)
    .expect("fixed gallery region must validate")
}

fn gallery_distance(view: TopoView, expanded: bool) -> f32 {
    if expanded {
        return view.camera_preset().1;
    }
    // Three 402 px cards need a wider shot than the published single-map
    // preview. Fullscreen returns to the component's source camera preset.
    match view {
        TopoView::Perspective => 13.8,
        TopoView::Top => 22.9,
        TopoView::Low => 18.0,
        TopoView::Stack => 22.9,
    }
}

#[derive(Clone, Copy, PartialEq)]
struct CameraPose {
    yaw: f32,
    pitch: f32,
    distance: f32,
    center: Vec3,
}

impl From<&TopoInteraction> for CameraPose {
    fn from(state: &TopoInteraction) -> Self {
        Self {
            yaw: state.yaw,
            pitch: state.pitch,
            distance: state.distance,
            center: state.center,
        }
    }
}

fn keyed(world: &World, key: &str) -> Option<Entity> {
    world.iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|value| value.0 == key)
            .then_some(entry.id())
    })
}

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut s = UiInlineStyle::default();
    s.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    s.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    s
}

#[expect(
    clippy::expect_used,
    reason = "checked-in deterministic DEM has fixed dimensions"
)]
fn khumbu_surface() -> ElevationGrid {
    let values = KHUMBU_DEM
        .as_chunks::<2>()
        .0
        .iter()
        .map(|sample| f32::from(u16::from_le_bytes([sample[0], sample[1]])))
        .collect();
    ElevationGrid::new(256, 256, values, None).expect("bundled Khumbu DEM must be valid")
}

#[expect(
    clippy::expect_used,
    reason = "fixed gallery data must validate and mount"
)]
fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    world.init_resource::<GalleryState>();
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
    let mut cards = Vec::new();
    let surface = khumbu_surface();
    for (name, preset) in [
        ("ORIGINAL", EvaPreset::Original),
        ("MODERN", EvaPreset::Modern),
        ("MONO", EvaPreset::Mono),
    ]
    .into_iter()
    {
        let theme = EvaTheme::new(preset, kind);
        let mut style = TopoStyle::new(theme.clone());
        if name == "ORIGINAL" && kind == ThemeKind::Dark {
            let effects = std::env::var("BBUI_EVA_TOPO_EFFECTS").unwrap_or_else(|_| "both".into());
            style.cartography.glow = f32::from(effects == "both" || effects == "glow");
            style.cartography.grain = f32::from(effects == "both" || effects == "grain");
        }
        let mut scene = TopoScene::spawn(world, &surface, &style).expect("valid scene");
        let pulse = scene
            .enable_scan_pulse(world, &style, TopoScanPulseStyle::default())
            .expect("valid scan pulse");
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
                        center: [-0.18, 0.18],
                        radius: 0.18,
                    },
                    tone: TopoTone::Blue,
                    color: None,
                    opacity: 0.08,
                    contour_aware: true,
                }],
            )
            .expect("zone");
        let show_layers = std::env::var("BBUI_EVA_TOPO_VIEW").is_ok_and(|view| view == "stack");
        let mut heatmap = TopoLayer::new("thermal-field", LayerKind::Heatmap);
        heatmap.label = Some("THERMAL FIELD".into());
        heatmap.offset_y = Some(3.0);
        heatmap.relief = 0.15;
        heatmap.scale = 0.9;
        heatmap.density = 64;
        heatmap.opacity = 0.35;
        heatmap.tone = match preset {
            EvaPreset::Original => TopoTone::Mint,
            EvaPreset::Modern => TopoTone::Blue,
            EvaPreset::Mono => TopoTone::Amber,
        };
        let mut grid = TopoLayer::new("sensor-grid", LayerKind::Grid);
        grid.label = Some("SENSOR GRID".into());
        grid.offset_y = Some(5.0);
        grid.tilt_degrees = 12.0;
        grid.scale = 0.9;
        grid.opacity = 0.32;
        scene
            .set_layers(world, &surface, &style, &[heatmap, grid])
            .expect("layer");
        let layer_labels = scene.layer_legend_items(&style);
        let layers = scene.layer_entities().to_vec();
        for &layer in &layers {
            world.entity_mut(layer).insert(if show_layers {
                Visibility::Visible
            } else {
                Visibility::Hidden
            });
        }
        let mut map = EvaTopoMap::new(theme.clone(), scene.camera);
        map.title = format!("{name} / KHUMBU");
        map.markers = scene.marker_anchors(&surface, &style);
        map.zone_labels = scene.zone_label_anchors(&surface, &style);
        map.show_labels = std::env::var_os("BBUI_EVA_TOPO_HIDE_LABELS").is_none();
        if show_layers {
            map.layer_labels = layer_labels.clone();
        }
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
        cards.push((name, scene, style, pulse, layers, layer_labels, show_layers));
        columns.push(
            WidgetNode::column([
                WidgetNode::label(name)
                    .with_style(text_style(theme.palette.live, 24.0))
                    .with_height(UiLength::Px(32.0)),
                WidgetNode::label("HIMALAYAS  /  KHUMBU  /  14 KM RADIUS")
                    .with_key(format!("topo-subtitle-{name}"))
                    .with_style(text_style(theme.palette.muted, 11.0))
                    .with_height(UiLength::Px(23.0)),
                map.view()
                    .with_key(format!("topo-{name}"))
                    .with_width(UiLength::Px(402.0))
                    .with_height(UiLength::Px(520.0)),
            ])
            .with_width(UiLength::Px(402.0))
            .with_key(format!("topo-card-{name}"))
            .with_gap(9.0),
        );
    }
    let controls_theme = EvaTheme::new(EvaPreset::Original, kind);
    let control = |key: &str, label: &str| {
        controls::button(
            &controls_theme,
            label,
            ButtonVariant::Secondary,
            &EvaVisuals::default(),
        )
        .with_key(key)
        .with_width(UiLength::Px(144.0))
    };
    let gallery = WidgetNode::column([
        WidgetNode::row([
            WidgetNode::label("EVA  /  TOPOGRAPHIC MAP")
                .with_key("topo-gallery-title")
                .with_style(text_style(
                    if kind == ThemeKind::Dark {
                        Rgba(0.94, 0.89, 0.8, 1.0)
                    } else {
                        Rgba(0.15, 0.15, 0.14, 1.0)
                    },
                    28.0,
                ))
                .with_width(UiLength::Px(580.0))
                .with_height(UiLength::Px(44.0)),
            WidgetNode::row([
                control("topo-region", "REGION KHUMBU"),
                control("topo-step", "STEP AUTO"),
                control("topo-overlays", "OVERLAYS ON"),
                control("topo-coordinates", "COORDS ON"),
            ])
            .with_gap(7.0),
        ])
        .with_key("topo-gallery-header")
        .with_height(UiLength::Px(44.0))
        .with_align_items(UiAlign::Center)
        .with_gap(10.0),
        WidgetNode::row(columns).with_gap(16.0),
    ])
    .with_gap(12.0);
    WidgetTree::new(gallery)
        .spawn(world, Some(root))
        .expect("mount map gallery");
    let header = keyed(world, "topo-gallery-header").expect("gallery header");
    let mounted: Vec<_> = world
        .query::<(Entity, &EvaTopoMap)>()
        .iter(world)
        .map(|(entity, map)| (entity, map.camera))
        .collect();
    let mut state = GalleryState {
        header: Some(header),
        surface: Some(surface),
        overlays: true,
        coordinates: true,
        ..Default::default()
    };
    for (name, scene, style, pulse, layers, layer_labels, layers_shown) in cards {
        let camera = scene.camera;
        let map = mounted
            .iter()
            .find(|(_, owned_camera)| *owned_camera == camera)
            .expect("mounted map")
            .0;
        if let Some(mut interaction) = world.get_mut::<TopoInteraction>(map) {
            interaction.distance = gallery_distance(
                if layers_shown {
                    TopoView::Stack
                } else {
                    TopoView::Perspective
                },
                false,
            );
            let pose = interaction.transform();
            if let Some(mut camera_transform) = world.get_mut::<Transform>(camera) {
                *camera_transform = pose;
            }
        }
        state.cards.push(GalleryCard {
            name,
            scene,
            style,
            map,
            camera,
            column: keyed(world, &format!("topo-card-{name}")).expect("gallery card"),
            subtitle: keyed(world, &format!("topo-subtitle-{name}")).expect("gallery subtitle"),
            pulse,
            layers,
            layer_labels,
            layers_shown,
            last_view: if layers_shown {
                TopoView::Stack
            } else {
                TopoView::Perspective
            },
            last_expanded: false,
            last_pose: None,
            auto_orbit: true,
        });
    }
    *world.resource_mut::<GalleryState>() = state;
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
                    state.distance = gallery_distance(view, false);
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
    let phase = (frame % 120) as f32 / 119.0;
    world.resource_scope(|world, mut gallery: Mut<GalleryState>| {
        let delta_frames = gallery
            .last_frame
            .map_or(0, |last| frame.saturating_sub(last));
        let expanded = gallery.expanded;
        let overlays = gallery.overlays;
        for card in &mut gallery.cards {
            if expanded.is_some_and(|target| target != card.map) {
                continue;
            }
            let easing = world.get::<TopoCameraMotion>(card.map).is_some();
            let (show_layers, transform) = {
                let Some(mut interaction) = world.get_mut::<TopoInteraction>(card.map) else {
                    continue;
                };
                let view = interaction.view;
                let expanded_now = expanded == Some(card.map);
                let framing_changed = view != card.last_view || expanded_now != card.last_expanded;
                if view == card.last_view {
                    if card
                        .last_pose
                        .is_some_and(|pose| pose != CameraPose::from(&*interaction))
                    {
                        card.auto_orbit = false;
                    }
                } else {
                    card.last_view = view;
                    card.auto_orbit = false;
                }
                if framing_changed {
                    interaction.distance = gallery_distance(view, expanded_now);
                    card.last_expanded = expanded_now;
                }
                let transform = if easing {
                    None
                } else if card.auto_orbit && view != TopoView::Top && delta_frames > 0 {
                    interaction.yaw += delta_frames as f32 / 60.0 * 4.0_f32.to_radians();
                    Some(interaction.transform())
                } else if framing_changed {
                    Some(interaction.transform())
                } else {
                    None
                };
                card.last_pose = Some(CameraPose::from(&*interaction));
                (view == TopoView::Stack && overlays, transform)
            };
            if let Some(transform) = transform
                && let Some(mut camera) = world.get_mut::<Transform>(card.camera)
            {
                *camera = transform;
            }
            if show_layers != card.layers_shown {
                for &layer in &card.layers {
                    world.entity_mut(layer).insert(if show_layers {
                        Visibility::Visible
                    } else {
                        Visibility::Hidden
                    });
                }
                if let Some(mut map) = world.get_mut::<EvaTopoMap>(card.map) {
                    map.layer_labels = if show_layers {
                        card.layer_labels.clone()
                    } else {
                        Vec::new()
                    };
                }
                card.layers_shown = show_layers;
            }
            let _ = card.pulse.set_phase(world, phase);
        }
        gallery.last_frame = Some(frame);
    });
}

fn set_control_label(world: &mut World, key: &str, label: &str) {
    if let Some(entity) = keyed(world, key) {
        if let Some(mut button) = world.get_mut::<Button>(entity) {
            button.label = label.into();
        }
        world
            .entity_mut(entity)
            .insert(UiAccessibleName(label.into()));
    }
}

fn handle_demo_controls(world: &mut World) {
    let actions: Vec<_> = world
        .resource::<WidgetEventQueue>()
        .snapshot()
        .into_iter()
        .filter_map(|event| {
            let WidgetEvent::Activated { target } = event else {
                return None;
            };
            world.get::<UiKey>(target).map(|key| key.0.clone())
        })
        .collect();
    for action in actions {
        match action.as_str() {
            "topo-region" => {
                let procedural = !world.resource::<GalleryState>().procedural_region;
                let surface = if procedural {
                    procedural_surface()
                } else {
                    khumbu_surface()
                };
                world.resource_scope(|world, mut gallery: Mut<GalleryState>| {
                    let overlays = gallery.overlays;
                    for card in &mut gallery.cards {
                        if let Err(error) =
                            card.scene.update_elevation(world, &surface, &card.style)
                        {
                            eprintln!("topographic region update failed: {error:?}");
                            return;
                        }
                        card.layers = card.scene.layer_entities().to_vec();
                        let show_layers = overlays && card.last_view == TopoView::Stack;
                        for &layer in &card.layers {
                            world.entity_mut(layer).insert(if show_layers {
                                Visibility::Visible
                            } else {
                                Visibility::Hidden
                            });
                        }
                        card.layers_shown = show_layers;
                        if let Some(mut map) = world.get_mut::<EvaTopoMap>(card.map) {
                            map.title = format!(
                                "{} / {}",
                                card.name,
                                if procedural { "PROCEDURAL" } else { "KHUMBU" }
                            );
                            map.elevation_range = surface.range;
                            map.layer_labels = if show_layers {
                                card.layer_labels.clone()
                            } else {
                                Vec::new()
                            };
                        }
                        if let Some(subtitle) = world.get::<bbui_text::TextDocument>(card.subtitle)
                        {
                            subtitle.set_text(if procedural {
                                "LOCAL MODEL  /  DETERMINISTIC RIDGES"
                            } else {
                                "HIMALAYAS  /  KHUMBU  /  14 KM RADIUS"
                            });
                        }
                    }
                    gallery.surface = Some(surface);
                    gallery.procedural_region = procedural;
                });
                set_control_label(
                    world,
                    "topo-region",
                    if procedural {
                        "REGION MODEL"
                    } else {
                        "REGION KHUMBU"
                    },
                );
            }
            "topo-step" => {
                let next = (world.resource::<GalleryState>().step_mode + 1) % 3;
                world.resource_scope(|world, mut gallery: Mut<GalleryState>| {
                    let gallery = &mut *gallery;
                    let Some(surface) = gallery.surface.as_ref() else {
                        return;
                    };
                    for card in &mut gallery.cards {
                        card.style.elevation_step = match next {
                            1 => Some(50.0),
                            2 => Some(100.0),
                            _ => None,
                        };
                        if let Err(error) = card.scene.update_contours(world, surface, &card.style)
                        {
                            eprintln!("topographic step update failed: {error:?}");
                            return;
                        }
                    }
                    gallery.step_mode = next;
                });
                set_control_label(
                    world,
                    "topo-step",
                    match next {
                        1 => "STEP 50M",
                        2 => "STEP 100M",
                        _ => "STEP AUTO",
                    },
                );
            }
            "topo-overlays" => {
                let visible = !world.resource::<GalleryState>().overlays;
                world.resource_scope(|world, mut gallery: Mut<GalleryState>| {
                    for card in &mut gallery.cards {
                        card.scene.set_markers_visible(world, visible);
                        card.scene.set_zones_visible(world, visible);
                        card.scene.set_spikes_visible(world, visible);
                        let show_layers = visible && card.last_view == TopoView::Stack;
                        for &layer in &card.layers {
                            world.entity_mut(layer).insert(if show_layers {
                                Visibility::Visible
                            } else {
                                Visibility::Hidden
                            });
                        }
                        if let Some(mut map) = world.get_mut::<EvaTopoMap>(card.map) {
                            map.layer_labels = if show_layers {
                                card.layer_labels.clone()
                            } else {
                                Vec::new()
                            };
                        }
                        card.layers_shown = show_layers;
                    }
                    gallery.overlays = visible;
                });
                set_control_label(
                    world,
                    "topo-overlays",
                    if visible {
                        "OVERLAYS ON"
                    } else {
                        "OVERLAYS OFF"
                    },
                );
            }
            "topo-coordinates" => {
                let visible = !world.resource::<GalleryState>().coordinates;
                world.resource_scope(|world, mut gallery: Mut<GalleryState>| {
                    for card in &gallery.cards {
                        if let Some(mut map) = world.get_mut::<EvaTopoMap>(card.map) {
                            map.telemetry = visible;
                        }
                    }
                    gallery.coordinates = visible;
                });
                set_control_label(
                    world,
                    "topo-coordinates",
                    if visible { "COORDS ON" } else { "COORDS OFF" },
                );
            }
            _ => {}
        }
    }
}

fn has_demo_events(queue: Res<WidgetEventQueue>) -> bool {
    !queue.is_empty()
}

fn tick(world: &mut World) {
    let frame = (world.resource::<Time>().elapsed_secs() * 60.0) as usize;
    let visible = world
        .query_filtered::<&Window, With<PrimaryWindow>>()
        .single(world)
        .is_ok_and(|window| window.visible && window.focused);
    let reduced = world
        .get_resource::<bbui_style::UiReducedMotion>()
        .is_some_and(|motion| motion.0);
    if !visible || reduced || world.resource::<GalleryState>().last_frame == Some(frame) {
        world.resource_mut::<GalleryState>().last_frame = Some(frame);
        return;
    }
    animate(world, frame);
}

fn handle_expand(
    mut requests: MessageReader<bbui_eva::topography::TopoFullscreenRequested>,
    keys: Res<ButtonInput<KeyCode>>,
    mut gallery: ResMut<GalleryState>,
    styles: Query<&UiInlineStyle>,
    mut maps: Query<(&mut EvaTopoMap, &mut TopoInteraction)>,
    mut cameras: Query<(&mut Camera, &mut Transform), With<Camera3d>>,
    mut commands: Commands,
) {
    let requested = requests.read().last().map(|request| request.target);
    if requested.is_none() && (!keys.just_pressed(KeyCode::Escape) || gallery.expanded.is_none()) {
        return;
    }
    if requested.is_some_and(|target| !gallery.cards.iter().any(|card| card.map == target)) {
        return;
    }
    gallery.expanded = requested.filter(|target| gallery.expanded != Some(*target));
    let expanded = gallery.expanded;
    if let Some(header) = gallery.header {
        commands
            .entity(header)
            .insert(UiVisible(expanded.is_none()));
    }
    for card in &mut gallery.cards {
        let shown = expanded.is_none_or(|target| target == card.map);
        let expanded_now = expanded == Some(card.map);
        let mut next_pose = None;
        if let Ok((mut map, mut state)) = maps.get_mut(card.map) {
            map.expanded = expanded_now;
            let distance = gallery_distance(state.view, expanded_now);
            if state.distance != distance {
                state.distance = distance;
                next_pose = Some(state.transform());
            }
        }
        commands.entity(card.column).insert(UiVisible(shown));
        commands
            .entity(card.subtitle)
            .insert(UiVisible(expanded.is_none()));
        let mut column_style = styles.get(card.column).cloned().unwrap_or_default();
        column_style.set(
            UiStyleProperty::Width,
            UiStyleValue::Length(UiLength::Px(if expanded.is_some() {
                1264.0
            } else {
                402.0
            })),
        );
        commands.entity(card.column).insert(column_style);
        let mut map_style = styles.get(card.map).cloned().unwrap_or_default();
        map_style.set(
            UiStyleProperty::Width,
            UiStyleValue::Length(UiLength::Px(if expanded.is_some() {
                1264.0
            } else {
                402.0
            })),
        );
        map_style.set(
            UiStyleProperty::Height,
            UiStyleValue::Length(UiLength::Px(if expanded.is_some() { 620.0 } else { 520.0 })),
        );
        commands.entity(card.map).insert(map_style);
        card.last_expanded = expanded_now;
        if let Ok((mut camera, mut transform)) = cameras.get_mut(card.camera) {
            camera.is_active = shown;
            if let Some(pose) = next_pose {
                *transform = pose;
            }
        }
    }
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
        .add_systems(
            Update,
            (handle_expand, tick)
                .chain()
                .after(bbui_core::UiSystems::Widgets),
        )
        .add_systems(
            Update,
            handle_demo_controls
                .run_if(has_demo_events)
                .after(bbui_core::UiSystems::Widgets),
        )
        .run();
}

#[cfg(test)]
#[path = "capture.rs"]
mod capture;

#[cfg(test)]
#[test]
#[ignore = "requires a Vulkan render adapter"]
fn gallery_demo_controls_change_retained_maps() {
    use bbui_eva::topography::{TopoMarkersVisible, TopoSpikesVisible, TopoZonesVisible};

    let (mut app, target) = capture::new_app(ThemeKind::Dark);
    for _ in 0..3 {
        app.update();
    }
    let map = app.world().resource::<GalleryState>().cards[0].map;
    let terrain: Vec<_> = app
        .world()
        .resource::<GalleryState>()
        .cards
        .iter()
        .map(|card| card.scene.mesh.id())
        .collect();
    let activate = |app: &mut App, key: &str| {
        let entity = keyed(app.world(), key).unwrap();
        app.world_mut()
            .resource_mut::<WidgetEventQueue>()
            .0
            .push(WidgetEvent::Activated { target: entity });
        handle_demo_controls(app.world_mut());
    };

    activate(&mut app, "topo-step");
    assert_eq!(app.world().resource::<GalleryState>().step_mode, 1);
    assert!(
        app.world()
            .resource::<GalleryState>()
            .cards
            .iter()
            .zip(&terrain)
            .all(|(card, mesh)| card.style.elevation_step == Some(50.0)
                && card.scene.mesh.id() == *mesh)
    );
    activate(&mut app, "topo-overlays");
    let camera = app.world().resource::<GalleryState>().cards[0].camera;
    assert!(!app.world().get::<TopoMarkersVisible>(camera).unwrap().0);
    assert!(!app.world().get::<TopoZonesVisible>(camera).unwrap().0);
    assert!(!app.world().get::<TopoSpikesVisible>(camera).unwrap().0);
    activate(&mut app, "topo-coordinates");
    assert!(!app.world().get::<EvaTopoMap>(map).unwrap().telemetry);
    activate(&mut app, "topo-region");
    assert!(app.world().resource::<GalleryState>().procedural_region);
    assert!(
        app.world()
            .get::<EvaTopoMap>(map)
            .unwrap()
            .title
            .contains("PROCEDURAL")
    );
    assert_eq!(
        app.world().resource::<GalleryState>().cards[0]
            .scene
            .mesh
            .id(),
        terrain[0]
    );
    for card in &app.world().resource::<GalleryState>().cards {
        assert!(!app.world().get::<TopoSpikesVisible>(card.camera).unwrap().0);
        assert!(
            card.layers.iter().all(|entity| {
                app.world().get::<Visibility>(*entity) == Some(&Visibility::Hidden)
            })
        );
        assert!(
            app.world()
                .get::<EvaTopoMap>(card.map)
                .unwrap()
                .layer_labels
                .is_empty()
        );
    }
    app.update();
    app.update();
    let pixels = capture::read_frame(&mut app, &target, 1003);
    capture::save_png(
        std::path::Path::new("/tmp/eva-topo-controls-after.png"),
        &pixels,
    );
    activate(&mut app, "topo-step");
    activate(&mut app, "topo-step");
    assert_eq!(app.world().resource::<GalleryState>().step_mode, 0);
    activate(&mut app, "topo-region");
    assert!(!app.world().resource::<GalleryState>().procedural_region);
    activate(&mut app, "topo-overlays");
    assert!(app.world().get::<TopoMarkersVisible>(camera).unwrap().0);
    assert!(app.world().get::<TopoZonesVisible>(camera).unwrap().0);
    assert!(app.world().get::<TopoSpikesVisible>(camera).unwrap().0);
    activate(&mut app, "topo-coordinates");
    assert!(app.world().get::<EvaTopoMap>(map).unwrap().telemetry);
}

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
    let pulse = app.world().resource::<GalleryState>().cards[0].pulse;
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
            // The bundled Khumbu grid places a high ridge in the center and
            // a lower basin at the left edge of this fixed gallery view.
            bright_count(150, 280, 350, 465),
            bright_count(29, 115, 490, 570),
        ));
    }
    assert!(
        bright_regions[0].0 > bright_regions[1].0 + 400
            && bright_regions[1].1 > bright_regions[0].1 + 100,
        "scan must light the peak before the basin: {bright_regions:?}"
    );
    let map = app.world().resource::<GalleryState>().cards[0].map;
    let manual_yaw = {
        let mut interaction = app.world_mut().get_mut::<TopoInteraction>(map).unwrap();
        interaction.yaw += 0.4;
        interaction.yaw
    };
    animate(app.world_mut(), 61);
    assert_eq!(
        app.world().get::<TopoInteraction>(map).unwrap().yaw,
        manual_yaw
    );
    assert!(!app.world().resource::<GalleryState>().cards[0].auto_orbit);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs(1),
    ));
    app.update();
    let orbit_map = app.world().resource::<GalleryState>().cards[1].map;
    let paused_yaw = app.world().get::<TopoInteraction>(orbit_map).unwrap().yaw;
    app.world_mut()
        .resource_mut::<bbui_style::UiReducedMotion>()
        .0 = true;
    tick(app.world_mut());
    assert_eq!(
        app.world().get::<TopoInteraction>(orbit_map).unwrap().yaw,
        paused_yaw
    );
    app.world_mut()
        .resource_mut::<bbui_style::UiReducedMotion>()
        .0 = false;
    {
        let world = app.world_mut();
        let mut windows = world.query_filtered::<&mut Window, With<PrimaryWindow>>();
        windows.single_mut(world).unwrap().visible = false;
    }
    app.update();
    tick(app.world_mut());
    assert_eq!(
        app.world().get::<TopoInteraction>(orbit_map).unwrap().yaw,
        paused_yaw
    );
}

#[cfg(test)]
#[test]
#[ignore = "requires a Vulkan render adapter"]
fn gallery_expand_shows_only_selected_map_and_restores_all_cards() {
    use bbui_eva::topography::TopoFullscreenRequested;
    let (mut app, target) = capture::new_app(ThemeKind::Dark);
    app.add_systems(Update, handle_expand.after(bbui_core::UiSystems::Widgets));
    for _ in 0..3 {
        app.update();
    }
    let selected = app.world().resource::<GalleryState>().cards[0].map;
    app.world_mut()
        .resource_mut::<Messages<TopoFullscreenRequested>>()
        .write(TopoFullscreenRequested { target: selected });
    app.update();
    app.update();
    let gallery = app.world().resource::<GalleryState>();
    assert_eq!(gallery.expanded, Some(selected));
    let expanded_state = app.world().get::<TopoInteraction>(selected).unwrap();
    assert_eq!(
        expanded_state.distance,
        expanded_state.view.camera_preset().1
    );
    for card in &gallery.cards {
        let selected_card = card.map == selected;
        assert_eq!(
            app.world().get::<UiVisible>(card.column).unwrap().0,
            selected_card
        );
        assert_eq!(
            app.world().get::<Camera>(card.camera).unwrap().is_active,
            selected_card
        );
    }
    assert_eq!(
        app.world()
            .get::<UiLayoutNode>(selected)
            .unwrap()
            .size
            .width,
        UiLength::Px(1264.0)
    );
    let pixels = capture::read_frame(&mut app, &target, 1001);
    capture::save_png(
        std::path::Path::new("/tmp/eva-topography-expanded.png"),
        &pixels,
    );
    let window = {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<PrimaryWindow>>();
        query.single(world).unwrap()
    };
    app.world_mut()
        .resource_mut::<Messages<bevy::input::keyboard::KeyboardInput>>()
        .write(bevy::input::keyboard::KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: bevy::input::keyboard::Key::Escape,
            state: bevy::input::ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
    app.update();
    app.update();
    assert!(app.world().resource::<GalleryState>().expanded.is_none());
    let restored_state = app.world().get::<TopoInteraction>(selected).unwrap();
    assert_eq!(
        restored_state.distance,
        gallery_distance(restored_state.view, false)
    );
    for card in &app.world().resource::<GalleryState>().cards {
        assert!(app.world().get::<UiVisible>(card.column).unwrap().0);
        assert!(app.world().get::<Camera>(card.camera).unwrap().is_active);
    }
}
