//! A retained console. Page switches leave editors and virtualized views mounted.
use super::*;
use bbui_lcars::{AlertMode, LcarsPreset};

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
pub(super) const STATIONS: [(Page, &str, &str); 7] = [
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
#[derive(Component, Clone, Debug, PartialEq)]
struct Rail;

#[derive(Component, Clone, Debug, PartialEq)]
struct StationPanel(Page, LcarsPreset, AlertMode, PanelLayout);

#[derive(Clone, Copy, Debug, PartialEq)]
struct PanelLayout {
    compact: bool,
    short: bool,
}

fn panel_layout([w, h]: [u32; 2]) -> PanelLayout {
    let compact = w < 796;
    let inset = if w >= 960 { 16 } else { 60 };
    PanelLayout {
        compact,
        short: !compact && h < 600 + inset,
    }
}

fn navigation(world: &World) -> Result<(WidgetNode, String)> {
    let deck = world.resource::<Deck>();
    let diag = world.resource::<diagnostics::Diagnostics>();
    let t = diag.theme();
    let [w, _] = deck.size;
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
    let current = STATIONS
        .iter()
        .find(|s| s.0 == deck.page)
        .ok_or("unknown page")?
        .1;
    Ok((
        rail.with_component(Rail).with_theme_scope(t.scope()),
        format!("{current} / {status}"),
    ))
}

fn panel(world: &World, page: Page) -> Result<WidgetNode> {
    let deck = world.resource::<Deck>();
    let diag = world.resource::<diagnostics::Diagnostics>();
    let t = diag.theme();
    let layout = panel_layout(deck.size);
    let compact = layout.compact;
    let (_, name, id) = STATIONS
        .iter()
        .find(|s| s.0 == page)
        .ok_or("unknown page")?;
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
    // Let the layout pass track individual pixels. Reconcile the declaration
    // only when the column arrangement or density actually changes.
    let mut panel = tree.root.with_width(Fill(1.)).with_height(Fill(1.));
    if let Some(node) = &mut panel.layout {
        node.min_size = [Some(min_width), Some(min_height)];
    }
    if layout.short && page != Science {
        panel = panel
            .with_padding(UiEdges {
                left: 16.,
                right: 16.,
                top: 4.,
                bottom: 4.,
            })
            .with_gap(5.);
    }
    Ok(WidgetNode::scroll([panel])
        .with_key(format!("station-{id}"))
        .with_component(StationPanel(page, diag.preset, diag.mode, layout))
        .with_theme_scope(t.scope())
        .with_accessible_name(*name)
        .with_width(Fill(1.))
        .with_height(Fill(1.)))
}

fn view(world: &World) -> Result<WidgetTree> {
    let side = world.resource::<Deck>().size[0] >= 960;
    let t = world.resource::<diagnostics::Diagnostics>().theme();
    let (rail, name) = navigation(world)?;
    let panels = STATIONS
        .into_iter()
        .map(|(page, _, _)| panel(world, page))
        .collect::<Result<Vec<_>>>()?;
    let body = WidgetNode::overlay(panels)
        .with_width(Fill(1.))
        .with_height(Fill(1.));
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
            .with_accessible_name(name)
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
    show_station(world, page);
    Ok(())
}
// Visibility belongs to the host so reconciling a resized declaration cannot
// restore a stale active station. Only the two changed panels invalidate layout.
fn show_station(world: &mut World, page: Page) {
    for (panel, mut visible) in world
        .query::<(&StationPanel, &mut UiVisible)>()
        .iter_mut(world)
    {
        visible.set_if_neq(UiVisible(panel.0 == page));
    }
}

// Scope colors to the rail and each station. Hidden screens catch up on entry.
pub(super) fn refresh_active(world: &mut World, force: bool) -> Result {
    let page = world.resource::<Deck>().page;
    let (target, previous) = world
        .query::<(Entity, &StationPanel)>()
        .iter(world)
        .find(|(_, p)| p.0 == page)
        .ok_or("missing station")?;
    let diag = world.resource::<diagnostics::Diagnostics>();
    if force
        || previous.3 != panel_layout(world.resource::<Deck>().size)
        || (previous.1, previous.2) != (diag.preset, diag.mode)
    {
        let theme = diag.theme();
        world.resource_mut::<Station>().theme = theme;
        WidgetTree::new(panel(world, page)?)
            .reconcile(world, target)
            .map_err(|e| format!("{e:?}"))?;
    }
    let (rail, name) = navigation(world)?;
    let entity = world.query_filtered::<Entity, With<Rail>>().single(world)?;
    WidgetTree::new(rail)
        .reconcile(world, entity)
        .map_err(|e| format!("{e:?}"))?;
    let root = world.resource::<PanelRoot>().0;
    world
        .entity_mut(root)
        .insert(bbui_core::UiAccessibleName(name));
    show_station(world, page);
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
// Resolve breakpoints before layout and hit testing, so this frame uses the
// same geometry as the camera viewport. Leave routed input in Last.
pub(super) fn resize(world: &mut World) -> Result {
    let deck = world.resource::<Deck>();
    let dimensions = size(world, deck.window);
    if deck.size != dimensions {
        let active = deck.page;
        let mut deck = world.resource_mut::<Deck>();
        // Only crossing a rail layout boundary changes the outer tree.
        let rail_layout = |width: u32| (width >= 960, width < 580);
        let previous = panel_layout(deck.size);
        let rebuild_shell = rail_layout(deck.size[0]) != rail_layout(dimensions[0]);
        deck.size = dimensions;
        if rebuild_shell {
            rebuild(world)?;
            show_station(world, active);
        } else if previous != panel_layout(dimensions) {
            refresh_active(world, false)?;
        }
    }
    Ok(())
}

pub(super) fn update(world: &mut World) -> Result {
    let deck = world.resource::<Deck>();
    let active = deck.page;
    let window = deck.window;
    if world.resource::<WidgetEventQueue>().is_empty()
        && active != Diagnostics
        && active != Operations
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
    if active != next {
        world.resource_mut::<Deck>().page = next;
        refresh_active(world, false)?;
        if world.contains_resource::<UiFocus>() {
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
    fn navigation_and_rebuild_keep_one_visible_station_and_its_name() -> Result {
        let mut world = setup()?;
        for (next, name, _) in STATIONS {
            page(&mut world, next)?;
            for refresh in [false, true] {
                if refresh {
                    rebuild(&mut world)?;
                }
                let root = world.resource::<PanelRoot>().0;
                assert_eq!(
                    world.get::<bbui_core::UiAccessibleName>(root).unwrap().0,
                    format!("{name} / NORMAL")
                );
                let shown: Vec<_> = world
                    .query::<(&StationPanel, &UiVisible)>()
                    .iter(&world)
                    .filter(|(_, visible)| visible.0)
                    .map(|(panel, _)| panel.0)
                    .collect();
                assert_eq!(shown, [next]);
            }
        }
        Ok(())
    }

    #[test]
    fn stations_pick_up_pending_theme_before_they_become_visible() -> Result {
        let mut world = setup()?;
        page(&mut world, Diagnostics)?;
        let mut diag = world.resource_mut::<diagnostics::Diagnostics>();
        diag.preset = LcarsPreset::Voyager;
        diag.mode = AlertMode::Red;
        let expected = diag.theme();
        refresh_active(&mut world, true)?;
        for (next, _, _) in STATIONS {
            page(&mut world, next)?;
            for (id, panel, visible) in world
                .query::<(Entity, &StationPanel, &UiVisible)>()
                .iter(&world)
            {
                assert_eq!(visible.0, panel.0 == next);
                if visible.0 {
                    assert_eq!(
                        bbui_style::theme_tokens_for_entity::<LcarsTheme>(&world, id),
                        Some(&expected)
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn resize_defers_hidden_layout_until_navigation() -> Result {
        let mut world = setup()?;
        let window = world.resource::<Deck>().window;
        let initial = panel_layout(world.resource::<Deck>().size);
        let panel_size = |world: &mut World, page: Page| {
            world
                .query::<&StationPanel>()
                .iter(world)
                .find(|panel| panel.0 == page)
                .map(|panel| panel.3)
        };
        world
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(1024., 580.);
        resize(&mut world)?;
        assert_eq!(
            panel_size(&mut world, Science),
            Some(panel_layout([1024, 580]))
        );
        assert_eq!(panel_size(&mut world, Archive), Some(initial));
        page(&mut world, Archive)?;
        assert_eq!(
            panel_size(&mut world, Archive),
            Some(panel_layout([1024, 580]))
        );
        // Crossing the compact content breakpoint leaves the top rail in place.
        for width in [820, 740, 560, 1000] {
            world
                .get_mut::<Window>(window)
                .unwrap()
                .resolution
                .set(width as f32, 720.);
            resize(&mut world)?;
            assert_eq!(
                panel_size(&mut world, Archive),
                Some(panel_layout([width, 720]))
            );
        }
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
        resize(&mut world)?;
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
