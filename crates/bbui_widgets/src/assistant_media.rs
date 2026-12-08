//! Bounded, explicit rendering of assistant math and Mermaid parts.
//!
//! Call `render` when the source changes, never from an idle paint or layout
//! system. Both targets use the same Rust SVG generator and BBUI rasterizer.

use std::collections::HashSet;
use std::collections::VecDeque;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{
    Mutex,
    mpsc::{self, Receiver, TryRecvError},
};

use bbui_media::{RgbaFrame, decode_svg_thumbnail};
use bbui_render::ImageRegistry;
use bbui_style::{Theme, ThemeKind};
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
    Pending,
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
    appearance: MediaAppearance,
    value: Option<Result<RichMedia, RichMediaError>>,
    registered: Option<RegisteredMedia>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct MediaAppearance {
    kind: ThemeKind,
}

impl MediaAppearance {
    fn from_world(world: &World) -> Self {
        Self {
            kind: world
                .get_resource::<Theme>()
                .map_or(ThemeKind::Dark, |theme| theme.kind),
        }
    }
}

/// Keeps at most 16 unregistered renders. Mounted images stay live until their
/// widgets unmount; an invalid block is cached to avoid repeated parsing.
#[derive(Debug, Default)]
pub struct RichMediaCache {
    entries: VecDeque<CachedMedia>,
    #[cfg(not(target_arch = "wasm32"))]
    pending: Vec<PendingMedia>,
    #[cfg(not(target_arch = "wasm32"))]
    queued: VecDeque<MediaRequest>,
    ready: bool,
    pub render_count: u64,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
struct PendingMedia {
    kind: RichMediaKind,
    source: String,
    appearance: MediaAppearance,
    receiver: Mutex<Receiver<Result<RichMedia, RichMediaError>>>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
struct MediaRequest {
    kind: RichMediaKind,
    source: String,
    appearance: MediaAppearance,
}

impl RichMediaCache {
    fn trim_unregistered(&mut self) {
        while self
            .entries
            .iter()
            .filter(|entry| entry.registered.is_none())
            .count()
            > 16
        {
            let removable = (1..self.entries.len())
                .rev()
                .find(|index| self.entries[*index].registered.is_none());
            let Some(index) = removable else {
                break;
            };
            self.entries.remove(index);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn dispatch_queued(&mut self) {
        while self.pending.len() < 2 {
            let Some(request) = self.queued.pop_front() else {
                break;
            };
            let (sender, receiver) = mpsc::channel();
            let source_for_thread = request.source.clone();
            let kind = request.kind;
            let appearance = request.appearance;
            std::thread::spawn(move || {
                let _ = sender.send(render_uncached(kind, &source_for_thread, appearance));
            });
            self.pending.push(PendingMedia {
                kind: request.kind,
                source: request.source,
                appearance: request.appearance,
                receiver: Mutex::new(receiver),
            });
        }
    }

    /// Render off the UI update path, for example in a host worker.
    pub fn render_source(
        kind: RichMediaKind,
        source: &str,
        theme: ThemeKind,
    ) -> Result<RichMedia, RichMediaError> {
        render_uncached(kind, source, MediaAppearance { kind: theme })
    }

    /// Publish a completed host render. This also supports browser workers,
    /// where native threads are unavailable.
    pub fn insert_prepared(
        &mut self,
        kind: RichMediaKind,
        source: String,
        theme: ThemeKind,
        value: Result<RichMedia, RichMediaError>,
    ) {
        let appearance = MediaAppearance { kind: theme };
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.queued.retain(|request| {
                request.kind != kind || request.source != source || request.appearance != appearance
            });
            self.pending.retain(|request| {
                request.kind != kind || request.source != source || request.appearance != appearance
            });
        }
        if self.entries.iter().any(|entry| {
            entry.kind == kind && entry.source == source && entry.appearance == appearance
        }) {
            return;
        }
        self.entries.push_front(CachedMedia {
            kind,
            source,
            appearance,
            value: Some(value),
            registered: None,
        });
        self.render_count = self.render_count.saturating_add(1);
        self.ready = true;
        self.trim_unregistered();
    }

    pub fn has_ready(&self) -> bool {
        self.ready
    }

    pub fn has_registered(&self) -> bool {
        self.entries.iter().any(|entry| entry.registered.is_some())
    }

    pub fn has_pending(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            !self.pending.is_empty() || !self.queued.is_empty()
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    }

    /// Move finished native renders into the cache. Reconcile when true.
    pub fn poll_ready(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut index = 0;
            while index < self.pending.len() {
                let next = self.pending[index]
                    .receiver
                    .lock()
                    .map_or(Err(TryRecvError::Disconnected), |receiver| {
                        receiver.try_recv()
                    });
                match next {
                    Ok(value) => {
                        let pending = self.pending.swap_remove(index);
                        self.insert_prepared(
                            pending.kind,
                            pending.source,
                            pending.appearance.kind,
                            value,
                        );
                    }
                    Err(TryRecvError::Disconnected) => {
                        let pending = self.pending.swap_remove(index);
                        self.insert_prepared(
                            pending.kind,
                            pending.source,
                            pending.appearance.kind,
                            Err(RichMediaError::Renderer("media worker stopped".into())),
                        );
                    }
                    Err(TryRecvError::Empty) => {
                        index += 1;
                    }
                }
            }
            self.dispatch_queued();
            let ready = self.ready;
            self.ready = false;
            ready
        }
        #[cfg(target_arch = "wasm32")]
        {
            let ready = self.ready;
            self.ready = false;
            ready
        }
    }

    pub fn render(
        &mut self,
        kind: RichMediaKind,
        source: &str,
    ) -> Result<&RichMedia, &RichMediaError> {
        self.prepare_for_theme(kind, source, ThemeKind::Dark)
    }

    /// Prepare a source before mounting a view. Run this outside the UI frame.
    pub fn prepare_for_theme(
        &mut self,
        kind: RichMediaKind,
        source: &str,
        theme: ThemeKind,
    ) -> Result<&RichMedia, &RichMediaError> {
        self.render_with_appearance(kind, source, MediaAppearance { kind: theme })
    }

    fn render_with_appearance(
        &mut self,
        kind: RichMediaKind,
        source: &str,
        appearance: MediaAppearance,
    ) -> Result<&RichMedia, &RichMediaError> {
        if let Some(index) = self.entries.iter().position(|entry| {
            entry.kind == kind && entry.source == source && entry.appearance == appearance
        }) {
            if index != 0
                && let Some(hit) = self.entries.remove(index)
            {
                self.entries.push_front(hit);
            }
            if self
                .entries
                .front()
                .is_some_and(|entry| entry.value.is_none())
            {
                let value = render_uncached(kind, source, appearance);
                self.render_count = self.render_count.saturating_add(1);
                if let Some(entry) = self.entries.front_mut() {
                    entry.value = Some(value);
                }
            }
        } else {
            let value = render_uncached(kind, source, appearance);
            self.render_count = self.render_count.saturating_add(1);
            self.entries.push_front(CachedMedia {
                kind,
                source: source.to_owned(),
                appearance,
                value: Some(value),
                registered: None,
            });
            self.trim_unregistered();
        }
        match self.entries.front().and_then(|entry| entry.value.as_ref()) {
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
        let appearance = MediaAppearance::from_world(world);
        let cached = self.entries.iter().position(|entry| {
            entry.kind == kind && entry.source == source && entry.appearance == appearance
        });
        if let Some(registered) = cached.and_then(|index| {
            self.entries.get_mut(index).and_then(|entry| {
                if entry.registered.is_some() {
                    entry.value = None;
                }
                entry.registered
            })
        }) {
            return Ok(registered);
        }
        if cached.is_none() {
            #[cfg(not(target_arch = "wasm32"))]
            if !self.pending.iter().any(|entry| {
                entry.kind == kind && entry.source == source && entry.appearance == appearance
            }) && !self.queued.iter().any(|entry| {
                entry.kind == kind && entry.source == source && entry.appearance == appearance
            }) && self.queued.len() < 64
            {
                self.queued.push_back(MediaRequest {
                    kind,
                    source: source.to_owned(),
                    appearance,
                });
                self.dispatch_queued();
            }
            return Err(RichMediaError::Pending);
        }
        self.render_with_appearance(kind, source, appearance)
            .map_err(Clone::clone)?;
        let Some(entry) = self.entries.front_mut() else {
            return Err(RichMediaError::InvalidSource);
        };
        let asset_id = world
            .resource_mut::<ImageRegistry>()
            .allocate_id()
            .ok_or(RichMediaError::NoImageId)?;
        let Some(Ok(media)) = entry.value.take() else {
            return Err(RichMediaError::InvalidSource);
        };
        let image = Image::new(
            Extent3d {
                width: media.image.width,
                height: media.image.height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            media.image.pixels,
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

    /// Release images no longer referenced by mounted widgets after reconciliation.
    pub fn collect_unused(&mut self, world: &mut World) {
        let active: HashSet<_> = world
            .query::<&crate::declarative::WidgetImage>()
            .iter(world)
            .map(|image| image.asset_id)
            .collect();
        let mut index = 0;
        while index < self.entries.len() {
            let registered = self.entries[index].registered;
            if registered.is_some_and(|image| !active.contains(&image.asset_id)) {
                if let Some(entry) = self.entries.remove(index)
                    && let Some(image) = entry.registered
                    && let Some(handle) =
                        world.resource_mut::<ImageRegistry>().remove(image.asset_id)
                {
                    world.resource_mut::<Assets<Image>>().remove(handle.id());
                }
            } else {
                index += 1;
            }
        }
    }

    /// Release GPU images when the conversation view is unmounted.
    pub fn clear(&mut self, world: &mut World) {
        #[cfg(not(target_arch = "wasm32"))]
        self.pending.clear();
        #[cfg(not(target_arch = "wasm32"))]
        self.queued.clear();
        self.ready = false;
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

fn render_uncached(
    kind: RichMediaKind,
    source: &str,
    appearance: MediaAppearance,
) -> Result<RichMedia, RichMediaError> {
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
                        Some(match appearance.kind {
                            ThemeKind::Dark => Appearance::Dark,
                            ThemeKind::Light => Appearance::Light,
                        }),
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
            let text = Theme::new(appearance.kind).text;
            options.color = latex_rust::Color::rgb(
                (text.0 * 255.0) as u8,
                (text.1 * 255.0) as u8,
                (text.2 * 255.0) as u8,
            );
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

    #[test]
    fn published_unregistered_renders_obey_cache_limit() {
        let mut cache = RichMediaCache::default();
        for index in 0..17 {
            cache.insert_prepared(
                RichMediaKind::InlineMath,
                format!("x_{index}"),
                ThemeKind::Dark,
                Err(RichMediaError::InvalidSource),
            );
        }
        assert_eq!(cache.entries.len(), 16);
        assert!(cache.entries.iter().all(|entry| entry.source != "x_0"));
    }

    #[test]
    fn registered_images_are_reclaimed_and_do_not_have_a_lifetime_limit() {
        let mut world = World::new();
        world.insert_resource(ImageRegistry::default());
        world.insert_resource(Assets::<Image>::default());
        let mut cache = RichMediaCache::default();
        let mut entities = Vec::new();
        for index in 0..17 {
            cache
                .render(RichMediaKind::InlineMath, &format!("x_{index}"))
                .unwrap();
            let image = cache
                .register(&mut world, RichMediaKind::InlineMath, &format!("x_{index}"))
                .unwrap();
            entities.push(
                world
                    .spawn(crate::declarative::WidgetImage {
                        asset_id: image.asset_id,
                    })
                    .id(),
            );
        }
        assert_eq!(
            cache
                .entries
                .iter()
                .filter(|entry| entry.registered.is_some())
                .count(),
            17
        );
        assert!(
            cache
                .entries
                .iter()
                .filter(|entry| entry.registered.is_some())
                .all(|entry| entry.value.is_none())
        );
        world.despawn(entities[0]);
        cache.collect_unused(&mut world);
        assert_eq!(
            cache
                .entries
                .iter()
                .filter(|entry| entry.registered.is_some())
                .count(),
            16
        );
    }

    #[test]
    fn math_render_uses_light_and_dark_text_colors() {
        let mut cache = RichMediaCache::default();
        let dark = cache
            .render(RichMediaKind::InlineMath, "x")
            .unwrap()
            .svg
            .clone();
        let light = cache
            .render_with_appearance(
                RichMediaKind::InlineMath,
                "x",
                MediaAppearance {
                    kind: ThemeKind::Light,
                },
            )
            .unwrap()
            .svg
            .clone();
        assert_ne!(dark, light);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn cold_registration_finishes_off_thread() {
        let mut world = World::new();
        world.insert_resource(ImageRegistry::default());
        world.insert_resource(Assets::<Image>::default());
        let mut cache = RichMediaCache::default();
        assert_eq!(
            cache.register(&mut world, RichMediaKind::InlineMath, "a+b"),
            Err(RichMediaError::Pending)
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !cache.poll_ready() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(!cache.has_pending());
        assert!(
            cache
                .register(&mut world, RichMediaKind::InlineMath, "a+b")
                .is_ok()
        );
    }
}
