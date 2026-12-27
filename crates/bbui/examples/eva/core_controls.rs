//! Original, Modern, and Mono native controls with source variants and host-owned state.
use bbui::prelude::*;
use bbui_eva::{
    self as eva, EvaPreset, EvaTheme, EvaTone, EvaVisuals,
    controls::{self, ButtonVariant, ToggleGroupModel},
};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};
const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 1740.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "core-controls-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";
fn text(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}
fn heading(label: &str, theme: &EvaTheme) -> WidgetNode {
    WidgetNode::label(label)
        .with_style(text(theme.palette.muted, 11.0))
        .with_height(UiLength::Px(20.0))
}
fn toggles(theme: &EvaTheme, visuals: &EvaVisuals, stage: usize) -> WidgetNode {
    let selected = match stage % 4 {
        0 => vec!["01".into(), "05".into()],
        1 => vec!["02".into(), "05".into()],
        2 => vec!["02".into(), "04".into()],
        _ => vec!["01".into(), "04".into(), "05".into()],
    };
    let Ok(model) = ToggleGroupModel::new(
        [
            ("01".into(), "01 AMYGDALA".into()),
            ("02".into(), "02 HIPPOCAMPUS".into()),
            ("04".into(), "04 MOTOR".into()),
            ("05".into(), "05 A10".into()),
        ],
        selected,
        true,
    ) else {
        return WidgetNode::row([]);
    };
    model
        .view(theme, visuals)
        .with_width(UiLength::Px(348.0))
        .with_height(UiLength::Px(86.0))
}
#[expect(
    clippy::expect_used,
    reason = "the gallery uses a fixed valid range fixture"
)]
fn column(name: &str, preset: EvaPreset, kind: ThemeKind) -> WidgetNode {
    let theme = EvaTheme::new(preset, kind);
    let plain = EvaVisuals::default();
    let gradient = EvaVisuals {
        gradient: vec![
            theme.palette.live,
            theme.palette.danger,
            theme.palette.nominal,
            theme.palette.live,
        ],
        ..Default::default()
    };
    let tone = |name: &str, color: EvaTone| {
        WidgetNode::label(name)
            .with_style(text(theme.palette.tone(color), 11.0))
            .with_height(UiLength::Px(18.0))
    };
    WidgetNode::column([
        WidgetNode::label(name.to_uppercase())
            .with_style(text(theme.palette.live, 23.0))
            .with_height(UiLength::Px(36.0)),
        eva::plate(
            &theme,
            EvaTone::Live,
            [
                heading("01 / ACTIONS     PRIMARY · SECONDARY · NOMINAL", &theme),
                WidgetNode::row([
                    controls::button(&theme, "PRIMARY", ButtonVariant::Primary, &plain)
                        .with_width(UiLength::Px(108.0)),
                    controls::button(&theme, "SECONDARY", ButtonVariant::Secondary, &plain)
                        .with_width(UiLength::Px(108.0)),
                    controls::button(&theme, "NOMINAL", ButtonVariant::Nominal, &plain)
                        .with_width(UiLength::Px(108.0)),
                ])
                .with_gap(6.0)
                .with_height(UiLength::Px(if preset == EvaPreset::Original {
                    36.0
                } else {
                    40.0
                })),
                WidgetNode::row([
                    controls::button(&theme, "EMERGENCY", ButtonVariant::Emergency, &plain)
                        .with_width(UiLength::Px(108.0)),
                    controls::button(&theme, "MONOLITH", ButtonVariant::Monolith, &plain)
                        .with_width(UiLength::Px(108.0)),
                    controls::button(&theme, "LOCKED", ButtonVariant::Primary, &plain)
                        .with_enabled(false)
                        .with_width(UiLength::Px(108.0)),
                ])
                .with_gap(6.0)
                .with_height(UiLength::Px(if preset == EvaPreset::Original {
                    36.0
                } else {
                    40.0
                })),
                heading("02 / CONTROLLED CIRCUITS", &theme),
                toggles(&theme, &plain, 0).with_key(format!("toggles-{name}")),
                WidgetNode::row([
                    tone("01 · 05 ACTIVE", EvaTone::Nominal).with_key(format!("channels-{name}")),
                    controls::checkbox(&theme, "ARM", true, &plain),
                    eva::switch(&theme, "POWER", true, &plain),
                ])
                .with_gap(8.0)
                .with_height(UiLength::Px(36.0)),
                controls::checkbox_row(&theme, "ENGINE", Some("機関"), true, &plain)
                    .with_height(UiLength::Px(41.0)),
                eva::switch_row_with_japanese(
                    &theme,
                    "POWER CIRCUIT",
                    Some("電源回路"),
                    true,
                    &plain,
                )
                .with_key(format!("switch-row-{name}"))
                .with_height(UiLength::Px(52.0)),
                heading("03 / TARGET AND MODE", &theme),
                controls::segmented_control_with_tones(
                    &theme,
                    [
                        ("STANDBY".into(), EvaTone::Live),
                        ("SYNC".into(), EvaTone::Nominal),
                        ("CRITICAL".into(), EvaTone::Danger),
                    ],
                    if preset == EvaPreset::Modern { 1 } else { 2 },
                    &plain,
                ),
                heading("SEGMENTED / NARROW WRAP", &theme),
                controls::segmented_control(&theme, ["STANDBY", "SYNC", "CRITICAL"], 1, &plain)
                    .with_key(format!("segmented-wrap-{name}"))
                    .with_width(UiLength::Px(120.0)),
                controls::radio_group_with_japanese(
                    &theme,
                    "POWER",
                    [
                        ("INTERNAL".into(), Some("内部".into())),
                        ("EXTERNAL".into(), Some("外部".into())),
                    ],
                    Some(0),
                    &plain,
                )
                .with_height(UiLength::Px(110.0)),
                controls::select(
                    &theme,
                    "UNIT",
                    ["KESTREL-04", "KESTREL-05"],
                    Some(0),
                    &plain,
                )
                .with_key(format!("select-{name}"))
                .with_height(UiLength::Px(38.0)),
                heading("04 / INPUT AND OUTPUT", &theme),
                controls::input_with_clear_labeled(
                    &theme,
                    "DIRECTIVE",
                    "MARDUK REPORT",
                    "SEARCH DIRECTIVE",
                    &plain,
                )
                .with_height(UiLength::Px(54.0)),
                controls::textarea_with_placeholder(
                    &theme,
                    "REPORT",
                    if kind == ThemeKind::Light {
                        ""
                    } else {
                        "Connection stable. Awaiting directive."
                    },
                    "ENTER REPORT",
                    &plain,
                )
                .with_height(UiLength::Px(104.0)),
                controls::slider(&theme, "SYNC RATIO", 68.0, 0.0, 100.0, 1.0, &plain)
                    .with_key(format!("sync-ratio-{name}"))
                    .with_height(UiLength::Px(55.0)),
                controls::range_slider(
                    &theme,
                    "SIGNAL BAND",
                    [25.0, 75.0],
                    0.0,
                    100.0,
                    5.0,
                    &plain,
                )
                .expect("valid signal band")
                .with_key(format!("signal-band-{name}"))
                .with_height(UiLength::Px(55.0)),
                heading("05 / TABS", &theme),
                controls::tabs_with_panel(
                    &theme,
                    ["SYSTEM", "MISSION", "LOG"],
                    0,
                    WidgetNode::label("MAGI SYSTEMS ONLINE").with_height(UiLength::Px(24.0)),
                    &plain,
                )
                .with_height(UiLength::Px(96.0)),
                heading("06 / TABLE", &theme),
                controls::table(
                    &theme,
                    "UNITS",
                    DataTable {
                        columns: vec![
                            TableColumn::new("UNIT", 100.0),
                            TableColumn::new("STATE", 118.0),
                            TableColumn::new("SYNC", 114.0),
                        ],
                        rows: vec![
                            TableRow {
                                id: 1,
                                cells: vec!["EVA-00".into(), "ACTIVE".into(), "68%".into()],
                            },
                            TableRow {
                                id: 2,
                                cells: vec!["EVA-01".into(), "STANDBY".into(), "92%".into()],
                            },
                            TableRow {
                                id: 3,
                                cells: vec!["EVA-02".into(), "MAINT".into(), "—".into()],
                            },
                        ],
                        ..Default::default()
                    },
                    &plain,
                )
                .with_height(UiLength::Px(140.0)),
                heading("07 / HOST-CLOCKED GRADIENT", &theme),
                eva::progress(&theme, 0.68, EvaTone::Live, &gradient)
                    .with_key(format!("progress-{name}"))
                    .with_height(UiLength::Px(20.0)),
            ],
            &plain,
        )
        .with_width(UiLength::Px(374.0))
        .with_height(UiLength::Px(1500.0)),
    ])
    .with_gap(8.0)
    .with_width(UiLength::Px(390.0))
}
fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let background = if kind == ThemeKind::Dark {
        Rgba(0.035, 0.04, 0.04, 1.0)
    } else {
        Rgba(0.88, 0.88, 0.85, 1.0)
    };
    let heading_color = if kind == ThemeKind::Dark {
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
        WidgetNode::label("EVA / NATIVE CONTROLS")
            .with_style(text(heading_color, 28.0))
            .with_height(UiLength::Px(42.0)),
        WidgetNode::label(
            "Five action variants · controlled circuits · native fields and selection",
        )
        .with_style(text(heading_color, 14.0))
        .with_height(UiLength::Px(30.0)),
        WidgetNode::row([
            column("original", EvaPreset::Original, kind),
            column("modern", EvaPreset::Modern, kind),
            column("mono", EvaPreset::Mono, kind),
        ])
        .with_gap(18.0),
    ])
    .with_gap(12.0);
    if let Err(error) = WidgetTree::new(gallery).spawn(world, Some(root)) {
        eprintln!("core controls gallery setup: {error:?}");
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
                title: "BBUI Eva Core Controls Gallery".into(),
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
fn animate(world: &mut World, frame: usize) {
    let phase = frame as f32 / 120.0;
    let switch_on = frame % 60 < 30;
    for name in ["original", "modern", "mono"] {
        if let Some(entity) = capture::keyed(world, &format!("switch-row-{name}"))
            && let Some(mut control) = world.get_mut::<bbui_widgets::Checkbox>(entity)
        {
            control.set(switch_on);
        }
    }
    if let Some(progress) = capture::keyed(world, "progress-original")
        && let Some(mut value) = world.get_mut::<Progress>(progress)
    {
        value.palette_phase = phase;
    }
    if frame.is_multiple_of(30) {
        let caption = match frame / 30 {
            0 => "01 · 05 ACTIVE",
            1 => "02 · 05 ACTIVE",
            2 => "02 · 04 ACTIVE",
            _ => "01 · 04 · 05 ACTIVE",
        };
        for (name, preset) in [
            ("original", EvaPreset::Original),
            ("modern", EvaPreset::Modern),
            ("mono", EvaPreset::Mono),
        ] {
            if let Some(entity) = capture::keyed(world, &format!("channels-{name}"))
                && let Some(mut label) = world.get_mut::<bbui_widgets::Label>(entity)
            {
                label.text = caption.into();
            }
            if let Some(entity) = capture::keyed(world, &format!("toggles-{name}")) {
                let theme = EvaTheme::new(preset, ThemeKind::Dark);
                let node = toggles(&theme, &EvaVisuals::default(), frame / 30)
                    .with_key(format!("toggles-{name}"));
                let _ = WidgetTree::new(node).reconcile(world, entity);
            }
        }
    }
}
#[cfg(test)]
#[path = "capture.rs"]
mod capture;

#[cfg(test)]
#[test]
#[ignore = "requires a Vulkan render adapter and refreshes narrow Slider stills"]
fn narrow_sliders_wrap_below_the_source_inline_breakpoints() {
    for (kind, suffix) in [(ThemeKind::Dark, "dark"), (ThemeKind::Light, "light")] {
        let (mut app, target) = capture::new_app(kind);
        app.update();
        for name in ["original", "modern", "mono"] {
            for (key, width) in [("sync-ratio", 245.0), ("signal-band", 280.0)] {
                let entity = capture::keyed(app.world(), &format!("{key}-{name}"))
                    .expect("source Slider row");
                app.world_mut()
                    .get_mut::<UiInlineStyle>(entity)
                    .expect("Slider inline style")
                    .set(
                        UiStyleProperty::Width,
                        UiStyleValue::Length(UiLength::Px(width)),
                    );
            }
        }
        app.update();
        let mut bounds = [f32::INFINITY, f32::INFINITY, 0.0_f32, 0.0_f32];
        for name in ["original", "modern", "mono"] {
            for (key, width) in [("sync-ratio", 245.0), ("signal-band", 280.0)] {
                let entity = capture::keyed(app.world(), &format!("{key}-{name}"))
                    .expect("source Slider row");
                let rect = app
                    .world()
                    .get::<bbui_layout::UiLayoutResult>(entity)
                    .expect("Slider layout")
                    .rect;
                assert!((rect.width - width).abs() < 0.1, "{name} {key}: {rect:?}");
                bounds[0] = bounds[0].min(rect.x);
                bounds[1] = bounds[1].min(rect.y);
                bounds[2] = bounds[2].max(rect.x + rect.width);
                bounds[3] = bounds[3].max(rect.y + rect.height);
            }
        }
        let pixels = capture::read_frame(&mut app, &target, 702);
        let left = (bounds[0] - 10.0).max(0.0).floor() as u32;
        let top = (bounds[1] - 10.0).max(0.0).floor() as u32;
        let right = (bounds[2] + 10.0).min(WIDTH).ceil() as u32;
        let bottom = (bounds[3] + 10.0).min(HEIGHT).ceil() as u32;
        capture::save_png_region(
            &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
                "../../docs/visuals/eva/examples/core-controls-narrow-{suffix}.png"
            )),
            &pixels,
            WIDTH as u32,
            [left, top, right - left, bottom - top],
        );
    }
}
