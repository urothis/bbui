//! Opt-in dark and light captures of the modal from Bevy's offscreen renderer.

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
    window::{ExitCondition, WindowPlugin, WindowResolution},
    winit::WinitPlugin,
};
use std::{
    collections::HashMap,
    thread,
    time::{Duration, Instant},
};

const WIDTH: u32 = 780;
const HEIGHT: u32 = 550;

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
    let deadline = Instant::now() + Duration::from_secs(20);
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
        .expect("combobox GPU capture timed out");
    app.world_mut().despawn(readback);
    bytes
}

#[allow(clippy::expect_used)]
fn save_png(path: &std::path::Path, padded: &[u8]) {
    let row_stride = (WIDTH as usize * 4).div_ceil(256) * 256;
    let mut pixels = Vec::with_capacity(WIDTH as usize * HEIGHT as usize * 4);
    for y in 0..HEIGHT as usize {
        pixels.extend_from_slice(&padded[y * row_stride..y * row_stride + WIDTH as usize * 4]);
    }
    image::save_buffer_with_format(
        path,
        &pixels,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("save combobox capture");
}

#[test]
#[ignore = "run explicitly to write docs/visuals/examples/combobox-{dark,light}.png"]
#[allow(clippy::expect_used)]
fn capture_combobox_dark_and_light() {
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
    let mut target = Image::new_target_texture(WIDTH, HEIGHT, TextureFormat::Rgba8UnormSrgb, None);
    target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(target);
    app.world_mut().spawn((
        Camera2d,
        RenderTarget::Image(target.clone().into()),
        IsDefaultUiCamera,
        Window {
            resolution: WindowResolution::new(WIDTH, HEIGHT),
            ..default()
        },
        PrimaryWindow,
    ));
    install(app.world_mut());
    let keyed: Vec<_> = app
        .world_mut()
        .query::<(Entity, &UiKey)>()
        .iter(app.world())
        .map(|(entity, key)| (key.0.clone(), entity))
        .collect();
    let multi = keyed
        .iter()
        .find(|(key, _)| key == "multi-targets")
        .map(|(_, entity)| *entity)
        .expect("multi combobox");
    let color = keyed
        .iter()
        .find(|(key, _)| key == "color-search")
        .map(|(_, entity)| *entity)
        .expect("color combobox");
    let output =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/visuals/examples");
    std::fs::create_dir_all(&output).expect("create gallery directory");
    for (index, kind) in [ThemeKind::Dark, ThemeKind::Light].into_iter().enumerate() {
        *app.world_mut().resource_mut::<Theme>() = Theme::new(kind);
        let background = app.world().resource::<Theme>().background;
        let mut roots = app
            .world_mut()
            .query_filtered::<&mut UiPaint, With<UiLayoutRoot>>();
        for mut paint in roots.iter_mut(app.world_mut()) {
            if let Primitive::RoundedRect { color, .. } = &mut paint.0 {
                *color = background;
            }
        }
        for _ in 0..5 {
            app.update();
        }
        let bytes = read_frame(&mut app, &target, index);
        let name = if kind == ThemeKind::Dark {
            "dark"
        } else {
            "light"
        };
        save_png(&output.join(format!("combobox-{name}.png")), &bytes);
    }
    *app.world_mut().resource_mut::<Theme>() = Theme::new(ThemeKind::Dark);
    let background = app.world().resource::<Theme>().background;
    let mut roots = app
        .world_mut()
        .query_filtered::<&mut UiPaint, With<UiLayoutRoot>>();
    for mut paint in roots.iter_mut(app.world_mut()) {
        if let Primitive::RoundedRect { color, .. } = &mut paint.0 {
            *color = background;
        }
    }
    app.world_mut()
        .get_mut::<Dropdown>(color)
        .expect("color dropdown")
        .close();
    app.world_mut()
        .get_mut::<Dropdown>(multi)
        .expect("multi dropdown")
        .open();
    for _ in 0..5 {
        app.update();
    }
    save_png(
        &output.join("combobox-multiple-dark.png"),
        &read_frame(&mut app, &target, 2),
    );

    app.world_mut()
        .get_mut::<Dropdown>(multi)
        .expect("multi dropdown")
        .close();
    let mut buffer = app
        .world_mut()
        .get_mut::<TextBuffer>(color)
        .expect("color query");
    buffer.select_all();
    buffer.insert_text("zzz");
    app.world_mut()
        .get_mut::<Dropdown>(color)
        .expect("color dropdown")
        .open();
    for _ in 0..5 {
        app.update();
    }
    save_png(
        &output.join("combobox-empty-dark.png"),
        &read_frame(&mut app, &target, 3),
    );
}
