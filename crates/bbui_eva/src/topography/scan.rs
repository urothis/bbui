//! GPU scan shading for the terrain surface. Only a small material uniform
//! changes while the host advances the scan; the terrain mesh stays retained.

use bevy::{
    asset::{Asset, AssetId, Assets},
    math::Vec4,
    mesh::{Mesh, VertexAttributeValues},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin, PbrPlugin, StandardMaterial},
    prelude::{App, World},
    reflect::TypePath,
    render::{RenderApp, render_resource::AsBindGroup},
    shader::ShaderRef,
};

use super::{TopoError, TopoStyle};

#[derive(Asset, AsBindGroup, Clone, Debug, TypePath)]
pub(crate) struct TopoScanExtension {
    /// Phase, strength, width, enabled.
    #[uniform(100)]
    pub params: Vec4,
    #[uniform(101)]
    pub color: Vec4,
    /// Lowest and highest elevations in the retained terrain mesh.
    #[uniform(102)]
    pub height_bounds: Vec4,
    /// Source-inspired micro contour color. The mesh carries major lines.
    #[uniform(103)]
    pub contour_color: Vec4,
    /// Vein, optical glow, film grain, and reserved strength.
    #[uniform(104)]
    pub cartography: Vec4,
    #[uniform(105)]
    pub vein_color: Vec4,
    #[uniform(106)]
    pub glow_color: Vec4,
    #[uniform(107)]
    pub grain_color: Vec4,
}

impl MaterialExtension for TopoScanExtension {
    fn fragment_shader() -> ShaderRef {
        "embedded://bbui_eva/topography/scan.wesl".into()
    }
}

pub(crate) type TopoTerrainMaterial = ExtendedMaterial<StandardMaterial, TopoScanExtension>;

pub(crate) fn register(app: &mut App) {
    app.init_resource::<Assets<TopoTerrainMaterial>>();
    if app.get_sub_app(RenderApp).is_some() && app.is_plugin_added::<PbrPlugin>() {
        bevy::asset::embedded_asset!(app, "scan.wesl");
        app.add_plugins(MaterialPlugin::<TopoTerrainMaterial>::default());
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TopoScanPulseStyle {
    pub color: Option<bbui_style::Rgba>,
    pub strength: f32,
    /// Half-width of the soft edge as a fraction of the terrain height range.
    pub width: f32,
}

impl Default for TopoScanPulseStyle {
    fn default() -> Self {
        Self {
            color: None,
            strength: 1.0,
            width: 0.06,
        }
    }
}

impl TopoScanPulseStyle {
    fn validate(self) -> Result<(), TopoError> {
        if !self.strength.is_finite()
            || !(0.0..=2.0).contains(&self.strength)
            || !self.width.is_finite()
            || !(0.004..=0.15).contains(&self.width)
            || self
                .color
                .is_some_and(|c| ![c.0, c.1, c.2, c.3].iter().all(|v| v.is_finite()))
        {
            return Err(TopoError::InvalidSettings);
        }
        Ok(())
    }
}

/// A typed handle to the terrain scan uniform; it never uploads terrain
/// vertices as phase changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TopoScanPulse {
    material: AssetId<TopoTerrainMaterial>,
}

impl TopoScanPulse {
    pub(crate) fn new(material: AssetId<TopoTerrainMaterial>) -> Self {
        Self { material }
    }

    pub fn set_phase(self, world: &mut World, phase: f32) -> Result<(), TopoError> {
        if !phase.is_finite() || !(0.0..=1.0).contains(&phase) {
            return Err(TopoError::InvalidSettings);
        }
        let Some(current) = world
            .resource::<Assets<TopoTerrainMaterial>>()
            .get(self.material)
            .map(|material| material.extension.params.x)
        else {
            return Err(TopoError::InvalidSettings);
        };
        if current == phase {
            return Ok(());
        }
        let mut materials = world.resource_mut::<Assets<TopoTerrainMaterial>>();
        let Some(mut material) = materials.get_mut(self.material) else {
            return Err(TopoError::InvalidSettings);
        };
        material.extension.params.x = phase;
        Ok(())
    }
}

pub(crate) fn height_bounds(mesh: &Mesh) -> Result<(f32, f32), TopoError> {
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return Err(TopoError::InvalidSettings);
    };
    let (low, high) = positions
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |bounds, position| {
            (bounds.0.min(position[1]), bounds.1.max(position[1]))
        });
    if !low.is_finite() || !high.is_finite() {
        return Err(TopoError::InvalidSettings);
    }
    Ok((low, high))
}

pub(crate) fn extension(
    style: &TopoStyle,
    grid: &super::ElevationGrid,
    bounds: (f32, f32),
) -> TopoScanExtension {
    let color = style.colors.contour_major;
    let contour = style.colors.contour;
    let span = (grid.range[1] - grid.range[0]).max(0.0001);
    let levels = style
        .elevation_step
        .map(|step| (span / step).ceil())
        .unwrap_or(style.contour_levels as f32)
        .clamp(2.0, 128.0);
    TopoScanExtension {
        params: Vec4::ZERO,
        color: Vec4::new(color.0, color.1, color.2, color.3),
        height_bounds: Vec4::new(
            bounds.0,
            bounds.1,
            levels,
            if style.theme.kind == bbui_style::ThemeKind::Dark {
                1.0
            } else {
                0.0
            },
        ),
        contour_color: Vec4::new(contour.0, contour.1, contour.2, contour.3),
        cartography: Vec4::new(
            style.cartography.veins,
            style.cartography.glow,
            style.cartography.grain,
            0.0,
        ),
        vein_color: Vec4::new(
            style.colors.vein.0,
            style.colors.vein.1,
            style.colors.vein.2,
            style.colors.vein.3,
        ),
        glow_color: Vec4::new(
            style.colors.glow.0,
            style.colors.glow.1,
            style.colors.glow.2,
            style.colors.glow.3,
        ),
        grain_color: Vec4::new(
            style.colors.grain_tint.0,
            style.colors.grain_tint.1,
            style.colors.grain_tint.2,
            style.colors.grain_tint.3,
        ),
    }
}

pub(crate) fn configure(
    world: &mut World,
    material_id: AssetId<TopoTerrainMaterial>,
    style: &TopoStyle,
    pulse: TopoScanPulseStyle,
) -> Result<TopoScanPulse, TopoError> {
    pulse.validate()?;
    let color = pulse.color.unwrap_or(style.colors.contour_major);
    let mut materials = world.resource_mut::<Assets<TopoTerrainMaterial>>();
    let Some(mut material) = materials.get_mut(material_id) else {
        return Err(TopoError::InvalidSettings);
    };
    material.extension.params = Vec4::new(0.0, pulse.strength, pulse.width, 1.0);
    material.extension.color = Vec4::new(color.0, color.1, color.2, color.3);
    Ok(TopoScanPulse::new(material_id))
}
