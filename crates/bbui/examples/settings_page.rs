//! A roomy settings surface using reusable BBUI row and switch patterns.
//! Run with `cargo run -p bbui --example settings_page`; press F6 to change theme.

use bbui::prelude::*;
use bbui::widgets::{WidgetAction, WidgetActionKind, WidgetActionQueue, WidgetEvent};
use bbui_layout::{Rect, UiEdges};
use bbui_render::{ClipRect, Primitive, UiPaint};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 960.0;
const HEIGHT: f32 = 620.0;

#[cfg(test)]
#[path = "settings_page/capture.rs"]
mod capture;

fn stepper(label: &str, value: f64, min: f64, max: f64, step: f64) -> WidgetNode {
    WidgetNode::row([
        WidgetNode::button("−")
            .with_key("decrease")
            .with_accessible_name(format!("Decrease {label}"))
            .with_role("settings-stepper-button")
            .with_width(UiLength::Px(30.0))
            .with_height(UiLength::Px(27.0)),
        WidgetNode::number("", value, min, max, step)
            .with_key("value")
            .with_accessible_name(label)
            .with_width(UiLength::Px(104.0))
            .with_height(UiLength::Px(27.0)),
        WidgetNode::button("+")
            .with_key("increase")
            .with_accessible_name(format!("Increase {label}"))
            .with_role("settings-stepper-button")
            .with_width(UiLength::Px(30.0))
            .with_height(UiLength::Px(27.0)),
    ])
    .with_key("panel-width-stepper")
    .with_gap(3.0)
    .with_width(UiLength::Px(170.0))
    .with_height(UiLength::Px(28.0))
}

fn install_ui(world: &mut World) {
    let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    else {
        return;
    };
    let background = world.resource::<Theme>().background;
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(20.0),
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

    let navigation = WidgetNode::boxed([
        WidgetNode::label("SETTINGS").with_height(UiLength::Px(35.0)),
        WidgetNode::text_field("Search", "")
            .with_width(UiLength::Fill(1.0))
            .with_height(UiLength::Px(30.0)),
        WidgetNode::label("WORKSPACE").with_height(UiLength::Px(34.0)),
        WidgetNode::label("General").with_height(UiLength::Px(31.0)),
        WidgetNode::label("Appearance").with_height(UiLength::Px(31.0)),
        WidgetNode::label("Panels & Tools")
            .with_role("settings-nav-selected")
            .with_height(UiLength::Px(31.0)),
        WidgetNode::label("Editor").with_height(UiLength::Px(31.0)),
        WidgetNode::label("Keyboard").with_height(UiLength::Px(31.0)),
    ])
    .with_width(UiLength::Px(224.0))
    .with_height(UiLength::Fill(1.0))
    .with_gap(3.0)
    .with_padding(UiEdges::all(14.0));

    let content = WidgetNode::column([
        WidgetNode::row([
            WidgetNode::label("Panels & Tools")
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Px(35.0)),
            WidgetNode::button("Switch theme  F6")
                .with_key("theme-switch")
                .with_width(UiLength::Px(145.0))
                .with_height(UiLength::Px(28.0)),
        ])
        .with_gap(12.0)
        .with_height(UiLength::Px(56.0)),
        WidgetNode::settings_section(
            "PROJECT PANEL",
            [
                WidgetNode::settings_row(
                    "Project panel button",
                    "Show the project panel shortcut in the status bar.",
                    WidgetNode::settings_switch("Project panel button", true)
                        .with_key("project-panel-button"),
                ),
                WidgetNode::settings_row(
                    "Panel dock",
                    "Choose where the project panel opens.",
                    WidgetNode::dropdown("", ["Left", "Right", "Bottom"], Some(0))
                        .with_key("panel-dock")
                        .with_width(UiLength::Px(170.0))
                        .with_height(UiLength::Px(27.0)),
                ),
                WidgetNode::settings_row(
                    "Default width",
                    "Width of the panel when it first opens.",
                    stepper("Default width", 320.0, 180.0, 800.0, 10.0),
                ),
            ],
        ),
        WidgetNode::settings_section(
            "EDITOR",
            [
                WidgetNode::settings_row(
                    "Line numbers",
                    "Show line numbers beside the text buffer.",
                    WidgetNode::settings_switch("Line numbers", true).with_key("line-numbers"),
                ),
                WidgetNode::settings_row(
                    "Soft wrap",
                    "Wrap long lines at the edge of the editor.",
                    WidgetNode::settings_switch("Soft wrap", false).with_key("soft-wrap"),
                ),
            ],
        ),
    ])
    .with_gap(18.0)
    .with_width(UiLength::Fill(1.0))
    .with_height(UiLength::Fill(1.0));

    let tree = WidgetTree::new(
        WidgetNode::row([navigation, content])
            .with_gap(24.0)
            .with_width(UiLength::Fill(1.0))
            .with_height(UiLength::Fill(1.0)),
    );
    if let Err(error) = tree.spawn(world, Some(root)) {
        eprintln!("settings page setup failed: {error:?}");
    }
}

fn setup(world: &mut World) {
    world.spawn(Camera2d);
    install_ui(world);
}

fn handle_events(world: &mut World) {
    let events = world
        .resource_mut::<bbui::widgets::WidgetEventQueue>()
        .take();
    let mut theme_switch = false;
    let mut steps = Vec::new();
    for event in events {
        let WidgetEvent::Activated { target } = event else {
            continue;
        };
        let key = world.get::<UiKey>(target).map(|key| key.0.clone());
        match key.as_deref() {
            Some("theme-switch") => theme_switch = true,
            Some("decrease" | "increase") => {
                let parent = world
                    .get::<bbui_core::UiParent>(target)
                    .map(|parent| parent.0);
                if let Some(parent) = parent {
                    let mut query = world.query::<(Entity, &UiKey, &bbui_core::UiParent)>();
                    if let Some((field, _, _)) = query
                        .iter(world)
                        .find(|(_, key, p)| p.0 == parent && key.0 == "value")
                    {
                        steps.push((
                            field,
                            if key.as_deref() == Some("increase") {
                                1
                            } else {
                                -1
                            },
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    for (field, direction) in steps {
        world
            .resource_mut::<WidgetActionQueue>()
            .push(WidgetAction::new(
                field,
                WidgetActionKind::StepNumber(direction),
            ));
    }
    if theme_switch
        || world
            .resource::<ButtonInput<KeyCode>>()
            .just_pressed(KeyCode::F6)
    {
        let next = match world.resource::<Theme>().kind {
            ThemeKind::Dark => ThemeKind::Light,
            ThemeKind::Light => ThemeKind::Dark,
        };
        let theme = Theme::new(next);
        let background = theme.background;
        *world.resource_mut::<Theme>() = theme;
        let mut roots = world.query_filtered::<&mut UiPaint, With<UiLayoutRoot>>();
        for mut paint in roots.iter_mut(world) {
            if let Primitive::RoundedRect { color, .. } = &mut paint.0 {
                *color = background;
            }
        }
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Settings Page".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, handle_events.after(UiSystems::Widgets))
        .run();
}
