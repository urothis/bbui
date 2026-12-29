import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0)
var<uniform> points_01: vec4<f32>;
@group(1) @binding(1)
var<uniform> points_23: vec4<f32>;
@group(1) @binding(2)
var<uniform> color: vec4<f32>;
@group(1) @binding(3)
var<uniform> style: vec4<f32>;
@group(1) @binding(4)
var<uniform> end_color: vec4<f32>;

fn bezier_point(t: f32) -> vec2<f32> {
    let inverse = 1.0 - t;
    let p0 = points_01.xy;
    let p1 = points_01.zw;
    let p2 = points_23.xy;
    let p3 = points_23.zw;
    return p0 * (inverse * inverse * inverse)
        + p1 * (3.0 * inverse * inverse * t)
        + p2 * (3.0 * inverse * t * t)
        + p3 * (t * t * t);
}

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

@fragment
fn fragment(input: UiVertexOutput) -> @location(0) vec4<f32> {
    let point = input.uv * input.size;
    if style.y > 0.5 {
        let left = points_01.x;
        let right = points_23.z;
        // Mask after fwidth. WebGPU derivatives need uniform control flow.
        let visible = point.x >= left && point.x <= right;
        // Area control points have evenly spaced x coordinates, so x(t) is linear.
        let t = clamp((point.x - left) / (right - left), 0.0, 1.0);
        let top = bezier_point(t).y;
        let bottom = style.z;
        let aa = clamp(fwidth(point.y - top), 0.65, 1.25);
        let top_coverage = smoothstep(top - aa, top + aa, point.y);
        let bottom_coverage = 1.0 - smoothstep(bottom - aa, bottom + aa, point.y);
        let fraction = clamp((point.y - top) / max(bottom - top, 0.0001), 0.0, 1.0);
        let rgb = mix(srgb_to_linear(color.rgb), srgb_to_linear(end_color.rgb), fraction);
        let alpha = mix(color.a, end_color.a, fraction);
        return vec4<f32>(rgb, select(0.0, alpha * top_coverage * bottom_coverage, visible));
    }
    if style.w > 2.5 {
        let start = points_01.xy;
        let end = points_23.zw;
        let inside = polygon_bar_distance(point, start, end, style.x * 0.5,
            points_01.z, points_23.x);
        let aa = max(fwidth(inside), 0.25);
        let fraction = clamp(dot(point - start, end - start) / max(dot(end - start, end - start), 0.000001), 0.0, 1.0);
        let rgb = mix(srgb_to_linear(color.rgb), srgb_to_linear(end_color.rgb), fraction);
        let alpha = mix(color.a, end_color.a, fraction);
        return vec4<f32>(rgb, alpha * smoothstep(-aa, aa, inside));
    }
    if style.w > 0.5 {
        let start = points_01.xy;
        let end = points_23.zw;
        let span = end.x - start.x;
        let visible = span > 0.0001 && point.x >= start.x && point.x <= end.x;
        let fraction = clamp((point.x - start.x) / max(span, 0.0001), 0.0, 1.0);
        let center = mix(start.y, end.y, fraction);
        let distance = abs(point.y - center);
        let antialias = clamp(fwidth(distance), 0.65, 1.25);
        let coverage = 1.0 - smoothstep(style.x * 0.5 - antialias, style.x * 0.5 + antialias, distance);
        let rgb = mix(srgb_to_linear(color.rgb), srgb_to_linear(end_color.rgb), fraction);
        let alpha = mix(color.a, end_color.a, fraction);
        return vec4<f32>(rgb, select(0.0, alpha * coverage, visible));
    }
    var previous = bezier_point(0.0);
    var distance = 1.0e20;
    var curve_fraction = 0.0;
    for (var index = 1; index <= 32; index = index + 1) {
        let current = bezier_point(f32(index) / 32.0);
        let nearest = segment_distance_and_fraction(point, previous, current);
        if nearest.x < distance {
            distance = nearest.x;
            curve_fraction = (f32(index - 1) + nearest.y) / 32.0;
        }
        previous = current;
    }

    let half_width = style.x * 0.5;
    let antialias = clamp(fwidth(distance), 0.65, 1.25);
    let coverage = 1.0 - smoothstep(half_width - antialias, half_width + antialias, distance);
    let rgb = mix(srgb_to_linear(color.rgb), srgb_to_linear(end_color.rgb), curve_fraction);
    let alpha = mix(color.a, end_color.a, curve_fraction);
    return vec4<f32>(rgb, alpha * coverage);
}
