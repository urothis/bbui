//! Native Dialog and Alert Dialog over a host-updated Emergency wall.

use bbui::modal::ModalAction;
#[cfg(test)]
use bbui::modal::dismiss_dialog;
use bbui::prelude::*;
#[cfg(test)]
use bbui_core::UiChildren;
use bbui_eva::{
    EvaPreset, EvaTheme, EvaVisuals, controls,
    overlays::{self, AlarmLevel},
};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, Theme, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};
use std::sync::OnceLock;

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 700.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "modal-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

#[cfg(test)]
#[derive(Resource)]
struct ModalStage(usize);

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn selected_preset() -> EvaPreset {
    static PRESET: OnceLock<EvaPreset> = OnceLock::new();
    *PRESET.get_or_init(|| match std::env::var("BBUI_EVA_PRESET").as_deref() {
        Ok("modern") => EvaPreset::Modern,
        Ok("mono") => EvaPreset::Mono,
        _ => EvaPreset::Original,
    })
}

fn modal(kind: ThemeKind, stage: usize) -> bbui::modal::ModalDialog {
    let theme = EvaTheme::new(selected_preset(), kind);
    let visuals = EvaVisuals::default();
    if stage == 1 {
        overlays::alert_dialog(
            &theme,
            "CONFIRM EMERGENCY STOP",
            "Disconnect the active telemetry channel?",
            vec![
                ModalAction::new("cancel", "CANCEL"),
                ModalAction::new("stop", "STOP CHANNEL"),
            ],
            &visuals,
        )
    } else {
        overlays::dialog_with_content(
            &theme,
            "挿入管設定",
            "ENTRY PLUG CONFIGURATION",
            "Update unit callsign and neural dampening offset before launch confirmation.",
            controls::input(&theme, "UNIT DESIGNATION", "KESTREL-04", &visuals),
            vec![
                ModalAction::new("dismiss", "CLOSE"),
                ModalAction::new("review", "COMMIT"),
            ],
            &visuals,
        )
    }
}

fn gallery(kind: ThemeKind, frame: usize) -> WidgetNode {
    let theme = EvaTheme::new(selected_preset(), kind);
    let heading = theme.palette.text;
    let stage = frame / 40;
    let level = if stage == 1 {
        AlarmLevel::Emergency
    } else {
        AlarmLevel::Alert
    };
    let codes = (0..24).map(|index| format!("UNIT-{index:02}"));
    WidgetNode::column([
        WidgetNode::label("EVA  /  MODAL AND EMERGENCY")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(48.0)),
        WidgetNode::label("Native Dialog → Alert Dialog → Emergency wall; host-owned updates")
            .with_style(text_style(theme.palette.muted, 14.0))
            .with_height(UiLength::Px(30.0)),
        overlays::emergency(
            &theme,
            format!("EMERGENCY WALL / FRAME {frame:03}"),
            codes,
            level,
            &EvaVisuals::default(),
        )
        .with_key("emergency-wall")
        .with_width(UiLength::Fill(1.0)),
    ])
    .with_key("modal-gallery")
    .with_gap(18.0)
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    if kind == ThemeKind::Light {
        *world.resource_mut::<Theme>() = Theme::new(kind);
    }
    let background = if kind == ThemeKind::Dark {
        Rgba(0.035, 0.04, 0.04, 1.0)
    } else {
        Rgba(0.88, 0.88, 0.85, 1.0)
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
    if let Err(error) = WidgetTree::new(gallery(kind, 0)).spawn(world, Some(root)) {
        eprintln!("eva modal gallery setup: {error:?}");
    }
    #[cfg(test)]
    world.insert_resource(ModalStage(0));
    if let Err(error) = modal(kind, 0).show(world, window) {
        eprintln!("eva modal setup: {error:?}");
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
                title: "BBUI Eva Modal Gallery".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_plugins(bbui_eva::EvaPlugin)
        .add_systems(Startup, setup)
        .run();
}

#[cfg(test)]
#[expect(clippy::expect_used, reason = "fixed gallery snapshots must reconcile")]
fn animate(world: &mut World, frame: usize) {
    let Some(root) = capture::keyed(world, "modal-gallery") else {
        return;
    };
    let kind = ThemeKind::Dark;
    WidgetTree::new(gallery(kind, frame))
        .reconcile(world, root)
        .expect("reconcile emergency wall");
    let stage = frame / 40;
    if world.resource::<ModalStage>().0 != stage {
        let window = world
            .query_filtered::<Entity, With<PrimaryWindow>>()
            .single(world)
            .expect("modal capture window");
        dismiss_dialog(world, window);
        if stage < 2 {
            modal(kind, stage)
                .show(world, window)
                .expect("show staged modal");
        }
        world.resource_mut::<ModalStage>().0 = stage;
    }
}

#[cfg(test)]
#[path = "capture.rs"]
mod capture;

#[cfg(test)]
#[test]
#[ignore = "requires Vulkan and checks interactive modal paint"]
fn interactive_dialog_body_is_visible() {
    let (mut app, target) = capture::new_app(ThemeKind::Dark);
    for _ in 0..10 {
        app.update();
    }
    let body = capture::keyed(app.world(), "modal:body").expect("modal body");
    let content = app.world().get::<UiChildren>(body).expect("body child").0[0];
    let field = app
        .world()
        .get::<UiChildren>(content)
        .expect("field children")
        .0[1];
    let field_rect = app
        .world()
        .get::<bbui_layout::UiLayoutResult>(field)
        .expect("field layout");
    assert!(
        field_rect.z > 10_002,
        "field must paint above the modal card"
    );
    let rect = field_rect.rect;
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(160),
    ));
    app.update();
    let pixels = capture::read_frame(&mut app, &target, 505);
    let stride = ((WIDTH as usize * 4).div_ceil(256)) * 256;
    let mut painted = 0;
    for y in rect.y as usize..(rect.y + rect.height) as usize {
        for x in rect.x as usize..(rect.x + rect.width) as usize {
            let at = y * stride + x * 4;
            if pixels[at] > 120 && pixels[at + 1] > 55 && pixels[at + 2] < 100 {
                painted += 1;
            }
        }
    }
    assert!(painted > 80, "native input border and text must be visible");
}
