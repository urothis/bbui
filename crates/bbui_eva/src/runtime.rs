//! Package-owned input and retained paint scheduling.

use crate::charts::EvaChart;
use crate::connectors::{self, ConnectorWiringPaint, EvaConnectors};
use crate::flow::{self, EvaLogicFlow, FlowBasePaint};
use crate::system_map::{self, EvaSystemMap, MapBasePaint};
use crate::{
    HexFieldClicked, cards::EvaShowCard, disclosures::EvaDisclosure, hex_field, input, intrusion,
    paint, signals, solenoid, telemetry, waveform,
};
use bbui_core::{
    UiChildren, UiComponentSummaryCache, UiEnabled, UiFocus, UiNode, UiParent, UiSystems, UiVisible,
};
use bbui_layout::UiLayoutResult;
#[cfg(test)]
use bbui_render::DisplayList;
use bbui_render::UiPaint;
use bbui_style::UiThemeScope;
use bbui_widgets::{Panel, SwitchRoleRegistry, WidgetRegistrationExt};
use bevy::prelude::*;
use bevy_ecs::{
    change_detection::Tick,
    component::ComponentId,
    prelude::{Added, Changed, Or},
};

/// Registers themed widgets and their retained input and paint systems.
pub struct EvaPlugin;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum EvaViewSet {
    Widgets,
    Connectors,
    Flow,
    Map,
}

fn has_eva_views<T: Component>(views: Query<(), With<T>>, removed: RemovedComponents<T>) -> bool {
    !views.is_empty() || !removed.is_empty()
}

#[expect(
    clippy::type_complexity,
    reason = "Bevy filters package-owned direct paint by marker and change ticks"
)]
fn eva_widget_work(
    world: &World,
    active_motion: Query<(), With<connectors::ConnectorAnimating>>,
    direct_paint: Query<
        (),
        (
            With<crate::gpu_paint::EvaDirectPaint>,
            Or<(Added<crate::gpu_paint::EvaDirectPaint>, Changed<UiPaint>)>,
        ),
    >,
) -> bool {
    let Some(gate) = world
        .get_resource::<EvaPaintSummaryGate>()
        .filter(|gate| gate.initialized)
    else {
        return true;
    };
    let routed = world
        .get_resource::<bbui_core::UiRoutedEvents>()
        .is_some_and(|events| !events.events.is_empty());
    let proxy_events = world
        .get_resource::<Messages<bbui_core::AccessibleProxyAction>>()
        .is_some_and(|events| !events.is_empty());
    let now = world.read_change_tick();
    let changed = gate.summary.changed_since_readonly(world, gate.last)
        || world
            .get_resource_change_ticks::<UiFocus>()
            .is_some_and(|ticks| ticks.is_changed(gate.last, now))
        || world
            .get_resource_change_ticks::<bbui_style::Theme>()
            .is_some_and(|ticks| ticks.is_changed(gate.last, now));
    let has_direct_paint = world
        .component_id::<crate::gpu_paint::EvaDirectPaint>()
        .and_then(|component| world.storages().sparse_sets.get(component))
        .is_some_and(|paints| !paints.is_empty());
    let removed = [
        world.component_id::<UiNode>(),
        world.component_id::<UiEnabled>(),
        world.component_id::<UiLayoutResult>(),
        world.component_id::<UiVisible>(),
        world.component_id::<UiParent>(),
        world.component_id::<UiChildren>(),
        world.component_id::<UiThemeScope>(),
        world.component_id::<crate::gpu_paint::EvaDirectPaint>(),
        world.component_id::<UiPaint>(),
        world.component_id::<EvaConnectors>(),
        world.component_id::<EvaLogicFlow>(),
        world.component_id::<EvaSystemMap>(),
    ]
    .into_iter()
    .flatten()
    .any(|component| world.removed_with_id(component).next().is_some());
    changed
        || removed
        || routed
        || proxy_events
        || !active_motion.is_empty()
        || (has_direct_paint && !direct_paint.is_empty())
}

impl Plugin for EvaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SwitchRoleRegistry>();
        {
            let motion = crate::theme::source_switch_motion();
            let mut registry = app.world_mut().resource_mut::<SwitchRoleRegistry>();
            for role in [
                "switch/eva",
                "switch-square/eva",
                "switch-row/eva",
                "switch-row-square/eva",
            ] {
                registry.register(role, motion);
            }
        }
        app.configure_sets(
            Update,
            (
                EvaViewSet::Widgets.run_if(eva_widget_work),
                EvaViewSet::Connectors.run_if(has_eva_views::<EvaConnectors>),
                EvaViewSet::Flow.run_if(has_eva_views::<EvaLogicFlow>),
                EvaViewSet::Map.run_if(has_eva_views::<EvaSystemMap>),
            ),
        );
        crate::gpu::register(app);
        #[cfg(feature = "terrain")]
        crate::topography::register_scan_material(app);
        crate::theme::install_fonts(app.world_mut());
        crate::accessibility::register(app);
        app.init_resource::<connectors::ConnectorLinkAccessibility>()
            .init_resource::<system_map::SystemMapNodeAccessibility>()
            .init_resource::<flow::FlowCellAccessibility>();
        app.init_resource::<EvaPaintDirty>()
            .init_resource::<EvaPaintSummaryGate>()
            .init_resource::<crate::view_sync::ViewSyncGate>()
            .init_resource::<connectors::ConnectorWiringItems>()
            .init_resource::<connectors::ConnectorLinkItems>()
            .init_resource::<connectors::ConnectorProxyActions>()
            .init_resource::<flow::FlowGestures>()
            .init_resource::<flow::FlowBaseItems>()
            .init_resource::<flow::FlowProxyActions>()
            .init_resource::<system_map::SystemMapProxyActions>()
            .register_widget::<hex_field::EvaHexField>()
            .register_widget::<solenoid::EvaSolenoidGraph>()
            .register_widget::<waveform::EvaWaveform>()
            .register_widget::<crate::topography::EvaTopoMap>()
            .register_widget::<signals::EvaSyncView>()
            .register_widget::<intrusion::EvaPartitionDisplay>()
            .register_widget::<EvaShowCard>()
            .register_widget::<EvaDisclosure>()
            .register_widget::<EvaChart>()
            .register_widget::<EvaConnectors>()
            .register_widget::<EvaLogicFlow>()
            .register_widget::<EvaSystemMap>()
            .add_observer(crate::disclosures::on_disclosure_insert)
            .add_observer(crate::disclosures::on_disclosure_remove)
            .register_widget::<telemetry::SevenSegmentReadout>()
            .register_widget::<telemetry::LevelBarsPaint>()
            .add_observer(crate::disclosures::on_panel_insert)
            .add_message::<HexFieldClicked>()
            .add_message::<crate::topography::TopoMarkerSelected>()
            .add_message::<crate::topography::TopoViewChanged>()
            .add_message::<crate::topography::TopoFullscreenRequested>()
            .add_message::<crate::ChartRangeChanged>()
            .add_message::<connectors::ConnectorChanged>()
            .add_message::<flow::FlowEvent>()
            .add_message::<system_map::SystemMapEvent>()
            .add_message::<bbui_core::AccessibleProxyAction>()
            .add_systems(
                Update,
                crate::accessibility::process_proxy_actions
                    .in_set(EvaViewSet::Widgets)
                    .in_set(UiSystems::Widgets)
                    .after(bbui_widgets::actions::process_routed_widget_events)
                    .before(bbui_widgets::actions::apply_widget_actions),
            )
            .add_systems(
                Update,
                crate::topography::process_topo_input
                    .run_if(|routed: Res<bbui_core::UiRoutedEvents>| !routed.events.is_empty())
                    .in_set(EvaViewSet::Widgets)
                    .in_set(UiSystems::Widgets)
                    .after(crate::accessibility::process_proxy_actions)
                    .before(bbui_widgets::actions::collect_widget_paint),
            )
            .add_systems(
                Update,
                crate::topography::advance_topo_camera_motion
                    .run_if(
                        |moving: Query<(), With<crate::topography::TopoCameraMotion>>| {
                            !moving.is_empty()
                        },
                    )
                    .in_set(EvaViewSet::Widgets)
                    .in_set(UiSystems::Widgets)
                    .after(crate::topography::process_topo_input)
                    .before(bbui_widgets::actions::collect_widget_paint),
            )
            .add_systems(
                Update,
                (
                    connectors::process_connector_input
                        .run_if(|routed: Res<bbui_core::UiRoutedEvents>| !routed.events.is_empty()),
                    connectors::process_connector_proxy_actions.run_if(
                        |actions: Res<connectors::ConnectorProxyActions>| !actions.0.is_empty(),
                    ),
                    connectors::advance_connector_motion.run_if(
                        |active: Query<(), With<connectors::ConnectorAnimating>>| {
                            !active.is_empty()
                        },
                    ),
                    connectors::sync_connector_wiring_views,
                    connectors::sync_connector_link_views,
                )
                    .chain()
                    .in_set(EvaViewSet::Widgets)
                    .in_set(EvaViewSet::Connectors)
                    .in_set(UiSystems::Widgets)
                    .after(crate::accessibility::process_proxy_actions)
                    .before(bbui_widgets::actions::collect_widget_paint),
            )
            .add_systems(
                Update,
                (
                    flow::process_flow_input
                        .run_if(|routed: Res<bbui_core::UiRoutedEvents>| !routed.events.is_empty()),
                    flow::process_flow_proxy_actions
                        .run_if(|actions: Res<flow::FlowProxyActions>| !actions.0.is_empty()),
                    flow::sync_flow_base_views,
                    flow::sync_flow_cell_views,
                )
                    .chain()
                    .in_set(EvaViewSet::Widgets)
                    .in_set(EvaViewSet::Flow)
                    .in_set(UiSystems::Widgets)
                    .after(crate::accessibility::process_proxy_actions)
                    .before(bbui_widgets::actions::collect_widget_paint),
            )
            .add_systems(
                Update,
                (
                    system_map::process_system_map_input
                        .run_if(|routed: Res<bbui_core::UiRoutedEvents>| !routed.events.is_empty()),
                    system_map::process_system_map_proxy_actions.run_if(
                        |actions: Res<system_map::SystemMapProxyActions>| !actions.0.is_empty(),
                    ),
                    system_map::sync_map_base_views,
                    system_map::sync_system_map_node_views,
                )
                    .chain()
                    .in_set(EvaViewSet::Widgets)
                    .in_set(EvaViewSet::Map)
                    .in_set(UiSystems::Widgets)
                    .after(crate::accessibility::process_proxy_actions)
                    .before(bbui_widgets::actions::collect_widget_paint),
            )
            .add_systems(
                Update,
                crate::disclosures::sync_changed_disclosures.in_set(UiSystems::Style),
            )
            .add_systems(
                Update,
                input::process_hex_input
                    .in_set(EvaViewSet::Widgets)
                    .in_set(UiSystems::Widgets)
                    .after(bbui_widgets::actions::process_routed_widget_events)
                    .before(bbui_widgets::actions::collect_widget_paint)
                    .run_if(|routed: Res<bbui_core::UiRoutedEvents>| !routed.events.is_empty()),
            )
            .add_systems(
                Update,
                input::process_chart_input
                    .in_set(EvaViewSet::Widgets)
                    .in_set(UiSystems::Widgets)
                    .after(bbui_widgets::actions::process_routed_widget_events)
                    .before(bbui_widgets::actions::collect_widget_paint)
                    .run_if(|routed: Res<bbui_core::UiRoutedEvents>| !routed.events.is_empty()),
            )
            .add_systems(
                Update,
                (
                    collect_eva_dirty,
                    paint_eva_widgets.run_if(eva_paint_dirty),
                    crate::gpu::convert_changed_direct_paints,
                )
                    .chain()
                    .in_set(EvaViewSet::Widgets)
                    .in_set(UiSystems::Widgets)
                    .after(bbui_widgets::actions::collect_widget_paint),
            );
    }
}

#[derive(Resource, Default)]
struct EvaPaintDirty {
    hex: Vec<Entity>,
    solenoid: Vec<Entity>,
    waveform: Vec<Entity>,
    topography: Vec<Entity>,
    sync: Vec<Entity>,
    intrusion: Vec<Entity>,
    cards: Vec<Entity>,
    disclosures: Vec<Entity>,
    charts: Vec<Entity>,
    connectors: Vec<Entity>,
    connector_wiring: Vec<Entity>,
    flow: Vec<Entity>,
    flow_base: Vec<Entity>,
    maps: Vec<Entity>,
    map_base: Vec<Entity>,
    digits: Vec<Entity>,
    bars: Vec<Entity>,
    hierarchy: Vec<Entity>,
    full: bool,
}

#[derive(Resource, Default)]
struct EvaPaintSummaryGate {
    components: Vec<ComponentId>,
    summary: UiComponentSummaryCache,
    last: Tick,
    initialized: bool,
    focused: std::collections::HashSet<Entity>,
}

type PaintChanges<T> = (With<T>, Or<(Changed<T>, Changed<UiLayoutResult>)>);
type HierarchyChanges = Or<(
    Changed<UiNode>,
    Changed<UiEnabled>,
    Changed<UiVisible>,
    Changed<UiParent>,
    Changed<UiChildren>,
    Changed<UiThemeScope>,
)>;

fn collect_eva_dirty(world: &mut World) {
    let (changed, removed, focus_cards, focus_charts) =
        world.resource_scope(|world, mut gate: Mut<EvaPaintSummaryGate>| {
            if !gate.initialized {
                gate.components = vec![
                    world.register_component::<hex_field::EvaHexField>(),
                    world.register_component::<solenoid::EvaSolenoidGraph>(),
                    world.register_component::<waveform::EvaWaveform>(),
                    world.register_component::<crate::topography::EvaTopoMap>(),
                    world.register_component::<crate::topography::TopoMarkersVisible>(),
                    world.register_component::<crate::topography::TopoZonesVisible>(),
                    world.register_component::<signals::EvaSyncView>(),
                    world.register_component::<intrusion::EvaPartitionDisplay>(),
                    world.register_component::<EvaShowCard>(),
                    world.register_component::<EvaDisclosure>(),
                    world.register_component::<EvaChart>(),
                    world.register_component::<EvaConnectors>(),
                    world.register_component::<ConnectorWiringPaint>(),
                    world.register_component::<EvaLogicFlow>(),
                    world.register_component::<FlowBasePaint>(),
                    world.register_component::<EvaSystemMap>(),
                    world.register_component::<MapBasePaint>(),
                    world.register_component::<Panel>(),
                    world.register_component::<telemetry::SevenSegmentReadout>(),
                    world.register_component::<telemetry::LevelBarsPaint>(),
                    world.register_component::<UiLayoutResult>(),
                    world.register_component::<UiNode>(),
                    world.register_component::<UiEnabled>(),
                    world.register_component::<UiVisible>(),
                    world.register_component::<UiParent>(),
                    world.register_component::<UiChildren>(),
                    world.register_component::<UiThemeScope>(),
                ];
                gate.initialized = true;
                gate.last = world.read_change_tick();
                return (true, false, Vec::new(), Vec::new());
            }
            let gate_fields = &mut *gate;
            let changed =
                gate_fields
                    .summary
                    .changed_since(world, &gate_fields.components, gate_fields.last);
            let now = world.read_change_tick();
            let (focus_cards, focus_charts) = if world
                .get_resource_change_ticks::<UiFocus>()
                .is_some_and(|ticks| ticks.is_changed(gate.last, now))
            {
                let current: std::collections::HashSet<Entity> = world
                    .get_resource::<UiFocus>()
                    .into_iter()
                    .flat_map(|focus| focus.windows.values().filter_map(|state| state.focused))
                    .collect();
                let mut cards = Vec::new();
                let mut charts = Vec::new();
                for entity in gate.focused.symmetric_difference(&current).copied() {
                    if world.get::<EvaShowCard>(entity).is_some() {
                        cards.push(entity);
                    }
                    if world.get::<EvaChart>(entity).is_some() {
                        charts.push(entity);
                    }
                }
                gate.focused = current;
                (cards, charts)
            } else {
                (Vec::new(), Vec::new())
            };
            let removed = [
                world.component_id::<UiNode>(),
                world.component_id::<UiEnabled>(),
                world.component_id::<UiLayoutResult>(),
                world.component_id::<UiVisible>(),
                world.component_id::<UiParent>(),
                world.component_id::<UiChildren>(),
                world.component_id::<UiThemeScope>(),
            ]
            .into_iter()
            .flatten()
            .any(|component| world.removed_with_id(component).next().is_some());
            gate.last = world.read_change_tick();
            (changed, removed, focus_cards, focus_charts)
        });
    if removed {
        *world.resource_mut::<EvaPaintDirty>() = EvaPaintDirty {
            full: true,
            ..Default::default()
        };
    } else if changed {
        if world.run_system_cached(collect_eva_dirty_query).is_err() {
            *world.resource_mut::<EvaPaintDirty>() = EvaPaintDirty {
                full: true,
                ..Default::default()
            };
        }
        world
            .resource_mut::<EvaPaintDirty>()
            .cards
            .extend(focus_cards);
        world
            .resource_mut::<EvaPaintDirty>()
            .charts
            .extend(focus_charts);
    } else {
        *world.resource_mut::<EvaPaintDirty>() = EvaPaintDirty {
            cards: focus_cards,
            charts: focus_charts,
            ..Default::default()
        };
    }
    world.increment_change_tick();
}

#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "Bevy injects independent typed queries for each registered Eva paint family"
)]
fn collect_eva_dirty_query(
    mut pending: ResMut<EvaPaintDirty>,
    hex: Query<Entity, PaintChanges<hex_field::EvaHexField>>,
    solenoids: Query<Entity, PaintChanges<solenoid::EvaSolenoidGraph>>,
    waveforms: Query<Entity, PaintChanges<waveform::EvaWaveform>>,
    topography: Query<
        Entity,
        (
            With<crate::topography::EvaTopoMap>,
            Or<(
                Changed<crate::topography::EvaTopoMap>,
                Changed<crate::topography::TopoInteraction>,
                Changed<UiLayoutResult>,
            )>,
        ),
    >,
    marker_links: (
        Query<
            Entity,
            Or<(
                Changed<crate::topography::TopoMarkersVisible>,
                Changed<crate::topography::TopoZonesVisible>,
            )>,
        >,
        Query<(Entity, &crate::topography::EvaTopoMap)>,
    ),
    signal_views: (
        Query<Entity, PaintChanges<signals::EvaSyncView>>,
        Query<Entity, PaintChanges<intrusion::EvaPartitionDisplay>>,
    ),
    cards: Query<Entity, PaintChanges<EvaShowCard>>,
    disclosures: Query<
        Entity,
        (
            With<EvaDisclosure>,
            Or<(
                Changed<EvaDisclosure>,
                Changed<Panel>,
                Changed<UiLayoutResult>,
            )>,
        ),
    >,
    charts: Query<Entity, PaintChanges<EvaChart>>,
    connectors: Query<Entity, PaintChanges<EvaConnectors>>,
    connector_wiring: Query<Entity, PaintChanges<ConnectorWiringPaint>>,
    diagrams: (
        Query<Entity, PaintChanges<EvaLogicFlow>>,
        Query<Entity, PaintChanges<FlowBasePaint>>,
        Query<Entity, PaintChanges<EvaSystemMap>>,
        Query<Entity, PaintChanges<MapBasePaint>>,
    ),
    digits: Query<Entity, PaintChanges<telemetry::SevenSegmentReadout>>,
    bars: Query<Entity, PaintChanges<telemetry::LevelBarsPaint>>,
    hierarchy: Query<Entity, HierarchyChanges>,
) {
    let mut topography_dirty: std::collections::HashSet<_> = topography.iter().collect();
    let changed_cameras: std::collections::HashSet<_> = marker_links.0.iter().collect();
    if !changed_cameras.is_empty() {
        topography_dirty.extend(
            marker_links.1.iter().filter_map(|(entity, map)| {
                changed_cameras.contains(&map.camera).then_some(entity)
            }),
        );
    }
    *pending = EvaPaintDirty {
        hex: hex.iter().collect(),
        solenoid: solenoids.iter().collect(),
        waveform: waveforms.iter().collect(),
        topography: topography_dirty.into_iter().collect(),
        sync: signal_views.0.iter().collect(),
        intrusion: signal_views.1.iter().collect(),
        cards: cards.iter().collect(),
        disclosures: disclosures.iter().collect(),
        charts: charts.iter().collect(),
        connectors: connectors.iter().collect(),
        connector_wiring: connector_wiring.iter().collect(),
        flow: diagrams.0.iter().collect(),
        flow_base: diagrams.1.iter().collect(),
        maps: diagrams.2.iter().collect(),
        map_base: diagrams.3.iter().collect(),
        digits: digits.iter().collect(),
        bars: bars.iter().collect(),
        hierarchy: hierarchy.iter().collect(),
        full: false,
    };
}

fn eva_paint_dirty(pending: Res<EvaPaintDirty>) -> bool {
    pending.full
        || !pending.hex.is_empty()
        || !pending.solenoid.is_empty()
        || !pending.waveform.is_empty()
        || !pending.topography.is_empty()
        || !pending.sync.is_empty()
        || !pending.intrusion.is_empty()
        || !pending.cards.is_empty()
        || !pending.disclosures.is_empty()
        || !pending.charts.is_empty()
        || !pending.connectors.is_empty()
        || !pending.connector_wiring.is_empty()
        || !pending.flow.is_empty()
        || !pending.flow_base.is_empty()
        || !pending.maps.is_empty()
        || !pending.map_base.is_empty()
        || !pending.digits.is_empty()
        || !pending.bars.is_empty()
        || !pending.hierarchy.is_empty()
}

fn paint_eva_widgets(world: &mut World) {
    let pending = std::mem::take(&mut *world.resource_mut::<EvaPaintDirty>());
    if pending.full || !pending.hex.is_empty() || !pending.hierarchy.is_empty() {
        if !pending.hex.is_empty() {
            sync_hex_spread_tables(world, &pending.hex);
        }
        paint::paint_changed::<hex_field::EvaHexField>(
            world,
            paint::paint_eva_hex_field,
            &pending.hex,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.solenoid.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<solenoid::EvaSolenoidGraph>(
            world,
            paint::paint_eva_solenoid,
            &pending.solenoid,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.waveform.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<waveform::EvaWaveform>(
            world,
            paint::paint_eva_waveform,
            &pending.waveform,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.topography.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<crate::topography::EvaTopoMap>(
            world,
            paint::paint_eva_topo_map,
            &pending.topography,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.sync.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<signals::EvaSyncView>(
            world,
            paint::paint_eva_sync_view,
            &pending.sync,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.intrusion.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<intrusion::EvaPartitionDisplay>(
            world,
            paint::paint_eva_partition_display,
            &pending.intrusion,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.cards.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<EvaShowCard>(
            world,
            paint::paint_show_card,
            &pending.cards,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.disclosures.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<EvaDisclosure>(
            world,
            paint::paint_eva_disclosure,
            &pending.disclosures,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.charts.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<EvaChart>(
            world,
            paint::paint_eva_chart,
            &pending.charts,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.connectors.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<EvaConnectors>(
            world,
            paint::paint_eva_connectors,
            &pending.connectors,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.connector_wiring.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<ConnectorWiringPaint>(
            world,
            paint::paint_eva_connector_wiring,
            &pending.connector_wiring,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.flow.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<EvaLogicFlow>(
            world,
            paint::paint_eva_logic_flow_packets,
            &pending.flow,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.flow_base.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<FlowBasePaint>(
            world,
            paint::paint_eva_logic_flow_base,
            &pending.flow_base,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.maps.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<EvaSystemMap>(
            world,
            paint::paint_eva_system_map_packets,
            &pending.maps,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.map_base.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<MapBasePaint>(
            world,
            paint::paint_eva_system_map_base,
            &pending.map_base,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.digits.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<telemetry::SevenSegmentReadout>(
            world,
            paint::paint_eva_seven_segment,
            &pending.digits,
            &pending.hierarchy,
            pending.full,
        );
    }
    if pending.full || !pending.bars.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<telemetry::LevelBarsPaint>(
            world,
            paint::paint_eva_level_bars,
            &pending.bars,
            &pending.hierarchy,
            pending.full,
        );
    }
}

fn sync_hex_spread_tables(world: &mut World, changed: &[Entity]) {
    use hex_field::{EvaHexField, HexFieldMode, HexSpreadTable};
    for &entity in changed {
        let desired = (|| {
            let field = world.get::<EvaHexField>(entity)?;
            let layout = world.get::<UiLayoutResult>(entity)?;
            if field.mode != HexFieldMode::Spread
                || layout.rect.width < 160.0
                || layout.rect.height < 100.0
            {
                return None;
            }
            let (top, bottom) = field.band_heights(layout.rect.height);
            let size = [
                (layout.rect.width - 4.0).round().max(1.0) as u32,
                (layout.rect.height - top - bottom - 4.0).round().max(1.0) as u32,
            ];
            world
                .get::<HexSpreadTable>(entity)
                .is_none_or(|table| table.size != size)
                .then_some(size)
        })();
        if let Some(size) = desired {
            world.entity_mut(entity).insert(HexSpreadTable::new(size));
        }
    }
}

#[cfg(test)]
#[path = "runtime/tests.rs"]
mod tests;
