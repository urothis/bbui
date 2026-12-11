use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone, EvangelionVisuals,
    telemetry::{self, GaugeSize, MeterGaugeOptions, ProgressGaugeOptions},
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
use std::hint::black_box;

fn progress(value: f32) -> ProgressGaugeOptions {
    ProgressGaugeOptions {
        value: Some(value),
        label: Some("UPLOAD".into()),
        show_value: true,
        size: GaugeSize::Large,
        box_frame: true,
        ..Default::default()
    }
}

fn meter(value: f32) -> MeterGaugeOptions {
    MeterGaugeOptions {
        value,
        low: Some(40.0),
        high: Some(80.0),
        optimum: Some(90.0),
        label: Some("BATTERY".into()),
        show_value: true,
        ticks: Some(10),
        segments: Some(16),
        marks: Some(true),
        size: GaugeSize::Large,
        box_frame: true,
        ..Default::default()
    }
}

pub fn bench(c: &mut Criterion) {
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    c.bench_function("evangelion/gauge_progress_framed_build", |b| {
        b.iter(|| {
            black_box(telemetry::progress_with(
                &theme,
                &progress(black_box(72.0)),
                &visuals,
            ))
        })
    });
    c.bench_function("evangelion/gauge_meter_segmented_ticks_build", |b| {
        b.iter(|| {
            black_box(telemetry::meter_with(
                &theme,
                &meter(black_box(28.0)),
                &visuals,
            ))
        })
    });
    let meter_sample = meter(28.0);
    c.bench_function("evangelion/gauge_meter_region_classify", |b| {
        b.iter(|| black_box(telemetry::meter_level(black_box(&meter_sample))))
    });
    let (mut idle, _) = scene(48);
    c.bench_function("evangelion/gauge_meter_idle_48", |b| {
        b.iter(|| idle.update())
    });
    let (mut changed, target) = scene(48);
    let mut tick = 0u64;
    c.bench_function("evangelion/gauge_meter_change_one_of_48", |b| {
        b.iter(|| {
            tick = tick.wrapping_add(1);
            let node = telemetry::meter_with(
                &theme,
                &meter(if tick.is_multiple_of(2) { 28.0 } else { 88.0 }),
                &visuals,
            )
            .unwrap_or_else(|_| WidgetNode::label("INVALID"))
            .with_key("meter:24");
            assert!(
                WidgetTree::new(node)
                    .reconcile(changed.world_mut(), target)
                    .is_ok()
            );
            changed.update();
        })
    });
    let mut phase = 0u64;
    c.bench_function("evangelion/gauge_indeterminate_snapshot_build", |b| {
        b.iter(|| {
            phase = phase.wrapping_add(1);
            let options = ProgressGaugeOptions {
                value: None,
                label: Some("SYNCING".into()),
                size: GaugeSize::Small,
                indeterminate_phase: Some((phase % 120) as f32 / 120.0),
                tone: EvangelionTone::Nominal,
                ..Default::default()
            };
            black_box(telemetry::progress_with(&theme, &options, &visuals))
        })
    });
    let (mut sweep_idle, _) = progress_scene(12, EvangelionPreset::Original);
    c.bench_function("evangelion/gauge_indeterminate_manual_idle_12", |b| {
        b.iter(|| sweep_idle.update())
    });
    let (mut sweeping, sweep_target) = progress_scene(12, EvangelionPreset::Original);
    let mut sweep_tick = 0u64;
    c.bench_function("evangelion/gauge_indeterminate_change_one_of_12", |b| {
        b.iter(|| {
            sweep_tick = sweep_tick.wrapping_add(1);
            let options = ProgressGaugeOptions {
                value: None,
                label: Some("SYNCING".into()),
                size: GaugeSize::Small,
                indeterminate_phase: Some((sweep_tick % 120) as f32 / 120.0),
                ..Default::default()
            };
            let node = telemetry::progress_with(&theme, &options, &visuals)
                .unwrap_or_else(|_| WidgetNode::label("INVALID"))
                .with_key("progress:6");
            assert!(
                WidgetTree::new(node)
                    .reconcile(sweeping.world_mut(), sweep_target)
                    .is_ok()
            );
            sweeping.update();
        })
    });
    let modern_theme = EvangelionTheme::new(EvangelionPreset::Modern, ThemeKind::Dark);
    let (mut modern_sweeping, modern_target) = progress_scene(12, EvangelionPreset::Modern);
    let mut modern_tick = 0u64;
    c.bench_function("evangelion/gauge_modern_sweep_change_one_of_12", |b| {
        b.iter(|| {
            modern_tick = modern_tick.wrapping_add(1);
            let options = ProgressGaugeOptions {
                value: None,
                label: Some("SYNCING".into()),
                size: GaugeSize::Small,
                indeterminate_phase: Some((modern_tick % 120) as f32 / 120.0),
                ..Default::default()
            };
            let node = telemetry::progress_with(&modern_theme, &options, &visuals)
                .unwrap_or_else(|_| WidgetNode::label("INVALID"))
                .with_key("progress:6");
            assert!(
                WidgetTree::new(node)
                    .reconcile(modern_sweeping.world_mut(), modern_target)
                    .is_ok()
            );
            modern_sweeping.update();
        })
    });
}

fn progress_scene(count: usize, preset: EvangelionPreset) -> (App, Entity) {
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
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 60.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvangelionTheme::new(preset, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    let nodes = (0..count).map(|index| {
        telemetry::progress_with(
            &theme,
            &ProgressGaugeOptions {
                value: None,
                label: Some("SYNCING".into()),
                size: GaugeSize::Small,
                indeterminate_phase: Some(0.0),
                ..Default::default()
            },
            &visuals,
        )
        .unwrap_or_else(|_| WidgetNode::label("INVALID"))
        .with_key(format!("progress:{index}"))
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
            .is_some_and(|key| key.0 == "progress:6")
            .then_some(entry.id())
    });
    assert!(target.is_some());
    (app, target.unwrap_or(root))
}

fn scene(count: usize) -> (App, Entity) {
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
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 90.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    let nodes = (0..count).map(|index| {
        telemetry::meter_with(&theme, &meter(28.0), &visuals)
            .unwrap_or_else(|_| WidgetNode::label("INVALID"))
            .with_key(format!("meter:{index}"))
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
            .is_some_and(|key| key.0 == "meter:24")
            .then_some(entry.id())
    });
    assert!(target.is_some());
    (app, target.unwrap_or(root))
}
