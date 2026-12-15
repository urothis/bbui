struct UiVertexOutput {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
}

@group(1) @binding(0)
var<uniform> color: vec4<f32>;

@fragment
fn fragment(_input: UiVertexOutput) -> @location(0) vec4<f32> {
    return color;
}
