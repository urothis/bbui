//! Regenerate the repository and website share image with
//! `cargo run --locked -p bbui --example social_preview`.
use bbui::{
    BbuiPlugin,
    widgets::{WidgetNode as N, WidgetTree},
};
use bbui_layout::{Rect, UiInsets, UiLayoutRoot, UiLength::Px};
use bbui_style::{Rgba, Theme};

use bevy::{
    app::PluginGroup,
    asset::Assets,
    camera::RenderTarget,
    image::Image,
    prelude::{App, Camera2d, DefaultPlugins, ResMut, Resource, WindowPlugin},
    render::{
        RenderPlugin,
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::{TextureFormat, TextureUsages},
        settings::{RenderCreation, WgpuSettings},
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use image::ImageEncoder;
use std::{
    path::Path,
    time::{Duration, Instant},
};

const TARGET_WIDTH: u32 = 1280;
const TARGET_HEIGHT: u32 = 640;
#[derive(Resource, Default)]
struct Capture(Option<Vec<u8>>);

fn at(node: N, x: f32, y: f32, width: f32, height: f32) -> N {
    node.with_width(Px(width))
        .with_height(Px(height))
        .absolute(UiInsets {
            left: Some(x),
            top: Some(y),
            ..Default::default()
        })
}
fn scene(theme: &mut Theme) -> N {
    let background = Rgba(0.075, 0.082, 0.105, 1.);
    theme.surface = background;
    theme.text = Rgba(0.96, 0.97, 1., 1.);
    // Frame just the wheel of the native HSV editor. Its fields sit beyond
    // the right edge of the share image.
    let hsv = &mut theme.spacing.hsv;
    hsv.wheel_center_x = 250.;
    hsv.wheel_center_y = 250.;
    hsv.wheel_outer_radius = 218.;
    hsv.wheel_inner_radius = 172.;
    hsv.controls_x = 570.;
    N::column([
        at(
            N::label("BBUI").bold().text_size(226.),
            82.,
            130.,
            620.,
            280.,
        ),
        at(
            N::label("Blender-style UI for Bevy").text_size(42.),
            94.,
            400.,
            620.,
            64.,
        ),
        at(
            N::hsv_color("", Rgba(0.16, 0.77, 1., 1.)),
            720.,
            70.,
            880.,
            500.,
        ),
    ])
    .with_rect_fill(background, 0.)
    .with_width(Px(1280.))
    .with_height(Px(640.))
}

fn main() -> Result<(), String> {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..Default::default()
            })
            .set(RenderPlugin {
                render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                    force_fallback_adapter: true,
                    ..Default::default()
                })),
                ..Default::default()
            })
            .disable::<WinitPlugin>()
            .disable::<bevy::pbr::PbrPlugin>(),
    )
    .add_plugins(BbuiPlugin)
    .init_resource::<Capture>();
    app.finish();
    app.cleanup();

    let mut image = Image::new_target_texture(
        TARGET_WIDTH,
        TARGET_HEIGHT,
        TextureFormat::Rgba8UnormSrgb,
        None,
    );
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    let camera = app
        .world_mut()
        .spawn((Camera2d, RenderTarget::Image(target.clone().into())))
        .id();
    app.world_mut()
        .resource_mut::<bbui_render::RenderTargetCamera>()
        .0 = Some(camera);

    let root = WidgetTree::new(scene(&mut app.world_mut().resource_mut()))
        .spawn(app.world_mut(), None)
        .map_err(|e| format!("{e:?}"))?;
    app.world_mut().entity_mut(root).insert(UiLayoutRoot::new(
        camera,
        Rect::new(0., 0., 1280., 640.),
        1.,
    ));
    for _ in 0..12 {
        app.update();
    }
    app.world_mut().spawn(Readback::texture(target)).observe(
        |event: bevy::ecs::observer::On<ReadbackComplete>, mut capture: ResMut<Capture>| {
            capture.0 = Some(event.data.clone());
        },
    );
    let start = Instant::now();
    let pixels = loop {
        app.update();
        if let Some(bytes) = app.world_mut().resource_mut::<Capture>().0.take() {
            break bytes;
        }
        if start.elapsed() > Duration::from_secs(15) {
            return Err("GPU readback timed out".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(
            &pixels,
            TARGET_WIDTH,
            TARGET_HEIGHT,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    if png.len() >= 1_000_000 {
        return Err("Preview exceeds GitHub's file size limit".into());
    }
    std::fs::write(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/site/social-preview.png"),
        png,
    )
    .map_err(|e| e.to_string())
}
