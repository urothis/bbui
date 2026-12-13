struct UiVertexOutput {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
}

@group(1) @binding(0) var<uniform> parameters: vec4<f32>;
@group(1) @binding(1) var<uniform> pointer_state: vec4<f32>;
@group(1) @binding(2) var<uniform> background: vec4<f32>;
@group(1) @binding(3) var<uniform> grid_color: vec4<f32>;
@group(1) @binding(4) var<uniform> active_color: vec4<f32>;
@group(1) @binding(5) var<uniform> accent: vec4<f32>;
@group(1) @binding(6) var<uniform> active_end: vec4<f32>;
@group(1) @binding(7) var<uniform> ripple: vec4<f32>;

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

fn hash_cell(cell: vec2<f32>) -> f32 {
    return fract(sin(dot(cell, vec2<f32>(127.1, 311.7))) * 43758.5453);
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
    let size = input.size;
    let uv = input.uv;
    let aa = max(fwidth(uv.x) * size.x, 0.8);
    let edge = tile_edge(uv, size);
    let plate = smoothstep(-aa, aa, edge);
    let border = plate * (1.0 - smoothstep(parameters.y - aa, parameters.y + aa, edge));

    let settle = clamp(parameters.x, 0.0, 1.0);
    var plate_target = active_color;
    if pointer_state.x > 0.5 {
        let t = select(uv.x, 0.5 - 0.5 * cos((uv.x + pointer_state.y) * 6.2831853), pointer_state.x > 1.5);
        plate_target = mix(active_color, ripple, t);
    }
    let plate_rgb = mix(background.rgb, plate_target.rgb, settle);
    let plate_alpha = mix(background.a, plate_target.a, settle) * plate;
    var premul = plate_rgb * plate_alpha;
    var alpha = plate_alpha;

    let outline_alpha = grid_color.a * border;
    premul = grid_color.rgb * outline_alpha + premul * (1.0 - outline_alpha);
    alpha = outline_alpha + alpha * (1.0 - outline_alpha);

    let triangle = max(triangle_edge(uv, size, true), triangle_edge(uv, size, false));
    let mark = smoothstep(-aa, aa, triangle) * plate;
    let mark_border = mark * (1.0 - smoothstep(parameters.y - aa, parameters.y + aa, triangle));
    let mark_fill_alpha = active_end.a * mark;
    premul = active_end.rgb * mark_fill_alpha + premul * (1.0 - mark_fill_alpha);
    alpha = mark_fill_alpha + alpha * (1.0 - mark_fill_alpha);
    let mark_outline_alpha = accent.a * mark_border;
    premul = accent.rgb * mark_outline_alpha + premul * (1.0 - mark_outline_alpha);
    alpha = mark_outline_alpha + alpha * (1.0 - mark_outline_alpha);

    let base = clamp(premul / max(alpha, 0.0001), vec3<f32>(0.0), vec3<f32>(1.0));
    let grain_strength = clamp(parameters.z, 0.0, 1.0);
    if grain_strength <= 0.0 {
        return vec4<f32>(srgb_to_linear(base), alpha);
    }
    let pixel = floor(uv * size);
    let noise = clamp(hash_cell(pixel) * 2.4 - 0.7, 0.0, 1.0);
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
    let masks = array<u32, 5>(u32(pointer_state.x), u32(pointer_state.y),
        u32(pointer_state.z), u32(pointer_state.w), u32(ripple.x));
    let glow_strength = clamp(parameters.z, 0.0, 1.0);
    let glow_radius = select(0.0, max(parameters.y, 0.0), glow_strength > 0.0);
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
    let on_alpha = background.a * on_coverage;
    let off_alpha = grid_color.a * off_coverage;
    let glow_alpha = background.a * glow_coverage * glow_strength * 0.4;
    let alpha = clamp(on_alpha + off_alpha + glow_alpha, 0.0, 1.0);
    let premul = background.rgb * (on_alpha + glow_alpha) + grid_color.rgb * off_alpha;
    let rgb = clamp(premul / max(alpha, 0.0001), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(srgb_to_linear(rgb), alpha);
}

fn alarm_tape_fragment(input: UiVertexOutput) -> vec4<f32> {
    let pixel = input.uv * input.size;
    if parameters.w >= 8.5 {
        // Source emergency bands: 12/12 px hazard, or 1/6 px FUI hatch.
        let thin = parameters.w >= 8.75;
        let period = select(24.0, 7.0, thin);
        let stripe_width = select(12.0, 1.0, thin);
        let coordinate = fract((pixel.x + pixel.y) / period) * period;
        let coverage = 1.0 - smoothstep(stripe_width - 0.5, stripe_width + 0.5, coordinate);
        let ink = mix(grid_color, background, coverage);
        return vec4<f32>(srgb_to_linear(ink.rgb), ink.a);
    }
    let height = input.size.y;
    var coverage = 0.0;
    var color = background;
    if parameters.w < 7.5 {
        // The published emergency mask repeats a 160 x 80 chevron at 62% row height.
        let tile_height = height * 0.62;
        let tile_width = tile_height * 2.0;
        let x = fract((pixel.x + parameters.x * tile_width) / tile_width) * 160.0;
        var y = (pixel.y - (height - tile_height) * 0.5) / tile_height * 80.0;
        if parameters.w >= 6.5 { y = 80.0 - y; }
        let outer = min(min(y - 8.0, 80.0 - y), (y - 8.0) * 80.0 / 72.0 - abs(x - 80.0));
        let inner = min(min(y - 36.0, 80.0 - y), (y - 36.0) * 48.0 / 44.0 - abs(x - 80.0));
        coverage = smoothstep(-1.0, 1.0, outer) * (1.0 - smoothstep(-1.0, 1.0, inner));
    } else {
        // The alert tape mirrors a 60 x 60 arrow cell into the centre.
        let tile_height = height * 0.84;
        let tile_width = tile_height;
        var x = fract((pixel.x + parameters.x * tile_width) / tile_width) * 60.0;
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
                color = grid_color;
            }
        }
    }
    return vec4<f32>(srgb_to_linear(color.rgb), color.a * coverage);
}

fn chamfered_rect_fragment(input: UiVertexOutput) -> vec4<f32> {
    let point = input.uv * input.size;
    let cut_x = input.size.x * parameters.y;
    let cut_y = max(input.size.y * parameters.z, 0.001);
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
    let edge = 1.0 - smoothstep(parameters.x - aa, parameters.x + aa, distance);
    var border = grid_color;
    if pointer_state.x > 0.5 {
        let angle = atan2(input.uv.y - 0.5, input.uv.x - 0.5);
        let phase = fract(angle / 6.2831853 + 0.5 + pointer_state.y);
        let slot = phase * 4.0;
        if slot < 1.0 {
            border = mix(active_color, active_end, slot);
        } else if slot < 2.0 {
            border = mix(active_end, accent, slot - 1.0);
        } else if slot < 3.0 {
            border = mix(accent, ripple, slot - 2.0);
        } else {
            border = mix(ripple, active_color, slot - 3.0);
        }
    }
    let ink = mix(background, border, edge * border.a);
    return vec4<f32>(srgb_to_linear(ink.rgb), ink.a * coverage);
}

fn cut_corner_rect_fragment(input: UiVertexOutput) -> vec4<f32> {
    let point = input.uv * input.size;
    let cut = min(input.size.x, input.size.y) * parameters.y;
    let corners = u32(pointer_state.z);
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
    let border = 1.0 - smoothstep(parameters.x - aa, parameters.x + aa, distance);
    let fill = mix(background, active_color, input.uv.x);
    let ink = mix(fill, grid_color, border * grid_color.a);
    return vec4<f32>(srgb_to_linear(ink.rgb), ink.a * coverage);
}

fn waveform_solenoid_envelope(u: f32, height: f32, amplitude: f32, phase: f32) -> vec2<f32> {
    let bend = (u - 0.58) / 0.22;
    let axial_swell = exp(-bend * bend);
    let center = 0.42 + 0.55 * axial_swell + 0.012 * sin(phase + u * 6.2831853);
    let radius = 0.22 + amplitude * 0.27 + 0.06 * sin(u * 3.14159265) + 0.1 * u;
    return vec2<f32>(center * height, radius * height);
}

fn waveform_tube_fragment(input: UiVertexOutput) -> vec4<f32> {
    let point = input.uv * input.size;
    let vertical = active_end.y > 0.5;
    let axial_u = select(input.uv.x, input.uv.y, vertical);
    let axial_size = select(input.size.x, input.size.y, vertical);
    let across_unflipped = select(point.y, point.x, vertical);
    let across_size = select(input.size.y, input.size.x, vertical);
    let across = select(across_unflipped, across_size - across_unflipped, active_end.z > 0.5);
    let center = across_size * 0.5;
    let amplitude = across_size * parameters.z;
    let angle = axial_u * 6.2831853 * parameters.x - 6.2831853 * parameters.y + pointer_state.x;
    let strands = i32(pointer_state.y);
    let solenoid = active_end.x > 0.5;
    if solenoid {
        // Project winding paths over a rounded solenoid envelope, along
        // either the horizontal or vertical graph axis.
        let phase = 6.2831853 * parameters.y + pointer_state.x;
        let envelope = waveform_solenoid_envelope(axial_u, across_size, parameters.z, phase);
        let radius = envelope.y;
        let center_across = envelope.x;
        let normalized_y = (across - center_across) / radius;
        var coverage = 0.0;
        var ink = background;
        if abs(normalized_y) <= 1.0 {
            let theta = asin(clamp(normalized_y, -1.0, 1.0));
            let fraction = theta / 3.14159265 + 0.5;
            // The reference has a diffuse phosphor body under the wires,
            // strongest where the projected tube turns toward the viewer.
            coverage = select(0.12 + 0.16 * fraction, 0.025 + 0.045 * fraction, vertical);
            ink = mix(grid_color, active_color, fraction);
            // An analytic nearest-strand test keeps a dense mesh at constant
            // cost instead of looping once per line for every fragment.
            let strand = round(fraction * f32(strands - 1));
            let strand_theta = (strand / f32(strands - 1) - 0.5) * 3.14159265;
            let strand_position = center_across + sin(strand_theta) * radius;
            let distance = abs(across - strand_position);
            let aa = clamp(fwidth(distance), 0.65, 1.25);
            let thread = 0.18 * (1.0 - smoothstep(pointer_state.w * 0.5 - aa, pointer_state.w * 0.5 + aa, distance));
            if thread > coverage { coverage = thread; ink = grid_color; }
            if pointer_state.z > 0.5 {
                // These are the front and rear projections of the same
                // helical turns, driven by the widget's cycles and clock.
                let turns = parameters.x * f32(strands) * 1.4;
                let pitch = select(axial_size / turns, 18.0, vertical);
                let angular = theta / 6.2831853 * f32(strands);
                let axial = axial_u * turns + parameters.y * 3.0 + pointer_state.x / 6.2831853;
                // In the portrait source screen the winding is seen as long,
                // nearly straight diagonal tape runs. Keep a small cylindrical
                // deflection while the envelope supplies the rounded edges.
                let tape_bend = theta * radius * 0.08;
                let tape_scroll = parameters.y * 3.0 + pointer_state.x / 6.2831853;
                let forward = select(axial - angular, (axial_u * axial_size + across * 1.1 + tape_bend) / 18.0 + tape_scroll, vertical);
                let backward = select(axial + angular, (axial_u * axial_size - across * 1.15 - tape_bend) / 25.0 + tape_scroll, vertical);
                let distance_a = abs(fract(forward + 0.5) - 0.5) * pitch;
                let distance_b = abs(fract(backward + 0.5) - 0.5) * select(pitch, 25.0, vertical);
                let aa_a = clamp(fwidth(distance_a), 0.65, 1.25);
                let aa_b = clamp(fwidth(distance_b), 0.65, 1.25);
                let line_a = 1.0 - smoothstep(1.0 - aa_a, 1.0 + aa_a, distance_a);
                let line_b = 1.0 - smoothstep(0.75 - aa_b, 0.75 + aa_b, distance_b);
                let glow_a = 0.4 * (1.0 - smoothstep(1.0, 8.0, distance_a));
                let glow_b = 0.2 * (1.0 - smoothstep(1.0, 7.0, distance_b));
                let winding = max(line_a * select(0.72, 0.65, vertical), glow_a * select(1.0, 0.7, vertical));
                let cross = max(line_b * select(0.38, 0.18, vertical), glow_b * select(1.0, 0.6, vertical));
                if winding > coverage {
                    coverage = winding;
                    let wire_index = i32(round(forward));
                    if wire_index % 3 == 0 { ink = background; }
                    else if wire_index % 3 == 1 { ink = grid_color; }
                    else { ink = active_color; }
                }
                if cross > coverage { coverage = cross; ink = background; }
                if line_a > 0.4 && line_b > 0.4 { coverage = max(coverage, select(0.82, 0.58, vertical)); ink = grid_color; }
            }
            let depth = 0.6 + 0.4 * cos(theta);
            ink = vec4<f32>(ink.rgb * depth, ink.a);
            coverage *= select(0.92, 1.0, fract(point.y * 0.5) > 0.5);
        }
        return vec4<f32>(srgb_to_linear(ink.rgb), ink.a * coverage);
    }
    var coverage = 0.0;
    var ink = background;
    for (var k = 0; k < 16; k += 1) {
        if k >= strands { break; }
        let fraction = f32(k) / max(1.0, f32(strands - 1));
        let y = center + sin(angle + fraction * 1.25) * amplitude;
        let distance = abs(across - y);
        let aa = clamp(fwidth(distance), 0.65, 1.25);
        let hit = 1.0 - smoothstep(pointer_state.w * 0.5 - aa, pointer_state.w * 0.5 + aa, distance);
        if hit > coverage {
            coverage = hit;
            ink = select(select(background, grid_color, fraction >= 0.35), active_color, fraction >= 0.7);
        }
    }
    if pointer_state.z > 0.5 {
        let step = pointer_state.z / 96.0;
        let ring_u = clamp(round(axial_u / step) * step, 0.0, 1.0);
        let ring_angle = ring_u * 6.2831853 * parameters.x - 6.2831853 * parameters.y + pointer_state.x;
        let y0 = center + sin(ring_angle) * amplitude;
        let y1 = center + sin(ring_angle + 1.25) * amplitude;
        let radii = vec2<f32>(6.0, max(3.0, abs(y1 - y0) * 0.5));
        let ring_center = vec2<f32>(ring_u * axial_size, (y0 + y1) * 0.5);
        let ring_point = vec2<f32>(select(point.x, point.y, vertical), across);
        let ring_distance = abs(length((ring_point - ring_center) / radii) - 1.0) * min(radii.x, radii.y);
        let aa = clamp(fwidth(ring_distance), 0.65, 1.25);
        let ring_hit = 1.0 - smoothstep(0.5 - aa, 0.5 + aa, ring_distance);
        if ring_hit > coverage { coverage = ring_hit; ink = grid_color; }
    }
    return vec4<f32>(srgb_to_linear(ink.rgb), ink.a * coverage);
}

@fragment
fn fragment(input: UiVertexOutput) -> @location(0) vec4<f32> {
    if parameters.w >= 11.0 {
        return waveform_tube_fragment(input);
    }
    if parameters.w >= 10.0 {
        let ellipse = length((input.uv - pointer_state.xy) / pointer_state.zw);
        let opacity = (1.0 - smoothstep(0.0, parameters.x, ellipse)) * background.a;
        return vec4<f32>(srgb_to_linear(background.rgb), opacity);
    }
    if parameters.w >= 9.0 {
        let pixel_y = input.uv.y * input.size.y;
        let scanline = select(0.0, parameters.x, fract(pixel_y / 3.0) < (1.0 / 3.0));
        let ellipse = length((input.uv - pointer_state.xy) / pointer_state.zw);
        let vignette = smoothstep(parameters.z, 1.0, ellipse) * parameters.y;
        let opacity = 1.0 - (1.0 - scanline) * (1.0 - vignette);
        return vec4<f32>(0.0, 0.0, 0.0, opacity);
    }
    if parameters.w >= 6.0 {
        return alarm_tape_fragment(input);
    }
    if parameters.w >= 5.75 {
        return cut_corner_rect_fragment(input);
    }
    if parameters.w >= 5.5 {
        return chamfered_rect_fragment(input);
    }
    if parameters.w >= 5.0 {
        return seven_segment_fragment(input);
    }
    if parameters.w >= 3.0 {
        return tile_fragment(input);
    }
    let point = input.uv * input.size;
    let mode = parameters.w;
    let radius = select(
        parameters.x,
        input.size.x / clamp(round(input.size.x / 10.0), 26.0, 64.0) / 1.7320508,
        mode >= 1.5,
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
    let outline = 1.0 - smoothstep(-parameters.y - aa, aa, abs(nearest));
    let inside = 1.0 - smoothstep(-aa, aa, nearest);
    let progress = parameters.z;
    let normalized = center / input.size;
    let t = pointer_state.z;
    let strength = clamp(progress, 0.15, 1.0);
    var selected = 0.0;
    var spread_heat = 1.0;
    if mode < 0.5 {
        let distance = length((normalized - vec2<f32>(0.5, 0.43)) * 1.05);
        let pulse = 0.012 * sin(t * 2.6 + normalized.x * 6.0 + normalized.y * 5.0);
        let radius_energy = 0.08 + strength * 0.065 + pulse;
        var energy = max(0.0, 1.0 - distance / radius_energy);
        if pointer_state.x >= 0.0 && pointer_state.y >= 0.0 {
            let pointer_distance = length(normalized - pointer_state.xy);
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
        if pointer_state.x >= 0.0 && pointer_state.y >= 0.0 {
            let pointer_distance = length(normalized - pointer_state.xy);
            energy = max(energy, max(0.0, 1.0 - pointer_distance / 0.15) * 0.95);
        }
        selected = select(0.0, 1.0, energy > 0.08);
        spread_heat = select(0.42, 0.72, energy > 0.28);
        spread_heat = select(spread_heat, 1.0, energy > 0.52);
    } else {
        let dist = length((normalized - vec2<f32>(0.62, 0.34)) * vec2<f32>(1.2, 0.9));
        let noise = source_fbm(normalized * vec2<f32>(5.0, 4.0));
        let edge = progress - dist * 1.35 + (noise - 0.5) * 0.9;
        selected = select(0.0, 1.0, edge > 0.0);
        let boil = u32(floor(t * 9.0 + source_hash2(i32(cell_id.x) + 99,
            i32(cell_id.y) + 7) * 5.0)) % 7u == 0u;
        spread_heat = select(0.42, 0.72, edge > 0.08);
        spread_heat = select(spread_heat, 1.0, edge > 0.22 && !boil);
    }
    let pointer = pointer_state.xy;
    var glow = 0.0;
    if pointer.x >= 0.0 && pointer.y >= 0.0 {
        let pixel_pointer = pointer * input.size;
        glow = exp(-length(point - pixel_pointer) / (radius * 2.3)) * 0.28;
    }
    let base = background;
    let grid = grid_color;
    var rgb = base.rgb;
    rgb = mix(rgb, grid.rgb, outline * grid.a);
    let fill_color = mix(active_color.rgb, active_end.rgb, input.uv.x);
    rgb = mix(rgb, fill_color, inside * selected * active_color.a * 0.32 * spread_heat);
    rgb = mix(rgb, accent.rgb, outline * selected * accent.a * 0.92 + glow * inside);
    if ripple.z >= 0.0 && ripple.z <= 1.0 {
        let ring_radius = ripple.z * max(input.size.x, input.size.y) * 0.65;
        let ring_distance = abs(length(point - ripple.xy * input.size) - ring_radius);
        let ring = (1.0 - smoothstep(1.0, 5.0, ring_distance)) * (1.0 - ripple.z);
        rgb = mix(rgb, accent.rgb, ring * inside * accent.a * 0.8);
    }
    // The published Original skin lays one dark phosphor column and row
    // every three logical pixels; Modern and Mono pass zero strengths.
    let vertical = select(1.0, 1.0 - pointer_state.w,
        u32(floor(point.x)) % 3u == 0u);
    let horizontal = select(1.0, 1.0 - ripple.w,
        u32(floor(point.y)) % 3u == 0u);
    rgb *= vertical * horizontal;
    return vec4<f32>(srgb_to_linear(rgb), base.a);
}
