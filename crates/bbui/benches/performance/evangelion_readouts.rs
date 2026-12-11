use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone, EvangelionVisuals,
    display::{StatTileOptions, StatusPlateOptions, stat_tile_with, status_plate_with},
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
use std::hint::black_box;

fn stat(value: f32) -> StatTileOptions {
    StatTileOptions {
        label: Some("SYNC RATIO".into()),
        label_jp: Some("同期率".into()),
        value: Some(format!("{value:.1}")),
        unit: Some("%".into()),
        caption: Some("MEAN COS Δφ".into()),
        tone: EvangelionTone::Nominal,
        ..Default::default()
    }
}

pub fn bench(c: &mut Criterion) {
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    c.bench_function("evangelion/readout_stat_tile_full_build", |b| {
        b.iter(|| black_box(stat_tile_with(&theme, &stat(black_box(89.8)), &visuals)))
    });
    c.bench_function("evangelion/readout_status_plate_live_build", |b| {
        b.iter(|| {
            black_box(status_plate_with(
                &theme,
                &StatusPlateOptions {
                    tone: EvangelionTone::Danger,
                    label_jp: Some("警報".into()),
                    ..Default::default()
                },
                &visuals,
            ))
        })
    });
    let (mut idle, _) = scene(48);
    c.bench_function("evangelion/readout_stat_tile_idle_48", |b| {
        b.iter(|| idle.update())
    });
    let (mut changed, target) = scene(48);
    let mut tick = 0u64;
    c.bench_function("evangelion/readout_stat_tile_change_one_of_48", |b| {
        b.iter(|| {
            tick = tick.wrapping_add(1);
            let node = stat_tile_with(&theme, &stat(80.0 + (tick % 100) as f32 * 0.1), &visuals)
                .with_key("stat:24");
            assert!(
                WidgetTree::new(node)
                    .reconcile(changed.world_mut(), target)
                    .is_ok()
            );
            changed.update();
        })
    });
    let (mut plate_idle, _) = plate_scene(48);
    c.bench_function("evangelion/readout_status_plate_idle_48", |b| {
        b.iter(|| plate_idle.update())
    });
    let (mut plate_changed, plate_target) = plate_scene(48);
    let mut plate_tick = 0u64;
    c.bench_function("evangelion/readout_status_plate_change_one_of_48", |b| {
        b.iter(|| {
            plate_tick = plate_tick.wrapping_add(1);
            let node = status_plate_with(
                &theme,
                &StatusPlateOptions {
                    tone: if plate_tick.is_multiple_of(2) {
                        EvangelionTone::Nominal
                    } else {
                        EvangelionTone::Danger
                    },
                    ..Default::default()
                },
                &visuals,
            )
            .with_key("plate:24");
            assert!(
                WidgetTree::new(node)
                    .reconcile(plate_changed.world_mut(), plate_target)
                    .is_ok()
            );
            plate_changed.update();
        })
    });
}

fn scene(count: usize) -> (App, Entity) {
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
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 110.0),
                1.0,
            ),
            UiLayoutNode::column(2.0),
        ))
        .id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    let nodes = (0..count).map(|index| {
        stat_tile_with(&theme, &stat(89.8), &visuals).with_key(format!("stat:{index}"))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let target = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|key| key.0 == "stat:24")
            .then_some(entry.id())
    });
    assert!(target.is_some());
    (app, target.unwrap_or(root))
}

fn plate_scene(count: usize) -> (App, Entity) {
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
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 48.0),
                1.0,
            ),
            UiLayoutNode::column(2.0),
        ))
        .id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    let nodes = (0..count).map(|index| {
        status_plate_with(
            &theme,
            &StatusPlateOptions {
                tone: EvangelionTone::Nominal,
                ..Default::default()
            },
            &visuals,
        )
        .with_key(format!("plate:{index}"))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let target = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|key| key.0 == "plate:24")
            .then_some(entry.id())
    });
    assert!(target.is_some());
    (app, target.unwrap_or(root))
}
