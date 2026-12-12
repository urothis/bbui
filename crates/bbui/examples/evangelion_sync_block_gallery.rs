//! One host snapshot feeds the composed dashboard and two compact variants.

use std::sync::Arc;

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone,
    signals::{EvangelionSyncBlock, SyncChannel, SyncModel},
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
const CAPTURE_PREFIX: &str = "evangelion-sync-block-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

#[cfg(test)]
#[derive(Resource)]
struct GalleryRoot(Entity);

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

#[expect(clippy::expect_used, reason = "fixed gallery snapshots must validate")]
fn snapshot(phase: f32) -> Arc<SyncModel> {
    let channels = (0..6)
        .map(|index| {
            let shift = index as f32 * 0.4;
            let offset = 35.0 * (phase + shift).sin();
            let history = (0..32)
                .map(|sample| 35.0 * (phase + shift - (31 - sample) as f32 * 0.07).sin())
                .collect();
            let mut channel = SyncChannel::new(
                format!("link-{index}"),
                format!("LINK {:02}", index + 1),
                offset,
                history,
                match index % 3 {
                    0 => EvangelionTone::Live,
                    1 => EvangelionTone::Nominal,
                    _ => EvangelionTone::Secondary,
                },
            );
            channel.frequency_hz = Some(1.0 + index as f32 * 0.015);
            channel.amplitude = 1.0 - index as f32 * 0.04;
            channel
        })
        .collect();
    Arc::new(SyncModel::new(channels, 30.0, 90.0, 1.0, 12.0).expect("valid sync snapshot"))
}

#[expect(clippy::expect_used, reason = "fixed gallery blocks must validate")]
fn gallery(kind: ThemeKind, phase: f32) -> WidgetNode {
    let model = snapshot(phase);
    let original = EvangelionTheme::new(EvangelionPreset::Original, kind);
    let modern = EvangelionTheme::new(EvangelionPreset::Modern, kind);
    let mono = EvangelionTheme::new(EvangelionPreset::Mono, kind);
    let mut full =
        EvangelionSyncBlock::new(original.clone(), Arc::clone(&model)).expect("valid block");
    full.source = Some("KESTREL-04 · PHASE MONITOR".into());
    let mut compact_modern =
        EvangelionSyncBlock::new(modern.clone(), Arc::clone(&model)).expect("valid block");
    compact_modern.title = Some("MODERN · MINIMAL".into());
    compact_modern.show_readouts = false;
    compact_modern.show_plot = false;
    compact_modern.show_scope = false;
    let mut compact_mono = EvangelionSyncBlock::new(mono.clone(), model).expect("valid block");
    compact_mono.title = Some("MONO · MINIMAL".into());
    compact_mono.show_readouts = false;
    compact_mono.show_plot = false;
    compact_mono.show_scope = false;
    let heading = if kind == ThemeKind::Dark {
        Rgba(0.94, 0.93, 0.86, 1.0)
    } else {
        Rgba(0.12, 0.14, 0.12, 1.0)
    };
    WidgetNode::column([
        WidgetNode::label("EVANGELION  /  SYNC BLOCK")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(45.0)),
        WidgetNode::label("One host snapshot / full dashboard / two compact variants")
            .with_style(text_style(heading, 14.0))
            .with_height(UiLength::Px(29.0)),
        WidgetNode::row([
            full.view()
                .expect("valid full view")
                .with_key("full")
                .with_width(UiLength::Px(830.0)),
            WidgetNode::column([
                compact_modern
                    .view()
                    .expect("valid compact view")
                    .with_key("modern"),
                compact_mono
                    .view()
                    .expect("valid compact view")
                    .with_key("mono"),
            ])
            .with_width(UiLength::Px(390.0))
            .with_gap(18.0),
        ])
        .with_gap(18.0)
        .with_height(UiLength::Px(980.0)),
    ])
    .with_gap(10.0)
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
    if let Ok(gallery_root) = WidgetTree::new(gallery(kind, 0.0)).spawn(world, Some(root)) {
        #[cfg(not(test))]
        let _ = gallery_root;
        #[cfg(test)]
        world.insert_resource(GalleryRoot(gallery_root));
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
                title: "BBUI Evangelion Sync Block Gallery".into(),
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
    let phase = frame as f32 / 120.0 * std::f32::consts::TAU;
    if let Some(root) = world
        .get_resource::<GalleryRoot>()
        .map(|resource| resource.0)
    {
        let _ = WidgetTree::new(gallery(ThemeKind::Dark, phase)).reconcile(world, root);
    }
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
#[allow(dead_code)]
mod capture;
