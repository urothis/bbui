import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> topo_scan_params: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101)
var<uniform> topo_scan_color: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102)
var<uniform> topo_height_bounds: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103)
var<uniform> topo_contour_color: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104)
var<uniform> topo_carto: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105)
var<uniform> topo_vein_color: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106)
var<uniform> topo_glow_color: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(107)
var<uniform> topo_grain_color: vec4<f32>;

fn carto_hash(point: vec2<f32>) -> f32 {
    let p = fract(point * vec2<f32>(123.34, 456.21));
    let q = p + vec2<f32>(dot(p, p + vec2<f32>(45.32)));
    return fract(q.x * q.y);
}

fn carto_noise(point: vec2<f32>) -> f32 {
    let i = floor(point);
    let f = fract(point);
    let u = f * f * (vec2<f32>(3.0) - 2.0 * f);
    return mix(
        mix(carto_hash(i), carto_hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(carto_hash(i + vec2<f32>(0.0, 1.0)), carto_hash(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y,
    );
}

fn carto_fbm(point: vec2<f32>) -> f32 {
    var p = point;
    var amplitude = 0.5;
    var value = 0.0;
    for (var i = 0; i < 3; i = i + 1) {
        value += amplitude * carto_noise(p);
        p = p * 2.07 + vec2<f32>(13.7, -7.3);
        amplitude *= 0.5;
    }
    return value;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );

    var out: FragmentOutput;
    out.color = pbr_input.material.base_color;
    if topo_height_bounds.w > 0.5 {
        // The source uses three contour tiers. Keep the primary/index lines
        // in the retained contour mesh and draw the fine tier per fragment.
        // Derivatives hold the line width near one pixel at any camera zoom.
        let height_span = max(topo_height_bounds.y - topo_height_bounds.x, 0.1);
        let normalized_height = clamp(
            (in.world_position.y - topo_height_bounds.x) / height_span,
            0.0,
            1.0,
        );
        let micro_band = normalized_height * topo_height_bounds.z * 3.0;
        let pixel_width = max(fwidth(micro_band), 0.0005);
        let distance = abs(fract(micro_band - 0.5) - 0.5) / pixel_width;
        let line = (1.0 - min(distance / 1.02, 1.0))
            * smoothstep(0.0014, 0.009, fwidth(normalized_height));
        let bed = out.color.rgb * 0.18;
        out.color = vec4<f32>(mix(bed, topo_contour_color.rgb, line * 0.68), out.color.a);

        // The source's cartographic filaments follow warped iso-values over
        // the terrain. They are shaded on the retained mesh, never CPU paths.
        let density = clamp((topo_height_bounds.z - 8.0) / 36.0, 0.0, 1.0);
        var artery = 0.0;
        if topo_carto.x > 0.0 {
            let scale = mix(0.85, 2.75, density);
            let field = carto_fbm(in.world_position.xz * scale + vec2<f32>(normalized_height * 1.1, -normalized_height * 0.9));
            let width = max(fwidth(field), 0.002);
            let field2 = carto_fbm(in.world_position.xz * (scale * 2.05) + vec2<f32>(-normalized_height * 0.8 + 4.3, normalized_height * 1.2 - 2.1));
            let width2 = max(fwidth(field2), 0.002);
            let vein1 = 1.0 - smoothstep(0.0, width * 1.55, abs(field - 0.5));
            let vein2 = (1.0 - smoothstep(0.0, width2 * 1.3, abs(field2 - 0.5))) * density * 0.72;
            artery = clamp(vein1 + vein2, 0.0, 1.0) * topo_carto.x;
            out.color = vec4<f32>(mix(out.color.rgb, topo_vein_color.rgb, artery * mix(0.20, 0.78, density)), out.color.a);
        }
        if topo_carto.y > 0.0 {
            let hotspot = clamp((line * 0.38 + artery * 0.50) * (0.20 + density * 0.8), 0.0, 1.0);
            out.color = vec4<f32>(out.color.rgb + topo_glow_color.rgb * hotspot * mix(0.16, 0.46, density) * topo_carto.y, out.color.a);
        }
        if topo_carto.z > 0.0 {
            let grain = (carto_hash(floor(in.position.xy)) - 0.5) * topo_carto.z * 0.05;
            out.color = vec4<f32>(out.color.rgb + topo_grain_color.rgb * grain, out.color.a);
        }
    }
    if topo_scan_params.w > 0.5 {
        // Descend through actual terrain elevations: peaks first, valleys last.
        let height_span = max(topo_height_bounds.y - topo_height_bounds.x, 0.1);
        let scan_y = mix(topo_height_bounds.y, topo_height_bounds.x, topo_scan_params.x);
        let distance = abs(in.world_position.y - scan_y);
        let width = topo_scan_params.z * height_span;
        let core = exp(-pow(distance / max(width * 0.16, 0.008), 2.0));
        let halo = exp(-pow(distance / width, 2.0));
        let energy = (core * 0.88 + halo * 0.26) * topo_scan_params.y;
        out.color = vec4<f32>(out.color.rgb + topo_scan_color.rgb * energy, out.color.a);
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
