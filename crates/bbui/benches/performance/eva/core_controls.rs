use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_eva::{
    EvaPreset, EvaTheme, EvaVisuals,
    controls::{self, ButtonVariant, ToggleGroupModel},
};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{DataTable, TableColumn, TableRow, WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
use std::hint::black_box;
#[expect(
    clippy::expect_used,
    reason = "the benchmark uses fixed, validated fixture IDs"
)]
fn model(pressed: &[&str]) -> ToggleGroupModel {
    ToggleGroupModel::new(
        [
            ("01".into(), "AMYGDALA".into()),
            ("02".into(), "HIPPOCAMPUS".into()),
            ("03".into(), "PARIETAL".into()),
            ("04".into(), "MOTOR".into()),
            ("05".into(), "A10 SYNAPSE".into()),
        ],
        pressed.iter().map(|id| (*id).to_owned()),
        true,
    )
    .expect("benchmark fixture IDs are valid")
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
    app.add_plugins(bbui_eva::EvaPlugin);
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 100.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
    let nodes = (0..count).map(|at| {
        model(&["01", "05"])
            .view(&theme, &visuals)
            .with_key(format!("toggle:{at}"))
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
            .is_some_and(|key| key.0 == format!("toggle:{}", count / 2))
            .then_some(entry.id())
    });
    assert!(target.is_some(), "bench scene must include target group");
    (app, target.unwrap_or(root))
}

fn labeled_input_scene(count: usize) -> App {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
    ));
    app.add_plugins(bbui_eva::EvaPlugin);
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 56.0),
                1.0,
            ),
            UiLayoutNode::column(2.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
    let nodes = (0..count)
        .map(|index| controls::input(&theme, format!("Channel {index}"), "READY", &visuals));
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    app
}

fn bilingual_switch_scene(count: usize) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
    ));
    app.add_plugins(bbui_eva::EvaPlugin);
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 60.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
    let nodes = (0..count).map(|index| {
        bbui_eva::switch_row_with_japanese(
            &theme,
            format!("POWER CIRCUIT {index}"),
            Some("電源回路"),
            true,
            &visuals,
        )
        .with_key(format!("switch:{index}"))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    for _ in 0..3 {
        app.update();
    }
    let target = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|key| key.0 == format!("switch:{}", count / 2))
            .then_some(entry.id())
    });
    assert!(target.is_some(), "bench scene must include target switch");
    (app, target.unwrap_or(root))
}

#[expect(
    clippy::expect_used,
    reason = "the benchmark uses a fixed valid range fixture"
)]
fn slider_scene(count: usize, two_thumb: bool) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
    ));
    app.add_plugins(bbui_eva::EvaPlugin);
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 70.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
    let nodes = (0..count).map(|at| {
        let node = if two_thumb {
            controls::range_slider(
                &theme,
                "SIGNAL BAND",
                [25.0, 75.0],
                0.0,
                100.0,
                5.0,
                &visuals,
            )
            .expect("valid benchmark range")
        } else {
            controls::slider(&theme, "SYNC RATIO", 68.0, 0.0, 100.0, 1.0, &visuals)
        };
        node.with_key(format!("slider:{at}"))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let key = format!("slider:{}", count / 2);
    let target = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|value| value.0 == key)
            .then_some(entry.id())
    });
    assert!(target.is_some(), "bench scene must include a slider");
    (app, target.unwrap_or(root))
}

fn segmented_scene(count: usize, wrapped: bool) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
    ));
    app.add_plugins(bbui_eva::EvaPlugin);
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 40.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
    let nodes = (0..count).map(|at| {
        let node = controls::segmented_control_with_tones(
            &theme,
            [
                ("STANDBY".into(), bbui_eva::EvaTone::Live),
                ("SYNC".into(), bbui_eva::EvaTone::Nominal),
                ("CRITICAL".into(), bbui_eva::EvaTone::Danger),
            ],
            0,
            &visuals,
        )
        .with_key(format!("segmented:{at}"))
        .with_width(bbui_layout::UiLength::Px(if wrapped {
            120.0
        } else {
            300.0
        }));
        if wrapped {
            node
        } else {
            node.with_height(bbui_layout::UiLength::Px(32.0))
        }
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let key = format!("segmented:{}", count / 2);
    let target = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|value| value.0 == key)
            .then_some(entry.id())
    });
    assert!(
        target.is_some(),
        "bench scene must include a segmented control"
    );
    (app, target.unwrap_or(root))
}

fn tabs_scene(count: usize) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
    ));
    app.add_plugins(bbui_eva::EvaPlugin);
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
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
    let nodes = (0..count).map(|at| {
        controls::tabs_with_panel(
            &theme,
            ["SYSTEM", "MISSION", "LOG"],
            0,
            WidgetNode::label("MAGI SYSTEMS ONLINE"),
            &visuals,
        )
        .with_key(format!("tabs:{at}"))
        .with_height(bbui_layout::UiLength::Px(96.0))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let key = format!("tabs:{}", count / 2);
    let target = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|value| value.0 == key)
            .then_some(entry.id())
    });
    assert!(target.is_some(), "bench scene must include tabs");
    (app, target.unwrap_or(root))
}

fn table_model(value: &str) -> DataTable {
    DataTable {
        columns: vec![
            TableColumn::new("UNIT", 140.0),
            TableColumn::new("STATUS", 160.0),
            TableColumn::new("SYNC", 110.0),
        ],
        rows: (0..24)
            .map(|at| TableRow {
                id: at + 1,
                cells: vec![
                    format!("EVA-{at:02}"),
                    if at == 12 { value } else { "ACTIVE" }.to_owned(),
                    format!("{}%", 60 + at % 30),
                ],
            })
            .collect(),
        ..DataTable::default()
    }
}

fn table_scene(count: usize) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
    ));
    app.add_plugins(bbui_eva::EvaPlugin);
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 260.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
    let nodes = (0..count).map(|at| {
        controls::table(&theme, "UNITS", table_model("ACTIVE"), &visuals)
            .with_key(format!("table:{at}"))
            .with_height(bbui_layout::UiLength::Px(240.0))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let key = format!("table:{}", count / 2);
    let target = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|value| value.0 == key)
            .then_some(entry.id())
    });
    assert!(target.is_some(), "bench scene must include a table");
    (app, target.unwrap_or(root))
}
#[expect(
    clippy::expect_used,
    reason = "the benchmark uses fixed valid range fixtures"
)]
pub fn bench(c: &mut Criterion) {
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let fui_theme = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
    c.bench_function("eva/core_switch_row_build", |b| {
        b.iter(|| black_box(bbui_eva::switch_row(&theme, "POWER", true, &visuals)))
    });
    c.bench_function("eva/core_switch_bilingual_row_build", |b| {
        b.iter(|| {
            black_box(bbui_eva::switch_row_with_japanese(
                &theme,
                "POWER CIRCUIT",
                Some("電源回路"),
                true,
                &visuals,
            ))
        })
    });
    let (mut idle_switches, _) = bilingual_switch_scene(48);
    c.bench_function("eva/core_switch_bilingual_idle_48", |b| {
        b.iter(|| idle_switches.update())
    });
    let (mut changed_switches, switch_target) = bilingual_switch_scene(48);
    let mut switch_checked = true;
    c.bench_function("eva/core_switch_bilingual_change_one_of_48", |b| {
        b.iter(|| {
            switch_checked = !switch_checked;
            if let Some(mut control) = changed_switches
                .world_mut()
                .get_mut::<bbui_widgets::Checkbox>(switch_target)
            {
                control.set(switch_checked);
            }
            changed_switches.update();
        })
    });
    c.bench_function("eva/core_checkbox_row_build", |b| {
        b.iter(|| {
            black_box(controls::checkbox_row(
                &theme,
                "ENGINE",
                Some("機関"),
                true,
                &visuals,
            ))
        })
    });
    c.bench_function("eva/core_checkbox_group_build", |b| {
        let Ok(model) = controls::CheckboxGroupModel::new(
            [
                ("lcl".into(), "LCL".into(), Some("注水".into())),
                ("bridge".into(), "BRIDGE".into(), None),
            ],
            ["lcl".into()],
        ) else {
            return;
        };
        b.iter(|| black_box(model.view(&theme, &visuals)))
    });
    c.bench_function("eva/core_radio_rows_build", |b| {
        b.iter(|| {
            black_box(controls::radio_group_with_japanese(
                &theme,
                "POWER",
                [
                    ("INTERNAL".into(), Some("内部".into())),
                    ("EXTERNAL".into(), Some("外部".into())),
                ],
                Some(0),
                &visuals,
            ))
        })
    });
    c.bench_function("eva/core_radio_by_value_build", |b| {
        b.iter(|| {
            black_box(controls::radio_group_by_value(
                &theme,
                "POWER",
                [
                    ("internal".into(), "INTERNAL".into(), Some("内部".into())),
                    ("external".into(), "EXTERNAL".into(), Some("外部".into())),
                ],
                Some("external"),
                &visuals,
            ))
        })
    });
    c.bench_function("eva/core_select_build", |b| {
        b.iter(|| {
            black_box(controls::select(
                &theme,
                "UNIT",
                ["KESTREL-04", "KESTREL-05", "KESTREL-06"],
                Some(0),
                &visuals,
            ))
        })
    });
    c.bench_function("eva/core_select_by_value_build", |b| {
        b.iter(|| {
            black_box(controls::select_by_value(
                &theme,
                "UNIT",
                [
                    ("kestrel-04".into(), "KESTREL-04".into()),
                    ("kestrel-05".into(), "KESTREL-05".into()),
                    ("kestrel-06".into(), "KESTREL-06".into()),
                ],
                Some("kestrel-04"),
                &visuals,
            ))
        })
    });
    c.bench_function("eva/core_segmented_build", |b| {
        b.iter(|| {
            black_box(controls::segmented_control(
                &fui_theme,
                ["STANDBY", "SYNC", "CRITICAL"],
                1,
                &visuals,
            ))
        })
    });
    let (mut idle_segmented, _) = segmented_scene(48, false);
    c.bench_function("eva/core_segmented_idle_48", |b| {
        b.iter(|| idle_segmented.update())
    });
    let (mut changed_segmented, segmented_target) = segmented_scene(48, false);
    let mut selected_segment = 0usize;
    c.bench_function("eva/core_segmented_change_one_of_48", |b| {
        b.iter(|| {
            selected_segment = if selected_segment == 0 { 1 } else { 0 };
            let node = controls::segmented_control_with_tones(
                &theme,
                [
                    ("STANDBY".into(), bbui_eva::EvaTone::Live),
                    ("SYNC".into(), bbui_eva::EvaTone::Nominal),
                    ("CRITICAL".into(), bbui_eva::EvaTone::Danger),
                ],
                selected_segment,
                &visuals,
            )
            .with_key("segmented:24")
            .with_width(bbui_layout::UiLength::Px(300.0))
            .with_height(bbui_layout::UiLength::Px(32.0));
            assert!(
                WidgetTree::new(node)
                    .reconcile(changed_segmented.world_mut(), segmented_target)
                    .is_ok()
            );
            changed_segmented.update();
        })
    });
    let (mut wrapped_segmented, _) = segmented_scene(48, true);
    wrapped_segmented.update();
    c.bench_function("eva/core_segmented_wrapped_idle_48", |b| {
        b.iter(|| wrapped_segmented.update())
    });
    let (mut changed_wrapped, wrapped_target) = segmented_scene(48, true);
    let mut wrapped_selection = 0usize;
    c.bench_function("eva/core_segmented_wrapped_change_one_of_48", |b| {
        b.iter(|| {
            wrapped_selection = if wrapped_selection == 0 { 1 } else { 0 };
            let node = controls::segmented_control_with_tones(
                &theme,
                [
                    ("STANDBY".into(), bbui_eva::EvaTone::Live),
                    ("SYNC".into(), bbui_eva::EvaTone::Nominal),
                    ("CRITICAL".into(), bbui_eva::EvaTone::Danger),
                ],
                wrapped_selection,
                &visuals,
            )
            .with_key("segmented:24")
            .with_width(bbui_layout::UiLength::Px(120.0));
            assert!(
                WidgetTree::new(node)
                    .reconcile(changed_wrapped.world_mut(), wrapped_target)
                    .is_ok()
            );
            changed_wrapped.update();
        })
    });
    c.bench_function("eva/core_slider_build", |b| {
        b.iter(|| {
            black_box(controls::slider(
                &fui_theme,
                "SYNC RATIO",
                68.0,
                0.0,
                100.0,
                1.0,
                &visuals,
            ))
        })
    });
    c.bench_function("eva/core_range_slider_build", |b| {
        b.iter(|| {
            black_box(
                controls::range_slider(
                    &fui_theme,
                    "SIGNAL BAND",
                    [25.0, 75.0],
                    0.0,
                    100.0,
                    5.0,
                    &visuals,
                )
                .expect("valid benchmark range"),
            )
        })
    });
    c.bench_function("eva/core_tabs_with_panel_build", |b| {
        b.iter(|| {
            black_box(controls::tabs_with_panel(
                &fui_theme,
                ["SYSTEM", "MISSION", "LOG"],
                0,
                WidgetNode::label("MAGI SYSTEMS ONLINE"),
                &visuals,
            ))
        })
    });
    c.bench_function("eva/core_table_build", |b| {
        b.iter(|| {
            black_box(controls::table(
                &fui_theme,
                "UNITS",
                table_model("ACTIVE"),
                &visuals,
            ))
        })
    });
    let (mut idle_tables, _) = table_scene(8);
    c.bench_function("eva/core_table_idle_8", |b| b.iter(|| idle_tables.update()));
    let (mut changed_tables, table_target) = table_scene(8);
    let mut table_changed = false;
    c.bench_function("eva/core_table_change_one_of_8", |b| {
        b.iter(|| {
            table_changed = !table_changed;
            let node = controls::table(
                &fui_theme,
                "UNITS",
                table_model(if table_changed { "STANDBY" } else { "ACTIVE" }),
                &visuals,
            )
            .with_key("table:4")
            .with_height(bbui_layout::UiLength::Px(240.0));
            assert!(
                WidgetTree::new(node)
                    .reconcile(changed_tables.world_mut(), table_target)
                    .is_ok()
            );
            changed_tables.update();
        })
    });
    let (mut idle_tabs, _) = tabs_scene(48);
    c.bench_function("eva/core_tabs_idle_48", |b| b.iter(|| idle_tabs.update()));
    let (mut changed_tabs, tabs_target) = tabs_scene(48);
    let mut selected_tab = 0usize;
    c.bench_function("eva/core_tabs_change_one_of_48", |b| {
        b.iter(|| {
            selected_tab = if selected_tab == 0 { 1 } else { 0 };
            let node = controls::tabs_with_panel(
                &fui_theme,
                ["SYSTEM", "MISSION", "LOG"],
                selected_tab,
                WidgetNode::label("MAGI SYSTEMS ONLINE"),
                &visuals,
            )
            .with_key("tabs:24")
            .with_height(bbui_layout::UiLength::Px(96.0));
            assert!(
                WidgetTree::new(node)
                    .reconcile(changed_tabs.world_mut(), tabs_target)
                    .is_ok()
            );
            changed_tabs.update();
        })
    });
    let (mut idle_sliders, _) = slider_scene(48, false);
    c.bench_function("eva/core_slider_idle_48", |b| {
        b.iter(|| idle_sliders.update())
    });
    let (mut changed_sliders, slider_target) = slider_scene(48, false);
    let mut slider_value = 68.0;
    c.bench_function("eva/core_slider_change_one_of_48", |b| {
        b.iter(|| {
            slider_value = if slider_value == 68.0 { 69.0 } else { 68.0 };
            let node = controls::slider(
                &fui_theme,
                "SYNC RATIO",
                slider_value,
                0.0,
                100.0,
                1.0,
                &visuals,
            )
            .with_key("slider:24");
            assert!(
                WidgetTree::new(node)
                    .reconcile(changed_sliders.world_mut(), slider_target)
                    .is_ok()
            );
            changed_sliders.update();
        })
    });
    let (mut idle_ranges, _) = slider_scene(48, true);
    c.bench_function("eva/core_range_slider_idle_48", |b| {
        b.iter(|| idle_ranges.update())
    });
    let (mut changed_ranges, range_target) = slider_scene(48, true);
    let mut lower = 25.0;
    c.bench_function("eva/core_range_slider_change_one_of_48", |b| {
        b.iter(|| {
            lower = if lower == 25.0 { 30.0 } else { 25.0 };
            let node = controls::range_slider(
                &fui_theme,
                "SIGNAL BAND",
                [lower, 75.0],
                0.0,
                100.0,
                5.0,
                &visuals,
            )
            .expect("valid benchmark range")
            .with_key("slider:24");
            assert!(
                WidgetTree::new(node)
                    .reconcile(changed_ranges.world_mut(), range_target)
                    .is_ok()
            );
            changed_ranges.update();
        })
    });
    c.bench_function("eva/core_input_group_build", |b| {
        b.iter(|| {
            black_box(controls::input_with_clear(
                &theme,
                "MARDUK REPORT",
                "Enter report",
                &visuals,
            ))
        })
    });
    c.bench_function("eva/core_labeled_input_build", |b| {
        b.iter(|| {
            black_box(controls::input_with_clear_labeled(
                &theme,
                "DIRECTIVE",
                "MARDUK REPORT",
                "Enter report",
                &visuals,
            ))
        })
    });
    let mut idle_inputs = labeled_input_scene(48);
    c.bench_function("eva/core_labeled_inputs_idle_48", |b| {
        b.iter(|| idle_inputs.update())
    });
    c.bench_function("eva/core_textarea_build", |b| {
        b.iter(|| {
            black_box(controls::textarea(
                &theme,
                "REPORT",
                "Connection stable. Awaiting directive.",
                &visuals,
            ))
        })
    });
    c.bench_function("eva/core_five_button_variants_build", |b| {
        b.iter(|| {
            black_box(
                [
                    ButtonVariant::Primary,
                    ButtonVariant::Secondary,
                    ButtonVariant::Nominal,
                    ButtonVariant::Emergency,
                    ButtonVariant::Monolith,
                ]
                .map(|variant| controls::button(&theme, "ACTION", variant, &visuals)),
            )
        })
    });
    c.bench_function("eva/core_toggle_model_build", |b| {
        b.iter(|| black_box(model(&["01", "05"])))
    });
    let start = model(&["01", "05"]);
    let mut pressed = start.clone();
    c.bench_function("eva/core_toggle_model_press", |b| {
        b.iter(|| {
            let _ = black_box(pressed.press("02"));
            black_box(pressed.pressed());
        })
    });
    c.bench_function("eva/core_toggle_view_build", |b| {
        b.iter(|| black_box(start.view(&theme, &visuals)))
    });
    let (mut idle, _) = scene(48);
    c.bench_function("eva/core_toggle_idle_48", |b| b.iter(|| idle.update()));
    let (mut changed, target) = scene(48);
    let mut at = 0usize;
    c.bench_function("eva/core_toggle_change_one_of_48", |b| {
        b.iter(|| {
            at += 1;
            let pressed = if at.is_multiple_of(2) {
                &["01", "05"][..]
            } else {
                &["02", "05"][..]
            };
            let node = model(pressed).view(&theme, &visuals).with_key("toggle:24");
            assert!(
                WidgetTree::new(node)
                    .reconcile(changed.world_mut(), target)
                    .is_ok()
            );
            changed.update();
        })
    });
}
