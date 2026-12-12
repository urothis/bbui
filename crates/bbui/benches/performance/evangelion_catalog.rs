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
use std::time::{Duration, Instant};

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

fn table_one_cell(theme: &EvangelionTheme, value: usize) -> WidgetNode {
    let mut data = sample_table(80);
    data.rows[0].cells[1] = format!("{value}%");
    controls::table(theme, "Unit readings", data, &EvangelionVisuals::default())
}

fn disclosure(theme: &EvangelionTheme, value: usize) -> WidgetNode {
    display::collapsible(
        theme,
        "details",
        "DETAILS",
        value.is_multiple_of(2),
        [WidgetNode::label("Host-owned details")],
        &EvangelionVisuals::default(),
    )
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

fn alert_view(theme: &EvangelionTheme, value: usize) -> WidgetNode {
    display::alert(
        theme,
        if value.is_multiple_of(2) {
            AlertSeverity::Info
        } else {
            AlertSeverity::Warning
        },
        "CHANNEL STATUS",
        format!("Host-owned alert state {value}"),
        &EvangelionVisuals::default(),
    )
}

fn scene(view: fn(&EvangelionTheme, usize) -> WidgetNode) -> (App, Entity) {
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
        WidgetTree::new(view(&theme, 80).with_key("catalog"))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let target = app.world().iter_entities().find_map(|entry| {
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
    c.bench_function("evangelion/catalog_alert_build", |b| {
        b.iter(|| black_box(alert_view(&theme, black_box(80))))
    });
    let (mut alert_idle, _) = scene(alert_view);
    c.bench_function("evangelion/catalog_alert_idle", |b| {
        b.iter(|| alert_idle.update())
    });
    let (mut alert_changed, alert_target) = scene(alert_view);
    let mut alert_tick = 80usize;
    c.bench_function("evangelion/catalog_alert_change", |b| {
        b.iter(|| {
            alert_tick = alert_tick.wrapping_add(1);
            assert!(
                WidgetTree::new(alert_view(&theme, alert_tick).with_key("catalog"))
                    .reconcile(alert_changed.world_mut(), alert_target)
                    .is_ok()
            );
            alert_changed.update();
        })
    });
    c.bench_function("evangelion/catalog_five_component_build", |b| {
        b.iter(|| black_box(catalog(&theme, black_box(80))))
    });
    let (mut idle, _) = scene(catalog);
    c.bench_function("evangelion/catalog_five_component_idle", |b| {
        b.iter(|| idle.update())
    });
    let (mut changed, target) = scene(catalog);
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
    let (mut table_changed, table_target) = scene(table_one_cell);
    let mut table_tick = 80usize;
    c.bench_function("evangelion/catalog_table_one_cell_change", |b| {
        b.iter(|| {
            table_tick = table_tick.wrapping_add(1);
            assert!(
                WidgetTree::new(table_one_cell(&theme, table_tick).with_key("catalog"))
                    .reconcile(table_changed.world_mut(), table_target)
                    .is_ok()
            );
            table_changed.update();
        })
    });
    let (mut direct_table, direct_target) = scene(table_one_cell);
    let mut direct_tick = 80usize;
    c.bench_function("evangelion/catalog_table_one_cell_direct_update", |b| {
        b.iter(|| {
            direct_tick = direct_tick.wrapping_add(1);
            if let Some(mut table) = direct_table.world_mut().get_mut::<DataTable>(direct_target) {
                table.rows[0].cells[1] = format!("{direct_tick}%");
            }
            direct_table.update();
        })
    });
    let (mut reconcile_only, reconcile_target) = scene(table_one_cell);
    let mut reconcile_tick = 80usize;
    c.bench_function("evangelion/catalog_table_one_cell_reconcile_only", |b| {
        b.iter_custom(|iterations| {
            let mut measured = Duration::ZERO;
            for _ in 0..iterations {
                reconcile_tick = reconcile_tick.wrapping_add(1);
                let node = table_one_cell(&theme, reconcile_tick).with_key("catalog");
                let start = Instant::now();
                assert!(
                    WidgetTree::new(node)
                        .reconcile(reconcile_only.world_mut(), reconcile_target)
                        .is_ok()
                );
                measured += start.elapsed();
                reconcile_only.update();
            }
            measured
        })
    });
    let (mut disclosure_changed, disclosure_target) = scene(disclosure);
    let mut disclosure_tick = 80usize;
    c.bench_function("evangelion/catalog_disclosure_toggle", |b| {
        b.iter(|| {
            disclosure_tick = disclosure_tick.wrapping_add(1);
            assert!(
                WidgetTree::new(disclosure(&theme, disclosure_tick).with_key("catalog"))
                    .reconcile(disclosure_changed.world_mut(), disclosure_target)
                    .is_ok()
            );
            disclosure_changed.update();
        })
    });
}
