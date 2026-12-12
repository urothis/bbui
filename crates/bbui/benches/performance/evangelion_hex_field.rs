use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme,
    hex_field::{EvangelionHexField, HexFieldMode, HexFieldTag},
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutResult, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
use std::hint::black_box;

fn hex_field(spread: bool) -> EvangelionHexField {
    let mut field = EvangelionHexField::new(EvangelionTheme::new(
        EvangelionPreset::Original,
        ThemeKind::Dark,
    ));
    field.mode = if spread {
        HexFieldMode::Spread
    } else {
        HexFieldMode::Operation
    };
    field.title = Some("AT FIELD / 07".into());
    field
}

fn scene(count: usize, spread: bool) -> (App, Entity) {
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
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1280.0, 13000.0), 1.0),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let nodes = (0..count).map(|index| {
        hex_field(spread)
            .view()
            .with_key(format!("hex:{index}"))
            .with_height(bbui_layout::UiLength::Px(240.0))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let changed = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|key| key.0 == format!("hex:{}", count / 2))
            .then_some(entry.id())
    });
    assert!(
        changed.is_some(),
        "bench scene must include the target field"
    );
    let changed = changed.unwrap_or(root);
    assert!(
        app.world()
            .get::<UiLayoutResult>(changed)
            .is_some_and(|layout| layout.rect.width >= 160.0 && layout.rect.height >= 100.0)
    );
    (app, changed)
}

pub fn bench(c: &mut Criterion) {
    c.bench_function("evangelion/hex_field_build", |b| {
        b.iter(|| black_box(hex_field(false)))
    });
    let (mut idle_app, _) = scene(48, false);
    c.bench_function("evangelion/hex_field_idle_48", |b| {
        b.iter(|| idle_app.update())
    });
    let (mut app, entity) = scene(48, false);
    let mut position = 0.0_f32;
    c.bench_function("evangelion/hex_field_change_one_of_48", |b| {
        b.iter(|| {
            position = (position + 0.01).rem_euclid(1.0);
            if let Some(mut wave) = app.world_mut().get_mut::<EvangelionHexField>(entity) {
                wave.progress = position;
            }
            app.update();
        })
    });
    let (mut overlay_app, overlay_entity) = scene(48, false);
    if let Some(mut field) = overlay_app
        .world_mut()
        .get_mut::<EvangelionHexField>(overlay_entity)
    {
        field.nameplate = Some("AT FIELD / 07".into());
        field.eyebrow = Some("NERV / FIELD MONITOR".into());
        field.subtitle = Some("OPERATION".into());
        field.tags = vec![HexFieldTag {
            code: "SYN".into(),
            label: "SYNC".into(),
        }];
        field.alarm_line = Some("BARRIER INTEGRITY / COMPROMISED".into());
        field.alarm_word = Some("PATTERN BLUE".into());
    }
    overlay_app.update();
    let mut overlay_position = 0.0_f32;
    c.bench_function("evangelion/hex_field_overlay_change_one_of_48", |b| {
        b.iter(|| {
            overlay_position = (overlay_position + 0.01).rem_euclid(1.0);
            if let Some(mut field) = overlay_app
                .world_mut()
                .get_mut::<EvangelionHexField>(overlay_entity)
            {
                field.progress = overlay_position;
            }
            overlay_app.update();
        })
    });
    let (mut spread_app, spread_entity) = scene(48, true);
    c.bench_function("evangelion/hex_field_spread_idle_48", |b| {
        b.iter(|| spread_app.update())
    });
    let mut spread_progress = 0.0_f32;
    c.bench_function("evangelion/hex_field_spread_change_one_of_48", |b| {
        b.iter(|| {
            spread_progress = (spread_progress + 0.011).rem_euclid(1.0);
            if let Some(mut field) = spread_app
                .world_mut()
                .get_mut::<EvangelionHexField>(spread_entity)
            {
                field.progress = spread_progress;
                field.animation_seconds = spread_progress * 2.0;
            }
            spread_app.update();
        })
    });
}
