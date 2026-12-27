//! Explicit offscreen dark and light gallery captures.

use super::*;
use bbui_style::ThemeKind;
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
    for row in 0..HEIGHT as usize {
        pixels.extend_from_slice(&padded[row * stride..row * stride + WIDTH as usize * 4]);
    }
    image::save_buffer_with_format(
        path,
        &pixels,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("save gallery capture");
}

fn assert_text_alignment(world: &World) {
    let rect = |key: &str| {
        world
            .iter_entities()
            .find_map(|entity| {
                entity
                    .get::<UiKey>()
                    .filter(|node_key| node_key.0 == key)
                    .and_then(|_| {
                        entity
                            .get::<bbui_layout::UiLayoutResult>()
                            .map(|layout| layout.rect)
                    })
            })
            .expect("empty-state node layout")
    };
    for id in ["search", "files"] {
        let card = rect(&format!("empty:{id}:state"));
        for part in ["media", "title", "description"] {
            let label = rect(&format!("empty:{id}:{part}"));
            assert!((label.x - card.x - 28.0).abs() < 1.0);
            assert!((label.width - card.width + 56.0).abs() < 1.0);
        }
    }
    let card = rect("empty:recent:state");
    let title = rect("empty:recent:title");
    assert!((title.x - card.x - 16.0).abs() < 1.0);
    let search_description = rect("empty:search:description");
    assert!(search_description.height > 27.0, "description should wrap");
    let search_title = rect("empty:search:title");
    assert!(search_title.height > 30.0, "title should wrap");
    let compact_description = rect("empty:recent:description");
    assert!(
        compact_description.height > 27.0,
        "compact copy should wrap"
    );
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
    app.finish();
    app.cleanup();
    *app.world_mut().resource_mut::<Theme>() = Theme::new(kind);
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

#[test]
#[ignore = "writes docs/visuals/examples screenshots"]
fn capture_gallery() {
    let output =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/visuals/examples");
    std::fs::create_dir_all(&output).expect("gallery directory");
    for (index, (kind, label)) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")]
        .into_iter()
        .enumerate()
    {
        let (mut app, target) = new_app(kind);
        for _ in 0..8 {
            app.update();
        }
        assert_text_alignment(app.world());
        let bytes = read_frame(&mut app, &target, index);
        save_png(&output.join(format!("{CAPTURE_STEM}-{label}.png")), &bytes);
    }
}
