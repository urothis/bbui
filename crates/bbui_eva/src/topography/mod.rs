//! Native, host-fed elevation data and retained 3D terrain geometry.
//!
//! The host resolves remote DEM/heightmap sources and publishes a grid. This
//! keeps network and decoding out of BBUI's frame loop.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::{EvaTheme, rgb};

mod decor;
pub use decor::*;
mod projection;
pub(crate) use projection::TopoProjector;
#[cfg(feature = "terrain")]
mod scan;
#[cfg(feature = "terrain")]
pub(crate) use scan::register as register_scan_material;
#[cfg(feature = "terrain")]
pub use scan::{TopoScanPulse, TopoScanPulseStyle};

pub const MIN_RESOLUTION: usize = 48;
pub const MAX_RESOLUTION: usize = 256;

#[derive(Debug, Clone, PartialEq)]
pub struct ElevationGrid {
    pub width: usize,
    pub height: usize,
    /// Row-major, north to south and west to east, in physical units.
    pub values: Vec<f32>,
    pub range: [f32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopoError {
    InvalidDimensions,
    InvalidElevation,
    InvalidRange,
    InvalidSettings,
}

impl ElevationGrid {
    pub fn new(
        width: usize,
        height: usize,
        values: Vec<f32>,
        range: Option<[f32; 2]>,
    ) -> Result<Self, TopoError> {
        if !(2..=4096).contains(&width)
            || !(2..=4096).contains(&height)
            || values.len() != width * height
        {
            return Err(TopoError::InvalidDimensions);
        }
        if values.iter().any(|v| !v.is_finite()) {
            return Err(TopoError::InvalidElevation);
        }
        let derived = [
            values.iter().copied().fold(f32::INFINITY, f32::min),
            values.iter().copied().fold(f32::NEG_INFINITY, f32::max),
        ];
        let range = range.unwrap_or(derived);
        if !range[0].is_finite() || !range[1].is_finite() || range[0] > range[1] {
            return Err(TopoError::InvalidRange);
        }
        Ok(Self {
            width,
            height,
            values,
            range,
        })
    }

    pub fn flat() -> Self {
        Self {
            width: 2,
            height: 2,
            values: vec![0.0; 4],
            range: [0.0, 1.0],
        }
    }

    /// Bilinear sampling in normalized map coordinates. The edges are clamped.
    pub fn sample(&self, x: f32, z: f32) -> f32 {
        let u = ((x + 1.0) * 0.5).clamp(0.0, 1.0) * (self.width - 1) as f32;
        let v = ((z + 1.0) * 0.5).clamp(0.0, 1.0) * (self.height - 1) as f32;
        let x0 = u.floor() as usize;
        let y0 = v.floor() as usize;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let fx = u - x0 as f32;
        let fy = v - y0 as f32;
        let a = self.values[y0 * self.width + x0]
            .mul_add(1.0 - fx, self.values[y0 * self.width + x1] * fx);
        let b = self.values[y1 * self.width + x0]
            .mul_add(1.0 - fx, self.values[y1 * self.width + x1] * fx);
        a.mul_add(1.0 - fy, b * fy)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemEncoding {
    Terrarium,
    Mapbox,
    Grayscale,
}

impl ElevationGrid {
    /// Decode host-loaded RGBA pixels. Geo coordinates, slippy tile URLs, and
    /// network retries remain with the host; the returned grid is owned data.
    pub fn from_rgba(
        width: usize,
        height: usize,
        pixels: &[u8],
        encoding: DemEncoding,
        range: Option<[f32; 2]>,
    ) -> Result<Self, TopoError> {
        if !(2..=4096).contains(&width)
            || !(2..=4096).contains(&height)
            || pixels.len() != width * height * 4
        {
            return Err(TopoError::InvalidDimensions);
        }
        let values = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| match encoding {
                DemEncoding::Terrarium => {
                    c[0] as f32 * 256.0 + c[1] as f32 + c[2] as f32 / 256.0 - 32768.0
                }
                DemEncoding::Mapbox => {
                    (c[0] as f32 * 65536.0 + c[1] as f32 * 256.0 + c[2] as f32) * 0.1 - 10000.0
                }
                DemEncoding::Grayscale => c[0] as f32 / 255.0,
            })
            .collect();
        Self::new(width, height, values, range)
    }

    pub fn from_sampler(
        resolution: usize,
        mut sample: impl FnMut(f32, f32) -> f32,
        range: Option<[f32; 2]>,
    ) -> Result<Self, TopoError> {
        if !(2..=MAX_RESOLUTION).contains(&resolution) {
            return Err(TopoError::InvalidDimensions);
        }
        let mut values = Vec::with_capacity(resolution * resolution);
        for row in 0..resolution {
            for col in 0..resolution {
                let x = col as f32 / (resolution - 1) as f32 * 2.0 - 1.0;
                let z = row as f32 / (resolution - 1) as f32 * 2.0 - 1.0;
                values.push(sample(x, z));
            }
        }
        Self::new(resolution, resolution, values, range)
    }

    /// Stitch a regular row-major tile grid without a gap or duplicate seam.
    /// Tiles can have independent resolutions; sampling occurs once on the
    /// combined grid and is bounded by the output dimensions.
    pub fn stitch(
        tiles: &[Self],
        columns: usize,
        resolution_per_tile: usize,
    ) -> Result<Self, TopoError> {
        if columns == 0
            || tiles.is_empty()
            || !tiles.len().is_multiple_of(columns)
            || !(2..=128).contains(&resolution_per_tile)
        {
            return Err(TopoError::InvalidDimensions);
        }
        let rows = tiles.len() / columns;
        let width = columns * (resolution_per_tile - 1) + 1;
        let height = rows * (resolution_per_tile - 1) + 1;
        if width > 4096 || height > 4096 {
            return Err(TopoError::InvalidDimensions);
        }
        let mut values = Vec::with_capacity(width * height);
        for row in 0..height {
            for col in 0..width {
                let tile_x = (col / (resolution_per_tile - 1)).min(columns - 1);
                let tile_y = (row / (resolution_per_tile - 1)).min(rows - 1);
                let local_x = (col - tile_x * (resolution_per_tile - 1)) as f32
                    / (resolution_per_tile - 1) as f32
                    * 2.0
                    - 1.0;
                let local_z = (row - tile_y * (resolution_per_tile - 1)) as f32
                    / (resolution_per_tile - 1) as f32
                    * 2.0
                    - 1.0;
                values.push(tiles[tile_y * columns + tile_x].sample(local_x, local_z));
            }
        }
        Self::new(width, height, values, None)
    }
}

/// Host request for the DEM tiles that make up a geographic surface.
/// BBUI supplies addressing and decoding; the host owns transport/cache policy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoSurface {
    pub latitude: f64,
    pub longitude: f64,
    pub radius_km: f64,
    pub tiles_per_side: usize,
    pub zoom: Option<u8>,
    pub encoding: DemEncoding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlippyTile {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

impl GeoSurface {
    pub fn new(latitude: f64, longitude: f64) -> Self {
        Self {
            latitude,
            longitude,
            radius_km: 12.0,
            tiles_per_side: 2,
            zoom: None,
            encoding: DemEncoding::Terrarium,
        }
    }
    pub fn tiles(&self) -> Result<Vec<SlippyTile>, TopoError> {
        if !self.latitude.is_finite()
            || self.latitude.abs() > 85.0511
            || !self.longitude.is_finite()
            || !self.radius_km.is_finite()
            || self.radius_km <= 0.0
            || !(1..=6).contains(&self.tiles_per_side)
            || self.zoom.is_some_and(|z| !(2..=14).contains(&z))
        {
            return Err(TopoError::InvalidSettings);
        }
        let zoom = self.zoom.unwrap_or_else(|| {
            let circumference = 40075.017 * self.latitude.to_radians().cos();
            ((circumference * self.tiles_per_side as f64 / (self.radius_km * 2.0))
                .log2()
                .round() as i32)
                .clamp(2, 14) as u8
        });
        let side = 1_i64 << zoom;
        let x = ((self.longitude + 180.0) / 360.0 * side as f64).floor() as i64;
        let latitude = self.latitude.to_radians();
        let y = ((1.0 - latitude.tan().asinh() / std::f64::consts::PI) * 0.5 * side as f64).floor()
            as i64;
        let first_x = x - (self.tiles_per_side as i64 - 1) / 2;
        let first_y = y - (self.tiles_per_side as i64 - 1) / 2;
        let mut out = Vec::with_capacity(self.tiles_per_side * self.tiles_per_side);
        for row in 0..self.tiles_per_side as i64 {
            for col in 0..self.tiles_per_side as i64 {
                out.push(SlippyTile {
                    z: zoom,
                    x: (first_x + col).rem_euclid(side) as u32,
                    y: (first_y + row).clamp(0, side - 1) as u32,
                });
            }
        }
        Ok(out)
    }
    /// Equirectangular local projection for markers and zones near the center.
    pub fn project(&self, latitude: f64, longitude: f64) -> Result<[f32; 2], TopoError> {
        if !latitude.is_finite()
            || !longitude.is_finite()
            || !self.radius_km.is_finite()
            || self.radius_km <= 0.0
        {
            return Err(TopoError::InvalidSettings);
        }
        let lat_km = (latitude - self.latitude) * 111.195;
        let lon_delta = (longitude - self.longitude + 180.0).rem_euclid(360.0) - 180.0;
        let lon_km = lon_delta * 111.195 * self.latitude.to_radians().cos();
        Ok([
            (lon_km / self.radius_km).clamp(-1.0, 1.0) as f32,
            (-lat_km / self.radius_km).clamp(-1.0, 1.0) as f32,
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandformKind {
    Peak,
    Ridge,
    Caldera,
    Basin,
    Plateau,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landform {
    pub kind: LandformKind,
    pub center: [f32; 2],
    pub height: f32,
    pub radius: f32,
    pub angle_degrees: f32,
    pub aspect: f32,
    pub rim: f32,
}

impl Landform {
    pub fn peak(x: f32, z: f32, height: f32, radius: f32) -> Self {
        Self {
            kind: LandformKind::Peak,
            center: [x, z],
            height,
            radius,
            angle_degrees: 0.0,
            aspect: 2.8,
            rim: 0.32,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProceduralTerrain {
    pub seed: u32,
    pub range: [f32; 2],
    pub roughness: f32,
    pub octaves: u8,
    pub features: Vec<Landform>,
}

impl Default for ProceduralTerrain {
    fn default() -> Self {
        Self {
            seed: 1,
            range: [0.0, 1600.0],
            roughness: 0.48,
            octaves: 5,
            features: Vec::new(),
        }
    }
}

fn hash(seed: u32, x: i32, y: i32) -> f32 {
    let mut v = seed ^ (x as u32).wrapping_mul(0x9e3779b9) ^ (y as u32).wrapping_mul(0x85ebca6b);
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb352d);
    v ^= v >> 15;
    v = v.wrapping_mul(0x846ca68b);
    v ^= v >> 16;
    v as f32 / u32::MAX as f32
}

fn noise(seed: u32, x: f32, z: f32) -> f32 {
    let ix = x.floor() as i32;
    let iz = z.floor() as i32;
    let fx = x - ix as f32;
    let fz = z - iz as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uz = fz * fz * (3.0 - 2.0 * fz);
    let a = hash(seed, ix, iz).lerp(hash(seed, ix + 1, iz), ux);
    let b = hash(seed, ix, iz + 1).lerp(hash(seed, ix + 1, iz + 1), ux);
    a.lerp(b, uz)
}

impl ProceduralTerrain {
    pub fn generate(&self, resolution: usize) -> Result<ElevationGrid, TopoError> {
        if !(2..=MAX_RESOLUTION).contains(&resolution)
            || !self.range.iter().all(|v| v.is_finite())
            || self.range[0] >= self.range[1]
            || !self.roughness.is_finite()
            || !(0.0..=1.0).contains(&self.roughness)
            || !(1..=6).contains(&self.octaves)
            || self.features.iter().any(|f| {
                !f.height.is_finite()
                    || !f.radius.is_finite()
                    || !(0.01..=2.0).contains(&f.radius)
                    || !f.center.iter().all(|v| v.is_finite())
                    || !f.angle_degrees.is_finite()
                    || !f.aspect.is_finite()
                    || f.aspect <= 0.0
                    || !f.rim.is_finite()
            })
        {
            return Err(TopoError::InvalidSettings);
        }
        let mut values = Vec::with_capacity(resolution * resolution);
        let span = self.range[1] - self.range[0];
        for row in 0..resolution {
            let z = row as f32 / (resolution - 1) as f32 * 2.0 - 1.0;
            for col in 0..resolution {
                let x = col as f32 / (resolution - 1) as f32 * 2.0 - 1.0;
                let mut f = 0.0;
                let mut frequency = 1.8;
                let mut amplitude = 0.42;
                for octave in 0..self.octaves {
                    let n = noise(
                        self.seed.wrapping_add(octave as u32 * 104729),
                        x * frequency,
                        z * frequency,
                    );
                    f += (1.0 - (2.0 * n - 1.0).abs()) * amplitude;
                    frequency *= 2.0;
                    amplitude *= 0.38 + self.roughness * 0.35;
                }
                let mut value = self.range[0] + f * span;
                for feature in &self.features {
                    let angle = feature.angle_degrees.to_radians();
                    let dx = x - feature.center[0];
                    let dz = z - feature.center[1];
                    let rx = dx * angle.cos() + dz * angle.sin();
                    let rz = -dx * angle.sin() + dz * angle.cos();
                    let stretch = if feature.kind == LandformKind::Ridge {
                        feature.aspect
                    } else {
                        1.0
                    };
                    let distance = ((rx / stretch).powi(2) + rz.powi(2)).sqrt() / feature.radius;
                    let height = if feature.height.abs() <= 1.5 {
                        feature.height * span
                    } else {
                        feature.height
                    };
                    let shape = match feature.kind {
                        LandformKind::Peak | LandformKind::Ridge => {
                            (-distance * distance * 3.0).exp()
                        }
                        LandformKind::Basin => -(-distance * distance * 3.0).exp(),
                        LandformKind::Plateau => (1.0 - distance)
                            .clamp(0.0, 1.0)
                            .mul_add(0.5, if distance < 0.65 { 0.5 } else { 0.0 }),
                        LandformKind::Caldera => {
                            (-((distance - 0.68) / feature.rim.clamp(0.1, 0.8)).powi(2) * 3.0).exp()
                                - (-distance * distance * 10.0).exp() * 0.65
                        }
                    };
                    value += height * shape;
                }
                values.push(value.clamp(self.range[0], self.range[1]));
            }
        }
        ElevationGrid::new(resolution, resolution, values, Some(self.range))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopoView {
    Perspective,
    Top,
    Low,
    Stack,
}

impl TopoView {
    /// Source camera angles and targets with distance scaled to BBUI's viewport.
    pub fn camera_preset(self) -> (f32, f32, f32) {
        match self {
            Self::Perspective => (38.0_f32.to_radians(), 6.4, 0.25),
            Self::Top => (88.5_f32.to_radians(), 6.2, 0.0),
            Self::Low => (22.0_f32.to_radians(), 5.6, 0.35),
            Self::Stack => (24.0_f32.to_radians(), 11.4, 1.75),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopoStyle {
    pub theme: EvaTheme,
    pub colors: TopoColors,
    pub tones: TopoTonePalette,
    pub cartography: TopoCartography,
    pub contour_levels: u16,
    pub elevation_step: Option<f32>,
    pub relief: f32,
    pub water_level: Option<f32>,
    pub spikes: Vec<TopoSpike>,
    pub resolution: usize,
}

impl TopoStyle {
    pub fn new(theme: EvaTheme) -> Self {
        Self {
            colors: TopoColors::from_theme(&theme),
            tones: TopoTonePalette::from_theme(&theme),
            cartography: TopoCartography::from_theme(&theme),
            theme,
            contour_levels: 22,
            elevation_step: None,
            relief: 1.0,
            water_level: None,
            spikes: Vec::new(),
            resolution: 196,
        }
    }
    /// Dense flat-contour presentation for an analysis monitor. The source
    /// terrain and its 3D camera presets remain available independently.
    pub fn analysis(theme: EvaTheme) -> Self {
        let mut style = Self::new(theme);
        style.contour_levels = 72;
        if style.theme.preset == crate::EvaPreset::Original
            && style.theme.kind == bbui_style::ThemeKind::Dark
        {
            style.colors.contour = rgb(0x169d4a);
            style.colors.contour_major = rgb(0x43d875);
        }
        style.colors.bed_dark = style.colors.background;
        style.colors.bed_mid = style.colors.background;
        style.colors.bed_bright = style.colors.background;
        style.cartography.veins = 0.0;
        style.cartography.glow = 0.0;
        style.cartography.grain = 0.0;
        style
    }
    fn validate(&self) -> Result<(), TopoError> {
        if !(2..=128).contains(&self.contour_levels)
            || !(MIN_RESOLUTION..=MAX_RESOLUTION).contains(&self.resolution)
            || !self.relief.is_finite()
            || !(0.0..=8.0).contains(&self.relief)
            || self
                .elevation_step
                .is_some_and(|v| !v.is_finite() || v <= 0.0)
            || self.water_level.is_some_and(|v| !v.is_finite())
            || self.spikes.len() > 6
            || ![
                self.cartography.veins,
                self.cartography.glow,
                self.cartography.grain,
            ]
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            || self.spikes.iter().any(|spike| {
                spike
                    .position
                    .iter()
                    .any(|v| !v.is_finite() || v.abs() > 1.0)
                    || !spike.amplitude.is_finite()
                    || spike.amplitude < 0.0
                    || !spike.radius.is_finite()
                    || spike.radius <= 0.0
                    || !spike.sharpness.is_finite()
                    || spike.sharpness <= 0.0
            })
            || [
                self.colors.background,
                self.colors.bed_dark,
                self.colors.bed_mid,
                self.colors.bed_bright,
                self.colors.contour,
                self.colors.contour_major,
                self.colors.vein,
                self.colors.glow,
                self.colors.grain_tint,
                self.tones.red,
                self.tones.blue,
                self.tones.yellow,
                self.tones.amber,
                self.tones.mint,
            ]
            .iter()
            .any(|c| [c.0, c.1, c.2, c.3].into_iter().any(|v| !v.is_finite()))
        {
            return Err(TopoError::InvalidSettings);
        }
        Ok(())
    }
}

/// Annotation colors are distinct from the general Eva semantic palette in
/// the published map. A host may override any tone for one map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TopoTonePalette {
    pub red: bbui_style::Rgba,
    pub blue: bbui_style::Rgba,
    pub yellow: bbui_style::Rgba,
    pub amber: bbui_style::Rgba,
    pub mint: bbui_style::Rgba,
}

impl TopoTonePalette {
    pub fn from_theme(theme: &EvaTheme) -> Self {
        if theme.kind != bbui_style::ThemeKind::Dark
            || theme.palette != crate::EvaPalette::preset(theme.preset, theme.kind)
        {
            return Self {
                red: theme.palette.danger,
                blue: theme.palette.secondary,
                yellow: theme.palette.caution,
                amber: theme.palette.focus,
                mint: theme.palette.live,
            };
        }
        match theme.preset {
            crate::EvaPreset::Original => Self {
                red: rgb(0xff2d20),
                blue: rgb(0x1da8ff),
                yellow: rgb(0xffd028),
                amber: rgb(0xf08724),
                mint: rgb(0x52ff8e),
            },
            crate::EvaPreset::Modern => Self {
                red: rgb(0xe84125),
                blue: rgb(0x4f7bf5),
                yellow: rgb(0xe8c44a),
                amber: rgb(0xd5b465),
                mint: rgb(0x74c9a0),
            },
            crate::EvaPreset::Mono => Self {
                red: rgb(0xffffff),
                blue: rgb(0xb8b8b8),
                yellow: rgb(0xdcdcdc),
                amber: rgb(0xcccccc),
                mint: rgb(0xa3a3a3),
            },
        }
    }
}

/// Static cartographic detail strengths. Only a style change uploads these
/// uniforms; animation never rebuilds terrain geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TopoCartography {
    pub veins: f32,
    pub glow: f32,
    pub grain: f32,
}

impl TopoCartography {
    pub fn from_theme(theme: &EvaTheme) -> Self {
        let veins = match theme.preset {
            crate::EvaPreset::Original => 1.0,
            crate::EvaPreset::Modern => 0.68,
            crate::EvaPreset::Mono => 0.72,
        };
        Self {
            veins,
            glow: 0.0,
            grain: 0.0,
        }
    }
}

#[cfg(feature = "terrain")]
fn bevy_color(color: bbui_style::Rgba) -> Color {
    Color::srgba(color.0, color.1, color.2, color.3)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TopoColors {
    pub background: bbui_style::Rgba,
    pub bed_dark: bbui_style::Rgba,
    pub bed_mid: bbui_style::Rgba,
    pub bed_bright: bbui_style::Rgba,
    pub contour: bbui_style::Rgba,
    pub contour_major: bbui_style::Rgba,
    pub vein: bbui_style::Rgba,
    pub glow: bbui_style::Rgba,
    pub grain_tint: bbui_style::Rgba,
}

impl TopoColors {
    pub fn from_theme(theme: &EvaTheme) -> Self {
        use crate::EvaPreset;
        let (bg, dark, mid, bright, line, index, vein, glow, grain) = match theme.preset {
            EvaPreset::Original => (
                0x020503, 0x020b04, 0x083b17, 0x24b84d, 0x38f070, 0x8affad, 0x9effb8, 0x1f6b33,
                0x59ff73,
            ),
            EvaPreset::Modern => (
                0x121215, 0x070a14, 0x0d1834, 0x182f6b, 0x3162db, 0x5e92ff, 0x294fb0, 0x183a94,
                0x5994ff,
            ),
            EvaPreset::Mono => (
                0x121212, 0x0b0b0c, 0x1e1e20, 0x4e4e52, 0xb4b4b8, 0xf4f4f6, 0xcfcfd4, 0x38383c,
                0xffffff,
            ),
        };
        if theme.kind == bbui_style::ThemeKind::Dark
            && theme.palette == crate::EvaPalette::preset(theme.preset, theme.kind)
        {
            Self {
                background: rgb(bg),
                bed_dark: rgb(dark),
                bed_mid: rgb(mid),
                bed_bright: rgb(bright),
                contour: rgb(line),
                contour_major: rgb(index),
                vein: rgb(vein),
                glow: rgb(glow),
                grain_tint: rgb(grain),
            }
        } else {
            Self {
                background: theme.palette.background,
                bed_dark: theme.palette.surface,
                bed_mid: theme.palette.raised,
                bed_bright: theme.palette.secondary,
                contour: theme.palette.live,
                contour_major: theme.palette.text,
                vein: theme.palette.live,
                glow: theme.palette.live,
                grain_tint: theme.palette.text,
            }
        }
    }
}

fn mix(a: bbui_style::Rgba, b: bbui_style::Rgba, t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        a.0.lerp(b.0, t),
        a.1.lerp(b.1, t),
        a.2.lerp(b.2, t),
        a.3.lerp(b.3, t),
    ]
}

fn spike_displacement(style: &TopoStyle, x: f32, z: f32) -> f32 {
    let mut total = 0.0;
    for spike in &style.spikes {
        let sig = (spike.radius * 5.0).max(0.12);
        let dx = x * 5.0 - spike.position[0] * 5.0;
        let dz = z * 5.0 - spike.position[1] * 5.0;
        let sharp = spike.sharpness.clamp(0.45, 1.4);
        let main = ((dx * 2.25).hypot(dz * 1.15) / (sig * 0.22)).powf(sharp);
        let mut shape = (-main).exp() + 0.12 * (-dx.hypot(dz) / (sig * 0.78)).exp();
        if spike.harmonics {
            for (ox, oz, stretch, scale, weight) in [
                (0.34, -0.24, 2.25, 0.15, 0.54),
                (-0.30, -0.14, 2.25, 0.14, 0.44),
                (0.18, 0.26, 2.15, 0.14, 0.34),
                (-0.46, -0.12, 2.10, 0.13, 0.22),
            ] {
                let r = ((dx + sig * ox) * stretch).hypot((dz + sig * oz) * 1.35);
                shape += weight * (-(r / (sig * scale)).powf(sharp)).exp();
            }
        }
        total += spike.amplitude * shape;
    }
    total * style.relief
}

fn surface_y(grid: &ElevationGrid, style: &TopoStyle, x: f32, z: f32) -> f32 {
    let span = (grid.range[1] - grid.range[0]).max(0.0001);
    ((grid.sample(x, z) - grid.range[0]) / span).clamp(0.0, 1.0) * style.relief * 2.2
        + spike_displacement(style, x, z)
}

/// Static GPU mesh, rebuilt only when the host changes elevation or style.
/// Height values are kept in the mesh so Bevy's rasterizer handles perspective.
pub fn terrain_mesh(grid: &ElevationGrid, style: &TopoStyle) -> Result<Mesh, TopoError> {
    style.validate()?;
    let n = style.resolution;
    let mut positions = Vec::with_capacity(n * n);
    let mut normals = Vec::with_capacity(n * n);
    let mut colors = Vec::with_capacity(n * n);
    let mut indices = Vec::with_capacity((n - 1) * (n - 1) * 6);
    let span = (grid.range[1] - grid.range[0]).max(0.0001);
    let p = &style.colors;
    for row in 0..n {
        let z = row as f32 / (n - 1) as f32 * 2.0 - 1.0;
        for col in 0..n {
            let x = col as f32 / (n - 1) as f32 * 2.0 - 1.0;
            let elevation = grid.sample(x, z);
            let y = surface_y(grid, style, x, z);
            positions.push([x * 5.0, y, z * 5.0]);
            let eps = 2.0 / (n - 1) as f32;
            let dx = (grid.sample((x + eps).min(1.0), z) - grid.sample((x - eps).max(-1.0), z))
                / span
                * style.relief
                * 2.2;
            let dz = (grid.sample(x, (z + eps).min(1.0)) - grid.sample(x, (z - eps).max(-1.0)))
                / span
                * style.relief
                * 2.2;
            normals.push(
                Vec3::new(-dx, 2.0 * eps * 5.0, -dz)
                    .normalize_or_zero()
                    .to_array(),
            );
            let ratio = ((elevation - grid.range[0]) / span).clamp(0.0, 1.0);
            let color = if style.water_level.is_some_and(|v| elevation < v) {
                [0.0, 0.0, 0.0, 1.0]
            } else if ratio < 0.5 {
                mix(p.bed_dark, p.bed_mid, ratio * 2.0)
            } else {
                mix(p.bed_mid, p.bed_bright, (ratio - 0.5) * 2.0)
            };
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
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analysis_preset_is_separate_from_three_dimensional_terrain() {
        let theme = EvaTheme::new(crate::EvaPreset::Original, bbui_style::ThemeKind::Dark);
        let terrain = TopoStyle::new(theme.clone());
        let analysis = TopoStyle::analysis(theme);
        assert_eq!(terrain.contour_levels, 22);
        assert_eq!(analysis.contour_levels, 72);
        assert_eq!(analysis.colors.bed_dark, analysis.colors.background);
        assert_eq!(analysis.colors.bed_mid, analysis.colors.background);
        assert_eq!(analysis.colors.bed_bright, analysis.colors.background);
        assert_ne!(analysis.colors.contour, terrain.colors.contour);
    }
    #[test]
    fn annotation_tones_match_source_and_preserve_theme_overrides() {
        let original = EvaTheme::new(crate::EvaPreset::Original, bbui_style::ThemeKind::Dark);
        let source = TopoStyle::new(original.clone());
        assert_eq!(source.tones.red, rgb(0xff2d20));
        assert_eq!(source.tones.blue, rgb(0x1da8ff));
        assert_eq!(source.tones.mint, rgb(0x52ff8e));
        let mut custom = original;
        custom.palette.danger = bbui_style::Rgba(0.2, 0.4, 0.6, 1.0);
        let styled = TopoStyle::new(custom.clone());
        assert_eq!(styled.tones.red, custom.palette.danger);
        assert_eq!(TopoTone::Red.color(&styled), custom.palette.danger);
        assert_eq!(styled.colors.background, custom.palette.background);
        assert_eq!(styled.colors.bed_dark, custom.palette.surface);
        assert_eq!(styled.colors.contour, custom.palette.live);
        assert_eq!(
            TopoStyle::new(EvaTheme::new(
                crate::EvaPreset::Mono,
                bbui_style::ThemeKind::Dark
            ))
            .tones
            .red,
            rgb(0xffffff)
        );
    }

    #[test]
    fn bilinear_sampling_and_validation() {
        let grid = ElevationGrid::new(2, 2, vec![0.0, 1.0, 2.0, 3.0], None).unwrap();
        assert_eq!(grid.sample(0.0, 0.0), 1.5);
        assert_eq!(grid.sample(-2.0, -2.0), 0.0);
        assert!(ElevationGrid::new(2, 2, vec![0.0, f32::NAN, 2.0, 3.0], None).is_err());
    }
    #[test]
    fn dem_decoding_and_tile_stitching_are_deterministic() {
        let mut pixels = vec![0_u8; 2 * 2 * 4];
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&[128, 0, 0, 255]);
        }
        let grid = ElevationGrid::from_rgba(2, 2, &pixels, DemEncoding::Terrarium, None).unwrap();
        assert_eq!(grid.sample(0.0, 0.0), 0.0);
        let tile = ElevationGrid::new(2, 2, vec![0.0, 1.0, 0.0, 1.0], None).unwrap();
        let stitched = ElevationGrid::stitch(&[tile.clone(), tile], 2, 3).unwrap();
        assert_eq!((stitched.width, stitched.height), (5, 3));
        assert_eq!(stitched.sample(0.0, 0.0), 0.0);
    }
    #[test]
    fn geographic_tiles_wrap_at_dateline_and_project_north() {
        let geo = GeoSurface {
            longitude: 179.99,
            tiles_per_side: 3,
            zoom: Some(8),
            ..GeoSurface::new(0.0, 179.99)
        };
        let tiles = geo.tiles().unwrap();
        assert_eq!(tiles.len(), 9);
        assert_eq!(tiles[0].z, 8);
        assert!(tiles.iter().all(|tile| tile.x < 256 && tile.y < 256));
        let projected = geo.project(0.01, 179.99).unwrap();
        assert!(projected[1] < 0.0);
        assert!(
            GeoSurface {
                latitude: 90.0,
                ..geo
            }
            .tiles()
            .is_err()
        );
    }
    #[test]
    fn procedural_is_deterministic_and_mesh_is_finite() {
        let terrain = ProceduralTerrain {
            features: vec![Landform::peak(0.0, 0.0, 700.0, 0.35)],
            ..Default::default()
        };
        let a = terrain.generate(64).unwrap();
        assert_eq!(a, terrain.generate(64).unwrap());
        let theme = EvaTheme::new(crate::EvaPreset::Original, bbui_style::ThemeKind::Dark);
        let mesh = terrain_mesh(&a, &TopoStyle::new(theme)).unwrap();
        assert_eq!(mesh.count_vertices(), 196 * 196);
    }
}

/// Batched GPU isolines from marching squares. A single mesh covers all
/// contour levels; no line entities are created per segment or frame.
pub fn contour_mesh(grid: &ElevationGrid, style: &TopoStyle) -> Result<Mesh, TopoError> {
    style.validate()?;
    let n = style.resolution.min(128);
    let mut positions = Vec::<[f32; 3]>::new();
    let mut normals = Vec::<[f32; 3]>::new();
    let mut colors = Vec::<[f32; 4]>::new();
    let mut indices = Vec::<u32>::new();
    let span = (grid.range[1] - grid.range[0]).max(0.0001);
    let levels = style
        .elevation_step
        .map(|step| (span / step).ceil() as usize)
        .unwrap_or(style.contour_levels as usize)
        .clamp(2, 128);
    let values: Vec<f32> = (0..n * n)
        .map(|i| {
            let x = (i % n) as f32 / (n - 1) as f32 * 2.0 - 1.0;
            let z = (i / n) as f32 / (n - 1) as f32 * 2.0 - 1.0;
            surface_y(grid, style, x, z) / (style.relief * 2.2).max(0.0001)
        })
        .collect();
    for level in 1..levels {
        let iso = if let Some(step) = style.elevation_step {
            level as f32 * step / span
        } else {
            level as f32 / levels as f32
        };
        if iso >= 1.0 {
            break;
        }
        let color = if level % 5 == 0 {
            style.colors.contour_major
        } else {
            style.colors.contour
        };
        let color = [color.0, color.1, color.2, 1.0];
        let width = if level % 5 == 0 { 0.019 } else { 0.010 };
        for row in 0..n - 1 {
            for col in 0..n - 1 {
                let a = values[row * n + col];
                let b = values[row * n + col + 1];
                let c = values[(row + 1) * n + col + 1];
                let d = values[(row + 1) * n + col];
                let x = col as f32 / (n - 1) as f32 * 10.0 - 5.0;
                let z = row as f32 / (n - 1) as f32 * 10.0 - 5.0;
                let delta = 10.0 / (n - 1) as f32;
                let corners = [
                    (a, [x, z]),
                    (b, [x + delta, z]),
                    (c, [x + delta, z + delta]),
                    (d, [x, z + delta]),
                ];
                let mut crossings = Vec::with_capacity(4);
                for edge in 0..4 {
                    let (h0, p0) = corners[edge];
                    let (h1, p1) = corners[(edge + 1) % 4];
                    if (h0 < iso) == (h1 < iso) {
                        continue;
                    }
                    let t = (iso - h0) / (h1 - h0);
                    crossings.push([p0[0].lerp(p1[0], t), p0[1].lerp(p1[1], t)]);
                }
                for pair in crossings.as_chunks::<2>().0.iter() {
                    let from = pair[0];
                    let to = pair[1];
                    let dx = to[0] - from[0];
                    let dz = to[1] - from[1];
                    let length = (dx * dx + dz * dz).sqrt();
                    if length < 0.0001 {
                        continue;
                    }
                    let ox = -dz / length * width;
                    let oz = dx / length * width;
                    let y = iso * style.relief * 2.2 + 0.022;
                    let base = positions.len() as u32;
                    positions.extend_from_slice(&[
                        [from[0] + ox, y, from[1] + oz],
                        [from[0] - ox, y, from[1] - oz],
                        [to[0] + ox, y, to[1] + oz],
                        [to[0] - ox, y, to[1] - oz],
                    ]);
                    normals.extend_from_slice(&[[0.0, 1.0, 0.0]; 4]);
                    colors.extend_from_slice(&[color; 4]);
                    indices.extend_from_slice(&[
                        base,
                        base + 1,
                        base + 2,
                        base + 2,
                        base + 1,
                        base + 3,
                    ]);
                }
            }
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    Ok(mesh)
}

mod scene;
pub use scene::*;
pub(crate) mod chrome;
mod input;
pub use input::*;
