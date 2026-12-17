import bevy_pbr::render::{
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> topo_scan_params: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101)
var<uniform> topo_scan_color: vec4<f32>;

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
    if topo_scan_params.w > 0.5 {
        // Camera-space Y gives a horizontal band that travels top to bottom
        // across the visible terrain. Only this terrain material is shaded.
        let scan_y = view.viewport.y + (0.12 + topo_scan_params.x * 0.78) * view.viewport.w;
        let distance = abs(in.position.y - scan_y);
        let width = topo_scan_params.z * view.viewport.w;
        let core = exp(-pow(distance / max(width * 0.16, 0.008), 2.0));
        let halo = exp(-pow(distance / width, 2.0));
        let energy = (core * 0.88 + halo * 0.26) * topo_scan_params.y;
        out.color = vec4<f32>(out.color.rgb + topo_scan_color.rgb * energy, out.color.a);
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
