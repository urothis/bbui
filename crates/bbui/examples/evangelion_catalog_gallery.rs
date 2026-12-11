//! Animated visual coverage for Evangelion display and data adapters.

use bbui::evangelion::{EvangelionPreset, EvangelionTheme, EvangelionVisuals, controls, display};
use bbui::prelude::*;
use bbui::widgets::{AlertSeverity, DataTable, TableColumn, TableRow};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, Theme, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1600.0;
const HEIGHT: f32 = 860.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-catalog-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn sample_table(frame: usize) -> DataTable {
    DataTable {
        columns: vec![
            TableColumn::new("UNIT", 140.0),
            TableColumn::new("STATE", 138.0),
            TableColumn::new("SYNC", 110.0),
        ],
        rows: vec![
            TableRow {
                id: 1,
                cells: vec![
                    "UNIT-01".into(),
                    "ACTIVE".into(),
                    format!("{:.1}%", 70.0 + frame as f32 * 0.1),
                ],
            },
            TableRow {
                id: 2,
                cells: vec!["UNIT-02".into(), "STANDBY".into(), "68%".into()],
            },
            TableRow {
                id: 3,
                cells: vec!["UNIT-03".into(), "LOCKED".into(), "--".into()],
            },
        ],
        ..DataTable::default()
    }
}

fn column(name: &str, preset: EvangelionPreset, kind: ThemeKind, frame: usize) -> WidgetNode {
    let theme = EvangelionTheme::new(preset, kind);
    let visuals = EvangelionVisuals::default();
    let stage = frame / 40;
    let alert_severity = match stage {
        0 => AlertSeverity::Info,
        1 => AlertSeverity::Warning,
        _ => AlertSeverity::Error,
    };
    let accordion = display::accordion(
        &theme,
        [
            (
                "entry-1".into(),
                "01 / PILOT STATUS".into(),
                stage != 1,
                vec![WidgetNode::label("Ayanami / synchronization stable")],
            ),
            (
                "entry-2".into(),
                "02 / SYSTEM STATUS".into(),
                stage == 1,
                vec![WidgetNode::label("MAGI link / diagnostics active")],
            ),
        ],
        &visuals,
    )
    .with_key(format!("accordion:{name}"))
    .with_height(UiLength::Px(120.0));
    let collapsible = display::collapsible(
        &theme,
        format!("collapse:{name}"),
        "DIAGNOSTICS",
        stage != 1,
        [WidgetNode::label("Two channels within tolerance")],
        &visuals,
    )
    .with_height(UiLength::Px(78.0));
    let alert = display::alert(
        &theme,
        alert_severity,
        if stage == 2 { "ALERT" } else { "SYSTEM NOTICE" },
        format!("Host sample {:03} / checking active circuits", frame),
        &visuals,
    )
    .with_key(format!("alert:{name}"))
    .with_height(UiLength::Px(94.0));
    let tabs = controls::tabs(&theme, ["OVERVIEW", "SIGNALS", "HISTORY"], stage, &visuals)
        .with_key(format!("tabs:{name}"))
        .with_height(UiLength::Px(42.0));
    let table = controls::table(&theme, "UNIT READINGS", sample_table(frame), &visuals)
        .with_key(format!("table:{name}"))
        .with_height(UiLength::Px(150.0));
    WidgetNode::column([
        WidgetNode::label(name)
            .with_style(text_style(theme.palette.live, 24.0))
            .with_height(UiLength::Px(42.0)),
        WidgetNode::label("ACCORDION / HOST-OWNED EXPANSION")
            .with_style(text_style(theme.palette.muted, 11.0)),
        accordion,
        WidgetNode::label("COLLAPSIBLE").with_style(text_style(theme.palette.muted, 11.0)),
        collapsible,
        WidgetNode::label("ALERT / CHANGING SEVERITY")
            .with_style(text_style(theme.palette.muted, 11.0)),
        alert,
        WidgetNode::label("TABS / TABLE").with_style(text_style(theme.palette.muted, 11.0)),
        tabs,
        table,
    ])
    .with_gap(8.0)
    .with_width(UiLength::Px(495.0))
}

fn gallery(kind: ThemeKind, frame: usize) -> WidgetNode {
    let heading = if kind == ThemeKind::Dark {
        Rgba(0.94, 0.93, 0.86, 1.0)
    } else {
        Rgba(0.12, 0.14, 0.12, 1.0)
    };
    WidgetNode::column([
        WidgetNode::label("EVANGELION  /  DISPLAY AND DATA")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(48.0)),
        WidgetNode::label("Accordion, Collapsible, Alert, Tabs and Table / host-driven states")
            .with_style(text_style(heading, 14.0))
            .with_height(UiLength::Px(30.0)),
        WidgetNode::row([
            column("ORIGINAL", EvangelionPreset::Original, kind, frame),
            column("MODERN", EvangelionPreset::Modern, kind, frame),
            column("MONO", EvangelionPreset::Mono, kind, frame),
        ])
        .with_gap(18.0),
    ])
    .with_key("catalog-gallery")
    .with_gap(12.0)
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
    if let Err(error) = WidgetTree::new(gallery(kind, 42)).spawn(world, Some(root)) {
        eprintln!("evangelion catalog gallery setup: {error:?}");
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
                title: "BBUI Evangelion Catalog Gallery".into(),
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
#[expect(clippy::expect_used, reason = "fixed gallery snapshots must reconcile")]
fn animate(world: &mut World, frame: usize) {
    let Some(root) = capture::keyed(world, "catalog-gallery") else {
        return;
    };
    WidgetTree::new(gallery(ThemeKind::Dark, frame))
        .reconcile(world, root)
        .expect("reconcile catalog snapshot");
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
