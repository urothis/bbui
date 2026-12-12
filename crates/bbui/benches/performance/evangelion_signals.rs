use std::{hint::black_box, sync::Arc};

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone,
    signals::{EvangelionSyncView, SyncChannel, SyncModel, SyncViewKind},
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;

#[expect(clippy::expect_used, reason = "fixed benchmark inputs must validate")]
fn snapshot(points: usize, phase: f32) -> Arc<SyncModel> {
    let channels = (0..6)
        .map(|channel| {
            let history = (0..points)
                .map(|sample| 35.0 * (sample as f32 * 0.08 + phase + channel as f32).sin())
                .collect();
            SyncChannel::new(
                format!("link-{channel}"),
                format!("LINK {channel}"),
                35.0 * (phase + channel as f32).sin(),
                history,
                EvangelionTone::Live,
            )
        })
        .collect();
    Arc::new(SyncModel::new(channels, 30.0, 90.0, 1.0, 12.0).expect("valid sync model"))
}

#[expect(clippy::expect_used, reason = "fixed benchmark inputs must validate")]
fn scene(points: usize, count: usize, target_index: usize) -> (App, Entity) {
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
    let model = snapshot(points, 0.0);
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let nodes = (0..count).map(|index| {
        EvangelionSyncView::new(
            if index % 2 == 0 {
                SyncViewKind::PhasePlot
            } else {
                SyncViewKind::OffsetStrips
            },
            theme.clone(),
            Arc::clone(&model),
        )
        .expect("valid sync view")
        .view()
        .with_key(format!("sync:{index}"))
        .with_height(bbui_layout::UiLength::Px(240.0))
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
                .is_some_and(|key| key.0 == format!("sync:{target_index}"))
                .then_some(entry.id())
        })
        .unwrap_or(root);
    (app, changed)
}

pub fn bench(c: &mut Criterion) {
    c.bench_function("evangelion/signals_build_6x240", |b| {
        b.iter(|| black_box(snapshot(240, 0.0)))
    });
    let (mut idle_app, _) = scene(240, 48, 25);
    c.bench_function("evangelion/signals_idle_48_6x240", |b| {
        b.iter(|| idle_app.update())
    });
    for points in [32, 240] {
        let (mut app, entity) = scene(points, 48, 25);
        let mut phase = 0.0_f32;
        c.bench_function(
            &format!("evangelion/signals_change_one_of_48_6x{points}"),
            |b| {
                b.iter(|| {
                    phase += 0.02;
                    let model = snapshot(points, phase);
                    if let Some(mut view) = app.world_mut().get_mut::<EvangelionSyncView>(entity) {
                        view.model = model;
                    }
                    app.update();
                })
            },
        );
    }
    let (mut phase_app, phase_entity) = scene(240, 48, 24);
    let snapshots: Vec<_> = (0..120)
        .map(|step| snapshot(240, step as f32 * 0.02))
        .collect();
    let mut step = 0;
    c.bench_function("evangelion/phase_plot_change_one_of_48_6x240", |b| {
        b.iter(|| {
            step = (step + 1) % snapshots.len();
            if let Some(mut view) = phase_app
                .world_mut()
                .get_mut::<EvangelionSyncView>(phase_entity)
            {
                view.model = Arc::clone(&snapshots[step]);
            }
            phase_app.update();
        })
    });
}
