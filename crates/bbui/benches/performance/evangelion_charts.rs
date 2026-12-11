use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone,
    charts::{ChartKind, ChartRangeOption, ChartSeries, EvangelionChart},
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
use std::hint::black_box;

#[expect(clippy::expect_used, reason = "fixed benchmark inputs must validate")]
fn chart(points: usize) -> EvangelionChart {
    EvangelionChart::new(
        ChartKind::Line,
        EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark),
        (0..points).map(|index| index.to_string()).collect(),
        vec![
            ChartSeries::new("LINK A", vec![50.0; points], EvangelionTone::Live),
            ChartSeries::new("REF", vec![35.0; points], EvangelionTone::Nominal),
        ],
    )
    .expect("valid chart")
}

#[expect(clippy::expect_used, reason = "fixed benchmark inputs must validate")]
fn area_chart(points: usize) -> EvangelionChart {
    let mut chart = EvangelionChart::new(
        ChartKind::Area,
        EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark),
        (0..points).map(|index| index.to_string()).collect(),
        vec![
            ChartSeries::new("EXTERNAL", vec![40.0; points], EvangelionTone::Secondary),
            ChartSeries::new("INTERNAL", vec![30.0; points], EvangelionTone::Live),
        ],
    )
    .expect("valid area chart");
    chart.stacked = true;
    chart
}

pub fn bench(c: &mut Criterion) {
    c.bench_function("evangelion/charts_build_24_points_2_series", |b| {
        b.iter(|| black_box(chart(24)))
    });
    let (mut idle_app, _) = scene(24, 48, false);
    c.bench_function("evangelion/charts_idle_48", |b| {
        b.iter(|| idle_app.update())
    });
    for points in [24, 256] {
        let (mut app, entity) = scene(points, 48, false);
        let mut phase = 0.0_f32;
        c.bench_function(
            &format!("evangelion/charts_change_one_of_48_{points}_points"),
            |b| {
                b.iter(|| {
                    phase = (phase + 0.02).rem_euclid(1.0);
                    let values = (0..points)
                        .map(|index| 50.0 + 20.0 * (index as f32 * 0.08 + phase).sin())
                        .collect();
                    if let Some(mut chart) = app.world_mut().get_mut::<EvangelionChart>(entity) {
                        assert!(chart.set_values(0, values).is_ok());
                    }
                    app.update();
                })
            },
        );
    }
    let (mut hover_app, hover_entity) = scene(24, 48, false);
    let mut hovered = 0;
    c.bench_function("evangelion/charts_hover_one_of_48_24_points", |b| {
        b.iter(|| {
            hovered = (hovered + 1) % 24;
            if let Some(mut chart) = hover_app
                .world_mut()
                .get_mut::<EvangelionChart>(hover_entity)
            {
                assert!(chart.set_hovered_sample(Some(hovered)).is_ok());
            }
            hover_app.update();
        })
    });
    let (mut range_app, range_entity) = scene(24, 48, false);
    if let Some(mut chart) = range_app
        .world_mut()
        .get_mut::<EvangelionChart>(range_entity)
    {
        chart.range_options = vec![
            ChartRangeOption::new("24", 24),
            ChartRangeOption::new("12", 12),
        ];
    }
    range_app.update();
    let mut short_range = false;
    c.bench_function("evangelion/charts_range_one_of_48_24_points", |b| {
        b.iter(|| {
            short_range = !short_range;
            if let Some(mut chart) = range_app
                .world_mut()
                .get_mut::<EvangelionChart>(range_entity)
            {
                assert!(
                    chart
                        .set_range_points(Some(if short_range { 12 } else { 24 }))
                        .is_ok()
                );
            }
            range_app.update();
        })
    });
    let (mut dots_app, dots_entity) = scene(24, 48, false);
    if let Some(mut chart) = dots_app.world_mut().get_mut::<EvangelionChart>(dots_entity) {
        chart.dots = true;
    }
    dots_app.update();
    let mut phase = 0.0_f32;
    c.bench_function("evangelion/charts_dots_change_one_of_48_24_points", |b| {
        b.iter(|| {
            phase = (phase + 0.02).rem_euclid(1.0);
            let values = (0..24)
                .map(|index| 50.0 + 20.0 * (index as f32 * 0.08 + phase).sin())
                .collect();
            if let Some(mut chart) = dots_app.world_mut().get_mut::<EvangelionChart>(dots_entity) {
                assert!(chart.set_values(0, values).is_ok());
            }
            dots_app.update();
        })
    });
    c.bench_function("evangelion/area_build_64_points_2_series", |b| {
        b.iter(|| black_box(area_chart(64)))
    });
    let (mut area_idle, _) = scene(64, 12, true);
    c.bench_function("evangelion/area_idle_12_64_points", |b| {
        b.iter(|| area_idle.update())
    });
    let (mut area_app, area_entity) = scene(64, 12, true);
    let mut phase = 0.0_f32;
    c.bench_function("evangelion/area_change_one_of_12_64_points", |b| {
        b.iter(|| {
            phase = (phase + 0.02).rem_euclid(1.0);
            let values = (0..64)
                .map(|index| 40.0 + 16.0 * (index as f32 * 0.08 + phase).sin())
                .collect();
            if let Some(mut chart) = area_app.world_mut().get_mut::<EvangelionChart>(area_entity) {
                assert!(chart.set_values(0, values).is_ok());
            }
            area_app.update();
        })
    });
}

fn scene(points: usize, count: usize, area: bool) -> (App, Entity) {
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
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1280.0, 13000.0), 1.0),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let nodes = (0..count).map(|index| {
        (if area {
            area_chart(points)
        } else {
            chart(points)
        })
        .view()
        .with_key(format!("chart:{index}"))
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
                .is_some_and(|key| key.0 == format!("chart:{}", count / 2))
                .then_some(entry.id())
        })
        .unwrap_or(root);
    (app, changed)
}
