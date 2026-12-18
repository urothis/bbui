//! Native pointer, keyboard, camera, and marker selection flow.
use super::chrome::{TopoChromeGeometry, TopoChromeHit};
use super::*;

#[derive(Component, Debug, Clone, PartialEq)]
pub struct TopoInteraction {
    pub view: TopoView,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub center: Vec3,
    drag: Option<bbui_core::UiPointerButton>,
    /// `None` has not been selected locally; `Some(None)` explicitly clears the pin.
    pub selected_marker_id: Option<Option<String>>,
    pub hovered_marker_id: Option<String>,
}

impl Default for TopoInteraction {
    fn default() -> Self {
        Self {
            view: TopoView::Perspective,
            yaw: 22.0_f32.to_radians(),
            pitch: TopoView::Perspective.camera_preset().0,
            distance: TopoView::Perspective.camera_preset().1,
            center: Vec3::new(0.0, TopoView::Perspective.camera_preset().2, 0.0),
            drag: None,
            selected_marker_id: None,
            hovered_marker_id: None,
        }
    }
}

impl TopoInteraction {
    pub fn set_view(&mut self, view: TopoView) {
        self.view = view;
        let (pitch, distance, target_y) = view.camera_preset();
        self.pitch = pitch;
        self.distance = distance;
        self.center = Vec3::new(0.0, target_y, 0.0);
        if view == TopoView::Top {
            self.yaw = 0.0;
        }
    }
    pub fn transform(&self) -> Transform {
        let direction = Vec3::new(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.cos() * self.pitch.cos(),
        );
        Transform::from_translation(self.center + direction * self.distance)
            .looking_at(self.center, Vec3::Y)
    }
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopoFullscreenRequested {
    pub target: Entity,
}

fn hit_marker(
    map: &EvaTopoMap,
    markers_visible: bool,
    layout: &bbui_layout::UiLayoutResult,
    projection: &Projection,
    transform: &Transform,
    position: [f32; 2],
) -> Option<String> {
    if !markers_visible || map.tooltip == TopoTooltip::Off {
        return None;
    }
    let viewport = TopoChromeGeometry::new(map, layout.rect).viewport;
    let local = Vec2::new(position[0] - viewport.x, position[1] - viewport.y);
    if local.x < 0.0 || local.y < 0.0 || local.x >= viewport.width || local.y >= viewport.height {
        return None;
    }
    let projector = TopoProjector::new(
        projection,
        transform,
        Vec2::new(viewport.width, viewport.height),
    )?;
    map.markers
        .iter()
        .filter_map(|marker| {
            let projected = projector.project(marker.world_position)?;
            let distance = projected.distance(local);
            (distance <= 18.0).then_some((distance, marker.id.clone()))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

pub(crate) fn process_topo_input(
    routed: Res<bbui_core::UiRoutedEvents>,
    mut maps: Query<(
        &EvaTopoMap,
        &bbui_layout::UiLayoutResult,
        &mut TopoInteraction,
    )>,
    mut cameras: Query<(&Projection, &mut Transform, Option<&TopoMarkersVisible>), With<Camera3d>>,
    mut selected: MessageWriter<TopoMarkerSelected>,
    mut view_changed: MessageWriter<TopoViewChanged>,
    mut fullscreen: MessageWriter<TopoFullscreenRequested>,
) {
    use bbui_core::{UiKeyCode, UiPointerButton, UiRoutedEvent, UiWheelUnit};
    for event in &routed.events {
        let target = match event {
            UiRoutedEvent::PointerDown { target, .. }
            | UiRoutedEvent::PointerMoved { target, .. }
            | UiRoutedEvent::PointerUp { target, .. }
            | UiRoutedEvent::PointerCancel { target, .. }
            | UiRoutedEvent::Wheel { target, .. }
            | UiRoutedEvent::Key { target, .. }
            | UiRoutedEvent::Click { target, .. } => *target,
            _ => continue,
        };
        let Ok((map, layout, mut state)) = maps.get_mut(target) else {
            continue;
        };
        let mut changed = false;
        match event {
            UiRoutedEvent::PointerDown {
                button, position, ..
            } if map.interactive
                && inside(layout.rect, *position)
                && TopoChromeGeometry::new(map, layout.rect)
                    .hit(*position)
                    .is_none() =>
            {
                state.drag = Some(*button);
            }
            UiRoutedEvent::PointerMoved {
                delta, dragging, ..
            } if map.interactive && *dragging => match state.drag {
                Some(UiPointerButton::Primary | UiPointerButton::Secondary) => {
                    state.yaw -= delta[0] * 0.007;
                    state.pitch = (state.pitch + delta[1] * 0.007).clamp(0.08, 1.56);
                    changed = true;
                }
                Some(UiPointerButton::Middle) => {
                    let right = Vec3::new(state.yaw.cos(), 0.0, -state.yaw.sin());
                    let up = Vec3::Y;
                    let distance = state.distance;
                    state.center += (-right * delta[0] + up * delta[1]) * distance * 0.002;
                    changed = true;
                }
                _ => {}
            },
            UiRoutedEvent::PointerUp { .. } | UiRoutedEvent::PointerCancel { .. } => {
                state.drag = None
            }
            UiRoutedEvent::Wheel {
                position,
                delta,
                unit,
                modifiers,
                ..
            } if map.interactive
                && inside(layout.rect, *position)
                && (modifiers.control || modifiers.super_key) =>
            {
                let amount = if *unit == UiWheelUnit::Pixels {
                    delta[1] / 60.0
                } else {
                    delta[1]
                };
                state.distance = (state.distance * (-amount * 0.11).exp()).clamp(2.5, 35.0);
                changed = true;
            }
            UiRoutedEvent::Key {
                key, pressed: true, ..
            } => {
                if let UiKeyCode::Character(key @ ('1' | '2' | '3' | '4')) = key {
                    let view = match key {
                        '1' => TopoView::Perspective,
                        '2' => TopoView::Top,
                        '3' => TopoView::Low,
                        _ => TopoView::Stack,
                    };
                    if state.view != view {
                        state.set_view(view);
                        view_changed.write(TopoViewChanged { target, view });
                        changed = true;
                    }
                } else {
                    if *key == UiKeyCode::Character('f') && map.fullscreen {
                        fullscreen.write(TopoFullscreenRequested { target });
                        continue;
                    }
                    if !map.interactive {
                        continue;
                    }
                    match key {
                        UiKeyCode::ArrowLeft => state.yaw -= 0.08,
                        UiKeyCode::ArrowRight => state.yaw += 0.08,
                        UiKeyCode::ArrowUp => state.pitch = (state.pitch + 0.08).min(1.56),
                        UiKeyCode::ArrowDown => state.pitch = (state.pitch - 0.08).max(0.08),
                        UiKeyCode::Character('+') => {
                            state.distance = (state.distance * 0.89).max(2.5)
                        }
                        UiKeyCode::Character('-') => {
                            state.distance = (state.distance * 1.12).min(35.0)
                        }
                        _ => continue,
                    }
                    changed = true;
                }
            }
            _ => {}
        }
        if let Ok((projection, mut transform, marker_visibility)) = cameras.get_mut(map.camera) {
            if changed {
                *transform = state.transform();
            }
            match event {
                UiRoutedEvent::Click {
                    position,
                    button: UiPointerButton::Primary,
                    ..
                } if inside(layout.rect, *position) => {
                    if let Some(action) = TopoChromeGeometry::new(map, layout.rect).hit(*position) {
                        match action {
                            TopoChromeHit::Fullscreen => {
                                fullscreen.write(TopoFullscreenRequested { target });
                            }
                            TopoChromeHit::ZoomIn => {
                                state.distance = (state.distance * 0.8).max(2.5);
                                *transform = state.transform();
                            }
                            TopoChromeHit::ZoomOut => {
                                state.distance = (state.distance * 1.25).min(35.0);
                                *transform = state.transform();
                            }
                            TopoChromeHit::View(view) => {
                                if state.view != view {
                                    state.set_view(view);
                                    *transform = state.transform();
                                    view_changed.write(TopoViewChanged { target, view });
                                }
                            }
                        }
                    } else if map.interactive && map.tooltip != TopoTooltip::Off {
                        let id = hit_marker(
                            map,
                            marker_visibility.is_none_or(|state| state.0),
                            layout,
                            projection,
                            &transform,
                            *position,
                        );
                        let pinned = map.pinned_marker_id(&state);
                        let next = id.filter(|id| Some(id.as_str()) != pinned);
                        if next.as_deref() != pinned {
                            if map.selected_marker_id.is_none() {
                                state.selected_marker_id = Some(next.clone());
                            }
                            selected.write(TopoMarkerSelected { target, id: next });
                        }
                    }
                }
                UiRoutedEvent::PointerMoved {
                    position,
                    dragging: false,
                    ..
                } if map.interactive && map.tooltip == TopoTooltip::Hover => {
                    let id = hit_marker(
                        map,
                        marker_visibility.is_none_or(|state| state.0),
                        layout,
                        projection,
                        &transform,
                        *position,
                    );
                    if state.hovered_marker_id != id {
                        state.hovered_marker_id = id;
                    }
                }
                UiRoutedEvent::PointerCancel { .. } => {
                    state.hovered_marker_id = None;
                }
                _ => {}
            }
        }
    }
}

fn inside(rect: bbui_layout::Rect, position: [f32; 2]) -> bool {
    position[0] >= rect.x
        && position[1] >= rect.y
        && position[0] < rect.x + rect.width
        && position[1] < rect.y + rect.height
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EvaPreset;
    use bbui_core::{UiKeyCode, UiModifiers, UiPointerButton, UiRoutedEvent, UiRoutedEvents};
    use bbui_layout::{Rect, UiLayoutResult};

    #[test]
    fn clicking_locked_marker_toggles_pin_without_changing_controlled_state() {
        let mut app = App::new();
        app.insert_resource(UiRoutedEvents::default())
            .add_message::<TopoMarkerSelected>()
            .add_message::<TopoViewChanged>()
            .add_message::<TopoFullscreenRequested>()
            .add_systems(Update, process_topo_input);
        let window = app.world_mut().spawn_empty().id();
        let camera = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Camera::default(),
                Projection::default(),
                Transform::from_xyz(0.0, 4.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
            ))
            .id();
        let mut map = EvaTopoMap::new(
            EvaTheme::new(EvaPreset::Original, bbui_style::ThemeKind::Dark),
            camera,
        );
        map.markers.push(TopoMarkerAnchor {
            id: "pin".into(),
            label: "PIN".into(),
            detail: None,
            world_position: Vec3::ZERO,
            tone: TopoTone::Amber,
            locked: true,
        });
        let target = app
            .world_mut()
            .spawn((
                map,
                TopoInteraction::default(),
                UiLayoutResult {
                    window,
                    rect: Rect::new(0.0, 0.0, 402.0, 520.0),
                    clip: None,
                    z: 0,
                    content_size: [402.0, 520.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        let click = |app: &mut App| {
            app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Click {
                window,
                target,
                button: UiPointerButton::Primary,
                click_count: 1,
                position: [201.0, 288.0],
            }];
            app.update();
        };
        click(&mut app);
        assert_eq!(
            app.world()
                .get::<TopoInteraction>(target)
                .unwrap()
                .selected_marker_id,
            Some(None)
        );
        click(&mut app);
        assert_eq!(
            app.world()
                .get::<TopoInteraction>(target)
                .unwrap()
                .selected_marker_id,
            Some(Some("pin".into()))
        );
        app.world_mut()
            .get_mut::<EvaTopoMap>(target)
            .unwrap()
            .selected_marker_id = Some(None);
        click(&mut app);
        assert_eq!(
            app.world()
                .get::<TopoInteraction>(target)
                .unwrap()
                .selected_marker_id,
            Some(Some("pin".into()))
        );
        app.world_mut()
            .get_mut::<EvaTopoMap>(target)
            .unwrap()
            .tooltip = TopoTooltip::Off;
        click(&mut app);
        assert_eq!(
            app.world()
                .get::<TopoInteraction>(target)
                .unwrap()
                .selected_marker_id,
            Some(Some("pin".into()))
        );
    }

    #[test]
    fn static_map_blocks_camera_gestures_but_allows_view_selection() {
        let mut app = App::new();
        app.insert_resource(UiRoutedEvents::default())
            .add_message::<TopoMarkerSelected>()
            .add_message::<TopoViewChanged>()
            .add_message::<TopoFullscreenRequested>()
            .add_systems(Update, process_topo_input);
        let window = app.world_mut().spawn_empty().id();
        let camera = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Camera::default(),
                Transform::default(),
                GlobalTransform::default(),
            ))
            .id();
        let mut map = EvaTopoMap::new(
            EvaTheme::new(EvaPreset::Original, bbui_style::ThemeKind::Dark),
            camera,
        );
        map.interactive = false;
        let target = app
            .world_mut()
            .spawn((
                map,
                TopoInteraction::default(),
                UiLayoutResult {
                    window,
                    rect: Rect::new(0.0, 0.0, 402.0, 520.0),
                    clip: None,
                    z: 0,
                    content_size: [402.0, 520.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        let send = |app: &mut App, event| {
            app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![event];
            app.update();
        };
        let yaw = app.world().get::<TopoInteraction>(target).unwrap().yaw;
        send(
            &mut app,
            UiRoutedEvent::PointerDown {
                window,
                target,
                button: UiPointerButton::Primary,
                position: [150.0, 150.0],
            },
        );
        send(
            &mut app,
            UiRoutedEvent::PointerMoved {
                window,
                target,
                position: [170.0, 150.0],
                delta: [20.0, 0.0],
                dragging: true,
            },
        );
        assert_eq!(app.world().get::<TopoInteraction>(target).unwrap().yaw, yaw);
        send(
            &mut app,
            UiRoutedEvent::Key {
                window,
                target,
                key: UiKeyCode::Character('2'),
                pressed: true,
                repeat: false,
                modifiers: UiModifiers::default(),
            },
        );
        assert_eq!(
            app.world().get::<TopoInteraction>(target).unwrap().view,
            TopoView::Top
        );
    }
}
