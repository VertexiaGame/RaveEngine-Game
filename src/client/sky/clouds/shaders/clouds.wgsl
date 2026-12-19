#import bevy_pbr::{
    mesh_view_bindings::view,
    utils::coords_to_viewport_uv,
}

#import bevy_sprite::mesh2d_vertex_output::VertexOutput

@group(3) @binding(100) var clouds_render_texture: texture_2d<f32>;
@group(3) @binding(101) var clouds_render_sampler: sampler;

@group(3) @binding(106) var sky_texture: texture_2d<f32>;
@group(3) @binding(107) var sky_sampler: sampler;

fn catmull_rom_weights(t: f32) -> vec4f {
    let t2 = t * t;
    let t3 = t2 * t;
    return vec4f(
        -0.5 * t3 + t2 - 0.5 * t,
        1.5 * t3 - 2.5 * t2 + 1.0,
        -1.5 * t3 + 2.0 * t2 + 0.5 * t,
        0.5 * t3 - 0.5 * t2
    );
}

fn upsample_clouds(uv: vec2f) -> vec4f {
    let dimensions = vec2f(textureDimensions(clouds_render_texture));
    if all(dimensions == view.viewport.zw) {
        return textureSampleLevel(clouds_render_texture, clouds_render_sampler, uv, 0.0);
    }

    let grid = uv * dimensions - 0.5;
    let base = floor(grid);
    let offset = fract(grid);
    let wx = catmull_rom_weights(offset.x);
    let wy = catmull_rom_weights(offset.y);
    // The two positive weights on each axis share one hardware bilinear sample.
    let center_weight = vec2f(wx.y + wx.z, wy.y + wy.z);
    let center = base + 0.5 + vec2f(wx.z, wy.z) / center_weight;
    let x = vec3f(base.x - 0.5, center.x, base.x + 2.5) / dimensions.x;
    let y = vec3f(base.y - 0.5, center.y, base.y + 2.5) / dimensions.y;
    let x_weight = vec3f(wx.x, center_weight.x, wx.w);
    let y_weight = vec3f(wy.x, center_weight.y, wy.w);
    var result = vec4f(0.0);
    for (var row = 0u; row < 3u; row++) {
        for (var column = 0u; column < 3u; column++) {
            let sample_uv = vec2f(x[column], y[row]);
            let sample = textureSampleLevel(clouds_render_texture, clouds_render_sampler, sample_uv, 0.0);
            result += sample * x_weight[column] * y_weight[row];
        }
    }
    return result;
}

// Average the nine interleaved ray depths with four bilinear reads.
// At fractional positions the outer texels contribute 1-f and f.
fn resolve_clouds(uv: vec2f, filter_weight: f32) -> vec4f {
    if filter_weight <= 0.0 {
        return upsample_clouds(uv);
    }
    let size = vec2f(textureDimensions(clouds_render_texture));
    let grid = uv * size - 0.5;
    let center = floor(grid) + 0.5;
    let f = fract(grid);
    let lo = (center - 1.0 + 1.0 / (2.0 - f)) / size;
    let hi = (center + 1.0 + f / (1.0 + f)) / size;
    let w = (1.0 + f) / 3.0;
    let top = mix(
        textureSampleLevel(clouds_render_texture, clouds_render_sampler, lo, 0.0),
        textureSampleLevel(clouds_render_texture, clouds_render_sampler, vec2f(hi.x, lo.y), 0.0), w.x);
    let bottom = mix(
        textureSampleLevel(clouds_render_texture, clouds_render_sampler, vec2f(lo.x, hi.y), 0.0),
        textureSampleLevel(clouds_render_texture, clouds_render_sampler, hi, 0.0), w.x);
    let filtered = mix(top, bottom, w.y);
    if filter_weight >= 1.0 {
        return filtered;
    }
    return mix(upsample_clouds(uv), filtered, filter_weight);
}

fn hash12(p: vec2f) -> f32 {
    var p3 = fract(vec3f(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let viewport_uv = coords_to_viewport_uv(mesh.position.xy, view.viewport);
    let sky = textureSampleLevel(sky_texture, sky_sampler, viewport_uv, 0.0);
    let clouds = resolve_clouds(viewport_uv, sky.a);
    let sky_dither = (hash12(mesh.position.xy) - 0.5) * (1.0 / 255.0);
    let rgb = max(clouds.rgb + (sky.rgb + sky_dither) * clamp(clouds.a, 0.0, 1.0), vec3f(0.0));

    return vec4(rgb, 1.0);
}
