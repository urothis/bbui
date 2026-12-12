use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    telemetry::{
        self, CountdownPower, CountdownReading, LevelBarColumn, LevelBarsOptions, LevelChannel,
        MeterReading,
    },
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::{BatchSize, Criterion};
use std::hint::black_box;

fn reading(value: f32) -> MeterReading {
    MeterReading {
        value,
        min: 0.0,
        max: 100.0,
        low: 20.0,
        high: 90.0,
        optimum_low: 40.0,
        optimum_high: 80.0,
    }
}

pub fn bench(c: &mut Criterion) {
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    let channels = (0..8)
        .map(|index| LevelChannel {
            id: index.to_string(),
            label: format!("C{index}"),
            level: index as f32 / 8.0,
        })
        .collect::<Vec<_>>();
    c.bench_function("evangelion/telemetry_meter_build", |b| {
        b.iter(|| {
            black_box(telemetry::meter(
                &theme,
                "SIGNAL",
                reading(black_box(72.0)),
                "%",
                &visuals,
            ))
        })
    });
    c.bench_function("evangelion/telemetry_8_level_bars_build", |b| {
        b.iter(|| {
            black_box(telemetry::level_bars(
                &theme,
                black_box(&channels),
                0.75,
                &visuals,
            ))
        })
    });
    let large_columns = (0..16)
        .map(|index| LevelBarColumn {
            id: format!("disk-{index}"),
            label: Some(format!("D{index}")),
            value: 20.0 + index as f32 * 4.0,
            max: None,
            tone: None,
            color: None,
        })
        .collect::<Vec<_>>();
    let large_options = LevelBarsOptions {
        segments: 24,
        threshold: Some(55.0),
        box_frame: true,
        ..Default::default()
    };
    c.bench_function("evangelion/level_bars_16x24_build", |b| {
        b.iter(|| {
            black_box(telemetry::level_bars_with(
                &theme,
                black_box(&large_columns),
                &large_options,
                &visuals,
            ))
        })
    });
    let (mut level_idle, _) = level_scene(12);
    c.bench_function("evangelion/level_bars_idle_12", |b| {
        b.iter(|| level_idle.update())
    });
    let (mut level_changed, target) = level_scene(12);
    let mut changed_channels = channels.clone();
    for (index, channel) in changed_channels.iter_mut().enumerate() {
        channel.id = format!("channel-{index}");
        channel.level = 0.75;
    }
    let mut level_tick = 0u64;
    c.bench_function("evangelion/level_bars_change_one_of_12", |b| {
        b.iter(|| {
            level_tick = level_tick.wrapping_add(1);
            changed_channels[3].level = if level_tick.is_multiple_of(2) {
                0.42
            } else {
                0.84
            };
            let node = telemetry::level_bars(&theme, &changed_channels, 0.55, &visuals)
                .with_key("levels:6");
            assert!(
                WidgetTree::new(node)
                    .reconcile(level_changed.world_mut(), target)
                    .is_ok()
            );
            level_changed.update();
        })
    });

    let countdown = CountdownReading {
        remaining_centiseconds: 9_500,
        power: CountdownPower::Internal,
    };
    c.bench_function("evangelion/countdown_seven_segment_build", |b| {
        b.iter(|| {
            black_box(telemetry::countdown_reading(
                &theme,
                "LIMIT",
                black_box(countdown),
                &visuals,
            ))
        })
    });
    c.bench_function("evangelion/countdown_host_advance", |b| {
        b.iter(|| black_box(countdown.advanced(black_box(1_500), 1.0)))
    });
    c.bench_function("evangelion/countdown_first_paint_12", |b| {
        b.iter_batched(
            || countdown_scene(false).0,
            |mut app| {
                app.update();
                let _ = black_box(app);
            },
            BatchSize::SmallInput,
        )
    });
    let (mut countdown_idle, _) = countdown_scene(true);
    c.bench_function("evangelion/countdown_idle_12", |b| {
        b.iter(|| countdown_idle.update())
    });
    let (mut countdown_changed, target) = countdown_scene(true);
    let mut ticks = 0u64;
    c.bench_function("evangelion/countdown_change_one_of_12", |b| {
        b.iter(|| {
            ticks = ticks.wrapping_add(1);
            let node = telemetry::countdown_reading(
                &theme,
                "LIMIT 06",
                CountdownReading {
                    remaining_centiseconds: 9_500 - ticks % 6_000,
                    ..countdown
                },
                &visuals,
            )
            .with_key("countdown:6");
            assert!(
                WidgetTree::new(node)
                    .reconcile(countdown_changed.world_mut(), target)
                    .is_ok()
            );
            countdown_changed.update();
        })
    });

    let (mut idle_app, _) = scene();
    c.bench_function("evangelion/telemetry_idle_48_meters", |b| {
        b.iter(|| idle_app.update())
    });

    let (mut update_app, changed) = scene();
    let mut value = 60.0_f32;
    c.bench_function("evangelion/telemetry_change_one_of_48_meters", |b| {
        b.iter(|| {
            value = if value > 85.0 { 60.0 } else { value + 1.0 };
            let node = telemetry::meter(&theme, "SIGNAL 24", reading(value), "%", &visuals)
                .with_key("meter:24");
            assert!(
                WidgetTree::new(node)
                    .reconcile(update_app.world_mut(), changed)
                    .is_ok()
            );
            update_app.update();
        })
    });
}

fn level_scene(count: usize) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
    ));
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 220.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    let channels = (0..8)
        .map(|index| LevelChannel {
            id: format!("channel-{index}"),
            label: format!("C{index}"),
            level: 0.75,
        })
        .collect::<Vec<_>>();
    let nodes = (0..count).map(|index| {
        telemetry::level_bars(&theme, &channels, 0.55, &visuals).with_key(format!("levels:{index}"))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let target = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|key| key.0 == format!("levels:{}", count / 2))
            .then_some(entry.id())
    });
    assert!(target.is_some(), "level bars target is mounted");
    (app, target.unwrap_or(root))
}

fn countdown_scene(paint: bool) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
    ));
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1280.0, 3000.0), 1.0),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    let nodes = (0..12).map(|index| {
        telemetry::countdown_reading(
            &theme,
            format!("LIMIT {index:02}"),
            CountdownReading {
                remaining_centiseconds: 9_500,
                power: CountdownPower::Internal,
            },
            &visuals,
        )
        .with_key(format!("countdown:{index}"))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    if paint {
        app.update();
    }
    let changed = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|key| key.0 == "countdown:6")
            .then_some(entry.id())
    });
    assert!(changed.is_some(), "countdown target is mounted");
    (app, changed.unwrap_or(root))
}

fn scene() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
    ));
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1280.0, 3000.0), 1.0),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    let nodes = (0..48).map(|index| {
        telemetry::meter(
            &theme,
            format!("SIGNAL {index}"),
            reading(72.0),
            "%",
            &visuals,
        )
        .with_key(format!("meter:{index}"))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let changed = app
        .world()
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<UiKey>()
                .is_some_and(|key| key.0 == "meter:24")
                .then_some(entry.id())
        })
        .unwrap_or(root);
    (app, changed)
}
