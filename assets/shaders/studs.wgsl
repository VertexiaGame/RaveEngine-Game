#import bevy_pbr::{
    mesh_functions,
    pbr_types,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
    mesh_view_bindings::view,
}

#ifdef PREPASS_PIPELINE
#import bevy_pbr::{
    prepass_io::{VertexOutput, FragmentOutput},
    pbr_deferred_functions::deferred_output,
}
#else
#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
}
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(20) var<uniform> stud_style: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var stud_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var stud_texture_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var stud_ambient_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var stud_ambient_texture_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var stud_height_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var stud_height_texture_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var inlet_ambient_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var inlet_ambient_texture_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var inlet_height_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(109) var inlet_height_texture_sampler: sampler;

struct StudPlaneSample {
    uv: vec2<f32>,
    height: f32,
}

fn stud_height_at(uv: vec2<f32>, use_inlet: bool, height_lod: f32) -> f32 {
    if (use_inlet) {
        return textureSampleLevel(inlet_height_texture, inlet_height_texture_sampler, uv, height_lod).r;
    }
    return textureSampleLevel(stud_height_texture, stud_height_texture_sampler, uv, height_lod).r;
}

fn stud_plane_uv(
    uv0: vec2<f32>,
    parallax_dir: vec2<f32>,
    use_inlet: bool,
    fade: f32,
    detail: f32,
    height_lod: f32,
    num_layers: u32,
    layer_height: f32,
) -> StudPlaneSample {
    let dir_len = max(length(parallax_dir), 0.0001);
    let parallax_vec = (parallax_dir / dir_len) * min(dir_len * 0.12, 0.12) * detail;

    var current_uv = uv0;
    var current_height = 0.0;
    if (fade > 0.25) {
        current_uv = uv0 + parallax_vec;
        current_height = stud_height_at(current_uv, use_inlet, height_lod);
        var current_layer = 0.0;
        for (var i = 0u; i < num_layers; i++) {
            if (current_height >= 1.0 - current_layer) {
                break;
            }
            current_uv -= parallax_vec / f32(num_layers);
            current_height = stud_height_at(current_uv, use_inlet, height_lod);
            current_layer += layer_height;
        }
    } else {
        current_uv = uv0;
        current_height = stud_height_at(uv0, use_inlet, height_lod);
    }
    return StudPlaneSample(current_uv, current_height);
}

fn apply_stud_detail(
    in: VertexOutput,
    input: pbr_types::PbrInput,
    dist: f32,
    fade: f32,
) -> pbr_types::PbrInput {
    var pbr_input = input;
    if (stud_style.x == 1.0) {
#ifdef VERTEX_UVS_B
#ifdef VERTEX_TANGENTS
        let normal = normalize(in.world_normal);
        let tangent = normalize(in.world_tangent.xyz);
        let bitangent = in.world_tangent.w * cross(normal, tangent);
        let view_dir = normalize(view.world_position.xyz - in.world_position.xyz);
        let parallax_dir = vec2<f32>(dot(view_dir, tangent), dot(view_dir, bitangent))
            / max(dot(view_dir, normal), 0.1);
        let detail = fade * fade;
        let num_layers = max(2u, u32(6.0 * detail + 0.5));
        let height_lod = log2(max((dist / 0.28) * 0.05, 0.00001));
        let stud = stud_plane_uv(
            in.uv_b, parallax_dir, false, fade, detail, height_lod, num_layers, 1.0 / f32(num_layers)
        );
        let raw_normal = textureSample(stud_texture, stud_texture_sampler, stud.uv).rgb * 2.0 - 1.0;
        let slope = tangent * raw_normal.x + bitangent * raw_normal.y;
        pbr_input.N = normalize(pbr_input.N + slope * (0.55 * fade));
        let ambient = textureSample(stud_ambient_texture, stud_ambient_texture_sampler, stud.uv).g;
        let mask = smoothstep(0.12, 0.45, stud.height) * fade;
        pbr_input.material.base_color = vec4<f32>(
            pbr_input.material.base_color.rgb * mix(1.0, ambient, mask * 0.35),
            pbr_input.material.base_color.a
        );
#endif
#endif
        return pbr_input;
    }

    let model = mesh_functions::get_world_from_local(in.instance_index);

    let scale = vec3<f32>(
        length(model[0].xyz),
        length(model[1].xyz),
        length(model[2].xyz)
    );

    let r0 = model[0].xyz / scale.x;
    let r1 = model[1].xyz / scale.y;
    let r2 = model[2].xyz / scale.z;

    let rot_t = transpose(mat3x3<f32>(r0, r1, r2));
    let local_normal = rot_t * in.world_normal;
    let triplanar = stud_style.x > 1.5;
    if (!(triplanar || local_normal.y > 0.85 || local_normal.y < -0.85)) {
        return pbr_input;
    }

    let translation = model[3].xyz;

    let world_size_coord = rot_t * (in.world_position.xyz - translation);

    let stud_count = scale.xz * vec2<f32>(4.0, 2.0);
    let uv = world_size_coord.xz / 0.28 + stud_count * 0.5;

    let detail = fade * fade;

    let height_lod = log2(max((dist / 0.28) * 0.05, 0.00001));

    let view_dir = normalize(view.world_position.xyz - in.world_position.xyz);
    let local_view = rot_t * view_dir;

    let num_layers = max(2u, u32(6.0 * detail + 0.5));
    let layer_height = 1.0 / f32(num_layers);

    if (triplanar) {
        var plane_weights = abs(local_normal);
        plane_weights = plane_weights * plane_weights;
        plane_weights = plane_weights * plane_weights;
        plane_weights = plane_weights / max(plane_weights.x + plane_weights.y + plane_weights.z, 0.0001);

        let y_inlet = local_normal.y < 0.0;
        let x_inlet = stud_style.x > 1.5 && local_normal.x < 0.0;

        let y_plane = stud_plane_uv(
            vec2<f32>(world_size_coord.x, world_size_coord.z) / 0.28 + vec2<f32>(0.5, 0.5),
            vec2<f32>(local_view.x, local_view.z) / max(abs(local_view.y), 0.1),
            y_inlet,
            fade,
            detail,
            height_lod,
            num_layers,
            layer_height
        );
        let x_plane = stud_plane_uv(
            vec2<f32>(world_size_coord.z, world_size_coord.y) / 0.28 + vec2<f32>(0.5, 0.5),
            vec2<f32>(local_view.z, local_view.y) / max(abs(local_view.x), 0.1),
            x_inlet,
            fade,
            detail,
            height_lod,
            num_layers,
            layer_height
        );
        let z_plane = stud_plane_uv(
            vec2<f32>(world_size_coord.x, world_size_coord.y) / 0.28 + vec2<f32>(0.5, 0.5),
            vec2<f32>(local_view.x, local_view.y) / max(abs(local_view.z), 0.1),
            false,
            fade,
            detail,
            height_lod,
            num_layers,
            layer_height
        );

        let y_sample = textureSample(stud_texture, stud_texture_sampler, y_plane.uv);
        let z_sample = textureSample(stud_texture, stud_texture_sampler, z_plane.uv);

        let raw_y = y_sample.rgb * 2.0 - 1.0;
        let ts_y = vec3<f32>(raw_y.x * 0.55, raw_y.y * 0.55, raw_y.z);
        let n_y = normalize(r0 * ts_y.x + r2 * ts_y.y + r1 * ts_y.z);
        let raw_z = z_sample.rgb * 2.0 - 1.0;
        let ts_z = vec3<f32>(raw_z.x * 0.55, raw_z.y * 0.55, raw_z.z);
        let n_z = normalize(r0 * ts_z.x + r1 * ts_z.y + r2 * ts_z.z);

        var n_y_final = in.world_normal;
        if (!y_inlet) {
            n_y_final = normalize(mix(in.world_normal, n_y, fade));
        }
        var n_x_final = in.world_normal;
        var x_mult = 1.0;
        if (!x_inlet) {
            let raw_x = textureSample(stud_texture, stud_texture_sampler, x_plane.uv).rgb * 2.0 - 1.0;
            let ts_x = vec3<f32>(raw_x.x * 0.55, raw_x.y * 0.55, raw_x.z);
            let n_x = normalize(r2 * ts_x.x + r1 * ts_x.y + r0 * ts_x.z);
            n_x_final = normalize(mix(in.world_normal, n_x, fade));
            let x_mask = smoothstep(0.12, 0.45, x_plane.height) * fade;
            let x_ambient = textureSample(stud_ambient_texture, stud_ambient_texture_sampler, x_plane.uv).g;
            x_mult = mix(1.0, x_ambient, x_mask * 0.35);
        } else {
            let x_mask = (1.0 - smoothstep(0.55, 0.9, x_plane.height)) * fade;
            let x_ambient = textureSample(inlet_ambient_texture, inlet_ambient_texture_sampler, x_plane.uv).g;
            x_mult = mix(1.0, x_ambient, x_mask * 0.85);
        }
        let n_z_final = normalize(mix(in.world_normal, n_z, fade));

        pbr_input.N = normalize(n_y_final * plane_weights.y + n_x_final * plane_weights.x + n_z_final * plane_weights.z);

        let y_mask = select(smoothstep(0.12, 0.45, y_plane.height), 1.0 - smoothstep(0.55, 0.9, y_plane.height), y_inlet) * fade;
        let z_mask = smoothstep(0.12, 0.45, z_plane.height) * fade;

        var y_ambient = 1.0;
        if (y_inlet) {
            y_ambient = textureSample(inlet_ambient_texture, inlet_ambient_texture_sampler, y_plane.uv).g;
        } else {
            y_ambient = textureSample(stud_ambient_texture, stud_ambient_texture_sampler, y_plane.uv).g;
        }
        let z_ambient = textureSample(stud_ambient_texture, stud_ambient_texture_sampler, z_plane.uv).g;

        let y_mult = mix(1.0, y_ambient, y_mask * select(0.35, 0.85, y_inlet));
        let z_mult = mix(1.0, z_ambient, z_mask * 0.35);

        let ambient_mult = plane_weights.y * y_mult + plane_weights.x * x_mult + plane_weights.z * z_mult;
        let blended_rgb = clamp(pbr_input.material.base_color.rgb * ambient_mult, vec3<f32>(0.0), vec3<f32>(1.0));
        pbr_input.material.base_color = vec4<f32>(
            blended_rgb,
            pbr_input.material.base_color.a
        );
    } else if (local_normal.y > 0.85) {
        let parallax_dir = local_view.xz / max(local_view.y, 0.1);
        let parallax_vec = normalize(parallax_dir) * min(length(parallax_dir) * 0.12, 0.12) * detail;

        var current_uv = uv;
        var current_height = 0.0;
        if (fade > 0.25) {
            current_uv = uv + parallax_vec;
            current_height = textureSampleLevel(stud_height_texture, stud_height_texture_sampler, current_uv, height_lod).r;
            var current_layer = 0.0;
            for (var i = 0u; i < num_layers; i++) {
                if (current_height >= 1.0 - current_layer) {
                    break;
                }
                current_uv -= parallax_vec / f32(num_layers);
                current_height = textureSampleLevel(stud_height_texture, stud_height_texture_sampler, current_uv, height_lod).r;
                current_layer += layer_height;
            }
        } else {
            current_uv = uv;
            current_height = textureSampleLevel(stud_height_texture, stud_height_texture_sampler, uv, height_lod).r;
        }

        let parallax_stud_sample = textureSample(stud_texture, stud_texture_sampler, current_uv);
        let ambient_sample = textureSample(stud_ambient_texture, stud_ambient_texture_sampler, current_uv);

        let raw_normal_ts = parallax_stud_sample.rgb * 2.0 - 1.0;
        let normal_ts = vec3<f32>(raw_normal_ts.x * 0.55, raw_normal_ts.y * 0.55, raw_normal_ts.z);
        let stud_n = normalize(r0 * normal_ts.x + r2 * normal_ts.y + r1 * normal_ts.z);
        pbr_input.N = normalize(mix(in.world_normal, stud_n, fade));

        let stud_mask = smoothstep(0.12, 0.45, current_height) * fade;
        let ambient_luma = ambient_sample.g;
        let ambient_mult = mix(1.0, ambient_luma, stud_mask * 0.35);
        let blended_rgb = clamp(pbr_input.material.base_color.rgb * ambient_mult, vec3<f32>(0.0), vec3<f32>(1.0));
        pbr_input.material.base_color = vec4<f32>(
            blended_rgb,
            pbr_input.material.base_color.a
        );
    } else if (local_normal.y < -0.85) {
        let inlet_dir = local_view.xz / max(abs(local_view.y), 0.1);
        let inlet_vec = normalize(inlet_dir) * min(length(inlet_dir) * 0.12, 0.12) * detail;

        var inlet_uv = uv;
        var inlet_height = 0.0;
        if (fade > 0.25) {
            inlet_height = textureSampleLevel(inlet_height_texture, inlet_height_texture_sampler, inlet_uv, height_lod).r;
            var inlet_layer = 0.0;
            for (var i = 0u; i < num_layers; i++) {
                if (inlet_height >= 1.0 - inlet_layer) {
                    break;
                }
                inlet_uv -= inlet_vec / f32(num_layers);
                inlet_height = textureSampleLevel(inlet_height_texture, inlet_height_texture_sampler, inlet_uv, height_lod).r;
                inlet_layer += layer_height;
            }
        } else {
            inlet_height = textureSampleLevel(inlet_height_texture, inlet_height_texture_sampler, uv, height_lod).r;
            inlet_uv = uv;
        }

        let inlet_ambient_sample = textureSample(inlet_ambient_texture, inlet_ambient_texture_sampler, inlet_uv);
        let inlet_mask = (1.0 - smoothstep(0.55, 0.9, inlet_height)) * fade;
        let inlet_mult = mix(1.0, inlet_ambient_sample.g, inlet_mask * 0.85);
        let blended_rgb = clamp(pbr_input.material.base_color.rgb * inlet_mult, vec3<f32>(0.0), vec3<f32>(1.0));
        pbr_input.material.base_color = vec4<f32>(
            blended_rgb,
            pbr_input.material.base_color.a
        );
    }

    return pbr_input;
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);

    let dist = distance(in.world_position.xyz, view.world_position);
    let fade = clamp((16.0 - dist) / 12.0, 0.0, 1.0);
    if (fade > 0.0005) {
        pbr_input = apply_stud_detail(in, pbr_input, dist, fade);
    }

    #ifdef PREPASS_PIPELINE
        return deferred_output(in, pbr_input);
    #else
        var out: FragmentOutput;
        if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
            out.color = apply_pbr_lighting(pbr_input);
        } else {
            out.color = pbr_input.material.base_color;
        }

        out.color = main_pass_post_lighting_processing(pbr_input, out.color);
        return out;
    #endif
}
