//! cargo run -p bbui_lcars --example console
#[path = "console/archive.rs"]
mod archive;
#[path = "console/controls.rs"]
mod controls;
#[path = "console/diagnostics.rs"]
mod diagnostics;
#[path = "console/geometry.rs"]
mod geometry;
#[path = "console/operations.rs"]
mod operations;
#[path = "console/telemetry.rs"]
mod telemetry;
use bbui::prelude::*;
use bbui_layout::{
    Rect, UiEdges,
    UiLength::{Fill, Px},
};
use bbui_lcars::{LcarsPlugin, LcarsTheme, TextRole};
use bbui_widgets::{AlertSeverity, DataField, NumericGrid, StatusIndicator};
use bbui_widgets::{
    CheckboxGroupState, ToggleGroupState, WidgetEvent, WidgetEventQueue, WidgetValue,
};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 600;
#[derive(Component, Clone, Debug, PartialEq)]
struct ControlId(String);

#[derive(Resource)]
struct Station {
    theme: LcarsTheme,
    pages: ToggleGroupState<&'static str>,
    channels: CheckboxGroupState<&'static str>,
}

impl Station {
    fn new() -> Result<Self> {
        let pages = ToggleGroupState::new(
            [
                ("survey".into(), "SURVEY"),
                ("relay".into(), "RELAY"),
                ("power".into(), "POWER"),
                ("archive".into(), "ARCHIVE"),
            ],
            ["survey".into()],
            false,
        )
        .map_err(|err| format!("{err:?}"))?;
        let channels = CheckboxGroupState::new(
            [
                ("short".into(), "SHORT RANGE"),
                ("long".into(), "LONG RANGE"),
                ("passive".into(), "PASSIVE"),
            ],
            ["short".into(), "passive".into()],
        )
        .map_err(|err| format!("{err:?}"))?;
        Ok(Self {
            theme: LcarsTheme::default(),
            pages,
            channels,
        })
    }

    fn view(&self) -> WidgetTree {
        let theme = &self.theme;
        let header = WidgetNode::row([
            theme
                .plate(theme.label(TextRole::Plate, "47-0207"))
                .with_padding(UiEdges {
                    top: 21.,
                    left: 44.,
                    ..UiEdges::ZERO
                }),
            WidgetNode::column([]).with_width(Fill(1.)),
            theme
                .label(TextRole::Title, "LCARS SCIENCE OPERATIONS")
                .with_width(Px(296.)),
        ])
        .with_height(Px(60.));
        // Five successive samples for each sensor bank. Fixed-width fields keep
        // the channels aligned even when a sample contains leading zeroes.
        let summary = theme.numeric_grid(&NumericGrid {
            widths: [5, 4, 3],
            banks: &[
                [
                    [12085, 8368, 2],
                    [10235, 8365, 3],
                    [201, 6879, 4],
                    [83, 91, 3],
                    [38, 83, 1],
                ],
                [
                    [568, 200, 568],
                    [389, 93, 989],
                    [625, 86, 635],
                    [8, 63, 0],
                    [3, 83, 5],
                ],
                [
                    [8368, 200, 368],
                    [8365, 8365, 5],
                    [8545, 6365, 6],
                    [983, 983, 8],
                    [83, 833, 5],
                ],
                [
                    [8368, 71, 21],
                    [8285, 66, 13],
                    [8365, 93, 27],
                    [91, 58, 35],
                    [38, 51, 18],
                ],
                [
                    [26183, 8368, 9],
                    [77893, 3585, 5],
                    [8365, 8599, 3],
                    [4383, 535, 3],
                    [2558, 831, 3],
                ],
                [
                    [558, 200, 568],
                    [938, 768, 365],
                    [365, 585, 5],
                    [83, 63, 25],
                    [63, 83, 88],
                ],
            ],
        });
        let summary = theme.readouts(
            summary,
            theme.trailing_readout("COMMAND AUTHORIZATION   SEQ  337-293", theme.readout, 245.),
        );
        let rail = WidgetNode::column(self.pages.options().iter().map(|(id, name)| {
            let selected = self.pages.pressed().contains(id);
            let compact = matches!(id.as_str(), "relay" | "archive");
            let button = WidgetNode::button("")
                .with_key(id)
                .with_component(ControlId(id.clone()));
            theme
                .rail_key(button, name, selected, compact)
                .with_key(id)
                .with_height(Fill(if compact { 0.65 } else { 1.35 }))
        }))
        .with_gap(theme.geometry.gap());
        let (title, record, status, detail) = match self.pages.pressed().first().map(String::as_str)
        {
            Some("survey") => (
                "SECTOR SURVEY",
                "SECTOR 04.17   /   GRID 127-08",
                "SCAN IN PROGRESS",
                "AZIMUTH   127.8     ELEVATION   04.2     RANGE   16.2 AU",
            ),
            Some("relay") => (
                "RELAY STATUS",
                "RELAY NODE 034",
                "UPLINK STABLE",
                "BUFFER   28%     SIGNAL MARGIN   12 DB",
            ),
            Some("power") => (
                "POWER DISTRIBUTION",
                "SENSOR BUS 07",
                "LOAD BALANCED",
                "PRIMARY   84%     RESERVE   96%",
            ),
            Some("archive") => (
                "ARCHIVE INDEX",
                "SURVEY RECORDS",
                "INDEX AVAILABLE",
                "RECORDS   0248     LAST SYNC   08:20",
            ),
            _ => (
                "STANDBY",
                "NO ACTIVE SYSTEM",
                "AWAITING SELECTION",
                "SELECT A SYSTEM ON THE LEFT RAIL",
            ),
        };
        let channels = WidgetNode::row(self.channels.options().iter().map(|(id, name)| {
            let checked = self.channels.checked().contains(id);
            theme
                .channel_key(name, checked)
                .with_key(id)
                .with_component(ControlId(id.clone()))
        }))
        .with_gap(8.);
        let body = WidgetNode::column([
            WidgetNode::column([
                theme.data_field(DataField {
                    label: "FUNCTION SELECT",
                    value: title,
                    unit: None,
                }),
                theme.data_field(DataField {
                    label: "REFERENCE ID",
                    value: record,
                    unit: None,
                }),
            ])
            .with_gap(0.),
            theme.label(TextRole::Report, detail),
            WidgetNode::column([
                theme.status_indicator(StatusIndicator {
                    label: status,
                    severity: AlertSeverity::Success,
                    live: true,
                }),
                theme.label(
                    TextRole::Substatus,
                    format!(
                        "SENSOR CHANNELS   -   {:02} ONLINE",
                        self.channels.checked().len()
                    ),
                ),
                channels,
            ])
            .with_gap(3.),
            WidgetNode::column([]).with_height(Fill(1.)),
            theme.trailing_readout("SCIENCE STATION   07", theme.palette.lower, 140.),
        ])
        .with_gap(14.)
        .with_height(Fill(1.));
        WidgetTree::new(
            theme
                .console(header, summary, rail, body)
                .with_padding(UiEdges {
                    left: 8.,
                    right: 20.,
                    top: 16.,
                    bottom: 8.,
                })
                .with_width(Fill(1.))
                .with_height(Fill(1.)),
        )
    }
}

#[derive(Resource)]
struct PanelRoot(Entity);

fn install(world: &mut World) -> Result {
    let window = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)?;
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode::default(),
            UiLayoutRoot::new(window, Rect::new(0., 0., WIDTH as f32, HEIGHT as f32), 1.),
        ))
        .id();
    if let Some(mode) = std::env::args().find(|arg| {
        matches!(
            arg.as_str(),
            "--geometry"
                | "--telemetry"
                | "--controls"
                | "--archive"
                | "--operations"
                | "--diagnostics"
        )
    }) {
        let gallery = match mode.as_str() {
            "--operations" => {
                world.init_resource::<operations::Operations>();
                operations::gallery()
            }
            "--diagnostics" => {
                world.init_resource::<diagnostics::Diagnostics>();
                world.resource::<diagnostics::Diagnostics>().gallery()
            }
            "--archive" => {
                world.init_resource::<archive::Filters>();
                archive::gallery()
            }
            "--controls" => controls::gallery(),
            "--geometry" => geometry::gallery(),
            _ => telemetry::gallery(),
        }?;
        let panel = gallery
            .spawn(world, Some(root))
            .map_err(|e| format!("{e:?}"))?;
        world.insert_resource(PanelRoot(panel));
        return Ok(());
    }
    let station = Station::new()?;
    let panel = station
        .view()
        .spawn(world, Some(root))
        .map_err(|e| format!("{e:?}"))?;
    world.insert_resource(PanelRoot(panel));
    world.insert_resource(station);
    Ok(())
}

fn update_station(world: &mut World) -> Result {
    if world.contains_resource::<diagnostics::Diagnostics>() {
        return diagnostics::update(world);
    }
    if world.contains_resource::<operations::Operations>() {
        return operations::update(world);
    }
    if world.resource::<WidgetEventQueue>().is_empty() {
        return Ok(());
    }
    if world.contains_resource::<archive::Filters>() {
        return archive::update(world);
    }
    if !world.contains_resource::<Station>() {
        return controls::feedback(world);
    }
    let mut dirty = false;
    for event in world.resource_mut::<WidgetEventQueue>().take() {
        let (target, checked) = match event {
            WidgetEvent::Activated { target } => (target, None),
            WidgetEvent::ValueChanged {
                target,
                after: WidgetValue::Bool(value),
                ..
            } => (target, Some(value)),
            _ => continue,
        };
        let Some(ControlId(id)) = world.get::<ControlId>(target).cloned() else {
            continue;
        };
        let mut station = world.resource_mut::<Station>();
        if let Some(value) = checked {
            station
                .channels
                .set_checked(&id, value)
                .map_err(|e| format!("{e:?}"))?;
        } else {
            station.pages.press(&id).map_err(|e| format!("{e:?}"))?;
        }
        dirty = true;
    }
    if dirty {
        let root = world.resource::<PanelRoot>().0;
        world
            .resource::<Station>()
            .view()
            .reconcile(world, root)
            .map_err(|e| format!("{e:?}"))?;
    }
    Ok(())
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "LCARS / Science operations".into(),
                resolution: WindowResolution::new(WIDTH, HEIGHT),
                ..default()
            }),
            ..default()
        }))
        .add_plugins((BbuiPlugin, LcarsPlugin))
        .add_systems(
            Startup,
            (
                |mut commands: Commands| {
                    commands.spawn(Camera2d);
                },
                install,
            ),
        )
        .add_systems(Last, (operations::modal, update_station).chain())
        .run();
}

#[cfg(test)]
#[path = "console/capture.rs"]
mod capture;

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_widgets::{
        WidgetAction, WidgetActionKind, WidgetActionQueue, actions::apply_widget_actions,
    };

    #[test]
    fn keyed_controls_survive_page_and_channel_changes() -> Result {
        let mut world = World::new();
        world.init_resource::<Theme>();
        world.init_resource::<WidgetActionQueue>();
        world.init_resource::<WidgetEventQueue>();
        world.spawn(PrimaryWindow);
        install(&mut world)?;
        let controls = world
            .query::<(Entity, &ControlId)>()
            .iter(&world)
            .map(|(entity, id)| (id.0.clone(), entity))
            .collect::<std::collections::HashMap<_, _>>();
        assert_eq!(controls.len(), 7);
        for (id, action) in [
            ("relay", WidgetActionKind::Activate),
            ("long", WidgetActionKind::SetBool(true)),
        ] {
            world
                .resource_mut::<WidgetActionQueue>()
                .push(WidgetAction::new(controls[id], action));
            apply_widget_actions(&mut world);
            update_station(&mut world)?;
        }
        let station = world.resource::<Station>();
        assert_eq!(station.pages.pressed(), ["relay"]);
        assert_eq!(station.channels.checked(), ["short", "passive", "long"]);
        let long = controls["long"];
        let assert_channel = |world: &World, expected: bool| {
            let Some(checkbox) = world.get::<bbui_widgets::Checkbox>(long) else {
                return Err("missing native checkbox");
            };
            assert_eq!(checkbox.is_checked(), expected);
            assert_eq!(
                checkbox.label.split_whitespace().last(),
                Some(if expected { "ON" } else { "OFF" })
            );
            Ok(())
        };
        assert_channel(&world, true)?;
        world
            .resource_mut::<WidgetActionQueue>()
            .push(WidgetAction::new(long, WidgetActionKind::Toggle));
        apply_widget_actions(&mut world);
        update_station(&mut world)?;
        assert_channel(&world, false)?;
        assert_eq!(
            world.resource::<Station>().channels.checked(),
            ["short", "passive"]
        );
        for (id, entity) in controls {
            assert_eq!(world.get::<ControlId>(entity), Some(&ControlId(id)));
        }
        Ok(())
    }
}
