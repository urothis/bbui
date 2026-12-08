//! Offscreen GPU captures of the letter effects at 60 samples per second.

use super::*;
use bevy::{
    app::PluginGroup,
    camera::RenderTarget,
    image::Image,
    render::{
        RenderPlugin,
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::{TextureFormat, TextureUsages},
        settings::{RenderCreation, WgpuSettings},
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

fn new_app() -> (App, Handle<Image>) {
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
                    ..default()
                })),
                ..default()
            })
            .disable::<WinitPlugin>()
            .disable::<bevy::pbr::PbrPlugin>(),
    )
    .add_plugins(BbuiPlugin)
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
    install_ui(app.world_mut(), window);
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
