//! Offscreen previews of the settings pattern in both themes.

use super::*;
use bbui::widgets::{WidgetAction, WidgetActionKind, WidgetActionQueue};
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
        .expect("settings GPU capture timed out");
    app.world_mut().despawn(readback);
    bytes
}

fn save_png(path: &std::path::Path, padded: &[u8]) {
    let width = WIDTH as usize;
    let height = HEIGHT as usize;
    let stride = (width * 4).div_ceil(256) * 256;
    let mut pixels = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        pixels.extend_from_slice(&padded[row * stride..row * stride + width * 4]);
    }
    image::save_buffer_with_format(
        path,
        &pixels,
        WIDTH as u32,
        HEIGHT as u32,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("save settings capture");
}

#[test]
#[ignore = "writes docs/visuals/examples/settings-page-{dark,light}.png"]
fn capture_settings_page() {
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
    let mut image = Image::new_target_texture(
        WIDTH as u32,
        HEIGHT as u32,
        TextureFormat::Rgba8UnormSrgb,
        None,
    );
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.world_mut().spawn((
        Camera2d,
        RenderTarget::Image(target.clone().into()),
        IsDefaultUiCamera,
        Window {
            resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
            ..default()
        },
        PrimaryWindow,
    ));
    install_ui(app.world_mut());
    let output =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/visuals/examples");
    std::fs::create_dir_all(&output).expect("create gallery directory");
    for (index, kind) in [ThemeKind::Dark, ThemeKind::Light].into_iter().enumerate() {
        let theme = Theme::new(kind);
        let background = theme.background;
        *app.world_mut().resource_mut::<Theme>() = theme;
        let mut roots = app
            .world_mut()
            .query_filtered::<&mut UiPaint, With<UiLayoutRoot>>();
        for mut paint in roots.iter_mut(app.world_mut()) {
            if let Primitive::RoundedRect { color, .. } = &mut paint.0 {
                *color = background;
            }
        }
        for _ in 0..6 {
            app.update();
        }
        let name = if kind == ThemeKind::Dark {
            "dark"
        } else {
            "light"
        };
        save_png(
            &output.join(format!("settings-page-{name}.png")),
            &read_frame(&mut app, &target, index),
        );
    }

    let Some(frames_dir) = std::env::var_os("BBUI_SETTINGS_CAPTURE_DIR") else {
        return;
    };
    let frames_dir = std::path::PathBuf::from(frames_dir);
    std::fs::create_dir_all(&frames_dir).expect("create settings motion frames directory");
    let mut theme = Theme::new(ThemeKind::Dark);
    theme.motion_scale = 2.5;
    let background = theme.background;
    *app.world_mut().resource_mut::<Theme>() = theme;
    let mut roots = app
        .world_mut()
        .query_filtered::<&mut UiPaint, With<UiLayoutRoot>>();
    for mut paint in roots.iter_mut(app.world_mut()) {
        if let Primitive::RoundedRect { color, .. } = &mut paint.0 {
            *color = background;
        }
    }
    app.world_mut()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::ZERO,
        ));
    for _ in 0..3 {
        app.update();
    }
    let switch_keys = ["project-panel-button", "line-numbers", "soft-wrap"];
    let switches: Vec<_> = switch_keys
        .iter()
        .map(|key| {
            let mut query = app.world_mut().query::<(Entity, &UiKey)>();
            query
                .iter(app.world())
                .find_map(|(entity, candidate)| (candidate.0 == *key).then_some(entity))
                .expect("settings switch mounted")
        })
        .collect();
    let gradient_motion = start_gradient_motion(app.world_mut(), switches[0])
        .expect("start gradient palette rotation");
    let motion_scale = app.world().resource::<Theme>().motion_scale;
    app.world_mut()
        .resource_mut::<MotionPlayer>()
        .set_speed(gradient_motion, motion_scale)
        .expect("compensate capture motion scale");
    let mut gradient_phases = Vec::with_capacity(120);
    for frame in 0..120 {
        if frame % 24 == 0 {
            for &switch in &switches[1..] {
                app.world_mut()
                    .resource_mut::<WidgetActionQueue>()
                    .push(WidgetAction::new(switch, WidgetActionKind::Toggle));
            }
        }
        app.world_mut()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_nanos(16_666_667),
            ));
        app.update();
        assert!(
            app.world()
                .get::<Checkbox>(switches[0])
                .is_some_and(Checkbox::is_checked)
        );
        gradient_phases.push(
            app.world()
                .get::<SwitchVisuals>(switches[0])
                .expect("gradient switch visuals")
                .gradient_phase,
        );
        app.world_mut()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::ZERO,
            ));
        save_png(
            &frames_dir.join(format!("{frame:03}.png")),
            &read_frame(&mut app, &target, frame + 2),
        );
    }
    assert!(gradient_phases[0] < 0.05);
    assert!(
        (0.45..0.55).contains(&gradient_phases[60]),
        "halfway phase: {}",
        gradient_phases[60]
    );
    assert!(
        gradient_phases[118] > 0.95,
        "final phase: {}",
        gradient_phases[118]
    );
}
