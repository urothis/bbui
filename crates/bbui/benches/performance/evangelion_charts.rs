use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone,
    charts::{ChartKind, ChartSeries, EvangelionChart},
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

pub fn bench(c: &mut Criterion) {
    c.bench_function("evangelion/charts_build_24_points_2_series", |b| {
        b.iter(|| black_box(chart(24)))
    });
    let (mut idle_app, _) = scene(24);
    c.bench_function("evangelion/charts_idle_48", |b| {
        b.iter(|| idle_app.update())
    });
    for points in [24, 256] {
        let (mut app, entity) = scene(points);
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
}

fn scene(points: usize) -> (App, Entity) {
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
    let nodes = (0..48).map(|index| chart(points).view().with_key(format!("chart:{index}")));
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
                .is_some_and(|key| key.0 == "chart:24")
                .then_some(entry.id())
        })
        .unwrap_or(root);
    (app, changed)
}
