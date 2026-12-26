use bbui_core::{CorePlugin, UiAccessibleName, UiKey, UiNode};
use bbui_eva::{
    EvaPlugin, EvaPreset, EvaTheme, EvaVisuals,
    telemetry::{
        self, CountdownConsoleOptions, CountdownPower, CountdownReading, CountdownTempo,
        LevelBarColumn, LevelBarsOptions, LevelChannel, MeterReading,
    },
};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutResult, UiLayoutRoot};
use bbui_render::DisplayList;
use bbui_style::{Rgba, StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::{BatchSize, Criterion};
use std::hint::black_box;
use std::time::{Duration, Instant};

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
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
    let channels = (0..8)
        .map(|index| LevelChannel {
            id: index.to_string(),
            label: format!("C{index}"),
            level: index as f32 / 8.0,
        })
        .collect::<Vec<_>>();
    c.bench_function("eva/telemetry_meter_build", |b| {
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
    c.bench_function("eva/telemetry_8_level_bars_build", |b| {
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
            label: Some(format!("D{index}").into()),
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
    c.bench_function("eva/level_bars_16x24_build", |b| {
        b.iter(|| {
            black_box(telemetry::level_bars_with(
                &theme,
                black_box(&large_columns),
                &large_options,
                &visuals,
            ))
        })
    });
    let wide_columns = (0..40)
        .map(|index| LevelBarColumn {
            id: format!("wide-{index}"),
            label: Some(format!("W{index}").into()),
            value: 20.0 + index as f32,
            max: None,
            tone: None,
            color: None,
        })
        .collect::<Vec<_>>();
    c.bench_function("eva/level_bars_40x24_build", |b| {
        b.iter(|| {
            black_box(telemetry::level_bars_with(
                &theme,
                black_box(&wide_columns),
                &large_options,
                &visuals,
            ))
        })
    });
    let unlabelled_columns = wide_columns
        .iter()
        .cloned()
        .map(|mut column| {
            column.label = None;
            column
        })
        .collect::<Vec<_>>();
    c.bench_function("eva/level_bars_40x24_unlabelled_build", |b| {
        b.iter(|| {
            black_box(telemetry::level_bars_with(
                &theme,
                black_box(&unlabelled_columns),
                &large_options,
                &visuals,
            ))
        })
    });
    let mut wide_app = App::new();
    wide_app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        EvaPlugin,
    ));
    wide_app.insert_resource(Time::<()>::default());
    let wide_entity = wide_app
        .world_mut()
        .spawn((
            UiNode,
            telemetry::LevelBarsPaint {
                count: 40,
                segments: 24,
                active: std::iter::repeat_n(12, 40).collect(),
                colors: std::iter::repeat_n(Rgba(0.2, 0.8, 0.5, 1.0), 40).collect(),
                states: std::iter::repeat_n(telemetry::LevelBarCellState::default(), 40).collect(),
                track: Rgba(0.08, 0.1, 0.11, 1.0),
                threshold: None,
                threshold_color: Rgba(0.9, 0.2, 0.1, 1.0),
                gradient: None,
                fui: None,
            },
            UiLayoutResult {
                window: Entity::PLACEHOLDER,
                rect: Rect::new(0.0, 0.0, 1668.0, 214.0),
                clip: Some(Rect::new(1368.0, 0.0, 300.0, 214.0)),
                z: 1,
                content_size: [1668.0, 214.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    wide_app.update();
    assert!(
        wide_app
            .world()
            .resource::<DisplayList>()
            .widget_fragments()[&wide_entity]
            .items
            .len()
            <= 9 * 24
    );
    c.bench_function("eva/level_bars_40x24_clipped_idle", |b| {
        b.iter(|| wide_app.update())
    });
    let mut wide_tick = 0u64;
    c.bench_function("eva/level_bars_40x24_clipped_change", |b| {
        b.iter(|| {
            wide_tick = wide_tick.wrapping_add(1);
            if let Some(mut paint) = wide_app
                .world_mut()
                .get_mut::<telemetry::LevelBarsPaint>(wide_entity)
            {
                paint.active[38] = if wide_tick.is_multiple_of(2) { 7 } else { 17 };
            }
            wide_app.update();
        })
    });
    if let Some(mut paint) = wide_app
        .world_mut()
        .get_mut::<telemetry::LevelBarsPaint>(wide_entity)
    {
        paint.segments = 128;
    }
    if let Some(mut layout) = wide_app.world_mut().get_mut::<UiLayoutResult>(wide_entity) {
        layout.rect = Rect::new(0.0, 0.0, 1668.0, 1150.0);
        layout.clip = Some(Rect::new(1368.0, 900.0, 300.0, 214.0));
    }
    wide_app.update();
    assert!(
        wide_app
            .world()
            .resource::<DisplayList>()
            .widget_fragments()[&wide_entity]
            .items
            .len()
            <= 9 * 25
    );
    c.bench_function("eva/level_bars_40x128_clipped_idle", |b| {
        b.iter(|| wide_app.update())
    });
    c.bench_function("eva/level_bars_40x128_clipped_change", |b| {
        b.iter(|| {
            wide_tick = wide_tick.wrapping_add(1);
            if let Some(mut paint) = wide_app
                .world_mut()
                .get_mut::<telemetry::LevelBarsPaint>(wide_entity)
            {
                paint.active[38] = if wide_tick.is_multiple_of(2) { 7 } else { 17 };
            }
            wide_app.update();
        })
    });
    let (mut level_idle, _) = level_scene(12);
    c.bench_function("eva/level_bars_idle_12", |b| b.iter(|| level_idle.update()));
    let (mut level_changed, target) = level_scene(12);
    let mut changed_channels = channels.clone();
    for (index, channel) in changed_channels.iter_mut().enumerate() {
        channel.id = format!("channel-{index}");
        channel.level = 0.75;
    }
    let mut level_tick = 0u64;
    c.bench_function("eva/level_bars_change_one_of_12", |b| {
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
    for (name, measure_reconcile) in [
        ("eva/level_bars_reconcile_one_of_12", true),
        ("eva/level_bars_update_after_reconcile_one_of_12", false),
    ] {
        let (mut app, target) = level_scene(12);
        let mut changed_channels = channels.clone();
        for (index, channel) in changed_channels.iter_mut().enumerate() {
            channel.id = format!("channel-{index}");
            channel.level = 0.75;
        }
        let mut tick = 0u64;
        c.bench_function(name, |b| {
            b.iter_custom(|iterations| {
                let mut measured = Duration::ZERO;
                for _ in 0..iterations {
                    tick = tick.wrapping_add(1);
                    changed_channels[3].level = if tick.is_multiple_of(2) { 0.42 } else { 0.84 };
                    let node = telemetry::level_bars(&theme, &changed_channels, 0.55, &visuals)
                        .with_key("levels:6");
                    if measure_reconcile {
                        let start = Instant::now();
                        assert!(
                            WidgetTree::new(node)
                                .reconcile(app.world_mut(), target)
                                .is_ok()
                        );
                        measured += start.elapsed();
                        app.update();
                    } else {
                        assert!(
                            WidgetTree::new(node)
                                .reconcile(app.world_mut(), target)
                                .is_ok()
                        );
                        let start = Instant::now();
                        app.update();
                        measured += start.elapsed();
                    }
                }
                measured
            });
        });
    }
    let (mut level_direct, level_direct_root) = level_scene(12);
    let painted_cells = level_direct
        .world()
        .iter_entities()
        .filter(|entry| entry.contains::<telemetry::LevelBarsPaint>())
        .nth(6)
        .map(|entry| entry.id());
    assert!(
        painted_cells.is_some(),
        "bench scene must contain painted Level Bars cells"
    );
    let painted_cells = painted_cells.unwrap_or(level_direct_root);
    let mut direct_tick = 0u64;
    // Diagnostic lower bound for retained cell painting. The full changed-view
    // target above also updates value labels and accessible meter values.
    c.bench_function("eva/level_bars_direct_cells_one_of_12", |b| {
        b.iter(|| {
            direct_tick = direct_tick.wrapping_add(1);
            if let Some(mut cells) = level_direct
                .world_mut()
                .get_mut::<telemetry::LevelBarsPaint>(painted_cells)
            {
                cells.active[3] = if direct_tick.is_multiple_of(2) { 5 } else { 10 };
            }
            level_direct.update();
        })
    });
    let (mut level_bound, bound_root) = level_scene(12);
    let bound_columns = (0..8)
        .map(|index| LevelBarColumn {
            id: format!("{index}:channel-{index}"),
            label: Some(format!("C{index}").into()),
            value: 75.0,
            max: None,
            tone: None,
            color: None,
        })
        .collect::<Vec<_>>();
    let bound_options = LevelBarsOptions {
        segments: 12,
        threshold: Some(55.0),
        threshold_label: Some("MIN 55%".into()),
        label: Some("CHANNEL LEVELS".into()),
        box_frame: true,
        show_values: true,
        ..Default::default()
    };
    c.bench_function("eva/level_bars_bind_one", |b| {
        b.iter(|| {
            black_box(telemetry::LevelBarsHandle::bind(
                level_bound.world(),
                bound_root,
                &bound_columns,
                &bound_options,
                &theme,
                &visuals,
            ))
        })
    });
    let bound_handle = telemetry::LevelBarsHandle::bind(
        level_bound.world(),
        bound_root,
        &bound_columns,
        &bound_options,
        &theme,
        &visuals,
    );
    assert!(
        bound_handle.is_ok(),
        "mounted Level Bars view must be bindable"
    );
    let Ok(mut bound_handle) = bound_handle else {
        return;
    };
    let mut bound_tick = 0u64;
    c.bench_function("eva/level_bars_bound_complete_one_of_12", |b| {
        b.iter(|| {
            bound_tick = bound_tick.wrapping_add(1);
            let value = if bound_tick.is_multiple_of(2) {
                42.0
            } else {
                84.0
            };
            assert_eq!(
                bound_handle.set_value(level_bound.world_mut(), 3, value),
                Ok(true)
            );
            level_bound.update();
        })
    });
    c.bench_function("eva/level_bars_bound_same_tone_one_of_12", |b| {
        b.iter(|| {
            bound_tick = bound_tick.wrapping_add(1);
            let value = if bound_tick.is_multiple_of(2) {
                70.0
            } else {
                84.0
            };
            assert_eq!(
                bound_handle.set_value(level_bound.world_mut(), 3, value),
                Ok(true)
            );
            level_bound.update();
        })
    });

    let countdown = CountdownReading {
        remaining_centiseconds: 9_500,
        power: CountdownPower::Internal,
    };
    c.bench_function("eva/countdown_seven_segment_build", |b| {
        b.iter(|| {
            black_box(telemetry::countdown_reading(
                &theme,
                "LIMIT",
                black_box(countdown),
                &visuals,
            ))
        })
    });
    c.bench_function("eva/countdown_host_advance", |b| {
        b.iter(|| black_box(countdown.advanced(black_box(1_500), 1.0)))
    });
    c.bench_function("eva/countdown_first_paint_12", |b| {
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
    c.bench_function("eva/countdown_idle_12", |b| {
        b.iter(|| countdown_idle.update())
    });
    let (mut countdown_changed, target) = countdown_scene(true);
    let mut ticks = 0u64;
    c.bench_function("eva/countdown_change_one_of_12", |b| {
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

    let console_options = CountdownConsoleOptions::new(countdown, CountdownTempo::Normal);
    c.bench_function("eva/countdown_console_build", |b| {
        b.iter(|| {
            black_box(telemetry::countdown_console(
                &theme,
                black_box(&console_options),
                &visuals,
            ))
        })
    });
    let (mut console_idle, _, _) = countdown_console_scene();
    c.bench_function("eva/countdown_console_idle_6", |b| {
        b.iter(|| console_idle.update())
    });
    let (mut console_changed, target, _) = countdown_console_scene();
    let mut console_tick = 0u64;
    c.bench_function("eva/countdown_console_change_one_of_6", |b| {
        b.iter(|| {
            console_tick = console_tick.wrapping_add(1);
            let mut next = console_options.clone();
            next.reading.remaining_centiseconds = 9_500 - console_tick % 6_000;
            next.tempo = if console_tick.is_multiple_of(2) {
                CountdownTempo::Slow
            } else {
                CountdownTempo::Normal
            };
            let node = telemetry::countdown_console(&theme, &next, &visuals).with_key("console:3");
            assert!(
                WidgetTree::new(node)
                    .reconcile(console_changed.world_mut(), target)
                    .is_ok()
            );
            console_changed.update();
        })
    });
    let (mut console_direct, _, digits) = countdown_console_scene();
    let mut direct_tick = 0u64;
    c.bench_function("eva/countdown_console_direct_digit_change_one_of_6", |b| {
        b.iter(|| {
            direct_tick = direct_tick.wrapping_add(1);
            let next = CountdownReading {
                remaining_centiseconds: 9_500 - direct_tick % 6_000,
                ..countdown
            };
            if let Some(mut readout) = console_direct
                .world_mut()
                .get_mut::<telemetry::SevenSegmentReadout>(digits)
            {
                readout.masks = telemetry::seven_segment_masks(next);
            }
            if let Some(mut name) = console_direct
                .world_mut()
                .get_mut::<UiAccessibleName>(digits)
            {
                name.0 = next.display_value();
            }
            console_direct.update();
        })
    });
    let glowing_visuals = EvaVisuals {
        glow_strength: Some(0.8),
        ..Default::default()
    };
    let (mut glowing_direct, _, glowing_digits) =
        countdown_console_scene_with_visuals(&glowing_visuals);
    let mut glowing_tick = 0u64;
    c.bench_function("eva/countdown_console_glowing_digit_change_one_of_6", |b| {
        b.iter(|| {
            glowing_tick = glowing_tick.wrapping_add(1);
            let next = CountdownReading {
                remaining_centiseconds: 9_500 - glowing_tick % 6_000,
                ..countdown
            };
            if let Some(mut readout) = glowing_direct
                .world_mut()
                .get_mut::<telemetry::SevenSegmentReadout>(glowing_digits)
            {
                readout.masks = telemetry::seven_segment_masks(next);
            }
            if let Some(mut name) = glowing_direct
                .world_mut()
                .get_mut::<UiAccessibleName>(glowing_digits)
            {
                name.0 = next.display_value();
            }
            glowing_direct.update();
        })
    });

    let (mut idle_app, _) = scene();
    c.bench_function("eva/telemetry_idle_48_meters", |b| {
        b.iter(|| idle_app.update())
    });

    let (mut update_app, changed) = scene();
    let mut value = 60.0_f32;
    c.bench_function("eva/telemetry_change_one_of_48_meters", |b| {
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
        bbui_eva::EvaPlugin,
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
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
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
        bbui_eva::EvaPlugin,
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
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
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

fn countdown_console_scene() -> (App, Entity, Entity) {
    countdown_console_scene_with_visuals(&EvaVisuals::default())
}

fn countdown_console_scene_with_visuals(visuals: &EvaVisuals) -> (App, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        bbui_eva::EvaPlugin,
    ));
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 900.0, 2000.0), 1.0),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let options = CountdownConsoleOptions::new(
        CountdownReading {
            remaining_centiseconds: 9_500,
            power: CountdownPower::Internal,
        },
        CountdownTempo::Normal,
    );
    let nodes = (0..6).map(|index| {
        telemetry::countdown_console(&theme, &options, visuals).with_key(format!("console:{index}"))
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
            .is_some_and(|key| key.0 == "console:3")
            .then_some(entry.id())
    });
    let digits = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<telemetry::SevenSegmentReadout>()
            .is_some()
            .then_some(entry.id())
    });
    assert!(target.is_some(), "countdown console target is mounted");
    assert!(digits.is_some(), "countdown console digits are mounted");
    (app, target.unwrap_or(root), digits.unwrap_or(root))
}

fn scene() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        bbui_eva::EvaPlugin,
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
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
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
