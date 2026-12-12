use std::{hint::black_box, sync::Arc};

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone,
    signals::{EvangelionSyncBlock, EvangelionSyncView, SyncChannel, SyncModel, SyncViewKind},
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;

#[expect(clippy::expect_used, reason = "fixed benchmark model must validate")]
fn snapshot(phase: f32) -> Arc<SyncModel> {
    let channels = (0..6)
        .map(|index| {
            let history = (0..32)
                .map(|sample| 35.0 * (phase + index as f32 + sample as f32 * 0.1).sin())
                .collect();
            SyncChannel::new(
                format!("link-{index}"),
                format!("LINK {index}"),
                35.0 * (phase + index as f32).sin(),
                history,
                EvangelionTone::Live,
            )
        })
        .collect();
    Arc::new(SyncModel::new(channels, 30.0, 90.0, 1.0, 12.0).expect("valid model"))
}

#[expect(clippy::expect_used, reason = "fixed benchmark scene must validate")]
fn scope_scene(count: usize) -> (App, Entity) {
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
    let model = snapshot(0.0);
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let nodes = (0..count).map(|index| {
        EvangelionSyncView::new(SyncViewKind::Scope, theme.clone(), Arc::clone(&model))
            .expect("valid scope")
            .view()
            .with_key(format!("scope:{index}"))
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
                .is_some_and(|key| key.0 == format!("scope:{}", count / 2))
                .then_some(entry.id())
        })
        .unwrap_or(root);
    (app, changed)
}

#[expect(clippy::expect_used, reason = "fixed benchmark blocks must validate")]
fn block_scene(count: usize) -> (App, Entity) {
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
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 790.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let model = snapshot(0.0);
    let nodes = (0..count).map(|index| {
        EvangelionSyncBlock::new(theme.clone(), Arc::clone(&model))
            .expect("valid block")
            .view()
            .expect("valid block view")
            .with_key(format!("block:{index}"))
            .with_width(bbui_layout::UiLength::Px(830.0))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let target = app
        .world()
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<UiKey>()
                .is_some_and(|key| key.0 == format!("block:{}", count / 2))
                .then_some(entry.id())
        })
        .expect("middle block exists");
    (app, target)
}

#[expect(clippy::expect_used, reason = "fixed benchmark block must validate")]
pub fn bench(c: &mut Criterion) {
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let model = snapshot(0.0);
    let block = EvangelionSyncBlock::new(theme, model).expect("valid block");
    c.bench_function("evangelion/sync_block_compose_full", |b| {
        b.iter(|| black_box(block.view().expect("valid full block")))
    });
    let (mut block_idle, _) = block_scene(4);
    c.bench_function("evangelion/sync_block_idle_four", |b| {
        b.iter(|| block_idle.update())
    });
    let (mut block_changed, target) = block_scene(4);
    let samples: Vec<_> = (0..120)
        .map(|frame| snapshot(frame as f32 * 0.05))
        .collect();
    let mut sample = 0;
    c.bench_function("evangelion/sync_block_change_one_of_four", |b| {
        b.iter(|| {
            sample = (sample + 1) % samples.len();
            let mut next = block.clone();
            next.model = Arc::clone(&samples[sample]);
            assert!(
                WidgetTree::new(
                    next.view()
                        .expect("valid full block")
                        .with_key("block:2")
                        .with_width(bbui_layout::UiLength::Px(830.0))
                )
                .reconcile(block_changed.world_mut(), target)
                .is_ok()
            );
            block_changed.update();
        })
    });
    let (mut idle_app, _) = scope_scene(12);
    c.bench_function("evangelion/scope_idle_12", |b| b.iter(|| idle_app.update()));
    let (mut app, entity) = scope_scene(12);
    let mut phase = 0.0_f32;
    c.bench_function("evangelion/scope_change_one_of_12", |b| {
        b.iter(|| {
            phase += 0.02;
            if let Some(mut view) = app.world_mut().get_mut::<EvangelionSyncView>(entity) {
                view.model = snapshot(phase);
            }
            app.update();
        })
    });
}
