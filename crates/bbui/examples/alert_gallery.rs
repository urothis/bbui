//! Inline alerts and floating toasts share the same presentation.
//! Run with `cargo run -p bbui --example alert_gallery`.

use bbui::prelude::*;
use bbui::widgets::{Alert, AlertAppearance, AlertSeverity};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};
use std::time::Duration;

#[cfg(test)]
#[allow(clippy::expect_used)]
#[path = "alert_gallery/capture.rs"]
mod capture;

const WIDTH: u32 = 1100;
const HEIGHT: u32 = 650;
#[cfg(test)]
const CAPTURE_STEM: &str = "alert-gallery";

fn install_ui(world: &mut World, window: Entity) {
    let background = world.resource::<Theme>().background;
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode::default(),
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32),
                1.0,
            ),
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
    let appearance = AlertAppearance {
        severity_borders: true,
        ..AlertAppearance::default()
    };
    let card = |alert: Alert| {
        alert
            .view_with(&appearance)
            .with_width(UiLength::Px(490.0))
            .with_height(UiLength::Px(140.0))
    };
    let content = WidgetNode::column([
        WidgetNode::label("ALERTS  /  LIVE PREVIEW").with_height(UiLength::Px(34.0)),
        WidgetNode::label("One themed card for inline feedback and floating messages")
            .with_height(UiLength::Px(46.0)),
        WidgetNode::row([
            card(
                Alert::new(AlertSeverity::Info, "Your workspace is ready to edit.")
                    .title("Workspace loaded")
                    .identity("alert", "info"),
            ),
            card(
                Alert::new(AlertSeverity::Success, "The export completed successfully.")
                    .title("Export complete")
                    .action(WidgetNode::button("Open file").with_key("alert:open-file"))
                    .identity("alert", "success"),
            ),
        ])
        .with_gap(20.0)
        .with_height(UiLength::Px(160.0)),
        WidgetNode::row([
            card(
                Alert::new(AlertSeverity::Warning, "Storage space is getting low.")
                    .title("Storage warning")
                    .identity("alert", "warning"),
            ),
            card(
                Alert::new(
                    AlertSeverity::Error,
                    "The file could not be uploaded. Check your connection and try again.",
                )
                .title("Upload failed")
                .action(WidgetNode::button("Retry upload").with_key("alert:retry"))
                .identity("alert", "error"),
            ),
        ])
        .with_gap(20.0)
        .with_height(UiLength::Px(160.0)),
        WidgetNode::label("A queued toast uses the same alert card at the lower right")
            .with_height(UiLength::Px(32.0)),
    ])
    .with_padding(UiEdges::all(28.0))
    .with_gap(18.0)
    .with_width(UiLength::Fill(1.0))
    .with_height(UiLength::Fill(1.0));
    let mut center = world.resource_mut::<ToastCenter>();
    center.post(
        window,
        ToastSeverity::Success,
        Some("Saved".into()),
        "Changes are up to date",
        ToastLifetime::For(Duration::from_secs(30)),
    );
    let view = center.floating_view(
        window,
        content,
        &ToastAppearance::default(),
        &ToastOverlayAppearance::default(),
    );
    if let Err(error) = WidgetTree::new(view).spawn(world, Some(root)) {
        eprintln!("alert gallery: {error:?}");
    }
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    else {
        eprintln!("alert gallery: missing primary window");
        return;
    };
    install_ui(world, window);
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI alerts".into(),
                resolution: WindowResolution::new(WIDTH, HEIGHT),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .run();
}
