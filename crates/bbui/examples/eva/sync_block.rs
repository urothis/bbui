//! One host snapshot feeds the composed dashboard and two compact variants.

use std::sync::Arc;

use bbui::prelude::*;
#[cfg(test)]
use bbui_eva::signals::scenario::SyncScenario;
#[cfg(test)]
use bbui_eva::signals::{EvaSyncView, SyncViewKind};
use bbui_eva::{
    EvaPreset, EvaTheme,
    signals::{
        EvaSyncBlock, SyncModel,
        scenario::{SyncAlertLevel, SyncScenarioSampler, sync_preset},
    },
};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1320.0;
const HEIGHT: f32 = 1120.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "sync-block-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

#[cfg(test)]
#[derive(Resource)]
struct GalleryRoot {
    root: Entity,
    signal_views: [Entity; 5],
    sampler: SyncScenarioSampler,
}

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

#[expect(
    clippy::expect_used,
    reason = "fixed source gallery preset must validate"
)]
fn scenario_sampler() -> SyncScenarioSampler {
    let preset = sync_preset(SyncAlertLevel::Critical);
    SyncScenarioSampler::new(
        preset.channels,
        preset.scenario,
        0.0,
        preset.threshold_degrees,
        90.0,
        1.0,
        12.0,
    )
    .expect("valid source gallery scenario")
}

#[expect(clippy::expect_used, reason = "fixed gallery blocks must validate")]
fn gallery(kind: ThemeKind, model: Arc<SyncModel>) -> WidgetNode {
    let original = EvaTheme::new(EvaPreset::Original, kind);
    let modern = EvaTheme::new(EvaPreset::Modern, kind);
    let mono = EvaTheme::new(EvaPreset::Mono, kind);
    let mut full = EvaSyncBlock::new(original.clone(), Arc::clone(&model)).expect("valid block");
    full.source = Some("KESTREL-04 · PHASE MONITOR".into());
    let mut compact_modern =
        EvaSyncBlock::new(modern.clone(), Arc::clone(&model)).expect("valid block");
    compact_modern.title = Some("MODERN · MINIMAL".into());
    compact_modern.show_readouts = false;
    compact_modern.show_plot = false;
    compact_modern.show_scope = false;
    let mut compact_mono = EvaSyncBlock::new(mono.clone(), model).expect("valid block");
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
        WidgetNode::label("EVA  /  SYNC BLOCK")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(45.0)),
        WidgetNode::label("Host-clocked source scenario / full dashboard / two compact variants")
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
        .with_align_items(bbui_layout::UiAlign::Start)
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
    let mut sampler = scenario_sampler();
    let model = Arc::new(sampler.sample(0.0).clone());
    if let Ok(gallery_root) = WidgetTree::new(gallery(kind, model)).spawn(world, Some(root)) {
        #[cfg(not(test))]
        let _ = gallery_root;
        #[cfg(test)]
        {
            let signal_views = world
                .query_filtered::<Entity, With<EvaSyncView>>()
                .iter(world)
                .collect::<Vec<_>>()
                .try_into()
                .expect("five source signal views");
            world.insert_resource(GalleryRoot {
                root: gallery_root,
                signal_views,
                sampler,
            });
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

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Eva Sync Block Gallery".into(),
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
    let time = frame as f64 / 60.0;
    let Some((root, signal_views, model)) =
        world.get_resource_mut::<GalleryRoot>().map(|mut state| {
            if frame == 1 {
                state
                    .sampler
                    .set_scenario(SyncScenario::Lost, time, 0.9, false)
                    .expect("valid source transition");
            } else if frame == 61 {
                state
                    .sampler
                    .set_scenario(SyncScenario::Drifting, time, 0.9, false)
                    .expect("valid source return");
            }
            (
                state.root,
                state.signal_views,
                Arc::new(state.sampler.sample(time).clone()),
            )
        })
    else {
        return;
    };
    if frame.is_multiple_of(8) {
        // The source publishes text readings at about 8 Hz; only the retained
        // signal parts need the 60 Hz visual snapshot.
        let _ = WidgetTree::new(gallery(ThemeKind::Dark, model)).reconcile(world, root);
    } else {
        for entity in signal_views {
            if let Some(mut view) = world.get_mut::<EvaSyncView>(entity) {
                if view.kind == SyncViewKind::OffsetStrips && frame % 3 != 0 {
                    continue;
                }
                view.model = Arc::clone(&model);
            }
        }
    }
}

#[cfg(test)]
#[path = "capture.rs"]
#[allow(dead_code)]
mod capture;

#[cfg(test)]
#[test]
#[ignore = "requires a Vulkan render adapter and refreshes narrow Sync stills"]
fn narrow_readouts_use_two_columns_on_first_resized_layout() {
    for (kind, suffix) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
        let (mut app, target) = capture::new_app(kind);
        app.update();
        let full = capture::keyed(app.world(), "full").expect("full Sync Block");
        app.world_mut()
            .get_mut::<UiInlineStyle>(full)
            .expect("full block width style")
            .set(
                UiStyleProperty::Width,
                UiStyleValue::Length(UiLength::Px(680.0)),
            );
        app.update();
        let first = capture::keyed(app.world(), "sync-readout-0").expect("first readout");
        let third = capture::keyed(app.world(), "sync-readout-2").expect("third readout");
        let first = app
            .world()
            .get::<bbui_layout::UiLayoutResult>(first)
            .unwrap()
            .rect;
        let third = app
            .world()
            .get::<bbui_layout::UiLayoutResult>(third)
            .unwrap()
            .rect;
        assert_eq!(third.x, first.x);
        assert!(third.y >= first.y + first.height);
        let full_rect = app
            .world()
            .get::<bbui_layout::UiLayoutResult>(full)
            .unwrap()
            .rect;
        let strips = app
            .world()
            .get::<bbui_core::UiChildren>(full)
            .expect("full block children")
            .0
            .iter()
            .copied()
            .find(|child| {
                app.world()
                    .get::<bbui_core::UiKey>(*child)
                    .is_some_and(|key| key.0 == "sync-strips")
            })
            .expect("full block offset strips");
        let strips_rect = app
            .world()
            .get::<bbui_layout::UiLayoutResult>(strips)
            .unwrap()
            .rect;
        assert!(
            full_rect.y + full_rect.height >= strips_rect.y + strips_rect.height,
            "{suffix}: full {full_rect:?}, strips {strips_rect:?}"
        );
        let pixels = capture::read_frame(&mut app, &target, 701);
        capture::save_png(
            &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
                "../../docs/visuals/eva/examples/sync-block-narrow-{suffix}.png"
            )),
            &pixels,
        );
        let stride = (WIDTH as usize * 4).div_ceil(256) * 256;
        let pixel_at = |x: isize, y: isize| {
            let offset = y as usize * stride + x as usize * 4;
            &pixels[offset..offset + 3]
        };
        let has_divider = |x: f32, y: f32, vertical: bool| {
            let x = x.round() as isize;
            let y = y.round() as isize;
            let background = if vertical {
                pixel_at(x - 4, y)
            } else {
                pixel_at(x, y - 4)
            };
            (-2..=2).any(|offset| {
                let pixel = if vertical {
                    pixel_at(x + offset, y)
                } else {
                    pixel_at(x, y + offset)
                };
                pixel
                    .iter()
                    .zip(background)
                    .map(|(ink, base)| ink.abs_diff(*base) as u16)
                    .sum::<u16>()
                    > 25
            })
        };
        assert!(
            has_divider(first.x + first.width, first.y + first.height * 0.5, true),
            "GPU vertical readout divider is missing"
        );
        assert!(
            has_divider(first.x + first.width * 0.5, first.y + first.height, false),
            "GPU horizontal readout divider is missing"
        );
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires Vulkan and refreshes the long-label signal stills"]
fn host_channel_labels_reserve_their_measured_gutter() {
    for (kind, suffix) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
        let (mut app, target) = capture::new_app(kind);
        app.update();
        let mut query = app
            .world_mut()
            .query_filtered::<Entity, With<EvaSyncView>>();
        let entities: Vec<Entity> = query.iter(app.world()).collect();
        for entity in entities {
            let Some(mut view) = app.world_mut().get_mut::<EvaSyncView>(entity) else {
                continue;
            };
            let mut model = (*view.model).clone();
            for (index, channel) in model.channels.iter_mut().enumerate() {
                channel.label = format!("SUPERCONDUCTOR VECTOR {index:02}");
            }
            view.model = Arc::new(model);
        }
        app.update();
        let pixels = capture::read_frame(&mut app, &target, 702);
        capture::save_png_region(
            &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
                "../../docs/visuals/eva/examples/sync-host-labels-{suffix}.png"
            )),
            &pixels,
            WIDTH as u32,
            [28, 122, 830, 714],
        );
    }
}
