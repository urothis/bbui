//! File and media attachment cards with host-owned actions and progress.
//! Run with `cargo run -p bbui --example attachments`.

use bbui::prelude::*;
use bbui::widgets::{Attachment, AttachmentAxis, AttachmentStatus, WidgetEventQueue};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::Rgba;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

#[cfg(test)]
#[allow(clippy::expect_used)]
#[path = "attachments/capture.rs"]
mod capture;

const WIDTH: u32 = 1100;
const HEIGHT: u32 = 700;
#[cfg(test)]
const CAPTURE_STEM: &str = "attachments";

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
    let palette = [
        Rgba(0.27, 0.91, 0.88, 1.0),
        Rgba(0.28, 0.68, 1.0, 1.0),
        Rgba(0.66, 0.42, 1.0, 1.0),
        Rgba(1.0, 0.37, 0.7, 1.0),
    ];
    let complete = Attachment::new("design-spec.pdf", "PDF · 2.4 MB")
        .id("spec")
        .media(WidgetNode::label("PDF"))
        .action(WidgetNode::button("Open").with_key("attachment:open"))
        .view();
    let upload = Attachment::new("hero-image.png", "PNG · 8.1 MB")
        .id("upload")
        .media(WidgetNode::label("PNG"))
        .status(AttachmentStatus::Uploading)
        .progress(0.62)
        .view();
    let failed = Attachment::new("archive.zip", "ZIP · 43 MB")
        .id("failed")
        .media(WidgetNode::label("ZIP"))
        .status(AttachmentStatus::Failed)
        .action(WidgetNode::button("Retry").with_key("attachment:retry"))
        .view();
    let preview = Attachment::new("cover-art.png", "PNG · 1920 × 1080")
        .id("preview")
        .media(WidgetNode::label("IMAGE PREVIEW"))
        .axis(AttachmentAxis::Vertical)
        .action(WidgetNode::button("Remove").with_key("attachment:remove"))
        .effects(
            UiVisualEffects::default().with_border(UiBorderEffect::gradient(palette, 1.5, 8.0)),
        )
        .view();
    let narrow = Attachment::new(
        "quarterly-review-with-a-long-filename.pdf",
        "PDF · 18.7 MB · archived copy",
    )
    .id("narrow")
    .action(WidgetNode::button("Open"))
    .view();
    let tree = WidgetTree::new(
        WidgetNode::column([
            WidgetNode::label("ATTACHMENTS  /  LIVE PREVIEW").with_height(UiLength::Px(32.0)),
            WidgetNode::label("Media, metadata, status, and existing controls")
                .with_height(UiLength::Px(45.0)),
            WidgetNode::row([
                WidgetNode::column([
                    WidgetNode::label("Horizontal cards").with_height(UiLength::Px(30.0)),
                    complete,
                    upload,
                    failed,
                ])
                .with_width(UiLength::Px(440.0))
                .with_gap(18.0),
                WidgetNode::column([
                    WidgetNode::label("Vertical media tile").with_height(UiLength::Px(30.0)),
                    preview,
                    narrow,
                ])
                .with_width(UiLength::Px(244.0))
                .with_gap(18.0),
            ])
            .with_gap(36.0),
        ])
        .with_padding(UiEdges::all(28.0))
        .with_gap(18.0),
    );
    if let Err(error) = tree.spawn(world, Some(root)) {
        eprintln!("attachment gallery: {error:?}");
    }
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    else {
        eprintln!("attachment gallery: missing primary window");
        return;
    };
    install_ui(world, window);
}

fn log_events(mut events: ResMut<WidgetEventQueue>) {
    for event in events.take() {
        info!("attachment action: {event:?}");
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI attachments".into(),
                resolution: WindowResolution::new(WIDTH, HEIGHT),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, log_events.after(bbui_core::UiSystems::Widgets))
        .run();
}
