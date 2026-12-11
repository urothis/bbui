//! Deterministic GPU readback for static and 60 Hz gallery evidence.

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
        .expect("evangelion gallery GPU capture timed out");
    app.world_mut().despawn(readback);
    bytes
}

#[allow(clippy::expect_used)]
fn save_png(path: &std::path::Path, padded: &[u8]) {
    let width = WIDTH as usize;
    let height = HEIGHT as usize;
    let row_stride = (width * 4).div_ceil(256) * 256;
    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        pixels.extend_from_slice(&padded[y * row_stride..y * row_stride + width * 4]);
    }
    image::save_buffer_with_format(
        path,
        &pixels,
        WIDTH as u32,
        HEIGHT as u32,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("save evangelion gallery capture");
}

fn new_app(kind: ThemeKind) -> (App, Handle<Image>) {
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
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::ZERO,
    ));
    app.finish();
    app.cleanup();
    let mut target = Image::new_target_texture(
        WIDTH as u32,
        HEIGHT as u32,
        TextureFormat::Rgba8UnormSrgb,
        None,
    );
    target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(target);
    let window = app
        .world_mut()
        .spawn((
            Camera2d,
            RenderTarget::Image(target.clone().into()),
            IsDefaultUiCamera,
            Window {
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            },
            PrimaryWindow,
        ))
        .id();
    install_ui(app.world_mut(), window, kind);
    (app, target)
}

fn keyed(world: &World, key: &str) -> Option<Entity> {
    world.iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|value| value.0 == key)
            .then_some(entry.id())
    })
}

#[test]
#[ignore = "writes docs/visuals/examples and optional BBUI_EVANGELION_CAPTURE_DIR frames"]
#[allow(clippy::expect_used)]
fn capture_evangelion_gallery() {
    let output =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/visuals/examples");
    std::fs::create_dir_all(&output).expect("create gallery output");
    for (kind, name) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
        let (mut app, target) = new_app(kind);
        for _ in 0..10 {
            app.update();
        }
        let bytes = read_frame(&mut app, &target, 0);
        save_png(
            &output.join(format!("evangelion-gallery-{name}.png")),
            &bytes,
        );
        if kind == ThemeKind::Light {
            continue;
        }
        let Some(frames_dir) = std::env::var_os("BBUI_EVANGELION_CAPTURE_DIR") else {
            continue;
        };
        let frames_dir = std::path::PathBuf::from(frames_dir);
        std::fs::create_dir_all(&frames_dir).expect("create animation frames");
        let status = keyed(app.world(), "status-original").expect("status panel");
        let progress = keyed(app.world(), "progress-original").expect("progress bar");
        for frame in 0..120 {
            let phase = frame as f32 / 120.0;
            app.world_mut()
                .get_mut::<UiVisualEffects>(status)
                .expect("status visuals")
                .border
                .as_mut()
                .expect("gradient border")
                .phase = phase;
            app.world_mut()
                .get_mut::<Progress>(progress)
                .expect("progress")
                .palette_phase = phase;
            app.update();
            app.update();
            let bytes = read_frame(&mut app, &target, frame + 1);
            save_png(&frames_dir.join(format!("{frame:03}.png")), &bytes);
            app.world_mut()
                .resource_mut::<Frames>()
                .0
                .remove(&(frame + 1));
        }
    }
}
