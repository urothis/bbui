//! Retained BBUI viewport and package-owned 3D scene lifecycle.
#[cfg(feature = "terrain")]
use super::scan::{TopoTerrainMaterial, configure, extension, height_bounds};
use super::*;
use bbui_style::Rgba;

#[derive(Debug, Clone, PartialEq)]
pub struct TopoMarkerAnchor {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
    pub world_position: Vec3,
    pub tone: TopoTone,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopoZoneLabelAnchor {
    pub label: String,
    pub world_position: Vec3,
    pub color: Rgba,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopoLayerLegendItem {
    pub label: String,
    pub color: Rgba,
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
    /// Allow camera gestures, zoom, and marker interaction.
    pub interactive: bool,
    pub fullscreen: bool,
    /// Host-owned presentation state for the expand/collapse action label.
    pub expanded: bool,
    pub elevation_ruler: bool,
    pub elevation_range: [f32; 2],
    pub unit: String,
    pub footer: Option<String>,
    pub readouts: Vec<TopoReadout>,
    pub markers: Vec<TopoMarkerAnchor>,
    pub zone_labels: Vec<TopoZoneLabelAnchor>,
    pub layer_labels: Vec<TopoLayerLegendItem>,
    pub show_labels: bool,
    pub tooltip: TopoTooltip,
    /// `None` uses native selection; `Some(None)` controls the map with no pin.
    pub selected_marker_id: Option<Option<String>>,
    /// Initial selection; explicit `Some(None)` suppresses the locked-marker fallback.
    pub default_selected_marker_id: Option<Option<String>>,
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
            interactive: true,
            fullscreen: true,
            expanded: false,
            elevation_ruler: false,
            elevation_range: [0.0, 1600.0],
            unit: "M".into(),
            footer: None,
            readouts: Vec::new(),
            markers: Vec::new(),
            zone_labels: Vec::new(),
            layer_labels: Vec::new(),
            show_labels: true,
            tooltip: TopoTooltip::Hover,
            selected_marker_id: None,
            default_selected_marker_id: None,
        }
    }
    pub fn pinned_marker_id<'a>(&'a self, state: &'a TopoInteraction) -> Option<&'a str> {
        let selected = self
            .selected_marker_id
            .as_ref()
            .or(state.selected_marker_id.as_ref())
            .or(self.default_selected_marker_id.as_ref());
        match selected {
            Some(Some(id)) => self
                .markers
                .iter()
                .find(|marker| marker.id == *id)
                .map(|marker| marker.id.as_str()),
            Some(None) => None,
            None => self
                .markers
                .iter()
                .find(|marker| marker.locked)
                .map(|marker| marker.id.as_str()),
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
            || self.zone_labels.len() > 10
            || self.zone_labels.iter().any(|label| {
                label.label.trim().is_empty()
                    || !label.world_position.is_finite()
                    || [label.color.0, label.color.1, label.color.2, label.color.3]
                        .iter()
                        .any(|channel| !channel.is_finite())
            })
            || self
                .layer_labels
                .iter()
                .any(|item| item.label.trim().is_empty())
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

#[cfg(feature = "terrain")]
#[derive(Resource)]
struct TopoLayerIds {
    next: usize,
    free: Vec<usize>,
}

#[cfg(feature = "terrain")]
impl Default for TopoLayerIds {
    fn default() -> Self {
        Self {
            next: 1,
            free: Vec::new(),
        }
    }
}

#[cfg(feature = "terrain")]
impl TopoLayerIds {
    fn take(&mut self) -> Result<usize, TopoError> {
        if let Some(layer) = self.free.pop() {
            return Ok(layer);
        }
        let layer = self.next;
        self.next = self.next.checked_add(1).ok_or(TopoError::InvalidSettings)?;
        Ok(layer)
    }

    fn release(&mut self, layer: usize) {
        self.free.push(layer);
    }
}

#[cfg(feature = "terrain")]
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
    terrain_material: Handle<TopoTerrainMaterial>,
    layer: usize,
    marker_entity: Option<Entity>,
    zone_entity: Option<Entity>,
    spike_entity: Option<Entity>,
    layer_entities: Vec<Entity>,
    marker_data: Vec<TopoMarker>,
    zone_data: Vec<TopoZone>,
    spike_data: Vec<TopoSpike>,
    layer_data: Vec<TopoLayer>,
}

/// Shared retained marker visibility for scene geometry, hit testing, and
/// projected tooltips. `TopoScene::set_markers_visible` updates this state.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopoMarkersVisible(pub bool);

/// Zone visibility shared by the 3D mesh and projected labels.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopoZonesVisible(pub bool);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopoSpikesVisible(pub bool);

#[cfg(feature = "terrain")]
impl TopoScene {
    pub fn spawn(
        world: &mut World,
        grid: &ElevationGrid,
        style: &TopoStyle,
    ) -> Result<Self, TopoError> {
        let mesh = terrain_mesh(grid, style)?;
        let bounds = height_bounds(&mesh)?;
        let contour = contour_mesh(grid, style)?;
        world.init_resource::<TopoLayerIds>();
        let layer = world.resource_mut::<TopoLayerIds>().take()?;
        let render_layer = bevy::camera::visibility::RenderLayers::from_layers(&[layer]);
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
        let contour_material =
            world
                .resource_mut::<Assets<StandardMaterial>>()
                .add(StandardMaterial {
                    base_color: Color::WHITE,
                    unlit: true,
                    cull_mode: None,
                    ..default()
                });
        let terrain_material =
            world
                .resource_mut::<Assets<TopoTerrainMaterial>>()
                .add(TopoTerrainMaterial {
                    base: StandardMaterial {
                        base_color: Color::WHITE,
                        unlit: true,
                        cull_mode: None,
                        ..default()
                    },
                    extension: extension(style, grid, bounds),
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
                Projection::Perspective(PerspectiveProjection {
                    fov: 38.0_f32.to_radians(),
                    ..default()
                }),
                bevy::camera::RenderTarget::Image(image.clone().into()),
                TopoInteraction::default().transform(),
                TopoMarkersVisible(true),
                TopoZonesVisible(true),
                TopoSpikesVisible(true),
            ))
            .id();
        let terrain = world
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(terrain_material.clone()),
                render_layer.clone(),
            ))
            .id();
        let contours = world
            .spawn((
                Mesh3d(contour_mesh.clone()),
                MeshMaterial3d(contour_material),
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
            terrain_material,
            layer,
            marker_entity: None,
            zone_entity: None,
            spike_entity: None,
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

    pub fn zone_label_anchors(
        &self,
        grid: &ElevationGrid,
        style: &TopoStyle,
    ) -> Vec<TopoZoneLabelAnchor> {
        let mut effective = style.clone();
        effective.spikes = self.spike_data.clone();
        self.zone_data
            .iter()
            .filter_map(|zone| {
                let label = zone
                    .label
                    .as_ref()
                    .filter(|label| !label.trim().is_empty())?;
                let center = match &zone.shape {
                    ZoneShape::Circle { center, .. } | ZoneShape::Radial { center, .. } => *center,
                    ZoneShape::Polygon(points) => {
                        let mut area_twice = 0.0;
                        let mut weighted = [0.0; 2];
                        for (a, b) in points
                            .iter()
                            .zip(points.iter().cycle().skip(1))
                            .take(points.len())
                        {
                            let cross = a[0] * b[1] - b[0] * a[1];
                            area_twice += cross;
                            weighted[0] += (a[0] + b[0]) * cross;
                            weighted[1] += (a[1] + b[1]) * cross;
                        }
                        if area_twice.abs() > 1e-5 {
                            [
                                weighted[0] / (3.0 * area_twice),
                                weighted[1] / (3.0 * area_twice),
                            ]
                        } else {
                            let n = points.len() as f32;
                            [
                                points.iter().map(|p| p[0]).sum::<f32>() / n,
                                points.iter().map(|p| p[1]).sum::<f32>() / n,
                            ]
                        }
                    }
                };
                Some(TopoZoneLabelAnchor {
                    label: label.clone(),
                    world_position: Vec3::new(
                        center[0] * 5.0,
                        surface_y(grid, &effective, center[0], center[1]) + 0.18,
                        center[1] * 5.0,
                    ),
                    color: zone.color.unwrap_or_else(|| zone.tone.color(style)),
                })
            })
            .collect()
    }

    fn sync_map_zone_labels(&self, world: &mut World, grid: &ElevationGrid, style: &TopoStyle) {
        let labels = self.zone_label_anchors(grid, style);
        for mut map in world.query::<&mut EvaTopoMap>().iter_mut(world) {
            if map.camera == self.camera && map.zone_labels != labels {
                map.zone_labels = labels.clone();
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
        let entity = Self::replace_mesh(world, &mut self.marker_entity, mesh, self.layer, false);
        let visible = world
            .get::<TopoMarkersVisible>(self.camera)
            .is_none_or(|state| state.0);
        world.entity_mut(entity).insert(if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        self.marker_data = markers.to_vec();
        self.sync_map_anchors(world, grid, style);
        Ok(())
    }

    /// Hide or reveal retained marker geometry and its map overlays without
    /// regenerating the mesh or clearing host-supplied marker data.
    pub fn set_markers_visible(&self, world: &mut World, visible: bool) {
        if let Some(mut current) = world.get_mut::<TopoMarkersVisible>(self.camera) {
            if current.0 == visible {
                return;
            }
            current.0 = visible;
        }
        if let Some(entity) = self.marker_entity
            && let Ok(mut marker) = world.get_entity_mut(entity)
        {
            marker.insert(if visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            });
        }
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
        let entity = Self::replace_mesh(world, &mut self.zone_entity, mesh, self.layer, true);
        let visible = world
            .get::<TopoZonesVisible>(self.camera)
            .is_none_or(|state| state.0);
        world.entity_mut(entity).insert(if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        self.zone_data = zones.to_vec();
        self.sync_map_zone_labels(world, grid, style);
        Ok(())
    }

    /// Hide or reveal existing zone geometry without discarding zone data or
    /// rebuilding the terrain or zone meshes.
    pub fn set_zones_visible(&self, world: &mut World, visible: bool) {
        if let Some(mut current) = world.get_mut::<TopoZonesVisible>(self.camera) {
            if current.0 == visible {
                return;
            }
            current.0 = visible;
        }
        if let Some(entity) = self.zone_entity
            && let Ok(mut zone) = world.get_entity_mut(entity)
        {
            zone.insert(if visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            });
        }
    }

    /// Hide or reveal the retained spike gauge mesh without changing spike data.
    pub fn set_spikes_visible(&self, world: &mut World, visible: bool) {
        if let Some(mut current) = world.get_mut::<TopoSpikesVisible>(self.camera) {
            if current.0 == visible {
                return;
            }
            current.0 = visible;
        }
        if let Some(entity) = self.spike_entity
            && let Ok(mut spike) = world.get_entity_mut(entity)
        {
            spike.insert(if visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            });
        }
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
        let entity = Self::replace_mesh(world, &mut self.spike_entity, mesh, self.layer, false);
        let visible = world
            .get::<TopoSpikesVisible>(self.camera)
            .is_none_or(|state| state.0);
        world.entity_mut(entity).insert(if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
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

    /// Enable a scan line on the terrain surface. The host supplies phase
    /// 0..1; `TopoScanPulse::set_phase` updates only a GPU material uniform.
    pub fn enable_scan_pulse(
        &mut self,
        world: &mut World,
        style: &TopoStyle,
        pulse: TopoScanPulseStyle,
    ) -> Result<TopoScanPulse, TopoError> {
        configure(world, self.terrain_material.id(), style, pulse)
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
        let labels = self.layer_legend_items(style);
        for mut map in world.query::<&mut EvaTopoMap>().iter_mut(world) {
            if map.camera == self.camera && map.layer_labels != labels {
                map.layer_labels = labels.clone();
            }
        }
        Ok(())
    }

    pub fn layer_legend_items(&self, style: &TopoStyle) -> Vec<TopoLayerLegendItem> {
        self.layer_data
            .iter()
            .rev()
            .filter(|layer| layer.visible)
            .filter_map(|layer| {
                layer.label.as_ref().map(|label| TopoLayerLegendItem {
                    label: label.clone(),
                    color: layer.color.unwrap_or_else(|| layer.tone.color(style)),
                })
            })
            .collect()
    }

    /// Entities for the optional surfaces above the terrain. Hosts may control
    /// their visibility without rebuilding any mesh or material assets.
    pub fn layer_entities(&self) -> &[Entity] {
        &self.layer_entities
    }

    fn replace_terrain_assets(
        &self,
        world: &mut World,
        grid: &ElevationGrid,
        style: &TopoStyle,
    ) -> Result<(), TopoError> {
        let next = terrain_mesh(grid, style)?;
        let bounds = height_bounds(&next)?;
        let next_contours = contour_mesh(grid, style)?;
        {
            let mut assets = world.resource_mut::<Assets<Mesh>>();
            {
                let Some(mut mesh) = assets.get_mut(&self.mesh) else {
                    return Err(TopoError::InvalidSettings);
                };
                *mesh = next;
            }
            let Some(mut contours) = assets.get_mut(&self.contour_mesh) else {
                return Err(TopoError::InvalidSettings);
            };
            *contours = next_contours;
        }
        let next_extension = extension(style, grid, bounds);
        let mut materials = world.resource_mut::<Assets<TopoTerrainMaterial>>();
        let mut material = materials
            .get_mut(self.terrain_material.id())
            .ok_or(TopoError::InvalidSettings)?;
        material.extension.height_bounds = next_extension.height_bounds;
        material.extension.contour_color = next_extension.contour_color;
        material.extension.cartography = next_extension.cartography;
        material.extension.vein_color = next_extension.vein_color;
        material.extension.glow_color = next_extension.glow_color;
        material.extension.grain_color = next_extension.grain_color;
        Ok(())
    }

    /// Change contour density or colors without rebuilding the retained terrain,
    /// markers, zones, or stacked layers. Use `update_elevation` when relief,
    /// water level, or the elevation grid itself changes.
    pub fn update_contours(
        &self,
        world: &mut World,
        grid: &ElevationGrid,
        style: &TopoStyle,
    ) -> Result<(), TopoError> {
        let next_contours = contour_mesh(grid, style)?;
        let bounds = world
            .resource::<Assets<Mesh>>()
            .get(&self.mesh)
            .ok_or(TopoError::InvalidSettings)
            .and_then(height_bounds)?;
        let next_extension = extension(style, grid, bounds);
        if world
            .resource::<Assets<TopoTerrainMaterial>>()
            .get(self.terrain_material.id())
            .is_none()
            || world
                .resource::<Assets<Mesh>>()
                .get(&self.contour_mesh)
                .is_none()
        {
            return Err(TopoError::InvalidSettings);
        }
        *world
            .resource_mut::<Assets<Mesh>>()
            .get_mut(&self.contour_mesh)
            .ok_or(TopoError::InvalidSettings)? = next_contours;
        let mut materials = world.resource_mut::<Assets<TopoTerrainMaterial>>();
        let mut material = materials
            .get_mut(self.terrain_material.id())
            .ok_or(TopoError::InvalidSettings)?;
        material.extension.height_bounds = next_extension.height_bounds;
        material.extension.contour_color = next_extension.contour_color;
        material.extension.cartography = next_extension.cartography;
        material.extension.vein_color = next_extension.vein_color;
        material.extension.glow_color = next_extension.glow_color;
        material.extension.grain_color = next_extension.grain_color;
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
            let entity =
                Self::replace_mesh(world, &mut self.spike_entity, gauge, self.layer, false);
            let visible = world
                .get::<TopoSpikesVisible>(self.camera)
                .is_none_or(|state| state.0);
            world.entity_mut(entity).insert(if visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            });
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
        let (_, distance, _) = view.camera_preset();
        if world.get::<EvaTopoMap>(map_entity).map(|map| map.camera) != Some(self.camera) {
            return Err(TopoError::InvalidSettings);
        }
        let Some(state) = world.get::<TopoInteraction>(map_entity) else {
            return Err(TopoError::InvalidSettings);
        };
        if world.get::<Transform>(self.camera).is_none() {
            return Err(TopoError::InvalidSettings);
        }
        let motion = world
            .get::<TopoCameraMotion>(map_entity)
            .copied()
            .unwrap_or_else(|| TopoCameraMotion::from_interaction(state));
        let Some(mut state) = world.get_mut::<TopoInteraction>(map_entity) else {
            return Err(TopoError::InvalidSettings);
        };
        state.set_view(view);
        if view != TopoView::Top {
            state.yaw = yaw_degrees.to_radians();
        }
        state.distance = (distance / zoom).clamp(2.6, 35.0);
        world.entity_mut(map_entity).insert(motion);
        Ok(())
    }

    pub fn despawn(self, world: &mut World) {
        let material = world
            .get::<MeshMaterial3d<StandardMaterial>>(self.contours)
            .map(|m| m.0.id());
        world.despawn(self.camera);
        world.despawn(self.terrain);
        world.despawn(self.contours);
        world.resource_mut::<Assets<Mesh>>().remove(self.mesh.id());
        world
            .resource_mut::<Assets<TopoTerrainMaterial>>()
            .remove(self.terrain_material.id());
        world
            .resource_mut::<Assets<Mesh>>()
            .remove(self.contour_mesh.id());
        world
            .resource_mut::<Assets<Image>>()
            .remove(self.image.id());
        if let Some(id) = material {
            world.resource_mut::<Assets<StandardMaterial>>().remove(id);
        }
        for entity in [self.marker_entity, self.zone_entity, self.spike_entity]
            .into_iter()
            .flatten()
            .chain(self.layer_entities)
        {
            Self::retire_mesh(world, entity);
        }
        world.resource_mut::<TopoLayerIds>().release(self.layer);
    }
}

#[cfg(feature = "terrain")]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::EvaPreset;
    use bbui_style::ThemeKind;

    #[test]
    fn scene_layers_reuse_released_ids_and_failed_spawns_do_not_consume_them() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<TopoTerrainMaterial>>();
        let mut style = TopoStyle::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
        let grid = ElevationGrid::flat();
        let first = TopoScene::spawn(&mut world, &grid, &style).unwrap();
        let second = TopoScene::spawn(&mut world, &grid, &style).unwrap();
        assert_eq!((first.layer, second.layer), (1, 2));
        first.despawn(&mut world);
        style.resolution = 1;
        assert!(TopoScene::spawn(&mut world, &grid, &style).is_err());
        style.resolution = 64;
        let reused = TopoScene::spawn(&mut world, &grid, &style).unwrap();
        assert_eq!(reused.layer, 1);
        second.despawn(&mut world);
        reused.despawn(&mut world);
    }

    #[test]
    fn host_view_change_keeps_camera_and_controls_in_sync() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<TopoTerrainMaterial>>();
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
        assert!((state.distance - 2.8).abs() < 0.001);
        assert_ne!(
            *world.get::<Transform>(scene.camera).unwrap(),
            state.transform()
        );
        assert!(world.get::<TopoCameraMotion>(map).is_some());
        scene.despawn(&mut world);
    }

    #[test]
    fn marker_visibility_keeps_mesh_and_host_data_retained() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<TopoTerrainMaterial>>();
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let style = TopoStyle::new(theme.clone());
        let grid = ElevationGrid::flat();
        let mut scene = TopoScene::spawn(&mut world, &grid, &style).unwrap();
        let map = world.spawn(EvaTopoMap::new(theme, scene.camera)).id();
        let markers = [TopoMarker::new("peak", "PEAK", 0.0, 0.0)];
        scene
            .set_markers(&mut world, &grid, &style, &markers)
            .unwrap();
        let entity = scene.marker_entity.unwrap();
        let mesh = world.get::<Mesh3d>(entity).unwrap().0.id();
        assert_eq!(world.get::<EvaTopoMap>(map).unwrap().markers.len(), 1);
        scene.set_markers_visible(&mut world, false);
        assert_eq!(
            *world.get::<Visibility>(entity).unwrap(),
            Visibility::Hidden
        );
        assert!(!world.get::<TopoMarkersVisible>(scene.camera).unwrap().0);
        assert_eq!(world.get::<Mesh3d>(entity).unwrap().0.id(), mesh);
        scene.set_markers_visible(&mut world, true);
        assert_eq!(
            *world.get::<Visibility>(entity).unwrap(),
            Visibility::Visible
        );
        assert!(world.get::<TopoMarkersVisible>(scene.camera).unwrap().0);
        assert_eq!(world.get::<EvaTopoMap>(map).unwrap().markers.len(), 1);
        assert_eq!(world.get::<Mesh3d>(entity).unwrap().0.id(), mesh);
        scene.despawn(&mut world);
    }

    #[test]
    fn zone_visibility_keeps_geometry_and_survives_data_updates() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<TopoTerrainMaterial>>();
        let style = TopoStyle::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
        let grid = ElevationGrid::flat();
        let mut scene = TopoScene::spawn(&mut world, &grid, &style).unwrap();
        let zones = [TopoZone {
            label: Some("SECTOR N".into()),
            shape: ZoneShape::Circle {
                center: [0.0, 0.0],
                radius: 0.3,
            },
            tone: TopoTone::Red,
            color: None,
            opacity: 0.3,
            contour_aware: true,
        }];
        scene.set_zones(&mut world, &grid, &style, &zones).unwrap();
        let labels = scene.zone_label_anchors(&grid, &style);
        assert_eq!(labels.len(), 1);
        assert_eq!(labels[0].label, "SECTOR N");
        assert_eq!(labels[0].color, TopoTone::Red.color(&style));
        let entity = scene.zone_entity.unwrap();
        let mesh = world.get::<Mesh3d>(entity).unwrap().0.id();
        scene.set_zones_visible(&mut world, false);
        assert_eq!(
            *world.get::<Visibility>(entity).unwrap(),
            Visibility::Hidden
        );
        assert_eq!(world.get::<Mesh3d>(entity).unwrap().0.id(), mesh);
        scene.set_zones(&mut world, &grid, &style, &zones).unwrap();
        let updated = scene.zone_entity.unwrap();
        assert_eq!(
            *world.get::<Visibility>(updated).unwrap(),
            Visibility::Hidden
        );
        scene.set_zones_visible(&mut world, true);
        assert_eq!(
            *world.get::<Visibility>(updated).unwrap(),
            Visibility::Visible
        );
        scene.despawn(&mut world);
    }

    #[test]
    fn layer_legend_tracks_visible_labeled_layers_and_color_override() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<TopoTerrainMaterial>>();
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let style = TopoStyle::new(theme.clone());
        let grid = ElevationGrid::flat();
        let mut scene = TopoScene::spawn(&mut world, &grid, &style).unwrap();
        let map = world.spawn(EvaTopoMap::new(theme, scene.camera)).id();
        let mut thermal = TopoLayer::new("thermal", LayerKind::Heatmap);
        thermal.label = Some("THERMAL".into());
        thermal.color = Some(Rgba::new(0.3, 0.5, 0.7, 1.0));
        let mut grid_layer = TopoLayer::new("grid", LayerKind::Grid);
        grid_layer.label = Some("GRID".into());
        scene
            .set_layers(&mut world, &grid, &style, &[thermal.clone(), grid_layer])
            .unwrap();
        let labels = &world.get::<EvaTopoMap>(map).unwrap().layer_labels;
        assert_eq!(labels.len(), 2);
        assert_eq!(labels[0].label, "GRID");
        assert_eq!(labels[1].color, thermal.color.unwrap());
        thermal.visible = false;
        scene
            .set_layers(&mut world, &grid, &style, &[thermal])
            .unwrap();
        assert!(
            world
                .get::<EvaTopoMap>(map)
                .unwrap()
                .layer_labels
                .is_empty()
        );
        scene.despawn(&mut world);
    }

    #[test]
    fn controlled_marker_selection_and_explicit_clear_override_locked_fallback() {
        let mut map = EvaTopoMap::new(
            EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
            Entity::PLACEHOLDER,
        );
        map.markers = [("locked", true), ("other", false)]
            .into_iter()
            .map(|(id, locked)| TopoMarkerAnchor {
                id: id.into(),
                label: id.into(),
                detail: None,
                world_position: Vec3::ZERO,
                tone: TopoTone::Amber,
                locked,
            })
            .collect();
        let mut state = TopoInteraction::default();
        assert_eq!(map.pinned_marker_id(&state), Some("locked"));
        map.default_selected_marker_id = Some(None);
        assert_eq!(map.pinned_marker_id(&state), None);
        state.selected_marker_id = Some(Some("other".into()));
        assert_eq!(map.pinned_marker_id(&state), Some("other"));
        map.selected_marker_id = Some(Some("locked".into()));
        assert_eq!(map.pinned_marker_id(&state), Some("locked"));
        map.selected_marker_id = Some(None);
        assert_eq!(map.pinned_marker_id(&state), None);
        map.selected_marker_id = Some(Some("missing".into()));
        assert_eq!(map.pinned_marker_id(&state), None);
    }

    #[test]
    fn scan_phase_changes_material_without_rebuilding_mesh() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<TopoTerrainMaterial>>();
        let style = TopoStyle::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
        let mut scene = TopoScene::spawn(&mut world, &ElevationGrid::flat(), &style).unwrap();
        let pulse = scene
            .enable_scan_pulse(&mut world, &style, TopoScanPulseStyle::default())
            .unwrap();
        let mesh = scene.mesh.id();
        pulse.set_phase(&mut world, 0.5).unwrap();
        let material = world
            .resource::<Assets<TopoTerrainMaterial>>()
            .get(scene.terrain_material.id())
            .unwrap();
        assert_eq!(material.extension.params.x, 0.5);
        assert_eq!(
            material.extension.height_bounds.x,
            material.extension.height_bounds.y
        );
        assert_eq!(world.get::<Mesh3d>(scene.terrain).unwrap().0.id(), mesh);
        scene
            .set_spikes(
                &mut world,
                &ElevationGrid::flat(),
                &style,
                &[TopoSpike {
                    position: [0.0, 0.0],
                    amplitude: 1.0,
                    ..Default::default()
                }],
            )
            .unwrap();
        let bounds = world
            .resource::<Assets<TopoTerrainMaterial>>()
            .get(scene.terrain_material.id())
            .unwrap()
            .extension
            .height_bounds;
        assert!(bounds.y > bounds.x, "spike must extend scan height range");
        assert!(pulse.set_phase(&mut world, f32::NAN).is_err());
        assert_eq!(
            world
                .resource::<Assets<TopoTerrainMaterial>>()
                .get(scene.terrain_material.id())
                .unwrap()
                .extension
                .params
                .x,
            0.5
        );
        let mut changed = style.clone();
        changed.contour_levels = 44;
        changed.colors.contour = bbui_style::Rgba(0.2, 0.8, 0.4, 1.0);
        changed.colors.vein = bbui_style::Rgba(0.1, 0.3, 0.7, 1.0);
        changed.cartography.veins = 0.4;
        changed.cartography.glow = 0.5;
        changed.cartography.grain = 0.2;
        scene
            .update_elevation(&mut world, &ElevationGrid::flat(), &changed)
            .unwrap();
        let material = world
            .resource::<Assets<TopoTerrainMaterial>>()
            .get(scene.terrain_material.id())
            .unwrap();
        assert_eq!(material.extension.height_bounds.z, 44.0);
        assert_eq!(material.extension.contour_color.y, 0.8);
        assert_eq!(material.extension.vein_color.z, 0.7);
        assert_eq!(
            material.extension.cartography,
            Vec4::new(0.4, 0.5, 0.2, 0.0)
        );
        assert_eq!(material.extension.params.x, 0.5);
        assert_eq!(world.get::<Mesh3d>(scene.terrain).unwrap().0.id(), mesh);
        scene.despawn(&mut world);
        assert!(world.resource::<Assets<Mesh>>().get(mesh).is_none());
    }

    #[test]
    fn contour_step_changes_keep_terrain_and_scan_phase_retained() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<TopoTerrainMaterial>>();
        let grid = ElevationGrid::new(2, 2, vec![0.0, 30.0, 70.0, 100.0], None).unwrap();
        let mut style = TopoStyle::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
        style.resolution = 64;
        let mut scene = TopoScene::spawn(&mut world, &grid, &style).unwrap();
        let pulse = scene
            .enable_scan_pulse(&mut world, &style, TopoScanPulseStyle::default())
            .unwrap();
        pulse.set_phase(&mut world, 0.4).unwrap();
        let terrain = scene.mesh.id();
        let contour = scene.contour_mesh.id();
        style.elevation_step = Some(5.0);
        scene.update_contours(&mut world, &grid, &style).unwrap();
        assert_eq!(world.get::<Mesh3d>(scene.terrain).unwrap().0.id(), terrain);
        assert_eq!(world.get::<Mesh3d>(scene.contours).unwrap().0.id(), contour);
        let material = world
            .resource::<Assets<TopoTerrainMaterial>>()
            .get(scene.terrain_material.id())
            .unwrap();
        assert_eq!(material.extension.height_bounds.z, 20.0);
        assert_eq!(material.extension.params.x, 0.4);
        scene.despawn(&mut world);
    }
}
