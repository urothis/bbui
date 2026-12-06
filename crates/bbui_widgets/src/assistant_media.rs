//! Bounded, explicit rendering of assistant math and Mermaid parts.
//!
//! Call `render` when the source changes, never from an idle paint or layout
//! system. Both targets use the same Rust SVG generator and BBUI rasterizer.

use std::collections::VecDeque;

use bbui_media::{RgbaFrame, decode_svg_thumbnail};
use bbui_render::ImageRegistry;
use bevy_asset::{Assets, RenderAssetUsages};
use bevy_ecs::world::World;
use bevy_image::Image;
use bevy_render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use merman::svg::SvgPipeline;
use merman::svg::export::{NativeFontContext, bundled_font_data};
use merman::theme::{Appearance, BuiltinPreset, ThemeSelection};
use merman::{OperationControl, Renderer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RichMediaKind {
    Mermaid,
    InlineMath,
    DisplayMath,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichMedia {
    pub svg: String,
    pub image: RgbaFrame,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RichMediaError {
    SourceTooLong,
    InvalidSource,
    Renderer(String),
    InvalidSvg(String),
    NoImageId,
    ImageLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegisteredMedia {
    pub asset_id: u64,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug)]
struct CachedMedia {
    kind: RichMediaKind,
    source: String,
    value: Result<RichMedia, RichMediaError>,
    registered: Option<RegisteredMedia>,
}

/// Keeps at most 16 completed renders. An invalid block is cached too so a
/// malformed streamed part is not reparsed on every attempted display.
#[derive(Debug, Default)]
pub struct RichMediaCache {
    entries: VecDeque<CachedMedia>,
    pub render_count: u64,
}

impl RichMediaCache {
    pub fn render(
        &mut self,
        kind: RichMediaKind,
        source: &str,
    ) -> Result<&RichMedia, &RichMediaError> {
        if let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.kind == kind && entry.source == source)
        {
            if index != 0
                && let Some(hit) = self.entries.remove(index)
            {
                self.entries.push_front(hit);
            }
        } else {
            let value = render_uncached(kind, source);
            self.render_count = self.render_count.saturating_add(1);
            self.entries.push_front(CachedMedia {
                kind,
                source: source.to_owned(),
                value,
                registered: None,
            });
            while self.entries.len() > 16 {
                let removable = (1..self.entries.len())
                    .rev()
                    .find(|index| self.entries[*index].registered.is_none());
                let Some(index) = removable else {
                    break;
                };
                self.entries.remove(index);
            }
        }
        match self.entries.front().map(|entry| &entry.value) {
            Some(Ok(media)) => Ok(media),
            Some(Err(error)) => Err(error),
            None => Err(&RichMediaError::InvalidSource),
        }
    }

    /// Register the raster once for a BBUI world, then reuse its image ID.
    /// Invoke during a changed-content reconciliation, never each frame.
    pub fn register(
        &mut self,
        world: &mut World,
        kind: RichMediaKind,
        source: &str,
    ) -> Result<RegisteredMedia, RichMediaError> {
        let already_registered = self.entries.iter().any(|entry| {
            entry.kind == kind && entry.source == source && entry.registered.is_some()
        });
        if !already_registered
            && self
                .entries
                .iter()
                .filter(|entry| entry.registered.is_some())
                .count()
                >= 16
        {
            return Err(RichMediaError::ImageLimit);
        }
        self.render(kind, source).map_err(Clone::clone)?;
        let Some(entry) = self.entries.front_mut() else {
            return Err(RichMediaError::InvalidSource);
        };
        if let Some(registered) = entry.registered {
            return Ok(registered);
        }
        let media = entry.value.as_ref().map_err(Clone::clone)?;
        let asset_id = world
            .resource_mut::<ImageRegistry>()
            .allocate_id()
            .ok_or(RichMediaError::NoImageId)?;
        let image = Image::new(
            Extent3d {
                width: media.image.width,
                height: media.image.height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            media.image.pixels.clone(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        let handle = world.resource_mut::<Assets<Image>>().add(image);
        world
            .resource_mut::<ImageRegistry>()
            .insert(asset_id, handle);
        let registered = RegisteredMedia {
            asset_id,
            width: media.image.width,
            height: media.image.height,
        };
        entry.registered = Some(registered);
        Ok(registered)
    }

    /// Release GPU images when the conversation view is unmounted.
    pub fn clear(&mut self, world: &mut World) {
        for entry in self.entries.drain(..) {
            let Some(registered) = entry.registered else {
                continue;
            };
            if let Some(handle) = world
                .resource_mut::<ImageRegistry>()
                .remove(registered.asset_id)
            {
                world.resource_mut::<Assets<Image>>().remove(handle.id());
            }
        }
    }
}

fn render_uncached(kind: RichMediaKind, source: &str) -> Result<RichMedia, RichMediaError> {
    if source.len() > 64 * 1024 {
        return Err(RichMediaError::SourceTooLong);
    }
    let svg = match kind {
        RichMediaKind::Mermaid => {
            let fonts = NativeFontContext::from_font_bytes(
                bundled_font_data(),
                Default::default(),
                &OperationControl::new(),
            )
            .map_err(|error| RichMediaError::Renderer(format!("font: {error}")))?;
            let renderer = Renderer::builder()
                .with_native_font_context(fonts)
                .map_err(|error| RichMediaError::Renderer(format!("font context: {error}")))?
                .build()
                .map_err(|error| RichMediaError::Renderer(format!("builder: {error}")))?;
            let mut request =
                renderer
                    .default_svg_request()
                    .with_native_theme(ThemeSelection::preset(
                        BuiltinPreset::Studio,
                        Some(Appearance::Dark),
                    ));
            request.pipeline = Some(SvgPipeline::resvg_safe());
            let rendered = renderer
                .render_outlined_svg_with(
                    source,
                    renderer.default_outlined_svg_request().with_svg(request),
                    OperationControl::new(),
                )
                .map_err(|error| RichMediaError::Renderer(format!("render: {error}")))?;
            let svg = rendered;
            svg.svg().to_owned()
        }
        RichMediaKind::InlineMath | RichMediaKind::DisplayMath => {
            let font =
                latex_rust::MathFont::stix_two_math().map_err(|_| RichMediaError::InvalidSource)?;
            let mut options = latex_rust::SvgOptions::new();
            options.color = latex_rust::Color::rgb(238, 242, 255);
            options.display = kind == RichMediaKind::DisplayMath;
            latex_rust::latex_to_svg(source, &font, &options)
                .map_err(|_| RichMediaError::InvalidSource)?
        }
    };
    let image = decode_svg_thumbnail(svg.as_bytes(), 1024, 768)
        .map_err(|error| RichMediaError::InvalidSvg(format!("{error:?}")))?;
    Ok(RichMedia { svg, image })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_and_reuses_mermaid_and_math() {
        let mut cache = RichMediaCache::default();
        let diagram = cache.render(RichMediaKind::Mermaid, "flowchart LR\n A --> B");
        assert!(diagram.is_ok(), "{diagram:?}");
        let before = cache.render_count;
        assert!(
            cache
                .render(RichMediaKind::Mermaid, "flowchart LR\n A --> B")
                .is_ok()
        );
        assert_eq!(cache.render_count, before);
        assert!(
            cache
                .render(RichMediaKind::DisplayMath, r"E = mc^2")
                .is_ok()
        );
    }

    #[test]
    fn invalid_source_is_cached_and_bounded() {
        let mut cache = RichMediaCache::default();
        let source = "x".repeat(64 * 1024 + 1);
        assert_eq!(
            cache.render(RichMediaKind::Mermaid, &source),
            Err(&RichMediaError::SourceTooLong)
        );
        assert_eq!(
            cache.render(RichMediaKind::Mermaid, &source),
            Err(&RichMediaError::SourceTooLong)
        );
        assert_eq!(cache.render_count, 1);
    }
}
