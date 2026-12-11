use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    display::{BadgeVariant, badge_variant},
};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{UiBorderEffect, WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::Criterion;
use std::hint::black_box;

const VARIANTS: [BadgeVariant; 6] = [
    BadgeVariant::Default,
    BadgeVariant::Blue,
    BadgeVariant::Mint,
    BadgeVariant::Emergency,
    BadgeVariant::RedPlate,
    BadgeVariant::Monolith,
];

fn gradient_badge(theme: &EvangelionTheme, phase: f32) -> WidgetNode {
    let colors = vec![
        theme.palette.nominal,
        theme.palette.live,
        theme.palette.danger,
        theme.palette.secondary,
    ];
    let mut node = badge_variant(
        theme,
        "SYNC STATE",
        BadgeVariant::Default,
        &EvangelionVisuals {
            gradient: colors.clone(),
            ..Default::default()
        },
    );
    if let Some(effects) = node.visual_effects.as_mut() {
        effects.border = Some(UiBorderEffect::gradient(colors, 2.0, 0.0).with_phase(phase));
    }
    node
}

pub fn bench(c: &mut Criterion) {
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    c.bench_function("evangelion/badge_build_all_six", |b| {
        b.iter(|| {
            black_box(
                VARIANTS
                    .iter()
                    .copied()
                    .map(|variant| badge_variant(&theme, "SYNC STATE", variant, &visuals))
                    .collect::<Vec<_>>(),
            )
        })
    });
    let (mut idle, _) = scene(48);
    c.bench_function("evangelion/badge_idle_48", |b| b.iter(|| idle.update()));
    let (mut changed, target) = scene(48);
    let mut tick = 0u64;
    c.bench_function("evangelion/badge_change_one_gradient_of_48", |b| {
        b.iter(|| {
            tick = tick.wrapping_add(1);
            let node = gradient_badge(&theme, (tick % 120) as f32 / 120.0).with_key("badge:24");
            assert!(
                WidgetTree::new(node)
                    .reconcile(changed.world_mut(), target)
                    .is_ok()
            );
            changed.update();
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
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 36.0),
                1.0,
            ),
            UiLayoutNode::column(2.0),
        ))
        .id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let nodes =
        (0..count).map(|index| gradient_badge(&theme, 0.0).with_key(format!("badge:{index}")));
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let target = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|key| key.0 == "badge:24")
            .then_some(entry.id())
    });
    assert!(target.is_some());
    (app, target.unwrap_or(root))
}
