use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    telemetry::{self, LevelChannel, MeterReading},
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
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
