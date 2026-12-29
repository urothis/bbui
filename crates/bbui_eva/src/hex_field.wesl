struct UiVertexOutput {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
}

struct FieldUniforms {
    parameters: vec4<f32>,
    pointer_state: vec4<f32>,
    background: vec4<f32>,
    grid_color: vec4<f32>,
    active_color: vec4<f32>,
    accent: vec4<f32>,
    active_end: vec4<f32>,
    ripple: vec4<f32>,
    active_mid: vec4<f32>,
    palette_options: vec4<f32>,
    background_mid: vec4<f32>,
    background_end: vec4<f32>,
}
@group(1) @binding(0) var<uniform> field: FieldUniforms;

fn srgb_channel_to_linear(channel: f32) -> f32 {
    if channel <= 0.04045 { return channel / 12.92; }
    return pow((channel + 0.055) / 1.055, 2.4);
}

fn srgb_to_linear(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_channel_to_linear(color.r),
        srgb_channel_to_linear(color.g), srgb_channel_to_linear(color.b));
}

fn hex_distance(point: vec2<f32>, radius: f32) -> f32 {
    let p = abs(point);
    return max(p.x * 0.57735027 + p.y, p.x * 1.15470054) * 0.75 - radius * 0.75;
}

fn source_hash2(x: i32, y: i32) -> f32 {
    var h = u32(x) * 374761393u + u32(y) * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32(h ^ (h >> 16u)) / 4294967295.0;
}

fn source_vnoise(p: vec2<f32>) -> f32 {
    let base = floor(p);
    let fraction = p - base;
    let blend = fraction * fraction * (vec2<f32>(3.0) - 2.0 * fraction);
    let x = i32(base.x);
    let y = i32(base.y);
    let a = source_hash2(x, y);
    let b = source_hash2(x + 1, y);
    let c = source_hash2(x, y + 1);
    let d = source_hash2(x + 1, y + 1);
    return a + (b - a) * blend.x + (c - a) * blend.y
        + (a - b - c + d) * blend.x * blend.y;
}

fn source_fbm(p: vec2<f32>) -> f32 {
    return 0.55 * source_vnoise(p)
        + 0.3 * source_vnoise(p * 2.1 + vec2<f32>(7.3, -3.1))
        + 0.15 * source_vnoise(p * 4.3 + vec2<f32>(-1.7, 5.9));
}

// The published Emergency Hex grain is a stitched 160 px tile with two
// fractal-noise octaves (base frequency 0.9, seed 7). Hashing lattice points
// modulo the octave period keeps adjacent tile edges continuous on the GPU.
fn grain_vnoise(p: vec2<f32>, period: i32) -> f32 {
    let base = floor(p);
    let fraction = p - base;
    let blend = fraction * fraction * (vec2<f32>(3.0) - 2.0 * fraction);
    let x = i32(base.x);
    let y = i32(base.y);
    let x0 = (x % period + period) % period;
    let y0 = (y % period + period) % period;
    let x1 = (x0 + 1) % period;
    let y1 = (y0 + 1) % period;
    let a = source_hash2(x0 + 7, y0 + 7);
    let b = source_hash2(x1 + 7, y0 + 7);
    let c = source_hash2(x0 + 7, y1 + 7);
    let d = source_hash2(x1 + 7, y1 + 7);
    return a + (b - a) * blend.x + (c - a) * blend.y
        + (a - b - c + d) * blend.x * blend.y;
}

// The tile uses the source SVG's 200 x sqrt(3)*100 flat-top geometry.
// Distances are expressed in pixels so the outline stays thin at any size.
fn tile_edge(uv: vec2<f32>, size: vec2<f32>) -> f32 {
    let side = min(uv.x - 0.5 * abs(uv.y - 0.5),
                   1.0 - uv.x - 0.5 * abs(uv.y - 0.5));
    return min(min(uv.y, 1.0 - uv.y) * size.y, side * size.x * 0.8660254);
}

fn triangle_edge(uv: vec2<f32>, size: vec2<f32>, up: bool) -> f32 {
    var top = 0.1;
    var bottom = 0.38;
    var width = 0.15 * (uv.y - top) / (bottom - top);
    if !up {
        top = 0.62;
        bottom = 0.9;
        width = 0.15 * (bottom - uv.y) / (bottom - top);
    }
    let vertical = min(uv.y - top, bottom - uv.y) * size.y;
    let sloped = (width - abs(uv.x - 0.5)) * size.x * 0.85;
    return min(vertical, sloped);
}

fn tile_fragment(input: UiVertexOutput) -> vec4<f32> {
    let padding = field.pointer_state.z;
    let size = input.size - vec2<f32>(padding * 2.0);
    let uv = (input.uv * input.size - vec2<f32>(padding)) / size;
    let aa = max(fwidth(uv.x) * size.x, 0.8);
    let edge = tile_edge(uv, size);
    let plate = smoothstep(-aa, aa, edge);
    let border = plate * (1.0 - smoothstep(field.parameters.y - aa, field.parameters.y + aa, edge));

    let settle = clamp(field.parameters.x, 0.0, 1.0);
    var plate_target = field.active_color;
    if field.pointer_state.x > 0.5 {
        let t = select(uv.x, 0.5 - 0.5 * cos((uv.x + field.pointer_state.y) * 6.2831853), field.pointer_state.x > 1.5);
        plate_target = mix(field.active_color, field.ripple, t);
    }
    let plate_rgb = mix(field.background.rgb, plate_target.rgb, settle);
    let plate_alpha = mix(field.background.a, plate_target.a, settle) * plate;
    var premul = plate_rgb * plate_alpha;
    var alpha = plate_alpha;

    // Shape-following diffuse halo outside the tile, in the same GPU draw.
    let halo_radius = max(padding * 0.6, 0.001);
    let halo = (1.0 - plate) * exp(-2.0 * pow(max(-edge, 0.0) / halo_radius, 2.0))
        * field.pointer_state.w * plate_target.a * 0.56;
    premul = plate_target.rgb * halo + premul * (1.0 - halo);
    alpha = halo + alpha * (1.0 - halo);

    let outline_alpha = field.grid_color.a * border;
    premul = field.grid_color.rgb * outline_alpha + premul * (1.0 - outline_alpha);
    alpha = outline_alpha + alpha * (1.0 - outline_alpha);

    let triangle = max(triangle_edge(uv, size, true), triangle_edge(uv, size, false));
    let mark = smoothstep(-aa, aa, triangle) * plate;
    let mark_border = mark * (1.0 - smoothstep(field.parameters.y - aa, field.parameters.y + aa, triangle));
    let mark_fill_alpha = field.active_end.a * mark;
    premul = field.active_end.rgb * mark_fill_alpha + premul * (1.0 - mark_fill_alpha);
    alpha = mark_fill_alpha + alpha * (1.0 - mark_fill_alpha);
    let mark_outline_alpha = field.accent.a * mark_border;
    premul = field.accent.rgb * mark_outline_alpha + premul * (1.0 - mark_outline_alpha);
    alpha = mark_outline_alpha + alpha * (1.0 - mark_outline_alpha);

    let base = clamp(premul / max(alpha, 0.0001), vec3<f32>(0.0), vec3<f32>(1.0));
    let grain_strength = clamp(field.parameters.z, 0.0, 1.0);
    if grain_strength <= 0.0 {
        return vec4<f32>(srgb_to_linear(base), alpha);
    }
    let pixel = floor(uv * size) % vec2<f32>(160.0);
    let fractal = (grain_vnoise(pixel * 0.9, 144)
        + 0.5 * grain_vnoise(pixel * 1.8, 288)) / 1.5;
    let noise = clamp(fractal * 2.4 - 0.7, 0.0, 1.0);
    var hard_light = 2.0 * base * noise;
    if noise >= 0.5 {
        hard_light = 1.0 - 2.0 * (1.0 - base) * (1.0 - noise);
    }
    let rgb = mix(base, hard_light, grain_strength);
    return vec4<f32>(srgb_to_linear(rgb), alpha);
}

// Published EvaCountdownDigits polygons in their 338 x 104 SVG viewBox.
fn segment_point(segment: i32, index: i32) -> vec2<f32> {
    switch segment {
        case 0: { return array<vec2<f32>, 4>(vec2<f32>(8.0, 2.0), vec2<f32>(48.0, 2.0), vec2<f32>(40.0, 14.0), vec2<f32>(16.0, 14.0))[index]; }
        case 1: { return array<vec2<f32>, 6>(vec2<f32>(51.0, 5.0), vec2<f32>(54.0, 10.0), vec2<f32>(54.0, 46.0), vec2<f32>(47.0, 49.0), vec2<f32>(41.0, 42.0), vec2<f32>(42.0, 16.0))[index]; }
        case 2: { return array<vec2<f32>, 6>(vec2<f32>(47.0, 51.0), vec2<f32>(54.0, 54.0), vec2<f32>(54.0, 90.0), vec2<f32>(51.0, 95.0), vec2<f32>(42.0, 84.0), vec2<f32>(41.0, 58.0))[index]; }
        case 3: { return array<vec2<f32>, 4>(vec2<f32>(16.0, 86.0), vec2<f32>(40.0, 86.0), vec2<f32>(48.0, 98.0), vec2<f32>(8.0, 98.0))[index]; }
        case 4: { return array<vec2<f32>, 6>(vec2<f32>(9.0, 51.0), vec2<f32>(15.0, 58.0), vec2<f32>(14.0, 84.0), vec2<f32>(5.0, 95.0), vec2<f32>(2.0, 90.0), vec2<f32>(2.0, 54.0))[index]; }
        case 5: { return array<vec2<f32>, 6>(vec2<f32>(5.0, 5.0), vec2<f32>(14.0, 16.0), vec2<f32>(15.0, 42.0), vec2<f32>(9.0, 49.0), vec2<f32>(2.0, 46.0), vec2<f32>(2.0, 10.0))[index]; }
        default: { return array<vec2<f32>, 6>(vec2<f32>(11.0, 50.0), vec2<f32>(18.0, 43.0), vec2<f32>(38.0, 43.0), vec2<f32>(45.0, 50.0), vec2<f32>(38.0, 57.0), vec2<f32>(18.0, 57.0))[index]; }
    }
}

fn segment_signed_distance(point: vec2<f32>, segment: i32) -> f32 {
    let count = select(6, 4, segment == 0 || segment == 3);
    var distance = 1e6;
    for (var edge_index = 0; edge_index < count; edge_index += 1) {
        let a = segment_point(segment, edge_index);
        let b = segment_point(segment, (edge_index + 1) % count);
        let edge = b - a;
        distance = min(distance, (edge.x * (point.y - a.y) - edge.y * (point.x - a.x)) / length(edge));
    }
    return distance;
}

fn seven_segment_fragment(input: UiVertexOutput) -> vec4<f32> {
    let scale = min(input.size.x / 338.0, input.size.y / 104.0);
    let offset = (input.size - vec2<f32>(338.0, 104.0) * scale) * 0.5;
    let source = (input.uv * input.size - offset) / scale;
    // Inverse of the source group: translate(8, 2) skewX(-5).
    let y = source.y - 2.0;
    let x = source.x - 8.0 + 0.0874887 * y;
    let point = vec2<f32>(x, y);
    let positions = array<vec3<f32>, 5>(
        vec3<f32>(6.0, 0.0, 1.0), vec3<f32>(86.0, 0.0, 1.0),
        vec3<f32>(150.0, 0.0, 1.0), vec3<f32>(230.0, 22.0, 0.78),
        vec3<f32>(280.0, 22.0, 0.78),
    );
    let masks = array<u32, 5>(u32(field.pointer_state.x), u32(field.pointer_state.y),
        u32(field.pointer_state.z), u32(field.pointer_state.w), u32(field.ripple.x));
    let glow_strength = clamp(field.parameters.z, 0.0, 1.0);
    let glow_radius = select(0.0, max(field.parameters.y, 0.0), glow_strength > 0.0);
    var on_coverage = 0.0;
    var off_coverage = 0.0;
    var glow_coverage = 0.0;
    for (var digit = 0; digit < 5; digit += 1) {
        let spec = positions[digit];
        let local = (point - spec.xy) / spec.z;
        if local.x < -glow_radius || local.x > 56.0 + glow_radius ||
           local.y < -glow_radius || local.y > 100.0 + glow_radius { continue; }
        for (var segment = 0; segment < 7; segment += 1) {
            let distance = segment_signed_distance(local, segment);
            let coverage = smoothstep(-0.7, 0.7, distance);
            if (masks[digit] & (1u << u32(segment))) != 0u {
                on_coverage = max(on_coverage, coverage);
                if glow_strength > 0.0 {
                    glow_coverage = max(glow_coverage,
                        smoothstep(-glow_radius, 0.0, distance) * (1.0 - coverage));
                }
            } else {
                off_coverage = max(off_coverage, coverage);
            }
        }
        break;
    }
    let colon_one = vec2<f32>(66.0, 0.0);
    let colon_two = vec2<f32>(212.0, 22.0);
    let dot_one = max(5.2 - length(point - colon_one - vec2<f32>(9.0, 31.0)),
                      5.2 - length(point - colon_one - vec2<f32>(9.0, 69.0)));
    let dot_two = max(5.2 - length((point - colon_two) / 0.78 - vec2<f32>(9.0, 31.0)),
                      5.2 - length((point - colon_two) / 0.78 - vec2<f32>(9.0, 69.0)));
    let dot_distance = max(dot_one, dot_two);
    let dot_coverage = smoothstep(-0.7, 0.7, dot_distance);
    on_coverage = max(on_coverage, dot_coverage);
    if glow_strength > 0.0 {
        glow_coverage = max(glow_coverage,
            smoothstep(-glow_radius, 0.0, dot_distance) * (1.0 - dot_coverage));
    }
    let on_alpha = field.background.a * on_coverage;
    let off_alpha = field.grid_color.a * off_coverage;
    let glow_alpha = field.background.a * glow_coverage * glow_strength * 0.4;
    let alpha = clamp(on_alpha + off_alpha + glow_alpha, 0.0, 1.0);
    let premul = field.background.rgb * (on_alpha + glow_alpha) + field.grid_color.rgb * off_alpha;
    let rgb = clamp(premul / max(alpha, 0.0001), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(srgb_to_linear(rgb), alpha);
}

fn alarm_tape_fragment(input: UiVertexOutput) -> vec4<f32> {
    let pixel = input.uv * input.size;
    if field.parameters.w >= 8.5 {
        // Source emergency bands: 12/12 px hazard, or 1/6 px FUI hatch.
        let thin = field.parameters.w >= 8.75;
        let period = select(24.0, 7.0, thin);
        let stripe_width = select(12.0, 1.0, thin);
        let coordinate = fract((pixel.x + pixel.y) / period) * period;
        let coverage = 1.0 - smoothstep(stripe_width - 0.5, stripe_width + 0.5, coordinate);
        let ink = mix(field.grid_color, field.background, coverage);
        return vec4<f32>(srgb_to_linear(ink.rgb), ink.a * field.palette_options.w);
    }
    let height = input.size.y;
    var coverage = 0.0;
    var color = field.background;
    if field.parameters.w < 7.5 {
        // The published emergency mask repeats a 160 x 80 chevron at 62% row height.
        let tile_height = height * 0.62;
        let tile_width = tile_height * 2.0;
        let x = fract((pixel.x + field.parameters.x * tile_width) / tile_width) * 160.0;
        var y = (pixel.y - (height - tile_height) * 0.5) / tile_height * 80.0;
        if field.parameters.w >= 6.5 { y = 80.0 - y; }
        let outer = min(min(y - 8.0, 80.0 - y), (y - 8.0) * 80.0 / 72.0 - abs(x - 80.0));
        let inner = min(min(y - 36.0, 80.0 - y), (y - 36.0) * 48.0 / 44.0 - abs(x - 80.0));
        coverage = smoothstep(-1.0, 1.0, outer) * (1.0 - smoothstep(-1.0, 1.0, inner));
    } else {
        // The alert tape mirrors a 60 x 60 arrow cell into the centre.
        let tile_height = height * 0.84;
        let tile_width = tile_height;
        var x = fract((pixel.x + field.parameters.x * tile_width) / tile_width) * 60.0;
        if pixel.x > input.size.x * 0.5 { x = 60.0 - x; }
        let y = (pixel.y - height * 0.08) / tile_height * 60.0;
        let point = min(min(y - 2.0, 58.0 - y),
                        min(x - (32.0 - abs(y - 30.0)), 52.0 - abs(y - 30.0) - x));
        coverage = smoothstep(-1.0, 1.0, point);
        if pixel.y < height * 0.032 || pixel.y > height * 0.968 {
            coverage = 1.0;
        }
        // A square rotated 45 degrees with the source's field and ink rings.
        let diamond = (abs(pixel.x - input.size.x * 0.5)
            + abs(pixel.y - height * 0.5)) * 0.7071068;
        if diamond < height * 0.451 {
            coverage = 1.0;
            if diamond >= height * 0.335 && diamond < height * 0.409 {
                color = field.grid_color;
            }
        }
    }
    return vec4<f32>(srgb_to_linear(color.rgb), color.a * coverage);
}

fn chamfered_rect_fragment(input: UiVertexOutput) -> vec4<f32> {
    let point = input.uv * input.size;
    let cut_x = input.size.x * field.parameters.y;
    let cut_y = max(input.size.y * field.parameters.z, 0.001);
    let slope = cut_x / cut_y;
    let diagonal_scale = sqrt(1.0 + slope * slope);
    let cut_start = input.size.y - cut_y;
    let distance = min(
        min(min(point.x, input.size.x - point.x), min(point.y, input.size.y - point.y)),
        min(
            (point.x - slope * (point.y - cut_start)) / diagonal_scale,
            (input.size.x - point.x - slope * (point.y - cut_start)) / diagonal_scale,
        ),
    );
    let aa = max(fwidth(distance), 0.65);
    let coverage = smoothstep(-aa, aa, distance);
    let edge = 1.0 - smoothstep(field.parameters.x - aa, field.parameters.x + aa, distance);
    var border = field.grid_color;
    if field.pointer_state.x > 0.5 {
        let angle = atan2(input.uv.y - 0.5, input.uv.x - 0.5);
        let phase = fract(angle / 6.2831853 + 0.5 + field.pointer_state.y);
        let slot = phase * 4.0;
        if slot < 1.0 {
            border = mix(field.active_color, field.active_end, slot);
        } else if slot < 2.0 {
            border = mix(field.active_end, field.accent, slot - 1.0);
        } else if slot < 3.0 {
            border = mix(field.accent, field.ripple, slot - 2.0);
        } else {
            border = mix(field.ripple, field.active_color, slot - 3.0);
        }
    }
    let ink = mix(field.background, border, edge * border.a);
    return vec4<f32>(srgb_to_linear(ink.rgb), ink.a * coverage);
}

fn cut_corner_rect_fragment(input: UiVertexOutput) -> vec4<f32> {
    let point = input.uv * input.size;
    let cut = min(input.size.x, input.size.y) * field.parameters.y;
    let corners = u32(field.pointer_state.z);
    var distance = min(
        min(point.x, input.size.x - point.x),
        min(point.y, input.size.y - point.y),
    );
    if (corners & 1u) != 0u {
        distance = min(distance, (point.x + point.y - cut) * 0.7071068);
    }
    if (corners & 2u) != 0u {
        distance = min(distance, (input.size.x - point.x + point.y - cut) * 0.7071068);
    }
    if (corners & 4u) != 0u {
        distance = min(distance, (input.size.x - point.x + input.size.y - point.y - cut) * 0.7071068);
    }
    if (corners & 8u) != 0u {
        distance = min(distance, (point.x + input.size.y - point.y - cut) * 0.7071068);
    }
    let aa = max(fwidth(distance), 0.65);
    let coverage = smoothstep(-aa, aa, distance);
    let border = 1.0 - smoothstep(field.parameters.x - aa, field.parameters.x + aa, distance);
    let fill = mix(field.background, field.active_color, input.uv.x);
    let ink = mix(fill, field.grid_color, border * field.grid_color.a);
    return vec4<f32>(srgb_to_linear(ink.rgb), ink.a * coverage);
}

fn solenoid_graph_fragment(input: UiVertexOutput) -> vec4<f32> {
    let vertical = field.active_end.y > 0.5;
    let axis_size = select(input.size.x, input.size.y, vertical);
    let across_size = select(input.size.y, input.size.x, vertical);
    let u = select(input.uv.x, input.uv.y, vertical);
    let across_uv = select(input.uv.y, input.uv.x, vertical);
    let across = select(across_uv, 1.0 - across_uv, field.active_end.x > 0.5) * across_size;
    let center = across_size * 0.5;
    let amplitude = across_size * field.parameters.z;
    let span = field.pointer_state.x;
    let phase_offset = field.active_end.w;
    let angle = u * 6.2831853 * field.parameters.x - 6.2831853 * field.parameters.y + phase_offset;
    let strands = i32(field.pointer_state.y);
    var coverage = 0.0;
    var ink = field.background;
    let wrap_phase = u * 96.0 / max(field.pointer_state.z, 1.0);
    let wrap_strength = field.active_end.z / 24.0;
    {
        // Bend the strand family in a local patch. The same map is
        // used for the inverse lookup, strand position, and tangent so the
        // tube shading follows the actual curve instead of a screen mask.
        let fold_x = (u - field.accent.x) / max(field.accent.y, 0.05);
        let fold = exp(-fold_x * fold_x);
        let fold_derivative = -2.0 * fold_x * fold / max(field.accent.y, 0.05);
        let fold_scale = 1.0 - field.accent.w * fold;
        let fold_shift = field.accent.z * across_size * fold;
        // Invert the sine family. A phase span at most 2pi
        // has two unique roots for a given transverse pixel. Evaluate each
        // root's nearest strand and its neighbors, independent of density.
        let wave_value = clamp(((across - fold_shift) / fold_scale - center) / amplitude, -1.0, 1.0);
        let first_root = asin(wave_value);
        for (var branch = 0; branch < 2; branch += 1) {
            let raw_root = select(first_root, 3.14159265 - first_root, branch == 1);
            let root = raw_root + 6.2831853 * round((angle + span * 0.5 - raw_root) / 6.2831853);
            let nearest = round(clamp((root - angle) / span, 0.0, 1.0) * f32(strands - 1));
            for (var neighbor = -1; neighbor <= 1; neighbor += 1) {
                let k = clamp(i32(nearest) + neighbor, 0, strands - 1);
                let fraction = f32(k) / f32(strands - 1);
                let strand_angle = angle + fraction * span;
                let wave_y = center + sin(strand_angle) * amplitude;
                let y = fold_shift + fold_scale * wave_y;
                let slope = ((field.accent.z * across_size - field.accent.w * wave_y) * fold_derivative
                    + fold_scale * cos(strand_angle) * amplitude * 6.2831853 * field.parameters.x) / axis_size;
                let normal_distance = (across - y) / sqrt(1.0 + slope * slope);
                let wrap = cos(6.2831853 * (wrap_phase + fraction * 0.35));
                let ridge = max(wrap, 0.0);
                let radius = field.pointer_state.w * 0.5 * (1.0 + wrap_strength * 0.22 * ridge * ridge);
                let transverse = clamp(normal_distance / radius, -1.0, 1.0);
                let depth = sqrt(max(0.0, 1.0 - transverse * transverse));
                let diffuse = max(0.0, transverse * 0.35 + depth * 0.94);
                let light = 0.25 + 0.75 * diffuse + wrap_strength * 0.10 * ridge;
                let distance = abs(normal_distance);
                let aa = clamp(fwidth(distance), 0.65, 1.25);
                let hit = 1.0 - smoothstep(radius - aa, radius + aa, distance);
                if hit > coverage {
                    coverage = hit;
                    let base = select(select(field.background, field.grid_color, fraction >= 0.35), field.active_color, fraction >= 0.7);
                    ink = vec4<f32>(base.rgb * light, base.a);
                }
            }
        }
    }
    return vec4<f32>(srgb_to_linear(ink.rgb), ink.a * coverage);
}

fn waveform_tube_fragment(input: UiVertexOutput) -> vec4<f32> {
    // Project a circular winding around a sine-shaped centerline. The browser
    // component's detached oval marks flatten this into a screen decoration;
    // the film reference shows strands following the moving tube itself.
    let u = input.uv.x;
    let across = input.uv.y * input.size.y;
    let wave_angle = u * 6.2831853 * field.parameters.x - 6.2831853 * field.parameters.y + field.active_end.w;
    let centerline = input.size.y * (0.5 + 0.65 * field.parameters.z * sin(wave_angle));
    let radius = input.size.y * 0.18;
    let winding_angle = u * 18.849556 * field.parameters.x - 18.849556 * field.parameters.y + field.active_end.w;
    let strands = i32(field.pointer_state.y);
    let value = clamp((across - centerline) / radius, -1.0, 1.0);
    let first_root = asin(value);
    var coverage = 0.0;
    var ink = field.background;
    for (var branch = 0; branch < 2; branch += 1) {
        let raw_root = select(first_root, 3.14159265 - first_root, branch == 1);
        let root = raw_root + 6.2831853 * round((winding_angle + 3.14159265 - raw_root) / 6.2831853);
        let nearest = round(clamp((root - winding_angle) / 6.2831853, 0.0, 1.0) * f32(strands - 1));
        for (var neighbor = -1; neighbor <= 1; neighbor += 1) {
            let k = clamp(i32(nearest) + neighbor, 0, strands - 1);
            let fraction = f32(k) / f32(strands - 1);
            let strand_angle = winding_angle + fraction * 6.2831853;
            let y = centerline + radius * sin(strand_angle);
            let slope = (input.size.y * 0.65 * field.parameters.z * cos(wave_angle) * 6.2831853 * field.parameters.x
                + radius * cos(strand_angle) * 18.849556 * field.parameters.x) / input.size.x;
            let distance = abs(across - y) / sqrt(1.0 + slope * slope);
            let aa = clamp(fwidth(distance), 0.65, 1.25);
            let hit = 1.0 - smoothstep(field.pointer_state.w * 0.5 - aa, field.pointer_state.w * 0.5 + aa, distance);
            if hit > coverage {
                coverage = hit;
                let base = select(select(field.background, field.grid_color, fraction >= 0.35), field.active_color, fraction >= 0.7);
                let light = 0.48 + 0.52 * max(0.0, cos(strand_angle));
                ink = vec4<f32>(base.rgb * light, base.a);
            }
        }
    }
    return vec4<f32>(srgb_to_linear(ink.rgb), ink.a * coverage);
}

@fragment
fn fragment(input: UiVertexOutput) -> @location(0) vec4<f32> {
    if field.parameters.w >= 12.5 {
        let pixel = input.uv * input.size;
        let columns = select(4.0, 2.0, input.size.x <= field.parameters.y);
        var divider = 0.0;
        for (var column = 1; column < 4; column = column + 1) {
            if f32(column) < columns {
                let x = input.size.x * f32(column) / columns;
                divider = max(divider, 1.0 - smoothstep(0.0, 1.0, abs(pixel.x - x)));
            }
        }
        if columns == 2.0 {
            divider = max(divider, 1.0 - smoothstep(0.0, 1.0, abs(pixel.y - input.size.y * 0.5)));
        }
        let bottom = select(0.0, 1.0, pixel.y >= input.size.y - field.parameters.x);
        let ink = select(field.grid_color, field.active_color, bottom > 0.0);
        return vec4<f32>(srgb_to_linear(ink.rgb), max(divider * field.grid_color.a, bottom * field.active_color.a));
    }
    if field.parameters.w >= 11.5 {
        return solenoid_graph_fragment(input);
    }
    if field.parameters.w >= 11.0 {
        return waveform_tube_fragment(input);
    }
    if field.parameters.w >= 10.0 {
        let ellipse = length((input.uv - field.pointer_state.xy) / field.pointer_state.zw);
        let opacity = (1.0 - smoothstep(0.0, field.parameters.x, ellipse)) * field.background.a;
        return vec4<f32>(srgb_to_linear(field.background.rgb), opacity);
    }
    if field.parameters.w >= 9.0 {
        let pixel_y = input.uv.y * input.size.y;
        let scanline = select(0.0, field.parameters.x, fract(pixel_y / 3.0) < (1.0 / 3.0));
        let ellipse = length((input.uv - field.pointer_state.xy) / field.pointer_state.zw);
        let vignette = smoothstep(field.parameters.z, 1.0, ellipse) * field.parameters.y;
        let opacity = 1.0 - (1.0 - scanline) * (1.0 - vignette);
        return vec4<f32>(0.0, 0.0, 0.0, opacity);
    }
    if field.parameters.w >= 6.0 {
        return alarm_tape_fragment(input);
    }
    if field.parameters.w >= 5.75 {
        return cut_corner_rect_fragment(input);
    }
    if field.parameters.w >= 5.5 {
        return chamfered_rect_fragment(input);
    }
    if field.parameters.w >= 5.0 {
        return seven_segment_fragment(input);
    }
    if field.parameters.w >= 3.0 {
        return tile_fragment(input);
    }
    let point = input.uv * input.size;
    let mode = field.parameters.w;
    let radius = select(
        field.parameters.x,
        input.size.x / clamp(round(input.size.x / 10.0), 26.0, 64.0) / 1.7320508,
        mode >= 1.5 && mode < 2.4,
    );
    let row_step = radius * 1.5;
    let col_step = radius * 1.7320508;
    let base_row = floor(point.y / row_step);
    var nearest = 1e6;
    var cell_id = vec2<f32>(0.0);
    var center = vec2<f32>(0.0);
    for (var row_offset = -1; row_offset <= 1; row_offset += 1) {
        let row = base_row + f32(row_offset);
        let stagger = (row - floor(row * 0.5) * 2.0) * 0.5;
        let col = floor(point.x / col_step - stagger + 0.5);
        let candidate = vec2<f32>((col + stagger) * col_step, row * row_step);
        let distance = hex_distance(point - candidate, radius);
        if distance < nearest {
            nearest = distance;
            cell_id = vec2<f32>(col, row);
            center = candidate;
        }
    }

    let aa = max(fwidth(nearest), 0.7);
    let outline = 1.0 - smoothstep(-field.parameters.y - aa, aa, abs(nearest));
    let inside = 1.0 - smoothstep(-aa, aa, nearest);
    let progress = field.parameters.z;
    let normalized = center / input.size;
    let t = field.pointer_state.z;
    let strength = clamp(progress, 0.15, 1.0);
    var selected = 0.0;
    var spread_heat = 1.0;
    if mode < 0.5 {
        let distance = length((normalized - vec2<f32>(0.5, 0.43)) * 1.05);
        let pulse = 0.012 * sin(t * 2.6 + normalized.x * 6.0 + normalized.y * 5.0);
        let radius_energy = 0.08 + strength * 0.065 + pulse;
        var energy = max(0.0, 1.0 - distance / radius_energy);
        if field.pointer_state.x >= 0.0 && field.pointer_state.y >= 0.0 {
            let pointer_distance = length(normalized - field.pointer_state.xy);
            energy = max(energy, max(0.0, 1.0 - pointer_distance / 0.15) * 0.72);
        }
        selected = select(0.0, 1.0, energy > 0.08);
        spread_heat = select(0.42, 0.72, energy > 0.36);
        spread_heat = select(spread_heat, 1.0, energy > 0.68);
    } else if mode < 1.5 {
        let sway_x = 0.018 * sin(t * 1.4);
        let sway_y = 0.015 * cos(t * 1.1);
        let d1 = length((normalized - vec2<f32>(0.43 + sway_x, 0.48 + sway_y)) * vec2<f32>(1.15, 0.92));
        let d2 = length((normalized - vec2<f32>(0.37 - sway_x * 0.6, 0.30)) * vec2<f32>(1.35, 1.15));
        let d3 = length((normalized - vec2<f32>(0.55 + sway_x * 0.5, 0.56)) * vec2<f32>(1.15, 1.2));
        let satellite = length((normalized - vec2<f32>(0.77, 0.73)) * 1.25);
        let scatter = length((normalized - vec2<f32>(0.16, 0.36)) * vec2<f32>(1.5, 1.1));
        let warp = 0.032 * sin(normalized.x * 14.0 + t * 1.8) * cos(normalized.y * 12.0 - t * 1.3);
        let scale = 0.68 + strength * 0.56;
        let main_energy = max(
            max(1.0 - (d1 + warp) / (0.29 * scale), 1.0 - (d2 + warp) / (0.22 * scale)),
            1.0 - (d3 + warp) / (0.22 * scale),
        );
        var energy = max(max(0.0, main_energy), max((1.0 - satellite / (0.125 * scale)) * 0.94,
            (1.0 - scatter / (0.12 * scale)) * 0.38));
        if field.pointer_state.x >= 0.0 && field.pointer_state.y >= 0.0 {
            let pointer_distance = length(normalized - field.pointer_state.xy);
            energy = max(energy, max(0.0, 1.0 - pointer_distance / 0.15) * 0.95);
        }
        selected = select(0.0, 1.0, energy > 0.08);
        spread_heat = select(0.42, 0.72, energy > 0.28);
        spread_heat = select(spread_heat, 1.0, energy > 0.52);
    } else if mode < 2.4 {
        let dist = length((normalized - vec2<f32>(0.62, 0.34)) * vec2<f32>(1.2, 0.9));
        let noise = source_fbm(normalized * vec2<f32>(5.0, 4.0));
        let edge = progress - dist * 1.35 + (noise - 0.5) * 0.9;
        selected = select(0.0, 1.0, edge > 0.0);
        let boil = u32(floor(t * 9.0 + source_hash2(i32(cell_id.x) + 99,
            i32(cell_id.y) + 7) * 5.0)) % 7u == 0u;
        spread_heat = select(0.42, 0.72, edge > 0.08);
        spread_heat = select(spread_heat, 1.0, edge > 0.22 && !boil);
    } else {
        // The episode's 87th protein wall is an outline lattice. Only sparse
        // whole cells ignite near the breach; the grid itself stays visible.
        let drift = vec2<f32>(0.025 * sin(t * 0.35), 0.015 * cos(t * 0.27));
        let focal = vec2<f32>(0.65, 0.52) + drift;
        let delta = (normalized - focal) * vec2<f32>(1.16, 0.9);
        let distance = length(delta);
        let shape_noise = source_fbm(normalized * vec2<f32>(6.0, 5.0));
        let cell_noise = source_hash2(i32(cell_id.x) + 41, i32(cell_id.y) + 79);
        let reach = 0.06 + progress * 0.30;
        let fringe = reach - distance + (shape_noise - 0.5) * 0.10;
        selected = select(0.0, 1.0, fringe > 0.0 && cell_noise > 0.63);
        spread_heat = select(0.55, 1.0, fringe > 0.09 && cell_noise > 0.80);
    }
    let pointer = field.pointer_state.xy;
    var glow = 0.0;
    if pointer.x >= 0.0 && pointer.y >= 0.0 {
        let pixel_pointer = pointer * input.size;
        glow = exp(-length(point - pixel_pointer) / (radius * 2.3)) * 0.28;
    }
    let bed_weights = input.size * input.size;
    let bed_position = dot(input.uv, bed_weights) / (bed_weights.x + bed_weights.y);
    let base = select(
        mix(field.background, field.background_mid, clamp(bed_position / 0.42, 0.0, 1.0)),
        mix(field.background_mid, field.background_end, clamp((bed_position - 0.42) / 0.58, 0.0, 1.0)),
        bed_position > 0.42,
    );
    let grid = field.grid_color;
    var rgb = base.rgb;
    rgb = mix(rgb, grid.rgb, outline * grid.a);
    var fill_color = field.active_end;
    var fill_opacity = inside * selected;
    if field.palette_options.x > 0.5 {
        // Caller-owned horizontal gradients keep their previous treatment.
        fill_color = mix(field.active_color, field.active_end, input.uv.x);
        fill_opacity *= 0.32 * spread_heat;
    } else {
        // The source uses hot, medium and low cell fills, selected by energy.
        fill_color = select(field.active_end, field.active_mid, spread_heat > 0.5);
        fill_color = select(fill_color, field.active_color, spread_heat > 0.9);
    }
    rgb = mix(rgb, fill_color.rgb, fill_opacity * fill_color.a);
    if field.palette_options.y > 0.0 && mode < 1.5 {
        let focal = select(vec2<f32>(0.44, 0.49), vec2<f32>(0.5, 0.43), mode < 0.5);
        let inner = select(8.0, 4.0, mode < 0.5);
        let reach = input.size.x * select(0.38, 0.24, mode < 0.5);
        let halo = 1.0 - smoothstep(inner, reach, length(point - focal * input.size));
        rgb = min(vec3<f32>(1.0), rgb + field.active_color.rgb * halo * field.palette_options.y);
    }
    rgb = mix(rgb, field.accent.rgb, outline * selected * field.accent.a * 0.92 + glow * inside);
    if mode >= 2.4 {
        let focal = vec2<f32>(0.65 + 0.025 * sin(t * 0.35), 0.52 + 0.015 * cos(t * 0.27));
        let distance = length((normalized - focal) * vec2<f32>(1.16, 0.9));
        let halo = exp(-distance * distance / 0.022) * progress * field.palette_options.y;
        rgb = min(vec3<f32>(1.0), rgb + field.active_color.rgb * halo * 0.35);
    }
    if field.ripple.z >= 0.0 && field.ripple.z <= 1.0 {
        let ring_radius = field.ripple.z * max(input.size.x, input.size.y) * 0.65;
        let ring_distance = abs(length(point - field.ripple.xy * input.size) - ring_radius);
        let ring = (1.0 - smoothstep(1.0, 5.0, ring_distance)) * (1.0 - field.ripple.z);
        rgb = mix(rgb, field.accent.rgb, ring * inside * field.accent.a * 0.8);
    }
    // The published Original skin lays one dark phosphor column and row
    // every three logical pixels; Modern and Mono pass zero strengths.
    let vertical = select(1.0, 1.0 - field.pointer_state.w,
        u32(floor(point.x)) % 3u == 0u);
    let horizontal = select(1.0, 1.0 - field.ripple.w,
        u32(floor(point.y)) % 3u == 0u);
    rgb *= vertical * horizontal;
    return vec4<f32>(srgb_to_linear(rgb), base.a);
}
