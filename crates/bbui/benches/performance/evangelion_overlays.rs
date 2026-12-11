use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    overlays::{self, AlarmLevel, EmergencyHexOptions, EmergencyHexTone},
};
use bbui::modal::ModalAction;
use bbui::toasts::{ToastCenter, ToastLifetime, ToastSeverity};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::ecs::world::World;
use bevy::{app::App, ecs::entity::Entity, time::Time};
use criterion::{BatchSize, Criterion};
use std::hint::black_box;

pub fn bench(c: &mut Criterion) {
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let visuals = EvangelionVisuals::default();
    c.bench_function("evangelion_overlays/dialog_appearance", |b| {
        b.iter(|| {
            black_box(overlays::dialog_appearance(
                &theme,
                bbui::evangelion::EvangelionTone::Danger,
                &visuals,
            ))
        })
    });
    c.bench_function("evangelion_overlays/dialog_build", |b| {
        b.iter(|| {
            black_box(overlays::dialog(
                &theme,
                "CHANNEL STATUS",
                "Review the active channel",
                vec![ModalAction::new("dismiss", "DISMISS")],
                &visuals,
            ))
        })
    });
    c.bench_function("evangelion_overlays/alert_dialog_build", |b| {
        b.iter(|| {
            black_box(overlays::alert_dialog(
                &theme,
                "STOP CHANNEL",
                "Confirm the shutdown",
                vec![
                    ModalAction::new("cancel", "CANCEL"),
                    ModalAction::new("stop", "STOP CHANNEL"),
                ],
                &visuals,
            ))
        })
    });
    c.bench_function("evangelion_overlays/emergency_wall_24", |b| {
        b.iter(|| {
            black_box(overlays::emergency(
                &theme,
                "EMERGENCY",
                (0..24).map(|index| format!("UNIT-{index}")),
                AlarmLevel::Emergency,
                &visuals,
            ))
        })
    });
    c.bench_function("evangelion_overlays/hex_three_tones_build", |b| {
        b.iter(|| {
            black_box(
                [
                    EmergencyHexTone::Red,
                    EmergencyHexTone::Amber,
                    EmergencyHexTone::Grey,
                ]
                .map(|tone| {
                    overlays::emergency_hex_with(
                        &theme,
                        "EMERGENCY",
                        EmergencyHexOptions {
                            tone,
                            ..Default::default()
                        },
                        &visuals,
                    )
                }),
            )
        })
    });
    c.bench_function("evangelion_overlays/hex_first_paint_48", |b| {
        b.iter_batched(
            || hex_scene(48, false).0,
            |mut app| {
                app.update();
                let _ = black_box(app);
            },
            BatchSize::SmallInput,
        )
    });
    let (mut idle_tiles, _) = hex_scene(48, true);
    c.bench_function("evangelion_overlays/hex_idle_48", |b| {
        b.iter(|| idle_tiles.update())
    });
    let (mut changing_tiles, target) = hex_scene(48, true);
    let mut tick = 0u64;
    c.bench_function("evangelion_overlays/hex_strike_one_of_48", |b| {
        b.iter(|| {
            tick = tick.wrapping_add(1);
            let tile = overlays::emergency_hex_with(
                &theme,
                "EMERGENCY",
                EmergencyHexOptions {
                    strike_progress: Some((tick % 120) as f32 / 120.0),
                    ..Default::default()
                },
                &visuals,
            )
            .with_key("hex:24");
            assert!(
                WidgetTree::new(tile)
                    .reconcile(changing_tiles.world_mut(), target)
                    .is_ok()
            );
            changing_tiles.update();
        })
    });
    let mut world = World::new();
    let window = world.spawn_empty().id();
    let mut center = ToastCenter::default();
    for index in 0..3 {
        center.post(
            window,
            ToastSeverity::Warning,
            Some(format!("CHANNEL {index}")),
            "Connection degraded",
            ToastLifetime::Persistent,
        );
    }
    c.bench_function("evangelion_overlays/toast_view_3", |b| {
        b.iter(|| black_box(overlays::toast_view(&center, window, &theme, &visuals)))
    });
}

fn hex_scene(count: usize, paint: bool) -> (App, Entity) {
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
                Rect::new(0.0, 0.0, 1280.0, count as f32 * 180.0),
                1.0,
            ),
            UiLayoutNode::column(2.0),
        ))
        .id();
    let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
    let nodes = (0..count).map(|index| {
        overlays::emergency_hex_with(
            &theme,
            "EMERGENCY",
            EmergencyHexOptions::default(),
            &EvangelionVisuals::default(),
        )
        .with_key(format!("hex:{index}"))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    if paint {
        app.update();
    }
    let target = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|key| key.0 == "hex:24")
            .then_some(entry.id())
    });
    assert!(target.is_some());
    (app, target.unwrap_or(root))
}
