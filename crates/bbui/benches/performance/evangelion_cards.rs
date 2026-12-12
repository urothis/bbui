use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    cards::{ChamberVote, EvangelionShowCard},
};
use bbui_core::{CorePlugin, UiFocus, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutResult, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
use std::hint::black_box;

fn chamber(theme: &EvangelionTheme, vote: ChamberVote) -> WidgetNode {
    EvangelionShowCard::chamber(
        theme,
        "NODE-02 · CLICK TO CYCLE",
        "CORTEX·2",
        vote,
        &EvangelionVisuals::default(),
    )
    .view()
}

fn gradient_chamber(theme: &EvangelionTheme, phase: f32) -> WidgetNode {
    EvangelionShowCard::chamber(
        theme,
        "NODE-03 · GRADIENT EDGE",
        "CORTEX·3",
        ChamberVote::Deliberating,
        &EvangelionVisuals {
            gradient: vec![
                theme.palette.live,
                theme.palette.danger,
                theme.palette.nominal,
                theme.palette.secondary,
            ],
            ..Default::default()
        },
    )
    .with_gradient_phase(phase)
    .view()
}

fn scene(count: usize, gradient: bool) -> (App, Entity) {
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
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 210.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let nodes = (0..count).map(|at| {
        (if gradient {
            gradient_chamber(&theme, 0.0)
        } else {
            chamber(&theme, ChamberVote::Approved)
        })
        .with_key(format!("card:{at}"))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let key = format!("card:{}", count / 2);
    let target = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|value| value.0 == key)
            .then_some(entry.id())
    });
    assert!(target.is_some());
    (app, target.unwrap_or(root))
}

pub fn bench(c: &mut Criterion) {
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    c.bench_function("evangelion/card_archetypes_build", |b| {
        b.iter(|| {
            black_box([
                EvangelionShowCard::episode(
                    &theme,
                    "EPISODE: 01",
                    "使\n徒、襲来",
                    "ANGEL ATTACK",
                    &EvangelionVisuals::default(),
                )
                .view(),
                EvangelionShowCard::monolith(
                    &theme,
                    "COUNCIL // 01",
                    "01",
                    "SOUND ONLY",
                    &EvangelionVisuals::default(),
                )
                .view(),
                chamber(&theme, ChamberVote::Approved),
            ])
        })
    });
    let (mut idle, _) = scene(9, false);
    c.bench_function("evangelion/card_idle_9", |b| b.iter(|| idle.update()));
    let (mut focusing, focus_target) = scene(9, false);
    let focus_window = focusing
        .world()
        .get::<UiLayoutResult>(focus_target)
        .unwrap()
        .window;
    focusing.world_mut().init_resource::<UiFocus>();
    let mut focused = false;
    c.bench_function("evangelion/card_toggle_focus_one_of_9", |b| {
        b.iter(|| {
            focused = !focused;
            focusing
                .world_mut()
                .resource_mut::<UiFocus>()
                .state_mut(focus_window)
                .focused = focused.then_some(focus_target);
            focusing.update();
        })
    });
    let (mut changed, target) = scene(9, false);
    let mut vote = ChamberVote::Approved;
    c.bench_function("evangelion/card_change_one_vote_of_9", |b| {
        b.iter(|| {
            vote = vote.next();
            assert!(
                WidgetTree::new(chamber(&theme, vote).with_key("card:4"))
                    .reconcile(changed.world_mut(), target)
                    .is_ok()
            );
            changed.update();
        })
    });
    let (mut gradient_scene, gradient_target) = scene(9, true);
    let mut tick = 0u64;
    c.bench_function("evangelion/card_change_one_gradient_of_9", |b| {
        b.iter(|| {
            tick = tick.wrapping_add(1);
            assert!(
                WidgetTree::new(
                    gradient_chamber(&theme, (tick % 120) as f32 / 120.0).with_key("card:4")
                )
                .reconcile(gradient_scene.world_mut(), gradient_target)
                .is_ok()
            );
            gradient_scene.update();
        })
    });
}
