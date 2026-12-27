//! Episode-guided flat contour analysis, separate from the 3D terrain gallery.

use bbui::prelude::*;
use bbui_eva::{
    EvaPreset, EvaTheme,
    topography::{ElevationGrid, EvaTopoMap, TopoInteraction, TopoScene, TopoStyle, TopoView},
};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 760.0;
const DEM: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/eva/khumbu-terrain-256.u16le"
));
#[cfg(test)]
const CAPTURE_PREFIX: &str = "topography-analysis";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

#[expect(clippy::expect_used, reason = "bundled fixed-size DEM must validate")]
fn surface() -> ElevationGrid {
    let values = DEM
        .as_chunks::<2>()
        .0
        .iter()
        .map(|sample| f32::from(u16::from_le_bytes([sample[0], sample[1]])))
        .collect();
    ElevationGrid::new(256, 256, values, None).expect("valid DEM")
}

#[expect(clippy::expect_used, reason = "fixed gallery scene must validate")]
fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let background = if kind == ThemeKind::Dark {
        Rgba(0.01, 0.01, 0.012, 1.0)
    } else {
        Rgba(0.94, 0.93, 0.89, 1.0)
    };
    let heading = if kind == ThemeKind::Dark {
        Rgba(0.96, 0.9, 0.79, 1.0)
    } else {
        Rgba(0.14, 0.12, 0.10, 1.0)
    };
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(22.0),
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
    let theme = EvaTheme::new(EvaPreset::Original, kind);
    let style = TopoStyle::analysis(theme.clone());
    let scene = TopoScene::spawn(world, &surface(), &style).expect("valid analysis scene");
    let mut map = EvaTopoMap::new(theme, scene.camera);
    map.header = false;
    map.frame = false;
    map.controls = false;
    map.fullscreen = false;
    map.interactive = false;
    map.show_labels = false;
    let gallery = WidgetNode::column([
        WidgetNode::label("EVA  /  CONTOUR ANALYSIS")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(44.0)),
        WidgetNode::label("Episode 13 bridge monitor / dense flat contour presentation")
            .with_style(text_style(heading, 14.0))
            .with_height(UiLength::Px(28.0)),
        map.view()
            .with_key("analysis-map")
            .with_width(UiLength::Px(1234.0))
            .with_height(UiLength::Px(620.0)),
    ])
    .with_gap(10.0);
    WidgetTree::new(gallery)
        .spawn(world, Some(root))
        .expect("analysis gallery");
    let entity = world
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<UiKey>()
                .is_some_and(|key| key.0 == "analysis-map")
                .then_some(entry.id())
        })
        .expect("analysis map");
    let mut state = world
        .get_mut::<TopoInteraction>(entity)
        .expect("map camera state");
    state.set_view(TopoView::Top);
    state.distance = 12.5;
    let transform = state.transform();
    world.entity_mut(scene.camera).insert(transform);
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
                title: "BBUI Eva Contour Analysis".into(),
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
fn animate(_world: &mut World, _frame: usize) {}

#[cfg(test)]
#[path = "capture.rs"]
mod capture;
