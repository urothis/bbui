struct UiVertexOutput {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
}

// Offset in radians, frequency ratio, amplitude, loss.
@group(1) @binding(0) var<uniform> wave: vec4<f32>;
// Loss phase, host time * 24, channel index, jitter.
@group(1) @binding(1) var<uniform> motion: vec4<f32>;
@group(1) @binding(2) var<uniform> start_color: vec4<f32>;
@group(1) @binding(3) var<uniform> end_color: vec4<f32>;

fn source_hash(sample: f32, seed: f32) -> f32 {
    return fract(sin((sample + seed * 57.3) * 127.1 + 311.7) * 43758.5453);
}

fn source_vnoise(position: f32, seed: f32) -> f32 {
    let base = floor(position);
    let fraction = position - base;
    let a = source_hash(base, seed);
    let b = source_hash(base + 1.0, seed);
    let eased = fraction * fraction * (3.0 - 2.0 * fraction);
    return (a + (b - a) * eased) * 2.0 - 1.0;
}

fn sample_y(index: f32) -> f32 {
    if motion.z >= 100.0 {
        let channel = i32(motion.z - 100.0 + 0.5);
        let u = index / 239.0;
        let noise = source_vnoise(index * 0.17 + motion.y * 0.2, f32(channel) + 31.0);
        var displacement = 0.0;
        switch channel {
            case 0: { displacement = 0.11 * sin(u * 29.0) + 0.08 * noise; }
            case 1: { displacement = 0.28 * sin(u * 12.0 + 0.7) + 0.08 * noise + 0.04 * sin(u * 67.0); }
            case 2: { displacement = 0.13 * sin(u * 21.0 + 1.1) + 0.10 * noise; }
            case 3: { displacement = 0.34 * sin(u * 10.0 + 0.8) + 0.04 * sin(u * 25.0); }
            default: { displacement = 0.13 * sin(u * 18.0) + 0.13 * noise; }
        }
        return 0.5 - displacement * clamp(wave.z * 1.7, 0.2, 1.0);
    }
    let reference_phase = -12.566370614359172 + (index / 239.0) * 25.132741228718345;
    let phase = reference_phase * wave.y + wave.x;
    var value = wave.z * sin(phase);
    if wave.w > 0.0 {
        value += wave.w * 0.34 * sin(3.0 * reference_phase * wave.y + motion.x);
    }
    if motion.w > 0.0 {
        let channel = select(motion.z, motion.z - 100.0, motion.z >= 100.0);
        value += motion.w * source_vnoise(index * 0.9 + motion.y, channel + 31.0);
    }
    return 0.5 - clamp(value, -1.25, 1.25) * 0.37;
}

fn srgb_channel_to_linear(channel: f32) -> f32 {
    if channel <= 0.04045 { return channel / 12.92; }
    return pow((channel + 0.055) / 1.055, 2.4);
}

@fragment
fn fragment(input: UiVertexOutput) -> @location(0) vec4<f32> {
    let vertical = motion.z >= 100.0;
    let along = select(input.uv.x, input.uv.y, vertical);
    let across = select(input.uv.y, input.uv.x, vertical);
    let along_size = select(input.size.x, input.size.y, vertical);
    let across_size = select(input.size.y, input.size.x, vertical);
    let sample = clamp(along, 0.0, 1.0) * 239.0;
    let segment = min(floor(sample), 238.0);
    let fraction = sample - segment;
    let y0 = sample_y(segment);
    let y1 = sample_y(segment + 1.0);
    let line_y = mix(y0, y1, fraction);
    let dx = max(along_size / 239.0, 0.001);
    let slope = (y1 - y0) * across_size / dx;
    let distance = abs(across - line_y) * across_size / sqrt(1.0 + slope * slope);
    let coverage = 1.0 - smoothstep(0.65, 1.65, distance);
    let color = mix(start_color, end_color, along);
    return vec4<f32>(
        srgb_channel_to_linear(color.r),
        srgb_channel_to_linear(color.g),
        srgb_channel_to_linear(color.b),
        color.a * coverage
    );
}
