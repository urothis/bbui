use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme,
    connectors::{
        ConnectorAutoplay, ConnectorLabels, ConnectorLinkAccessibility, ConnectorPreset,
        ConnectorSeating, EvangelionConnectors,
    },
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
use std::hint::black_box;

fn wall(labels: ConnectorLabels) -> EvangelionConnectors {
    let mut wall = EvangelionConnectors::new(EvangelionTheme::new(
        EvangelionPreset::Original,
        ThemeKind::Dark,
    ));
    wall.seating = ConnectorSeating::preset(ConnectorPreset::Critical);
    wall.labels = labels;
    wall
}

fn scene(count: usize, labels: ConnectorLabels) -> (App, Entity) {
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
                Rect::new(0.0, 0.0, 1280.0, 530.0 * count as f32),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let nodes = (0..count).map(|index| {
        wall(labels)
            .view()
            .with_key(format!("connectors:{index}"))
            .with_height(bbui_layout::UiLength::Px(520.0))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let key = format!("connectors:{}", count / 2);
    let changed = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|candidate| candidate.0 == key)
            .then_some(entry.id())
    });
    assert!(
        changed.is_some(),
        "bench scene must include the target connector wall"
    );
    let changed = changed.unwrap_or(root);
    (app, changed)
}

pub fn bench(c: &mut Criterion) {
    c.bench_function("evangelion/connectors_build", |b| {
        b.iter(|| black_box(wall(ConnectorLabels::All)))
    });
    let target = ConnectorSeating::preset(ConnectorPreset::Critical);
    c.bench_function("evangelion/connectors_sweep_model", |b| {
        b.iter(|| black_box(ConnectorSeating::sweep(target, 0.65)))
    });
    let mut tick = 0_u64;
    c.bench_function("evangelion/connectors_autoplay_model", |b| {
        b.iter(|| {
            tick = tick.wrapping_add(1);
            black_box(ConnectorSeating::autoplay(
                target,
                tick,
                ConnectorAutoplay::default(),
            ))
        })
    });
    let (mut idle_app, _) = scene(12, ConnectorLabels::All);
    c.bench_function("evangelion/connectors_idle_12", |b| {
        b.iter(|| idle_app.update())
    });
    let (mut app, entity) = scene(12, ConnectorLabels::All);
    let mut progress = 0.0_f32;
    c.bench_function("evangelion/connectors_change_one_of_12", |b| {
        b.iter(|| {
            progress = (progress + 0.011).rem_euclid(1.0);
            if let Some(mut wall) = app.world_mut().get_mut::<EvangelionConnectors>(entity) {
                if let Ok(seating) = ConnectorSeating::sweep(target, progress) {
                    wall.seating = seating;
                }
                wall.sweep_front = Some(progress);
            }
            app.update();
        })
    });
    let (mut no_text_app, _) = scene(12, ConnectorLabels::None);
    c.bench_function("evangelion/connectors_no_text_idle_12", |b| {
        b.iter(|| no_text_app.update())
    });
    let (mut accessible_idle, _) = scene(12, ConnectorLabels::All);
    accessible_idle.init_resource::<ConnectorLinkAccessibility>();
    accessible_idle.update();
    c.bench_function("evangelion/connectors_accessible_idle_12", |b| {
        b.iter(|| accessible_idle.update())
    });
    let (mut accessible_changed, accessible_target) = scene(12, ConnectorLabels::All);
    accessible_changed.init_resource::<ConnectorLinkAccessibility>();
    accessible_changed.update();
    let mut accessible_progress = 0.0_f32;
    c.bench_function("evangelion/connectors_accessible_change_one_of_12", |b| {
        b.iter(|| {
            accessible_progress = (accessible_progress + 0.011).rem_euclid(1.0);
            if let Some(mut wall) = accessible_changed
                .world_mut()
                .get_mut::<EvangelionConnectors>(accessible_target)
            {
                if let Ok(seating) = ConnectorSeating::sweep(target, accessible_progress) {
                    wall.seating = seating;
                }
                wall.sweep_front = Some(accessible_progress);
            }
            accessible_changed.update();
        })
    });
}
