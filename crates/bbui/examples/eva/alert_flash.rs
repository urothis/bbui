//! Alert Flash variants across the Eva presets.

use bbui::prelude::*;
use bbui_core::UiKey;
use bbui_eva::{
    EvaPreset, EvaTheme, EvaVisuals,
    overlays::{
        AlertFlashAlign, AlertFlashHandle, AlertFlashOptions, AlertFlashVariant, alert_flash_source,
    },
};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};
use std::time::Duration;

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 900.0;
const CENTER_KEY: &str = "flash:card:Modern:Danger";

#[derive(Resource, Default)]
struct GalleryMotion(Vec<(AlertFlashVariant, AlertFlashAlign, AlertFlashHandle)>);
#[cfg(test)]
const CAPTURE_PREFIX: &str = "alert-flash-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

fn label(text: &str, color: Rgba, size: f32) -> WidgetNode {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    WidgetNode::label(text).with_style(style)
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let surface = if kind == ThemeKind::Dark {
        Rgba(0.035, 0.04, 0.04, 1.0)
    } else {
        Rgba(0.88, 0.88, 0.85, 1.0)
    };
    let text = if kind == ThemeKind::Dark {
        Rgba(0.94, 0.93, 0.86, 1.0)
    } else {
        Rgba(0.12, 0.14, 0.12, 1.0)
    };
    let root = world
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, WIDTH, HEIGHT), 1.0),
            UiPaint(Primitive::RoundedRect {
                rect: ClipRect {
                    x: 0.0,
                    y: 0.0,
                    width: WIDTH,
                    height: HEIGHT,
                },
                radius: 0.0,
                color: surface,
            }),
        ))
        .id();
    let columns = [
        (EvaPreset::Original, "ORIGINAL"),
        (EvaPreset::Modern, "MODERN"),
        (EvaPreset::Mono, "MONO"),
    ];
    let variants = [
        (AlertFlashVariant::Emergency, "EMERGENCY"),
        (AlertFlashVariant::Danger, "DANGER"),
        (AlertFlashVariant::Alert, "ALERT"),
    ];
    let content = WidgetNode::column(columns.into_iter().map(|(preset, name)| {
        let theme = EvaTheme::new(preset, kind);
        WidgetNode::column([
            label(
                if preset == EvaPreset::Modern {
                    "MODERN / CENTER DANGER"
                } else {
                    name
                },
                text,
                20.0,
            )
            .with_height(UiLength::Px(28.0)),
            WidgetNode::row(variants.into_iter().map(|(variant, _)| {
                let mut options = AlertFlashOptions::new(variant, [390.0, 240.0]);
                options.contained = true;
                let key = format!("flash:card:{preset:?}:{variant:?}");
                if key == CENTER_KEY {
                    options.align = AlertFlashAlign::Center;
                }
                alert_flash_source(&theme, &options, &EvaVisuals::default()).with_key(key)
            }))
            .with_gap(8.0)
            .with_height(UiLength::Px(240.0)),
        ])
        .with_gap(4.0)
        .with_height(UiLength::Px(272.0))
    }))
    .with_gap(12.0)
    .with_padding(UiEdges::all(16.0));
    if let Err(error) = WidgetTree::new(content).spawn(world, Some(root)) {
        eprintln!("alert flash gallery setup: {error:?}");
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

fn advance_gallery(world: &mut World, elapsed: Duration) {
    let mut motion = world.remove_resource::<GalleryMotion>().unwrap_or_else(|| {
        let targets: Vec<_> = world
            .iter_entities()
            .filter_map(|entry| {
                let key = entry.get::<UiKey>()?.0.as_str();
                let variant = if key.ends_with(":Emergency") {
                    AlertFlashVariant::Emergency
                } else if key.ends_with(":Danger") {
                    AlertFlashVariant::Danger
                } else if key.ends_with(":Alert") {
                    AlertFlashVariant::Alert
                } else {
                    return None;
                };
                key.starts_with("flash:card:").then_some((
                    entry.id(),
                    variant,
                    if key == CENTER_KEY {
                        AlertFlashAlign::Center
                    } else {
                        AlertFlashAlign::Marquee
                    },
                ))
            })
            .collect();
        GalleryMotion(
            targets
                .into_iter()
                .map(|(entity, variant, align)| {
                    (variant, align, AlertFlashHandle::bind(world, entity))
                })
                .collect(),
        )
    });
    for (variant, align, handle) in &mut motion.0 {
        let mut options = AlertFlashOptions::new(*variant, [390.0, 240.0]);
        options.contained = true;
        options.align = *align;
        options.elapsed = elapsed;
        handle.advance(world, &options);
    }
    world.insert_resource(motion);
}

fn animate_live(world: &mut World) {
    if let Some(elapsed) = world.get_resource::<Time>().map(Time::elapsed) {
        advance_gallery(world, elapsed);
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Eva Alert Flash Gallery".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_plugins(bbui_eva::EvaPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, animate_live)
        .run();
}

#[cfg(test)]
fn animate(world: &mut World, frame: usize) {
    advance_gallery(world, Duration::from_secs_f64(frame as f64 / 60.0));
}

#[cfg(test)]
#[path = "capture.rs"]
mod capture;

#[cfg(test)]
#[test]
#[ignore = "diagnoses retained marquee translation on the GPU gallery"]
fn validate_marquee_translation() {
    use bbui_layout::UiLayoutResult;
    let (mut app, _) = capture::new_app(ThemeKind::Dark);
    for _ in 0..10 {
        app.update();
    }
    let Some(track) = capture::keyed(app.world(), "flash:track") else {
        assert!(false, "missing marquee track");
        return;
    };
    let before = app
        .world()
        .get::<UiLayoutResult>(track)
        .map(|result| result.rect.x);
    animate(app.world_mut(), 72);
    app.update();
    let after = app
        .world()
        .get::<UiLayoutResult>(track)
        .map(|result| result.rect.x);
    let translation_after = app
        .world()
        .get::<UiLayoutNode>(track)
        .map(|node| node.translation[0]);
    assert!(translation_after.is_some_and(|x| x.abs() > 1.0));
    assert!(matches!((before, after), (Some(a), Some(b)) if (a - b).abs() > 1.0));
}
