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

#[derive(Resource, Default)]
struct Frame(Option<Vec<u8>>);

#[allow(clippy::expect_used)]
fn read_frame(app: &mut App, target: &Handle<Image>) -> Vec<u8> {
    app.world_mut().resource_mut::<Frame>().0 = None;
    let readback = app
        .world_mut()
        .spawn(Readback::texture(target.clone()))
        .observe(
            move |completed: bevy::ecs::observer::On<ReadbackComplete>,
                  mut frames: ResMut<Frame>| {
                frames.0 = Some(completed.data.clone());
            },
        )
        .id();
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline && app.world().resource::<Frame>().0.is_none() {
        app.update();
        thread::sleep(Duration::from_millis(5));
    }
    let bytes = app
        .world()
        .resource::<Frame>()
        .0
        .as_ref()
        .cloned()
        .expect("console GPU capture timed out");
    app.world_mut().despawn(readback);
    bytes
}

#[allow(clippy::expect_used)]
fn unpack(padded: &[u8]) -> Vec<u8> {
    unpack_dimensions(padded, WIDTH, HEIGHT)
}
fn unpack_dimensions(padded: &[u8], width: u32, height: u32) -> Vec<u8> {
    let row = width as usize * 4;
    let stride = row.div_ceil(256) * 256;
    assert_eq!(padded.len(), stride * height as usize);
    padded
        .chunks_exact(stride)
        .flat_map(|line| line[..row].iter().copied())
        .collect()
}

fn verify_console(pixels: &[u8]) {
    // Probe the inside cutouts, outside corners, and separated bands in the 800×600 fixture.
    let lit = |x: usize, y: usize| pixels[(y * WIDTH as usize + x) * 4 + 2] > 100;
    for y in [112, 238] {
        assert!(lit(90, y) && !lit(115, y), "inner elbow at {y}");
    }
    for y in [180, 189] {
        assert!(!lit(10, y) && lit(88, y), "outer elbow at {y}");
    }
    assert!(lit(260, 177) && !lit(260, 184) && lit(260, 192));
    let rgb = |x: usize, y: usize| {
        let start = (y * WIDTH as usize + x) * 4;
        &pixels[start..start + 3]
    };
    // The two index marks sit inside a black recess between thinner rules.
    assert!(!lit(420, 185) && lit(438, 185) && lit(455, 185));
    assert!(rgb(438, 185)[2] > rgb(438, 185)[0]);
    assert!(rgb(455, 185)[0] > rgb(455, 185)[2]);
    // Sample the cap and the field away from the key captions.
    for (x, checked) in [(152, true), (314, false), (476, true)] {
        assert!(!lit(x + 1, 484) && lit(x + 10, 501));
        let fill = rgb(x + 10, 501);
        assert_eq!(fill[0] > fill[2], checked);
    }
    // The report starts below the junction. Check for ink in each telemetry
    // column and in the right-aligned title, status line and footer.
    let has_ink = |x: usize, y: usize, w: usize, h: usize| {
        (y..y + h).any(|row| (x..x + w).any(|col| lit(col, row)))
    };
    for col in 0..6 {
        for row in 0..5 {
            assert!(has_ink(151 + 106 * col, 84 + 17 * row, 60, 13));
        }
    }
    assert!(!has_ink(160, 20, 280, 40));
    assert!(has_ink(720, 20, 60, 40));
    assert!(has_ink(670, 204, 90, 28));
    assert!(has_ink(670, 550, 90, 40));
    for y in [312, 407, 480, 561] {
        assert!(lit(22, y), "missing rail button at {y}");
    }
}

#[allow(clippy::expect_used)]
fn save_png(path: &std::path::Path, pixels: &[u8]) {
    image::save_buffer_with_format(
        path,
        pixels,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("save console capture");
}

#[test]
#[ignore = "run explicitly to write docs/lcars/console.png"]
#[allow(clippy::expect_used)]
fn capture_console() {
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
                    force_fallback_adapter: false,
                    ..default()
                })),
                ..default()
            })
            .disable::<WinitPlugin>()
            .disable::<bevy::pbr::PbrPlugin>(),
    )
    .add_plugins((BbuiPlugin, LcarsPlugin))
    .init_resource::<Frame>();
    app.finish();
    app.cleanup();
    let deck_case = std::env::var_os("BBUI_LCARS_FRAMES")
        .map(|_| "wide".to_owned())
        .or_else(|| std::env::var("BBUI_LCARS_DECK").ok());
    let (width, height) = match deck_case.as_deref() {
        Some("compact") => (640, 960),
        Some("wide") => (1120, 720),
        _ => (WIDTH, HEIGHT),
    };
    let mut target = Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
    target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(target);
    app.world_mut().spawn((
        Camera2d,
        RenderTarget::Image(target.clone().into()),
        IsDefaultUiCamera,
        Window {
            resolution: WindowResolution::new(width, height),
            ..default()
        },
        PrimaryWindow,
    ));
    if let Some(case) = deck_case {
        capture_deck(&mut app, &target, width, height, &case);
        return;
    }
    install_sample(app.world_mut()).expect("mount console");
    for _ in 0..5 {
        app.update();
    }
    let pixels = unpack(&read_frame(&mut app, &target));
    verify_console(&pixels);
    let directory = std::env::var_os("BBUI_LCARS_CAPTURE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/lcars")
        });
    std::fs::create_dir_all(&directory).expect("create capture directory");
    let output = directory.join("console.png");
    save_png(&output, &pixels);
    let root = app.world().resource::<PanelRoot>().0;
    geometry::gallery()
        .expect("gallery")
        .reconcile(app.world_mut(), root)
        .expect("replace console");
    for _ in 0..5 {
        app.update();
    }
    let pixels = unpack(&read_frame(&mut app, &target));
    save_png(&output.with_file_name("geometry.png"), &pixels);
    telemetry::gallery()
        .expect("telemetry")
        .reconcile(app.world_mut(), root)
        .expect("replace gallery");
    for _ in 0..5 {
        app.update();
    }
    let pixels = unpack(&read_frame(&mut app, &target));
    let rgb = |x: usize, y: usize| {
        let offset = (y * WIDTH as usize + x) * 4;
        &pixels[offset..offset + 3]
    };
    // Active and inactive cells, low-channel warning and the two layers
    // of the first stacked column, all away from text and segment gaps.
    assert!(rgb(420, 153)[2] > 150 && rgb(640, 153)[2] < 100);
    assert!(rgb(150, 188)[2] > rgb(150, 188)[0]);
    assert!(rgb(150, 252)[0] > rgb(150, 252)[2] && rgb(300, 252)[0] < 100);
    assert!(rgb(35, 500)[2] > rgb(35, 500)[0]);
    assert!(rgb(35, 470)[0] > rgb(35, 470)[2]);
    save_png(&output.with_file_name("telemetry.png"), &pixels);

    archive::gallery()
        .expect("archive")
        .reconcile(app.world_mut(), root)
        .expect("mount archive");
    for _ in 0..5 {
        app.update();
    }
    let pixels = unpack(&read_frame(&mut app, &target));
    let rgb = |x: usize, y: usize| {
        let start = (y * WIDTH as usize + x) * 4;
        &pixels[start..start + 3]
    };
    assert!(rgb(540, 200)[2] > 150 && rgb(715, 315)[0] > 200);
    // Both viewports still show text in their last visible row.
    for (left, top) in [(38, 515), (524, 530)] {
        assert!((top..top + 16).any(|y| (left..left + 40).any(|x| rgb(x, y)[2] > 150)));
    }
    save_png(&output.with_file_name("archive.png"), &pixels);

    // Keep the native loading track stationary for a repeatable capture.
    app.world_mut().insert_resource(UiReducedMotion(true));
    operations::gallery()
        .expect("operations")
        .reconcile(app.world_mut(), root)
        .expect("mount");
    for _ in 0..5 {
        app.update();
    }
    let pixels = unpack(&read_frame(&mut app, &target));
    let red = |x: usize, y: usize| pixels[(y * WIDTH as usize + x) * 4];
    assert!(red(480, 395) > 180 && red(560, 395) < 100);
    assert!(red(50, 499) > 180 && red(320, 499) < 100);
    save_png(&output.with_file_name("operations.png"), &pixels);
    app.world_mut().init_resource::<operations::Operations>();
    activate(app.world_mut(), "RESET VIEW");
    operations::update(app.world_mut()).expect("confirmation");
    for _ in 0..5 {
        app.update();
    }
    let pixels = unpack(&read_frame(&mut app, &target));
    // Both modal actions sit above the dimmed station.
    save_png(&output.with_file_name("confirmation.png"), &pixels);
    // Intrinsic button widths vary with font metrics. Check each actual
    // action surface, excluding the glyphs and rounded corners.
    let world = app.world_mut();
    let mut previous_right = 0.;
    for caption in ["CANCEL", "RESET"] {
        let rect = world
            .query::<(&bbui_widgets::Button, &bbui_layout::UiLayoutResult)>()
            .iter(world)
            .find(|(button, _)| button.label == caption)
            .expect("modal action")
            .1
            .rect;
        assert!(rect.x >= previous_right && rect.width >= 40. && rect.height >= 24.);
        previous_right = rect.x + rect.width;
        let x = (rect.x + 6.) as usize;
        let y = (rect.y + rect.height / 2.) as usize;
        assert!(
            pixels[(y * WIDTH as usize + x) * 4] > 200,
            "{caption} is dimmed"
        );
    }
    let world = app.world_mut();
    let window = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
        .expect("window");
    assert!(bbui::modal::dismiss_dialog(world, window));
    world.remove_resource::<operations::Operations>();
    let diagnostics = diagnostics::Diagnostics::default();
    diagnostics
        .gallery()
        .expect("instruments")
        .reconcile(world, root)
        .expect("mount");
    world.insert_resource(diagnostics);
    for _ in 0..5 {
        app.update();
    }
    let pixels = unpack(&read_frame(&mut app, &target));
    let blue = |x: usize, y: usize| pixels[(y * WIDTH as usize + x) * 4 + 2];
    assert!(blue(40, 75) > 150 && (410..430).any(|x| blue(x, 330) > 150));
    assert!((124..150).any(|y| blue(333, y) > 160));
    assert!((130..139).any(|x| blue(x, 192) > 150));
    save_png(&output.with_file_name("diagnostics.png"), &pixels);
    activate(app.world_mut(), "RED");
    diagnostics::update(app.world_mut()).expect("alert");
    for _ in 0..5 {
        app.update();
    }
    let pixels = unpack(&read_frame(&mut app, &target));
    let offset = (75 * WIDTH as usize + 40) * 4;
    assert!(pixels[offset] > 180 && pixels[offset + 2] < 100);
    save_png(&output.with_file_name("red-alert.png"), &pixels);
    app.world_mut()
        .remove_resource::<diagnostics::Diagnostics>();
    app.world_mut().insert_resource(UiReducedMotion(false));

    controls::gallery()
        .expect("control gallery")
        .reconcile(app.world_mut(), root)
        .expect("mount controls");
    for _ in 0..5 {
        app.update();
    }
    let pixels = unpack(&read_frame(&mut app, &target));
    let rgb = |x: usize, y: usize| {
        let start = (y * WIDTH as usize + x) * 4;
        &pixels[start..start + 3]
    };
    // Capsule cutout, colored command banks, selected radio and scan mode.
    assert_eq!(rgb(79, 198), &[0, 0, 0]);
    assert!(rgb(100, 216)[0] > rgb(100, 216)[2]);
    assert!(rgb(450, 216)[0] > rgb(450, 216)[2]);
    assert!(rgb(551, 202)[0] > 150 && rgb(551, 241)[0] < 100);
    assert!(rgb(465, 364)[0] > 150 && rgb(412, 364)[0] < 100);
    // Active gain and band spans have different left bounds.
    assert!(rgb(170, 414)[0] > 150 && rgb(170, 464)[0] < 100);
    assert!(rgb(400, 464)[0] > 150 && rgb(620, 464)[0] < 100);
    // Dark caption ink belongs in the lower-right quadrant of the first key.
    let has_ink = |left: usize, top: usize| {
        (top..top + 10).any(|y| (left..left + 30).any(|x| rgb(x, y)[0] < 100))
    };
    assert!(has_ink(173, 210) && !has_ink(105, 210));
    assert!(rgb(130, 288)[0] > 150 && rgb(130, 565)[2] > 150);
    save_png(&output.with_file_name("controls.png"), &pixels);
}

#[allow(clippy::expect_used)]
fn capture_deck(app: &mut App, target: &Handle<Image>, width: u32, height: u32, case: &str) {
    use deck::Page::*;
    deck::install(app.world_mut()).expect("deck");
    app.world_mut().insert_resource(UiReducedMotion(true));
    let motion = std::env::var_os("BBUI_LCARS_FRAMES").map(std::path::PathBuf::from);
    if motion.is_none() && std::env::var_os("BBUI_LCARS_BENCH").is_some() {
        app.world_mut().insert_resource(UiReducedMotion(false));
        measure_render(app);
        return;
    }
    let dir = motion.clone().unwrap_or_else(|| {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/lcars")
    });
    for (page, label) in [
        (Science, "science"),
        (Controls, "controls"),
        (Archive, "archive"),
        (Operations, "operations"),
        (Telemetry, "telemetry"),
        (Diagnostics, "diagnostics"),
        (Geometry, "geometry"),
    ] {
        let world = app.world_mut();
        let key = world
            .query::<(Entity, &deck::Page)>()
            .iter(world)
            .find(|(_, p)| **p == page)
            .expect("rail key")
            .0;
        world
            .resource_mut::<WidgetEventQueue>()
            .0
            .push(WidgetEvent::Activated { target: key });
        deck::update(world).expect("navigate");
        assert_eq!(world.resource::<deck::Deck>().page, page);
        for _ in 0..5 {
            app.update();
        }
        if page == Science {
            verify_keyboard(app);
        }
        let bytes = read_frame(app, target);
        let pixels = unpack_dimensions(&bytes, width, height);
        assert!(pixels.chunks_exact(4).filter(|p| p[0] > 80).count() > 2000);
        if case == "wide"
            || (case == "compact" && matches!(page, Science | Archive | Controls))
            || (case == "normal" && page == Operations)
        {
            image::save_buffer(
                dir.join(format!("deck-{case}-{label}.png")),
                &pixels,
                width,
                height,
                image::ColorType::Rgba8,
            )
            .expect("save");
        }
        if page == Diagnostics {
            if let Some(dir) = &motion {
                // Step the host clock independently of render and GPU readback latency.
                app.world_mut().insert_resource(UiReducedMotion(false));
                const FPS: usize = 60;
                for frame in 0..12 * FPS {
                    if frame % (2 * FPS) == 0 {
                        let keys: &[&str] = match frame / FPS {
                            4 => &["VOYAGER", "B   223"],
                            6 => &["DS9", "C   311"],
                            8 => &["YELLOW", "ARRAY"],
                            10 => &["RED", "A   051"],
                            _ => &[],
                        };
                        for key in keys {
                            activate(app.world_mut(), key);
                        }
                    }
                    app.world_mut()
                        .resource_mut::<Time>()
                        .advance_by(Duration::from_secs_f64(1. / FPS as f64));
                    deck::update(app.world_mut()).expect("step diagnostics");
                    app.update();
                    let pixels = unpack_dimensions(&read_frame(app, target), width, height);
                    std::fs::write(dir.join(format!("{frame:03}.rgba")), pixels)
                        .expect("write animation frame");
                }
                app.world_mut().insert_resource(UiReducedMotion(true));
            }
        }
    }
}
#[allow(clippy::expect_used)]
fn activate(world: &mut World, caption: &str) {
    let target = world
        .query::<(Entity, &bbui_widgets::Button)>()
        .iter(world)
        .find(|(_, b)| b.label == caption)
        .expect("button")
        .0;
    world
        .resource_mut::<WidgetEventQueue>()
        .0
        .push(WidgetEvent::Activated { target });
}

#[allow(clippy::expect_used)]
fn verify_keyboard(app: &mut App) {
    use bbui_core::{UiInputEvent, UiInputQueue, UiKeyCode, UiModifiers};
    let world = app.world_mut();
    let window = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
        .expect("window");
    let first = world
        .query::<(Entity, &deck::Page)>()
        .iter(world)
        .find(|(_, p)| **p == deck::Page::Science)
        .expect("science")
        .0;
    world.resource_mut::<UiFocus>().state_mut(window).focused = Some(first);
    for (key, shift, expected) in [
        (UiKeyCode::Tab, false, deck::Page::Controls),
        (UiKeyCode::Tab, true, deck::Page::Science),
    ] {
        for pressed in [true, false] {
            app.world_mut()
                .resource_mut::<UiInputQueue>()
                .push(UiInputEvent::Key {
                    window,
                    key,
                    pressed,
                    repeat: false,
                    modifiers: UiModifiers { shift, ..default() },
                });
        }
        app.update();
        let focused = app
            .world()
            .resource::<UiFocus>()
            .state(window)
            .and_then(|s| s.focused)
            .expect("focus");
        assert_eq!(app.world().get::<deck::Page>(focused), Some(&expected));
        assert!(bbui_core::is_interactable(app.world(), focused));
        assert!(
            app.world()
                .get::<bbui_core::UiAccessibleName>(focused)
                .is_some()
        );
        for pressed in [true, false] {
            app.world_mut()
                .resource_mut::<UiInputQueue>()
                .push(UiInputEvent::Key {
                    window,
                    key: UiKeyCode::Enter,
                    pressed,
                    repeat: false,
                    modifiers: default(),
                });
        }
        app.update();
        deck::update(app.world_mut()).expect("keyboard activation");
        assert_eq!(app.world().resource::<deck::Deck>().page, expected);
    }
}
#[allow(clippy::expect_used)]
fn measure_render(app: &mut App) {
    use bevy::render::{render_resource::PollType, renderer::RenderDevice};
    // A device wait only covers the current frame when rendering is synchronous.
    assert!(app.get_sub_app(bevy::render::RenderApp).is_some());
    let device = app.world().resource::<RenderDevice>().clone();
    let world = app.world_mut();
    let mut pages = deck::STATIONS.map(|(page, _, _)| page);
    // Finish each cycle on the animated station.
    let scan = pages
        .iter()
        .position(|page| *page == deck::Page::Diagnostics)
        .expect("scan");
    pages.rotate_left(scan + 1);
    let stations = pages.map(|page| {
        world
            .query::<(Entity, &deck::Page)>()
            .iter(world)
            .find(|(_, p)| **p == page)
            .expect("station")
            .0
    });
    let palette = ["VOYAGER", "DS9", "FILMS", "YELLOW", "RED", "NORMAL"].map(|label| {
        world
            .query::<(Entity, &bbui_widgets::Button)>()
            .iter(world)
            .find(|(_, button)| button.label == label)
            .expect("preset or alert")
            .0
    });
    let step = Duration::from_secs_f64(1. / 120.);
    let mut tick = |activation: Option<Entity>| {
        let world = app.world_mut();
        world.resource_mut::<Time>().advance_by(step);
        if let Some(target) = activation {
            world
                .resource_mut::<WidgetEventQueue>()
                .0
                .push(WidgetEvent::Activated { target });
        }
        let start = Instant::now();
        deck::update(world).expect("console update");
        let host = start.elapsed();
        app.update();
        let submitted = start.elapsed();
        device
            .poll(PollType::wait_indefinitely())
            .expect("GPU completion");
        let complete = start.elapsed();
        if let Some(target) = activation {
            let world = app.world();
            if let Some(page) = world.get::<deck::Page>(target) {
                assert_eq!(world.resource::<deck::Deck>().page, *page);
            } else {
                assert!(world.get::<bbui_widgets::Button>(target).is_some());
            }
        }
        [host, submitted, complete]
    };
    for station in stations {
        tick(Some(station));
        for _ in 0..20 {
            tick(None);
        }
    }
    for (name, frames, keys) in [
        ("scan", 2400, None),
        ("navigation", 140, Some(stations.as_slice())),
        ("theme", 120, Some(palette.as_slice())),
    ] {
        let mut samples = Vec::with_capacity(frames);
        for i in 0..frames {
            samples.push(tick(keys.map(|keys| keys[i % keys.len()])));
        }
        for (index, phase) in ["host", "submitted", "complete"].iter().enumerate() {
            samples.sort_unstable_by_key(|s| s[index]);
            let us =
                |percent: usize| samples[(frames * percent).div_ceil(100) - 1][index].as_micros();
            let late = samples.iter().filter(|s| s[index] > step).count();
            println!(
                "{name} {phase} (us): median {}, p95 {}, p99 {}, max {}, over budget {late}/{frames}",
                us(50),
                us(95),
                us(99),
                us(100)
            );
        }
    }
}
