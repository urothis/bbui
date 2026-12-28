//! Regenerate the repository and website share image with
//! `cargo run --locked -p bbui --example social_preview`.
use bbui::{
    BbuiPlugin,
    widgets::{
        ColorRamp, NodeCategory, NodeGraph, NodeSocket, SocketType, WidgetNode as N, WidgetTree,
    },
};
use bbui_layout::{Rect, UiInsets, UiLayoutRoot, UiLength::Px};
use bbui_style::Rgba;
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
fn scene() -> Result<N, String> {
    let mut graph = NodeGraph::default();
    let tint = graph.add_node_with_category(
        "Tint",
        [505., 82.],
        vec![NodeSocket::output("Color", SocketType::Color)],
        NodeCategory::Color,
    );
    let ramp_node = graph.add_node_with_category(
        "Color Ramp",
        [908., 62.],
        vec![NodeSocket::input("Color", SocketType::Color)],
        NodeCategory::Converter,
    );
    let mix = graph.add_node_with_category(
        "Mix Color",
        [908., 412.],
        vec![NodeSocket::input("Tint", SocketType::Color)],
        NodeCategory::Texture,
    );
    for (node, size) in graph
        .nodes
        .iter_mut()
        .zip([[306., 476.], [308., 296.], [308., 166.]])
    {
        node.size = size;
    }
    for (from, port, to, input) in [(tint, 0, ramp_node, 0), (tint, 0, mix, 0)] {
        graph
            .create_link(from, port, to, input)
            .map_err(|e| format!("{e:?}"))?;
    }
    let mut ramp = ColorRamp::default();
    ramp.set_color(1, Rgba(1., 0.54, 0.07, 1.));
    ramp.set_color(2, Rgba(0.34, 0.16, 1., 1.));
    ramp.add_stop(0.47, Rgba(1., 0.13, 0.49, 1.));
    Ok(N::column([
        at(
            N::node_graph("", graph).with_component(bbui_core::UiZIndex(-32)),
            0.,
            -28.,
            1280.,
            668.,
        ),
        at(
            N::label("BBUI").bold().text_size(164.),
            63.,
            185.,
            435.,
            185.,
        ),
        at(
            N::label("Blender-style UI for Bevy").text_size(31.),
            70.,
            361.,
            430.,
            52.,
        ),
        at(
            N::hsv_color("", Rgba(0.19, 0.81, 0.73, 1.)),
            519.,
            138.,
            278.,
            406.,
        ),
        at(N::color_ramp("Stops", ramp), 922., 126., 280., 219.),
        at(
            N::slider_range("Factor", 0.68, 0., 1., 0.01),
            922.,
            478.,
            280.,
            34.,
        ),
        at(N::checkbox("Clamp", true), 922., 524., 280., 28.),
    ])
    .with_width(Px(1280.))
    .with_height(Px(640.)))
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

    // Stack the editor controls below the wheel for a portrait graph node.
    {
        let mut theme = app.world_mut().resource_mut::<bbui_style::Theme>();
        theme.text = Rgba(0.96, 0.97, 1., 1.);
        theme.text_muted = Rgba(0.73, 0.76, 0.81, 1.);
        theme.surface = Rgba(0.17, 0.18, 0.21, 1.);
        theme.background = Rgba(0.072, 0.078, 0.095, 1.);
        theme.accent = Rgba(0.38, 0.57, 0.94, 1.);
        theme.font_size = 12.;
        let hsv = &mut theme.spacing.hsv;
        hsv.wheel_center_x = 139.;
        hsv.wheel_center_y = 107.;
        hsv.wheel_outer_radius = 102.;
        hsv.wheel_inner_radius = 81.;
        hsv.controls_x = 9.;
        hsv.value_label_y = 215.;
        hsv.value_track_y = 233.;
        hsv.value_track_width_inset = 18.;
        hsv.alpha_label_y = 254.;
        hsv.alpha_track_y = 272.;
        hsv.alpha_track_width_inset = 79.;
        hsv.alpha_field_y = 268.;
        hsv.field_cell_width = 81.;
        hsv.field_first_row_y = 301.;
        hsv.field_second_row_y = 330.;
        hsv.field_hex_y = 359.;
        hsv.field_hex_width_inset = 18.;
        hsv.help_y = 388.;
        let ramp = &mut theme.spacing.color_ramp;
        ramp.track_height = 42.;
        ramp.details_y = 100.;
        ramp.channel_y = 123.;
    }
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

    let root = WidgetTree::new(scene()?)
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
