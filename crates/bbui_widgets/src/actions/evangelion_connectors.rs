use super::*;
use crate::evangelion::connectors::{connector_at, connector_frame, connector_order};

pub(super) fn click_connector(
    world: &mut World,
    target: Entity,
    position: [f32; 2],
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    let Some(wall) = world.get::<EvangelionConnectors>(target) else {
        return false;
    };
    if !wall.interactive {
        return false;
    }
    let Some(layout) = world.get::<UiLayoutResult>(target) else {
        return false;
    };
    let rect = layout.rect;
    let Some(frame) = connector_frame([rect.x, rect.y, rect.width, rect.height]) else {
        return false;
    };
    let Some(index) = connector_at(frame, position) else {
        return false;
    };
    let Some(bar) = connector_order().get(index) else {
        return false;
    };
    let id = bar.id.clone();
    let Some(mut wall) = world.get_mut::<EvangelionConnectors>(target) else {
        return false;
    };
    let seated = !wall.seating.is_seated(index);
    wall.seating.set_index(index, seated);
    emitted.push(WidgetEvent::ConnectorChanged { target, id, seated });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evangelion::{EvangelionPreset, EvangelionTheme};
    use bbui_layout::Rect;
    use bbui_style::ThemeKind;

    #[test]
    fn click_toggles_only_hit_connector() {
        let mut world = World::new();
        let wall = EvangelionConnectors::new(EvangelionTheme::new(
            EvangelionPreset::Original,
            ThemeKind::Dark,
        ));
        let before = wall.seating;
        let entity = world
            .spawn((
                wall,
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: Rect::new(0.0, 0.0, 1060.0, 520.0),
                    clip: None,
                    z: 1,
                    content_size: [1060.0, 520.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        let mut emitted = Vec::new();
        assert!(!click_connector(
            &mut world,
            entity,
            [200.0, 480.0],
            &mut emitted
        ));
        assert!(click_connector(
            &mut world,
            entity,
            [160.0, 38.0],
            &mut emitted
        ));
        assert!(
            matches!(emitted.as_slice(), [WidgetEvent::ConnectorChanged { target, id, .. }]
            if *target == entity && id == "b0")
        );
        let after = world
            .get::<EvangelionConnectors>(entity)
            .map(|wall| wall.seating);
        assert!(
            after.is_some_and(|after| after.is_seated(13) != before.is_seated(13)
                && after.count().abs_diff(before.count()) == 1)
        );
    }
}
