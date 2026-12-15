//! Package-owned input and retained paint scheduling.

use crate::{HexFieldClicked, hex_field, input, paint, signals, solenoid, waveform};
use bbui_core::{UiChildren, UiParent, UiSystems, UiVisible};
use bbui_layout::UiLayoutResult;
#[cfg(test)]
use bbui_render::DisplayList;
use bbui_style::UiThemeScope;
use bbui_widgets::WidgetRegistrationExt;
use bevy::prelude::*;
use bevy_ecs::prelude::Changed;

/// Registers themed widgets and their retained input and paint systems.
pub struct EvaPlugin;

impl Plugin for EvaPlugin {
    fn build(&self, app: &mut App) {
        app.register_widget::<hex_field::EvaHexField>()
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
                paint_sync_views
                    .in_set(UiSystems::Widgets)
                    .after(bbui_widgets::actions::collect_widget_paint)
                    .run_if(needs_repaint::<signals::EvaSyncView>),
            )
            .add_systems(
                Update,
                paint_waveforms
                    .in_set(UiSystems::Widgets)
                    .after(bbui_widgets::actions::collect_widget_paint)
                    .run_if(needs_repaint::<waveform::EvaWaveform>),
            )
            .add_systems(
                Update,
                paint_solenoids
                    .in_set(UiSystems::Widgets)
                    .after(bbui_widgets::actions::collect_widget_paint)
                    .run_if(needs_repaint::<solenoid::EvaSolenoidGraph>),
            )
            .add_systems(
                Update,
                (sync_hex_spread_tables, paint_hex_fields)
                    .chain()
                    .in_set(UiSystems::Widgets)
                    .after(bbui_widgets::actions::collect_widget_paint)
                    .run_if(needs_repaint::<hex_field::EvaHexField>),
            );
    }
}

type PaintChanges<T> = (With<T>, Or<(Changed<T>, Changed<UiLayoutResult>)>);
type HierarchyChanges = Or<(
    Changed<UiVisible>,
    Changed<UiParent>,
    Changed<UiChildren>,
    Changed<UiThemeScope>,
)>;

fn needs_repaint<T: Component>(
    widgets: Query<Entity, PaintChanges<T>>,
    hierarchy: Query<Entity, HierarchyChanges>,
) -> bool {
    !widgets.is_empty() || !hierarchy.is_empty()
}

fn paint_sync_views(world: &mut World) {
    paint::paint_changed::<signals::EvaSyncView>(world, paint::paint_eva_sync_view);
}

fn paint_waveforms(world: &mut World) {
    paint::paint_changed::<waveform::EvaWaveform>(world, paint::paint_eva_waveform);
}

fn paint_solenoids(world: &mut World) {
    paint::paint_changed::<solenoid::EvaSolenoidGraph>(world, paint::paint_eva_solenoid);
}

fn sync_hex_spread_tables(world: &mut World) {
    use hex_field::{EvaHexField, HexFieldMode, HexSpreadTable};
    let mut query = world.query_filtered::<
        (Entity, &EvaHexField, &UiLayoutResult),
        Or<(Changed<EvaHexField>, Changed<UiLayoutResult>)>,
    >();
    let pending: Vec<_> = query
        .iter(world)
        .filter(|(_, field, layout)| {
            field.mode == HexFieldMode::Spread
                && layout.rect.width >= 160.0
                && layout.rect.height >= 100.0
        })
        .map(|(entity, field, layout)| {
            let (top, bottom) = field.band_heights(layout.rect.height);
            let size = [
                (layout.rect.width - 4.0).round().max(1.0) as u32,
                (layout.rect.height - top - bottom - 4.0).round().max(1.0) as u32,
            ];
            (entity, size)
        })
        .filter(|(entity, size)| {
            world
                .get::<HexSpreadTable>(*entity)
                .is_none_or(|table| table.size != *size)
        })
        .collect();
    for (entity, size) in pending {
        world.entity_mut(entity).insert(HexSpreadTable::new(size));
    }
}

fn paint_hex_fields(world: &mut World) {
    paint::paint_changed::<hex_field::EvaHexField>(world, paint::paint_eva_hex_field);
}

#[cfg(test)]
#[path = "runtime/tests.rs"]
mod tests;
