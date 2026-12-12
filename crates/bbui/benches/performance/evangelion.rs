use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone, EvangelionVisuals,
    controls::{self, ButtonVariant},
    display,
};
use bbui_core::CorePlugin;
use bbui_core::{UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::StylePlugin;
use bbui_style::ThemeKind;
use bbui_text::TextPlugin;
use bbui_widgets::{UiVisualEffects, WidgetNode, WidgetPlugin, WidgetTree};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::time::Time;
use criterion::Criterion;
use std::hint::black_box;

pub fn bench(c: &mut Criterion) {
    c.bench_function("evangelion/theme_original_dark", |b| {
        b.iter(|| {
            black_box(EvangelionTheme::new(
                black_box(EvangelionPreset::Original),
                black_box(ThemeKind::Dark),
            ))
        })
    });
    c.bench_function("evangelion/theme_modern_dark", |b| {
        b.iter(|| {
            black_box(EvangelionTheme::new(
                black_box(EvangelionPreset::Modern),
                black_box(ThemeKind::Dark),
            ))
        })
    });
    c.bench_function("evangelion/theme_mono_dark", |b| {
        b.iter(|| {
            black_box(EvangelionTheme::new(
                black_box(EvangelionPreset::Mono),
                black_box(ThemeKind::Dark),
            ))
        })
    });
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    c.bench_function("evangelion/status_plate_build", |b| {
        b.iter(|| {
            black_box(bbui::evangelion::status_plate(
                &theme,
                black_box("SYNC"),
                black_box("84.2%"),
                EvangelionTone::Live,
                &visuals,
            ))
        })
    });
    c.bench_function("evangelion/core_card_build", |b| {
        b.iter(|| {
            black_box(display::card(
                &theme,
                "SYSTEM STATUS",
                [
                    controls::button(&theme, "INITIATE", ButtonVariant::Primary, &visuals),
                    bbui::evangelion::progress(&theme, 0.68, EvangelionTone::Live, &visuals),
                    bbui::evangelion::switch(&theme, "ARMED", true, &visuals),
                ],
                display::CardVariant::Episode,
                &visuals,
            ))
        })
    });

    let (mut idle_app, _) = scene(100);
    c.bench_function("evangelion/idle_100_status_plates", |b| {
        b.iter(|| idle_app.update())
    });
    let (mut update_app, changed) = scene(100);
    let mut phase = 0.0_f32;
    c.bench_function("evangelion/change_one_of_100_status_plates", |b| {
        b.iter(|| {
            phase = (phase + 0.01).fract();
            if let Some(mut effects) = update_app.world_mut().get_mut::<UiVisualEffects>(changed)
                && let Some(border) = effects.border.as_mut()
            {
                border.phase = phase;
            }
            update_app.update();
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
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1280.0, 720.0), 1.0),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals {
        gradient: vec![theme.palette.live, theme.palette.danger],
        ..Default::default()
    };
    let nodes = (0..count).map(|index| {
        bbui::evangelion::status_plate(
            &theme,
            format!("CHANNEL {index}"),
            "84.2%",
            EvangelionTone::Live,
            &visuals,
        )
        .with_key(format!("status:{index}"))
    });
    let tree = WidgetTree::new(WidgetNode::column(nodes));
    assert!(tree.spawn(app.world_mut(), Some(root)).is_ok());
    app.update();
    let changed = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|key| key.0 == "status:50")
            .then_some(entry.id())
    });
    assert!(changed.is_some());
    (app, changed.unwrap_or(root))
}
