use bevy::prelude::*;

pub(crate) const CAMERA_FAR_PLANE: f32 = 3_000.0;
pub(crate) const DAY_OF_YEAR: u32 = 172;
pub(crate) const SUN_ILLUMINANCE: f32 = 7_000.0;
pub(crate) const MOON_ILLUMINANCE: f32 = 900.0;
pub(crate) const FOG_EXTINCTION: f32 = 3.0e-5;

#[derive(Resource, Reflect, Clone)]
#[reflect(Resource)]
pub struct LightingConfig {
    pub time_of_day: f32,
    pub latitude: f32,
    pub sun_angular_radius: f32,
    pub moon_angular_radius: f32,
    pub night_ambient: Color,
    pub star_density: f32,
    pub sun_illuminance: f32,
    pub moon_illuminance: f32,
    pub ambient_brightness: f32,
    pub fog_density: f32,
    pub volumetric_clouds: bool,
    pub cloud_render_scale: f32,
    pub cloud_raymarch_steps: u32,
    pub cloud_shadow_steps: u32,
    pub planet_radius: f32,
    pub cloud_bottom_height: f32,
    pub cloud_top_height: f32,
    pub cloud_coverage: f32,
    pub cloud_density: f32,
    pub cloud_detail_strength: f32,
    pub cloud_base_edge_softness: f32,
    pub cloud_bottom_softness: f32,
    pub cloud_base_scale: f32,
    pub cloud_detail_scale: f32,
    pub cloud_shadow_step_size: f32,
    pub cloud_shadow_step_multiply: f32,
    pub cloud_forward_scattering_g: f32,
    pub cloud_backward_scattering_g: f32,
    pub cloud_scattering_lerp: f32,
    pub cloud_min_transmittance: f32,
    pub cloud_reprojection_strength: f32,
    pub cloud_wind_velocity: Vec3,
}

impl Default for LightingConfig {
    fn default() -> Self {
        Self {
            time_of_day: 14.5,
            latitude: 45.0,
            sun_angular_radius: 0.035,
            moon_angular_radius: 0.040,
            night_ambient: Color::srgb(0.12, 0.22, 0.48),
            star_density: 0.85,
            sun_illuminance: SUN_ILLUMINANCE,
            moon_illuminance: MOON_ILLUMINANCE,
            ambient_brightness: 1.0,
            fog_density: 1.0,
            volumetric_clouds: !crate::client::sky::clouds::config::clouds_disabled_by_env(),
            cloud_render_scale: 1.0,
            cloud_raymarch_steps: 16,
            cloud_shadow_steps: 8,
            planet_radius: 6_371_000.0,
            cloud_bottom_height: 1250.0,
            cloud_top_height: 2400.0,
            cloud_coverage: 0.48,
            cloud_density: 0.03,
            cloud_detail_strength: 0.27,
            cloud_base_edge_softness: 0.1,
            cloud_bottom_softness: 0.25,
            cloud_base_scale: 1.5,
            cloud_detail_scale: 42.0,
            cloud_shadow_step_size: 10.0,
            cloud_shadow_step_multiply: 1.3,
            cloud_forward_scattering_g: 0.8,
            cloud_backward_scattering_g: -0.2,
            cloud_scattering_lerp: 0.5,
            cloud_min_transmittance: 0.1,
            cloud_reprojection_strength: 0.95,
            cloud_wind_velocity: Vec3::new(-1.1, 0.0, 2.3),
        }
    }
}

impl From<&LightingConfig> for crate::common::core::vrtx::VrtxLighting {
    fn from(config: &LightingConfig) -> Self {
        Self {
            time_of_day: config.time_of_day,
            latitude: config.latitude,
            sun_angular_radius: config.sun_angular_radius,
            moon_angular_radius: config.moon_angular_radius,
            night_ambient: config.night_ambient,
            star_density: config.star_density,
            sun_illuminance: config.sun_illuminance,
            moon_illuminance: config.moon_illuminance,
            ambient_brightness: config.ambient_brightness,
            fog_density: config.fog_density,
            volumetric_clouds: config.volumetric_clouds,
            cloud_render_scale: config.cloud_render_scale,
            cloud_raymarch_steps: config.cloud_raymarch_steps,
            cloud_shadow_steps: config.cloud_shadow_steps,
            planet_radius: config.planet_radius,
            cloud_bottom_height: config.cloud_bottom_height,
            cloud_top_height: config.cloud_top_height,
            cloud_coverage: config.cloud_coverage,
            cloud_density: config.cloud_density,
            cloud_detail_strength: config.cloud_detail_strength,
            cloud_base_edge_softness: config.cloud_base_edge_softness,
            cloud_bottom_softness: config.cloud_bottom_softness,
            cloud_base_scale: config.cloud_base_scale,
            cloud_detail_scale: config.cloud_detail_scale,
            cloud_shadow_step_size: config.cloud_shadow_step_size,
            cloud_shadow_step_multiply: config.cloud_shadow_step_multiply,
            cloud_forward_scattering_g: config.cloud_forward_scattering_g,
            cloud_backward_scattering_g: config.cloud_backward_scattering_g,
            cloud_scattering_lerp: config.cloud_scattering_lerp,
            cloud_min_transmittance: config.cloud_min_transmittance,
            cloud_reprojection_strength: config.cloud_reprojection_strength,
            cloud_wind_velocity: config.cloud_wind_velocity,
        }
    }
}

impl From<crate::common::core::vrtx::VrtxLighting> for LightingConfig {
    fn from(lighting: crate::common::core::vrtx::VrtxLighting) -> Self {
        Self {
            time_of_day: lighting.time_of_day,
            latitude: lighting.latitude,
            sun_angular_radius: lighting.sun_angular_radius,
            moon_angular_radius: lighting.moon_angular_radius,
            night_ambient: lighting.night_ambient,
            star_density: lighting.star_density,
            sun_illuminance: lighting.sun_illuminance,
            moon_illuminance: lighting.moon_illuminance,
            ambient_brightness: lighting.ambient_brightness,
            fog_density: lighting.fog_density,
            volumetric_clouds: lighting.volumetric_clouds,
            cloud_render_scale: lighting.cloud_render_scale,
            cloud_raymarch_steps: lighting.cloud_raymarch_steps,
            cloud_shadow_steps: lighting.cloud_shadow_steps,
            planet_radius: lighting.planet_radius,
            cloud_bottom_height: lighting.cloud_bottom_height,
            cloud_top_height: lighting.cloud_top_height,
            cloud_coverage: lighting.cloud_coverage,
            cloud_density: lighting.cloud_density,
            cloud_detail_strength: lighting.cloud_detail_strength,
            cloud_base_edge_softness: lighting.cloud_base_edge_softness,
            cloud_bottom_softness: lighting.cloud_bottom_softness,
            cloud_base_scale: lighting.cloud_base_scale,
            cloud_detail_scale: lighting.cloud_detail_scale,
            cloud_shadow_step_size: lighting.cloud_shadow_step_size,
            cloud_shadow_step_multiply: lighting.cloud_shadow_step_multiply,
            cloud_forward_scattering_g: lighting.cloud_forward_scattering_g,
            cloud_backward_scattering_g: lighting.cloud_backward_scattering_g,
            cloud_scattering_lerp: lighting.cloud_scattering_lerp,
            cloud_min_transmittance: lighting.cloud_min_transmittance,
            cloud_reprojection_strength: lighting.cloud_reprojection_strength,
            cloud_wind_velocity: lighting.cloud_wind_velocity,
        }
    }
}
