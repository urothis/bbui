use super::*;

pub(super) fn sync_hex_spread_tables(world: &mut World) {
    let mut query = world.query_filtered::<
        (Entity, &EvangelionHexField, &UiLayoutResult),
        Or<(Changed<EvangelionHexField>, Changed<UiLayoutResult>)>,
    >();
    let pending: Vec<_> = query
        .iter(world)
        .filter(|(_, field, layout)| {
            field.mode == crate::evangelion::hex_field::HexFieldMode::Spread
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

fn normalized_hex_pointer(world: &World, target: Entity, position: [f32; 2]) -> Option<[f32; 2]> {
    let field = world.get::<EvangelionHexField>(target)?;
    if !field.interactive {
        return None;
    }
    let rect = world.get::<UiLayoutResult>(target)?.rect;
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

pub(super) fn update_hex_field_hover(world: &mut World, target: Entity, position: [f32; 2]) {
    let Some(point) = normalized_hex_pointer(world, target, position) else {
        return;
    };
    let Some(field) = world.get::<EvangelionHexField>(target) else {
        return;
    };
    let radius = field.cell_radius;
    let rect = world
        .get::<UiLayoutResult>(target)
        .map(|layout| layout.rect);
    let Some(rect) = rect else { return };
    // Snap to roughly one cell so subpixel pointer motion does not repaint the field.
    let x_steps = ((rect.width - 4.0) / radius).max(1.0);
    let y_steps = ((rect.height - 4.0) / radius).max(1.0);
    let snapped = [
        ((point[0] * x_steps).round() / x_steps).clamp(0.0, 1.0),
        ((point[1] * y_steps).round() / y_steps).clamp(0.0, 1.0),
    ];
    if field.pointer != Some(snapped)
        && let Some(mut field) = world.get_mut::<EvangelionHexField>(target)
    {
        field.pointer = Some(snapped);
    }
}

pub(super) fn clear_hex_field_hover(world: &mut World, target: Entity) {
    if world
        .get::<EvangelionHexField>(target)
        .is_some_and(|field| field.interactive && field.pointer.is_some())
        && let Some(mut field) = world.get_mut::<EvangelionHexField>(target)
    {
        field.pointer = None;
    }
}

pub(super) fn click_hex_field(
    world: &World,
    target: Entity,
    position: [f32; 2],
    emitted: &mut Vec<WidgetEvent>,
) {
    if let Some(point) = normalized_hex_pointer(world, target, position) {
        emitted.push(WidgetEvent::HexFieldClicked {
            target,
            position: point,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evangelion::{EvangelionPreset, EvangelionTheme};
    use bbui_layout::Rect;
    use bbui_style::ThemeKind;

    #[test]
    fn spread_thresholds_rebuild_only_when_geometry_changes() {
        let mut world = World::new();
        let mut field = EvangelionHexField::new(EvangelionTheme::new(
            EvangelionPreset::Original,
            ThemeKind::Dark,
        ));
        field.mode = crate::evangelion::hex_field::HexFieldMode::Spread;
        let entity = world
            .spawn((
                field,
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: Rect::new(0.0, 0.0, 324.0, 240.0),
                    clip: None,
                    z: 1,
                    content_size: [324.0, 240.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        sync_hex_spread_tables(&mut world);
        assert_eq!(
            world.get::<HexSpreadTable>(entity).map(|table| table.size),
            Some([320, 180])
        );
        world.clear_trackers();
        world
            .get_mut::<EvangelionHexField>(entity)
            .unwrap()
            .progress = 0.5;
        sync_hex_spread_tables(&mut world);
        assert!(
            !world
                .entity(entity)
                .get_ref::<HexSpreadTable>()
                .is_some_and(|table| table.is_changed())
        );
        world.get_mut::<UiLayoutResult>(entity).unwrap().rect.width = 344.0;
        sync_hex_spread_tables(&mut world);
        assert_eq!(
            world.get::<HexSpreadTable>(entity).map(|table| table.size),
            Some([340, 180])
        );
    }

    #[test]
    fn hover_snaps_and_click_reports_normalized_position() {
        let mut world = World::new();
        let field = EvangelionHexField::new(EvangelionTheme::new(
            EvangelionPreset::Original,
            ThemeKind::Dark,
        ));
        let entity = world
            .spawn((
                field,
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: Rect::new(0.0, 0.0, 360.0, 220.0),
                    clip: None,
                    z: 1,
                    content_size: [360.0, 220.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        update_hex_field_hover(&mut world, entity, [80.0, 90.0]);
        assert!(
            world
                .get::<EvangelionHexField>(entity)
                .is_some_and(|field| field.pointer.is_some())
        );
        world.clear_trackers();
        update_hex_field_hover(&mut world, entity, [81.0, 91.0]);
        assert!(
            !world
                .entity(entity)
                .get_ref::<EvangelionHexField>()
                .is_some_and(|field| field.is_changed())
        );
        let mut emitted = Vec::new();
        click_hex_field(&world, entity, [180.0, 110.0], &mut emitted);
        assert!(
            matches!(emitted.as_slice(), [WidgetEvent::HexFieldClicked { target, position }]
            if *target == entity && position.iter().all(|value| (0.0..=1.0).contains(value)))
        );
        update_hex_field_hover(&mut world, entity, [358.0, 120.0]);
        assert!(
            world
                .get::<EvangelionHexField>(entity)
                .is_some_and(|field| field.validate().is_ok())
        );
        clear_hex_field_hover(&mut world, entity);
        assert!(
            world
                .get::<EvangelionHexField>(entity)
                .is_some_and(|field| field.pointer.is_none())
        );
    }
}
