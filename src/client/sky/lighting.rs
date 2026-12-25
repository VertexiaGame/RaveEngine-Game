use super::clouds::CloudsConfig;
use super::components::{FillLightEntity, MoonLightEntity, SunLightEntity};
use super::config::{FOG_EXTINCTION, LightingConfig};
use super::solar::{smoothstep, solar_direction, srgb_to_linear_vec, sun_light_color};
use crate::common::net::components::{LightingServiceContainer, ReplicatedLighting};
use bevy::color::ColorToComponents;
use bevy::prelude::*;
use lightyear::prelude::Replicated;

pub(crate) fn apply_server_lighting(
    lighting: Query<Ref<ReplicatedLighting>, (With<LightingServiceContainer>, With<Replicated>)>,
    mut config: ResMut<LightingConfig>,
    mut local_config: Local<Option<LightingConfig>>,
) {
    if let Ok(snapshot) = lighting.single() {
        if local_config.is_none() || snapshot.is_changed() {
            local_config.get_or_insert_with(|| config.clone());
            config.set_if_neq(snapshot.0.clone());
        }
    } else if let Some(previous) = local_config.take() {
        config.set_if_neq(previous);
    }
}

pub(crate) fn sync_lighting_system(
    config: Res<LightingConfig>,
    mut sun_query: Query<
        (&mut DirectionalLight, &mut Transform),
        (
            With<SunLightEntity>,
            Without<MoonLightEntity>,
            Without<FillLightEntity>,
        ),
    >,
    mut moon_query: Query<
        (&mut DirectionalLight, &mut Transform),
        (
            With<MoonLightEntity>,
            Without<SunLightEntity>,
            Without<FillLightEntity>,
        ),
    >,
    mut fill_query: Query<
        (&mut DirectionalLight, &mut Transform),
        (
            With<FillLightEntity>,
            Without<SunLightEntity>,
            Without<MoonLightEntity>,
        ),
    >,
    mut ambient_light: ResMut<GlobalAmbientLight>,
    clouds_config: Option<ResMut<CloudsConfig>>,
    mut fog_query: Query<&mut DistanceFog>,
    graphics_settings: Option<Res<crate::common::core::performance::GraphicsSettings>>,
) {
    let graphics_settings = graphics_settings.as_ref();
    if !config.is_changed()
        && !graphics_settings.is_some_and(|settings| settings.is_changed())
        && !fog_query.iter_mut().any(|fog| fog.is_added())
    {
        return;
    }
    let global_shadows_enabled = graphics_settings
        .map(|settings| {
            settings.shadow_quality != crate::common::core::performance::ShadowQuality::Off
        })
        .unwrap_or(true);

    let sun_direction = solar_direction(&config);
    let moon_direction = -sun_direction;
    let solar_elevation = sun_direction.y;

    let day_weight = smoothstep(0.02, 0.30, solar_elevation);
    let night_weight = 1.0 - smoothstep(-0.15, 0.05, solar_elevation);
    let sunset_weight = (1.0 - day_weight - night_weight).max(0.0);
    let sun_has_dominance = day_weight + sunset_weight >= night_weight;

    if let Ok((mut sun_light, mut sun_transform)) = sun_query.single_mut() {
        let dir = -sun_direction;
        let up = if dir.y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
        if let Ok(dir_3d) = Dir3::new(dir) {
            *sun_transform = Transform::from_translation(Vec3::ZERO).looking_to(dir_3d, up);
        }
        sun_light.illuminance = (day_weight + sunset_weight * 0.35) * config.sun_illuminance;
        sun_light.color = sun_light_color(solar_elevation);
        let sun_shadows_enabled = global_shadows_enabled
            && (day_weight + sunset_weight > 0.02)
            && sun_has_dominance;
        if sun_light.shadow_maps_enabled != sun_shadows_enabled {
            sun_light.shadow_maps_enabled = sun_shadows_enabled;
        }
    }

    if let Ok((mut moon_light, mut moon_transform)) = moon_query.single_mut() {
        let dir = -moon_direction;
        let up = if dir.y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
        if let Ok(dir_3d) = Dir3::new(dir) {
            *moon_transform = Transform::from_translation(Vec3::ZERO).looking_to(dir_3d, up);
        }
        moon_light.illuminance = night_weight * config.moon_illuminance;
        moon_light.color = Color::srgb(0.55, 0.72, 1.0);
        let moon_shadows_enabled =
            global_shadows_enabled && (night_weight > 0.02) && !sun_has_dominance;
        if moon_light.shadow_maps_enabled != moon_shadows_enabled {
            moon_light.shadow_maps_enabled = moon_shadows_enabled;
        }
    }

    let day_ambient_vec = srgb_to_linear_vec(0.55, 0.72, 0.92);
    let sunset_ambient_vec = srgb_to_linear_vec(0.82, 0.48, 0.38);
    let night_ambient_vec = config
        .night_ambient
        .to_linear()
        .to_vec3()
        .max(srgb_to_linear_vec(0.12, 0.22, 0.48));
    let current_ambient = day_weight * day_ambient_vec
        + sunset_weight * sunset_ambient_vec
        + night_weight * night_ambient_vec;

    ambient_light.color = Color::from(LinearRgba::new(
        current_ambient.x,
        current_ambient.y,
        current_ambient.z,
        1.0,
    ));
    ambient_light.brightness = (day_weight * 1000.0 + sunset_weight * 650.0 + night_weight * 320.0)
        * config.ambient_brightness;

    if let Ok((mut fill_light, mut fill_transform)) = fill_query.single_mut() {
        let dominant = if sun_has_dominance {
            sun_direction
        } else {
            moon_direction
        };
        let horiz_len = Vec2::new(dominant.x, dominant.z).length();
        let fill_to_light = if horiz_len < 0.1 {
            Vec3::new(0.45, 0.38, -0.55).normalize()
        } else {
            Vec3::new(-dominant.x, 0.38, -dominant.z).normalize()
        };
        let dir = -fill_to_light;
        let up = if dir.y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
        if let Ok(dir_3d) = Dir3::new(dir) {
            *fill_transform = Transform::from_translation(Vec3::ZERO).looking_to(dir_3d, up);
        }
        fill_light.illuminance = (day_weight * config.sun_illuminance * 0.12
            + sunset_weight * config.sun_illuminance * 0.10
            + night_weight * config.moon_illuminance * 0.30)
            * config.ambient_brightness;
        let day_fill_vec = srgb_to_linear_vec(0.70, 0.82, 1.0);
        let sunset_fill_vec = srgb_to_linear_vec(1.0, 0.68, 0.47);
        let fill_vec =
            day_weight * day_fill_vec + sunset_weight * sunset_fill_vec + night_weight * night_ambient_vec;
        fill_light.color = Color::from(LinearRgba::new(fill_vec.x, fill_vec.y, fill_vec.z, 1.0));
        if fill_light.shadow_maps_enabled {
            fill_light.shadow_maps_enabled = false;
        }
    }

    let day_fog_vec = srgb_to_linear_vec(0.55, 0.72, 0.90);
    let sunset_fog_vec = srgb_to_linear_vec(0.82, 0.50, 0.40);
    let night_fog_vec = srgb_to_linear_vec(0.03, 0.06, 0.15);
    let fog_color_vec =
        day_weight * day_fog_vec + sunset_weight * sunset_fog_vec + night_weight * night_fog_vec;
    let fog_color = Color::from(LinearRgba::new(
        fog_color_vec.x,
        fog_color_vec.y,
        fog_color_vec.z,
        1.0,
    ));
    let sun_inscatter_color = sun_light_color(solar_elevation);

    for mut fog in &mut fog_query {
        fog.color = fog_color;
        fog.directional_light_color = sun_inscatter_color;
        fog.falloff = FogFalloff::Atmospheric {
            extinction: Vec3::splat(FOG_EXTINCTION) * config.fog_density,
            inscattering: fog_color_vec * FOG_EXTINCTION * config.fog_density,
        };
    }

    if let Some(mut clouds_config) = clouds_config {
        clouds_config.sun_dir = Vec4::new(sun_direction.x, sun_direction.y, sun_direction.z, 0.0);

        let day_sun_col = Vec4::new(1.0, 0.96, 0.88, 1.0) * 0.85;
        let sunset_sun_col = Vec4::new(1.0, 0.52, 0.18, 1.0) * 0.90;
        let night_sun_col = Vec4::new(0.35, 0.52, 0.85, 1.0) * 0.25;
        clouds_config.sun_color = day_weight * day_sun_col
            + sunset_weight * sunset_sun_col
            + night_weight * night_sun_col;

        let day_ambient_top = Vec4::new(149.0, 167.0, 200.0, 0.0) * (1.5 / 225.0);
        let sunset_ambient_top = Vec4::new(160.0, 110.0, 140.0, 0.0) * (1.2 / 225.0);
        let night_ambient_top = Vec4::new(15.0, 28.0, 60.0, 0.0) * (0.8 / 225.0);
        clouds_config.clouds_ambient_color_top = day_weight * day_ambient_top
            + sunset_weight * sunset_ambient_top
            + night_weight * night_ambient_top;

        let day_ambient_bottom = Vec4::new(39.0, 67.0, 87.0, 0.0) * (1.5 / 225.0);
        let sunset_ambient_bottom = Vec4::new(60.0, 35.0, 45.0, 0.0) * (1.2 / 225.0);
        let night_ambient_bottom = Vec4::new(5.0, 10.0, 22.0, 0.0) * (0.8 / 225.0);
        clouds_config.clouds_ambient_color_bottom = day_weight * day_ambient_bottom
            + sunset_weight * sunset_ambient_bottom
            + night_weight * night_ambient_bottom;

        let (enabled, render_scale, raymarch_steps, shadow_steps) = graphics_settings
            .map(|settings| settings.cloud_quality.preset())
            .unwrap_or((
                true,
                config.cloud_render_scale,
                config.cloud_raymarch_steps,
                config.cloud_shadow_steps,
            ));
        clouds_config.enabled = config.volumetric_clouds && enabled;
        clouds_config.render_scale = config.cloud_render_scale.min(render_scale);
        clouds_config.clouds_raymarch_steps_count = config.cloud_raymarch_steps.min(raymarch_steps);
        clouds_config.clouds_shadow_raymarch_steps_count = config.cloud_shadow_steps.min(shadow_steps);
        clouds_config.planet_radius = config.planet_radius;
        clouds_config.clouds_bottom_height = config.cloud_bottom_height;
        clouds_config.clouds_top_height = config.cloud_top_height;
        clouds_config.clouds_coverage = config.cloud_coverage;
        clouds_config.clouds_density = config.cloud_density;
        clouds_config.clouds_detail_strength = config.cloud_detail_strength;
        clouds_config.clouds_base_edge_softness = config.cloud_base_edge_softness;
        clouds_config.clouds_bottom_softness = config.cloud_bottom_softness;
        clouds_config.clouds_base_scale = config.cloud_base_scale;
        clouds_config.clouds_detail_scale = config.cloud_detail_scale;
        clouds_config.clouds_shadow_raymarch_step_size = config.cloud_shadow_step_size;
        clouds_config.clouds_shadow_raymarch_step_multiply = config.cloud_shadow_step_multiply;
        clouds_config.forward_scattering_g = config.cloud_forward_scattering_g;
        clouds_config.backward_scattering_g = config.cloud_backward_scattering_g;
        clouds_config.scattering_lerp = config.cloud_scattering_lerp;
        clouds_config.clouds_min_transmittance = config.cloud_min_transmittance;
        clouds_config.reprojection_strength = config.cloud_reprojection_strength;
        clouds_config.wind_velocity = config.cloud_wind_velocity;
    }
}
