//! Native pointer, keyboard, camera, and marker selection flow.
use super::chrome::{TopoChromeGeometry, TopoChromeHit};
use super::*;
use bevy::ecs::system::SystemParam;

#[derive(Component, Debug, Clone, PartialEq)]
pub struct TopoInteraction {
    pub view: TopoView,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub center: Vec3,
    drag: Option<TopoDragMode>,
    /// `None` has not been selected locally; `Some(None)` explicitly clears the pin.
    pub selected_marker_id: Option<Option<String>>,
    pub hovered_marker_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TopoDragMode {
    Orbit,
    Pan,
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
        TopoCameraPose::from(self).transform()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TopoCameraPose {
    yaw: f32,
    pitch: f32,
    distance: f32,
    center: Vec3,
}

impl From<&TopoInteraction> for TopoCameraPose {
    fn from(state: &TopoInteraction) -> Self {
        Self {
            yaw: state.yaw,
            pitch: state.pitch,
            distance: state.distance,
            center: state.center,
        }
    }
}

impl TopoCameraPose {
    fn transform(self) -> Transform {
        let direction = Vec3::new(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.cos() * self.pitch.cos(),
        );
        Transform::from_translation(self.center + direction * self.distance)
            .looking_at(self.center, Vec3::Y)
    }

    fn advance(&mut self, target: Self, dt: f32) -> bool {
        let delta = (target.yaw - self.yaw).abs()
            + (target.pitch - self.pitch).abs()
            + (target.distance - self.distance).abs()
            + (target.center.x - self.center.x).abs()
            + (target.center.y - self.center.y).abs()
            + (target.center.z - self.center.z).abs();
        if delta <= 2e-4 {
            *self = target;
            return false;
        }
        let ease = 1.0 - (-9.0 * dt.clamp(0.0, 0.05)).exp();
        self.yaw += (target.yaw - self.yaw) * ease;
        self.pitch += (target.pitch - self.pitch) * ease;
        self.distance += (target.distance - self.distance) * ease;
        self.center += (target.center - self.center) * ease;
        true
    }
}

/// Present only while the map's camera is easing toward the host or input target.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct TopoCameraMotion {
    current: TopoCameraPose,
}

impl TopoCameraMotion {
    #[cfg(any(feature = "terrain", test))]
    pub(crate) fn from_interaction(state: &TopoInteraction) -> Self {
        Self {
            current: TopoCameraPose::from(state),
        }
    }
}

pub(crate) fn advance_topo_camera_motion(
    time: Option<Res<Time>>,
    mut maps: Query<(Entity, &EvaTopoMap, &TopoInteraction, &mut TopoCameraMotion)>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
    mut commands: Commands,
) {
    for (entity, map, target, mut motion) in &mut maps {
        let goal = TopoCameraPose::from(target);
        let moving = if let Some(time) = &time {
            motion.current.advance(goal, time.delta_secs())
        } else {
            // Minimal ECS hosts may register Eva without Bevy's clock.
            motion.current = goal;
            false
        };
        if let Ok(mut transform) = cameras.get_mut(map.camera) {
            *transform = motion.current.transform();
        }
        if !moving {
            commands.entity(entity).remove::<TopoCameraMotion>();
        }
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

#[derive(SystemParam)]
pub(crate) struct TopoMotionInput<'w, 's> {
    moving: Query<'w, 's, (), With<TopoCameraMotion>>,
    commands: Commands<'w, 's>,
}

pub(crate) fn process_topo_input(
    routed: Res<bbui_core::UiRoutedEvents>,
    mut maps: Query<(
        &EvaTopoMap,
        &bbui_layout::UiLayoutResult,
        &mut TopoInteraction,
    )>,
    cameras: Query<(&Projection, &Transform, Option<&TopoMarkersVisible>), With<Camera3d>>,
    mut selected: MessageWriter<TopoMarkerSelected>,
    mut view_changed: MessageWriter<TopoViewChanged>,
    mut fullscreen: MessageWriter<TopoFullscreenRequested>,
    mut motion: TopoMotionInput,
) {
    use bbui_core::{UiKeyCode, UiPointerButton, UiRoutedEvent, UiWheelUnit};
    let mut motion_starts = Vec::new();
    for event in &routed.events {
        let target = match event {
            UiRoutedEvent::PointerDown { target, .. }
            | UiRoutedEvent::PointerDownWithModifiers { target, .. }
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
        let initial_pose = TopoCameraPose::from(&*state);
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
                state.drag = match button {
                    UiPointerButton::Primary => Some(TopoDragMode::Orbit),
                    UiPointerButton::Secondary | UiPointerButton::Middle => Some(TopoDragMode::Pan),
                    UiPointerButton::Other(_) => None,
                };
            }
            UiRoutedEvent::PointerDownWithModifiers {
                button,
                position,
                modifiers,
                ..
            } if map.interactive
                && inside(layout.rect, *position)
                && TopoChromeGeometry::new(map, layout.rect)
                    .hit(*position)
                    .is_none() =>
            {
                state.drag = match button {
                    UiPointerButton::Primary if modifiers.shift => Some(TopoDragMode::Pan),
                    UiPointerButton::Primary => Some(TopoDragMode::Orbit),
                    UiPointerButton::Secondary | UiPointerButton::Middle => Some(TopoDragMode::Pan),
                    UiPointerButton::Other(_) => None,
                };
            }
            UiRoutedEvent::PointerMoved {
                delta, dragging, ..
            } if map.interactive && *dragging => match state.drag {
                Some(TopoDragMode::Orbit) => {
                    state.yaw -= delta[0] * 0.0075;
                    state.pitch = (state.pitch + delta[1] * 0.0065)
                        .clamp(16.0_f32.to_radians(), 88.5_f32.to_radians());
                    changed = true;
                }
                Some(TopoDragMode::Pan) => {
                    let viewport = TopoChromeGeometry::new(map, layout.rect).viewport;
                    let scale = state.distance * 2.0 * 19.0_f32.to_radians().tan()
                        / viewport.height.max(1.0);
                    let pan_right = -delta[0] * scale;
                    let pan_forward = delta[1] * scale / state.pitch.sin().max(0.45);
                    let (sin_yaw, cos_yaw) = state.yaw.sin_cos();
                    let aspect = (viewport.width / viewport.height).clamp(0.65, 3.0);
                    let zoom_fraction = ((35.0 - state.distance) / (35.0 - 2.6)).clamp(0.0, 1.0);
                    let half_visible_y = state.distance * 19.0_f32.to_radians().tan();
                    let half_visible_x = half_visible_y * aspect;
                    let limit = |visible_half: f32| {
                        3.6_f32
                            .min((0.35 + 0.65 * zoom_fraction) * 5.0)
                            .min((5.0 - visible_half * 0.55).max(0.3))
                    };
                    state.center.x = (state.center.x + pan_right * cos_yaw - pan_forward * sin_yaw)
                        .clamp(-limit(half_visible_x), limit(half_visible_x));
                    state.center.z = (state.center.z - pan_right * sin_yaw - pan_forward * cos_yaw)
                        .clamp(-limit(half_visible_y), limit(half_visible_y));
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
                state.distance = (state.distance * (-amount * 0.11).exp()).clamp(2.6, 35.0);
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
                        UiKeyCode::ArrowUp => {
                            state.pitch = (state.pitch + 0.08).min(88.5_f32.to_radians())
                        }
                        UiKeyCode::ArrowDown => {
                            state.pitch = (state.pitch - 0.08).max(16.0_f32.to_radians())
                        }
                        UiKeyCode::Character('+') => {
                            state.distance = (state.distance * 0.89).max(2.6)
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
        if let Ok((projection, transform, marker_visibility)) = cameras.get(map.camera) {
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
                                state.distance = (state.distance * 0.82).max(2.6);
                                changed = true;
                            }
                            TopoChromeHit::ZoomOut => {
                                state.distance = (state.distance * 1.22).min(35.0);
                                changed = true;
                            }
                            TopoChromeHit::View(view) => {
                                if state.view != view {
                                    state.set_view(view);
                                    changed = true;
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
                            transform,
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
                        transform,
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
        if changed
            && motion.moving.get(target).is_err()
            && !motion_starts.iter().any(|(id, _)| *id == target)
        {
            motion_starts.push((target, initial_pose));
        }
    }
    for (entity, current) in motion_starts {
        motion
            .commands
            .entity(entity)
            .insert(TopoCameraMotion { current });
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
    fn shift_drag_pans_on_terrain_plane_without_changing_orbit() {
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
                Projection::default(),
                Transform::default(),
            ))
            .id();
        let target = app
            .world_mut()
            .spawn((
                EvaTopoMap::new(
                    EvaTheme::new(EvaPreset::Original, bbui_style::ThemeKind::Dark),
                    camera,
                ),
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
        app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![
            UiRoutedEvent::PointerDown {
                window,
                target,
                button: UiPointerButton::Primary,
                position: [190.0, 300.0],
            },
            UiRoutedEvent::PointerDownWithModifiers {
                window,
                target,
                button: UiPointerButton::Primary,
                position: [190.0, 300.0],
                modifiers: UiModifiers {
                    shift: true,
                    ..Default::default()
                },
            },
            UiRoutedEvent::PointerMoved {
                window,
                target,
                position: [240.0, 320.0],
                delta: [50.0, 20.0],
                dragging: true,
            },
        ];
        app.update();
        let state = app.world().get::<TopoInteraction>(target).unwrap();
        let initial = TopoInteraction::default();
        assert_eq!(state.yaw, initial.yaw);
        assert_eq!(state.pitch, initial.pitch);
        assert_eq!(state.center.y, initial.center.y);
        assert_ne!(state.center.x, initial.center.x);
        assert_ne!(state.center.z, initial.center.z);
        let motion = app.world().get::<TopoCameraMotion>(target).unwrap();
        assert_eq!(motion.current, TopoCameraPose::from(&initial));
        let mut current = motion.current;
        assert!(current.advance(TopoCameraPose::from(state), 1.0 / 60.0));
        assert_ne!(current.transform(), initial.transform());
        assert_ne!(current.transform(), state.transform());
        assert_eq!(
            *app.world().get::<Transform>(camera).unwrap(),
            Transform::default()
        );
    }

    #[test]
    fn camera_easing_matches_source_rate_and_stops_after_settling() {
        let initial = TopoInteraction::default();
        let mut target = initial.clone();
        target.set_view(TopoView::Low);
        let goal = TopoCameraPose::from(&target);
        let mut current = TopoCameraPose::from(&initial);
        assert!(current.advance(goal, 1.0 / 60.0));
        let ease = 1.0 - (-9.0_f32 / 60.0).exp();
        assert!(
            (current.distance - (initial.distance + (target.distance - initial.distance) * ease))
                .abs()
                < 1e-6
        );
        for _ in 0..180 {
            if !current.advance(goal, 1.0 / 60.0) {
                break;
            }
        }
        assert_eq!(current, goal);
        assert!(!current.advance(goal, 1.0 / 60.0));
    }

    #[test]
    fn active_camera_motion_updates_transform_then_removes_its_idle_work() {
        use std::time::Duration;

        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.add_systems(
            Update,
            advance_topo_camera_motion
                .run_if(|moving: Query<(), With<TopoCameraMotion>>| !moving.is_empty()),
        );
        let initial = TopoInteraction::default();
        let camera = app
            .world_mut()
            .spawn((Camera3d::default(), initial.transform()))
            .id();
        let mut target = initial.clone();
        target.set_view(TopoView::Low);
        let map = app
            .world_mut()
            .spawn((
                EvaTopoMap::new(
                    EvaTheme::new(EvaPreset::Original, bbui_style::ThemeKind::Dark),
                    camera,
                ),
                target.clone(),
                TopoCameraMotion::from_interaction(&initial),
            ))
            .id();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(1.0 / 60.0));
        app.update();
        let first = *app.world().get::<Transform>(camera).unwrap();
        assert_ne!(first, initial.transform());
        assert_ne!(first, target.transform());
        for _ in 0..180 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_secs_f32(1.0 / 60.0));
            app.update();
        }
        assert!(app.world().get::<TopoCameraMotion>(map).is_none());
        assert_eq!(
            *app.world().get::<Transform>(camera).unwrap(),
            target.transform()
        );
        let settled = *app.world().get::<Transform>(camera).unwrap();
        app.update();
        assert_eq!(*app.world().get::<Transform>(camera).unwrap(), settled);
    }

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
        app.insert_resource(Time::<()>::default());
        app.insert_resource(UiRoutedEvents::default())
            .add_message::<TopoMarkerSelected>()
            .add_message::<TopoViewChanged>()
            .add_message::<TopoFullscreenRequested>()
            .add_systems(
                Update,
                (
                    process_topo_input,
                    advance_topo_camera_motion
                        .run_if(|moving: Query<(), With<TopoCameraMotion>>| !moving.is_empty()),
                )
                    .chain(),
            );
        let window = app.world_mut().spawn_empty().id();
        let camera = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Camera::default(),
                TopoInteraction::default().transform(),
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
        let before_view = *app.world().get::<Transform>(camera).unwrap();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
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
        assert!(app.world().get::<TopoCameraMotion>(target).is_some());
        let eased = *app.world().get::<Transform>(camera).unwrap();
        assert_ne!(eased, before_view);
        assert_ne!(
            eased,
            app.world()
                .get::<TopoInteraction>(target)
                .unwrap()
                .transform()
        );
    }
}
