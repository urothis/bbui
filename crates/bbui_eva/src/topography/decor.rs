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
        let p = &style.tones;
        match self {
            Self::Red => p.red,
            Self::Blue => p.blue,
            Self::Yellow => p.yellow,
            Self::Amber => p.amber,
            Self::Mint => p.mint,
        }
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
    pub color: Option<Rgba>,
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
            color: None,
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

fn ground_segment(
    positions: &mut Vec<[f32; 3]>,
    colors: &mut Vec<[f32; 4]>,
    indices: &mut Vec<u32>,
    from: Vec3,
    to: Vec3,
    width: f32,
    color: [f32; 4],
) {
    let direction = (to - from).normalize_or_zero();
    let side = Vec3::new(-direction.z, 0.0, direction.x) * width * 0.5;
    let base = positions.len() as u32;
    for point in [from - side, from + side, to - side, to + side] {
        positions.push(point.to_array());
        colors.push(color);
    }
    indices.extend_from_slice(&[base, base + 2, base + 1, base + 1, base + 2, base + 3]);
}

fn ground_circle(
    positions: &mut Vec<[f32; 3]>,
    colors: &mut Vec<[f32; 4]>,
    indices: &mut Vec<u32>,
    center: Vec3,
    radius: f32,
    color: [f32; 4],
) {
    for step in 0..24 {
        let a = step as f32 * std::f32::consts::TAU / 24.0;
        let b = (step + 1) as f32 * std::f32::consts::TAU / 24.0;
        ground_segment(
            positions,
            colors,
            indices,
            center + Vec3::new(a.cos() * radius, 0.0, a.sin() * radius),
            center + Vec3::new(b.cos() * radius, 0.0, b.sin() * radius),
            0.012,
            color,
        );
    }
}

fn upright_ring(
    positions: &mut Vec<[f32; 3]>,
    colors: &mut Vec<[f32; 4]>,
    indices: &mut Vec<u32>,
    center: Vec3,
    color: [f32; 4],
) {
    const STEPS: usize = 20;
    let radius = 0.22;
    let half_width = 0.024;
    for step in 0..STEPS {
        let a = step as f32 * std::f32::consts::TAU / STEPS as f32;
        let b = (step + 1) as f32 * std::f32::consts::TAU / STEPS as f32;
        let base = positions.len() as u32;
        for (angle, r) in [
            (a, radius - half_width),
            (a, radius + half_width),
            (b, radius - half_width),
            (b, radius + half_width),
        ] {
            positions.push((center + Vec3::new(angle.cos() * r, angle.sin() * r, 0.0)).to_array());
            colors.push(color);
        }
        indices.extend_from_slice(&[base, base + 2, base + 1, base + 1, base + 2, base + 3]);
    }
}

fn marker_drop_line(
    positions: &mut Vec<[f32; 3]>,
    colors: &mut Vec<[f32; 4]>,
    indices: &mut Vec<u32>,
    ground: Vec3,
    top_y: f32,
    color: [f32; 4],
) {
    let mut low = ground.y + 0.03;
    let high = top_y - 0.1;
    while low < high {
        let end = (low + 0.12).min(high);
        let base = positions.len() as u32;
        for point in [
            [ground.x - 0.008, low, ground.z],
            [ground.x + 0.008, low, ground.z],
            [ground.x - 0.008, end, ground.z],
            [ground.x + 0.008, end, ground.z],
        ] {
            positions.push(point);
            colors.push(color);
        }
        indices.extend_from_slice(&[base, base + 2, base + 1, base + 1, base + 2, base + 3]);
        low += 0.21;
    }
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
        let ground_y = height(grid, style, m.position[0], m.position[1]);
        let y = ground_y + m.altitude.max(0.08);
        let c = rgba(m.color.unwrap_or_else(|| m.tone.color(style)));
        if m.shape == MarkerShape::Ring {
            upright_ring(
                &mut positions,
                &mut colors,
                &mut indices,
                Vec3::new(x, y, z),
                c,
            );
        } else {
            let (r, h) = match m.shape {
                MarkerShape::Diamond => (0.18, 0.31),
                MarkerShape::Octahedron => (0.28, 0.28),
                _ => (0.11, 0.11),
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
                indices.extend_from_slice(&[
                    base,
                    base + a,
                    base + b,
                    base + 5,
                    base + b,
                    base + a,
                ]);
            }
        }
        let reticle = Vec3::new(x, ground_y + 0.035, z);
        let reticle_color = if m.locked { rgba(style.tones.red) } else { c };
        let radius = if m.locked { 0.34 } else { 0.16 };
        ground_circle(
            &mut positions,
            &mut colors,
            &mut indices,
            reticle,
            radius,
            reticle_color,
        );
        if m.locked {
            ground_circle(
                &mut positions,
                &mut colors,
                &mut indices,
                reticle,
                radius * 0.5,
                reticle_color,
            );
        }
        let arm = radius * 1.4;
        for (from, to) in [
            (Vec3::new(-arm, 0.0, 0.0), Vec3::new(arm, 0.0, 0.0)),
            (Vec3::new(0.0, 0.0, -arm), Vec3::new(0.0, 0.0, arm)),
        ] {
            ground_segment(
                &mut positions,
                &mut colors,
                &mut indices,
                reticle + from,
                reticle + to,
                0.012,
                reticle_color,
            );
        }
        if y - ground_y > 0.1 {
            marker_drop_line(
                &mut positions,
                &mut colors,
                &mut indices,
                Vec3::new(x, ground_y, z),
                y,
                c,
            );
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
    let tone = layer.color.unwrap_or_else(|| layer.tone.color(style));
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
    fn marker_shapes_and_locked_reticles_have_distinct_geometry() {
        let style = TopoStyle::new(crate::EvaTheme::new(
            crate::EvaPreset::Original,
            bbui_style::ThemeKind::Dark,
        ));
        let grid = ElevationGrid::flat();
        let mut marker = TopoMarker::new("marker", "MARKER", 0.0, 0.0);
        let pin = marker_mesh(&grid, &style, &[marker.clone()]).unwrap();
        marker.shape = MarkerShape::Diamond;
        let diamond = marker_mesh(&grid, &style, &[marker.clone()]).unwrap();
        marker.shape = MarkerShape::Octahedron;
        let octahedron = marker_mesh(&grid, &style, &[marker.clone()]).unwrap();
        marker.shape = MarkerShape::Ring;
        let ring = marker_mesh(&grid, &style, &[marker.clone()]).unwrap();
        marker.locked = true;
        let locked = marker_mesh(&grid, &style, &[marker.clone()]).unwrap();
        marker.altitude = 0.5;
        let raised = marker_mesh(&grid, &style, &[marker]).unwrap();
        fn positions(mesh: &Mesh) -> &[[f32; 3]] {
            match mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() {
                bevy::mesh::VertexAttributeValues::Float32x3(v) => v,
                _ => &[],
            }
        }
        assert!(positions(&diamond)[0][1] > positions(&pin)[0][1]);
        assert!(positions(&octahedron)[1][0] < positions(&diamond)[1][0]);
        assert!(positions(&ring).len() > positions(&pin).len());
        assert!(positions(&ring)[20][1] > positions(&ring)[0][1]);
        assert!(positions(&locked).len() > positions(&ring).len());
        assert!(positions(&raised).len() > positions(&locked).len());
    }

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
