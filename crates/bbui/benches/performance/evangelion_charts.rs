use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone,
    charts::{
        BarSpike, BarSpikePhase, ChartKind, ChartRangeOption, ChartSeries, ChartValueFormatter,
        EvangelionChart,
    },
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutResult, UiLayoutRoot, UiLength};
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

#[expect(clippy::expect_used, reason = "fixed benchmark inputs must validate")]
fn bar_chart(points: usize) -> EvangelionChart {
    let mut chart = EvangelionChart::new(
        ChartKind::Bar,
        EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark),
        (0..points).map(|index| index.to_string()).collect(),
        vec![
            ChartSeries::new("CORE", vec![50.0; points], EvangelionTone::Nominal),
            ChartSeries::new("AUX", vec![15.0; points], EvangelionTone::Secondary),
        ],
    )
    .expect("valid bar chart");
    chart.highlight = vec![3, 8];
    chart.warn = Some(75.0);
    chart.alert = Some(95.0);
    chart
}

pub fn bench(c: &mut Criterion) {
    c.bench_function("evangelion/charts_build_24_points_2_series", |b| {
        b.iter(|| black_box(chart(24)))
    });
    let (mut idle_app, _) = scene(24, 48, ChartKind::Line);
    c.bench_function("evangelion/charts_idle_48", |b| {
        b.iter(|| idle_app.update())
    });
    let (mut annotated_app, annotated_entity) = scene(24, 12, ChartKind::Line);
    if let Some(mut chart) = annotated_app
        .world_mut()
        .get_mut::<EvangelionChart>(annotated_entity)
    {
        chart.annotations.title = Some("LINK MONITOR".into());
        chart.annotations.title_jp = Some("回線監視".into());
        chart.annotations.description = Some("CHANNEL TRACE / THRESHOLD".into());
        chart.annotations.footer = Some("SIGNAL INTEGRITY STABLE".into());
        chart.legend = true;
    }
    annotated_app.update();
    c.bench_function("evangelion/charts_annotated_idle_12", |b| {
        b.iter(|| annotated_app.update())
    });
    let mut annotated_phase = 0.0_f32;
    c.bench_function(
        "evangelion/charts_annotated_change_one_of_12_24_points",
        |b| {
            b.iter(|| {
                annotated_phase = (annotated_phase + 0.02).rem_euclid(1.0);
                let values = (0..24)
                    .map(|index| 50.0 + 20.0 * (index as f32 * 0.08 + annotated_phase).sin())
                    .collect();
                if let Some(mut chart) = annotated_app
                    .world_mut()
                    .get_mut::<EvangelionChart>(annotated_entity)
                {
                    assert!(chart.set_values(0, values).is_ok());
                }
                annotated_app.update();
            })
        },
    );
    for points in [24, 256] {
        let (mut app, entity) = scene(points, 48, ChartKind::Line);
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
    let (mut hover_app, hover_entity) = scene(24, 48, ChartKind::Line);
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
    let (mut formatted_hover, formatted_entity) = scene(24, 48, ChartKind::Line);
    if let Some(mut chart) = formatted_hover
        .world_mut()
        .get_mut::<EvangelionChart>(formatted_entity)
    {
        chart.y_formatter = Some(ChartValueFormatter::new(|value| format!("{value:.1} mV")));
    }
    formatted_hover.update();
    let mut formatted_sample = 0;
    c.bench_function(
        "evangelion/charts_custom_format_hover_one_of_48_24_points",
        |b| {
            b.iter(|| {
                formatted_sample = (formatted_sample + 1) % 24;
                if let Some(mut chart) = formatted_hover
                    .world_mut()
                    .get_mut::<EvangelionChart>(formatted_entity)
                {
                    assert!(chart.set_hovered_sample(Some(formatted_sample)).is_ok());
                }
                formatted_hover.update();
            })
        },
    );
    let (mut range_app, range_entity) = scene(24, 48, ChartKind::Line);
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
    let (mut dots_app, dots_entity) = scene(24, 48, ChartKind::Line);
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
    let (mut area_idle, _) = scene(64, 12, ChartKind::Area);
    c.bench_function("evangelion/area_idle_12_64_points", |b| {
        b.iter(|| area_idle.update())
    });
    let (mut area_app, area_entity) = scene(64, 12, ChartKind::Area);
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
    c.bench_function("evangelion/bar_build_12_points_2_series", |b| {
        b.iter(|| black_box(bar_chart(12)))
    });
    let (mut bar_idle, _) = scene(12, 12, ChartKind::Bar);
    c.bench_function("evangelion/bar_idle_12_12_points", |b| {
        b.iter(|| bar_idle.update())
    });
    let (mut bar_app, bar_entity) = scene(12, 12, ChartKind::Bar);
    let samples: Vec<Vec<f32>> = (0..120)
        .map(|phase| {
            (0..12)
                .map(|index| 50.0 + 20.0 * (index as f32 * 0.3 + phase as f32 * 0.04).sin())
                .collect()
        })
        .collect();
    let mut sample = 0;
    c.bench_function("evangelion/bar_change_one_of_12_12_points", |b| {
        b.iter(|| {
            sample = (sample + 1) % samples.len();
            if let Some(mut chart) = bar_app.world_mut().get_mut::<EvangelionChart>(bar_entity) {
                assert!(chart.set_values(0, samples[sample].clone()).is_ok());
            }
            bar_app.update();
        })
    });
    let (mut spike_app, spike_entity) = scene(12, 12, ChartKind::Bar);
    let mut frame = 0u32;
    c.bench_function(
        "evangelion/bar_spike_source_clock_one_of_12_12_points",
        |b| {
            b.iter(|| {
                frame = frame.wrapping_add(1);
                if let Some(mut chart) = spike_app
                    .world_mut()
                    .get_mut::<EvangelionChart>(spike_entity)
                {
                    chart.spike = Some(BarSpike {
                        scale: 2.8,
                        phase: BarSpikePhase::sample_source(
                            (frame % 100) as f32 * (1000.0 / 60.0),
                            12,
                            false,
                        ),
                    });
                }
                spike_app.update();
            })
        },
    );
}

fn scene(points: usize, count: usize, kind: ChartKind) -> (App, Entity) {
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
        (match kind {
            ChartKind::Area => area_chart(points),
            ChartKind::Bar => bar_chart(points),
            ChartKind::Line => chart(points),
        })
        .view()
        .with_key(format!("chart:{index}"))
        .with_width(UiLength::Px(360.0))
        .with_height(UiLength::Px(240.0))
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
    assert!(
        app.world()
            .get::<UiLayoutResult>(changed)
            .is_some_and(|layout| layout.rect.width >= 360.0 && layout.rect.height >= 240.0)
    );
    (app, changed)
}
