import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0)
var<storage, read> segments: array<f32>;
@group(1) @binding(1)
var<storage, read> curves: array<f32>;
@group(1) @binding(2)
var<storage, read> tile_indices: array<u32>;
@group(1) @binding(3)
var<uniform> parameters: vec4<f32>;

fn segment_distance_and_fraction(point: vec2<f32>, start_point: vec2<f32>, end_point: vec2<f32>) -> vec2<f32> {
    let segment = end_point - start_point;
    let length_squared = dot(segment, segment);
    if length_squared <= 0.000001 {
        return vec2<f32>(length(point - start_point), 0.0);
    }
    let t = clamp(dot(point - start_point, segment) / length_squared, 0.0, 1.0);
    return vec2<f32>(length(point - (start_point + segment * t)), t);
}

fn srgb_channel_to_linear(channel: f32) -> f32 {
    if channel <= 0.04045 {
        return channel / 12.92;
    }
    return pow((channel + 0.055) / 1.055, 2.4);
}

fn srgb_to_linear(rgb: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_channel_to_linear(rgb.r),
        srgb_channel_to_linear(rgb.g),
        srgb_channel_to_linear(rgb.b),
    );
}

fn polygon_bar_edge(point: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let edge = b - a;
    return -(edge.x * (point.y - a.y) - edge.y * (point.x - a.x))
        / max(length(edge), 0.000001);
}

fn polygon_bar_distance(point: vec2<f32>, start: vec2<f32>, end: vec2<f32>,
    half_width: f32, slant_start: f32, slant_end: f32) -> f32 {
    let along = normalize(end - start);
    let normal = vec2<f32>(-along.y, along.x) * half_width;
    let p0 = start + normal + along * slant_start;
    let p1 = end + normal - along * slant_end;
    let p2 = end - normal;
    let p3 = start - normal;
    return min(min(polygon_bar_edge(point, p0, p1), polygon_bar_edge(point, p1, p2)),
        min(polygon_bar_edge(point, p2, p3), polygon_bar_edge(point, p3, p0)));
}

fn composite_curve(
    accumulated: vec4<f32>,
    distance: f32,
    start_color: vec4<f32>,
    end_color: vec4<f32>,
    fraction: f32,
    width: f32,
    cap_style: f32,
    pixel_width: f32,
) -> vec4<f32> {
    let half_width = width * 0.5;
    // Flat-cap Line matches the crisp geometric stroke used by the standalone
    // line renderer. The wider curve filter weakens one-pixel UI borders.
    let antialias = select(pixel_width, 0.25, cap_style > 1.5);
    let coverage = 1.0 - smoothstep(half_width - antialias, half_width + antialias, distance);
    let source_alpha = clamp(mix(start_color.a, end_color.a, fraction) * coverage, 0.0, 1.0);
    if source_alpha <= 0.0 {
        return accumulated;
    }
    let source = mix(srgb_to_linear(start_color.rgb), srgb_to_linear(end_color.rgb), fraction);
    let output_alpha = source_alpha + accumulated.a * (1.0 - source_alpha);
    let output_rgb = (source * source_alpha
        + accumulated.rgb * accumulated.a * (1.0 - source_alpha)) / output_alpha;
    return vec4<f32>(output_rgb, output_alpha);
}

@fragment
fn fragment(input: UiVertexOutput) -> @location(0) vec4<f32> {
    let point = input.uv * input.size;
    // Adjacent fragments may visit different curves. Evaluate derivatives
    // before the per-tile loop to keep WebGPU control flow uniform.
    let footprint = fwidth(point);
    let pixel_width = clamp(max(footprint.x, footprint.y), 0.65, 1.25);
    let tile_size = parameters.x;
    let columns = u32(parameters.y);
    let rows = u32(parameters.z);
    let tile_x = min(u32(max(floor(point.x / tile_size), 0.0)), columns - 1u);
    let tile_y = min(u32(max(floor(point.y / tile_size), 0.0)), rows - 1u);
    let tile = tile_y * columns + tile_x;
    let header = tile * 2u;
    let first = tile_indices[header];
    let count = tile_indices[header + 1u];
    let index_base = u32(parameters.w) + first;

    var accumulated = vec4<f32>(0.0);
    var current_curve = 0xffffffffu;
    var current_distance = 1.0e20;
    var current_start_color = vec4<f32>(0.0);
    var current_end_color = vec4<f32>(0.0);
    var current_width = 0.0;
    var current_fraction = 0.0;
    var current_cap_style = 0.0;
    for (var offset = 0u; offset < count; offset = offset + 1u) {
        let segment_index = tile_indices[index_base + offset];
        let curve_index = segment_index / 32u;
        if curve_index != current_curve {
            if current_curve != 0xffffffffu {
                accumulated = composite_curve(
                    accumulated,
                    current_distance,
                    current_start_color,
                    current_end_color,
                    current_fraction,
                    current_width,
                    current_cap_style,
                    pixel_width,
                );
            }
            current_curve = curve_index;
            current_distance = 1.0e20;
            current_fraction = 0.0;
            let curve_base = curve_index * 16u;
            current_start_color = vec4<f32>(
                curves[curve_base],
                curves[curve_base + 1u],
                curves[curve_base + 2u],
                curves[curve_base + 3u],
            );
            current_end_color = vec4<f32>(
                curves[curve_base + 4u],
                curves[curve_base + 5u],
                curves[curve_base + 6u],
                curves[curve_base + 7u],
            );
            current_width = curves[curve_base + 8u];
            current_cap_style = curves[curve_base + 9u];
            if current_cap_style > 2.5 {
                let start = vec2<f32>(curves[curve_base + 10u], curves[curve_base + 12u]);
                let end = vec2<f32>(curves[curve_base + 11u], curves[curve_base + 13u]);
                let span = end - start;
                let projection = dot(point - start, span) / max(dot(span, span), 0.000001);
                let inside = polygon_bar_distance(point, start, end, current_width * 0.5,
                    curves[curve_base + 14u], curves[curve_base + 15u]);
                current_distance = current_width * 0.5 - inside;
                current_fraction = clamp(projection, 0.0, 1.0);
            } else if current_cap_style > 1.5 {
                let start = vec2<f32>(curves[curve_base + 10u], curves[curve_base + 12u]);
                let end = vec2<f32>(curves[curve_base + 11u], curves[curve_base + 13u]);
                let span = end - start;
                let length_squared = dot(span, span);
                let projection = dot(point - start, span) / max(length_squared, 0.000001);
                current_distance = select(1.0e20,
                    abs(span.x * (point.y - start.y) - span.y * (point.x - start.x))
                        / sqrt(max(length_squared, 0.000001)),
                    projection >= 0.0 && projection <= 1.0);
                current_fraction = clamp(projection, 0.0, 1.0);
            } else if current_cap_style > 0.5 {
                let start_x = curves[curve_base + 10u];
                let end_x = curves[curve_base + 11u];
                let fraction = clamp((point.x - start_x) / max(end_x - start_x, 0.0001), 0.0, 1.0);
                let center_y = mix(curves[curve_base + 12u], curves[curve_base + 13u], fraction);
                current_distance = select(1.0e20, abs(point.y - center_y),
                    point.x >= start_x && point.x <= end_x);
                current_fraction = fraction;
            }
        }
        if current_cap_style < 0.5 {
            let segment_base = segment_index * 4u;
            let start_point = vec2<f32>(segments[segment_base], segments[segment_base + 1u]);
            let end_point = vec2<f32>(segments[segment_base + 2u], segments[segment_base + 3u]);
            let nearest = segment_distance_and_fraction(point, start_point, end_point);
            if nearest.x < current_distance {
                current_distance = nearest.x;
                current_fraction = (f32(segment_index % 32u) + nearest.y) / 32.0;
            }
        }
    }
    if current_curve != 0xffffffffu {
        accumulated = composite_curve(accumulated, current_distance, current_start_color,
            current_end_color, current_fraction, current_width, current_cap_style, pixel_width);
    }

    return accumulated;
}
