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
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var stud_detail: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var stud_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var inlet_detail: texture_2d<f32>;

struct StudDetail {
    slope: vec3<f32>,
    shade: f32,
}

fn surface_height(uv: vec2<f32>, mip: f32, inlet: bool) -> f32 {
    if (inlet) {
        return textureSampleLevel(inlet_detail, stud_sampler, uv, mip).g;
    }
    return textureSampleLevel(stud_detail, stud_sampler, uv, mip).b;
}

fn parallax_uv(uv: vec2<f32>, shift: vec2<f32>, mip: f32, inlet: bool) -> vec2<f32> {
    // Raised studs start above the brick face. Recessed inlets start at the face.
    let front = uv + select(shift, vec2<f32>(0.0), inlet);
    let step = shift / 3.0;
    var previous_gap = 1.0 - surface_height(front, mip, inlet);
    if (previous_gap <= 0.0) {
        return front;
    }

    // Interpolate at the first intersection to avoid visible jumps between layers.
    for (var layer = 1u; layer <= 3u; layer += 1u) {
        let current = front - f32(layer) * step;
        let gap = (1.0 - f32(layer) / 3.0) - surface_height(current, mip, inlet);
        if (gap <= 0.0) {
            return current + step * (-gap / (previous_gap - gap));
        }
        previous_gap = gap;
    }
    return front - shift;
}

fn sample_stud_plane(
    uv: vec2<f32>,
    dx: vec2<f32>,
    dy: vec2<f32>,
    inlet: bool,
    fade: f32,
    tangent: vec3<f32>,
    bitangent: vec3<f32>,
    normal: vec3<f32>,
    to_eye: vec3<f32>,
) -> StudDetail {
    // At grazing angles a stud can cover less than a few pixels even nearby.
    let footprint = max(dot(dx, dx), dot(dy, dy));
    let strength = fade * (1.0 - smoothstep(0.04, 0.25, footprint));
    if (strength <= 0.0005) {
        return StudDetail(vec3<f32>(0.0), 0.0);
    }

    let projected_eye = vec2<f32>(dot(to_eye, tangent), dot(to_eye, bitangent));
    let angle = max(max(abs(dot(to_eye, normal)), length(projected_eye)), 0.0001);
    let shift = projected_eye * ((0.12 * strength * strength) / angle);
    var sample_uv = uv;
    // Spend height samples only when the projected displacement can affect a pixel.
    if (dot(shift, shift) > max(0.000025, 0.0625 * footprint)) {
        // Use a single filtered mip for the search. Detail uses the full gradients.
        let texels = f32(textureDimensions(stud_detail).x);
        let mip = log2(max(1.0, 0.5 * texels * sqrt(footprint)));
        sample_uv = parallax_uv(uv, shift, mip, inlet);
    }

    if (inlet) {
        let shade = textureSampleGrad(inlet_detail, stud_sampler, sample_uv, dx, dy).r;
        return StudDetail(vec3<f32>(0.0), (shade - 1.0) * strength);
    }

    // RG stores the normal slopes, B the original height, and A the ambient shading.
    let sample = textureSampleGrad(stud_detail, stud_sampler, sample_uv, dx, dy);
    let slope = sample.rg * 2.0 - 1.0;
    return StudDetail(
        (tangent * slope.x + bitangent * slope.y) * (0.55 * strength),
        (sample.a - 1.0) * strength
    );
}

fn apply_stud_detail(
    in: VertexOutput,
    dx_world: vec3<f32>,
    dy_world: vec3<f32>,
    dx_uv_b: vec2<f32>,
    dy_uv_b: vec2<f32>,
    to_eye: vec3<f32>,
    input: pbr_types::PbrInput,
    fade: f32,
) -> pbr_types::PbrInput {
    var pbr_input = input;
    var detail = StudDetail(vec3<f32>(0.0), 0.0);

    if (stud_style.x == 1.0) {
#ifdef VERTEX_UVS_B
#ifdef VERTEX_TANGENTS
        let normal = normalize(in.world_normal);
        let tangent = normalize(in.world_tangent.xyz);
        let bitangent = in.world_tangent.w * cross(normal, tangent);
        detail = sample_stud_plane(
            in.uv_b, dx_uv_b, dy_uv_b, false, fade, tangent, bitangent, normal, to_eye
        );
#endif
#endif
    } else {
        let model = mesh_functions::get_world_from_local(in.instance_index);
        let r1 = normalize(model[1].xyz);
        let local_y = dot(r1, in.world_normal);
        let triplanar = stud_style.x > 1.5;
        if (!triplanar && abs(local_y) <= 0.85) {
            return pbr_input;
        }

        let scale_xz = vec2<f32>(length(model[0].xyz), length(model[2].xyz));
        let r0 = model[0].xyz / scale_xz.x;
        let r2 = model[2].xyz / scale_xz.y;
        let world_to_brick = (1.0 / 0.28) * transpose(mat3x3<f32>(r0, r1, r2));
        let coord = world_to_brick * (in.world_position.xyz - model[3].xyz);
        let dx = world_to_brick * dx_world;
        let dy = world_to_brick * dy_world;

        if (triplanar) {
            let local_normal = vec3<f32>(
                dot(r0, in.world_normal), local_y, dot(r2, in.world_normal)
            );
            let squared = local_normal * local_normal;
            // Cut off negligible contributions continuously so axis-aligned pixels sample one plane.
            let weight = max(squared * squared - vec3<f32>(0.015), vec3<f32>(0.0));
            let weights = weight / max(weight.x + weight.y + weight.z, 0.0001);
            let center = vec2<f32>(0.5);
            if (weights.x > 0.0) {
                let x = sample_stud_plane(
                    coord.zy + center, dx.zy, dy.zy, local_normal.x < 0.0, fade, r2, r1, r0, to_eye
                );
                detail = StudDetail(x.slope * weights.x, x.shade * weights.x);
            }
            if (weights.y > 0.0) {
                let y = sample_stud_plane(
                    coord.xz + center, dx.xz, dy.xz, local_y < 0.0, fade, r0, r2, r1, to_eye
                );
                detail.slope += y.slope * weights.y;
                detail.shade += y.shade * weights.y;
            }
            if (weights.z > 0.0) {
                let z = sample_stud_plane(
                    coord.xy + center, dx.xy, dy.xy, false, fade, r0, r1, r2, to_eye
                );
                detail.slope += z.slope * weights.z;
                detail.shade += z.shade * weights.z;
            }
        } else {
            let uv = coord.xz + scale_xz * vec2<f32>(2.0, 1.0);
            detail = sample_stud_plane(uv, dx.xz, dy.xz, local_y < 0.0, fade, r0, r2, r1, to_eye);
        }
    }

    pbr_input.N = normalize(pbr_input.N + detail.slope);
    pbr_input.material.base_color = vec4<f32>(
        pbr_input.material.base_color.rgb * (1.0 + detail.shade),
        pbr_input.material.base_color.a
    );
    return pbr_input;
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);

    // Evaluate gradients before branching on distance, facing, or plane weight.
    let dx_world = dpdx(in.world_position.xyz);
    let dy_world = dpdy(in.world_position.xyz);
    var dx_uv_b = vec2<f32>(0.0);
    var dy_uv_b = vec2<f32>(0.0);
#ifdef VERTEX_UVS_B
#ifdef VERTEX_TANGENTS
    dx_uv_b = dpdx(in.uv_b);
    dy_uv_b = dpdy(in.uv_b);
#endif
#endif
    let to_eye = view.world_position - in.world_position.xyz;
    let dist = length(to_eye);
    let fade = clamp((16.0 - dist) / 12.0, 0.0, 1.0);
    if (fade > 0.0005) {
        pbr_input = apply_stud_detail(
            in, dx_world, dy_world, dx_uv_b, dy_uv_b, to_eye, pbr_input, fade
        );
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
