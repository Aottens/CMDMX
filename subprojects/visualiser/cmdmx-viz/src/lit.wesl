import bevy_pbr::render::{
    clustered_forward as clustering,
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings as view_bindings,
    mesh_view_types,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions,
    pbr_lighting as lighting,
    pbr_types::PbrInput,
};

// VIS-106: the stage's own surfaces lose the light of a lamp that the tubes of trusses and pipes keep away
// from them: StandardMaterial's fragment, less what `hidden` finds. The buffer's rows are `cuts.rs`'s.
struct Cuts { data: array<vec4<f32>> }
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage, read> cuts: Cuts;
// Rust `CUT_BEAMS` (`shadow.rs`): the tubes' rows start after the beams'.
const CUT_BEAMS: u32 = 1024u;

// Rust `Shadow::shade`'s soft edge.
fn cut_edge(x: f32, soft: f32) -> f32 {
    return smoothstep(0.0, 1.0, x / (2.0 * soft) + 0.5);
}

// The share of beam `id`'s (1-based) light the tubes let through to `p`: Rust `cut_floor`.
fn cut_at(id: u32, p: vec3<f32>) -> f32 {
    let head = cuts.data[2u * (id - 1u)];
    let what = cuts.data[2u * (id - 1u) + 1u];
    let v = p - head.xyz;
    let first = 2u * CUT_BEAMS + 4u * u32(what.x);
    var out = 1.0;
    for (var i = 0u; i < u32(what.z); i++) {
        let a = cuts.data[first + 4u * i];
        let b = cuts.data[first + 4u * i + 1u];
        // Rust `Shadow::shade`, its `full` in the weight; `head.w` is half the lens.
        let k = dot(v, b.xyz);
        if k <= 1.0 { continue; }
        let soft = max(head.w * (k - 1.0), 1.0e-4);
        let d = dot(v, a.xyz);
        let h = a.w * k;
        // Beside the tube's shadow or past its ends the shade is 0.
        if abs(d) >= h + soft { continue; }
        let c = cuts.data[first + 4u * i + 2u];
        let e = dot(v, c.xyz) - k * b.w;
        if e <= -soft || e >= k * c.w + soft { continue; }
        let weight = cuts.data[first + 4u * i + 3u].y;
        let shade = (cut_edge(d + h, soft) - cut_edge(d - h, soft)) * (cut_edge(e, soft) - cut_edge(e - k * c.w, soft));
        out *= 1.0 - weight * shade;
    }
    return out;
}

// The spot lights' light at this point that the tubes hide.
fn hidden(in: PbrInput) -> vec3<f32> {
    let m = in.material;
    let NdotV = max(dot(in.N, in.V), 0.0001);
    var li: lighting::LightingInput;
    li.layers[0].NdotV = NdotV;
    li.layers[0].N = in.N;
    li.layers[0].R = reflect(-in.V, in.N);
    li.layers[0].perceptual_roughness = m.perceptual_roughness;
    li.layers[0].roughness = lighting::perceptualRoughnessToRoughness(m.perceptual_roughness);
    li.P = in.world_position.xyz;
    li.V = in.V;
    li.diffuse_color = pbr_functions::calculate_diffuse_color(m.base_color.rgb, m.metallic, 0.0, 0.0);
    li.metallic = m.metallic;
    li.F0_dielectric = pbr_functions::calculate_F0_dielectric(m.reflectance);
    li.F0_metallic = m.base_color.rgb;
    li.F_ab = lighting::F_AB(m.perceptual_roughness, NdotV);
    let view_z = dot(vec4<f32>(
        view_bindings::view.view_from_world[0].z,
        view_bindings::view.view_from_world[1].z,
        view_bindings::view.view_from_world[2].z,
        view_bindings::view.view_from_world[3].z
    ), in.world_position);
    let cluster = clustering::view_fragment_cluster_index(in.frag_coord.xy, view_z, in.is_orthographic);
    let ranges = clustering::unpack_clusterable_object_index_ranges(cluster);
    var sum = vec3<f32>(0.0);
    for (var i = ranges.first_spot_light_index_offset; i < ranges.first_rect_light_index_offset; i++) {
        let light_id = clustering::get_clusterable_object_id(i);
        let light = &view_bindings::clustered_lights.data[light_id];
        let id = u32((*light).shadow_depth_bias + 0.5);
        if id == 0u { continue; }
        // Outside the light's cone there is nothing to hide.
        let to = in.world_position.xyz - (*light).position_radius.xyz;
        var dir = vec3<f32>((*light).light_custom_data.x, 0.0, (*light).light_custom_data.y);
        dir.y = sqrt(max(0.0, 1.0 - dir.x * dir.x - dir.z * dir.z));
        if ((*light).flags & mesh_view_types::POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u { dir.y = -dir.y; }
        if dot(dir, normalize(to)) * (*light).light_custom_data.z + (*light).light_custom_data.w <= 0.0 { continue; }
        // FIX-123: a surface turned away from the lamp gets none of its light, so none to hide.
        if dot(in.N, to) >= 0.0 { continue; }
        let dark = 1.0 - cut_at(id, in.world_position.xyz);
        if dark > 0.001 {
            sum += dark * lighting::spot_light(light_id, &li, true);
        }
    }
    return sum * view_bindings::view.exposure;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let p = pbr_input_from_standard_material(in, is_front);
    var out: FragmentOutput;
    out.color = pbr_functions::apply_pbr_lighting(p);
    out.color = vec4<f32>(max(out.color.rgb - hidden(p), vec3<f32>(0.0)), out.color.a);
    out.color = pbr_functions::main_pass_post_lighting_processing(p, out.color);
    return out;
}
