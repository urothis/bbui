//! Opt-in, single-window benchmark shared by the EVA and LCARS examples.
use bevy::{
    prelude::*,
    render::{ExtractSchedule, Render, RenderApp, RenderSystems, view::ExtractedWindow},
    window::PrimaryWindow,
};
use std::time::{Duration, Instant};

pub struct WindowBench;

#[derive(Resource)]
struct ExtractStart(Instant);

struct Sample {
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
        render.add_systems(ExtractSchedule, |mut clock: ResMut<ExtractStart>| {
            clock.0 = Instant::now();
        });
        render.add_systems(
            Render,
            (move |windows: Query<&ExtractedWindow>, clock: Res<ExtractStart>| {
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
                    interval: now.duration_since(previous),
                    render: now.duration_since(clock.0),
                    size: (window.physical_width, window.physical_height),
                });
                previous = now;
            })
            .after(RenderSystems::Render)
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
