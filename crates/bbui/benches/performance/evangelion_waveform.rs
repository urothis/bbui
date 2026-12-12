use bbui::evangelion::{EvangelionPreset, EvangelionTheme, waveform::EvangelionWaveform};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutResult, UiLayoutRoot, UiLength};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
use std::hint::black_box;

fn waveform(reference: bool) -> EvangelionWaveform {
    let mut wave = EvangelionWaveform::new(EvangelionTheme::new(
        EvangelionPreset::Original,
        ThemeKind::Dark,
    ));
    wave.reference = reference;
    wave.title = Some("KESTREL-04".into());
    wave.readout_label = Some("PHASE".into());
    wave.legend = true;
    wave
}

fn scene(count: usize, reference: bool) -> (App, Entity) {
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
        waveform(reference)
            .view()
            .with_key(format!("wave:{index}"))
            .with_width(UiLength::Px(360.0))
            .with_height(UiLength::Px(240.0))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let changed = app
        .world()
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<UiKey>()
                .is_some_and(|key| key.0 == format!("wave:{}", count / 2))
                .then_some(entry.id())
        })
        .unwrap_or(root);
    assert!(
        app.world()
            .get::<UiLayoutResult>(changed)
            .is_some_and(|layout| layout.rect.width >= 360.0 && layout.rect.height >= 240.0)
    );
    (app, changed)
}

pub fn bench(c: &mut Criterion) {
    c.bench_function("evangelion/waveform_build", |b| {
        b.iter(|| black_box(waveform(false)))
    });
    let (mut idle_app, _) = scene(48, false);
    c.bench_function("evangelion/waveform_idle_48", |b| {
        b.iter(|| idle_app.update())
    });
    let (mut app, entity) = scene(48, false);
    let mut position = 0.0_f32;
    c.bench_function("evangelion/waveform_change_one_of_48", |b| {
        b.iter(|| {
            position = (position + 0.01).rem_euclid(1.0);
            if let Some(mut wave) = app.world_mut().get_mut::<EvangelionWaveform>(entity) {
                wave.scroll_cycles = position;
            }
            app.update();
        })
    });
    let (mut reference_app, _) = scene(48, true);
    c.bench_function("evangelion/waveform_reference_idle_48", |b| {
        b.iter(|| reference_app.update())
    });
    let (mut reference_change, entity) = scene(48, true);
    let mut phase = 0.0_f32;
    c.bench_function("evangelion/waveform_reference_change_one_of_48", |b| {
        b.iter(|| {
            phase = (phase + 0.01).rem_euclid(1.0);
            if let Some(mut wave) = reference_change
                .world_mut()
                .get_mut::<EvangelionWaveform>(entity)
            {
                wave.scroll_cycles = phase;
            }
            reference_change.update();
        })
    });
}
