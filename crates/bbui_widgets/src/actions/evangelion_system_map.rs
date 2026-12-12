use super::*;
use crate::actions::paint::evangelion_system_map::map_hit;

fn select_system_map(
    world: &mut World,
    target: Entity,
    position: Option<[f32; 2]>,
    key: Option<UiKeyCode>,
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    let Some(map) = world.get::<EvangelionSystemMap>(target) else {
        return false;
    };
    if !map.interactive {
        return false;
    }
    let toggle = position.is_some() || matches!(key, Some(UiKeyCode::Enter | UiKeyCode::Space));
    let next = if let Some(position) = position {
        let Some(layout) = world.get::<UiLayoutResult>(target) else {
            return false;
        };
        map_hit(map, ClipRect::from(layout.rect), position)
    } else if let Some(key) = key {
        let count = map.topology.nodes().len();
        if count == 0 {
            return true;
        }
        match key {
            UiKeyCode::Enter | UiKeyCode::Space => map.state.selected,
            UiKeyCode::Home => Some(0),
            UiKeyCode::End => Some(count - 1),
            UiKeyCode::ArrowLeft | UiKeyCode::ArrowUp => {
                Some(map.state.selected.map_or(0, |at| at.saturating_sub(1)))
            }
            UiKeyCode::ArrowRight | UiKeyCode::ArrowDown => {
                Some(map.state.selected.map_or(0, |at| (at + 1).min(count - 1)))
            }
            _ => return false,
        }
    } else {
        return false;
    };
    let Some(mut map) = world.get_mut::<EvangelionSystemMap>(target) else {
        return false;
    };
    let before = map.state.selected;
    if !toggle && before == next {
        return true;
    }
    let id = next
        .and_then(|at| map.topology.nodes().get(at))
        .map(|node| node.id.clone());
    let topology = map.topology.clone();
    let chosen = map.state.select(&topology, id.as_deref());
    if let Ok(chosen) = chosen
        && before != map.state.selected
    {
        emitted.push(WidgetEvent::SystemMapSelected { target, id: chosen });
    }
    true
}

pub(super) fn process_system_map_event(
    world: &mut World,
    event: &UiRoutedEvent,
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    match event {
        UiRoutedEvent::Click {
            target,
            button: UiPointerButton::Primary,
            position,
            ..
        } if world.get::<EvangelionSystemMap>(*target).is_some() => {
            select_system_map(world, *target, Some(*position), None, emitted)
        }
        UiRoutedEvent::ClickWithModifiers {
            target,
            button: UiPointerButton::Primary,
            ..
        } if world.get::<EvangelionSystemMap>(*target).is_some() => true,
        UiRoutedEvent::Key {
            target,
            key,
            pressed: true,
            ..
        } if world.get::<EvangelionSystemMap>(*target).is_some() => {
            select_system_map(world, *target, None, Some(*key), emitted)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evangelion::{
        EvangelionPreset, EvangelionTheme,
        system_map::{MapLayout, MapNode, MapPlate, MapTopology},
    };
    use bbui_layout::Rect;
    use bbui_style::ThemeKind;
    use std::sync::Arc;
    #[test]
    fn click_selects_and_second_click_clears() {
        let Ok(topology) = MapTopology::new(
            vec![MapNode::new("a", "A")],
            vec![],
            vec![],
            None,
            MapPlate::default(),
        ) else {
            panic!("valid fixture");
        };
        let mut world = World::new();
        let map = EvangelionSystemMap::new(
            EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark),
            Arc::new(topology),
            MapLayout::Ring,
            false,
        );
        let entity = world
            .spawn((
                map,
                UiLayoutResult {
                    window: Entity::PLACEHOLDER,
                    rect: Rect::new(0.0, 0.0, 720.0, 400.0),
                    clip: None,
                    z: 1,
                    content_size: [720.0, 400.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        let bounds = world
            .get::<EvangelionSystemMap>(entity)
            .map(|map| map.geometry().placed[0].center);
        let Some(center) = bounds else {
            panic!("placed fixture");
        };
        let Some(map) = world.get::<EvangelionSystemMap>(entity) else {
            panic!("mounted fixture");
        };
        let frame = crate::actions::paint::evangelion_system_map::map_frame(
            map,
            ClipRect {
                x: 0.0,
                y: 0.0,
                width: 720.0,
                height: 400.0,
            },
        );
        let point = frame.point(center);
        let mut emitted = Vec::new();
        assert!(select_system_map(
            &mut world,
            entity,
            Some(point),
            None,
            &mut emitted
        ));
        assert!(
            world
                .get::<EvangelionSystemMap>(entity)
                .is_some_and(|map| map.state.selected == Some(0))
        );
        assert!(select_system_map(
            &mut world,
            entity,
            Some(point),
            None,
            &mut emitted
        ));
        assert!(
            world
                .get::<EvangelionSystemMap>(entity)
                .is_some_and(|map| map.state.selected.is_none())
        );
        assert_eq!(emitted.len(), 2);
        assert!(select_system_map(
            &mut world,
            entity,
            None,
            Some(UiKeyCode::Home),
            &mut emitted
        ));
        assert!(select_system_map(
            &mut world,
            entity,
            None,
            Some(UiKeyCode::ArrowLeft),
            &mut emitted
        ));
        assert!(
            world
                .get::<EvangelionSystemMap>(entity)
                .is_some_and(|map| map.state.selected == Some(0))
        );
        assert_eq!(emitted.len(), 3);
    }
}
