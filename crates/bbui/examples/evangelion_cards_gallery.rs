//! Published Episode, Monolith, and Chamber card archetypes in all three presets.

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionVisuals,
    cards::{ChamberVote, EvangelionShowCard},
};
use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 920.0;
const HEIGHT: f32 = 970.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-cards-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn heading(text: &str, color: Rgba, size: f32) -> WidgetNode {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    WidgetNode::label(text)
        .with_style(style)
        .with_height(UiLength::Px(size + 12.0))
}

fn column(preset: EvangelionPreset, name: &str, kind: ThemeKind) -> WidgetNode {
    let theme = EvangelionTheme::new(preset, kind);
    let visuals = EvangelionVisuals::default();
    let gradient = EvangelionVisuals {
        gradient: vec![
            theme.palette.live,
            theme.palette.danger,
            theme.palette.nominal,
            theme.palette.secondary,
        ],
        ..Default::default()
    };
    WidgetNode::column([
        heading(name, theme.palette.text, 18.0),
        EvangelionShowCard::episode(
            &theme,
            "EPISODE: 01",
            "使\n徒、襲来",
            "ANGEL ATTACK // MATISSE EB 800",
            &visuals,
        )
        .view()
        .with_height(UiLength::Px(196.0)),
        EvangelionShowCard::monolith(&theme, "COUNCIL // 01", "01", "SOUND ONLY", &visuals)
            .view()
            .with_height(UiLength::Px(196.0)),
        EvangelionShowCard::chamber(
            &theme,
            "NODE-02 · CLICK TO CYCLE",
            "CORTEX·2",
            ChamberVote::Approved,
            &visuals,
        )
        .view()
        .with_key(format!("chamber-{name}"))
        .with_height(UiLength::Px(196.0)),
        EvangelionShowCard::chamber(
            &theme,
            "NODE-03 · GRADIENT EDGE",
            "CORTEX·3",
            ChamberVote::Deliberating,
            &gradient,
        )
        .view()
        .with_key(format!("gradient-{name}"))
        .with_height(UiLength::Px(196.0)),
    ])
    .with_gap(14.0)
    .with_width(UiLength::Px(254.0))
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
        heading("EVANGELION / SOURCE CARD ARCHETYPES", foreground, 26.0),
        WidgetNode::row([
            column(EvangelionPreset::Original, "ORIGINAL", kind),
            column(EvangelionPreset::Modern, "MODERN", kind),
            column(EvangelionPreset::Mono, "MONO", kind),
        ])
        .with_gap(26.0),
    ])
    .with_gap(16.0);
    if let Err(error) = WidgetTree::new(gallery).spawn(world, Some(root)) {
        eprintln!("cards gallery setup: {error:?}");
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
                title: "BBUI Evangelion Cards".into(),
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
    let vote = match frame / 40 {
        0 => ChamberVote::Approved,
        1 => ChamberVote::Rejected,
        _ => ChamberVote::Deliberating,
    };
    let focus_target = (20..60)
        .contains(&frame)
        .then(|| capture::keyed(world, "chamber-ORIGINAL"))
        .flatten();
    if let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    {
        let current = world
            .get_resource::<UiFocus>()
            .and_then(|focus| focus.state(window))
            .and_then(|state| state.focused);
        if current != focus_target {
            world.init_resource::<UiFocus>();
            world.resource_mut::<UiFocus>().state_mut(window).focused = focus_target;
        }
    }
    for (name, preset) in [
        ("ORIGINAL", EvangelionPreset::Original),
        ("MODERN", EvangelionPreset::Modern),
        ("MONO", EvangelionPreset::Mono),
    ] {
        if let Some(entity) = capture::keyed(world, &format!("chamber-{name}")) {
            let theme = EvangelionTheme::new(preset, ThemeKind::Dark);
            let node = EvangelionShowCard::chamber(
                &theme,
                "NODE-02 · CLICK TO CYCLE",
                "CORTEX·2",
                vote,
                &EvangelionVisuals::default(),
            )
            .view()
            .with_key(format!("chamber-{name}"))
            .with_enabled(!(80..100).contains(&frame))
            .with_height(UiLength::Px(196.0));
            let _ = WidgetTree::new(node).reconcile(world, entity);
        }
        if let Some(entity) = capture::keyed(world, &format!("gradient-{name}")) {
            let theme = EvangelionTheme::new(preset, ThemeKind::Dark);
            let gradient = EvangelionVisuals {
                gradient: vec![
                    theme.palette.live,
                    theme.palette.danger,
                    theme.palette.nominal,
                    theme.palette.secondary,
                ],
                ..Default::default()
            };
            let node = EvangelionShowCard::chamber(
                &theme,
                "NODE-03 · GRADIENT EDGE",
                "CORTEX·3",
                ChamberVote::Deliberating,
                &gradient,
            )
            .with_gradient_phase(frame as f32 / 120.0)
            .view()
            .with_key(format!("gradient-{name}"))
            .with_height(UiLength::Px(196.0));
            let _ = WidgetTree::new(node).reconcile(world, entity);
        }
    }
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
