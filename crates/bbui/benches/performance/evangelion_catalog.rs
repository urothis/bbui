use bbui::evangelion::{EvangelionPreset, EvangelionTheme, EvangelionVisuals, controls, display};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{
    AlertSeverity, DataTable, TableColumn, TableRow, WidgetNode, WidgetPlugin, WidgetTree,
};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
use std::hint::black_box;

fn sample_table(value: usize) -> DataTable {
    DataTable {
        columns: vec![
            TableColumn::new("UNIT", 140.0),
            TableColumn::new("SYNC", 110.0),
        ],
        rows: (0..8)
            .map(|index| TableRow {
                id: index as u64 + 1,
                cells: vec![format!("UNIT-{index:02}"), format!("{}%", value + index)],
            })
            .collect(),
        ..Default::default()
    }
}

fn catalog(theme: &EvangelionTheme, value: usize) -> WidgetNode {
    let visuals = EvangelionVisuals::default();
    WidgetNode::column([
        display::accordion(
            theme,
            [
                (
                    "pilot".into(),
                    "PILOT STATUS".into(),
                    value.is_multiple_of(2),
                    vec![WidgetNode::label("Synchronization stable")],
                ),
                (
                    "system".into(),
                    "SYSTEM STATUS".into(),
                    !value.is_multiple_of(2),
                    vec![WidgetNode::label("Diagnostics active")],
                ),
            ],
            &visuals,
        ),
        display::collapsible(
            theme,
            "details",
            "DETAILS",
            value.is_multiple_of(2),
            [WidgetNode::label("Host-owned details")],
            &visuals,
        ),
        display::alert(
            theme,
            if value.is_multiple_of(2) {
                AlertSeverity::Info
            } else {
                AlertSeverity::Warning
            },
            "CHANNEL STATUS",
            "Host-owned alert state",
            &visuals,
        ),
        controls::tabs(theme, ["STATUS", "PILOTS", "EVENTS"], value % 3, &visuals),
        controls::table(theme, "Unit readings", sample_table(value), &visuals),
    ])
}

fn scene() -> (App, Entity) {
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
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1280.0, 860.0), 1.0),
            UiLayoutNode::column(2.0),
        ))
        .id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    assert!(
        WidgetTree::new(catalog(&theme, 80).with_key("catalog"))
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
                .is_some_and(|key| key.0 == "catalog")
                .then_some(entry.id())
        });
    assert!(target.is_some());
    (app, target.unwrap_or(root))
}

pub fn bench(c: &mut Criterion) {
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    c.bench_function("evangelion/catalog_five_component_build", |b| {
        b.iter(|| black_box(catalog(&theme, black_box(80))))
    });
    let (mut idle, _) = scene();
    c.bench_function("evangelion/catalog_five_component_idle", |b| {
        b.iter(|| idle.update())
    });
    let (mut changed, target) = scene();
    let mut tick = 0usize;
    c.bench_function("evangelion/catalog_five_component_change", |b| {
        b.iter(|| {
            tick = tick.wrapping_add(1);
            assert!(
                WidgetTree::new(catalog(&theme, tick).with_key("catalog"))
                    .reconcile(changed.world_mut(), target)
                    .is_ok()
            );
            changed.update();
        })
    });
}
