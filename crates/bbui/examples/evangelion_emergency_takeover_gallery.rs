//! Full-viewport Emergency wall preview from the published source contract.

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    overlays::{
        EmergencyPulse, EmergencyTakeoverHandle, EmergencyTakeoverOptions, EmergencyWallOptions,
        show_emergency_takeover,
    },
};
use bbui::prelude::*;
use bbui_style::ThemeKind;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};
use std::time::Duration;

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 900.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-emergency-takeover-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

#[derive(Resource)]
struct EmergencyGalleryState {
    wall: EmergencyWallOptions,
    handle: EmergencyTakeoverHandle,
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let preset = match std::env::var("BBUI_EVANGELION_PRESET").as_deref() {
        Ok("modern") => EvangelionPreset::Modern,
        Ok("mono") => EvangelionPreset::Mono,
        _ => EvangelionPreset::Original,
    };
    let seconds = std::env::var("BBUI_EVANGELION_PREVIEW_SECONDS")
        .ok()
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0)
        .unwrap_or(if cfg!(test) { 3.6 } else { 0.0 });
    let theme = EvangelionTheme::new(preset, kind);
    let mut options = EmergencyTakeoverOptions::new([WIDTH, HEIGHT]);
    options.wall.pulse = match std::env::var("BBUI_EVANGELION_PULSE").as_deref() {
        Ok("steady") => EmergencyPulse::Steady,
        Ok("breathe") => EmergencyPulse::Breathe,
        Ok("blink") => EmergencyPulse::Blink,
        _ => EmergencyPulse::Strobe,
    };
    options.crt_strength = 1.0;
    options.wall.grain = 0.26;
    options.message = Some("Containment zone isolated. Verify all channels before reset.".into());
    options.code = Some("K4-ALM-0712".into());
    options.wall.elapsed = Duration::from_secs_f64(seconds);
    if let Err(error) = show_emergency_takeover(
        world,
        window,
        &theme,
        &options,
        &EvangelionVisuals::default(),
    ) {
        eprintln!("emergency takeover gallery setup: {error:?}");
        return;
    }
    if let Some(handle) = EmergencyTakeoverHandle::bind_window(
        world,
        window,
        &theme,
        &options,
        &EvangelionVisuals::default(),
    ) {
        world.insert_resource(EmergencyGalleryState {
            wall: options.wall,
            handle,
        });
    }
}

fn tick(world: &mut World) {
    let elapsed = world.resource::<Time>().elapsed();
    if let Some(mut state) = world.remove_resource::<EmergencyGalleryState>() {
        state.wall.elapsed = elapsed;
        state.handle.advance(world, &state.wall);
        world.insert_resource(state);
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
                title: "BBUI Evangelion Emergency Takeover Gallery".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, tick)
        .run();
}

#[cfg(test)]
fn animate(world: &mut World, frame: usize) {
    if let Some(mut state) = world.remove_resource::<EmergencyGalleryState>() {
        state.wall.elapsed = Duration::from_secs_f64(frame as f64 / 60.0);
        state.handle.advance(world, &state.wall);
        world.insert_resource(state);
    }
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;

#[cfg(test)]
#[test]
#[ignore = "checks native dock placement after GPU layout"]
fn validate_dock_placement() {
    use bbui_layout::UiLayoutResult;
    let (mut app, _) = capture::new_app(ThemeKind::Dark);
    for _ in 0..10 {
        app.update();
    }
    let Some(dock) = capture::keyed(app.world(), "emg:dock") else {
        assert!(false, "missing Emergency dock");
        return;
    };
    let dock_rect = app
        .world()
        .get::<UiLayoutResult>(dock)
        .expect("dock layout")
        .rect;
    let z = |key| {
        app.world()
            .get::<UiLayoutResult>(capture::keyed(app.world(), key).expect("takeover layer"))
            .expect("takeover layer layout")
            .z
    };
    assert!(z("emg:wall") < z("emg:brightness"));
    assert!(z("emg:brightness") < z("emg:crt"));
    assert!(z("emg:crt") < z("emg:dock"));
    assert!(z("emg:dock") < z("emg:jp"));
    assert!(dock_rect.y >= 800.0 && dock_rect.bottom() <= HEIGHT + 0.01);
    let mut baseline = None;
    for key in [
        "emg:jp",
        "emg:title",
        "emg:code",
        "emg:message",
        "modal:action:0",
    ] {
        let entity = capture::keyed(app.world(), key).expect("dock label");
        let rect = app
            .world()
            .get::<UiLayoutResult>(entity)
            .expect("label layout")
            .rect;
        assert!(rect.x >= dock_rect.x && rect.right() <= dock_rect.right());
        assert!(rect.y >= dock_rect.y && rect.bottom() <= dock_rect.bottom());
        if key != "modal:action:0" {
            assert_eq!(baseline.get_or_insert(rect.y), &rect.y);
        }
    }
}
