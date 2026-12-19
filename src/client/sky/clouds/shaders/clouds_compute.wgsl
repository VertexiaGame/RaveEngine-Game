#import bevy_open_world::common

const MAX_DISTANCE = 1.0e9;
const WORLEY_RESOLUTION = 32u;
const ATLAS_WORLD_SCALE = 0.00005 * 810.0 / 1440.0;

struct Config {
    clouds_enabled: u32,
    clouds_base_scale: f32,
    clouds_raymarch_steps_count: u32,
    clouds_bottom_height: f32,
    clouds_top_height: f32,
    clouds_coverage: f32,
    clouds_density: f32,
    clouds_detail_scale: f32,
    clouds_detail_strength: f32,
    clouds_base_edge_softness: f32,
    clouds_bottom_softness: f32,
    clouds_shadow_raymarch_steps_count: u32,
    clouds_shadow_raymarch_step_size: f32,
    clouds_shadow_raymarch_step_multiply: f32,
    clouds_ambient_color_top: vec4f,
    clouds_ambient_color_bottom: vec4f,
    clouds_min_transmittance: f32,
    planet_radius: f32,
    forward_scattering_g: f32,
    backward_scattering_g: f32,
    scattering_lerp: f32,
    sun_dir: vec4f,
    sun_color: vec4f,
    camera_translation: vec3f,
    frame_index: u32,
    reprojection_strength: f32,
    render_resolution: vec2f,
    inverse_camera_view: mat4x4f,
    inverse_camera_projection: mat4x4f,
    wind_displacement: vec3f,
    atlas_seed: f32,
    init_base_y: u32,
    init_rows: u32,
};

@group(0) @binding(0) var<uniform> config: Config;

@group(1) @binding(0) var clouds_render_texture: texture_storage_2d<rgba16float, write>;
@group(1) @binding(1) var clouds_render_previous_texture: texture_2d<f32>;
@group(1) @binding(2) var clouds_atlas_texture: texture_2d<f32>;
@group(1) @binding(3) var clouds_worley_texture: texture_3d<f32>;
@group(1) @binding(4) var sky_texture: texture_storage_2d<rgba16float, write>;
@group(1) @binding(5) var noise_sampler: sampler;
@group(1) @binding(6) var atlas_output: texture_storage_2d<rgba8unorm, write>;
@group(1) @binding(7) var worley_output: texture_storage_3d<rgba8unorm, write>;

struct RaymarchResult {
    dist: f32,
    color: vec4f,
}

fn cloud_map_base(p: vec3f, normalized_height: f32) -> f32 {
    let uv = p.xz * (ATLAS_WORLD_SCALE * config.clouds_base_scale);
    let cloud = textureSampleLevel(clouds_atlas_texture, noise_sampler, uv, 0.0).rb;
    let n = normalized_height * normalized_height * cloud.y + pow(max(1.0 - normalized_height, 0.0), 16.0);
    return clamp(common::remap(cloud.x - n, 0.15, 0.75), 0.0, 1.0);
}

fn cloud_map_detail(position: vec3f, footprint: f32) -> f32 {
    let frequency = 0.0016 * config.clouds_base_scale * config.clouds_detail_scale;
    // Blend unresolved erosion toward its average as the pixel or march interval grows.
    let detail_weight = 1.0 - smoothstep(1.0, 6.0, footprint * abs(frequency));
    let mean_detail = 0.25;
    if detail_weight <= 0.0 {
        return mean_detail;
    }
    let uvw = position * (frequency / f32(WORLEY_RESOLUTION));
    let detail = textureSampleLevel(clouds_worley_texture, noise_sampler, uvw, 0.0).r;
    return mix(mean_detail, detail, detail_weight);
}

fn cloud_gradient(normalized_height: f32) -> f32 {
    return (
        common::linearstep(0.0, 0.1, normalized_height) -
        common::linearstep(0.8, 1.2, normalized_height)
    );
}

fn get_cloud_map_density(pos: vec3f, normalized_height: f32, footprint: f32) -> f32 {
    let noise_position = pos - config.wind_displacement;
    var m = cloud_map_base(noise_position, normalized_height) * cloud_gradient(normalized_height);
    let coverage_start = 1.0 - config.clouds_coverage;
    let coverage_end = coverage_start + config.clouds_base_edge_softness;

    // Detail can only lower density when its strength is nonnegative.
    if m <= coverage_start && config.clouds_detail_strength >= 0.0 {
        return 0.0;
    }

    let detail_strength = (1.0 - smoothstep(0.5, 1.0, m)) * config.clouds_detail_strength;
    if detail_strength != 0.0 {
        m -= cloud_map_detail(noise_position, footprint) * detail_strength;
    }

    m = smoothstep(coverage_start, max(coverage_end, coverage_start + 1.0e-5), m);
    m *= common::linearstep0(max(config.clouds_bottom_softness, 1.0e-5), normalized_height);
    return clamp(m * config.clouds_density * (1.0 + max((noise_position.x - 7000.0) * 0.005, 0.0)), 0.0, 1.0);
}

fn get_normalized_height(pos: vec3f) -> f32 {
    let radius = config.planet_radius;
    let distance_to_center = length(pos + vec3f(0.0, radius, 0.0));
    // Rationalize the subtraction of the planet radius to preserve height precision.
    let altitude = (dot(pos, pos) + 2.0 * radius * pos.y) / (distance_to_center + radius);
    return (altitude - config.clouds_bottom_height) / (config.clouds_top_height - config.clouds_bottom_height);
}

fn volumetric_shadow(origin: vec3f, footprint: f32) -> f32 {
    var ray_step_size = config.clouds_shadow_raymarch_step_size;
    var distance_along_ray = ray_step_size * 0.5;
    var transmittance = 1.0;

    for (var step = 0u; step < config.clouds_shadow_raymarch_steps_count; step++) {
        let pos = origin + config.sun_dir.xyz * distance_along_ray;
        let normalized_height = get_normalized_height(pos);
        if normalized_height > 1.0 || normalized_height < 0.0 {
            break;
        }

        let density = get_cloud_map_density(pos, normalized_height, max(footprint, ray_step_size * 0.125));
        transmittance *= exp(-density * ray_step_size);
        if transmittance < 0.01 {
            break;
        }
        let next_step_size = ray_step_size * config.clouds_shadow_raymarch_step_multiply;
        distance_along_ray += (ray_step_size + next_step_size) * 0.5;
        ray_step_size = next_step_size;
    }
    return transmittance;
}

fn shell_exit_distance(origin: vec3f, direction: vec3f, altitude: f32) -> f32 {
    let radius = config.planet_radius;
    let b = dot(origin, direction) + radius * direction.y;
    let c = (altitude - origin.y) * (2.0 * radius + altitude + origin.y) - dot(origin.xz, origin.xz);
    let discriminant = b * b + c;
    if discriminant <= 0.0 {
        return 0.0;
    }
    let root = sqrt(discriminant);
    if b >= 0.0 {
        return max(0.0, c / (root + b));
    }
    return root - b;
}

fn henyey_greenstein(ray_dot_sun: f32, g: f32) -> f32 {
    let g_squared = g * g;
    let denom_base = max(1.0 + g_squared - 2.0 * g * ray_dot_sun, 0.0001);
    return (1.0 - g_squared) / pow(denom_base, 1.5);
}

fn raymarch(ray_origin: vec3f, ray_dir: vec3f, jitter: f32, pixel_angle: f32) -> RaymarchResult {
    let empty = RaymarchResult(MAX_DISTANCE, vec4f(0.0, 0.0, 0.0, 1.0));
    let steps = config.clouds_raymarch_steps_count;
    if ray_dir.y <= 0.0 || steps == 0u || config.clouds_top_height <= config.clouds_bottom_height
        || config.clouds_density <= 0.0 {
        return empty;
    }

    let start = shell_exit_distance(ray_origin, ray_dir, config.clouds_bottom_height);
    let end = shell_exit_distance(ray_origin, ray_dir, config.clouds_top_height);
    if end <= start {
        return empty;
    }

    let step_distance = (end - start) / f32(steps);
    let ray_dot_sun = dot(ray_dir, config.sun_dir.xyz);
    let scattering = mix(
        henyey_greenstein(ray_dot_sun, config.forward_scattering_g),
        henyey_greenstein(ray_dot_sun, config.backward_scattering_g),
        config.scattering_lerp
    );

    let horizon_cloud_fade = smoothstep(0.0, 0.06, ray_dir.y);
    var distance = start + step_distance * jitter;
    var weighted_distance = 0.0;
    var scattered_light = vec3f(0.0);
    var transmittance = 1.0;

    for (var step = 0u; step < steps; step++) {
        let world_position = ray_origin + distance * ray_dir;
        let height = clamp(get_normalized_height(world_position), 0.0, 1.0);
        let footprint = max(distance * pixel_angle, step_distance * 0.125);
        let density = get_cloud_map_density(world_position, height, footprint) * horizon_cloud_fade;
        if density > 0.0 {
            let delta_transmittance = exp(-density * step_distance);
            let weight = transmittance * (1.0 - delta_transmittance);
            if weight > 0.0 {
                let ambient_light = mix(config.clouds_ambient_color_bottom.rgb, config.clouds_ambient_color_top.rgb, height);
                let shadow = volumetric_shadow(world_position, footprint);
                scattered_light += weight * (ambient_light + config.sun_color.rgb * scattering * shadow);
                weighted_distance += weight * distance;
                transmittance *= delta_transmittance;
            }
        }

        if transmittance <= config.clouds_min_transmittance {
            break;
        }
        distance += step_distance;
    }
    let opacity = 1.0 - transmittance;
    return RaymarchResult(weighted_distance / max(opacity, 1.0e-7), vec4f(scattered_light, transmittance));
}

fn procedural_stars(dir: vec3f) -> f32 {
    let grid = vec3i(floor(dir * 450.0));
    let u = vec3u(u32(grid.x) & 0xffffu, u32(grid.y) & 0xffffu, u32(grid.z) & 0xffffu);
    var n = u.x ^ (u.y * 1597334677u) ^ (u.z * 3812015801u);
    n = (n ^ (n >> 16u)) * 0x7feb352du;
    n = (n ^ (n >> 15u)) * 0x846ca68bu;
    n = n ^ (n >> 16u);
    let h = f32(n) * (1.0 / 4294967295.0);
    if (h > 0.996) {
        let t = (h - 0.996) / 0.004;
        return t * t * t;
    }
    return 0.0;
}

fn get_sky_color(ray_dir: vec3f) -> vec3f {
    let sun_elevation = config.sun_dir.y;

    let w_day = smoothstep(0.02, 0.30, sun_elevation);
    let w_night = 1.0 - smoothstep(-0.15, 0.05, sun_elevation);
    let w_sunset = clamp(1.0 - w_day - w_night, 0.0, 1.0);

    let zenith_day = vec3f(0.10, 0.35, 0.85);
    let zenith_sunset = vec3f(0.08, 0.14, 0.42);
    let zenith_night = vec3f(0.005, 0.012, 0.045);

    let horizon_day = vec3f(0.55, 0.75, 0.95);
    let horizon_sunset = vec3f(1.0, 0.42, 0.12);
    let horizon_night = vec3f(0.015, 0.035, 0.085);

    let zenith_col = w_day * zenith_day + w_sunset * zenith_sunset + w_night * zenith_night;
    let horizon_col = w_day * horizon_day + w_sunset * horizon_sunset + w_night * horizon_night;

    let h = max(ray_dir.y, 0.0);
    let a = 1.0 - exp(-3.2 * h);

    var sky_col = mix(horizon_col, zenith_col, a);

    let sunset_mid_blend = w_sunset * 4.0 * a * (1.0 - a);
    sky_col += sunset_mid_blend * vec3f(0.35, 0.08, 0.22);

    if (ray_dir.y < 0.0) {
        let ground_fade = smoothstep(-0.25, 0.0, ray_dir.y);
        sky_col *= (0.65 + 0.35 * ground_fade);
    }

    let mu_sun = clamp(dot(ray_dir, config.sun_dir.xyz), 0.0, 1.0);
    let sun_glow_factor = smoothstep(-0.10, 0.05, sun_elevation);
    let mu_sun_safe = max(mu_sun, 0.0);
    let sun_glow = config.sun_color.rgb * (
        0.35 * pow(mu_sun_safe, 8.0) +
        0.65 * pow(mu_sun_safe, 64.0) +
        1.50 * pow(mu_sun_safe, 512.0)
    );
    sky_col += sun_glow * sun_glow_factor;

    let moon_dir = -config.sun_dir.xyz;
    let mu_moon = clamp(dot(ray_dir, moon_dir), 0.0, 1.0);
    let mu_moon_safe = max(mu_moon, 0.0);
    let moon_glow = vec3f(0.40, 0.60, 0.90) * (
        0.20 * pow(mu_moon_safe, 12.0) +
        0.80 * pow(mu_moon_safe, 256.0)
    );
    sky_col += moon_glow * w_night;

    if (ray_dir.y > 0.03 && w_night > 0.0) {
        let star_intensity = procedural_stars(ray_dir) * w_night * smoothstep(0.03, 0.20, ray_dir.y);
        sky_col += vec3f(star_intensity * 0.8, star_intensity * 0.85, star_intensity * 1.0);
    }

    return sky_col;
}

fn render_clouds_atlas(uv: vec2f) -> vec4f {
    let seed_shift = vec2f(
        fract(config.atlas_seed * 61.80339887),
        fract(config.atlas_seed * 34.72031)
    );
    let coord = vec3f(fract(uv + seed_shift), 0.5);
    let shape = mix(1.0, common::tilable_perlin_fbm(coord, 7, 4), 0.9)
        * mix(1.0, common::tilable_voronoi(coord, 8, 9.0), 0.7);
    let height = 1.0 - common::tilable_voronoi(coord + 0.5, 6, 9.0);
    return vec4f(shape, 0.0, height, 1.0);
}

fn render_clouds_worley(coord: vec3f) -> vec4f {
    let seed_shift = vec3f(
        fract(config.atlas_seed * 97.131),
        fract(config.atlas_seed * 173.193),
        fract(config.atlas_seed * 271.633)
    );
    let sc = coord + seed_shift;
    let r = common::tilable_voronoi(sc, 16, 3.0);
    let g = common::tilable_voronoi(sc, 4, 8.0);
    let b = common::tilable_voronoi(sc, 4, 16.0);

    let c = max(0.0, 1.0 - (r + g * 0.5 + b * 0.25) / 1.75);

    return vec4f(c);
}

fn get_clouds_color(pixel: vec2u, ray_dir: vec3f, sky_color: vec3f) -> vec4f {
    // Every 3x3 neighborhood covers nine evenly spaced depths in each interval.
    // Rotate the pattern over time so individual rays also cover the interval.
    let reprojection_blend = config.reprojection_strength;
    let stratum = ((pixel.x % 3u + 3u * (pixel.y % 3u)) * 4u) % 9u;
    let phase = f32(config.frame_index % 64u) * 0.61803399;
    let jitter = fract((f32(stratum) + 0.5) / 9.0 + phase);
    let pixel_size = 2.0 * vec2f(config.inverse_camera_projection[0].x, config.inverse_camera_projection[1].y)
        / config.render_resolution;
    let result = raymarch(config.camera_translation, ray_dir, jitter, max(pixel_size.x, pixel_size.y));
    let transmittance = result.color.a;
    let fog_factor = max(0.0, 0.8 - exp(-1.0e-4 * result.dist));
    let col = vec4f(mix(result.color.rgb, sky_color * (1.0 - transmittance), fog_factor), transmittance);

    if reprojection_blend <= 0.0 {
        return col;
    }
    let previous_color = textureLoad(clouds_render_previous_texture, pixel, 0);
    return mix(col, previous_color, reprojection_blend);
}

fn get_ray_direction(frag_coord: vec2f) -> vec3f {
    let rect_relative = frag_coord / config.render_resolution;

    let ndc_xy = (rect_relative * 2.0 - vec2f(1.0, 1.0)) * vec2f(1.0, -1.0);

    let ray_clip = vec4f(ndc_xy.xy, -1.0, 1.0);
    let ray_eye = config.inverse_camera_projection * ray_clip;
    let ray_world = config.inverse_camera_view * vec4f(ray_eye.xy, -1.0, 0.0);

    return normalize(ray_world.xyz);
}

@compute @workgroup_size(8, 8, 1)
fn init(@builtin(global_invocation_id) invocation_id: vec3u) {
    if invocation_id.y >= config.init_rows {
        return;
    }
    let pixel = vec2u(invocation_id.x, config.init_base_y + invocation_id.y);
    let dimensions = textureDimensions(atlas_output);
    let uv = (vec2f(pixel) + 0.5) / vec2f(dimensions);
    textureStore(atlas_output, pixel, render_clouds_atlas(vec2f(uv.x, 1.0 - uv.y)));

    // Pack the 32 slices into an 8 by 4 region. Each voxel has one writer.
    let tile = pixel / WORLEY_RESOLUTION;
    if tile.x < 8u && tile.y < 4u {
        let voxel = vec3u(pixel % WORLEY_RESOLUTION, tile.x + 8u * tile.y);
        let uvw = (vec3f(voxel) + 0.5) / f32(WORLEY_RESOLUTION);
        textureStore(worley_output, voxel, render_clouds_worley(uvw));
    }
}

@compute @workgroup_size(8, 8, 1)
fn update(@builtin(global_invocation_id) invocation_id: vec3u) {
    let pixel = invocation_id.xy;
    if any(pixel >= vec2u(config.render_resolution)) {
        return;
    }

    let ray_dir = get_ray_direction(vec2f(pixel) + 0.5);
    let sky_color = get_sky_color(ray_dir);
    var clouds = vec4f(0.0, 0.0, 0.0, 1.0);
    if config.clouds_enabled == 1u && ray_dir.y > 0.0 {
        clouds = get_clouds_color(pixel, ray_dir, sky_color);
    }
    textureStore(clouds_render_texture, pixel, clouds);
    // Sky alpha carries the spatial filter weight without blurring the history texture.
    let filter_weight = 1.0 - smoothstep(0.75, 0.95, config.reprojection_strength);
    textureStore(sky_texture, pixel, vec4f(sky_color, filter_weight));
}
