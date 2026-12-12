//! Source Accordion and Collapsible in Original, Modern, and Mono presets.

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    display::{self, AccordionSection},
};
use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1200.0;
const HEIGHT: f32 = 710.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-disclosures-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn label(text: &str, color: Rgba, size: f32) -> WidgetNode {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    WidgetNode::label(text).with_style(style)
}

fn column(preset: EvangelionPreset, name: &str, kind: ThemeKind) -> WidgetNode {
    let theme = EvangelionTheme::new(preset, kind);
    let visuals = EvangelionVisuals::default();
    let sections = [
        AccordionSection {
            id: format!("field-{name}"),
            number: "01".into(),
            title: "A.T. FIELD NEUTRALIZATION".into(),
            japanese: "絶対領域".into(),
            expanded: true,
            content: vec![label(
                "FIELD CONTAINMENT / ACTIVE",
                theme.palette.text,
                13.0,
            )],
        },
        AccordionSection {
            id: format!("plug-{name}"),
            number: "02".into(),
            title: "ENTRY PLUG DEPTH".into(),
            japanese: "接続深度".into(),
            expanded: false,
            content: vec![label("LCL pressure nominal", theme.palette.text, 13.0)],
        },
        AccordionSection {
            id: format!("sync-{name}"),
            number: "03".into(),
            title: "SYNCHRONIZATION".into(),
            japanese: "同期率".into(),
            expanded: false,
            content: vec![label("Synchro rate stable", theme.palette.text, 13.0)],
        },
    ];
    WidgetNode::column([
        label(name, theme.palette.text, 20.0).with_height(UiLength::Px(31.0)),
        display::accordion_with_japanese(&theme, sections, false, &visuals)
            .with_height(UiLength::Px(244.0)),
        label("CLASSIFIED FILE", theme.palette.text, 17.0).with_height(UiLength::Px(26.0)),
        display::collapsible_with_japanese(
            &theme,
            format!("biometrics-{name}"),
            "機密記録 · FILE 4088",
            "ENTRY PLUG BIO-METRICS",
            true,
            [
                label(
                    "LCL PURITY                         99.82%",
                    theme.palette.text,
                    13.0,
                ),
                label(
                    "DEPTH                         12.6 M",
                    theme.palette.text,
                    13.0,
                ),
            ],
            &visuals,
        )
        .with_height(UiLength::Px(174.0)),
    ])
    .with_gap(15.0)
    .with_width(UiLength::Px(350.0))
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let background = if kind == ThemeKind::Dark {
        Rgba(0.035, 0.04, 0.04, 1.0)
    } else {
        Rgba(0.88, 0.88, 0.85, 1.0)
    };
    let foreground = if kind == ThemeKind::Dark {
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
    let gallery = WidgetNode::column([
        label("EVANGELION / SOURCE DISCLOSURES", foreground, 26.0).with_height(UiLength::Px(41.0)),
        WidgetNode::row([
            column(EvangelionPreset::Original, "ORIGINAL", kind),
            column(EvangelionPreset::Modern, "MODERN", kind),
            column(EvangelionPreset::Mono, "MONO", kind),
        ])
        .with_gap(22.0),
    ])
    .with_gap(18.0);
    if let Err(error) = WidgetTree::new(gallery).spawn(world, Some(root)) {
        eprintln!("disclosures gallery setup: {error:?}");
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
                title: "BBUI Evangelion Disclosures".into(),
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
    // Begin and end expanded so the WebP loops without a state jump. Show
    // both the close and open curves at source speed within the two seconds.
    let expanded = !(30..60).contains(&frame);
    for name in ["ORIGINAL", "MODERN", "MONO"] {
        if let Some(entity) = capture::keyed(world, &format!("biometrics-{name}")) {
            if let Some(mut panel) = world.get_mut::<bbui_widgets::Panel>(entity) {
                panel.set_expanded(expanded);
            }
        }
    }
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
