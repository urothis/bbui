use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_eva::{
    EvaPreset, EvaTheme, EvaVisuals,
    display::{self, AccordionSection},
};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{Panel, WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
use std::hint::black_box;

fn disclosure(theme: &EvaTheme, index: usize) -> WidgetNode {
    display::accordion_with_japanese(
        theme,
        (0..3).map(|section| AccordionSection {
            id: format!("section:{index}:{section}"),
            number: format!("{:02}", section + 1),
            title: format!("SYSTEM STATUS {section}"),
            japanese: "状態監視".into(),
            expanded: section == 0,
            content: vec![WidgetNode::label("Nominal")],
        }),
        false,
        &EvaVisuals::default(),
    )
    .with_key(format!("accordion:{index}"))
}

fn scene(count: usize, width: f32) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        bbui_eva::EvaPlugin,
    ));
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, width, 800.0), 1.0),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    assert!(
        WidgetTree::new(WidgetNode::column(
            (0..count).map(|index| disclosure(&theme, index))
        ))
        .spawn(app.world_mut(), Some(root))
        .is_ok()
    );
    app.update();
    let target = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|key| key.0 == format!("section:{}:1", count / 2))
            .then_some(entry.id())
    });
    assert!(target.is_some(), "middle section must mount");
    (app, target.unwrap_or(root))
}

pub fn bench(c: &mut Criterion) {
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    c.bench_function("eva/disclosure_build_three", |b| {
        b.iter(|| black_box(disclosure(&theme, 0)))
    });
    let (mut idle, _) = scene(8, 1280.0);
    c.bench_function("eva/disclosure_idle_eight", |b| b.iter(|| idle.update()));
    let (mut changed, target) = scene(8, 1280.0);
    let mut expanded = false;
    c.bench_function("eva/disclosure_toggle_one_of_24", |b| {
        b.iter(|| {
            expanded = !expanded;
            if let Some(mut panel) = changed.world_mut().get_mut::<Panel>(target) {
                panel.set_expanded(expanded);
            }
            changed.update();
        })
    });
    let (mut compact_idle, _) = scene(8, 280.0);
    c.bench_function("eva/disclosure_compact_idle_eight", |b| {
        b.iter(|| compact_idle.update())
    });
    let (mut compact_changed, compact_target) = scene(8, 280.0);
    let mut compact_expanded = false;
    c.bench_function("eva/disclosure_compact_toggle_one_of_24", |b| {
        b.iter(|| {
            compact_expanded = !compact_expanded;
            if let Some(mut panel) = compact_changed.world_mut().get_mut::<Panel>(compact_target) {
                panel.set_expanded(compact_expanded);
            }
            compact_changed.update();
        })
    });
}
