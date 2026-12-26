//! A retained console. Page switches leave editors and virtualized views mounted.
use super::*;
use bbui_lcars::AlertMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Component)]
pub(super) enum Page {
    Science,
    Controls,
    Archive,
    Operations,
    Telemetry,
    Diagnostics,
    Geometry,
}
use Page::*;
const STATIONS: [(Page, &str, &str); 7] = [
    (Science, "SCIENCE", "--science"),
    (Controls, "CONTROL", "--controls"),
    (Archive, "ARCHIVE", "--archive"),
    (Operations, "OPS", "--operations"),
    (Telemetry, "LEVELS", "--telemetry"),
    (Diagnostics, "SCAN", "--diagnostics"),
    (Geometry, "LAYOUT", "--geometry"),
];

#[derive(Resource)]
pub(super) struct Deck {
    pub(super) page: Page,
    window: Entity,
    size: [u32; 2],
}
fn size(world: &World, window: Entity) -> [u32; 2] {
    world
        .get::<Window>(window)
        .map_or([800, 600], |w| [w.width() as u32, w.height() as u32])
}
pub(super) fn columns(a: WidgetNode, b: WidgetNode, compact: bool) -> WidgetNode {
    if compact {
        // Retain the same container identity and focus order across breakpoints.
        WidgetNode::row([
            a.with_width(Fill(1.)).with_height(Fill(1.)),
            b.with_width(Fill(1.)).with_height(Fill(1.)),
        ])
        .with_layout(UiLayoutNode::column(0.))
    } else {
        WidgetNode::row([a, b])
    }
}
fn view(world: &World) -> Result<WidgetTree> {
    let deck = world.resource::<Deck>();
    let diag = world.resource::<diagnostics::Diagnostics>();
    let t = diag.theme();
    let [w, h] = deck.size;
    let side = w >= 960;
    let compact = w < 796;
    let nav = STATIONS.map(|(page, name, id)| {
        let active = page == deck.page;
        let name = if compact {
            match page {
                Controls => "CTRL",
                Science => "SCI",
                Archive => "LOG",
                Telemetry => "PWR",
                Geometry => "GRID",
                _ => name,
            }
        } else {
            name
        };
        let caption = if active {
            format!("> {name}")
        } else {
            name.into()
        };
        t.station_button(&caption, active, side)
            .with_accessible_name(id.trim_start_matches('-'))
            .with_key(id)
            .with_component(page)
    });
    let status = match diag.mode {
        AlertMode::Normal => "NORMAL",
        AlertMode::Red => "RED ALERT",
        AlertMode::Yellow => "YELLOW ALERT",
    };
    let rail = if side {
        WidgetNode::column(nav)
            .with_child(
                WidgetNode::column([])
                    .with_rect_fill(t.palette.upper, 0.)
                    .with_height(Fill(1.)),
            )
            .with_child(
                t.label_in(TextRole::Readout, status, t.highlight)
                    .with_live_region(UiLiveRegion::polite().atomic()),
            )
            .with_child(t.rail([(t.selected, Fill(1.)), (t.palette.lower, Px(28.))]))
            .with_gap(t.geometry.gap())
            .with_width(Px(126.))
            .with_height(Fill(1.))
    } else if w < 580 {
        WidgetNode::grid(4, nav)
            .with_width(Fill(1.))
            .with_height(Px(76.))
            .with_gap(4.)
    } else {
        WidgetNode::column(nav)
            .with_layout(UiLayoutNode::row(4.))
            .with_width(Fill(1.))
            .with_height(Px(36.))
    };
    let rail = rail.with_key("stations").with_accessible_name("Stations");
    let mut panels = Vec::new();
    for (page, name, id) in STATIONS {
        let tree = match page {
            Science => world.resource::<Station>().layout(compact),
            Controls => controls::view(t.clone(), compact)?,
            Archive => archive::view(t.clone(), compact)?,
            Operations => operations::view(
                t.clone(),
                compact,
                world.resource::<operations::Operations>().pages,
                diag.mode,
            )?,
            Telemetry => telemetry::view(t.clone())?,
            Diagnostics => diag.view(compact)?,
            Geometry => geometry::view(t.clone(), diag.mode == AlertMode::Normal)?,
        };
        let (min_width, min_height) = match page {
            Archive if compact => (540., 1050.),
            Diagnostics | Operations if compact => (560., 960.),
            Controls if compact => (600., 800.),
            _ if compact => (604., 600.),
            _ => (780., 540.),
        };
        let width = (w as f32 - if side { 150. } else { 16. }).max(min_width);
        let height = (h as f32
            - if side {
                16.
            } else if w < 580 {
                100.
            } else {
                60.
            })
        .max(min_height);
        let mut panel = tree.root.with_width(Px(width)).with_height(Px(height));
        if height < 600. && page != Science {
            panel = panel
                .with_padding(UiEdges {
                    left: 16.,
                    right: 16.,
                    top: 4.,
                    bottom: 4.,
                })
                .with_gap(5.);
        }
        panels.push(
            WidgetNode::scroll([panel])
                .with_key(format!("station-{id}"))
                .with_component(UiVisible(deck.page == page))
                .with_accessible_name(name)
                .with_width(Fill(1.))
                .with_height(Fill(1.)),
        );
    }
    let body = WidgetNode::overlay(panels)
        .with_width(Fill(1.))
        .with_height(Fill(1.));
    let current = STATIONS
        .iter()
        .find(|s| s.0 == deck.page)
        .ok_or("unknown page")?
        .1;
    let layout = if side {
        UiLayoutNode::row(8.)
    } else {
        UiLayoutNode::column(8.)
    };
    Ok(WidgetTree::new(
        WidgetNode::column([rail, body])
            .with_layout(layout)
            .with_padding(UiEdges::all(8.))
            .with_width(Fill(1.))
            .with_height(Fill(1.))
            .with_accessible_name(format!("{current} / {status}"))
            .with_theme_scope(t.scope())
            .with_rect_fill(t.palette.background, 0.),
    ))
}

pub(super) fn install(world: &mut World) -> Result {
    let window = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)?;
    let size = size(world, window);
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode::default(),
            UiLayoutRoot::new(
                window,
                Rect::new(0., 0., size[0] as f32, size[1] as f32),
                1.,
            ),
        ))
        .id();
    let page = std::env::args()
        .find_map(|arg| STATIONS.iter().find(|s| s.2 == arg).map(|s| s.0))
        .unwrap_or(Science);
    world.insert_resource(Deck { window, page, size });
    world.init_resource::<Time>();
    world.init_resource::<diagnostics::Diagnostics>();
    world.init_resource::<archive::Filters>();
    world.init_resource::<operations::Operations>();
    let mut station = Station::new()?;
    station.theme = world.resource::<diagnostics::Diagnostics>().theme();
    world.insert_resource(station);
    let panel = view(world)?
        .spawn(world, Some(root))
        .map_err(|e| format!("{e:?}"))?;
    world.insert_resource(PanelRoot(panel));
    Ok(())
}
pub(super) fn rebuild(world: &mut World) -> Result {
    let theme = world.resource::<diagnostics::Diagnostics>().theme();
    world.resource_mut::<Station>().theme = theme;
    let panel = world.resource::<PanelRoot>().0;
    view(world)?
        .reconcile(world, panel)
        .map_err(|e| format!("{e:?}"))?;
    Ok(())
}
pub(super) fn update(world: &mut World) -> Result {
    let deck = world.resource::<Deck>();
    let active = deck.page;
    let window = deck.window;
    let dimensions = size(world, window);
    if world.resource::<WidgetEventQueue>().is_empty()
        && active != Diagnostics
        && active != Operations
        && deck.size == dimensions
    {
        return Ok(());
    }
    let mut next = active;
    let events = world.resource_mut::<WidgetEventQueue>().take();
    let mut keep = Vec::new();
    for event in events {
        if let WidgetEvent::Activated { target } = event {
            if let Some(page) = world.get::<Page>(target) {
                next = *page;
                continue;
            }
            if active == Science
                && let Some(ControlId(id)) = world.get::<ControlId>(target)
            {
                next = match id.as_str() {
                    "archive" => Archive,
                    "relay" => Controls,
                    "power" => Telemetry,
                    _ => Science,
                };
            }
        }
        keep.push(event);
    }
    world.resource_mut::<WidgetEventQueue>().0 = keep;
    match active {
        Science => science(world)?,
        Operations => operations::update(world)?,
        Diagnostics => diagnostics::update(world)?,
        Archive => archive::update(world)?,
        Controls => controls::feedback(world)?,
        _ => world.resource_mut::<WidgetEventQueue>().0.clear(),
    }
    if active != next || world.resource::<Deck>().size != dimensions {
        let mut deck = world.resource_mut::<Deck>();
        deck.page = next;
        deck.size = dimensions;
        rebuild(world)?;
        if active != next && world.contains_resource::<UiFocus>() {
            let key = world
                .query::<(Entity, &Page)>()
                .iter(world)
                .find(|(_, p)| **p == next)
                .map(|(id, _)| id);
            let mut focus = world.resource_mut::<UiFocus>();
            focus.state_mut(window).focused = key;
            focus.set_active(window);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_widgets::{
        DataTable, TextField, WidgetAction, WidgetActionKind, WidgetActionQueue,
        actions::apply_widget_actions,
    };
    fn setup() -> Result<World> {
        let mut world = World::new();
        world.init_resource::<Theme>();
        world.init_resource::<UiFocus>();
        world.init_resource::<WidgetEventQueue>();
        world.init_resource::<WidgetActionQueue>();
        world.spawn((Window::default(), PrimaryWindow));
        install(&mut world)?;
        Ok(world)
    }
    fn page(world: &mut World, page: Page) -> Result {
        let key = world
            .query::<(Entity, &Page)>()
            .iter(world)
            .find(|(_, p)| **p == page)
            .ok_or("missing key")?
            .0;
        world
            .resource_mut::<WidgetActionQueue>()
            .push(WidgetAction::new(key, WidgetActionKind::Activate));
        apply_widget_actions(world);
        update(world)?;
        assert_eq!(world.resource::<Deck>().page, page);
        Ok(())
    }
    #[test]
    fn switching_stations_and_resizing_preserves_edits_and_selection() -> Result {
        let mut world = setup()?;
        let editor = world
            .query_filtered::<Entity, With<TextField>>()
            .single(&world)?;
        assert!(!bbui_core::is_interactable(&world, editor));
        page(&mut world, Archive)?;
        assert!(bbui_core::is_interactable(&world, editor));
        world
            .resource_mut::<WidgetActionQueue>()
            .push(WidgetAction::new(
                editor,
                WidgetActionKind::InsertText("vega".into()),
            ));
        apply_widget_actions(&mut world);
        update(&mut world)?;
        let mut table = world.query::<&mut DataTable>().single_mut(&mut world)?;
        assert_eq!(table.rows.len(), 16);
        table.select(14, false, false);
        table.scroll_rows = 4;
        page(&mut world, Diagnostics)?;
        let window = world.resource::<Deck>().window;
        world
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(640., 960.);
        world.resource_mut::<diagnostics::Diagnostics>().mode = AlertMode::Red;
        update(&mut world)?;
        assert!(!bbui_core::is_interactable(&world, editor));
        page(&mut world, Archive)?;
        let table = world.query::<&DataTable>().single(&world)?;
        assert_eq!(
            (table.rows.len(), table.selection.active, table.scroll_rows),
            (16, Some(14), 4)
        );
        assert!(bbui_core::is_interactable(&world, editor));
        Ok(())
    }

    #[test]
    #[ignore = "run explicitly to measure the host update cost"]
    fn measure_diagnostic_updates() -> Result {
        let mut world = setup()?;
        page(&mut world, Diagnostics)?;
        for fps in [60, 120] {
            let mut samples = Vec::new();
            for _ in 0..fps * 4 {
                world
                    .resource_mut::<Time>()
                    .advance_by(std::time::Duration::from_secs_f64(1. / fps as f64));
                let start = std::time::Instant::now();
                update(&mut world)?;
                samples.push(start.elapsed().as_micros());
            }
            samples.sort_unstable();
            println!(
                "{fps} Hz host update: median {} us, p95 {} us",
                samples[samples.len() / 2],
                samples[samples.len() * 95 / 100]
            );
        }
        Ok(())
    }
}
