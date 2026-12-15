//! Package-owned input and retained paint scheduling.

use crate::{HexFieldClicked, hex_field, input, paint, signals, solenoid, waveform};
use bbui_core::{UiChildren, UiNode, UiParent, UiSystems, UiVisible, ui_components_changed_since};
use bbui_layout::UiLayoutResult;
#[cfg(test)]
use bbui_render::DisplayList;
use bbui_style::UiThemeScope;
use bbui_widgets::WidgetRegistrationExt;
use bevy::prelude::*;
use bevy_ecs::{change_detection::Tick, component::ComponentId, prelude::Changed};

/// Registers themed widgets and their retained input and paint systems.
pub struct EvaPlugin;

impl Plugin for EvaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EvaPaintDirty>()
            .init_resource::<EvaPaintSummaryGate>()
            .register_widget::<hex_field::EvaHexField>()
            .register_widget::<solenoid::EvaSolenoidGraph>()
            .register_widget::<waveform::EvaWaveform>()
            .register_widget::<signals::EvaSyncView>()
            .add_message::<HexFieldClicked>()
            .add_systems(
                Update,
                input::process_hex_input
                    .in_set(UiSystems::Widgets)
                    .after(bbui_widgets::actions::process_routed_widget_events)
                    .before(bbui_widgets::actions::collect_widget_paint)
                    .run_if(|routed: Res<bbui_core::UiRoutedEvents>| !routed.events.is_empty()),
            )
            .add_systems(
                Update,
                (collect_eva_dirty, paint_eva_widgets.run_if(eva_paint_dirty))
                    .chain()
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
    sync: Vec<Entity>,
    hierarchy: Vec<Entity>,
    full: bool,
}

#[derive(Resource, Default)]
struct EvaPaintSummaryGate {
    components: Vec<ComponentId>,
    last: Tick,
    initialized: bool,
}

type PaintChanges<T> = (With<T>, Or<(Changed<T>, Changed<UiLayoutResult>)>);
type HierarchyChanges = Or<(
    Changed<UiNode>,
    Changed<UiVisible>,
    Changed<UiParent>,
    Changed<UiChildren>,
    Changed<UiThemeScope>,
)>;

fn collect_eva_dirty(world: &mut World) {
    let (changed, removed) = world.resource_scope(|world, mut gate: Mut<EvaPaintSummaryGate>| {
        if !gate.initialized {
            gate.components = vec![
                world.register_component::<hex_field::EvaHexField>(),
                world.register_component::<solenoid::EvaSolenoidGraph>(),
                world.register_component::<waveform::EvaWaveform>(),
                world.register_component::<signals::EvaSyncView>(),
                world.register_component::<UiLayoutResult>(),
                world.register_component::<UiNode>(),
                world.register_component::<UiVisible>(),
                world.register_component::<UiParent>(),
                world.register_component::<UiChildren>(),
                world.register_component::<UiThemeScope>(),
            ];
            gate.initialized = true;
            gate.last = world.read_change_tick();
            return (true, false);
        }
        let changed = ui_components_changed_since(world, &gate.components, gate.last);
        let removed = [
            world.component_id::<UiNode>(),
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
        (changed, removed)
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
    } else {
        *world.resource_mut::<EvaPaintDirty>() = EvaPaintDirty::default();
    }
    world.increment_change_tick();
}

fn collect_eva_dirty_query(
    mut pending: ResMut<EvaPaintDirty>,
    hex: Query<Entity, PaintChanges<hex_field::EvaHexField>>,
    solenoids: Query<Entity, PaintChanges<solenoid::EvaSolenoidGraph>>,
    waveforms: Query<Entity, PaintChanges<waveform::EvaWaveform>>,
    sync_views: Query<Entity, PaintChanges<signals::EvaSyncView>>,
    hierarchy: Query<Entity, HierarchyChanges>,
) {
    *pending = EvaPaintDirty {
        hex: hex.iter().collect(),
        solenoid: solenoids.iter().collect(),
        waveform: waveforms.iter().collect(),
        sync: sync_views.iter().collect(),
        hierarchy: hierarchy.iter().collect(),
        full: false,
    };
}

fn eva_paint_dirty(pending: Res<EvaPaintDirty>) -> bool {
    pending.full
        || !pending.hex.is_empty()
        || !pending.solenoid.is_empty()
        || !pending.waveform.is_empty()
        || !pending.sync.is_empty()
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
    if pending.full || !pending.sync.is_empty() || !pending.hierarchy.is_empty() {
        paint::paint_changed::<signals::EvaSyncView>(
            world,
            paint::paint_eva_sync_view,
            &pending.sync,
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
