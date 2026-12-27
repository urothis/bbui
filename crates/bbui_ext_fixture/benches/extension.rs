//! Idle, one-widget-change, and scoped-theme-change extension workloads.
#![allow(clippy::expect_used)]

use std::hint::black_box;

use bbui_core::{CorePlugin, UiNode, set_parent};
use bbui_ext_fixture::{ExternalLamp, ExternalLampPlugin, LampMaterial, LampTheme};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot, UiLength};
use bbui_style::{Rgba, StylePlugin, Theme, ThemeKind, UiThemeScope};
use bbui_text::TextPlugin;
use bbui_widgets::WidgetPlugin;
use bevy::prelude::*;
use criterion::{Criterion, criterion_group, criterion_main};

struct Scene {
    app: App,
    lamp: Entity,
    scope: Entity,
    step: u64,
}

fn scene(count: usize) -> Scene {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
        ExternalLampPlugin,
    ));
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1200.0, 800.0), 1.0),
            UiLayoutNode::column(0.0),
            UiThemeScope::new(Theme::new(ThemeKind::Dark)).with_tokens(LampTheme {
                lit: Rgba::new(0.2, 0.9, 0.4, 1.0),
                unlit: Rgba::new(0.2, 0.2, 0.2, 1.0),
            }),
        ))
        .id();
    let mut first = None;
    for index in 0..count {
        let lamp = app
            .world_mut()
            .spawn((
                UiNode,
                ExternalLamp {
                    material: Handle::<LampMaterial>::default(),
                    label: format!("Lamp {index}"),
                    lit: false,
                },
                UiLayoutNode::leaf(UiLength::Px(80.0), UiLength::Px(30.0)),
            ))
            .id();
        set_parent(app.world_mut(), lamp, root).expect("valid fixture hierarchy");
        first.get_or_insert(lamp);
    }
    app.update();
    Scene {
        app,
        lamp: first.expect("nonempty fixture"),
        scope: root,
        step: 0,
    }
}

fn bench(c: &mut Criterion) {
    let mut group = c.benchmark_group("external_widget_package");
    let mut idle = scene(256);
    group.bench_function("idle_256", |b| {
        b.iter(|| {
            idle.app.update();
            black_box(idle.app.world().resource::<bbui_render::DisplayList>());
        })
    });
    let mut one = scene(256);
    group.bench_function("one_change_256", |b| {
        b.iter(|| {
            one.step += 1;
            one.app
                .world_mut()
                .get_mut::<ExternalLamp>(one.lamp)
                .expect("lamp")
                .lit = one.step.is_multiple_of(2);
            one.app.update();
            black_box(one.app.world().resource::<bbui_render::DisplayList>());
        })
    });
    let mut tokens = scene(256);
    group.bench_function("token_change_256", |b| {
        b.iter(|| {
            tokens.step += 1;
            let tone = if tokens.step.is_multiple_of(2) {
                0.2
            } else {
                0.3
            };
            tokens
                .app
                .world_mut()
                .get_mut::<UiThemeScope>(tokens.scope)
                .expect("scope")
                .set_tokens(LampTheme {
                    lit: Rgba::new(tone, 0.9, 0.4, 1.0),
                    unlit: Rgba::new(tone, 0.2, 0.2, 1.0),
                });
            tokens.app.update();
            black_box(tokens.app.world().resource::<bbui_render::DisplayList>());
        })
    });
    let mut scoped = scene(256);
    group.bench_function("semantic_scope_change_256", |b| {
        b.iter(|| {
            scoped.step += 1;
            let mut theme = Theme::new(ThemeKind::Dark);
            theme.accent.0 = if scoped.step.is_multiple_of(2) {
                0.3
            } else {
                0.4
            };
            scoped
                .app
                .world_mut()
                .get_mut::<UiThemeScope>(scoped.scope)
                .expect("scope")
                .set_semantic(theme);
            scoped.app.update();
            black_box(scoped.app.world().resource::<bbui_render::DisplayList>());
        })
    });
    group.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
