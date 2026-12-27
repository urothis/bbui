//! Window settings and an opt-in benchmark for the EVA and LCARS examples.
#[cfg(target_os = "linux")]
#[path = "backing.rs"]
mod backing;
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
        resolution: if std::env::var("BBUI_WINDOW_BENCH").as_deref() == Ok("drag") {
            bevy::window::WindowResolution::new(1120, 720)
        } else {
            resolution
        },
        desired_maximum_frame_latency: if cfg!(target_os = "linux") && !baseline {
            std::num::NonZeroU32::new(1)
        } else {
            None
        },
        ..default()
    }
}

pub struct WindowBench;

// GPU timestamps arrive asynchronously. Keep the profiling run separate
// from the ordinary drag benchmark and sample each reported value once.
fn profile_gpu(app: &mut App, start: Instant, seconds: u64) {
    use bevy::diagnostic::DiagnosticsStore;
    use bevy::render::diagnostic::RenderDiagnosticsPlugin;
    use std::collections::BTreeMap;
    let mut samples = BTreeMap::new();
    let mut reported = false;
    app.add_plugins(RenderDiagnosticsPlugin).add_systems(
        Last,
        move |store: Res<DiagnosticsStore>| {
            if reported || start.elapsed().as_secs() < 7 {
                return;
            }
            for diagnostic in store.iter() {
                let path = diagnostic.path().as_str();
                if path.ends_with("/elapsed_gpu")
                    && let Some(m) = diagnostic.measurement()
                {
                    let (last, values) = samples
                        .entry(path.to_owned())
                        .or_insert_with(|| (None, Vec::new()));
                    if *last != Some(m.time) {
                        *last = Some(m.time);
                        values.push(m.value);
                    }
                }
            }
            if start.elapsed().as_secs() >= 7 + seconds {
                reported = true;
                if samples.is_empty() {
                    println!("No GPU timestamp samples available");
                }
                for (name, (_, values)) in &mut samples {
                    values.sort_unstable_by(f64::total_cmp);
                    let p = |n: usize| values[(values.len() * n).div_ceil(100) - 1] * 1000.;
                    println!(
                        "resize {name} n {} median {:.0} p95 {:.0} p99 {:.0} us",
                        values.len(),
                        p(50),
                        p(95),
                        p(99)
                    );
                }
            }
        },
    );
}

#[derive(Resource)]
struct ExtractStart(Instant, UVec2, [Duration; 8]);

#[derive(Resource)]
struct UpdateClock([Instant; 8]);

fn mark<const I: usize>(mut clock: ResMut<UpdateClock>) {
    clock.0[I] = Instant::now();
}

// Bracket the UI sets in the main world. The final interval includes
// waiting for pipelined rendering before extraction.
fn profile_updates(app: &mut App, start: Instant) {
    use bbui_core::UiSystems as Ui;
    app.insert_resource(UpdateClock([start; 8]))
        .add_systems(First, mark::<0>)
        .add_systems(
            Update,
            (
                mark::<1>.after(Ui::TextMeasure).before(Ui::Layout),
                mark::<2>.after(Ui::Layout).before(Ui::Input),
                mark::<3>.after(Ui::Input).before(Ui::LayoutAfterInput),
                mark::<4>
                    .after(Ui::LayoutAfterInput)
                    .before(Ui::StyleAfterInput),
                mark::<5>
                    .after(Ui::StyleAfterInput)
                    .before(Ui::LayoutAfterStyle),
                mark::<6>.after(Ui::LayoutAfterStyle).before(Ui::Text),
            ),
        )
        .add_systems(Last, mark::<7>);
}

// Wall time between scheduled probes. Unrelated work can run inside a bracket.
#[derive(Resource)]
struct Stages {
    starts: [Instant; 7],
    elapsed: [Duration; 7],
}

fn begin<const I: usize>(mut stages: ResMut<Stages>) {
    stages.starts[I] = Instant::now();
}

fn end<const I: usize>(mut stages: ResMut<Stages>) {
    stages.elapsed[I] = stages.starts[I].elapsed();
}

struct Sample {
    update: [Duration; 8],
    resized: bool,
    stages: [Duration; 7],
    requested: bool,
    at: Duration,
    render: Duration,
    size: (u32, u32),
}

// Let the window manager group drag positions before the surface changes.
// Never override the dimensions reported by the OS or scale an old framebuffer.
#[cfg(target_os = "linux")]
fn install_resize_step(app: &mut App, step: u32) {
    app.add_systems(Update, animate_during_resize);
    app.add_systems(
        Startup,
        move |_: bevy::ecs::system::NonSendMarker, primary: Query<Entity, With<PrimaryWindow>>| {
            let Ok(id) = primary.single() else { return };
            bevy::winit::WINIT_WINDOWS.with_borrow(|windows| {
                if let Some(window) = windows.get_window(id) {
                    let mut increment = window.inner_size();
                    increment.width = step;
                    increment.height = step;
                    window.set_resize_increments(Some(increment));
                }
            });
        },
    );
}

// Some window managers take focus during a drag. Keep animating between
// configure events, then restore Bevy's unfocused power policy.
#[cfg(target_os = "linux")]
fn animate_during_resize(
    clock: Res<Time<Real>>,
    mut events: MessageReader<bevy::window::WindowResized>,
    mut settings: ResMut<bevy::winit::WinitSettings>,
    mut saved: Local<Option<(Duration, bevy::winit::UpdateMode)>>,
) {
    if events.read().count() != 0 {
        let now = clock.elapsed();
        saved.get_or_insert((now, settings.unfocused_mode)).0 = now;
        settings.unfocused_mode = bevy::winit::UpdateMode::Continuous;
    } else if let Some((last, mode)) = *saved
        && clock.elapsed().saturating_sub(last) >= Duration::from_millis(150)
    {
        settings.unfocused_mode = mode;
        *saved = None;
    }
}

impl Plugin for WindowBench {
    fn build(&self, app: &mut App) {
        #[cfg(target_os = "linux")]
        if std::env::var_os("DISPLAY").is_some()
            && std::env::var_os("WAYLAND_DISPLAY").is_none()
            && std::env::var_os("WAYLAND_SOCKET").is_none()
            && std::env::var_os("BBUI_RESIZE_STEP").is_none()
            && std::env::var("BBUI_RESIZE_MODE").as_deref() != Ok("direct")
            && std::env::var("BBUI_WINDOW_BENCH").as_deref() != Ok("baseline")
        {
            backing::install(app);
            app.add_systems(Update, animate_during_resize);
        }
        #[cfg(target_os = "linux")]
        if matches!(
            std::env::var("BBUI_WINDOW_BENCH").as_deref(),
            Err(_) | Ok("drag")
        ) && let Ok(raw) = std::env::var("BBUI_RESIZE_STEP")
        {
            match raw.parse::<u32>() {
                Ok(step @ 2..=64) => install_resize_step(app, step),
                _ => warn!("BBUI_RESIZE_STEP must be between 2 and 64 physical pixels"),
            }
        }
        if std::env::var_os("BBUI_WINDOW_BENCH").is_none() {
            return;
        }
        if std::env::var("BBUI_WINDOW_BENCH").as_deref() == Ok("uncapped") {
            app.add_systems(Startup, |mut windows: Query<&mut Window>| {
                for mut window in &mut windows {
                    window.present_mode = bevy::window::PresentMode::AutoNoVsync;
                }
            });
        }
        let external = std::env::var("BBUI_WINDOW_BENCH").as_deref() == Ok("drag");
        let seconds = if external && std::env::var("BBUI_DRAG_SECONDS").as_deref() == Ok("60") {
            60
        } else {
            8
        };
        let origin = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let start = Instant::now();
        app.add_systems(
            Update,
            move |mut windows: Query<&mut Window, With<PrimaryWindow>>,
                  mut exit: MessageWriter<AppExit>| {
                let elapsed = start.elapsed().as_secs_f64();
                if elapsed >= 9. + seconds as f64 {
                    exit.write(AppExit::Success);
                    return;
                }
                if external {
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
        let mut samples = Vec::new();
        profile_updates(app, start);
        if std::env::var_os("BBUI_WINDOW_GPU").is_some() {
            profile_gpu(app, start, seconds);
        }
        let mut phase = "warmup";
        let render = app.sub_app_mut(RenderApp);
        render.insert_resource(ExtractStart(start, UVec2::ZERO, [Duration::ZERO; 8]));
        render.insert_resource(Stages {
            starts: [start; 7],
            elapsed: [Duration::ZERO; 7],
        });
        use bevy::render::renderer::{RenderGraph, RenderGraphSystems};
        render.add_systems(
            RenderGraph,
            (
                begin::<5>
                    .before(RenderGraphSystems::Submit)
                    .after(RenderGraphSystems::Render),
                (end::<5>, begin::<6>)
                    .chain()
                    .after(RenderGraphSystems::Submit)
                    .before(RenderGraphSystems::Finish),
            ),
        );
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
                end::<6>.after(RenderSystems::Render).before(end::<4>),
                end::<4>
                    .after(RenderSystems::Render)
                    .before(RenderSystems::Cleanup),
            ),
        );
        render.add_systems(
            ExtractSchedule,
            |mut clock: ResMut<ExtractStart>,
             update: bevy::render::Extract<Res<UpdateClock>>,
             primary: bevy::render::Extract<Query<&Window, With<PrimaryWindow>>>| {
                if let Ok(window) = primary.single() {
                    clock.1 = window.resolution.physical_size();
                }
                clock.0 = Instant::now();
                let marks = &update.as_ref().0;
                clock.2 = std::array::from_fn(|i| {
                    marks
                        .get(i + 1)
                        .copied()
                        .unwrap_or(clock.0)
                        .duration_since(marks[i])
                });
            },
        );
        render.add_systems(
            Render,
            (move |windows: Query<&ExtractedWindow>,
                   clock: Res<ExtractStart>,
                   device: Res<bevy::render::renderer::RenderDevice>,
                   stages: Res<Stages>| {
                // An inactive backing has no acquired texture. Count one
                // request per frame and reconfiguration on any surface.
                let requested = windows
                    .iter()
                    .any(|w| w.swap_chain_texture_view.is_some() && w.swap_chain_texture.is_none());
                let now = Instant::now();
                let elapsed = now.duration_since(start).as_secs_f64();
                let next = if elapsed < 3. {
                    "warmup"
                } else if elapsed < 7. {
                    "steady"
                } else if elapsed < 7. + seconds as f64 {
                    "resize"
                } else {
                    "settled"
                };
                if phase == "warmup" && windows.iter().any(|w| w.size_changed) {
                    println!(
                        "warmup surface bracket {} us, extraction to request {} us",
                        stages.elapsed[0].as_micros(),
                        now.duration_since(clock.0).as_micros()
                    );
                }
                if next != phase {
                    if external && next == "steady" {
                        println!("Window drag begins in 4 seconds");
                    }
                    if phase != "warmup" {
                        report(phase, &samples, seconds);
                        if external
                            && phase == "resize"
                            && let Some(path) = std::env::var_os("BBUI_DRAG_TRACE")
                            && let Err(error) = write_trace(path, origin, &samples)
                        {
                            error!("Writing resize trace failed: {error}");
                        }
                    }
                    if external
                        && let Some(stats) = device.wgpu_device().generate_allocator_report()
                    {
                        println!(
                            "{next} start wgpu allocated {} reserved {} bytes",
                            stats.total_allocated_bytes, stats.total_reserved_bytes
                        );
                    }
                    samples.clear();
                    phase = next;
                }
                samples.push(Sample {
                    stages: stages.elapsed,
                    update: clock.2,
                    resized: windows.iter().any(|w| w.size_changed),
                    requested,
                    at: now.duration_since(start),
                    render: now.duration_since(clock.0),
                    size: (clock.1.x, clock.1.y),
                });
            })
            .after(end::<4>)
            .before(RenderSystems::Cleanup),
        );
    }
}

// Defer file I/O until after the measured interval. The Python XTest driver
// timestamps injection against the same host clock.
fn write_trace(
    path: std::ffi::OsString,
    origin: Duration,
    samples: &[Sample],
) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = std::io::BufWriter::new(std::fs::File::create_new(path)?);
    for s in samples {
        writeln!(
            file,
            "{} {} {} {}",
            (origin + s.at).as_nanos(),
            s.size.0,
            s.size.1,
            u8::from(s.requested)
        )?;
    }
    file.flush()
}

// Include both phase edges. A surface can be outdated for the rest of a drag,
// so the last successful request may be seconds before the end of the phase.
fn request_gaps(times: &[Duration], span: Duration) -> Vec<Duration> {
    let mut last = Duration::ZERO;
    times
        .iter()
        .copied()
        .chain([span])
        .map(|t| {
            let gap = t - last;
            last = t;
            gap
        })
        .collect()
}

fn report(name: &str, samples: &[Sample], seconds: u64) {
    let (offset, seconds) = if name == "steady" {
        (3, 4)
    } else {
        (7, seconds)
    };
    let span = Duration::from_secs(seconds);
    let times: Vec<_> = samples
        .iter()
        .filter(|s| s.requested)
        .map(|s| s.at - Duration::from_secs(offset))
        .collect();
    let n = times.len();
    let surfaces = samples.iter().filter(|s| s.resized).count();
    let changes = samples
        .windows(2)
        .filter(|s| s[0].size != s[1].size)
        .count();
    let skipped = samples.len() - n;
    let min = samples.iter().map(|s| s.size.0).min().unwrap_or_default();
    let max = samples.iter().map(|s| s.size.0).max().unwrap_or_default();
    let fps = n as f64 / span.as_secs_f64();
    let mut gaps = request_gaps(&times, span);
    let longest = gaps.iter().max().copied().unwrap_or_default();
    let late = gaps.iter().filter(|d| d.as_secs_f64() > 1. / 120.).count();
    gaps.sort_unstable();
    let us = |p: usize| gaps[(gaps.len() * p).div_ceil(100) - 1].as_micros();
    println!(
        "{name} requests: {n} in {seconds}s ({fps:.1}/s), {skipped} skipped, {changes} size changes, {surfaces} surface resizes, width {min}..{max}"
    );
    println!(
        "{name} gaps including edges: median {} us, p95 {} us, p99 {} us, max {} us, over 8.33 ms {late}/{}",
        us(50),
        us(95),
        us(99),
        longest.as_micros(),
        gaps.len()
    );
    if name == "resize" && changes == 0 {
        println!("No size changes observed, resize run invalid");
    }
    for (i, stage) in [
        "surface",
        "acquire",
        "targets",
        "depth",
        "render",
        "submit",
        "finish/present",
    ]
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
    for (i, stage) in [
        "pre",
        "layout",
        "input",
        "scroll",
        "post-input style",
        "hover layout",
        "text through post-update",
        "last/wait",
    ]
    .into_iter()
    .enumerate()
    {
        let mut values: Vec<_> = samples.iter().map(|s| s.update[i]).collect();
        if !values.is_empty() {
            values.sort_unstable();
            println!(
                "{name} {stage} median {} p95 {} max {} us",
                values[values.len() / 2].as_micros(),
                values[values.len() * 95 / 100].as_micros(),
                values[values.len() - 1].as_micros()
            );
        }
    }
    let mut renders: Vec<_> = samples
        .iter()
        .filter(|s| s.requested)
        .map(|s| s.render)
        .collect();
    if !renders.is_empty() {
        renders.sort_unstable();
        let render = renders[(n * 95).div_ceil(100) - 1].as_micros();
        println!("{name} extraction to request p95 {render} us");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    #[test]
    fn repeated_resizes_restore_the_original_unfocused_mode() {
        use bevy::{
            window::WindowResized,
            winit::{UpdateMode, WinitSettings},
        };
        let mut app = App::new();
        let original = WinitSettings::default().unfocused_mode;
        app.init_resource::<Time<Real>>()
            .init_resource::<WinitSettings>()
            .add_message::<WindowResized>()
            .add_systems(Update, animate_during_resize);
        for width in [800., 840.] {
            app.world_mut().write_message(WindowResized {
                window: Entity::PLACEHOLDER,
                width,
                height: 600.,
            });
            app.update();
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(Duration::from_millis(100));
            app.update();
            assert_eq!(
                app.world().resource::<WinitSettings>().unfocused_mode,
                UpdateMode::Continuous
            );
        }
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_millis(50));
        app.update();
        assert_eq!(
            app.world().resource::<WinitSettings>().unfocused_mode,
            original
        );
    }

    #[test]
    fn stalled_drags_include_the_entire_unpresented_tail() {
        let ms = Duration::from_millis;
        assert_eq!(request_gaps(&[], ms(8000)), [ms(8000)]);
        assert_eq!(
            request_gaps(&[ms(5), ms(12)], ms(8000)),
            [ms(5), ms(7), ms(7988)]
        );
    }
}
