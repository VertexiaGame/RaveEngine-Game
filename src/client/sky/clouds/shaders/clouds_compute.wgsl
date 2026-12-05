#import bevy_open_world::common

const MAX_DISTANCE = 1.0e9;
const WORLEY_RESOLUTION = 32;
const WORLEY_RESOLUTION_F32 = 32.0;
const IMAGE_SIZE_F32 = 1440.0;
const IMAGE_SIZE_U = 1440u;
const ATLAS_REFERENCE_RESOLUTION = 810.0;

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
    time: f32,
    reprojection_strength: f32,
    render_resolution: vec2f,
    inverse_camera_view: mat4x4f,
    previous_inverse_camera_view: mat4x4f,
    inverse_camera_projection: mat4x4f,
    wind_displacement: vec3f,
    atlas_seed: f32,
    init_base_y: u32,
    init_rows: u32,
};

@group(0) @binding(0) var<uniform> config: Config;

@group(1) @binding(0) var clouds_render_texture: texture_storage_2d<rgba16float, read_write>;
@group(1) @binding(1) var clouds_render_previous_texture: texture_storage_2d<rgba16float, read>;
@group(1) @binding(2) var clouds_atlas_texture: texture_storage_2d<rgba8unorm, read_write>;
@group(1) @binding(3) var clouds_worley_texture: texture_storage_3d<rgba8unorm, read_write>;
@group(1) @binding(4) var sky_texture: texture_storage_2d<rgba16float, write>;

struct Ray {
    step_distance: f32,
    dir_length: f32,
    start: f32
}

struct RaymarchResult {
    dist: f32,
    color: vec4f,
}

fn sample_atlas_bilinear(uv_pixels: vec2f) -> vec3f {
    let base = floor(uv_pixels);
    let f = fract(uv_pixels);
    let x0 = u32(base.x) % IMAGE_SIZE_U;
    let y0 = u32(base.y) % IMAGE_SIZE_U;
    let x1 = (x0 + 1u) % IMAGE_SIZE_U;
    let y1 = (y0 + 1u) % IMAGE_SIZE_U;
    let s00 = textureLoad(clouds_atlas_texture, vec2u(x0, y0)).rgb;
    let s10 = textureLoad(clouds_atlas_texture, vec2u(x1, y0)).rgb;
    let s01 = textureLoad(clouds_atlas_texture, vec2u(x0, y1)).rgb;
    let s11 = textureLoad(clouds_atlas_texture, vec2u(x1, y1)).rgb;
    return mix(mix(s00, s10, f.x), mix(s01, s11, f.x), f.y);
}

fn sample_worley_trilinear(p_in: vec3f) -> f32 {
    let q = p_in - WORLEY_RESOLUTION_F32 * floor(p_in / WORLEY_RESOLUTION_F32);
    let base = floor(q);
    let f = fract(q);
    let x0 = u32(base.x) % u32(WORLEY_RESOLUTION);
    let y0 = u32(base.y) % u32(WORLEY_RESOLUTION);
    let z0 = u32(base.z) % u32(WORLEY_RESOLUTION);
    let x1 = (x0 + 1u) % u32(WORLEY_RESOLUTION);
    let y1 = (y0 + 1u) % u32(WORLEY_RESOLUTION);
    let z1 = (z0 + 1u) % u32(WORLEY_RESOLUTION);
    let c000 = textureLoad(clouds_worley_texture, vec3u(x0, y0, z0)).r;
    let c100 = textureLoad(clouds_worley_texture, vec3u(x1, y0, z0)).r;
    let c010 = textureLoad(clouds_worley_texture, vec3u(x0, y1, z0)).r;
    let c110 = textureLoad(clouds_worley_texture, vec3u(x1, y1, z0)).r;
    let c001 = textureLoad(clouds_worley_texture, vec3u(x0, y0, z1)).r;
    let c101 = textureLoad(clouds_worley_texture, vec3u(x1, y0, z1)).r;
    let c011 = textureLoad(clouds_worley_texture, vec3u(x0, y1, z1)).r;
    let c111 = textureLoad(clouds_worley_texture, vec3u(x1, y1, z1)).r;
    return mix(
        mix(mix(c000, c100, f.x), mix(c010, c110, f.x), f.y),
        mix(mix(c001, c101, f.x), mix(c011, c111, f.x), f.y),
        f.z
    );
}

fn cloud_map_base(p: vec3f, normalized_height: f32) -> f32 {
    let uv = p * (0.00005 * config.clouds_base_scale) * ATLAS_REFERENCE_RESOLUTION;
    let sample = common::mod_tile(vec3f(uv.x, uv.z, 0.0), IMAGE_SIZE_F32).xy;
    let cloud = sample_atlas_bilinear(sample);

    var n = normalized_height * normalized_height * cloud.b + pow(max(1.0 - normalized_height, 0.0), 16.0);
    return clamp(common::remap(cloud.r - n, 0.15, 0.75), 0.0, 1.0);
}

fn cloud_map_detail(position: vec3f) -> f32 {
    let p = position * (0.0016 * config.clouds_base_scale * config.clouds_detail_scale);
    return sample_worley_trilinear(p);
}

fn cloud_gradient(normalized_height: f32) -> f32 {
    return (
        common::linearstep(0.0, 0.1, normalized_height) -
        common::linearstep(0.8, 1.2, normalized_height)
    );
}

fn get_cloud_map_density(pos: vec3f, normalized_height: f32) -> f32 {
    let ps = pos;

    var m = cloud_map_base(ps, normalized_height) * cloud_gradient(normalized_height);

	// about 80% of the primary density checks that survived the horizon test could skip the detail texture lookup
    // (skip the detail lookup when cloud density is already too low)
	let coverage_start = 1.0 - config.clouds_coverage;
	let coverage_end = coverage_start + config.clouds_base_edge_softness;
	
	// detail can only lower density when its strength is non negative
	if (m <= coverage_start && coverage_end > coverage_start && config.clouds_detail_strength >= 0.0) {
	    return 0.0;
	}

	let clouds_detail_strength = smoothstep(1.0, 0.5, m);

    if clouds_detail_strength > 0.0 {
		m -= cloud_map_detail(ps) * clouds_detail_strength * config.clouds_detail_strength;
    }

	//m = smoothstep(
    //    1.0 - config.clouds_coverage,
    //    1.0 - config.clouds_coverage + config.clouds_base_edge_softness,
    //    m
    //);

	m = smoothstep(coverage_start, coverage_end, m);

    m *= common::linearstep0(config.clouds_bottom_softness, normalized_height);

    return clamp(m * config.clouds_density * (1.0 + max((ps.x - 7000.0) * 0.005, 0.0)), 0.0, 1.0);
}

fn get_normalized_height(pos: vec3f) -> f32 {
    let clouds_height = config.clouds_top_height - config.clouds_bottom_height;
    return (length(pos) - (config.planet_radius + config.clouds_bottom_height)) / clouds_height;
}

fn volumetric_shadow(origin: vec3f, ray_dot_sun: f32) -> f32 {
    var ray_step_size = config.clouds_shadow_raymarch_step_size;
    var distance_along_ray = ray_step_size * 0.5;
    var transmittance = 1.0;

    for (var step: u32 = 0; step < config.clouds_shadow_raymarch_steps_count; step++) {
        let pos = origin + config.sun_dir.xyz * distance_along_ray;
        let normalized_height = get_normalized_height(pos);

        if (normalized_height > 1.0) { return transmittance; };

        let clouds_density = get_cloud_map_density(pos, normalized_height);
        transmittance *= exp(-clouds_density * ray_step_size);

        ray_step_size *= config.clouds_shadow_raymarch_step_multiply;
        distance_along_ray += ray_step_size;
    }

    return transmittance;
}

fn intersect_planet_sphere(ray_dir: vec3f, sample_radius: f32) -> f32 {
    let clouds_bottom_height = config.planet_radius * ray_dir.y;
    let d = (
        clouds_bottom_height * clouds_bottom_height +
        sample_radius * sample_radius +
        2.0 * config.planet_radius * sample_radius
    );
    return sqrt(d) - clouds_bottom_height;
}

fn henyey_greenstein(ray_dot_sun: f32, g: f32) -> f32 {
    let g_squared = g * g;
    let denom_base = max(1.0 + g_squared - 2.0 * g * ray_dot_sun, 0.0001);
    return (1.0 - g_squared) / pow(denom_base, 1.5);
}

fn get_ray(ray_origin: vec3f, ray_dir: vec3f, max_dist: f32) -> Ray {
    var start = intersect_planet_sphere(ray_dir, config.clouds_bottom_height);
    var end = intersect_planet_sphere(ray_dir, config.clouds_top_height);
    var inside = intersect_planet_sphere(ray_dir, ray_origin.y - config.planet_radius);

    if (start <= inside && inside <= end) {
        if (ray_dir.y < 0.0) {
            end = inside;
        } else {
            start = inside;
        }
    }

    end = min(end, max_dist);

    let step_distance = (end - start) / f32(config.clouds_raymarch_steps_count);
    let horizon_jitter_fade = smoothstep(0.0, 0.12, ray_dir.y);
    let hashed_offset = common::hash13(ray_dir * 128.0);
    var dir_length = start - step_distance * (0.25 + hashed_offset * 0.5) * horizon_jitter_fade;

    return Ray(step_distance, dir_length, start);
}

fn raymarch(ray_origin: vec3f, ray_dir: vec3f, max_dist: f32) -> RaymarchResult {
	if (ray_dir.y <= 0.0) {
	    return RaymarchResult(max_dist, vec4f(0.0, 0.0, 0.0, 1.0));
	}

    let ray = get_ray(ray_origin, ray_dir, max_dist);

    if (ray.start > max_dist) {
        return RaymarchResult(max_dist, vec4f(0.0, 0.0, 0.0, 1.0));
    }

    let ray_dot_sun = dot(ray_dir, config.sun_dir.xyz);
    let scattering = mix(
        henyey_greenstein(ray_dot_sun, config.forward_scattering_g),
        henyey_greenstein(ray_dot_sun, config.backward_scattering_g),
        config.scattering_lerp
    );

    let horizon_cloud_fade = smoothstep(0.0, 0.06, ray_dir.y);

    var dir_length = ray.dir_length;
    var dist = max_dist;
    var scattered_light = vec3f(0.0, 0.0, 0.0);
    var transmittance = 1.0;

    for (var step: u32 = 0; step < config.clouds_raymarch_steps_count; step++) {
        let world_position = ray_origin + dir_length * ray_dir;

        let normalized_height = clamp(get_normalized_height(world_position), 0.0, 1.0);
        let clouds_density_sampled = get_cloud_map_density(world_position, normalized_height) * horizon_cloud_fade;

        if (clouds_density_sampled > 0.0) {
            dist = min(dist, dir_length);

            let ambient_light = mix(
                config.clouds_ambient_color_bottom,
                config.clouds_ambient_color_top,
                normalized_height
            );

            let S = clouds_density_sampled * (
                ambient_light.rgb +
                config.sun_color.rgb * scattering * volumetric_shadow(world_position, ray_dot_sun)
            );
            let delta_transmittance = exp(-clouds_density_sampled * ray.step_distance);
            let integrated_scattering = S * (1.0 - delta_transmittance) / clouds_density_sampled;

            scattered_light += transmittance * integrated_scattering;
            transmittance *= delta_transmittance;
        }

        if transmittance <= config.clouds_min_transmittance { break; }

        dir_length += ray.step_distance;
    }

    return RaymarchResult(dist, vec4f(scattered_light, transmittance));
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

fn render_clouds_atlas(frag_coord: vec2f) -> vec4f {
    let seed_shift = vec2f(
        fract(config.atlas_seed * 61.80339887),
        fract(config.atlas_seed * 34.72031)
    ) * IMAGE_SIZE_F32;
    let v_uv = common::mod_tile(
        vec3f(frag_coord.x + seed_shift.x, frag_coord.y + seed_shift.y, 0.0),
        IMAGE_SIZE_F32
    ).xy / IMAGE_SIZE_F32;
    let coord = vec3f(v_uv, 0.5);

    let mfbm = 0.9;
    let mvor = 0.7;

    return vec4f(
        mix(1.0, common::tilable_perlin_fbm(coord, 7, 4), mfbm) *
            mix(1.0, common::tilable_voronoi(coord, 8, 9.0), mvor),
        0.625 * common::tilable_voronoi(coord, 3, 15.0) +
            0.250 * common::tilable_voronoi(coord, 3, 19.0) +
            0.125 * common::tilable_voronoi(coord, 3, 23.0) -
            1.0,
        1.0 - common::tilable_voronoi(coord + 0.5, 6, 9.0),
        1.0
    );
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

fn get_clouds_color(frag_coord: vec2f, camera: mat4x4f, ray_dir: vec3f, ray_origin: vec3f, sky_color: vec3f) -> vec4f {
    let result = raymarch(ray_origin, ray_dir, MAX_DISTANCE);
    let transmittance = result.color.a;

    let fog_falloff = 1.0e-4;
    let fog_factor = 0.8 - exp(-fog_falloff * result.dist);

    let col = vec4f(
        mix(
            result.color.rgb,
            sky_color * (1.0 - transmittance),
            fog_factor
        ),
        transmittance
    );

    let old_cam = config.previous_inverse_camera_view;
    let rotation_motion = max(
        length(old_cam[0].xyz - camera[0].xyz),
        max(length(old_cam[1].xyz - camera[1].xyz), length(old_cam[2].xyz - camera[2].xyz))
    );
    let translation_motion = length(old_cam[3].xyz - camera[3].xyz);
    let reprojection_blend = config.reprojection_strength * clamp(
        1.0 - max(rotation_motion / 1.0e-3, translation_motion / 0.5),
        0.0,
        1.0
    );
    if (reprojection_blend <= 0.0) {
        return col;
    }

    let original_color = textureLoad(
        clouds_render_previous_texture,
        vec2u(u32(frag_coord.x),
        u32(config.render_resolution.y - 1.0) - u32(frag_coord.y))
    );
    return mix(col, original_color, reprojection_blend);
}

fn get_ray_origin(time: f32) -> vec3f {
    return (
        config.camera_translation -
        config.wind_displacement +
        vec3f(0.0, config.planet_radius, 0.0)
    );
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
fn init(@builtin(global_invocation_id) invocation_id: vec3<u32>) {
    storageBarrier();

    if (invocation_id.y >= config.init_rows) {
        return;
    }
    let base_y = config.init_base_y + invocation_id.y;
    let index = vec2f(f32(invocation_id.x), f32(base_y)) + vec2f(0.5);
    let inverted_y_coord = IMAGE_SIZE_F32 - index.y;

    let worley_coord = vec2f(index.x, inverted_y_coord);

    let z = floor(worley_coord.x / WORLEY_RESOLUTION_F32) + 8.0 * floor(worley_coord.y / WORLEY_RESOLUTION_F32);
    let xy = vec2f(index.x, inverted_y_coord) % WORLEY_RESOLUTION_F32;
    let xyz = vec3f(xy, z);

    let worley_col = render_clouds_worley(xyz / WORLEY_RESOLUTION_F32);
    let atlas_col = render_clouds_atlas(vec2f(index.x, inverted_y_coord));

    textureStore(clouds_atlas_texture, vec2u(invocation_id.x, base_y), atlas_col);
    textureStore(clouds_worley_texture, vec3u(u32(xyz.x), u32(xyz.y), u32(xyz.z)), worley_col);
}

@compute @workgroup_size(8, 8, 1)
fn update(@builtin(global_invocation_id) invocation_id: vec3<u32>) {
    storageBarrier();

    if (f32(invocation_id.x) >= config.render_resolution.x || f32(invocation_id.y) >= config.render_resolution.y) {
        return;
    }

    let index = vec2f(f32(invocation_id.x), f32(invocation_id.y)) + vec2f(0.5);

    var frag_coord = vec2f(index.x, config.render_resolution.y - index.y);

    let ray_origin = get_ray_origin(config.time);
	let ray_dir = get_ray_direction(index);
	let sky_color = get_sky_color(ray_dir);
	
	var col = vec4f(0.0, 0.0, 0.0, 1.0);
	if (config.clouds_enabled == 1u) {
	    col = get_clouds_color(
	        frag_coord,
	        config.inverse_camera_view,
	        ray_dir,
	        ray_origin,
	        sky_color,
	    );
	}
	
	textureStore(clouds_render_texture, invocation_id.xy, col);
	textureStore(sky_texture, invocation_id.xy, vec4f(sky_color, 1.0));
}
