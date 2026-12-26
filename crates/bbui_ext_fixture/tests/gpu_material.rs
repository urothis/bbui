//! Render a package-owned UI material through BBUI's retained display list.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use bbui::BbuiPlugin;
use bbui_core::UiNode;
use bbui_ext_fixture::{ExternalLamp, ExternalLampPlugin, LampMaterial};
use bbui_layout::{Rect, UiLayoutNode, UiLayoutRoot, UiLength};
use bevy::prelude::*;
use bevy::{
    app::PluginGroup,
    camera::RenderTarget,
    image::Image,
    render::{
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::{TextureFormat, TextureUsages},
    },
    ui::IsDefaultUiCamera,
    window::{ExitCondition, PrimaryWindow, WindowPlugin, WindowResolution},
    winit::WinitPlugin,
};
use std::time::{Duration, Instant};

#[derive(Resource, Default)]
struct Captured(Option<Vec<u8>>);

#[test]
#[ignore = "requires a Vulkan or other hardware rendering adapter"]
fn external_material_draws_on_gpu() {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .disable::<WinitPlugin>()
            .disable::<bevy::pbr::PbrPlugin>(),
    )
    .add_plugins((BbuiPlugin, ExternalLampPlugin))
    .init_resource::<Captured>();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::ZERO,
    ));
    app.finish();
    app.cleanup();

    let mut target = Image::new_target_texture(128, 64, TextureFormat::Rgba8UnormSrgb, None);
    target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(target);
    let window = app
        .world_mut()
        .spawn((
            Camera2d,
            RenderTarget::Image(target.clone().into()),
            IsDefaultUiCamera,
            Window {
                resolution: WindowResolution::new(128, 64),
                ..default()
            },
            PrimaryWindow,
        ))
        .id();
    let material = app
        .world_mut()
        .resource_mut::<Assets<LampMaterial>>()
        .add(LampMaterial {
            color: Vec4::new(0.0, 1.0, 0.0, 1.0),
        });
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutNode::column(0.0),
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 128.0, 64.0), 1.0),
        ))
        .id();
    let lamp = app
        .world_mut()
        .spawn((
            UiNode,
            ExternalLamp {
                material,
                label: "Green".into(),
                lit: true,
            },
            UiLayoutNode::leaf(UiLength::Px(128.0), UiLength::Px(64.0)),
        ))
        .id();
    bbui_core::set_parent(app.world_mut(), lamp, root).unwrap();

    for _ in 0..12 {
        app.update();
    }
    app.world_mut().spawn(Readback::texture(target)).observe(
        |completed: bevy::ecs::observer::On<ReadbackComplete>, mut image: ResMut<Captured>| {
            image.0 = Some(completed.data.clone());
        },
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline && app.world().resource::<Captured>().0.is_none() {
        app.update();
        std::thread::sleep(Duration::from_millis(5));
    }
    let image = app.world().resource::<Captured>();
    let bytes = image.0.as_ref().expect("GPU readback completed");
    let pixel = &bytes[(32 * 128 + 64) * 4..][..4];
    assert!(
        pixel[1] > pixel[0].saturating_add(100),
        "center pixel: {pixel:?}"
    );
}
