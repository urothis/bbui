//! Alarm, toast, popover, and tooltip surfaces across the three presets.

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    controls::{self, ButtonVariant},
    overlays::{self, AlarmLevel, EmergencyHexOptions, EmergencyHexTone},
};
use bbui::prelude::*;
use bbui::toasts::{ToastCenter, ToastLifetime, ToastSeverity};
use bbui::widgets::PopoverPanelOptions;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 900.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-overlay-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn column(name: &str, preset: EvangelionPreset, kind: ThemeKind, window: Entity) -> WidgetNode {
    let theme = EvangelionTheme::new(preset, kind);
    let alarm = EvangelionVisuals {
        gradient: vec![
            theme.palette.caution,
            theme.palette.danger,
            theme.palette.live,
            theme.palette.caution,
        ],
        glow_strength: Some(if preset == EvangelionPreset::Mono {
            0.0
        } else {
            0.14
        }),
        ..Default::default()
    };
    let plain = EvangelionVisuals::default();
    let hex_gradient = EvangelionVisuals {
        gradient: vec![theme.palette.danger, theme.palette.caution],
        ..Default::default()
    };
    let mut toasts = ToastCenter::default();
    toasts.set_reduced_motion(true);
    toasts.post(
        window,
        ToastSeverity::Warning,
        Some("LINK DEGRADED".into()),
        "Channel 03 requires attention",
        ToastLifetime::Persistent,
    );
    toasts.post(
        window,
        ToastSeverity::Success,
        Some("SYNC RESTORED".into()),
        "Telemetry stream nominal",
        ToastLifetime::Persistent,
    );
    let mut toast = overlays::toast_view(&toasts, window, &theme, &plain);
    toast = toast.with_height(UiLength::Px(250.0));
    WidgetNode::column([
        WidgetNode::label(name.to_uppercase())
            .with_style(text_style(theme.palette.live, 24.0))
            .with_height(UiLength::Px(38.0)),
        WidgetNode::label("Alert / emergency / toast / hint")
            .with_style(text_style(theme.palette.muted, 12.0))
            .with_height(UiLength::Px(28.0)),
        overlays::alert_flash(
            &theme,
            AlarmLevel::Danger,
            "ALERT",
            "CONTAINMENT BREACH",
            true,
            &alarm,
        )
        .with_key(format!("alert-{name}"))
        .with_height(UiLength::Px(140.0)),
        WidgetNode::row([
            overlays::emergency_hex_with(
                &theme,
                "ALERT",
                EmergencyHexOptions {
                    size: 112.0,
                    grain: 0.26,
                    strike_progress: (preset == EvangelionPreset::Original).then_some(1.0),
                    ..Default::default()
                },
                &plain,
            )
            .with_key(format!("hex-{name}")),
            overlays::emergency_hex_with(
                &theme,
                "AMBER",
                EmergencyHexOptions {
                    size: 112.0,
                    tone: EmergencyHexTone::Amber,
                    lit: preset != EvangelionPreset::Original,
                    gradient_phase: (preset == EvangelionPreset::Modern).then_some(0.0),
                    ..Default::default()
                },
                if preset == EvangelionPreset::Modern {
                    &hex_gradient
                } else {
                    &plain
                },
            )
            .with_key(format!("hex-amber-{name}")),
            overlays::emergency_hex_with(
                &theme,
                "GREY",
                EmergencyHexOptions {
                    size: 112.0,
                    tone: EmergencyHexTone::Grey,
                    ..Default::default()
                },
                &plain,
            ),
        ])
        .with_gap(8.0)
        .with_height(UiLength::Px(110.0)),
        toast,
        WidgetNode::row([
            overlays::popover_panel(
                &theme,
                "INSPECT",
                "SECTOR K4-05",
                Some("照会"),
                [
                    WidgetNode::label("CHANNEL STATUS: NOMINAL")
                        .with_font_face(
                            theme
                                .typography
                                .face(bbui::evangelion::EvangelionFontRole::Mono)
                                .clone(),
                        )
                        .with_height(UiLength::Px(20.0)),
                    controls::button(&theme, "DETAILS", ButtonVariant::Secondary, &plain)
                        .with_height(UiLength::Px(30.0)),
                ],
                PopoverPanelOptions {
                    open: std::env::var_os("BBUI_EVANGELION_OPEN_CONTENT_POPOVER").is_some()
                        && theme.preset == EvangelionPreset::Original,
                    trigger_size: [160, 32],
                    content_size: [230, 112],
                    side_offset: 8,
                },
                &plain,
            )
            .with_key(format!("content-popover-{:?}", theme.preset)),
            overlays::tooltip(
                &theme,
                "Hold to inspect channel state",
                controls::button(&theme, "HINT", ButtonVariant::Secondary, &plain),
                &plain,
            )
            .with_key(format!("tooltip-{:?}", theme.preset)),
        ])
        .with_gap(12.0)
        .with_height(UiLength::Px(38.0)),
    ])
    .with_width(UiLength::Px(390.0))
    .with_gap(13.0)
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let background = if kind == ThemeKind::Dark {
        Rgba(0.035, 0.04, 0.04, 1.0)
    } else {
        Rgba(0.88, 0.88, 0.85, 1.0)
    };
    let heading = if kind == ThemeKind::Dark {
        Rgba(0.94, 0.93, 0.86, 1.0)
    } else {
        Rgba(0.12, 0.14, 0.12, 1.0)
    };
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(28.0),
                ..default()
            },
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, WIDTH, HEIGHT), 1.0),
            UiPaint(Primitive::RoundedRect {
                rect: ClipRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                },
                radius: 0.0,
                color: background,
            }),
        ))
        .id();
    let tree = WidgetTree::new(
        WidgetNode::column([
            WidgetNode::label("EVANGELION  /  OVERLAY SYSTEMS")
                .with_style(text_style(heading, 28.0))
                .with_height(UiLength::Px(45.0)),
            WidgetNode::label(
                "Native modal and toast lifecycles; host-controlled emergency views.",
            )
            .with_style(text_style(heading, 14.0))
            .with_height(UiLength::Px(34.0)),
            WidgetNode::row([
                column("original", EvangelionPreset::Original, kind, window),
                column("modern", EvangelionPreset::Modern, kind, window),
                column("mono", EvangelionPreset::Mono, kind, window),
            ])
            .with_gap(18.0)
            .with_height(UiLength::Px(720.0)),
        ])
        .with_gap(14.0),
    );
    if let Err(error) = tree.spawn(world, Some(root)) {
        eprintln!("evangelion overlay gallery setup: {error:?}");
    }
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    if let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    {
        install_ui(world, window, ThemeKind::Dark);
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Evangelion Overlay Gallery".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .run();
}

#[cfg(test)]
fn animate(world: &mut World, frame: usize) {
    if std::env::var_os("BBUI_EVANGELION_ANIMATE_OVERLAY_INTERACTIONS").is_some() {
        if let Some(entity) = capture::keyed(world, "content-popover-Original")
            && let Some(mut panel) = world.get_mut::<bbui::widgets::PopoverPanel>(entity)
        {
            panel.options.open = (16..88).contains(&frame);
        }
        if frame == 45 || frame == 105 {
            use bbui_core::{UiChildren, UiInputEvent, UiInputQueue};
            use bbui_layout::UiLayoutResult;
            let host = capture::keyed(world, "tooltip-Original").expect("source tooltip host");
            let trigger = world.get::<UiChildren>(host).expect("tooltip children").0[0];
            let window = world
                .iter_entities()
                .find(|entry| entry.contains::<PrimaryWindow>())
                .expect("capture window")
                .id();
            let position = if frame == 45 {
                let rect = world
                    .get::<UiLayoutResult>(trigger)
                    .expect("tooltip trigger layout")
                    .rect;
                [rect.x + rect.width * 0.5, rect.y + rect.height * 0.5]
            } else {
                [0.0, 0.0]
            };
            world
                .resource_mut::<UiInputQueue>()
                .push(UiInputEvent::PointerMove {
                    window,
                    position,
                    time_seconds: frame as f64 / 60.0,
                });
        }
    }
    let phase = frame as f32 / 120.0;
    let beat = (frame / 30) % 2 == 0;
    if let Some(entity) = capture::keyed(world, "hex-original")
        && let Some(mut paint) = world.get_mut::<UiPaint>(entity)
        && let Primitive::HexTile {
            strike_progress, ..
        } = &mut paint.0
    {
        *strike_progress = overlays::emergency_hex_strike_progress(frame as f32 / 60.0, false);
    }
    if let Some(entity) = capture::keyed(world, "hex-amber-modern")
        && let Some(mut paint) = world.get_mut::<UiPaint>(entity)
        && let Primitive::HexTile { gradient_phase, .. } = &mut paint.0
    {
        *gradient_phase = Some(phase);
    }
    for key in ["alert-original", "alert-modern"] {
        if let Some(entity) = capture::keyed(world, key)
            && let Some(mut effects) = world.get_mut::<UiVisualEffects>(entity)
        {
            if let Some(border) = effects.border.as_mut() {
                border.phase = phase;
            }
            if let Some(glow) = effects.edge_glow.as_mut() {
                glow.strength = if beat { 0.14 } else { 0.04 };
            }
        }
    }
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;

#[cfg(test)]
#[test]
#[ignore = "writes dark and light modal screenshots"]
#[allow(clippy::expect_used)]
fn capture_dialogs() {
    use bbui::modal::ModalAction;
    let output = std::env::var_os("BBUI_EVANGELION_CAPTURE_OUTPUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/visuals/examples")
        });
    std::fs::create_dir_all(&output).expect("create overlay screenshot directory");
    for (kind, name) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
        let (mut app, target) = capture::new_app(kind);
        for _ in 0..10 {
            app.update();
        }
        let window = {
            let world = app.world_mut();
            world
                .query_filtered::<Entity, With<PrimaryWindow>>()
                .single(world)
                .expect("capture window")
        };
        let theme = EvangelionTheme::new(EvangelionPreset::Original, kind);
        let modal = overlays::alert_dialog(
            &theme,
            "CONFIRM EMERGENCY STOP",
            "This will disconnect the active telemetry channel.",
            vec![
                ModalAction::new("cancel", "CANCEL"),
                ModalAction::new("stop", "STOP CHANNEL"),
            ],
            &EvangelionVisuals::default(),
        );
        modal.show(app.world_mut(), window).expect("show dialog");
        for _ in 0..10 {
            app.update();
        }
        let bytes = capture::read_frame(&mut app, &target, 0);
        capture::save_png(
            &output.join(format!("evangelion-alert-dialog-{name}.png")),
            &bytes,
        );
    }
}
