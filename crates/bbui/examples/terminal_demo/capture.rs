//! Native offscreen capture. No browser or display server is required.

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
    window::{ExitCondition, WindowPlugin, WindowResolution},
    winit::WinitPlugin,
};
use std::{
    thread,
    time::{Duration, Instant},
};

#[test]
#[ignore = "runs BBUI's full input bridge with a native Vulkan adapter"]
fn terminal_demo_routes_control_key_from_focused_view() -> Result<(), String> {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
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
            .disable::<bevy::log::LogPlugin>()
            .disable::<bevy::pbr::PbrPlugin>(),
    );
    app.add_plugins(BbuiPlugin);
    app.finish();
    app.cleanup();
    let window = app
        .world_mut()
        .spawn((
            Window {
                resolution: WindowResolution::new(1100, 720),
                ..default()
            },
            PrimaryWindow,
        ))
        .id();
    install_demo(app.world_mut())?;
    app.update();
    let host = {
        let mut query = app.world_mut().query::<(Entity, &UiKey, &TerminalView)>();
        query
            .iter(app.world())
            .find_map(|(entity, key, _)| (key.0 == "terminal:viewport").then_some(entity))
            .ok_or("terminal host missing")?
    };
    let resizes: Vec<_> = app
        .world_mut()
        .resource_mut::<bbui::terminal::TerminalResizeQueue>()
        .drain()
        .collect();
    if !resizes
        .iter()
        .any(|(entity, columns, rows)| *entity == host && *columns > 0 && *rows > 0)
    {
        return Err("terminal viewport did not publish its PTY size".into());
    }
    app.world_mut()
        .resource_mut::<bbui_core::UiInputQueue>()
        .push(bbui_core::UiInputEvent::PointerButton {
            window,
            button: bbui_core::UiPointerButton::Primary,
            pressed: true,
            position: [20.0, 70.0],
            time_seconds: 1.0,
        });
    app.update();
    if app
        .world()
        .resource::<UiFocus>()
        .state(window)
        .and_then(|state| state.focused)
        != Some(host)
    {
        return Err("pointer did not focus the terminal viewport".into());
    }
    app.world_mut()
        .resource_mut::<bbui_core::UiInputQueue>()
        .push(bbui_core::UiInputEvent::Key {
            window,
            key: bbui_core::UiKeyCode::Character('d'),
            pressed: true,
            repeat: false,
            modifiers: bbui_core::UiModifiers {
                control: true,
                ..Default::default()
            },
        });
    app.update();
    let output: Vec<_> = app
        .world_mut()
        .resource_mut::<bbui::terminal::TerminalInputQueue>()
        .drain()
        .collect();
    if output != vec![(host, vec![4])] {
        return Err(format!("unexpected terminal input: {output:?}"));
    }
    app.world_mut()
        .resource_mut::<bbui_core::UiInputQueue>()
        .push(bbui_core::UiInputEvent::Key {
            window,
            key: bbui_core::UiKeyCode::Tab,
            pressed: true,
            repeat: false,
            modifiers: bbui_core::UiModifiers::default(),
        });
    app.update();
    let output: Vec<_> = app
        .world_mut()
        .resource_mut::<bbui::terminal::TerminalInputQueue>()
        .drain()
        .collect();
    if output != vec![(host, vec![b'\t'])] {
        return Err(format!("Tab did not reach the terminal: {output:?}"));
    }
    if app
        .world()
        .resource::<UiFocus>()
        .state(window)
        .and_then(|state| state.focused)
        != Some(host)
    {
        return Err("Tab unexpectedly moved focus away from the terminal".into());
    }
    Ok(())
}

const WIDTH: u32 = 1100;
const HEIGHT: u32 = 720;

#[derive(Resource, Default)]
struct Captured(Option<Vec<u8>>);

fn save_png(path: &std::path::Path, padded: &[u8]) -> Result<(), String> {
    let stride = (WIDTH as usize * 4).div_ceil(256) * 256;
    let mut pixels = Vec::with_capacity(WIDTH as usize * HEIGHT as usize * 4);
    for row in 0..HEIGHT as usize {
        let start = row * stride;
        let end = start + WIDTH as usize * 4;
        let Some(bytes) = padded.get(start..end) else {
            return Err("GPU readback was shorter than expected".into());
        };
        pixels.extend_from_slice(bytes);
    }
    image::save_buffer_with_format(
        path,
        &pixels,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|error| format!("save terminal screenshot: {error}"))
}

#[test]
#[ignore = "writes docs/screenshots/terminal-demo.png using Bevy's native offscreen renderer"]
fn capture_terminal_demo() -> Result<(), String> {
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
            .disable::<bevy::log::LogPlugin>()
            .disable::<bevy::pbr::PbrPlugin>(),
    )
    .add_plugins(BbuiPlugin)
    .insert_resource(Theme::new(ThemeKind::Dark))
    .init_resource::<Captured>();
    app.finish();
    app.cleanup();
    let mut image = Image::new_target_texture(WIDTH, HEIGHT, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.world_mut().spawn((
        Camera2d,
        RenderTarget::Image(image.clone().into()),
        IsDefaultUiCamera,
        Window {
            resolution: WindowResolution::new(WIDTH, HEIGHT),
            ..default()
        },
        PrimaryWindow,
    ));
    install_demo(app.world_mut())?;
    for _ in 0..5 {
        app.update();
    }
    app.world_mut().spawn(Readback::texture(image)).observe(
        |completed: bevy::ecs::observer::On<ReadbackComplete>, mut captured: ResMut<Captured>| {
            captured.0 = Some(completed.data.clone());
        },
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline && app.world().resource::<Captured>().0.is_none() {
        app.update();
        thread::sleep(Duration::from_millis(5));
    }
    let bytes = app
        .world_mut()
        .resource_mut::<Captured>()
        .0
        .take()
        .ok_or("terminal GPU capture timed out")?;
    let output = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/screenshots/terminal-demo.png");
    let Some(parent) = output.parent() else {
        return Err("terminal screenshot path has no parent".into());
    };
    std::fs::create_dir_all(parent)
        .map_err(|error| format!("create screenshot directory: {error}"))?;
    save_png(&output, &bytes)
}

#[test]
#[ignore = "requires a Vulkan adapter with timestamp-query support"]
fn benchmark_terminal_gpu_pass() -> Result<(), String> {
    for (columns, rows) in [(120_usize, 40_usize), (240, 80)] {
        let width = (columns as f32 * 9.64).ceil() as u32;
        let height = (rows as f32 * 20.0) as u32;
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
                .disable::<bevy::log::LogPlugin>()
                .disable::<bevy::pbr::PbrPlugin>(),
        )
        .add_plugins(BbuiPlugin)
        .add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin);
        app.finish();
        app.cleanup();
        let mut target =
            Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
        target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let target = app.world_mut().resource_mut::<Assets<Image>>().add(target);
        let window = app
            .world_mut()
            .spawn((
                Camera2d,
                RenderTarget::Image(target.into()),
                IsDefaultUiCamera,
                Window {
                    resolution: WindowResolution::new(width, height),
                    ..default()
                },
                PrimaryWindow,
            ))
            .id();
        let mut terminal =
            Terminal::new(columns, rows).map_err(|error| format!("terminal size: {error:?}"))?;
        let line = format!(
            "\x1b[32m{:width$}\x1b[0m\r\n",
            "The quick brown fox jumps over the lazy dog",
            width = columns - 1
        );
        terminal.feed(line.repeat(rows).as_bytes());
        app.world_mut().spawn((
            UiNode,
            UiFocusable,
            TerminalView::new(
                terminal,
                CellMetrics {
                    width: 9.64,
                    height: 20.0,
                },
                16.0,
            ),
            bbui_layout::UiLayoutResult {
                window,
                rect: bbui_layout::Rect::new(0.0, 0.0, columns as f32 * 9.64, rows as f32 * 20.0),
                clip: None,
                z: 0,
                content_size: [columns as f32 * 9.64, rows as f32 * 20.0],
                dpi_scale: 1.0,
            },
        ));
        let mut samples = Vec::new();
        for frame in 0..30 {
            app.update();
            thread::sleep(Duration::from_millis(4));
            if frame < 8 {
                continue;
            }
            let store = app.world().resource::<bevy::diagnostic::DiagnosticsStore>();
            if let Some(value) = store
                .iter()
                .find(|diagnostic| diagnostic.path().as_str() == "render/ui/elapsed_gpu")
                .and_then(|diagnostic| diagnostic.value())
            {
                samples.push(value);
            }
        }
        if samples.is_empty() {
            return Err("no GPU timestamp samples were recorded".into());
        }
        samples.sort_by(f64::total_cmp);
        let median = samples[samples.len() / 2];
        println!(
            "{columns}x{rows}: UI GPU pass median {median:.3} ms over {} software-Vulkan samples",
            samples.len()
        );
    }
    Ok(())
}
