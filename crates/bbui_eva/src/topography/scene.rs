//! Retained BBUI viewport and package-owned 3D scene lifecycle.
use super::decor::mesh as gpu_mesh;
use super::*;

/// Optional scan band. A host changes only its transform as time advances;
/// terrain and annotation meshes stay retained on the GPU.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct TopoScanPulse {
    pub camera: Entity,
    pub depth: f32,
}

impl TopoScanPulse {
    pub fn set_phase(world: &mut World, entity: Entity, phase: f32) -> Result<(), TopoError> {
        if !phase.is_finite() || !(0.0..=1.0).contains(&phase) {
            return Err(TopoError::InvalidSettings);
        }
        let Some(pulse) = world.get::<Self>(entity).copied() else {
            return Err(TopoError::InvalidSettings);
        };
        let Some(camera) = world.get::<Transform>(pulse.camera).copied() else {
            return Err(TopoError::InvalidSettings);
        };
        let Some(mut transform) = world.get_mut::<Transform>(entity) else {
            return Err(TopoError::InvalidSettings);
        };
        let forward = camera.rotation * Vec3::NEG_Z;
        let up = camera.rotation * Vec3::Y;
        transform.translation =
            camera.translation + forward * pulse.depth + up * (1.9 - 3.8 * phase);
        transform.rotation = camera.rotation;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TopoScanPulseStyle {
    pub color: Option<bbui_style::Rgba>,
    pub strength: f32,
    pub depth: f32,
}

impl Default for TopoScanPulseStyle {
    fn default() -> Self {
        Self {
            color: None,
            strength: 1.0,
            depth: 3.5,
        }
    }
}

fn scan_pulse_mesh(style: &TopoStyle, pulse: TopoScanPulseStyle) -> Result<Mesh, TopoError> {
    if !pulse.strength.is_finite()
        || !(0.0..=2.0).contains(&pulse.strength)
        || !pulse.depth.is_finite()
        || !(1.0..=8.0).contains(&pulse.depth)
    {
        return Err(TopoError::InvalidSettings);
    }
    let color = pulse.color.unwrap_or(style.colors.contour_major);
    let mut positions = Vec::with_capacity(14);
    let mut colors = Vec::with_capacity(14);
    let mut indices = Vec::with_capacity(36);
    for (offset, alpha) in [
        (-0.32, 0.0),
        (-0.17, 0.12),
        (-0.035, 0.38),
        (0.0, 0.88),
        (0.035, 0.38),
        (0.17, 0.12),
        (0.32, 0.0),
    ] {
        positions.extend_from_slice(&[[-4.0, offset, 0.0], [4.0, offset, 0.0]]);
        colors
            .extend_from_slice(&[[color.0, color.1, color.2, color.3 * alpha * pulse.strength]; 2]);
    }
    for row in 0..6 {
        let base = row * 2;
        indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
    }
    Ok(gpu_mesh(positions, colors, indices))
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopoMarkerAnchor {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
    pub world_position: Vec3,
    pub tone: TopoTone,
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopoTooltip {
    Hover,
    Click,
    Off,
}

#[derive(Message, Debug, Clone, PartialEq)]
pub struct TopoMarkerSelected {
    pub target: Entity,
    pub id: Option<String>,
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopoViewChanged {
    pub target: Entity,
    pub view: TopoView,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopoReadout {
    pub label: String,
    pub value: String,
    pub progress: Option<f32>,
    pub tone: TopoTone,
}

/// A retained BBUI viewport bound to a package-created 3D scene camera.
/// The host owns the scene and publishes camera/terrain changes explicitly.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct EvaTopoMap {
    pub theme: EvaTheme,
    pub camera: Entity,
    pub title: String,
    pub japanese_title: String,
    pub subtitle: String,
    pub frame: bool,
    pub header: bool,
    pub telemetry: bool,
    pub controls: bool,
    pub fullscreen: bool,
    pub elevation_ruler: bool,
    pub elevation_range: [f32; 2],
    pub unit: String,
    pub footer: Option<String>,
    pub readouts: Vec<TopoReadout>,
    pub markers: Vec<TopoMarkerAnchor>,
    pub tooltip: TopoTooltip,
}

impl EvaTopoMap {
    pub fn new(theme: EvaTheme, camera: Entity) -> Self {
        Self {
            theme,
            camera,
            title: "TOPOGRAPHIC SURVEY".into(),
            japanese_title: "地形図".into(),
            subtitle: "ELEVATION / CONTOUR".into(),
            frame: false,
            header: true,
            telemetry: false,
            controls: true,
            fullscreen: true,
            elevation_ruler: false,
            elevation_range: [0.0, 1600.0],
            unit: "M".into(),
            footer: None,
            readouts: Vec::new(),
            markers: Vec::new(),
            tooltip: TopoTooltip::Hover,
        }
    }
    pub fn view(self) -> bbui_widgets::WidgetNode {
        bbui_widgets::WidgetNode::widget(self)
            .with_role("group")
            .with_accessible_name("Interactive topographic map")
            .with_component(bbui_core::UiFocusable)
    }
}

impl bbui_widgets::WidgetDefinition for EvaTopoMap {
    fn owns_paint() -> bool {
        true
    }
    fn validate(&self) -> Result<(), String> {
        if self.title.is_empty()
            || self.unit.is_empty()
            || !self.elevation_range.iter().all(|v| v.is_finite())
            || self.elevation_range[0] > self.elevation_range[1]
            || self.readouts.len() > 8
            || self.readouts.iter().any(|r| {
                r.label.is_empty()
                    || r.progress
                        .is_some_and(|v| !v.is_finite() || !(0.0..=1.0).contains(&v))
            })
            || self.markers.len() > 128
        {
            return Err("invalid topographic map configuration".into());
        }
        Ok(())
    }
    fn insert(&self, world: &mut World, entity: Entity) {
        world.entity_mut(entity).insert(self.clone());
        if world.get::<TopoInteraction>(entity).is_none() {
            world.entity_mut(entity).insert(TopoInteraction::default());
        }
    }
    fn default_layout(&self) -> bbui_layout::UiLayoutNode {
        bbui_layout::UiLayoutNode::leaf(
            bbui_layout::UiLength::Px(760.0),
            bbui_layout::UiLength::Px(520.0),
        )
    }
}

#[derive(Resource, Default)]
struct NextTopoLayer(usize);

/// GPU scene owned by the host. `update_elevation` modifies only the mesh asset;
/// settled scenes do not run a terrain generation system.
#[derive(Debug)]
pub struct TopoScene {
    pub camera: Entity,
    pub terrain: Entity,
    pub contours: Entity,
    pub image: Handle<Image>,
    pub mesh: Handle<Mesh>,
    pub contour_mesh: Handle<Mesh>,
    layer: usize,
    marker_entity: Option<Entity>,
    zone_entity: Option<Entity>,
    spike_entity: Option<Entity>,
    scan_entity: Option<Entity>,
    layer_entities: Vec<Entity>,
    marker_data: Vec<TopoMarker>,
    zone_data: Vec<TopoZone>,
    spike_data: Vec<TopoSpike>,
    layer_data: Vec<TopoLayer>,
}

impl TopoScene {
    pub fn spawn(
        world: &mut World,
        grid: &ElevationGrid,
        style: &TopoStyle,
    ) -> Result<Self, TopoError> {
        world.init_resource::<NextTopoLayer>();
        let next = world.resource::<NextTopoLayer>().0;
        let Some(layer) = next.checked_add(1) else {
            return Err(TopoError::InvalidSettings);
        };
        world.resource_mut::<NextTopoLayer>().0 = layer;
        let render_layer = bevy::camera::visibility::RenderLayers::from_layers(&[layer]);
        let mesh = terrain_mesh(grid, style)?;
        let contour = contour_mesh(grid, style)?;
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let contour_mesh = world.resource_mut::<Assets<Mesh>>().add(contour);
        let image = world
            .resource_mut::<Assets<Image>>()
            .add(Image::new_target_texture(
                0,
                0,
                bevy::render::render_resource::TextureFormat::Bgra8UnormSrgb,
                None,
            ));
        let background = bevy_color(style.colors.background);
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::WHITE,
                unlit: true,
                cull_mode: None,
                ..default()
            });
        let camera = world
            .spawn((
                Camera3d::default(),
                render_layer.clone(),
                bevy::render::view::Tonemapping::None,
                Camera {
                    order: -1,
                    clear_color: bevy::camera::ClearColorConfig::Custom(background),
                    ..default()
                },
                bevy::camera::RenderTarget::Image(image.clone().into()),
                Transform::from_xyz(9.0, 7.0, 11.0).looking_at(Vec3::new(0.0, 0.75, 0.0), Vec3::Y),
            ))
            .id();
        let terrain = world
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                render_layer.clone(),
            ))
            .id();
        let contours = world
            .spawn((
                Mesh3d(contour_mesh.clone()),
                MeshMaterial3d(material),
                render_layer,
            ))
            .id();
        Ok(Self {
            camera,
            terrain,
            contours,
            image,
            mesh,
            contour_mesh,
            layer,
            marker_entity: None,
            zone_entity: None,
            spike_entity: None,
            scan_entity: None,
            layer_entities: Vec::new(),
            marker_data: Vec::new(),
            zone_data: Vec::new(),
            spike_data: Vec::new(),
            layer_data: Vec::new(),
        })
    }

    fn replace_mesh(
        world: &mut World,
        old: &mut Option<Entity>,
        mesh: Mesh,
        layer: usize,
        transparent: bool,
    ) -> Entity {
        if let Some(entity) = old.take() {
            Self::retire_mesh(world, entity);
        }
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::WHITE,
                unlit: true,
                cull_mode: None,
                alpha_mode: if transparent {
                    AlphaMode::Blend
                } else {
                    AlphaMode::Opaque
                },
                ..default()
            });
        let entity = world
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                bevy::camera::visibility::RenderLayers::from_layers(&[layer]),
            ))
            .id();
        *old = Some(entity);
        entity
    }

    fn retire_mesh(world: &mut World, entity: Entity) {
        let mesh = world.get::<Mesh3d>(entity).map(|m| m.0.id());
        let material = world
            .get::<MeshMaterial3d<StandardMaterial>>(entity)
            .map(|m| m.0.id());
        world.despawn(entity);
        if let Some(id) = mesh {
            world.resource_mut::<Assets<Mesh>>().remove(id);
        }
        if let Some(id) = material {
            world.resource_mut::<Assets<StandardMaterial>>().remove(id);
        }
    }

    pub fn marker_anchors(&self, grid: &ElevationGrid, style: &TopoStyle) -> Vec<TopoMarkerAnchor> {
        let mut effective = style.clone();
        effective.spikes = self.spike_data.clone();
        self.marker_data
            .iter()
            .map(|m| TopoMarkerAnchor {
                id: m.id.clone(),
                label: m.label.clone(),
                detail: m.detail.clone(),
                tone: m.tone,
                locked: m.locked,
                world_position: Vec3::new(
                    m.position[0] * 5.0,
                    surface_y(grid, &effective, m.position[0], m.position[1]) + m.altitude + 0.16,
                    m.position[1] * 5.0,
                ),
            })
            .collect()
    }

    fn sync_map_anchors(&self, world: &mut World, grid: &ElevationGrid, style: &TopoStyle) {
        let anchors = self.marker_anchors(grid, style);
        for mut map in world.query::<&mut EvaTopoMap>().iter_mut(world) {
            if map.camera == self.camera {
                map.markers = anchors.clone();
            }
        }
    }

    pub fn set_markers(
        &mut self,
        world: &mut World,
        grid: &ElevationGrid,
        style: &TopoStyle,
        markers: &[TopoMarker],
    ) -> Result<(), TopoError> {
        let mut effective = style.clone();
        effective.spikes = self.spike_data.clone();
        let mesh = marker_mesh(grid, &effective, markers)?;
        Self::replace_mesh(world, &mut self.marker_entity, mesh, self.layer, false);
        self.marker_data = markers.to_vec();
        self.sync_map_anchors(world, grid, style);
        Ok(())
    }

    pub fn set_zones(
        &mut self,
        world: &mut World,
        grid: &ElevationGrid,
        style: &TopoStyle,
        zones: &[TopoZone],
    ) -> Result<(), TopoError> {
        let mut effective = style.clone();
        effective.spikes = self.spike_data.clone();
        let mesh = zone_mesh(grid, &effective, zones)?;
        Self::replace_mesh(world, &mut self.zone_entity, mesh, self.layer, true);
        self.zone_data = zones.to_vec();
        Ok(())
    }

    pub fn set_spikes(
        &mut self,
        world: &mut World,
        grid: &ElevationGrid,
        style: &TopoStyle,
        spikes: &[TopoSpike],
    ) -> Result<(), TopoError> {
        let mesh = spike_mesh(grid, style, spikes)?;
        let mut next_style = style.clone();
        next_style.spikes = spikes.to_vec();
        self.replace_terrain_assets(world, grid, &next_style)?;
        Self::replace_mesh(world, &mut self.spike_entity, mesh, self.layer, false);
        self.spike_data = spikes.to_vec();
        if !self.marker_data.is_empty() {
            let markers = self.marker_data.clone();
            self.set_markers(world, grid, style, &markers)?;
        }
        if !self.zone_data.is_empty() {
            let zones = self.zone_data.clone();
            self.set_zones(world, grid, style, &zones)?;
        }
        Ok(())
    }

    /// Add or replace an opt-in 3D scan band. The host supplies phase 0..1;
    /// `TopoScanPulse::set_phase` updates one transform per active frame.
    pub fn enable_scan_pulse(
        &mut self,
        world: &mut World,
        style: &TopoStyle,
        pulse: TopoScanPulseStyle,
    ) -> Result<Entity, TopoError> {
        let mesh = scan_pulse_mesh(style, pulse)?;
        let entity = Self::replace_mesh(world, &mut self.scan_entity, mesh, self.layer, true);
        world.entity_mut(entity).insert((
            TopoScanPulse {
                camera: self.camera,
                depth: pulse.depth,
            },
            Transform::default(),
        ));
        TopoScanPulse::set_phase(world, entity, 0.0)?;
        Ok(entity)
    }

    pub fn set_layers(
        &mut self,
        world: &mut World,
        grid: &ElevationGrid,
        style: &TopoStyle,
        layers: &[TopoLayer],
    ) -> Result<(), TopoError> {
        let meshes: Vec<_> = layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.visible)
            .map(|(index, layer)| {
                layer_mesh(grid, style, layer, index).map(|mesh| (mesh, layer.tilt_degrees))
            })
            .collect::<Result<_, _>>()?;
        for entity in self.layer_entities.drain(..) {
            Self::retire_mesh(world, entity);
        }
        for (mesh, tilt) in meshes {
            let mut entity = None;
            let id = Self::replace_mesh(world, &mut entity, mesh, self.layer, true);
            world
                .entity_mut(id)
                .insert(Transform::from_rotation(Quat::from_rotation_x(
                    tilt.to_radians(),
                )));
            self.layer_entities.push(id);
        }
        self.layer_data = layers.to_vec();
        Ok(())
    }

    fn replace_terrain_assets(
        &self,
        world: &mut World,
        grid: &ElevationGrid,
        style: &TopoStyle,
    ) -> Result<(), TopoError> {
        let next = terrain_mesh(grid, style)?;
        let next_contours = contour_mesh(grid, style)?;
        let mut assets = world.resource_mut::<Assets<Mesh>>();
        let Some(mut mesh) = assets.get_mut(&self.mesh) else {
            return Err(TopoError::InvalidSettings);
        };
        *mesh = next;
        drop(mesh);
        let Some(mut contours) = assets.get_mut(&self.contour_mesh) else {
            return Err(TopoError::InvalidSettings);
        };
        *contours = next_contours;
        Ok(())
    }

    pub fn update_elevation(
        &mut self,
        world: &mut World,
        grid: &ElevationGrid,
        style: &TopoStyle,
    ) -> Result<(), TopoError> {
        let mut next_style = style.clone();
        next_style.spikes = self.spike_data.clone();
        self.replace_terrain_assets(world, grid, &next_style)?;
        let markers = self.marker_data.clone();
        let zones = self.zone_data.clone();
        let spikes = self.spike_data.clone();
        let layers = self.layer_data.clone();
        if !markers.is_empty() {
            self.set_markers(world, grid, style, &markers)?;
        }
        if !zones.is_empty() {
            self.set_zones(world, grid, style, &zones)?;
        }
        if !spikes.is_empty() {
            let gauge = spike_mesh(grid, &next_style, &spikes)?;
            Self::replace_mesh(world, &mut self.spike_entity, gauge, self.layer, false);
        }
        if !layers.is_empty() {
            self.set_layers(world, grid, style, &layers)?;
        }
        self.sync_map_anchors(world, grid, style);
        Ok(())
    }

    pub fn set_view(
        &self,
        world: &mut World,
        map_entity: Entity,
        view: TopoView,
        yaw_degrees: f32,
        zoom: f32,
    ) -> Result<(), TopoError> {
        if !yaw_degrees.is_finite() || !zoom.is_finite() || !(0.3..=4.0).contains(&zoom) {
            return Err(TopoError::InvalidSettings);
        }
        let (pitch, distance): (f32, f32) = match view {
            TopoView::Perspective => (0.52, 13.0),
            TopoView::Top => (1.55, 13.0),
            TopoView::Low => (0.22, 12.0),
            TopoView::Stack => (0.75, 18.0),
        };
        if world.get::<EvaTopoMap>(map_entity).map(|map| map.camera) != Some(self.camera) {
            return Err(TopoError::InvalidSettings);
        }
        let Some(mut state) = world.get_mut::<TopoInteraction>(map_entity) else {
            return Err(TopoError::InvalidSettings);
        };
        state.view = view;
        state.yaw = yaw_degrees.to_radians();
        state.pitch = pitch;
        state.distance = (distance / zoom).clamp(2.5, 35.0);
        state.center = Vec3::new(0.0, 0.75, 0.0);
        let next = state.transform();
        let Some(mut transform) = world.get_mut::<Transform>(self.camera) else {
            return Err(TopoError::InvalidSettings);
        };
        *transform = next;
        Ok(())
    }

    pub fn despawn(self, world: &mut World) {
        let material = world
            .get::<MeshMaterial3d<StandardMaterial>>(self.terrain)
            .map(|m| m.0.id());
        world.despawn(self.camera);
        world.despawn(self.terrain);
        world.despawn(self.contours);
        world.resource_mut::<Assets<Mesh>>().remove(self.mesh.id());
        world
            .resource_mut::<Assets<Mesh>>()
            .remove(self.contour_mesh.id());
        world
            .resource_mut::<Assets<Image>>()
            .remove(self.image.id());
        if let Some(id) = material {
            world.resource_mut::<Assets<StandardMaterial>>().remove(id);
        }
        for entity in [
            self.marker_entity,
            self.zone_entity,
            self.spike_entity,
            self.scan_entity,
        ]
        .into_iter()
        .flatten()
        .chain(self.layer_entities)
        {
            Self::retire_mesh(world, entity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EvaPreset;
    use bbui_style::ThemeKind;

    #[test]
    fn host_view_change_keeps_camera_and_controls_in_sync() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<StandardMaterial>>();
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let style = TopoStyle::new(theme.clone());
        let grid = ElevationGrid::flat();
        let scene = TopoScene::spawn(&mut world, &grid, &style).unwrap();
        let map = world
            .spawn((
                EvaTopoMap::new(theme, scene.camera),
                TopoInteraction::default(),
            ))
            .id();
        scene
            .set_view(&mut world, map, TopoView::Low, 70.0, 2.0)
            .unwrap();
        let state = world.get::<TopoInteraction>(map).unwrap();
        assert_eq!(state.view, TopoView::Low);
        assert!((state.yaw.to_degrees() - 70.0).abs() < 0.001);
        assert!((state.distance - 6.0).abs() < 0.001);
        assert_eq!(
            *world.get::<Transform>(scene.camera).unwrap(),
            state.transform()
        );
        scene.despawn(&mut world);
    }

    #[test]
    fn scan_phase_moves_only_the_retained_mesh_transform() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<StandardMaterial>>();
        let style = TopoStyle::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
        let mut scene = TopoScene::spawn(&mut world, &ElevationGrid::flat(), &style).unwrap();
        let pulse = scene
            .enable_scan_pulse(&mut world, &style, TopoScanPulseStyle::default())
            .unwrap();
        let mesh = world.get::<Mesh3d>(pulse).unwrap().0.id();
        let top = world.get::<Transform>(pulse).unwrap().translation;
        TopoScanPulse::set_phase(&mut world, pulse, 0.5).unwrap();
        let middle = world.get::<Transform>(pulse).unwrap().translation;
        TopoScanPulse::set_phase(&mut world, pulse, 1.0).unwrap();
        let bottom = world.get::<Transform>(pulse).unwrap().translation;
        let up = world.get::<Transform>(scene.camera).unwrap().rotation * Vec3::Y;
        assert!(((top - middle).dot(up) - 1.9).abs() < 0.001);
        assert!(((middle - bottom).dot(up) - 1.9).abs() < 0.001);
        assert_eq!(world.get::<Mesh3d>(pulse).unwrap().0.id(), mesh);
        assert!(TopoScanPulse::set_phase(&mut world, pulse, f32::NAN).is_err());
        assert_eq!(world.get::<Transform>(pulse).unwrap().translation, bottom);
        scene.despawn(&mut world);
        assert!(world.resource::<Assets<Mesh>>().get(mesh).is_none());
    }
}
