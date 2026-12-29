//! Procedural botanical surfaces for BBUI. Register after BbuiPlugin.
//! Keep the material handle and update the asset to animate without relayout.
mod geometry;
mod plan;
use bbui_render::{ClipRect, CustomMaterial, Primitive, UiPaint, register_ui_paint_material};
use bevy::{
    prelude::*,
    render::{RenderApp, render_resource::AsBindGroup},
    shader::ShaderRef,
    ui_render::prelude::UiMaterial,
};

pub struct OrnamentPlugin;
impl Plugin for OrnamentPlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(RenderApp).is_some() {
            bevy::asset::embedded_asset!(app, "ornament.wesl");
        }
        register_ui_paint_material::<OrnamentMaterial>(app);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Design {
    #[default]
    Gilded,
    Porcelain,
    Verdant,
    Nocturne,
    Circuit,
    Illuminated,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Stage {
    Seeds,
    Cells,
    Branches,
    Placement,
    #[default]
    Finished,
}

/// Color choices are independent of the layout and animation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Palette {
    #[default]
    Original,
    Plum,
    Linen,
    Lagoon,
    Ember,
    Iris,
    Moss,
}

#[derive(Clone, Copy, Debug)]
pub struct Ornament {
    pub palette: Palette,
    pub design: Design,
    pub stage: Stage,
    pub seed: u32,
    /// Approximate number of rows.
    pub density: f32,
    /// Fractions in 0..=1.
    pub flowers: f32,
    pub branching: f32,
    pub curvature: f32,
    pub growth: f32,
    /// Stroke width in render pixels.
    pub stroke: f32,
    /// Hue rotation in turns.
    pub hue: f32,
    pub seconds: f32,
    /// Normalized coordinates, origin at top left.
    pub pointer: Option<Vec2>,
}
impl Default for Ornament {
    fn default() -> Self {
        Self {
            design: Design::Gilded,
            palette: Palette::Original,
            stage: Stage::Finished,
            seed: 42,
            density: 8.,
            flowers: 0.42,
            branching: 0.55,
            curvature: 0.7,
            growth: 1.,
            stroke: 1.35,
            hue: 0.,
            seconds: 0.,
            pointer: None,
        }
    }
}

#[derive(Asset, AsBindGroup, Clone, Debug, TypePath, PartialEq)]
pub struct OrnamentMaterial {
    #[uniform(0)]
    layout: Vec4,
    #[uniform(1)]
    shape: Vec4,
    #[uniform(2)]
    motion: Vec4,
    #[uniform(3)]
    cursor: Vec2,
    #[uniform(4)]
    geometry: plan::Plan,
    #[uniform(5)]
    fit: plan::Fit,
    #[uniform(6)]
    faces: plan::Faces,
    seed: u32,
}
impl From<Ornament> for OrnamentMaterial {
    fn from(o: Ornament) -> Self {
        Self::pack(o, plan::Plan::build(o))
    }
}
impl OrnamentMaterial {
    /// Animate on the current design surface without changing its aspect ratio.
    pub fn updated(&self, o: Ornament) -> Self {
        self.update_aspect(o, self.geometry.counts.z)
    }

    /// Fit the arrangement to the measured panel. Uniform scaling keeps the
    /// same cells. Extreme ratios beyond the planner limits are centered.
    pub fn updated_for_size(&self, o: Ornament, size: Vec2) -> Self {
        if !size.is_finite() || size.min_element() <= 0. {
            return self.updated(o);
        }
        self.update_aspect(o, (size.x / size.y).clamp(0.5, 6.))
    }

    fn update_aspect(&self, o: Ornament, aspect: f32) -> Self {
        if self.seed != o.seed
            || self.layout.w != o.density.clamp(2., 10.5)
            || self.shape.y != o.branching.clamp(0., 1.)
            || self.geometry.counts.z != aspect
        {
            return Self::pack(o, plan::Plan::build_for_aspect(o, aspect));
        }
        Self::pack(
            o,
            (self.geometry.clone(), self.fit.clone(), self.faces.clone()),
        )
    }
    fn pack(o: Ornament, (geometry, fit, faces): (plan::Plan, plan::Fit, plan::Faces)) -> Self {
        Self {
            geometry,
            fit,
            faces,
            seed: o.seed,
            layout: Vec4::new(
                o.design as u8 as f32,
                o.stage as u8 as f32,
                (o.seed % 16777216) as f32,
                o.density.clamp(2., 10.5),
            ),
            shape: Vec4::new(o.flowers, o.branching, o.curvature, o.growth)
                .clamp(Vec4::ZERO, Vec4::ONE),
            motion: Vec4::new(
                o.stroke.clamp(0.25, 6.),
                o.hue,
                o.seconds,
                o.palette as u8 as f32,
            ),
            cursor: o.pointer.unwrap_or(Vec2::splat(-10.)),
        }
    }
}
impl UiMaterial for OrnamentMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://bbui_ornament/ornament.wesl".into()
    }
}
pub fn ornament_paint(handle: Handle<OrnamentMaterial>) -> UiPaint {
    UiPaint(Primitive::CustomMaterial {
        rect: ClipRect {
            x: 0.,
            y: 0.,
            width: 1.,
            height: 1.,
        },
        material: CustomMaterial::new(handle),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restrict_shader_inputs() {
        let material = OrnamentMaterial::from(Ornament {
            density: 0.,
            growth: -1.,
            flowers: 2.,
            stroke: 99.,
            ..default()
        });
        assert_eq!(material.layout.w, 2.);
        assert_eq!(material.shape.w, 0.);
        assert_eq!(material.shape.x, 1.);
        assert_eq!(material.motion.x, 6.);
    }

    #[test]
    fn responsive_layout_tracks_aspect_and_keeps_density() {
        let settings = Ornament {
            density: 6.,
            ..default()
        };
        let material = OrnamentMaterial::from(settings);
        let wide = material.updated_for_size(settings, Vec2::new(1392., 580.));
        assert_eq!(wide.geometry.counts.z, 2.4);
        assert_eq!(wide.geometry.counts.x, 86.);
        assert!(wide.geometry.sites.iter().any(|p| p.x > 2.));
        let animated = Ornament {
            seconds: 1.,
            ..settings
        };
        assert_eq!(
            wide.updated_for_size(animated, Vec2::new(696., 290.)),
            wide.updated(animated)
        );
        assert_eq!(wide.updated_for_size(settings, Vec2::ZERO), wide);
        assert_eq!(
            wide.updated_for_size(settings, Vec2::new(856., 616.)),
            material
        );
    }

    #[test]
    fn animation_preserves_layout() {
        let a = OrnamentMaterial::from(Ornament::default());
        let b = a.updated(Ornament {
            seconds: 14.,
            pointer: Some(Vec2::splat(0.5)),
            ..default()
        });
        assert_eq!(a.geometry, b.geometry);
        assert_eq!(a.layout, b.layout);
        assert_eq!(a.shape, b.shape);
        assert_ne!(a, b);
    }

    #[test]
    fn palettes_change_colors_without_replanning() {
        let art = Ornament::default();
        let base = OrnamentMaterial::from(art);
        for (i, palette) in [
            Palette::Original,
            Palette::Plum,
            Palette::Linen,
            Palette::Lagoon,
            Palette::Ember,
            Palette::Iris,
            Palette::Moss,
        ]
        .into_iter()
        .enumerate()
        {
            let next = base.updated(Ornament { palette, ..art });
            assert_eq!(next.motion.w, i as f32);
            assert_eq!(next.geometry, base.geometry);
            assert_eq!(next.fit, base.fit);
            assert_eq!(next.faces, base.faces);
        }
    }
}
