//! Window settings and an opt-in benchmark for the EVA and LCARS examples.
use bevy::core_pipeline::core_2d::prepare_core_2d_depth_textures;
use bevy::render::view::{create_surfaces, prepare_view_targets, prepare_windows};
use bevy::{
    prelude::*,
    render::{ExtractSchedule, Render, RenderApp, RenderSystems, view::ExtractedWindow},
    window::PrimaryWindow,
};
use std::time::{Duration, Instant};

/// Limit the queue on Linux, where resizing the Vulkan surface dominated frame time.
/// The benchmark can restore Bevy's default without changing either gallery.
pub fn primary(title: &str, resolution: bevy::window::WindowResolution) -> Window {
    let baseline = std::env::var("BBUI_WINDOW_BENCH").as_deref() == Ok("baseline");
    Window {
        title: title.into(),
        resolution,
        desired_maximum_frame_latency: if cfg!(target_os = "linux") && !baseline {
            std::num::NonZeroU32::new(1)
        } else {
            None
        },
        ..default()
    }
}

pub struct WindowBench;

#[derive(Resource)]
struct ExtractStart(Instant);

// Wall time between scheduled probes. Unrelated work can run inside a bracket.
#[derive(Resource)]
struct Stages {
    starts: [Instant; 5],
    elapsed: [Duration; 5],
}

fn begin<const I: usize>(mut stages: ResMut<Stages>) {
    stages.starts[I] = Instant::now();
}

fn end<const I: usize>(mut stages: ResMut<Stages>) {
    stages.elapsed[I] = stages.starts[I].elapsed();
}

struct Sample {
    resized: bool,
    stages: [Duration; 5],
    interval: Duration,
    render: Duration,
    size: (u32, u32),
}

impl Plugin for WindowBench {
    fn build(&self, app: &mut App) {
        if std::env::var_os("BBUI_WINDOW_BENCH").is_none() {
            return;
        }
        if std::env::var("BBUI_WINDOW_BENCH").as_deref() == Ok("uncapped") {
            app.add_systems(
                Startup,
                |mut windows: Query<&mut Window, With<PrimaryWindow>>| {
                    if let Ok(mut window) = windows.single_mut() {
                        window.present_mode = bevy::window::PresentMode::AutoNoVsync;
                    }
                },
            );
        }
        let start = Instant::now();
        app.add_systems(
            Update,
            move |mut windows: Query<&mut Window, With<PrimaryWindow>>,
                  mut exit: MessageWriter<AppExit>| {
                let elapsed = start.elapsed().as_secs_f64();
                if elapsed >= 17. {
                    exit.write(AppExit::Success);
                    return;
                }
                if let Ok(mut window) = windows.single_mut() {
                    // Four two-second sweeps at up to 120 size requests per second.
                    let tick = ((elapsed - 7.).clamp(0., 8.) * 120.) as u32;
                    let offset = (tick % 240).min(240 - tick % 240) as f32;
                    let size = Vec2::new(1120. - 4. * offset, 720. + 2. * offset);
                    if window.resolution.size() != size {
                        window.resolution.set(size.x, size.y);
                    }
                }
            },
        );
        let mut previous = start;
        let mut samples = Vec::new();
        let mut phase = "warmup";
        let render = app.sub_app_mut(RenderApp);
        render.insert_resource(ExtractStart(start));
        render.insert_resource(Stages {
            starts: [start; 5],
            elapsed: [Duration::ZERO; 5],
        });
        render.add_systems(
            Render,
            (
                begin::<0>.before(create_surfaces),
                end::<0>.after(create_surfaces).before(begin::<1>),
                begin::<1>.before(prepare_windows),
                end::<1>.after(prepare_windows).before(begin::<2>),
                begin::<2>.before(prepare_view_targets),
                end::<2>.after(prepare_view_targets).before(begin::<3>),
                begin::<3>.before(prepare_core_2d_depth_textures),
                end::<3>
                    .after(prepare_core_2d_depth_textures)
                    .before(begin::<4>),
                begin::<4>
                    .after(RenderSystems::Prepare)
                    .before(RenderSystems::Render),
                end::<4>
                    .after(RenderSystems::Render)
                    .before(RenderSystems::Cleanup),
            ),
        );
        render.add_systems(ExtractSchedule, |mut clock: ResMut<ExtractStart>| {
            clock.0 = Instant::now();
        });
        render.add_systems(
            Render,
            (move |windows: Query<&ExtractedWindow>,
                   clock: Res<ExtractStart>,
                   stages: Res<Stages>| {
                let Ok(window) = windows.single() else { return };
                // Bevy retains the acquired view and takes the texture on present.
                if window.swap_chain_texture_view.is_none() || window.swap_chain_texture.is_some() {
                    return;
                }
                let now = Instant::now();
                let elapsed = now.duration_since(start).as_secs_f64();
                let next = if elapsed < 3. {
                    "warmup"
                } else if elapsed < 7. {
                    "steady"
                } else if elapsed < 15. {
                    "resize"
                } else {
                    "settled"
                };
                if next != phase {
                    if phase != "warmup" {
                        report(phase, &mut samples);
                    }
                    samples.clear();
                    phase = next;
                }
                samples.push(Sample {
                    stages: stages.elapsed,
                    resized: window.size_changed,
                    interval: now.duration_since(previous),
                    render: now.duration_since(clock.0),
                    size: (window.physical_width, window.physical_height),
                });
                previous = now;
            })
            .after(end::<4>)
            .before(RenderSystems::Cleanup),
        );
    }
}

fn report(name: &str, samples: &mut [Sample]) {
    if samples.is_empty() {
        return;
    }
    let n = samples.len();
    let changes = samples
        .windows(2)
        .filter(|w| w[0].size != w[1].size)
        .count();
    let min = samples.iter().map(|s| s.size.0).min().unwrap_or_default();
    let max = samples.iter().map(|s| s.size.0).max().unwrap_or_default();
    let fps = n as f64
        / samples
            .iter()
            .map(|s| s.interval)
            .sum::<Duration>()
            .as_secs_f64();
    let late = samples
        .iter()
        .filter(|s| s.interval.as_secs_f64() > 1. / 120.)
        .count();
    for (i, stage) in ["surface", "acquire", "targets", "depth", "render"]
        .into_iter()
        .enumerate()
    {
        // The configuration system is usually skipped for unchanged sizes.
        let mut values: Vec<_> = samples
            .iter()
            .filter(|s| i != 0 || s.resized)
            .map(|s| s.stages[i])
            .collect();
        if values.is_empty() {
            continue;
        }
        values.sort_unstable();
        let us = |p: usize| values[(values.len() * p).div_ceil(100) - 1].as_micros();
        println!(
            "{name} {stage} bracket median {} us, p95 {} us",
            us(50),
            us(95)
        );
    }
    samples.sort_unstable_by_key(|s| s.render);
    let render = samples[(n * 95).div_ceil(100) - 1].render.as_micros();
    samples.sort_unstable_by_key(|s| s.interval);
    let us = |p: usize| samples[(n * p).div_ceil(100) - 1].interval.as_micros();
    println!(
        "{name} present request intervals: {fps:.1} fps, median {} us, p95 {} us, p99 {} us, max {} us, over 8.33 ms {late}/{n}, {changes} size changes, width {min}..{max}, extraction to request p95 {render} us",
        us(50),
        us(95),
        us(99),
        us(100)
    );
}
