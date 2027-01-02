struct UiVertexOutput {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
}
@group(1) @binding(0) var<uniform> data: vec4<f32>;
@group(1) @binding(1) var<uniform> peaks: array<vec4<f32>,10>;

@fragment
fn fragment(input:UiVertexOutput)->@location(0) vec4<f32> {
    let uv = input.uv;
    let mint = select(vec3<f32>(0.18,1.,0.53),vec3<f32>(0.,0.16,0.09),data.w>0.);
    let i = u32(clamp(floor(uv.x*40.),0.,39.));
    let level = peaks[i/4u][i%4u]*(1.+0.24*sin(f32(i)*4.));
    let x = (f32(i)+0.5)/40.;
    let pulse = exp(-abs(x-data.x)*18.)*data.z;
    let h = clamp(level*data.y*input.size.y*(0.44+0.16*pulse),1.1,input.size.y*0.49);
    let p = abs((uv-vec2<f32>(x,0.5))*input.size);
    let d = length(vec2<f32>(p.x,max(0.,p.y-h+1.2)))-1.2;
    let alpha = 1.-smoothstep(-0.7,0.7,d);
    let strength = select(1.,0.45+0.55*pulse,data.z>0. && x>data.x);
    return vec4<f32>(mint,strength*max(alpha,0.002*exp(-max(d,0.)*0.7)));
}
