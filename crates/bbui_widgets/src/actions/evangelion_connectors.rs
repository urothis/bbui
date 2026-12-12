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
    wall.focused_index = index;
    wall.seating.set_index(index, seated);
    emitted.push(WidgetEvent::ConnectorChanged { target, id, seated });
    true
}

pub(super) fn key_connector(
    world: &mut World,
    target: Entity,
    key: UiKeyCode,
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    let Some(mut wall) = world.get_mut::<EvangelionConnectors>(target) else {
        return false;
    };
    if !wall.interactive {
        return false;
    }
    let previous = wall.focused_index.min(connector_order().len() - 1);
    let next = match key {
        UiKeyCode::ArrowRight | UiKeyCode::ArrowDown => {
            Some((previous + 1) % connector_order().len())
        }
        UiKeyCode::ArrowLeft | UiKeyCode::ArrowUp => {
            Some((previous + connector_order().len() - 1) % connector_order().len())
        }
        UiKeyCode::Home => Some(0),
        UiKeyCode::End => Some(connector_order().len() - 1),
        _ => None,
    };
    if let Some(next) = next {
        if next != wall.focused_index {
            wall.focused_index = next;
        }
        return true;
    }
    if !matches!(key, UiKeyCode::Space | UiKeyCode::Enter) {
        return false;
    }
    let seated = !wall.seating.is_seated(previous);
    wall.seating.set_index(previous, seated);
    emitted.push(WidgetEvent::ConnectorChanged {
        target,
        id: connector_order()[previous].id.clone(),
        seated,
    });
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

    #[test]
    fn keyboard_roves_source_order_and_toggles_selected_connector() {
        let mut world = World::new();
        let entity = world
            .spawn(EvangelionConnectors::new(EvangelionTheme::new(
                EvangelionPreset::Original,
                ThemeKind::Dark,
            )))
            .id();
        let mut emitted = Vec::new();
        assert!(key_connector(
            &mut world,
            entity,
            UiKeyCode::ArrowLeft,
            &mut emitted
        ));
        assert_eq!(
            world
                .get::<EvangelionConnectors>(entity)
                .unwrap()
                .focused_index,
            94
        );
        assert!(key_connector(
            &mut world,
            entity,
            UiKeyCode::Space,
            &mut emitted
        ));
        assert!(
            matches!(emitted.last(), Some(WidgetEvent::ConnectorChanged { id, .. }) if id == "k11")
        );
        assert!(key_connector(
            &mut world,
            entity,
            UiKeyCode::Home,
            &mut emitted
        ));
        assert_eq!(
            world
                .get::<EvangelionConnectors>(entity)
                .unwrap()
                .focused_index,
            0
        );
        assert!(key_connector(
            &mut world,
            entity,
            UiKeyCode::Enter,
            &mut emitted
        ));
        assert!(
            matches!(emitted.last(), Some(WidgetEvent::ConnectorChanged { id, .. }) if id == "a0")
        );
    }
}
