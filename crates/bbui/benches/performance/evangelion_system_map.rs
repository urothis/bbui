use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme,
    system_map::{
        EvangelionSystemMap, MapAlert, MapCascade, MapGeometry, MapLayout, MapState, MapTopology,
        system_map_fleet, system_map_triad,
    },
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
use std::{hint::black_box, sync::Arc};
fn map(topology: Arc<MapTopology>, state: MapState, layout: MapLayout) -> EvangelionSystemMap {
    let mut map = EvangelionSystemMap::new(
        EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark),
        topology,
        layout,
        false,
    );
    map.state = state;
    map
}
fn scene(
    count: usize,
    topology: Arc<MapTopology>,
    state: MapState,
    layout: MapLayout,
) -> (App, Entity) {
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
                Rect::new(0.0, 0.0, 1000.0, count as f32 * 570.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let nodes = (0..count).map(|index| {
        map(topology.clone(), state.clone(), layout)
            .view()
            .with_key(format!("map:{index}"))
            .with_height(bbui_layout::UiLength::Px(560.0))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let key = format!("map:{}", count / 2);
    let changed = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|candidate| candidate.0 == key)
            .then_some(entry.id())
    });
    assert!(changed.is_some(), "bench scene must include the target map");
    (app, changed.unwrap_or(root))
}
pub fn bench(c: &mut Criterion) {
    c.bench_function("evangelion/system_map_triad_build", |b| {
        b.iter(|| black_box(system_map_triad(MapAlert::Contact, &[])))
    });
    c.bench_function("evangelion/system_map_fleet_200_build", |b| {
        b.iter(|| black_box(system_map_fleet(&[], Some((8, 200)))))
    });
    let (Ok((triad, triad_state)), Ok((fleet, fleet_state))) = (
        system_map_triad(MapAlert::Contact, &[]),
        system_map_fleet(&[], Some((8, 200))),
    ) else {
        return;
    };
    c.bench_function("evangelion/system_map_triad_geometry", |b| {
        b.iter(|| black_box(MapGeometry::build(&triad, MapLayout::Triad, false)))
    });
    c.bench_function("evangelion/system_map_fleet_200_geometry", |b| {
        b.iter(|| black_box(MapGeometry::build(&fleet, MapLayout::Clusters, false)))
    });
    c.bench_function("evangelion/system_map_fleet_200_cascade_build", |b| {
        b.iter(|| black_box(MapCascade::new(&fleet, Some("relay-north"), 2500, 300)))
    });
    if let Ok(cascade) = MapCascade::new(&fleet, Some("relay-north"), 2500, 300) {
        c.bench_function("evangelion/system_map_fleet_200_cascade_snapshot", |b| {
            b.iter(|| black_box(cascade.snapshot(&fleet, 1300)))
        });
    }
    let (mut idle_app, _) = scene(12, triad.clone(), triad_state.clone(), MapLayout::Triad);
    c.bench_function("evangelion/system_map_triad_idle_12", |b| {
        b.iter(|| idle_app.update())
    });
    let (mut app, entity) = scene(12, triad, triad_state, MapLayout::Triad);
    let mut phase = 0.0_f32;
    c.bench_function("evangelion/system_map_triad_change_one_of_12", |b| {
        b.iter(|| {
            phase = (phase + 0.013).rem_euclid(1.0);
            if let Some(mut map) = app.world_mut().get_mut::<EvangelionSystemMap>(entity) {
                map.state.packet_phase = Some(phase);
            }
            app.update();
        })
    });
    let (mut fleet_app, fleet_entity) = scene(4, fleet, fleet_state, MapLayout::Clusters);
    let mut fleet_phase = 0.0_f32;
    c.bench_function("evangelion/system_map_fleet_200_change_one_of_4", |b| {
        b.iter(|| {
            fleet_phase = (fleet_phase + 0.013).rem_euclid(1.0);
            if let Some(mut map) = fleet_app
                .world_mut()
                .get_mut::<EvangelionSystemMap>(fleet_entity)
            {
                map.state.packet_phase = Some(fleet_phase);
            }
            fleet_app.update();
        })
    });
}
