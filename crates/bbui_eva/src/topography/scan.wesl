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
