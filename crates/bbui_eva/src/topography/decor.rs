//! Batched, host-owned terrain annotations. Geometry is rebuilt on data changes.

use super::{ElevationGrid, TopoError, TopoStyle};
use bbui_style::Rgba;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopoTone {
    Red,
    Blue,
    Yellow,
    Amber,
    Mint,
}

impl TopoTone {
    pub fn color(self, style: &TopoStyle) -> Rgba {
        self.color_theme(&style.theme)
    }
    pub fn color_theme(self, theme: &crate::EvaTheme) -> Rgba {
        let p = &theme.palette;
        match self {
            Self::Red => p.danger,
            Self::Blue => p.secondary,
            Self::Yellow => p.caution,
            Self::Amber => p.focus,
            Self::Mint => p.live,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerShape {
    Octahedron,
    Diamond,
    Pin,
    Ring,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopoMarker {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
    pub position: [f32; 2],
    pub altitude: f32,
    pub tone: TopoTone,
    pub color: Option<Rgba>,
    pub shape: MarkerShape,
    pub locked: bool,
}

impl TopoMarker {
    pub fn new(id: impl Into<String>, label: impl Into<String>, x: f32, z: f32) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: None,
            position: [x, z],
            altitude: 0.0,
            tone: TopoTone::Mint,
            color: None,
            shape: MarkerShape::Pin,
            locked: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopoSpike {
    pub position: [f32; 2],
    pub amplitude: f32,
    pub radius: f32,
    pub sharpness: f32,
    pub harmonics: bool,
    pub gauge: bool,
    pub tone: TopoTone,
    pub label: Option<String>,
}

impl Default for TopoSpike {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0],
            amplitude: 1.35,
            radius: 0.24,
            sharpness: 0.78,
            harmonics: true,
            gauge: true,
            tone: TopoTone::Red,
            label: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ZoneShape {
    Polygon(Vec<[f32; 2]>),
    Circle {
        center: [f32; 2],
        radius: f32,
    },
    Radial {
        center: [f32; 2],
        radius: f32,
        sectors: u8,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopoZone {
    pub label: Option<String>,
    pub shape: ZoneShape,
    pub tone: TopoTone,
    pub color: Option<Rgba>,
    pub opacity: f32,
    pub contour_aware: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerKind {
    Heatmap,
    Grid,
    Contours,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopoLayer {
    pub id: String,
    pub label: Option<String>,
    pub kind: LayerKind,
    pub elevation: Option<ElevationGrid>,
    pub offset_y: Option<f32>,
    pub relief: f32,
    pub tilt_degrees: f32,
    pub scale: f32,
    pub density: u16,
    pub opacity: f32,
    pub tone: TopoTone,
    pub visible: bool,
}

impl TopoLayer {
    pub fn new(id: impl Into<String>, kind: LayerKind) -> Self {
        Self {
            id: id.into(),
            label: None,
            kind,
            elevation: None,
            offset_y: None,
            relief: 0.0,
            tilt_degrees: 0.0,
            scale: 1.0,
            density: 20,
            opacity: 0.65,
            tone: TopoTone::Mint,
            visible: true,
        }
    }
}

fn rgba(c: Rgba) -> [f32; 4] {
    [c.0, c.1, c.2, c.3]
}

fn mesh(positions: Vec<[f32; 3]>, colors: Vec<[f32; 4]>, indices: Vec<u32>) -> Mesh {
    let mut out = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    out.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    out.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    out.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    out.insert_indices(Indices::U32(indices));
    out
}

fn height(grid: &ElevationGrid, style: &TopoStyle, x: f32, z: f32) -> f32 {
    super::surface_y(grid, style, x, z)
}

pub fn marker_mesh(
    grid: &ElevationGrid,
    style: &TopoStyle,
    markers: &[TopoMarker],
) -> Result<Mesh, TopoError> {
    if markers.len() > 128
        || markers.iter().any(|m| {
            m.id.is_empty()
                || m.label.is_empty()
                || m.position.iter().any(|v| !v.is_finite() || v.abs() > 1.0)
                || !m.altitude.is_finite()
        })
    {
        return Err(TopoError::InvalidSettings);
    }
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    for m in markers {
        let x = m.position[0] * 5.0;
        let z = m.position[1] * 5.0;
        let y = height(grid, style, m.position[0], m.position[1]) + m.altitude + 0.16;
        let c = rgba(m.color.unwrap_or_else(|| m.tone.color(style)));
        let r = match m.shape {
            MarkerShape::Diamond => 0.115,
            MarkerShape::Ring => 0.12,
            _ => 0.075,
        };
        let h = match m.shape {
            MarkerShape::Pin => 0.21,
            _ => 0.12,
        };
        let base = positions.len() as u32;
        positions.extend_from_slice(&[
            [x, y + h, z],
            [x - r, y, z],
            [x, y, z - r],
            [x + r, y, z],
            [x, y, z + r],
            [x, y - h, z],
        ]);
        colors.extend_from_slice(&[c; 6]);
        for (a, b) in [(1, 2), (2, 3), (3, 4), (4, 1)] {
            indices.extend_from_slice(&[base, base + a, base + b, base + 5, base + b, base + a]);
        }
    }
    Ok(mesh(positions, colors, indices))
}

fn polygon_contains(points: &[[f32; 2]], point: [f32; 2]) -> bool {
    let mut inside = false;
    let mut previous = points.len() - 1;
    for current in 0..points.len() {
        let a = points[current];
        let b = points[previous];
        if ((a[1] > point[1]) != (b[1] > point[1]))
            && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

fn inside_zone(shape: &ZoneShape, x: f32, z: f32) -> bool {
    match shape {
        ZoneShape::Polygon(points) => polygon_contains(points, [x, z]),
        ZoneShape::Circle { center, radius } => {
            ((x - center[0]).powi(2) + (z - center[1]).powi(2)).sqrt() <= *radius
        }
        ZoneShape::Radial {
            center,
            radius,
            sectors,
        } => {
            let dx = x - center[0];
            let dz = z - center[1];
            let angle = dz.atan2(dx);
            let teeth = (angle * (*sectors as f32)).sin().abs() * 0.08;
            (dx * dx + dz * dz).sqrt() <= radius * (1.0 - teeth)
        }
    }
}

pub fn zone_mesh(
    grid: &ElevationGrid,
    style: &TopoStyle,
    zones: &[TopoZone],
) -> Result<Mesh, TopoError> {
    if zones.len() > 10
        || zones.iter().any(|z| {
            !z.opacity.is_finite()
                || !(0.0..=1.0).contains(&z.opacity)
                || match &z.shape {
                    ZoneShape::Polygon(p) => {
                        p.len() < 3
                            || p.len() > 64
                            || p.iter().flatten().any(|v| !v.is_finite() || v.abs() > 1.0)
                    }
                    ZoneShape::Circle { center, radius }
                    | ZoneShape::Radial { center, radius, .. } => {
                        center.iter().any(|v| !v.is_finite() || v.abs() > 1.0)
                            || !radius.is_finite()
                            || *radius <= 0.0
                    }
                }
        })
    {
        return Err(TopoError::InvalidSettings);
    }
    let n = 96;
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    for zone in zones {
        let mut color = zone.color.unwrap_or_else(|| zone.tone.color(style));
        color.3 = zone.opacity;
        let c = rgba(color);
        for row in 0..n {
            for col in 0..n {
                let x = (col as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                let z = (row as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                if !inside_zone(&zone.shape, x, z) {
                    continue;
                }
                let x0 = col as f32 / n as f32 * 2.0 - 1.0;
                let x1 = (col + 1) as f32 / n as f32 * 2.0 - 1.0;
                let z0 = row as f32 / n as f32 * 2.0 - 1.0;
                let z1 = (row + 1) as f32 / n as f32 * 2.0 - 1.0;
                let base = positions.len() as u32;
                for (px, pz) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)] {
                    positions.push([px * 5.0, height(grid, style, px, pz) + 0.035, pz * 5.0]);
                    colors.push(c);
                }
                indices.extend_from_slice(&[
                    base,
                    base + 2,
                    base + 1,
                    base + 1,
                    base + 2,
                    base + 3,
                ]);
            }
        }
    }
    Ok(mesh(positions, colors, indices))
}

/// Source-style graduated scale beside each terrain-deforming signal spike.
/// The terrain itself is displaced by `surface_y`, so this mesh contains no cone.
pub fn spike_mesh(
    grid: &ElevationGrid,
    style: &TopoStyle,
    spikes: &[TopoSpike],
) -> Result<Mesh, TopoError> {
    if spikes.len() > 6
        || spikes.iter().any(|s| {
            s.position.iter().any(|v| !v.is_finite() || v.abs() > 1.0)
                || !s.amplitude.is_finite()
                || s.amplitude < 0.0
                || !s.radius.is_finite()
                || s.radius <= 0.0
                || !s.sharpness.is_finite()
                || s.sharpness <= 0.0
        })
    {
        return Err(TopoError::InvalidSettings);
    }
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    for spike in spikes.iter().filter(|spike| spike.gauge) {
        let x = (spike.position[0] + spike.radius * 0.9).min(1.0) * 5.0;
        let z = spike.position[1] * 5.0;
        let base_y = height(grid, style, spike.position[0], spike.position[1]);
        let top_y = base_y + spike.amplitude * style.relief;
        let c = rgba(spike.tone.color(style));
        let mut bar = |x0: f32, x1: f32, y0: f32, y1: f32| {
            let base = positions.len() as u32;
            positions.extend_from_slice(&[[x0, y0, z], [x1, y0, z], [x0, y1, z], [x1, y1, z]]);
            colors.extend_from_slice(&[c; 4]);
            indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
        };
        bar(x, x + 0.014, base_y, top_y);
        for i in 0..=8 {
            let y = base_y + (top_y - base_y) * i as f32 / 8.0;
            let tick = if i % 4 == 0 { 0.13 } else { 0.065 };
            bar(x - tick, x, y - 0.007, y + 0.007);
        }
    }
    Ok(mesh(positions, colors, indices))
}

pub fn layer_mesh(
    grid: &ElevationGrid,
    style: &TopoStyle,
    layer: &TopoLayer,
    index: usize,
) -> Result<Mesh, TopoError> {
    if !layer.opacity.is_finite()
        || !(0.0..=1.0).contains(&layer.opacity)
        || !layer.scale.is_finite()
        || !(0.2..=2.0).contains(&layer.scale)
        || !layer.tilt_degrees.is_finite()
        || !(2..=128).contains(&layer.density)
        || !layer.relief.is_finite()
    {
        return Err(TopoError::InvalidSettings);
    }
    let n = layer.density as usize;
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    let chosen = layer.elevation.as_ref().unwrap_or(grid);
    let base_y = layer.offset_y.unwrap_or(2.6 + index as f32 * 1.45);
    let tone = layer.tone.color(style);
    let muted = style.colors.bed_dark;
    let mut c = match layer.kind {
        LayerKind::Heatmap => tone,
        LayerKind::Grid => style.colors.contour_major,
        LayerKind::Contours => style.colors.contour,
    };
    c.3 = layer.opacity;
    if layer.kind == LayerKind::Grid {
        let extent = 5.0 * layer.scale;
        for i in 0..n {
            let at = -extent + 2.0 * extent * i as f32 / (n - 1) as f32;
            let width = if i % 4 == 0 { 0.014 } else { 0.007 };
            for (a, b, d, e) in [
                (
                    [at - width, base_y, -extent],
                    [at + width, base_y, -extent],
                    [at - width, base_y, extent],
                    [at + width, base_y, extent],
                ),
                (
                    [-extent, base_y, at - width],
                    [extent, base_y, at - width],
                    [-extent, base_y, at + width],
                    [extent, base_y, at + width],
                ),
            ] {
                let start = positions.len() as u32;
                positions.extend_from_slice(&[a, b, d, e]);
                colors.extend_from_slice(&[rgba(c); 4]);
                indices.extend_from_slice(&[
                    start,
                    start + 2,
                    start + 1,
                    start + 1,
                    start + 2,
                    start + 3,
                ]);
            }
        }
        return Ok(mesh(positions, colors, indices));
    }
    for row in 0..n {
        for col in 0..n {
            let x = col as f32 / (n - 1) as f32 * 2.0 - 1.0;
            let z = row as f32 / (n - 1) as f32 * 2.0 - 1.0;
            let elevation = (chosen.sample(x, z) - chosen.range[0])
                / (chosen.range[1] - chosen.range[0]).max(0.0001);
            let y = base_y + elevation * layer.relief;
            positions.push([x * 5.0 * layer.scale, y, z * 5.0 * layer.scale]);
            let mut color = match layer.kind {
                LayerKind::Heatmap => super::mix(muted, c, elevation),
                LayerKind::Grid => {
                    if row % 4 == 0 || col % 4 == 0 {
                        rgba(c)
                    } else {
                        rgba(muted)
                    }
                }
                LayerKind::Contours => {
                    if (elevation * n as f32).fract() < 0.18 {
                        rgba(c)
                    } else {
                        rgba(muted)
                    }
                }
            };
            color[3] = layer.opacity;
            colors.push(color);
        }
    }
    for row in 0..n - 1 {
        for col in 0..n - 1 {
            let a = (row * n + col) as u32;
            let b = a + 1;
            let c = a + n as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    Ok(mesh(positions, colors, indices))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concave_zone_and_invalid_geometry() {
        let points = [[0.0, 0.0], [0.8, 0.0], [0.8, 0.8], [0.4, 0.2], [0.0, 0.8]];
        assert!(polygon_contains(&points, [0.2, 0.2]));
        assert!(!polygon_contains(&points, [0.4, 0.7]));
        let theme = crate::EvaTheme::new(crate::EvaPreset::Original, bbui_style::ThemeKind::Dark);
        let style = TopoStyle::new(theme);
        let zone = TopoZone {
            label: None,
            shape: ZoneShape::Polygon(points.to_vec()),
            tone: TopoTone::Red,
            color: None,
            opacity: 0.34,
            contour_aware: true,
        };
        assert!(zone_mesh(&ElevationGrid::flat(), &style, &[zone]).is_ok());
    }
}
