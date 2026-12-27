use bbui_core::{CorePlugin, UiChildren, UiKey, UiNode};
use bbui_eva::{
    EvaPreset, EvaTheme,
    connectors::{
        ConnectorAutoplay, ConnectorCouplingMotion, ConnectorCouplingSample, ConnectorLabels,
        ConnectorLinkAccessibility, ConnectorLinkControl, ConnectorPreset, ConnectorSeating,
        ConnectorVariant, EvaConnectors, connector_order,
    },
};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_render::{DisplayList, Primitive};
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
use std::hint::black_box;

fn wall(labels: ConnectorLabels) -> EvaConnectors {
    let mut wall = EvaConnectors::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
    wall.seating = ConnectorSeating::preset(ConnectorPreset::Critical);
    wall.labels = labels;
    wall
}

fn scene_with_plugins(
    count: usize,
    labels: ConnectorLabels,
    full_plugin: bool,
    semantic_links: bool,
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
        app.add_plugins(bbui::BbuiPlugin)
            .add_plugins(bbui_eva::EvaPlugin);
        if !semantic_links {
            app.world_mut()
                .remove_resource::<ConnectorLinkAccessibility>();
        }
    } else {
        app.add_plugins((
            CorePlugin,
            StylePlugin,
            LayoutPlugin,
            TextPlugin,
            WidgetPlugin,
        ));
        app.add_plugins(bbui_eva::EvaPlugin);
        if !semantic_links {
            app.world_mut()
                .remove_resource::<ConnectorLinkAccessibility>();
        }
    }
    if !full_plugin {
        app.insert_resource(Time::<()>::default());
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
    for _ in 0..3 {
        app.update();
    }
    if full_plugin {
        let accessible_links = app
            .world()
            .iter_entities()
            .filter(|entry| {
                entry.get::<ConnectorLinkControl>().is_some()
                    && entry.get::<AccessibilityNode>().is_some()
            })
            .count();
        assert_eq!(
            accessible_links,
            if semantic_links { count * 95 } else { 0 },
            "full-plugin benchmark must exercise all connector semantic nodes"
        );
    }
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
    if full_plugin {
        let child_traces = app
            .world()
            .get::<UiChildren>(changed)
            .into_iter()
            .flat_map(|children| &children.0)
            .filter_map(|child| {
                app.world()
                    .resource::<DisplayList>()
                    .widget_fragments()
                    .get(child)
            })
            .flat_map(|fragment| &fragment.items)
            .filter(|item| matches!(item.primitive, Primitive::Bezier { .. }))
            .count();
        assert!(
            child_traces > 40,
            "retained wiring must publish its trace fragment"
        );
    }
    (app, changed)
}

fn scene(count: usize, labels: ConnectorLabels) -> (App, Entity) {
    scene_with_plugins(count, labels, false, false)
}

pub fn bench(c: &mut Criterion) {
    c.bench_function("eva/connectors_build", |b| {
        b.iter(|| black_box(wall(ConnectorLabels::All)))
    });
    let target = ConnectorSeating::preset(ConnectorPreset::Critical);
    c.bench_function("eva/connectors_sweep_model", |b| {
        b.iter(|| black_box(ConnectorSeating::sweep(target, 0.65)))
    });
    c.bench_function("eva/connectors_coupling_sample_95", |b| {
        b.iter(|| {
            let mut joined = 0.0;
            for bar in connector_order() {
                joined += ConnectorCouplingSample::sweep(bar, true, black_box(760), false).join;
            }
            black_box(joined)
        })
    });
    let mut tick = 0_u64;
    c.bench_function("eva/connectors_autoplay_model", |b| {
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
    c.bench_function("eva/connectors_idle_12", |b| b.iter(|| idle_app.update()));
    let (mut app, entity) = scene(12, ConnectorLabels::All);
    let mut progress = 0.0_f32;
    c.bench_function("eva/connectors_change_one_of_12", |b| {
        b.iter(|| {
            progress = (progress + 0.011).rem_euclid(1.0);
            if let Some(mut wall) = app.world_mut().get_mut::<EvaConnectors>(entity) {
                wall.seating = target;
                wall.sweep_front = Some(progress);
            }
            app.update();
        })
    });
    let (mut styled_app, styled_entity) = scene_with_plugins(12, ConnectorLabels::All, true, true);
    if let Some(mut wall) = styled_app
        .world_mut()
        .get_mut::<EvaConnectors>(styled_entity)
    {
        wall.style.viewport_padding = 44.0;
        wall.style.bar_thickness = 1.2;
        wall.style.trace_width = 1.2;
        wall.style.seated_glow = 0.5;
    }
    styled_app.update();
    let mut styled_progress = 0.0_f32;
    c.bench_function("eva/connectors_full_plugin_styled_sweep_one_of_12", |b| {
        b.iter(|| {
            styled_progress = (styled_progress + 0.011).rem_euclid(1.0);
            if let Some(mut wall) = styled_app
                .world_mut()
                .get_mut::<EvaConnectors>(styled_entity)
            {
                wall.sweep_front = Some(styled_progress);
            }
            styled_app.update();
        })
    });
    let (mut no_text_app, _) = scene(12, ConnectorLabels::None);
    c.bench_function("eva/connectors_no_text_idle_12", |b| {
        b.iter(|| no_text_app.update())
    });
    let (mut accessible_idle, _) = scene(12, ConnectorLabels::All);
    accessible_idle.init_resource::<ConnectorLinkAccessibility>();
    accessible_idle.update();
    c.bench_function("eva/connectors_accessible_idle_12", |b| {
        b.iter(|| accessible_idle.update())
    });
    let (mut accessible_changed, accessible_target) = scene(12, ConnectorLabels::All);
    accessible_changed.init_resource::<ConnectorLinkAccessibility>();
    accessible_changed.update();
    let mut accessible_progress = 0.0_f32;
    c.bench_function("eva/connectors_accessible_change_one_of_12", |b| {
        b.iter(|| {
            accessible_progress = (accessible_progress + 0.011).rem_euclid(1.0);
            if let Some(mut wall) = accessible_changed
                .world_mut()
                .get_mut::<EvaConnectors>(accessible_target)
            {
                wall.seating = target;
                wall.sweep_front = Some(accessible_progress);
            }
            accessible_changed.update();
        })
    });
    let (mut full_idle, _) = scene_with_plugins(12, ConnectorLabels::All, true, true);
    c.bench_function("eva/connectors_full_plugin_idle_12", |b| {
        b.iter(|| full_idle.update())
    });
    let (mut full_changed, full_target) = scene_with_plugins(12, ConnectorLabels::All, true, true);
    let mut full_progress = 0.0_f32;
    c.bench_function("eva/connectors_full_plugin_change_one_of_12", |b| {
        b.iter(|| {
            full_progress = (full_progress + 0.011).rem_euclid(1.0);
            if let Some(mut wall) = full_changed
                .world_mut()
                .get_mut::<EvaConnectors>(full_target)
            {
                wall.seating = target;
                wall.sweep_front = Some(full_progress);
            }
            full_changed.update();
        })
    });
    let (mut full_baseline_idle, _) = scene_with_plugins(12, ConnectorLabels::All, true, false);
    c.bench_function("eva/connectors_full_plugin_no_links_idle_12", |b| {
        b.iter(|| full_baseline_idle.update())
    });
    let (mut full_baseline, baseline_target) =
        scene_with_plugins(12, ConnectorLabels::All, true, false);
    let mut baseline_progress = 0.0_f32;
    c.bench_function(
        "eva/connectors_full_plugin_no_links_change_one_of_12",
        |b| {
            b.iter(|| {
                baseline_progress = (baseline_progress + 0.011).rem_euclid(1.0);
                if let Some(mut wall) = full_baseline
                    .world_mut()
                    .get_mut::<EvaConnectors>(baseline_target)
                {
                    wall.seating = target;
                    wall.sweep_front = Some(baseline_progress);
                }
                full_baseline.update();
            })
        },
    );
    let configure_coupling = |app: &mut App, entity: Entity| {
        if let Some(mut wall) = app.world_mut().get_mut::<EvaConnectors>(entity) {
            let theme = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
            wall.set_theme(theme);
            wall.variant = ConnectorVariant::Coupling;
            wall.seating = target;
        }
        app.update();
    };
    let (mut coupling_app, coupling_target) = scene(12, ConnectorLabels::All);
    configure_coupling(&mut coupling_app, coupling_target);
    let mut coupling_progress = 0.0_f32;
    c.bench_function("eva/connectors_coupling_change_one_of_12", |b| {
        b.iter(|| {
            coupling_progress = (coupling_progress + 0.011).rem_euclid(1.0);
            if let Some(mut wall) = coupling_app
                .world_mut()
                .get_mut::<EvaConnectors>(coupling_target)
            {
                wall.sweep_front = Some(coupling_progress);
            }
            coupling_app.update();
        })
    });
    let (mut full_coupling_app, full_coupling_target) =
        scene_with_plugins(12, ConnectorLabels::All, true, true);
    configure_coupling(&mut full_coupling_app, full_coupling_target);
    let mut full_coupling_progress = 0.0_f32;
    c.bench_function(
        "eva/connectors_full_plugin_coupling_change_one_of_12",
        |b| {
            b.iter(|| {
                full_coupling_progress = (full_coupling_progress + 0.011).rem_euclid(1.0);
                if let Some(mut wall) = full_coupling_app
                    .world_mut()
                    .get_mut::<EvaConnectors>(full_coupling_target)
                {
                    wall.sweep_front = Some(full_coupling_progress);
                }
                full_coupling_app.update();
            })
        },
    );
    let (mut full_click_app, full_click_target) =
        scene_with_plugins(12, ConnectorLabels::All, true, true);
    configure_coupling(&mut full_click_app, full_click_target);
    let mut click_elapsed = 0_u32;
    c.bench_function("eva/connectors_full_plugin_coupling_one_click_frame", |b| {
        b.iter(|| {
            click_elapsed = (click_elapsed + 17) % 390;
            if let Some(mut wall) = full_click_app
                .world_mut()
                .get_mut::<EvaConnectors>(full_click_target)
            {
                let _ = wall.set_coupling_motion(ConnectorCouplingMotion {
                    index: 0,
                    elapsed_ms: click_elapsed,
                    from_join: 0.0,
                });
            }
            full_click_app.update();
        })
    });
}
