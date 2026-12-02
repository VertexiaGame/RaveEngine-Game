use bevy::color::ColorToComponents;
use bevy::prelude::*;
use std::f32::consts::PI;
use super::config::{DAY_OF_YEAR, LightingConfig};

pub(crate) fn solar_declination() -> f32 {
    (23.44 * (2.0 * PI * (284.0 + DAY_OF_YEAR as f32) / 365.0).sin()).to_radians()
}

pub(crate) fn solar_altitude_rad(config: &LightingConfig) -> f32 {
    let hour_angle = (config.time_of_day - 12.0) * (PI / 12.0);
    let latitude_rad = config.latitude.to_radians();
    let declination = solar_declination();
    (latitude_rad.sin() * declination.sin()
        + latitude_rad.cos() * declination.cos() * hour_angle.cos())
    .asin()
}

pub(crate) fn solar_direction(config: &LightingConfig) -> Vec3 {
    let hour_angle = (config.time_of_day - 12.0) * (PI / 12.0);
    let latitude_rad = config.latitude.to_radians();
    let declination = solar_declination();
    let altitude = solar_altitude_rad(config);

    let cos_azimuth = (declination.sin() - latitude_rad.sin() * altitude.sin())
        / (latitude_rad.cos() * altitude.cos().max(1.0e-4));
    let azimuth = if hour_angle.sin() > 0.0 {
        2.0 * PI - cos_azimuth.clamp(-1.0, 1.0).acos()
    } else {
        cos_azimuth.clamp(-1.0, 1.0).acos()
    };

    Vec3::new(
        altitude.cos() * azimuth.sin(),
        altitude.sin(),
        altitude.cos() * azimuth.cos(),
    )
    .normalize()
}

pub(crate) fn sun_light_color(altitude: f32) -> Color {
    let day_factor = smoothstep(0.02, 0.35, altitude);
    mix_color(
        Color::srgb(1.0, 0.48, 0.12),
        Color::srgb(1.0, 0.96, 0.88),
        day_factor,
    )
}

pub(crate) fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn srgb_to_linear_vec(r: f32, g: f32, b: f32) -> Vec3 {
    Color::srgb(r, g, b).to_linear().to_vec3()
}

pub(crate) fn mix_color(a: Color, b: Color, t: f32) -> Color {
    let va = a.to_linear();
    let vb = b.to_linear();
    Color::from(LinearRgba::new(
        va.red + (vb.red - va.red) * t,
        va.green + (vb.green - va.green) * t,
        va.blue + (vb.blue - va.blue) * t,
        1.0,
    ))
}
