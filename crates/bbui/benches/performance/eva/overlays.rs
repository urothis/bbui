use bbui::modal::ModalAction;
use bbui::toasts::{ToastCenter, ToastLifetime, ToastOverlayAppearance, ToastSeverity};
use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_eva::{
    EvaPreset, EvaTheme, EvaVisuals,
    overlays::{
        self, AlarmLevel, AlertFlashHandle, AlertFlashOptions, AlertFlashVariant,
        EmergencyHexOptions, EmergencyHexTone, EmergencyPulse, EmergencyTakeoverHandle,
        EmergencyTakeoverOptions,
    },
};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{PopoverPanelOptions, WidgetNode, WidgetPlugin, WidgetTree};
use bevy::ecs::world::World;
use bevy::{app::App, ecs::entity::Entity, prelude::Children, time::Time};
use criterion::{BatchSize, Criterion};
use std::hint::black_box;
use std::time::Duration;

pub fn bench(c: &mut Criterion) {
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
    c.bench_function("eva_overlays/dialog_appearance", |b| {
        b.iter(|| {
            black_box(overlays::dialog_appearance(
                &theme,
                bbui_eva::EvaTone::Danger,
                &visuals,
            ))
        })
    });
    c.bench_function("eva_overlays/dialog_build", |b| {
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
    c.bench_function("eva_overlays/dialog_with_content_build", |b| {
        b.iter(|| {
            black_box(overlays::dialog_with_content(
                &theme,
                "設定",
                "ENTRY PLUG CONFIGURATION",
                "Update the unit designation",
                WidgetNode::text_field("UNIT DESIGNATION", "KESTREL-04"),
                vec![ModalAction::new("commit", "COMMIT")],
                &visuals,
            ))
        })
    });
    c.bench_function("eva_overlays/alert_dialog_build", |b| {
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
    c.bench_function("eva_overlays/alert_dialog_with_content_build", |b| {
        b.iter(|| {
            black_box(overlays::alert_dialog_with_content(
                &theme,
                "STOP CHANNEL",
                "Confirm the shutdown",
                WidgetNode::label("Disconnect telemetry before reset"),
                vec![
                    ModalAction::new("cancel", "CANCEL"),
                    ModalAction::new("stop", "STOP CHANNEL"),
                ],
                &visuals,
            ))
        })
    });
    c.bench_function("eva_overlays/tooltip_build", |b| {
        b.iter(|| {
            black_box(overlays::tooltip(
                &theme,
                "A.T. FIELD — phase barrier",
                WidgetNode::button("A.T. FIELD"),
                &visuals,
            ))
        })
    });
    c.bench_function("eva_overlays/popover_menu_build", |b| {
        b.iter(|| {
            black_box(overlays::popover(
                &theme,
                "INSPECT",
                [bbui_widgets::MenuEntry::command("sector", "K4-05")],
                &visuals,
            ))
        })
    });
    c.bench_function("eva_overlays/popover_content_build", |b| {
        b.iter(|| {
            black_box(overlays::popover_panel(
                &theme,
                "INSPECT",
                "SECTOR K4-05",
                Some("照会"),
                [WidgetNode::label("Channel status: nominal")],
                PopoverPanelOptions::default(),
                &visuals,
            ))
        })
    });
    let mut idle_content_popovers = content_popover_scene(48);
    c.bench_function("eva_overlays/popover_content_idle_48", |b| {
        b.iter(|| idle_content_popovers.update())
    });
    let mut changing_content_popovers = content_popover_scene(48);
    let popover_target = changing_content_popovers
        .world()
        .iter_entities()
        .find(|entry| {
            entry
                .get::<bbui_widgets::PopoverPanel>()
                .is_some_and(|panel| !panel.options.open)
        })
        .map(|entry| entry.id());
    assert!(popover_target.is_some(), "closed benchmark popover");
    let Some(popover_target) = popover_target else {
        return;
    };
    c.bench_function("eva_overlays/popover_content_toggle_48", |b| {
        b.iter(|| {
            let panel = changing_content_popovers
                .world_mut()
                .get_mut::<bbui_widgets::PopoverPanel>(popover_target);
            assert!(panel.is_some(), "mounted benchmark popover");
            if let Some(mut panel) = panel {
                panel.options.open = !panel.options.open;
            }
            changing_content_popovers.update();
            changing_content_popovers.update();
        })
    });
    let mut idle_tooltips = tooltip_scene(48);
    c.bench_function("eva_overlays/tooltip_idle_48", |b| {
        b.iter(|| idle_tooltips.update())
    });
    let mut revealing_tooltips = tooltip_scene(48);
    let tooltip_target = revealing_tooltips
        .world()
        .iter_entities()
        .find(|entry| entry.contains::<bbui_widgets::Tooltip>())
        .map(|entry| entry.id());
    assert!(tooltip_target.is_some(), "benchmark tooltip");
    let Some(tooltip_target) = tooltip_target else {
        return;
    };
    c.bench_function("eva_overlays/tooltip_reveal_changed_48", |b| {
        b.iter(|| {
            let tooltip = revealing_tooltips
                .world_mut()
                .get_mut::<bbui_widgets::Tooltip>(tooltip_target);
            assert!(tooltip.is_some(), "mounted benchmark tooltip");
            if let Some(mut tooltip) = tooltip {
                tooltip.visible = true;
                tooltip.reveal_progress = (tooltip.reveal_progress + 137) % 1001;
            }
            revealing_tooltips.update();
        })
    });
    c.bench_function("eva_overlays/emergency_wall_24", |b| {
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
    let plain_emergency_options = EmergencyTakeoverOptions::new([1280.0, 900.0]);
    c.bench_function("eva_overlays/emergency_takeover_build_plain", |b| {
        b.iter(|| {
            black_box(overlays::emergency_takeover_source(
                &theme,
                &plain_emergency_options,
                &visuals,
            ))
        })
    });
    let mut emergency_options = EmergencyTakeoverOptions::new([1280.0, 900.0]);
    emergency_options.crt_strength = 1.0;
    emergency_options.wall.grain = 0.26;
    emergency_options.wall.bloom_strength = 0.55;
    c.bench_function("eva_overlays/emergency_takeover_layout", |b| {
        b.iter(|| black_box(overlays::emergency_wall_layout(&emergency_options.wall)))
    });
    c.bench_function("eva_overlays/emergency_takeover_build", |b| {
        b.iter(|| {
            black_box(overlays::emergency_takeover_source(
                &theme,
                &emergency_options,
                &visuals,
            ))
        })
    });
    c.bench_function("eva_overlays/emergency_takeover_first_paint", |b| {
        b.iter_batched(
            || emergency_scene(false).0,
            |mut app| {
                app.update();
                let _ = black_box(app);
            },
            BatchSize::SmallInput,
        )
    });
    let (mut idle_emergency, _) = emergency_scene(true);
    c.bench_function("eva_overlays/emergency_takeover_idle", |b| {
        b.iter(|| idle_emergency.update())
    });
    let (mut moving_emergency, root) = emergency_scene(true);
    let emergency_handle = EmergencyTakeoverHandle::bind(
        moving_emergency.world(),
        root,
        &theme,
        &emergency_options,
        &visuals,
    );
    assert!(emergency_handle.is_some(), "emergency scene handle");
    let Some(mut emergency_handle) = emergency_handle else {
        return;
    };
    let mut emergency_frame = 0u64;
    c.bench_function("eva_overlays/emergency_takeover_retained_60hz", |b| {
        b.iter(|| {
            emergency_frame = emergency_frame.wrapping_add(1);
            let mut wall = emergency_options.wall;
            wall.elapsed = Duration::from_secs_f64((emergency_frame % 240) as f64 / 60.0);
            emergency_handle.advance(moving_emergency.world_mut(), &wall);
            moving_emergency.update();
        })
    });
    let (mut breathing_emergency, breathing_root) = emergency_scene(true);
    let breathing_handle = EmergencyTakeoverHandle::bind(
        breathing_emergency.world(),
        breathing_root,
        &theme,
        &emergency_options,
        &visuals,
    );
    assert!(
        breathing_handle.is_some(),
        "emergency breathing scene handle"
    );
    let Some(mut breathing_handle) = breathing_handle else {
        return;
    };
    let mut breathing_frame = 0u64;
    c.bench_function("eva_overlays/emergency_takeover_breathe_60hz", |b| {
        b.iter(|| {
            breathing_frame = breathing_frame.wrapping_add(1);
            let mut wall = emergency_options.wall;
            wall.pulse = EmergencyPulse::Breathe;
            wall.elapsed = Duration::from_secs_f64(3.2 + (breathing_frame % 240) as f64 / 60.0);
            breathing_handle.advance(breathing_emergency.world_mut(), &wall);
            breathing_emergency.update();
        })
    });
    let (mut breathing_model, breathing_model_root) = emergency_scene(true);
    let breathing_model_handle = EmergencyTakeoverHandle::bind(
        breathing_model.world(),
        breathing_model_root,
        &theme,
        &emergency_options,
        &visuals,
    );
    assert!(breathing_model_handle.is_some(), "emergency model handle");
    let Some(mut breathing_model_handle) = breathing_model_handle else {
        return;
    };
    let mut model_frame = 0u64;
    c.bench_function(
        "eva_overlays/emergency_takeover_breathe_advance_only",
        |b| {
            b.iter(|| {
                model_frame = model_frame.wrapping_add(1);
                let mut wall = emergency_options.wall;
                wall.pulse = EmergencyPulse::Breathe;
                wall.elapsed = Duration::from_secs_f64(3.2 + (model_frame % 240) as f64 / 60.0);
                breathing_model_handle.advance(breathing_model.world_mut(), &wall);
            })
        },
    );
    c.bench_function("eva_overlays/alert_flash_three_build", |b| {
        b.iter(|| black_box(flash_nodes(&theme, Duration::ZERO)))
    });
    c.bench_function("eva_overlays/alert_flash_three_first_paint", |b| {
        b.iter_batched(
            || flash_scene(false).0,
            |mut app| {
                app.update();
                let _ = black_box(app);
            },
            BatchSize::SmallInput,
        )
    });
    let (mut idle_flashes, _) = flash_scene(true);
    c.bench_function("eva_overlays/alert_flash_three_idle", |b| {
        b.iter(|| idle_flashes.update())
    });
    let (mut moving_flashes, target) = flash_scene(true);
    let mut frame = 0u64;
    c.bench_function("eva_overlays/alert_flash_three_frame_60hz", |b| {
        b.iter(|| {
            frame = frame.wrapping_add(1);
            let next = flash_nodes(&theme, Duration::from_secs_f64(frame as f64 / 60.0));
            assert!(
                WidgetTree::new(next)
                    .reconcile(moving_flashes.world_mut(), target)
                    .is_ok()
            );
            moving_flashes.update();
        })
    });
    let (mut retained_flashes, retained_root) = flash_scene(true);
    let roots: Vec<_> = retained_flashes
        .world()
        .get::<Children>(retained_root)
        .map(|children| children.iter().collect())
        .unwrap_or_default();
    let mut handles: Vec<_> = roots
        .into_iter()
        .map(|root| AlertFlashHandle::bind(retained_flashes.world(), *root))
        .collect();
    let mut retained_frame = 0u64;
    c.bench_function("eva_overlays/alert_flash_three_retained_60hz", |b| {
        b.iter(|| {
            retained_frame = retained_frame.wrapping_add(1);
            for (handle, variant) in handles.iter_mut().zip([
                AlertFlashVariant::Emergency,
                AlertFlashVariant::Danger,
                AlertFlashVariant::Alert,
            ]) {
                let mut options = AlertFlashOptions::new(variant, [390.0, 240.0]);
                options.elapsed = Duration::from_secs_f64(retained_frame as f64 / 60.0);
                handle.advance(retained_flashes.world_mut(), &options);
            }
            retained_flashes.update();
        })
    });
    c.bench_function("eva_overlays/hex_three_tones_build", |b| {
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
    c.bench_function("eva_overlays/hex_first_paint_48", |b| {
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
    c.bench_function("eva_overlays/hex_idle_48", |b| {
        b.iter(|| idle_tiles.update())
    });
    let (mut changing_tiles, target) = hex_scene(48, true);
    let mut tick = 0u64;
    c.bench_function("eva_overlays/hex_strike_one_of_48", |b| {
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
    let (mut gradient_tiles, gradient_target) = hex_scene(48, true);
    let gradient_visuals = EvaVisuals {
        gradient: vec![theme.palette.danger, theme.palette.caution],
        ..Default::default()
    };
    let mut phase = 0.0_f32;
    c.bench_function("eva_overlays/hex_gradient_phase_one_of_48", |b| {
        b.iter(|| {
            phase = (phase + 0.013).rem_euclid(1.0);
            let tile = overlays::emergency_hex_with(
                &theme,
                "EMERGENCY",
                EmergencyHexOptions {
                    gradient_phase: Some(phase),
                    ..Default::default()
                },
                &gradient_visuals,
            )
            .with_key("hex:24");
            assert!(
                WidgetTree::new(tile)
                    .reconcile(gradient_tiles.world_mut(), gradient_target)
                    .is_ok()
            );
            gradient_tiles.update();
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
    c.bench_function("eva_overlays/toast_view_3", |b| {
        b.iter(|| black_box(overlays::toast_view(&center, window, &theme, &visuals)))
    });
    c.bench_function("eva_overlays/floating_toast_view_3", |b| {
        b.iter(|| {
            black_box(overlays::floating_toast_view(
                &mut center,
                window,
                WidgetNode::column([]),
                &theme,
                &visuals,
                &ToastOverlayAppearance::default(),
            ))
        })
    });
}

fn flash_nodes(theme: &EvaTheme, elapsed: Duration) -> WidgetNode {
    WidgetNode::row(
        [
            AlertFlashVariant::Emergency,
            AlertFlashVariant::Danger,
            AlertFlashVariant::Alert,
        ]
        .map(|variant| {
            let mut options = AlertFlashOptions::new(variant, [390.0, 240.0]);
            options.contained = true;
            options.elapsed = elapsed;
            overlays::alert_flash_source(theme, &options, &EvaVisuals::default())
        }),
    )
    .with_gap(8.0)
    .with_key("flash-root")
}

fn emergency_scene(paint: bool) -> (App, Entity) {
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
    let parent = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1280.0, 900.0), 1.0),
            UiLayoutNode::column(0.0),
        ))
        .id();
    let mut options = EmergencyTakeoverOptions::new([1280.0, 900.0]);
    options.crt_strength = 1.0;
    options.wall.grain = 0.26;
    options.wall.bloom_strength = 0.55;
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let spawned = WidgetTree::new(overlays::emergency_takeover_source(
        &theme,
        &options,
        &EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), Some(parent));
    assert!(spawned.is_ok(), "emergency scene");
    let root = spawned.unwrap_or(parent);
    if paint {
        app.update();
    }
    (app, root)
}

fn flash_scene(paint: bool) -> (App, Entity) {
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
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1280.0, 240.0), 1.0),
            UiLayoutNode::row(8.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let spawned =
        WidgetTree::new(flash_nodes(&theme, Duration::ZERO)).spawn(app.world_mut(), Some(root));
    assert!(spawned.is_ok(), "flash scene");
    let target = spawned.unwrap_or(root);
    if paint {
        app.update();
    }
    (app, target)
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
    app.add_plugins(bbui_eva::EvaPlugin);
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
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let nodes = (0..count).map(|index| {
        overlays::emergency_hex_with(
            &theme,
            "EMERGENCY",
            EmergencyHexOptions::default(),
            &EvaVisuals::default(),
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

fn tooltip_scene(count: usize) -> App {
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
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1280.0, 900.0), 1.0),
            UiLayoutNode::column(0.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let nodes = (0..count).map(|index| {
        overlays::tooltip(
            &theme,
            format!("Channel {index} details"),
            WidgetNode::button(format!("Channel {index}")),
            &EvaVisuals::default(),
        )
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    app
}

fn content_popover_scene(count: usize) -> App {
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
            UiLayoutNode::column(2.0),
        ))
        .id();
    let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
    let visuals = EvaVisuals::default();
    let nodes = (0..count).map(|index| {
        overlays::popover_panel(
            &theme,
            format!("INSPECT {index}"),
            format!("SECTOR {index}"),
            None,
            [WidgetNode::label("Channel status: nominal")],
            PopoverPanelOptions {
                open: index == count / 2,
                ..Default::default()
            },
            &visuals,
        )
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    for _ in 0..3 {
        app.update();
    }
    app
}
