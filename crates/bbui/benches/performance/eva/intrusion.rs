use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_eva::{EvaPreset, EvaTheme, intrusion::EvaPartitionDisplay};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot, UiLength};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;

#[expect(
    clippy::expect_used,
    reason = "fixed benchmark fixture must mount and expose its target"
)]
fn scene() -> (App, Entity) {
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
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1280.0, 10000.0), 1.0),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let nodes = (0..12).map(|index| {
        EvaPartitionDisplay::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark))
            .view()
            .with_key(format!("intrusion:{index}"))
            .with_height(UiLength::Px(620.0))
    });
    WidgetTree::new(WidgetNode::column(nodes))
        .spawn(app.world_mut(), Some(root))
        .expect("benchmark scene");
    app.update();
    let entity = app
        .world()
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<UiKey>()
                .is_some_and(|key| key.0 == "intrusion:6")
                .then_some(entry.id())
        })
        .expect("target display");
    (app, entity)
}

#[expect(
    clippy::expect_used,
    reason = "the fixed benchmark target remains mounted"
)]
pub fn bench(c: &mut Criterion) {
    let (mut idle, _) = scene();
    c.bench_function("eva/intrusion_idle_12", |b| b.iter(|| idle.update()));
    let (mut active, entity) = scene();
    let mut progress = 0.0_f32;
    c.bench_function("eva/intrusion_change_one_of_12", |b| {
        b.iter(|| {
            progress = (progress + 0.017).rem_euclid(1.0);
            active
                .world_mut()
                .get_mut::<EvaPartitionDisplay>(entity)
                .expect("target")
                .breach_progress = progress;
            active.update();
        })
    });
}
