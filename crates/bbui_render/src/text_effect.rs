use super::*;
use bbui_style::UiReducedMotion;
use bevy::{
    ecs::prelude::RemovedComponents,
    image::ImageSampler,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    text::TextLayoutInfo,
    ui::ComputedNode,
};
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

const MAX_MASK_CACHE_BYTES: usize = 32 * 1024 * 1024;
const MASK_PADDING: u32 = 36;

#[derive(Component, Clone)]
pub(super) struct EffectTextSource {
    pub(super) effect: TextEffectRender,
    pub(super) node: Entity,
    pub(super) left: f32,
    pub(super) top: f32,
    pub(super) original_color: Color,
}

#[derive(Default, Resource)]
pub(super) struct TextEffectCache {
    entries: HashMap<Entity, CachedTextEffect>,
    masks: HashMap<u64, CachedMask>,
    mask_bytes: usize,
    clock: u64,
}

struct CachedTextEffect {
    mask_key: u64,
    material: Handle<TextEffectMaterial>,
    cycle_seconds: f32,
}

struct CachedMask {
    image: Handle<Image>,
    width: u32,
    height: u32,
    bytes: usize,
    users: usize,
    used_at: u64,
}

#[derive(Debug, Default, Clone, Copy, Resource)]
pub struct TextEffectStats {
    pub mask_builds: u64,
    pub mask_bytes: usize,
    pub mask_build_nanos: u128,
    pub cache_hits: u64,
    pub cache_evictions: u64,
}

fn mask_key(layout: &TextLayoutInfo, node_width: f32) -> u64 {
    let mut hasher = DefaultHasher::new();
    layout.scale_factor.to_bits().hash(&mut hasher);
    layout.size.x.to_bits().hash(&mut hasher);
    layout.size.y.to_bits().hash(&mut hasher);
    node_width.to_bits().hash(&mut hasher);
    for glyph in &layout.glyphs {
        glyph.atlas_info.texture.hash(&mut hasher);
        glyph.atlas_info.is_alpha_mask.hash(&mut hasher);
        for value in [
            glyph.position.x,
            glyph.position.y,
            glyph.atlas_info.rect.min.x,
            glyph.atlas_info.rect.min.y,
            glyph.atlas_info.rect.max.x,
            glyph.atlas_info.rect.max.y,
        ] {
            value.to_bits().hash(&mut hasher);
        }
    }
    hasher.finish()
}

fn release_mask(cache: &mut TextEffectCache, key: u64) {
    if let Some(mask) = cache.masks.get_mut(&key) {
        mask.users = mask.users.saturating_sub(1);
    }
}

fn make_room(
    cache: &mut TextEffectCache,
    images: &mut Assets<Image>,
    stats: &mut TextEffectStats,
    needed: usize,
) -> bool {
    while cache.mask_bytes.saturating_add(needed) > MAX_MASK_CACHE_BYTES {
        let Some((&key, _)) = cache
            .masks
            .iter()
            .filter(|(_, mask)| mask.users == 0)
            .min_by_key(|(_, mask)| mask.used_at)
        else {
            return false;
        };
        if let Some(mask) = cache.masks.remove(&key) {
            cache.mask_bytes -= mask.bytes;
            images.remove(mask.image.id());
            stats.cache_evictions += 1;
        }
    }
    true
}

#[expect(
    clippy::too_many_arguments,
    reason = "Bevy injects each text-effect resource"
)]
#[expect(clippy::type_complexity, reason = "Bevy change-filtered layout query")]
pub(super) fn update_text_effects(
    mut commands: Commands,
    mut removed: RemovedComponents<EffectTextSource>,
    changed: Query<
        (
            Entity,
            &TextLayoutInfo,
            &ComputedNode,
            &EffectTextSource,
            &TextColor,
        ),
        Or<(Changed<TextLayoutInfo>, Changed<EffectTextSource>)>,
    >,
    mut images: Option<ResMut<Assets<Image>>>,
    mut materials: Option<ResMut<Assets<TextEffectMaterial>>>,
    mut cache: ResMut<TextEffectCache>,
    mut stats: ResMut<TextEffectStats>,
    reduced_motion: Option<Res<UiReducedMotion>>,
    theme: Option<Res<Theme>>,
) {
    let motion_changed = reduced_motion
        .as_ref()
        .is_some_and(|setting| setting.is_changed())
        || theme.as_ref().is_some_and(|theme| theme.is_changed());
    let removed_entities: Vec<_> = removed.read().collect();
    if !motion_changed && removed_entities.is_empty() && changed.is_empty() {
        return;
    }
    let (Some(images), Some(materials)) = (&mut images, &mut materials) else {
        return;
    };
    let still = reduced_motion.as_ref().is_some_and(|setting| setting.0)
        || theme
            .as_ref()
            .is_some_and(|theme| theme.motion_scale <= 0.0);
    if motion_changed {
        for entry in cache.entries.values() {
            if let Some(mut material) = materials.get_mut(&entry.material) {
                material.parameters.w = if still { 0.0 } else { entry.cycle_seconds };
            }
        }
    }
    for entity in removed_entities {
        if let Some(entry) = cache.entries.remove(&entity) {
            release_mask(&mut cache, entry.mask_key);
            materials.remove(entry.material.id());
        }
    }
    for (entity, layout, computed, source, text_color) in &changed {
        if let Some(old) = cache.entries.remove(&entity) {
            release_mask(&mut cache, old.mask_key);
            materials.remove(old.material.id());
        }
        let key = mask_key(layout, computed.size().x);
        let padding = MASK_PADDING;
        cache.clock += 1;
        let used_at = cache.clock;
        let (width, height, image) = if let Some(mask) = cache.masks.get_mut(&key) {
            mask.users += 1;
            mask.used_at = used_at;
            stats.cache_hits += 1;
            (mask.width, mask.height, mask.image.clone())
        } else {
            let started = bevy::platform::time::Instant::now();
            let Some((width, height, _, rgba)) =
                build_text_effect_mask(layout, computed.size().x, images)
            else {
                commands
                    .entity(entity)
                    .insert(TextColor(source.original_color));
                commands
                    .entity(source.node)
                    .remove::<MaterialNode<TextEffectMaterial>>();
                continue;
            };
            stats.mask_build_nanos += started.elapsed().as_nanos();
            let bytes = rgba.len();
            if !make_room(&mut cache, images, &mut stats, bytes) {
                commands
                    .entity(entity)
                    .insert(TextColor(source.original_color));
                commands
                    .entity(source.node)
                    .remove::<MaterialNode<TextEffectMaterial>>();
                continue;
            }
            let image = images.add(Image::new(
                Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                rgba,
                TextureFormat::Rg8Unorm,
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
            ));
            if let Some(mut mask) = images.get_mut(&image) {
                mask.sampler = ImageSampler::linear();
            }
            cache.masks.insert(
                key,
                CachedMask {
                    image: image.clone(),
                    width,
                    height,
                    bytes,
                    users: 1,
                    used_at,
                },
            );
            cache.mask_bytes += bytes;
            stats.mask_builds += 1;
            stats.mask_bytes += bytes;
            (width, height, image)
        };
        let colors = source
            .effect
            .colors
            .map(|color| Vec4::new(color.0, color.1, color.2, color.3));
        let (glyph_left, glyph_right) = layout.glyphs.iter().fold(
            (f32::INFINITY, f32::NEG_INFINITY),
            |(left, right), glyph| {
                let half = glyph.atlas_info.rect.width() * 0.5;
                (
                    left.min(glyph.position.x - half),
                    right.max(glyph.position.x + half),
                )
            },
        );
        let material = materials.add(TextEffectMaterial {
            mask: image.clone(),
            color_0: colors[0],
            color_1: colors[1],
            color_2: colors[2],
            color_3: colors[3],
            parameters: Vec4::new(
                source.effect.outline_width,
                source.effect.glow_radius,
                source.effect.glow_strength,
                if still {
                    0.0
                } else {
                    source.effect.cycle_seconds
                },
            ),
            flags: Vec4::new(
                if source.effect.fill { 1.0 } else { 0.0 },
                layout.scale_factor,
                (glyph_left + padding as f32) / width as f32,
                ((glyph_right - glyph_left) / width as f32).max(0.001),
            ),
        });
        let density = layout.scale_factor;
        let width = width as f32 / density;
        let height = height as f32 / density;
        let inset = padding as f32 / density;
        commands.entity(source.node).insert((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(source.left - inset),
                top: Val::Px(source.top - inset),
                width: Val::Px(width),
                height: Val::Px(height),
                ..Default::default()
            },
            MaterialNode(material.clone()),
        ));
        if text_color.0 != Color::NONE {
            commands.entity(entity).insert(TextColor(Color::NONE));
        }
        cache.entries.insert(
            entity,
            CachedTextEffect {
                mask_key: key,
                material,
                cycle_seconds: source.effect.cycle_seconds,
            },
        );
    }
    if !changed.is_empty() || !cache.entries.is_empty() {
        let _ = make_room(&mut cache, images, &mut stats, 0);
    }
}

fn build_text_effect_mask(
    layout: &TextLayoutInfo,
    node_width: f32,
    images: &Assets<Image>,
) -> Option<(u32, u32, u32, Vec<u8>)> {
    if layout.glyphs.is_empty()
        || !layout.scale_factor.is_finite()
        || layout.scale_factor <= 0.0
        || !node_width.is_finite()
    {
        return None;
    }
    let padding = MASK_PADDING;
    let width = (node_width * layout.scale_factor)
        .ceil()
        .max(layout.size.x)
        .max(0.0) as u32
        + 2 * padding;
    let height = layout.size.y.ceil().max(0.0) as u32 + 2 * padding;
    if width == 0
        || height == 0
        || width > 2048
        || height > 2048
        || width as u64 * height as u64 > 4_194_304
    {
        return None;
    }
    let mut alpha = vec![0_u8; width as usize * height as usize];
    for glyph in &layout.glyphs {
        if !glyph.atlas_info.is_alpha_mask {
            continue;
        }
        let atlas = images.get(glyph.atlas_info.texture)?;
        let data = atlas.data.as_ref()?;
        let atlas_width = atlas.texture_descriptor.size.width as usize;
        let glyph_width = glyph.atlas_info.rect.width().round().max(0.0) as usize;
        let glyph_height = glyph.atlas_info.rect.height().round().max(0.0) as usize;
        let atlas_x = glyph.atlas_info.rect.min.x.round() as usize;
        let atlas_y = glyph.atlas_info.rect.min.y.round() as usize;
        let left = glyph.position.x - glyph_width as f32 * 0.5 + padding as f32;
        let top = glyph.position.y - glyph_height as f32 * 0.5 + padding as f32;
        let sample = |x: i32, y: i32| -> f32 {
            if x < 0 || x >= glyph_width as i32 || y < 0 || y >= glyph_height as i32 {
                return 0.0;
            }
            let offset = ((atlas_y + y as usize) * atlas_width + atlas_x + x as usize) * 4 + 3;
            data.get(offset).copied().unwrap_or(0) as f32
        };
        for dy in top.floor() as i32..(top + glyph_height as f32).ceil() as i32 {
            if dy < 0 || dy >= height as i32 {
                continue;
            }
            let source_y = dy as f32 - top;
            let y0 = source_y.floor() as i32;
            let fy = source_y - y0 as f32;
            for dx in left.floor() as i32..(left + glyph_width as f32).ceil() as i32 {
                if dx < 0 || dx >= width as i32 {
                    continue;
                }
                let source_x = dx as f32 - left;
                let x0 = source_x.floor() as i32;
                let fx = source_x - x0 as f32;
                let upper = sample(x0, y0) * (1.0 - fx) + sample(x0 + 1, y0) * fx;
                let lower = sample(x0, y0 + 1) * (1.0 - fx) + sample(x0 + 1, y0 + 1) * fx;
                let value = (upper * (1.0 - fy) + lower * fy).round() as u8;
                let dest = dy as usize * width as usize + dx as usize;
                let current = alpha[dest] as u16;
                alpha[dest] = (255 - ((255 - current) * (255 - value as u16) / 255)) as u8;
            }
        }
    }
    let foreground = euclidean_distance(&alpha, width as usize, height as usize, true);
    let background = euclidean_distance(&alpha, width as usize, height as usize, false);
    let mut rg = vec![0_u8; alpha.len() * 2];
    for index in 0..alpha.len() {
        // The two distance passes locate the nearest opposite pixel center.
        // Shift that center distance to the edge between pixels, then use the
        // atlas coverage to place antialiased edges between those centers.
        let coverage = alpha[index] as f32 / 255.0;
        let signed = if alpha[index] >= 128 {
            1.0 - background[index]
        } else {
            foreground[index] - 1.0
        } + 0.5
            - coverage;
        rg[index * 2] = alpha[index];
        rg[index * 2 + 1] = ((signed / 128.0 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
    }
    Some((width, height, padding, rg))
}

fn euclidean_distance(alpha: &[u8], width: usize, height: usize, foreground: bool) -> Vec<f32> {
    const FAR: f32 = 1_000_000.0;
    let longest = width.max(height);
    let mut source = vec![0.0; longest];
    let mut result = vec![0.0; longest];
    let mut sites = vec![0; longest];
    let mut intersections = vec![0.0; longest + 1];
    let mut vertical = vec![0.0; alpha.len()];
    for x in 0..width {
        for y in 0..height {
            source[y] = if (alpha[y * width + x] >= 128) == foreground {
                0.0
            } else {
                FAR
            };
        }
        distance_transform_1d(
            &source[..height],
            &mut result[..height],
            &mut sites[..height],
            &mut intersections[..height + 1],
        );
        for y in 0..height {
            vertical[y * width + x] = result[y];
        }
    }
    let mut distances = vec![0.0; alpha.len()];
    for y in 0..height {
        source[..width].copy_from_slice(&vertical[y * width..(y + 1) * width]);
        distance_transform_1d(
            &source[..width],
            &mut result[..width],
            &mut sites[..width],
            &mut intersections[..width + 1],
        );
        for x in 0..width {
            distances[y * width + x] = result[x].sqrt().min(64.0);
        }
    }
    distances
}

fn distance_transform_1d(
    source: &[f32],
    result: &mut [f32],
    sites: &mut [usize],
    intersections: &mut [f32],
) {
    if source.is_empty() {
        return;
    }
    let mut last = 0;
    sites[0] = 0;
    intersections[0] = f32::NEG_INFINITY;
    intersections[1] = f32::INFINITY;
    for q in 1..source.len() {
        let mut s = parabola_intersection(source, q, sites[last]);
        while s <= intersections[last] && last > 0 {
            last -= 1;
            s = parabola_intersection(source, q, sites[last]);
        }
        if s <= intersections[last] {
            sites[0] = q;
            intersections[1] = f32::INFINITY;
        } else {
            last += 1;
            sites[last] = q;
            intersections[last] = s;
            intersections[last + 1] = f32::INFINITY;
        }
    }
    let mut selected = 0;
    for (q, value) in result.iter_mut().enumerate().take(source.len()) {
        while intersections[selected + 1] < q as f32 {
            selected += 1;
        }
        let delta = q as f32 - sites[selected] as f32;
        *value = delta * delta + source[sites[selected]];
    }
}

fn parabola_intersection(source: &[f32], right: usize, left: usize) -> f32 {
    let right_position = right as f32;
    let left_position = left as f32;
    ((source[right] + right_position * right_position)
        - (source[left] + left_position * left_position))
        / (2.0 * (right_position - left_position))
}

#[cfg(test)]
mod distance_tests {
    use super::euclidean_distance;

    #[test]
    fn euclidean_distance_follows_diagonals_and_curves() {
        let mut alpha = vec![0; 7 * 7];
        alpha[8] = 255;
        let distances = euclidean_distance(&alpha, 7, 7, true);
        assert!((distances[5 * 7 + 4] - 5.0).abs() < 0.001);
        assert!((distances[4 * 7 + 4] - (18.0_f32).sqrt()).abs() < 0.001);
    }

    #[test]
    fn euclidean_distance_matches_brute_force_for_both_sides() {
        let width = 9;
        let height = 7;
        let mut alpha = vec![0; width * height];
        for (x, y) in [(1, 1), (2, 4), (6, 2), (7, 5)] {
            alpha[y * width + x] = 255;
        }
        for foreground in [false, true] {
            let actual = euclidean_distance(&alpha, width, height, foreground);
            for y in 0..height {
                for x in 0..width {
                    let expected = (0..height)
                        .flat_map(|other_y| (0..width).map(move |other_x| (other_x, other_y)))
                        .filter(|(other_x, other_y)| {
                            (alpha[other_y * width + other_x] >= 128) == foreground
                        })
                        .map(|(other_x, other_y)| {
                            let dx = x as f32 - other_x as f32;
                            let dy = y as f32 - other_y as f32;
                            (dx * dx + dy * dy).sqrt()
                        })
                        .fold(f32::INFINITY, f32::min);
                    assert!((actual[y * width + x] - expected).abs() < 0.001);
                }
            }
        }
    }
}
