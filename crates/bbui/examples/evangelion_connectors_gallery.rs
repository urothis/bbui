//! Source-ordered connector wall, coupling variant, and horizontal scroll previews.

#[cfg(test)]
use bbui::evangelion::connectors::CONNECTORS_SWEEP_MS;
use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme,
    connectors::{
        ConnectorLabels, ConnectorPreset, ConnectorSeating, ConnectorVariant, EvangelionConnectors,
    },
};
use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1320.0;
const HEIGHT: f32 = 1120.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-connectors-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn wall(preset: EvangelionPreset, kind: ThemeKind) -> EvangelionConnectors {
    let theme = EvangelionTheme::new(preset, kind);
    let mut wall = EvangelionConnectors::new(theme);
    match preset {
        EvangelionPreset::Original => {
            wall.seating = ConnectorSeating::preset(ConnectorPreset::Critical);
        }
        EvangelionPreset::Modern => {
            wall.seating = ConnectorSeating::preset(ConnectorPreset::Contact);
            wall.variant = ConnectorVariant::Coupling;
            wall.border_line = false;
            wall.labels = ConnectorLabels::Codes;
        }
        EvangelionPreset::Mono => {
            wall.seating = ConnectorSeating::preset(ConnectorPreset::Berserk);
            wall.traces = false;
            wall.absolute_lines = false;
            wall.labels = ConnectorLabels::None;
        }
    }
    wall
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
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
    let original = wall(EvangelionPreset::Original, kind);
    let modern = wall(EvangelionPreset::Modern, kind);
    let mono = wall(EvangelionPreset::Mono, kind);
    let gallery = WidgetNode::column([
        WidgetNode::label("EVANGELION  /  CONNECTORS")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(42.0)),
        WidgetNode::label("95 source-ordered links / controlled seating / retained GPU curves")
            .with_style(text_style(heading, 14.0))
            .with_height(UiLength::Px(28.0)),
        WidgetNode::label("ORIGINAL   /   CRITICAL   /   SLAB + TRACES")
            .with_style(text_style(original.theme.palette.live, 16.0))
            .with_height(UiLength::Px(26.0)),
        original
            .view()
            .with_key("connectors-original")
            .with_width(UiLength::Px(1060.0))
            .with_height(UiLength::Px(520.0)),
        WidgetNode::row([
            WidgetNode::column([
                WidgetNode::label("MODERN   /   COUPLING + CODES")
                    .with_style(text_style(modern.theme.palette.live, 16.0))
                    .with_height(UiLength::Px(28.0)),
                modern
                    .view()
                    .with_key("connectors-modern")
                    .with_width(UiLength::Px(610.0))
                    .with_height(UiLength::Px(300.0)),
            ])
            .with_width(UiLength::Px(610.0))
            .with_gap(4.0),
            WidgetNode::column([
                WidgetNode::label("MONO   /   BERSERK + NO TEXT")
                    .with_style(text_style(mono.theme.palette.live, 16.0))
                    .with_height(UiLength::Px(28.0)),
                mono.view()
                    .with_key("connectors-mono")
                    .with_width(UiLength::Px(610.0))
                    .with_height(UiLength::Px(300.0)),
            ])
            .with_width(UiLength::Px(610.0))
            .with_gap(4.0),
        ])
        .with_gap(20.0)
        .with_height(UiLength::Px(350.0)),
    ])
    .with_gap(12.0);
    if let Err(error) = WidgetTree::new(gallery).spawn(world, Some(root)) {
        eprintln!("evangelion connectors gallery setup: {error:?}");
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
                title: "BBUI Evangelion Connectors Gallery".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .run();
}

#[cfg(test)]
fn animate(world: &mut World, frame: usize) {
    let progress = (frame as f32 * (1000.0 / 60.0) / CONNECTORS_SWEEP_MS as f32).min(1.0);
    for (key, preset) in [
        ("connectors-original", ConnectorPreset::Critical),
        ("connectors-modern", ConnectorPreset::Contact),
        ("connectors-mono", ConnectorPreset::Berserk),
    ] {
        if let Some(entity) = capture::keyed(world, key)
            && let Some(mut wall) = world.get_mut::<EvangelionConnectors>(entity)
        {
            let target = ConnectorSeating::preset(preset);
            wall.seating = target;
            wall.sweep_front = Some(progress);
        }
    }
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
