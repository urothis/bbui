//! Offscreen GPU captures of the letter effects at 60 samples per second.

use super::*;
use bevy::{
    app::PluginGroup,
    camera::RenderTarget,
    diagnostic::{DiagnosticPath, DiagnosticsStore},
    image::Image,
    render::{
        RenderPlugin,
        diagnostic::RenderDiagnosticsPlugin,
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::{TextureFormat, TextureUsages},
        settings::{RenderCreation, WgpuFeatures, WgpuSettings},
    },
    ui::IsDefaultUiCamera,
    window::ExitCondition,
    winit::WinitPlugin,
};
use std::{
    collections::HashMap,
    thread,
    time::{Duration, Instant},
};

#[derive(Resource, Default)]
struct Frames(HashMap<usize, Vec<u8>>);
const GPU_UI_TIME: DiagnosticPath = DiagnosticPath::const_new("render/ui/elapsed_gpu");

fn new_app() -> (App, Handle<Image>) {
    new_app_with(install_ui)
}

fn new_app_with(install: impl FnOnce(&mut World, Entity)) -> (App, Handle<Image>) {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(RenderPlugin {
                render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                    force_fallback_adapter: true,
                    features: WgpuSettings::default().features
                        | WgpuFeatures::TIMESTAMP_QUERY
                        | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_PASSES,
                    ..default()
                })),
                ..default()
            })
            .disable::<WinitPlugin>()
            .disable::<bevy::pbr::PbrPlugin>()
            .disable::<bevy::log::LogPlugin>()
            .disable::<bevy::app::TerminalCtrlCHandlerPlugin>(),
    )
    .add_plugins((RenderDiagnosticsPlugin, BbuiPlugin))
    .init_resource::<Frames>();
    app.finish();
    app.cleanup();
    let mut image = Image::new_target_texture(WIDTH, HEIGHT, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    let window = app
        .world_mut()
        .spawn((
            Camera2d,
            RenderTarget::Image(target.clone().into()),
            IsDefaultUiCamera,
            Window {
                resolution: WindowResolution::new(WIDTH, HEIGHT),
                ..default()
            },
            PrimaryWindow,
        ))
        .id();
    install(app.world_mut(), window);
    (app, target)
}

fn read_frame(app: &mut App, target: &Handle<Image>, index: usize) -> Vec<u8> {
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
        .expect("GPU capture timed out");
    app.world_mut().despawn(readback);
    bytes
}

fn save_png(path: &std::path::Path, padded: &[u8]) {
    let stride = (WIDTH as usize * 4).div_ceil(256) * 256;
    let mut pixels = Vec::with_capacity(WIDTH as usize * HEIGHT as usize * 4);
    for y in 0..HEIGHT as usize {
        pixels.extend_from_slice(&padded[y * stride..y * stride + WIDTH as usize * 4]);
    }
    image::save_buffer_with_format(
        path,
        &pixels,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("save PNG");
}

#[test]
#[ignore = "write docs visuals from offscreen GPU readback"]
fn capture_text_effects() {
    let (mut app, target) = new_app();
    for _ in 0..8 {
        app.update();
    }
    let screenshot = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/visuals/examples/text-effects.png");
    save_png(&screenshot, &read_frame(&mut app, &target, 0));
    let Some(frames) = std::env::var_os("BBUI_TEXT_EFFECT_CAPTURE_DIR") else {
        return;
    };
    let frames = std::path::PathBuf::from(frames);
    std::fs::create_dir_all(&frames).expect("create frame directory");
    let builds = app
        .world()
        .resource::<bbui_render::TextEffectStats>()
        .mask_builds;
    let mut update_nanos = 0_u128;
    let mut slowest_update_nanos = 0_u128;
    let mut first = Vec::new();
    let mut middle = Vec::new();
    for index in 0..120 {
        app.world_mut()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f64(1.0 / 60.0),
            ));
        let started = Instant::now();
        app.update();
        let elapsed = started.elapsed().as_nanos();
        update_nanos += elapsed;
        slowest_update_nanos = slowest_update_nanos.max(elapsed);
        app.world_mut()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::ZERO,
            ));
        let pixels = read_frame(&mut app, &target, index + 1);
        if index == 0 {
            first = pixels.clone();
        }
        if index == 60 {
            middle = pixels.clone();
        }
        save_png(&frames.join(format!("frame-{index:03}.png")), &pixels);
    }
    assert_eq!(
        app.world()
            .resource::<bbui_render::TextEffectStats>()
            .mask_builds,
        builds,
        "animation rebuilt text masks"
    );
    assert_ne!(first, middle, "gradient did not animate");
    app.world_mut()
        .insert_resource(bbui_style::UiReducedMotion(true));
    for _ in 0..4 {
        app.update();
    }
    let frozen = read_frame(&mut app, &target, 121);
    app.world_mut()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_secs(1),
        ));
    app.update();
    app.world_mut()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::ZERO,
        ));
    let still_frozen = read_frame(&mut app, &target, 122);
    assert_eq!(
        frozen, still_frozen,
        "reduced motion still animated the palette"
    );
    eprintln!(
        "text effects 120 frames: initial masks={:?}, mean app.update={:.3}ms, slowest app.update={:.3}ms",
        app.world().resource::<bbui_render::TextEffectStats>(),
        update_nanos as f64 / 120_000_000.0,
        slowest_update_nanos as f64 / 1_000_000.0
    );
}

#[test]
#[ignore = "measure settled text effects on the offscreen renderer"]
fn benchmark_text_effects_idle() {
    let (mut app, _) = new_app();
    for _ in 0..8 {
        app.update();
    }
    let before = *app.world().resource::<bbui_render::TextEffectStats>();
    let started = Instant::now();
    for _ in 0..600 {
        app.update();
    }
    let elapsed = started.elapsed();
    let after = *app.world().resource::<bbui_render::TextEffectStats>();
    assert_eq!(after.mask_builds, before.mask_builds);
    assert_eq!(after.mask_bytes, before.mask_bytes);
    assert_eq!(
        app.world()
            .resource::<bbui_render::RenderSyncStats>()
            .updated_render_entries,
        0
    );
    let label = app
        .world()
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<bbui_widgets::Label>()
                .is_some_and(|label| label.text == "Letter-shaped color")
                .then_some(entry.id())
        })
        .expect("gallery label");
    app.world_mut()
        .get_mut::<bbui_widgets::UiVisualEffects>(label)
        .expect("gallery effect")
        .text
        .as_mut()
        .expect("text effect")
        .colors[0] = bbui_widgets::UiEffectColor::Fixed(PINK);
    for _ in 0..4 {
        app.update();
    }
    let recolored = *app.world().resource::<bbui_render::TextEffectStats>();
    assert_eq!(
        recolored.mask_builds, after.mask_builds,
        "recolor rebuilt the mask"
    );
    assert!(
        recolored.cache_hits > after.cache_hits,
        "recolor missed the shared mask"
    );
    eprintln!(
        "text effects idle: {} masks, {} uploaded bytes, {:.3} ms/frame over 600 frames; initial mask CPU {:.3} ms",
        after.mask_builds,
        after.mask_bytes,
        elapsed.as_secs_f64() * 1000.0 / 600.0,
        after.mask_build_nanos as f64 / 1_000_000.0
    );
}

fn install_benchmark_labels(
    world: &mut World,
    window: Entity,
    effect: UiTextEffects,
    count: usize,
    text: &str,
    width: f32,
    size: f32,
) {
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(24.0),
                ..default()
            },
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32),
                1.0,
            ),
        ))
        .id();
    let labels = (0..count).map(|_| display(text, width, size, effect.clone()));
    WidgetTree::new(WidgetNode::column(labels).with_gap(18.0))
        .spawn(world, Some(root))
        .expect("benchmark labels");
}

/// Samples the Bevy UI render pass with identical text and scene geometry for
/// each effect. GPU timestamps are optional: unsupported adapters still report
/// CPU app updates, but cannot establish shader cost.
#[test]
#[ignore = "compare fill, outline, and glow GPU pass times on an offscreen adapter"]
fn benchmark_text_effect_gpu_variants() {
    for (name, effect) in [
        ("fill", UiTextEffects::gradient([BLUE, VIOLET, PINK, CYAN])),
        (
            "outline",
            UiTextEffects::gradient([BLUE, VIOLET, PINK, CYAN])
                .with_fill(false)
                .with_outline(1.5),
        ),
        (
            "glow",
            UiTextEffects::gradient([BLUE, VIOLET, PINK, CYAN]).with_glow(6.0, 0.25),
        ),
    ] {
        let (mut app, target) = new_app_with(|world, window| {
            install_benchmark_labels(
                world,
                window,
                effect,
                6,
                "Outlined gradient letters",
                900.0,
                48.0,
            );
        });
        for _ in 0..12 {
            app.update();
        }
        let mut cpu = Vec::new();
        let mut gpu = Vec::new();
        let mut last_time = None;
        let builds = app
            .world()
            .resource::<bbui_render::TextEffectStats>()
            .mask_builds;
        for _ in 0..80 {
            app.world_mut()
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_secs_f64(1.0 / 60.0),
                ));
            let started = Instant::now();
            app.update();
            cpu.push(started.elapsed().as_secs_f64() * 1_000.0);
            if let Some(sample) = app
                .world()
                .get_resource::<DiagnosticsStore>()
                .and_then(|store| store.get_measurement(&GPU_UI_TIME))
                && last_time != Some(sample.time)
            {
                last_time = Some(sample.time);
                gpu.push(sample.value);
            }
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(
            app.world()
                .resource::<bbui_render::TextEffectStats>()
                .mask_builds,
            builds,
            "{name} rebuilt a mask during animation"
        );
        assert!(!read_frame(&mut app, &target, 0).is_empty());
        let cpu_mean = cpu.iter().sum::<f64>() / cpu.len() as f64;
        let gpu_report = if gpu.is_empty() {
            "unavailable".to_owned()
        } else {
            gpu.sort_by(f64::total_cmp);
            format!(
                "mean={:.3}ms p95={:.3}ms n={}",
                gpu.iter().sum::<f64>() / gpu.len() as f64,
                gpu[gpu.len() * 95 / 100],
                gpu.len()
            )
        };
        eprintln!("text effect {name}: cpu_update={cpu_mean:.3}ms gpu_ui={gpu_report}");
    }
}

/// Measures the cold CPU build/upload path under edits, then width-driven
/// wrapping changes. The rolling set also exercises the 32 MiB mask cache.
#[test]
#[ignore = "measure text mask rebuilds and cache turnover on the offscreen renderer"]
fn benchmark_text_effect_cold_changes() {
    let effect = UiTextEffects::gradient([BLUE, VIOLET, PINK, CYAN]).with_outline(1.0);
    let (mut app, _) = new_app_with(|world, window| {
        install_benchmark_labels(world, window, effect, 1, "cold mask", 315.0, 25.0);
    });
    for _ in 0..8 {
        app.update();
    }
    let label = app
        .world()
        .iter_entities()
        .find_map(|entry| entry.get::<bbui_widgets::Label>().map(|_| entry.id()))
        .expect("benchmark label");
    let before = *app.world().resource::<bbui_render::TextEffectStats>();
    let mut edit_times = Vec::new();
    for index in 0..72 {
        app.world_mut()
            .get::<bbui_text::TextDocument>(label)
            .expect("label")
            .set_text(format!(
                "{} {index:03}",
                "Wrapped text for mask pressure. ".repeat(20)
            ));
        let started = Instant::now();
        for _ in 0..3 {
            app.update();
        }
        edit_times.push(started.elapsed().as_secs_f64() * 1_000.0);
    }
    let edited = *app.world().resource::<bbui_render::TextEffectStats>();
    assert!(
        edited.mask_builds > before.mask_builds,
        "edits skipped mask builds"
    );
    let mut resize_times = Vec::new();
    for index in 0..12 {
        let width = UiLength::Px(230.0 + index as f32 * 11.0);
        app.world_mut()
            .get_mut::<UiInlineStyle>(label)
            .expect("label style")
            .set(UiStyleProperty::Width, UiStyleValue::Length(width));
        let started = Instant::now();
        for _ in 0..3 {
            app.update();
        }
        resize_times.push(started.elapsed().as_secs_f64() * 1_000.0);
    }
    let resized = *app.world().resource::<bbui_render::TextEffectStats>();
    assert!(
        resized.mask_builds > edited.mask_builds,
        "resizes skipped mask builds"
    );
    assert!(
        resized.cache_evictions > before.cache_evictions,
        "workload did not exercise cache eviction"
    );
    let window = app
        .world()
        .iter_entities()
        .find_map(|entry| entry.get::<UiLayoutRoot>().map(|root| root.window))
        .expect("benchmark window");
    let mut scale_times = Vec::new();
    for scale in [1.25, 1.5, 1.75] {
        app.world_mut()
            .get_mut::<Window>(window)
            .expect("window")
            .resolution
            .set_scale_factor_override(Some(scale));
        app.world_mut().resource_mut::<bevy::ui::UiScale>().0 = scale;
        let started = Instant::now();
        for _ in 0..3 {
            app.update();
        }
        scale_times.push(started.elapsed().as_secs_f64() * 1_000.0);
    }
    let scaled = *app.world().resource::<bbui_render::TextEffectStats>();
    assert!(
        scaled.mask_builds > resized.mask_builds,
        "DPI changes skipped mask builds"
    );
    eprintln!(
        "text effects cold: edits={} builds, {:.3}ms/3-updates; resizes={} builds, {:.3}ms/3-updates; DPI={} builds, {:.3}ms/3-updates; total mask CPU={:.3}ms, uploaded={:.2}MiB, evictions={}",
        edited.mask_builds - before.mask_builds,
        edit_times.iter().sum::<f64>() / edit_times.len() as f64,
        resized.mask_builds - edited.mask_builds,
        resize_times.iter().sum::<f64>() / resize_times.len() as f64,
        scaled.mask_builds - resized.mask_builds,
        scale_times.iter().sum::<f64>() / scale_times.len() as f64,
        (scaled.mask_build_nanos - before.mask_build_nanos) as f64 / 1_000_000.0,
        (scaled.mask_bytes - before.mask_bytes) as f64 / 1_048_576.0,
        scaled.cache_evictions - before.cache_evictions,
    );
}
