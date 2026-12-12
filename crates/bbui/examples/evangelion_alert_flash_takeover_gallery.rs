//! Full-window Alert Flash using the native BBUI modal scope.

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    overlays::{AlertFlashHandle, AlertFlashOptions, AlertFlashVariant, show_alert_flash},
};
use bbui::prelude::*;
use bbui_style::ThemeKind;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};
use std::time::Duration;

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 720.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-alert-flash-takeover-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

#[derive(Resource)]
struct FlashGalleryState {
    options: AlertFlashOptions,
    handle: AlertFlashHandle,
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let preset = match std::env::var("BBUI_EVANGELION_PRESET").as_deref() {
        Ok("modern") => EvangelionPreset::Modern,
        Ok("mono") => EvangelionPreset::Mono,
        _ => EvangelionPreset::Original,
    };
    let variant = match std::env::var("BBUI_EVANGELION_VARIANT").as_deref() {
        Ok("danger") => AlertFlashVariant::Danger,
        Ok("alert") => AlertFlashVariant::Alert,
        _ => AlertFlashVariant::Emergency,
    };
    let elapsed = std::env::var("BBUI_EVANGELION_PREVIEW_SECONDS")
        .ok()
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0)
        .unwrap_or(if cfg!(test) { 0.35 } else { 0.0 });
    let theme = EvangelionTheme::new(preset, kind);
    let mut options = AlertFlashOptions::new(variant, [WIDTH, HEIGHT]);
    options.elapsed = Duration::from_secs_f64(elapsed);
    if let Err(error) = show_alert_flash(
        world,
        window,
        &theme,
        &options,
        &EvangelionVisuals::default(),
    ) {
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
                title: "BBUI Evangelion Alert Flash Takeover".into(),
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
    if let Some(mut state) = world.remove_resource::<FlashGalleryState>() {
        state.options.elapsed = Duration::from_secs_f64(frame as f64 / 60.0);
        state.handle.advance(world, &state.options);
        world.insert_resource(state);
    }
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
