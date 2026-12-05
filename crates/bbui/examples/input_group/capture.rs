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
const HEIGHT: u32 = 440;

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
        .expect("input group GPU capture timed out");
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
    .expect("save input group capture");
}

#[test]
#[ignore = "run explicitly to write docs/visuals/examples/input-group-{dark,light}.png"]
#[allow(clippy::expect_used)]
fn capture_input_group_dark_and_light() {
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
        let clear = app
            .world()
            .iter_entities()
            .find(|entity| {
                entity
                    .get::<bbui_style::UiRole>()
                    .is_some_and(|role| role.0 == "input-group-clear")
                    && entity
                        .get::<bbui_core::UiVisible>()
                        .is_some_and(|visible| visible.0)
            })
            .expect("visible clear button");
        let fragment = app
            .world()
            .resource::<bbui_render::DisplayList>()
            .widget_fragments()
            .get(&clear.id())
            .expect("clear button render fragment");
        assert_eq!(
            fragment
                .items
                .iter()
                .filter(|item| matches!(item.primitive, Primitive::Line { .. }))
                .count(),
            2
        );
        let bytes = read_frame(&mut app, &target, index);
        let name = if kind == ThemeKind::Dark {
            "dark"
        } else {
            "light"
        };
        save_png(&output.join(format!("input-group-{name}.png")), &bytes);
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
    let window = app
        .world_mut()
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(app.world())
        .expect("capture window");
    let field = app
        .world_mut()
        .query::<(Entity, &InputGroup)>()
        .iter(app.world())
        .find_map(|(entity, group)| group.shortcut_hint.is_some().then_some(entity))
        .expect("search input group");
    let mut focus = app.world_mut().resource_mut::<bbui_core::UiFocus>();
    focus.state_mut(window).focused = Some(field);
    focus.set_active(window);
    for _ in 0..5 {
        app.update();
    }
    save_png(
        &output.join("input-group-focus-dark.png"),
        &read_frame(&mut app, &target, 2),
    );
}
