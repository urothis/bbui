import bevy_render::globals::Globals;
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var mask_texture: texture_2d<f32>;
@group(1) @binding(1) var mask_sampler: sampler;
@group(1) @binding(2) var<uniform> color_0: vec4<f32>;
@group(1) @binding(3) var<uniform> color_1: vec4<f32>;
@group(1) @binding(4) var<uniform> color_2: vec4<f32>;
@group(1) @binding(5) var<uniform> color_3: vec4<f32>;
// outline width, glow radius, glow strength, cycle seconds.
@group(1) @binding(6) var<uniform> parameters: vec4<f32>;
// fill enabled, logical-to-physical scale, glyph left UV, glyph width UV.
@group(1) @binding(7) var<uniform> flags: vec4<f32>;

fn srgb_channel_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        return value / 12.92;
    }
    return pow((value + 0.055) / 1.055, 2.4);
}

fn palette_color(position: f32) -> vec4<f32> {
    let x = fract(position) * 4.0;
    if x < 1.0 {
        return mix(color_0, color_1, x);
    }
    if x < 2.0 {
        return mix(color_1, color_2, x - 1.0);
    }
    if x < 3.0 {
        return mix(color_2, color_3, x - 2.0);
    }
    return mix(color_3, color_0, x - 3.0);
}

@fragment
fn fragment(input: UiVertexOutput) -> @location(0) vec4<f32> {
    let sample = textureSample(mask_texture, mask_sampler, input.uv);
    let coverage = sample.r;
    let distance = (sample.g * 2.0 - 1.0) * 64.0 / max(flags.y, 0.01);
    let outside = max(distance, 0.0);
    var outline = 0.0;
    if parameters.x > 0.0 {
        let texel = vec2<f32>(parameters.x * flags.y) / vec2<f32>(textureDimensions(mask_texture));
        let diagonal = 0.70710678;
        var expanded = coverage;
        expanded = max(expanded, textureSample(mask_texture, mask_sampler, input.uv + vec2<f32>(texel.x, 0.0)).r);
        expanded = max(expanded, textureSample(mask_texture, mask_sampler, input.uv - vec2<f32>(texel.x, 0.0)).r);
        expanded = max(expanded, textureSample(mask_texture, mask_sampler, input.uv + vec2<f32>(0.0, texel.y)).r);
        expanded = max(expanded, textureSample(mask_texture, mask_sampler, input.uv - vec2<f32>(0.0, texel.y)).r);
        expanded = max(expanded, textureSample(mask_texture, mask_sampler, input.uv + diagonal * texel).r);
        expanded = max(expanded, textureSample(mask_texture, mask_sampler, input.uv - diagonal * texel).r);
        expanded = max(expanded, textureSample(mask_texture, mask_sampler, input.uv + vec2<f32>(diagonal * texel.x, -diagonal * texel.y)).r);
        expanded = max(expanded, textureSample(mask_texture, mask_sampler, input.uv + vec2<f32>(-diagonal * texel.x, diagonal * texel.y)).r);
        // Keep the ring outside the original glyph coverage. Otherwise the
        // neighborhood maximum amplifies tiny antialiased holes inside stems.
        outline = max(expanded - coverage, 0.0)
            * (1.0 - smoothstep(0.1, 0.9, coverage));
    }
    let glow = exp(-2.0 * pow(outside / max(parameters.y, 0.01), 2.0))
        * parameters.z * select(0.0, 1.0, parameters.y > 0.0);
    let fill = coverage * flags.x;
    let alpha = max(fill, max(outline, glow));
    let phase = select(0.0, globals.time / max(parameters.w, 0.001), parameters.w > 0.0);
    let horizontal = (input.uv.x - flags.z) / max(flags.w, 0.001);
    let color = palette_color(horizontal + phase);
    return vec4<f32>(
        srgb_channel_to_linear(color.r),
        srgb_channel_to_linear(color.g),
        srgb_channel_to_linear(color.b),
        color.a * alpha
    );
}
