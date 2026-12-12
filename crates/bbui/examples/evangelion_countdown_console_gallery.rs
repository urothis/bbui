//! Interactive host-owned countdown console using the published control layout.

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    telemetry::{self, CountdownConsoleOptions, CountdownPower, CountdownReading, CountdownTempo},
};
use bbui::prelude::*;
use bbui::widgets::{WidgetEvent, WidgetEventQueue, WidgetValue};
use bbui_core::UiAccessibleName;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

#[cfg(test)]
use bbui::evangelion::telemetry::CountdownConsoleLayout;

const WIDTH: f32 = 900.0;
const HEIGHT: f32 = 430.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-countdown-console-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

#[derive(Resource)]
struct ConsoleHost {
    root: Entity,
    digits: Entity,
    kind: ThemeKind,
    options: CountdownConsoleOptions,
    fractional_centiseconds: f64,
}

fn label_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn initial_options() -> CountdownConsoleOptions {
    CountdownConsoleOptions::new(
        CountdownReading {
            remaining_centiseconds: 29_500,
            power: CountdownPower::Internal,
        },
        CountdownTempo::Normal,
    )
}

fn gallery(kind: ThemeKind, options: &CountdownConsoleOptions) -> WidgetNode {
    let theme = EvangelionTheme::new(EvangelionPreset::Original, kind);
    let heading = if kind == ThemeKind::Dark {
        Rgba(0.94, 0.93, 0.86, 1.0)
    } else {
        Rgba(0.12, 0.14, 0.12, 1.0)
    };
    WidgetNode::column([
        WidgetNode::label("EVANGELION  /  COUNTDOWN CONSOLE")
            .with_style(label_style(heading, 28.0))
            .with_height(UiLength::Px(45.0)),
        WidgetNode::label("Select tempo or power; the host owns the clock and selection")
            .with_style(label_style(heading, 13.0))
            .with_height(UiLength::Px(27.0)),
        telemetry::countdown_console(&theme, options, &EvangelionVisuals::default())
            .with_key("countdown-console")
            .with_width(UiLength::Px(680.0)),
        WidgetNode::label(
            "STOP  ·  SLOW  ·  NORMAL  ·  RACING  ·  DANGER     /     INTERNAL  ·  EXTERNAL",
        )
        .with_style(label_style(heading, 11.0))
        .with_height(UiLength::Px(25.0)),
    ])
    .with_key("countdown-console-gallery")
    .with_gap(16.0)
    .with_padding(bbui_layout::UiEdges::all(28.0))
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let background = if kind == ThemeKind::Dark {
        Rgba(0.025, 0.025, 0.03, 1.0)
    } else {
        Rgba(0.88, 0.88, 0.85, 1.0)
    };
    let canvas = world
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, WIDTH, HEIGHT), 1.0),
            UiPaint(Primitive::RoundedRect {
                rect: ClipRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                },
                radius: 0.0,
                color: background,
            }),
        ))
        .id();
    let options = initial_options();
    let Ok(root) = WidgetTree::new(gallery(kind, &options)).spawn(world, Some(canvas)) else {
        eprintln!("failed to mount countdown console gallery");
        return;
    };
    let Some(digits) = world.iter_entities().find_map(|entity| {
        entity
            .get::<UiKey>()
            .is_some_and(|key| key.0 == "countdown-console-digits")
            .then_some(entity.id())
    }) else {
        eprintln!("countdown console digits were not mounted");
        return;
    };
    world.insert_resource(ConsoleHost {
        root,
        digits,
        kind,
        options,
        fractional_centiseconds: 0.0,
    });
}

fn tempo_rate(tempo: CountdownTempo) -> f32 {
    match tempo {
        CountdownTempo::Stop => 0.0,
        CountdownTempo::Slow => 0.5,
        CountdownTempo::Normal => 1.0,
        CountdownTempo::Racing => 2.0,
        CountdownTempo::Danger => 4.0,
    }
}

fn update_host(world: &mut World) {
    let elapsed_seconds = world.resource::<Time>().delta().as_secs_f64();
    let events = world.resource_mut::<WidgetEventQueue>().take();
    world.resource_scope(|world, mut host: Mut<ConsoleHost>| {
        let before = (host.options.reading, host.options.tempo);
        for event in events {
            let target = match &event {
                WidgetEvent::Activated { target } | WidgetEvent::ValueChanged { target, .. } => {
                    *target
                }
                _ => continue,
            };
            let Some(key) = world.get::<UiKey>(target).map(|key| key.0.as_str()) else {
                continue;
            };
            match (key, event) {
                (
                    "countdown-tempo",
                    WidgetEvent::ValueChanged {
                        after: WidgetValue::Option(Some(index)),
                        ..
                    },
                ) => {
                    if let Some(tempo) = CountdownTempo::from_index(index) {
                        host.options.tempo = tempo;
                    }
                }
                ("countdown-power-internal", WidgetEvent::Activated { .. }) => {
                    host.options.reading.power = CountdownPower::Internal
                }
                ("countdown-power-external", WidgetEvent::Activated { .. }) => {
                    host.options.reading.power = CountdownPower::External
                }
                _ => {}
            }
        }
        if host.options.reading.power != CountdownPower::Off
            && host.options.tempo != CountdownTempo::Stop
            && host.options.reading.remaining_centiseconds > 0
            && elapsed_seconds > 0.0
        {
            let consumed = elapsed_seconds * f64::from(tempo_rate(host.options.tempo)) * 100.0
                + host.fractional_centiseconds;
            let whole = consumed.floor() as u64;
            host.fractional_centiseconds = consumed.fract();
            host.options.reading.remaining_centiseconds = host
                .options
                .reading
                .remaining_centiseconds
                .saturating_sub(whole);
        }
        if before == (host.options.reading, host.options.tempo) {
            return;
        }
        if before.0.power != host.options.reading.power || before.1 != host.options.tempo {
            if let Err(error) =
                WidgetTree::new(gallery(host.kind, &host.options)).reconcile(world, host.root)
            {
                eprintln!("failed to reconcile countdown host state: {error:?}");
            }
            return;
        }
        let masks = telemetry::seven_segment_masks(host.options.reading);
        if let Some(mut display) = world.get_mut::<telemetry::SevenSegmentReadout>(host.digits)
            && display.masks != masks
        {
            display.masks = masks;
        }
        if let Some(mut name) = world.get_mut::<UiAccessibleName>(host.digits) {
            let value = host.options.reading.display_value();
            if name.0 != value {
                name.0 = value;
            }
        }
    });
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    if let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    {
        install_ui(world, window, ThemeKind::Dark);
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Evangelion Countdown Console".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, update_host)
        .run();
}

#[cfg(test)]
fn animate(world: &mut World, frame: usize) {
    let host = world.resource::<ConsoleHost>();
    let (root, kind) = (host.root, host.kind);
    let mut options = initial_options();
    options.reading.remaining_centiseconds = 29_500_u64.saturating_sub(frame as u64 * 25);
    if frame >= 60 {
        options.reading.power = CountdownPower::External;
        options.tempo = CountdownTempo::Racing;
    }
    WidgetTree::new(gallery(kind, &options))
        .reconcile(world, root)
        .expect("reconcile countdown capture frame");
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;

#[cfg(test)]
#[test]
#[ignore = "writes temporary external-power GPU stills when requested"]
fn capture_external_power() {
    let output = std::env::var_os("BBUI_EVANGELION_CAPTURE_OUTPUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("evangelion-countdown-console-qa"));
    assert!(std::fs::create_dir_all(&output).is_ok());
    for (kind, name) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
        let (mut app, target) = capture::new_app(kind);
        for _ in 0..4 {
            app.update();
        }
        animate(app.world_mut(), 75);
        for _ in 0..8 {
            app.update();
        }
        let bytes = capture::read_frame(&mut app, &target, 0);
        capture::save_png(
            &output.join(format!("{CAPTURE_PREFIX}-external-{name}.png")),
            &bytes,
        );
    }
}

#[cfg(test)]
#[test]
#[ignore = "writes temporary opt-in digit glow GPU stills when requested"]
fn capture_glowing_digits() {
    let output = std::env::var_os("BBUI_EVANGELION_CAPTURE_OUTPUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("evangelion-countdown-console-qa"));
    assert!(std::fs::create_dir_all(&output).is_ok());
    for (kind, name) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
        let (mut app, target) = capture::new_app(kind);
        for _ in 0..4 {
            app.update();
        }
        let console = capture::keyed(app.world(), "countdown-console").unwrap();
        let theme = EvangelionTheme::new(EvangelionPreset::Original, kind);
        let glowing = telemetry::countdown_console(
            &theme,
            &initial_options(),
            &EvangelionVisuals {
                glow_strength: Some(1.0),
                ..Default::default()
            },
        )
        .with_key("countdown-console")
        .with_width(UiLength::Px(680.0));
        WidgetTree::new(glowing)
            .reconcile(app.world_mut(), console)
            .unwrap();
        for _ in 0..4 {
            app.update();
        }
        let bytes = capture::read_frame(&mut app, &target, 0);
        capture::save_png(
            &output.join(format!("{CAPTURE_PREFIX}-glow-{name}.png")),
            &bytes,
        );
    }
}

#[cfg(test)]
#[test]
#[ignore = "writes temporary narrow console GPU stills when requested"]
fn capture_narrow_console() {
    let output = std::env::var_os("BBUI_EVANGELION_CAPTURE_OUTPUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("evangelion-countdown-console-qa"));
    assert!(std::fs::create_dir_all(&output).is_ok());
    for (kind, name) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
        let (mut app, target) = capture::new_app_with_size(kind, 900, 610);
        for _ in 0..4 {
            app.update();
        }
        let console = capture::keyed(app.world(), "countdown-console").unwrap();
        let theme = EvangelionTheme::new(EvangelionPreset::Original, kind);
        let mut options = initial_options();
        options.layout = CountdownConsoleLayout::for_width(420.0);
        let narrow = telemetry::countdown_console(&theme, &options, &EvangelionVisuals::default())
            .with_key("countdown-console")
            .with_width(UiLength::Px(420.0));
        assert!(
            WidgetTree::new(narrow)
                .reconcile(app.world_mut(), console)
                .is_ok()
        );
        for _ in 0..4 {
            app.update();
        }
        let bytes = capture::read_frame(&mut app, &target, 0);
        capture::save_png_with_size(
            &output.join(format!("{CAPTURE_PREFIX}-narrow-{name}.png")),
            &bytes,
            900,
            610,
        );
    }
}

#[cfg(test)]
#[test]
fn tempo_radio_options_keep_nonzero_hit_widths() {
    let (mut app, _) = capture::new_app(ThemeKind::Dark);
    for _ in 0..4 {
        app.update();
    }
    let tempo = capture::keyed(app.world(), "countdown-tempo").unwrap();
    let mut query = app.world_mut().query::<(
        &bbui::widgets::RadioOptionControl,
        &bbui_layout::UiLayoutResult,
    )>();
    let options = query
        .iter(app.world())
        .filter(|(option, _)| option.owner == tempo)
        .collect::<Vec<_>>();
    assert_eq!(options.len(), 5);
    assert!(options.iter().all(|(_, layout)| layout.rect.width >= 40.0));
}

#[cfg(test)]
#[test]
fn host_clock_preserves_centiseconds_and_stops_without_rebuilding() {
    let (mut app, _) = capture::new_app(ThemeKind::Dark);
    app.add_systems(Update, update_host);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_micros(16_667),
    ));
    for _ in 0..60 {
        app.update();
    }
    let remaining = app
        .world()
        .resource::<ConsoleHost>()
        .options
        .reading
        .remaining_centiseconds;
    assert!(
        (29_397..=29_403).contains(&remaining),
        "remaining={remaining}"
    );

    let stop = capture::keyed(app.world(), "countdown-tempo").unwrap();
    app.world_mut()
        .resource_mut::<WidgetEventQueue>()
        .0
        .push(WidgetEvent::ValueChanged {
            target: stop,
            before: WidgetValue::Option(Some(2)),
            after: WidgetValue::Option(Some(0)),
        });
    app.update();
    let stopped = app
        .world()
        .resource::<ConsoleHost>()
        .options
        .reading
        .remaining_centiseconds;
    for _ in 0..60 {
        app.update();
    }
    assert_eq!(
        app.world()
            .resource::<ConsoleHost>()
            .options
            .reading
            .remaining_centiseconds,
        stopped
    );

    let digits = app.world().resource::<ConsoleHost>().digits;
    let internal_color = app
        .world()
        .get::<telemetry::SevenSegmentReadout>(digits)
        .unwrap()
        .on;
    let external = capture::keyed(app.world(), "countdown-power-external").unwrap();
    app.world_mut()
        .resource_mut::<WidgetEventQueue>()
        .0
        .push(WidgetEvent::Activated { target: external });
    app.update();
    assert_eq!(
        app.world().resource::<ConsoleHost>().options.reading.power,
        CountdownPower::External
    );
    assert_eq!(
        capture::keyed(app.world(), "countdown-console-digits"),
        Some(digits)
    );
    assert_ne!(
        app.world()
            .get::<telemetry::SevenSegmentReadout>(digits)
            .unwrap()
            .on,
        internal_color
    );
}
