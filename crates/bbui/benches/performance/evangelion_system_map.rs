use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme,
    system_map::{
        EvangelionSystemMap, MapAlert, MapCascade, MapGeometry, MapLayout, MapState, MapStatus,
        MapTopology, SystemMapNodeAccessibility, SystemMapNodeControl, system_map_fleet,
        system_map_triad,
    },
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{
    a11y::AccessibilityNode,
    app::App,
    asset::AssetPlugin,
    clipboard::ClipboardPlugin,
    ecs::entity::Entity,
    input::InputPlugin,
    prelude::{ImagePlugin, MinimalPlugins, Window},
    time::Time,
    window::WindowPlugin,
};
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
    accessible: bool,
    full_plugin: bool,
) -> (App, Entity) {
    let mut app = App::new();
    if full_plugin {
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .add_plugins(WindowPlugin {
                primary_window: None,
                ..Default::default()
            })
            .add_plugins((ImagePlugin::default(), InputPlugin, ClipboardPlugin));
        app.add_plugins(bbui::BbuiPlugin);
        if !accessible {
            app.world_mut()
                .remove_resource::<SystemMapNodeAccessibility>();
        }
    } else {
        app.add_plugins((
            CorePlugin,
            StylePlugin,
            LayoutPlugin,
            TextPlugin,
            WidgetPlugin,
        ));
        app.insert_resource(Time::<()>::default());
        if accessible {
            app.init_resource::<SystemMapNodeAccessibility>();
        }
    }
    let window = if full_plugin {
        app.world_mut().spawn(Window::default()).id()
    } else {
        app.world_mut().spawn_empty().id()
    };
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
    for _ in 0..if full_plugin { 3 } else { 1 } {
        app.update();
    }
    if accessible {
        let semantic_count = app
            .world()
            .iter_entities()
            .filter(|entry| {
                entry.get::<SystemMapNodeControl>().is_some()
                    && (!full_plugin || entry.get::<AccessibilityNode>().is_some())
            })
            .count();
        assert_eq!(semantic_count, count * topology.nodes().len());
    }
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
    let (mut idle_app, _) = scene(
        12,
        triad.clone(),
        triad_state.clone(),
        MapLayout::Triad,
        false,
        false,
    );
    c.bench_function("evangelion/system_map_triad_idle_12", |b| {
        b.iter(|| idle_app.update())
    });
    let (mut app, entity) = scene(12, triad, triad_state, MapLayout::Triad, false, false);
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
    let (mut fleet_app, fleet_entity) = scene(
        4,
        fleet.clone(),
        fleet_state.clone(),
        MapLayout::Clusters,
        false,
        false,
    );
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
    let (mut accessible_idle, _) = scene(
        4,
        fleet.clone(),
        fleet_state.clone(),
        MapLayout::Clusters,
        true,
        false,
    );
    c.bench_function("evangelion/system_map_fleet_200_accessible_idle_4", |b| {
        b.iter(|| accessible_idle.update())
    });
    let (mut accessible_changed, accessible_entity) = scene(
        4,
        fleet.clone(),
        fleet_state.clone(),
        MapLayout::Clusters,
        true,
        false,
    );
    let mut accessible_phase = 0.0_f32;
    c.bench_function(
        "evangelion/system_map_fleet_200_accessible_packet_one_of_4",
        |b| {
            b.iter(|| {
                accessible_phase = (accessible_phase + 0.013).rem_euclid(1.0);
                if let Some(mut map) = accessible_changed
                    .world_mut()
                    .get_mut::<EvangelionSystemMap>(accessible_entity)
                {
                    map.state.packet_phase = Some(accessible_phase);
                }
                accessible_changed.update();
            })
        },
    );
    let (mut accessible_status, status_entity) = scene(
        4,
        fleet.clone(),
        fleet_state.clone(),
        MapLayout::Clusters,
        true,
        false,
    );
    let mut status_failed = false;
    c.bench_function(
        "evangelion/system_map_fleet_200_accessible_status_one_of_4",
        |b| {
            b.iter(|| {
                status_failed = !status_failed;
                if let Some(mut map) = accessible_status
                    .world_mut()
                    .get_mut::<EvangelionSystemMap>(status_entity)
                {
                    map.state.set_status(
                        0,
                        if status_failed {
                            MapStatus::Fail
                        } else {
                            MapStatus::Ok
                        },
                    );
                }
                accessible_status.update();
            })
        },
    );
    let (mut full_without_nodes, _) = scene(
        4,
        fleet.clone(),
        fleet_state.clone(),
        MapLayout::Clusters,
        false,
        true,
    );
    c.bench_function(
        "evangelion/system_map_fleet_200_full_plugin_idle_without_nodes_4",
        |b| b.iter(|| full_without_nodes.update()),
    );
    let (mut full_with_nodes, _) = scene(
        4,
        fleet.clone(),
        fleet_state.clone(),
        MapLayout::Clusters,
        true,
        true,
    );
    c.bench_function(
        "evangelion/system_map_fleet_200_full_plugin_idle_with_nodes_4",
        |b| b.iter(|| full_with_nodes.update()),
    );
    let (mut full_packet_without, packet_without_entity) = scene(
        4,
        fleet.clone(),
        fleet_state.clone(),
        MapLayout::Clusters,
        false,
        true,
    );
    let mut packet_without_phase = 0.0_f32;
    c.bench_function(
        "evangelion/system_map_fleet_200_full_plugin_packet_without_nodes_4",
        |b| {
            b.iter(|| {
                packet_without_phase = (packet_without_phase + 0.013).rem_euclid(1.0);
                if let Some(mut map) = full_packet_without
                    .world_mut()
                    .get_mut::<EvangelionSystemMap>(packet_without_entity)
                {
                    map.state.packet_phase = Some(packet_without_phase);
                }
                full_packet_without.update();
            })
        },
    );
    let (mut full_packet_with, packet_with_entity) = scene(
        4,
        fleet.clone(),
        fleet_state.clone(),
        MapLayout::Clusters,
        true,
        true,
    );
    let mut packet_with_phase = 0.0_f32;
    c.bench_function(
        "evangelion/system_map_fleet_200_full_plugin_packet_with_nodes_4",
        |b| {
            b.iter(|| {
                packet_with_phase = (packet_with_phase + 0.013).rem_euclid(1.0);
                if let Some(mut map) = full_packet_with
                    .world_mut()
                    .get_mut::<EvangelionSystemMap>(packet_with_entity)
                {
                    map.state.packet_phase = Some(packet_with_phase);
                }
                full_packet_with.update();
            })
        },
    );
    let (mut full_baseline, baseline_entity) = scene(
        4,
        fleet.clone(),
        fleet_state.clone(),
        MapLayout::Clusters,
        false,
        true,
    );
    let mut baseline_failed = false;
    c.bench_function(
        "evangelion/system_map_fleet_200_full_plugin_status_without_nodes_4",
        |b| {
            b.iter(|| {
                baseline_failed = !baseline_failed;
                if let Some(mut map) = full_baseline
                    .world_mut()
                    .get_mut::<EvangelionSystemMap>(baseline_entity)
                {
                    map.state.set_status(
                        0,
                        if baseline_failed {
                            MapStatus::Fail
                        } else {
                            MapStatus::Ok
                        },
                    );
                }
                full_baseline.update();
            })
        },
    );
    let (mut full_status, full_status_entity) =
        scene(4, fleet, fleet_state, MapLayout::Clusters, true, true);
    let mut full_status_failed = false;
    c.bench_function(
        "evangelion/system_map_fleet_200_full_plugin_status_one_of_4",
        |b| {
            b.iter(|| {
                full_status_failed = !full_status_failed;
                if let Some(mut map) = full_status
                    .world_mut()
                    .get_mut::<EvangelionSystemMap>(full_status_entity)
                {
                    map.state.set_status(
                        0,
                        if full_status_failed {
                            MapStatus::Fail
                        } else {
                            MapStatus::Ok
                        },
                    );
                }
                full_status.update();
            })
        },
    );
}
