//! Deterministic GPU readback for static and 60 Hz gallery evidence.

use super::*;
use bevy::{
    app::PluginGroup,
    camera::RenderTarget,
    image::Image,
    render::{
        RenderApp, RenderPlugin,
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::{TextureFormat, TextureUsages},
        renderer::RenderAdapterInfo,
        settings::{RenderCreation, WgpuSettings},
    },
    ui::IsDefaultUiCamera,
    window::{ExitCondition, WindowPlugin},
    winit::WinitPlugin,
};
use std::{
    collections::HashMap,
    thread,
    time::{Duration, Instant},
};

#[derive(Resource, Default)]
struct Frames(HashMap<usize, Vec<u8>>);

#[allow(clippy::expect_used)]
pub(super) fn read_frame(app: &mut App, target: &Handle<Image>, index: usize) -> Vec<u8> {
    let readback = app
        .world_mut()
        .spawn(Readback::texture(target.clone()))
        .observe(
            move |completed: bevy::ecs::observer::On<ReadbackComplete>,
                  mut frames: ResMut<Frames>| {
                frames.0.insert(index, completed.data.clone());
            },
        )
        .id();
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline && !app.world().resource::<Frames>().0.contains_key(&index) {
        app.update();
        thread::sleep(Duration::from_millis(5));
    }
    let bytes = app
        .world()
        .resource::<Frames>()
        .0
        .get(&index)
        .cloned()
        .expect("eva gallery GPU capture timed out");
    app.world_mut().despawn(readback);
    bytes
}

#[allow(clippy::expect_used)]
pub(super) fn save_png(path: &std::path::Path, padded: &[u8]) {
    save_png_with_size(path, padded, WIDTH as u32, HEIGHT as u32);
}

#[allow(clippy::expect_used)]
pub(super) fn save_png_with_size(path: &std::path::Path, padded: &[u8], width: u32, height: u32) {
    let width = width as usize;
    let height = height as usize;
    let row_stride = (width * 4).div_ceil(256) * 256;
    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        pixels.extend_from_slice(&padded[y * row_stride..y * row_stride + width * 4]);
    }
    image::save_buffer_with_format(
        path,
        &pixels,
        width as u32,
        height as u32,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("save eva gallery capture");
}

#[allow(clippy::expect_used, dead_code)]
pub(super) fn save_png_region(
    path: &std::path::Path,
    padded: &[u8],
    source_width: u32,
    region: [u32; 4],
) {
    let [left, top, width, height] = region;
    let stride = ((source_width as usize * 4).div_ceil(256)) * 256;
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for y in top..top + height {
        let start = y as usize * stride + left as usize * 4;
        pixels.extend_from_slice(&padded[start..start + width as usize * 4]);
    }
    image::save_buffer_with_format(
        path,
        &pixels,
        width,
        height,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("save eva focused capture");
}

pub(super) fn new_app(kind: ThemeKind) -> (App, Handle<Image>) {
    new_app_with_size(kind, WIDTH as u32, HEIGHT as u32)
}

pub(super) fn new_app_with_size(kind: ThemeKind, width: u32, height: u32) -> (App, Handle<Image>) {
    let mut app = App::new();
    let plugins = DefaultPlugins
        .set(WindowPlugin {
            primary_window: None,
            exit_condition: ExitCondition::DontExit,
            ..default()
        })
        .set(RenderPlugin {
            render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                force_fallback_adapter: false,
                ..default()
            })),
            ..default()
        })
        .disable::<WinitPlugin>();
    let plugins = if CAPTURE_PREFIX.starts_with("topography-") {
        plugins
    } else {
        plugins.disable::<bevy::pbr::PbrPlugin>()
    };
    app.add_plugins(plugins)
        .add_plugins(BbuiPlugin)
        .add_plugins(bbui_eva::EvaPlugin)
        .init_resource::<Frames>();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::ZERO,
    ));
    app.finish();
    app.cleanup();
    let mut target = Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
    target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(target);
    let window = app
        .world_mut()
        .spawn((
            Camera2d,
            RenderTarget::Image(target.clone().into()),
            IsDefaultUiCamera,
            Window {
                resolution: WindowResolution::new(width, height),
                ..default()
            },
            PrimaryWindow,
        ))
        .id();
    install_ui(app.world_mut(), window, kind);
    let world = app.world_mut();
    let mut roots = world.query::<&mut UiLayoutRoot>();
    if let Some(mut root) = roots.iter_mut(world).next() {
        root.viewport = bbui_layout::Rect::new(0.0, 0.0, width as f32, height as f32);
    }
    (app, target)
}

#[allow(dead_code)]
pub(super) fn keyed(world: &World, key: &str) -> Option<Entity> {
    world.iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|value| value.0 == key)
            .then_some(entry.id())
    })
}

#[test]
#[ignore = "writes docs/visuals/eva/examples and optional BBUI_EVA_CAPTURE_DIR frames"]
#[allow(clippy::expect_used)]
fn capture_gallery() {
    let output = std::env::var_os("BBUI_EVA_CAPTURE_OUTPUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../docs/visuals/eva/examples")
        });
    std::fs::create_dir_all(&output).expect("create gallery output");
    for (kind, name) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
        let (mut app, mut target) = new_app(kind);
        if std::env::var_os("BBUI_EVA_CAPTURE_OPEN_SELECT").is_some()
            && let Some(entity) = keyed(app.world(), "select-modern")
            && let Some(mut select) = app.world_mut().get_mut::<bbui_widgets::Dropdown>(entity)
        {
            select.open();
        }
        // A gallery can opt into a deterministic GPU animation clock. Keep
        // the instant fixed during readback's extra app updates, then advance
        // it once for each output sample.
        let mut capture_clock = std::env::var_os("BBUI_EVA_CAPTURE_CLOCK").map(|_| Instant::now());
        if let Some(start) = capture_clock {
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualInstant(start));
        }
        for _ in 0..10 {
            app.update();
        }
        if kind == ThemeKind::Dark && std::env::var_os("BBUI_EVA_OPEN_CONTENT_POPOVER").is_some() {
            use bbui_core::{UiChildren, UiVisible};
            let host = keyed(app.world(), "content-popover-Original")
                .expect("source content popover host");
            let content = app.world().get::<UiChildren>(host).unwrap().0[1];
            assert!(
                app.world()
                    .get::<bbui_widgets::PopoverPanel>(host)
                    .unwrap()
                    .options
                    .open
            );
            assert!(
                app.world().get::<UiVisible>(content).unwrap().0,
                "popover invisible: host={:?} trigger={:?} content_layout={:?} content_result={:?}",
                app.world().get::<bbui_layout::UiLayoutResult>(host),
                app.world().get::<bbui_layout::UiLayoutResult>(
                    app.world().get::<UiChildren>(host).unwrap().0[0]
                ),
                app.world().get::<bbui_layout::UiLayoutNode>(content),
                app.world().get::<bbui_layout::UiLayoutResult>(content),
            );
            assert!(
                app.world()
                    .get::<bbui_layout::UiLayoutResult>(content)
                    .is_some()
            );
        }
        if std::env::var_os("BBUI_EVA_CAPTURE_OPEN_TOOLTIP").is_some() {
            use bbui_core::{UiChildren, UiInputEvent, UiInputQueue};
            use bbui_layout::UiLayoutResult;
            let host = keyed(app.world(), "tooltip-Original").expect("source tooltip host");
            let child = app
                .world()
                .get::<UiChildren>(host)
                .and_then(|children| children.0.first())
                .copied()
                .expect("source tooltip trigger");
            {
                let window = app
                    .world()
                    .iter_entities()
                    .find(|entry| entry.contains::<PrimaryWindow>())
                    .expect("capture window")
                    .id();
                let rect = app
                    .world()
                    .get::<UiLayoutResult>(child)
                    .expect("source tooltip trigger layout")
                    .rect;
                app.world_mut()
                    .resource_mut::<UiInputQueue>()
                    .push(UiInputEvent::PointerMove {
                        window,
                        position: [rect.x + rect.width * 0.5, rect.y + rect.height * 0.5],
                        time_seconds: 0.0,
                    });
                app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_millis(500),
                ));
                app.update();
                app.update();
                assert!(
                    app.world()
                        .get::<bbui_widgets::Tooltip>(host)
                        .is_some_and(|tooltip| tooltip.visible),
                    "capture tooltip must be visible after source dwell"
                );
                app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::ZERO,
                ));
            }
        }
        if CAPTURE_PREFIX == "modal-gallery"
            || (CAPTURE_PREFIX == "overlay-gallery"
                && std::env::var_os("BBUI_EVA_OPEN_CONTENT_POPOVER").is_some())
        {
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(160),
            ));
            app.update();
        }
        let bytes = read_frame(&mut app, &target, 0);
        save_png(&output.join(format!("{CAPTURE_PREFIX}-{name}.png")), &bytes);
        if kind == ThemeKind::Light {
            continue;
        }
        let Some(frames_dir) = std::env::var_os(CAPTURE_FRAMES_ENV) else {
            continue;
        };
        if CAPTURE_PREFIX == "modal-gallery" {
            // The still shows the settled dialog; animate from a fresh mount.
            (app, target) = new_app(kind);
            let start = Instant::now();
            capture_clock = Some(start);
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualInstant(start));
            for _ in 0..10 {
                app.update();
            }
        }
        let frames_dir = std::path::PathBuf::from(frames_dir);
        std::fs::create_dir_all(&frames_dir).expect("create animation frames");
        let total_frames = std::env::var("BBUI_EVA_CAPTURE_TOTAL_FRAMES")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|value| (1..=600).contains(value))
            .unwrap_or(120);
        let start_frame = std::env::var("BBUI_EVA_CAPTURE_START_FRAME")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0)
            .min(total_frames);
        let end_frame = std::env::var("BBUI_EVA_CAPTURE_END_FRAME")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(total_frames)
            .min(total_frames)
            .max(start_frame);
        for frame in start_frame..end_frame {
            if let Some(start) = capture_clock {
                app.insert_resource(bevy::time::TimeUpdateStrategy::ManualInstant(
                    start + Duration::from_secs_f64(frame as f64 / 60.0),
                ));
            }
            animate(app.world_mut(), frame);
            app.update();
            app.update();
            if std::env::var_os("BBUI_EVA_ANIMATE_OVERLAY_INTERACTIONS").is_some()
                && [0, 35, 74, 95, 110].contains(&frame)
            {
                use bbui_core::{UiChildren, UiVisible};
                let panel = keyed(app.world(), "content-popover-Original")
                    .expect("source content popover host");
                let content = app
                    .world()
                    .get::<UiChildren>(panel)
                    .expect("panel children")
                    .0[1];
                let expected_panel = frame == 35;
                assert_eq!(
                    app.world()
                        .get::<UiVisible>(content)
                        .expect("panel visible")
                        .0,
                    expected_panel,
                    "Popover open state at frame {frame}"
                );
                let tooltip = keyed(app.world(), "tooltip-Original").expect("source tooltip host");
                let tooltip = app
                    .world()
                    .get::<bbui_widgets::Tooltip>(tooltip)
                    .expect("source tooltip state");
                assert_eq!(
                    tooltip.visible,
                    frame == 95,
                    "Tooltip dwell at frame {frame}"
                );
                if frame == 95 {
                    assert_eq!(tooltip.reveal_progress, 1000);
                }
            }
            let bytes = read_frame(&mut app, &target, frame + 1);
            save_png(&frames_dir.join(format!("{frame:03}.png")), &bytes);
            app.world_mut()
                .resource_mut::<Frames>()
                .0
                .remove(&(frame + 1));
        }
    }
}

/// Offscreen render throughput with one final readback. This includes BBUI,
/// Bevy render submission, and GPU completion, but excludes PNG/WebP encoding
/// and display presentation. Run on a hardware adapter only.
#[test]
#[ignore = "requires a hardware Vulkan adapter"]
#[allow(clippy::expect_used)]
fn measure_gallery_frame_throughput() {
    let (mut app, target) = new_app(ThemeKind::Dark);
    let adapter = app
        .get_sub_app(RenderApp)
        .and_then(|render| render.world().get_resource::<RenderAdapterInfo>())
        .expect("renderer adapter information");
    assert_ne!(
        format!("{:?}", adapter.device_type),
        "Cpu",
        "hardware frame throughput cannot be measured on a software adapter"
    );
    println!(
        "render adapter: {} ({:?})",
        adapter.name, adapter.device_type
    );
    let clock_start = Instant::now();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualInstant(clock_start));
    for _ in 0..10 {
        app.update();
    }
    let display_items = app
        .world()
        .resource::<bbui_render::DisplayList>()
        .item_count();
    let mut primitive_counts = [0usize; 5];
    for item in app.world().resource::<bbui_render::DisplayList>().items() {
        let slot = match &item.primitive {
            bbui_render::Primitive::Line { .. } => 0,
            bbui_render::Primitive::SlantedBar { .. }
            | bbui_render::Primitive::PolygonBar { .. } => 1,
            bbui_render::Primitive::BezierGradient { .. } => 2,
            bbui_render::Primitive::TextWrapped { .. } => 3,
            _ => 4,
        };
        primitive_counts[slot] += 1;
    }
    let render_nodes = {
        let world = app.world_mut();
        let mut query = world.query::<&bevy::ui::Node>();
        query.iter(world).count()
    };
    let frames = std::env::var("BBUI_EVA_BENCH_FRAMES")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| (60..=600).contains(value))
        .unwrap_or(240);
    let started = Instant::now();
    let mut update_total = Duration::ZERO;
    for frame in 0..frames {
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualInstant(
            clock_start + Duration::from_secs_f64(frame as f64 / 120.0),
        ));
        animate(app.world_mut(), frame);
        let update_started = Instant::now();
        app.update();
        update_total += update_started.elapsed();
    }
    let readback_started = Instant::now();
    read_frame(&mut app, &target, frames + 1);
    let readback = readback_started.elapsed();
    let millis = started.elapsed().as_secs_f64() * 1000.0 / frames as f64;
    println!(
        "{CAPTURE_PREFIX}: {display_items} display items, {render_nodes} UI nodes, {frames} offscreen frames, {millis:.3} ms/frame, {:.1} frames/s; app.update {:.3} ms/frame, final readback {:.3} ms",
        1000.0 / millis,
        update_total.as_secs_f64() * 1000.0 / frames as f64,
        readback.as_secs_f64() * 1000.0,
    );
    println!(
        "primitive counts: line {}, GPU bar {}, gradient curve {}, text {}, other {}",
        primitive_counts[0],
        primitive_counts[1],
        primitive_counts[2],
        primitive_counts[3],
        primitive_counts[4],
    );
}
