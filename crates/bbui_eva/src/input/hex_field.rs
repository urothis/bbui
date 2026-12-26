//! Package-owned Hex Field pointer state and host click messages.

use bbui_core::{UiFocus, UiPointerButton, UiRoutedEvent, UiRoutedEvents};
use bbui_layout::UiLayoutResult;
use bevy::prelude::*;

use crate::hex_field::EvaHexField;

#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct HexFieldClicked {
    pub target: Entity,
    pub position: [f32; 2],
}

fn normalized_pointer(
    field: &EvaHexField,
    layout: &UiLayoutResult,
    position: [f32; 2],
) -> Option<[f32; 2]> {
    if !field.interactive {
        return None;
    }
    let rect = layout.rect;
    let (top, bottom) = field.band_heights(rect.height);
    let x = rect.x + 2.0;
    let y = rect.y + top + 2.0;
    let width = rect.width - 4.0;
    let height = rect.height - top - bottom - 4.0;
    if width <= 0.0
        || height <= 0.0
        || position[0] < x
        || position[0] > x + width
        || position[1] < y
        || position[1] > y + height
    {
        return None;
    }
    Some([(position[0] - x) / width, (position[1] - y) / height])
}

pub(crate) fn process_hex_input(
    routed: Res<UiRoutedEvents>,
    focus: Res<UiFocus>,
    mut fields: Query<(&mut EvaHexField, &UiLayoutResult)>,
    mut clicks: MessageWriter<HexFieldClicked>,
) {
    for event in &routed.events {
        match *event {
            UiRoutedEvent::PointerEnter { target, window } => {
                let Some(position) = focus.state(window).and_then(|state| state.pointer_position)
                else {
                    continue;
                };
                update_pointer(&mut fields, target, position);
            }
            UiRoutedEvent::PointerMoved {
                target, position, ..
            } => {
                update_pointer(&mut fields, target, position);
            }
            UiRoutedEvent::PointerLeave { target, .. }
            | UiRoutedEvent::PointerCancel { target, .. } => {
                if let Ok((mut field, _)) = fields.get_mut(target)
                    && field.pointer.is_some()
                {
                    field.pointer = None;
                }
            }
            UiRoutedEvent::Click {
                target,
                position,
                button: UiPointerButton::Primary,
                ..
            } => {
                if let Ok((field, layout)) = fields.get_mut(target)
                    && let Some(position) = normalized_pointer(&field, layout, position)
                {
                    clicks.write(HexFieldClicked { target, position });
                }
            }
            _ => {}
        }
    }
}

fn update_pointer(
    fields: &mut Query<(&mut EvaHexField, &UiLayoutResult)>,
    target: Entity,
    position: [f32; 2],
) {
    let Ok((mut field, layout)) = fields.get_mut(target) else {
        return;
    };
    let Some(point) = normalized_pointer(&field, layout, position) else {
        return;
    };
    let radius = field.cell_radius;
    let rect = layout.rect;
    let x_steps = ((rect.width - 4.0) / radius).max(1.0);
    let y_steps = ((rect.height - 4.0) / radius).max(1.0);
    let snapped = [
        ((point[0] * x_steps).round() / x_steps).clamp(0.0, 1.0),
        ((point[1] * y_steps).round() / y_steps).clamp(0.0, 1.0),
    ];
    if field.pointer != Some(snapped) {
        field.pointer = Some(snapped);
    }
}
