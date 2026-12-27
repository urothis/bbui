//! Full-window Alert Flash using the native BBUI modal scope.

use bbui::prelude::*;
use bbui_eva::{
    EvaPreset, EvaTheme, EvaVisuals,
    overlays::{
        AlertFlashAlign, AlertFlashHandle, AlertFlashOptions, AlertFlashVariant, show_alert_flash,
    },
};
use bbui_style::ThemeKind;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};
use std::time::Duration;

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 720.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "alert-flash-takeover-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

#[derive(Resource)]
struct FlashGalleryState {
    options: AlertFlashOptions,
    handle: AlertFlashHandle,
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let preset = match std::env::var("BBUI_EVA_PRESET").as_deref() {
        Ok("modern") => EvaPreset::Modern,
        Ok("mono") => EvaPreset::Mono,
        _ => EvaPreset::Original,
    };
    let variant = match std::env::var("BBUI_EVA_VARIANT").as_deref() {
        Ok("danger") => AlertFlashVariant::Danger,
        Ok("alert") => AlertFlashVariant::Alert,
        Ok("emergency") => AlertFlashVariant::Emergency,
        _ => AlertFlashVariant::Alert,
    };
    let elapsed = std::env::var("BBUI_EVA_PREVIEW_SECONDS")
        .ok()
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0)
        .unwrap_or(if cfg!(test) { 0.35 } else { 0.0 });
    let theme = EvaTheme::new(preset, kind);
    let mut options = AlertFlashOptions::new(variant, [WIDTH, HEIGHT]);
    if variant == AlertFlashVariant::Alert {
        // The episode 13 takeover holds one enormous word between the tapes.
        options.align = AlertFlashAlign::Center;
        options.speed = Some(0.0);
    }
    options.elapsed = Duration::from_secs_f64(elapsed);
    if let Err(error) = show_alert_flash(world, window, &theme, &options, &EvaVisuals::default()) {
        eprintln!("alert flash gallery setup: {error:?}");
        return;
    }
    if let Some(handle) = AlertFlashHandle::bind_window(world, window) {
        world.insert_resource(FlashGalleryState { options, handle });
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

fn tick(world: &mut World) {
    let elapsed = world.resource::<Time>().elapsed();
    if let Some(mut state) = world.remove_resource::<FlashGalleryState>() {
        state.options.elapsed = elapsed;
        state.handle.advance(world, &state.options);
        world.insert_resource(state);
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Eva Alert Flash Takeover".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_plugins(bbui_eva::EvaPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, tick)
        .run();
}

#[cfg(test)]
fn animate(world: &mut World, frame: usize) {
    if let Some(mut state) = world.remove_resource::<FlashGalleryState>() {
        state.options.elapsed = Duration::from_secs_f64(frame as f64 / 60.0);
        state.handle.advance(world, &state.options);
        world.insert_resource(state);
    }
}

#[cfg(test)]
#[path = "capture.rs"]
mod capture;
