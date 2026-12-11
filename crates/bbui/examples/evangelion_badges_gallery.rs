//! The six published Badge treatments across Original, Modern, and Mono.

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    display::{BadgeVariant, badge_variant},
};
use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 650.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-badges-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn column(name: &str, preset: EvangelionPreset, kind: ThemeKind, frame: usize) -> WidgetNode {
    let theme = EvangelionTheme::new(preset, kind);
    let plain = EvangelionVisuals::default();
    let variants = [
        ("DEFAULT", BadgeVariant::Default),
        ("BLUE", BadgeVariant::Blue),
        ("MINT", BadgeVariant::Mint),
        ("EMERGENCY", BadgeVariant::Emergency),
        ("RED PLATE", BadgeVariant::RedPlate),
        ("MONOLITH", BadgeVariant::Monolith),
    ];
    let rows = variants.into_iter().map(|(label, variant)| {
        WidgetNode::row([
            WidgetNode::label(label)
                .with_style(text_style(theme.palette.muted, 12.0))
                .with_width(UiLength::Px(125.0)),
            badge_variant(&theme, "SYNC STATE", variant, &plain),
        ])
        .with_gap(12.0)
        .with_height(UiLength::Px(38.0))
    });
    let colors = vec![
        theme.palette.nominal,
        theme.palette.live,
        theme.palette.danger,
        theme.palette.secondary,
    ];
    let mut animated = badge_variant(
        &theme,
        "HOST-CLOCKED GRADIENT",
        BadgeVariant::Default,
        &EvangelionVisuals {
            gradient: colors.clone(),
            ..Default::default()
        },
    );
    if let Some(effects) = animated.visual_effects.as_mut() {
        effects.border =
            Some(UiBorderEffect::gradient(colors, 2.0, 0.0).with_phase(frame as f32 / 120.0));
    }
    WidgetNode::column([
        WidgetNode::label(name)
            .with_style(text_style(theme.palette.live, 24.0))
            .with_height(UiLength::Px(44.0)),
        WidgetNode::label("PUBLISHED BADGE VARIANTS")
            .with_style(text_style(theme.palette.muted, 11.0))
            .with_height(UiLength::Px(30.0)),
        WidgetNode::column(rows).with_gap(5.0),
        WidgetNode::label("OPTIONAL BBUI GRADIENT BORDER")
            .with_style(text_style(theme.palette.muted, 11.0))
            .with_height(UiLength::Px(30.0)),
        animated
            .with_key(format!("gradient:{name}"))
            .with_width(UiLength::Px(220.0)),
    ])
    .with_gap(8.0)
    .with_width(UiLength::Px(385.0))
}

fn gallery(kind: ThemeKind, frame: usize) -> WidgetNode {
    let heading = if kind == ThemeKind::Dark {
        Rgba(0.94, 0.93, 0.86, 1.0)
    } else {
        Rgba(0.12, 0.14, 0.12, 1.0)
    };
    WidgetNode::column([
        WidgetNode::label("EVANGELION  /  SOURCE BADGES")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(48.0)),
        WidgetNode::label("Six CSS treatments; optional host-clocked GPU border")
            .with_style(text_style(heading, 14.0))
            .with_height(UiLength::Px(30.0)),
        WidgetNode::row([
            column("ORIGINAL", EvangelionPreset::Original, kind, frame),
            column("MODERN", EvangelionPreset::Modern, kind, frame),
            column("MONO", EvangelionPreset::Mono, kind, frame),
        ])
        .with_gap(18.0),
    ])
    .with_key("badges-gallery")
    .with_gap(12.0)
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let background = if kind == ThemeKind::Dark {
        Rgba(0.035, 0.04, 0.04, 1.0)
    } else {
        Rgba(0.88, 0.88, 0.85, 1.0)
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
    if let Err(error) = WidgetTree::new(gallery(kind, 42)).spawn(world, Some(root)) {
        eprintln!("evangelion badge gallery setup: {error:?}");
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
                title: "BBUI Evangelion Badges Gallery".into(),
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
#[expect(clippy::expect_used, reason = "fixed gallery snapshots must reconcile")]
fn animate(world: &mut World, frame: usize) {
    let Some(root) = capture::keyed(world, "badges-gallery") else {
        return;
    };
    WidgetTree::new(gallery(ThemeKind::Dark, frame))
        .reconcile(world, root)
        .expect("reconcile badge snapshot");
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
