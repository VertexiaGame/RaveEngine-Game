use super::*;
use super::components::{FillLightEntity, MoonLightEntity, SunLightEntity};
use super::config::{FOG_EXTINCTION, LightingConfig};
use super::lighting::sync_lighting_system;
use super::plugin::configure_sky_cameras;
use super::solar::{smoothstep, solar_altitude_rad, solar_direction, srgb_to_linear_vec};
use bevy::color::ColorToComponents;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;

#[test]
fn solar_direction_is_normalized() {
    let config = LightingConfig::default();
    assert!((solar_direction(&config).length() - 1.0).abs() < 1.0e-6);
}

#[test]
fn solar_altitude_peaks_at_noon() {
    let mut morning = LightingConfig {
        time_of_day: 9.0,
        ..default()
    };
    let noon = LightingConfig {
        time_of_day: 12.0,
        ..default()
    };
    let evening = LightingConfig {
        time_of_day: 15.0,
        ..default()
    };

    let noon_altitude = solar_altitude_rad(&noon);
    assert!(solar_altitude_rad(&morning) < noon_altitude);
    assert!(solar_altitude_rad(&evening) < noon_altitude);
    assert!(noon_altitude > 0.0);

    morning.time_of_day = 22.0;
    assert!(solar_altitude_rad(&morning) < 0.0);
}

#[test]
fn sun_visibility_vanishes_at_night() {
    let night = LightingConfig {
        time_of_day: 22.0,
        ..default()
    };
    let elevation = solar_direction(&night).y;
    assert!(smoothstep(-0.15, 0.15, elevation) == 0.0);
}

#[test]
fn smoothstep_interpolates_between_edges() {
    assert_eq!(smoothstep(0.0, 1.0, -1.0), 0.0);
    assert_eq!(smoothstep(0.0, 1.0, 2.0), 1.0);
    assert_eq!(smoothstep(0.0, 1.0, 0.5), 0.5);
}

#[test]
fn srgb_to_linear_vec_matches_color_conversion() {
    let converted = srgb_to_linear_vec(0.55, 0.72, 0.92);
    let expected = Color::srgb(0.55, 0.72, 0.92).to_linear().to_vec3();
    assert!((converted - expected).length() < 1.0e-6);
    let raw = Vec3::new(0.55, 0.72, 0.92);
    assert!((converted - raw).length() > 0.1);
}

#[test]
fn sky_cameras_use_saturation_preserving_tonemapping() {
    let mut app = App::new();
    app.add_systems(Update, configure_sky_cameras);
    let camera = app
        .world_mut()
        .spawn((
            Camera3d::default(),
            Camera::default(),
            Projection::Perspective(PerspectiveProjection::default()),
        ))
        .id();
    app.update();
    let tonemapping = app.world().get::<Tonemapping>(camera);
    assert_eq!(tonemapping, Some(&Tonemapping::TonyMcMapface));
}

#[test]
fn graphics_cloud_quality_survives_scene_lighting_changes() {
    use super::CloudsConfig;
    use crate::common::core::performance::{CloudQuality, GraphicsSettings};

    let mut app = App::new();
    app.insert_resource(LightingConfig {
        volumetric_clouds: true,
        ..default()
    })
    .insert_resource(GraphicsSettings {
        cloud_quality: CloudQuality::Off,
        ..default()
    })
    .insert_resource(GlobalAmbientLight::NONE)
    .init_resource::<CloudsConfig>()
    .add_systems(Update, sync_lighting_system);

    app.update();
    assert!(!app.world().resource::<CloudsConfig>().enabled);

    app.insert_resource(LightingConfig {
        volumetric_clouds: true,
        cloud_render_scale: 1.0,
        ..default()
    });
    app.update();
    assert!(!app.world().resource::<CloudsConfig>().enabled);

    app.world_mut().resource_mut::<GraphicsSettings>().cloud_quality = CloudQuality::Low;
    app.update();
    let clouds = app.world().resource::<CloudsConfig>();
    assert!(clouds.enabled);
    assert_eq!(clouds.render_scale, 0.5);
    assert_eq!(
        app.world().resource::<LightingConfig>().cloud_render_scale,
        1.0
    );

    app.world_mut().resource_mut::<LightingConfig>().cloud_render_scale = 0.25;
    app.update();
    assert_eq!(app.world().resource::<CloudsConfig>().render_scale, 0.25);
}

#[test]
fn midday_fill_light_lifts_shadowed_sides() {
    let mut app = App::new();
    app.insert_resource(LightingConfig::default());
    app.insert_resource(GlobalAmbientLight::NONE);
    app.world_mut().spawn((
        DirectionalLight::default(),
        Transform::IDENTITY,
        SunLightEntity,
    ));
    app.world_mut().spawn((
        DirectionalLight::default(),
        Transform::IDENTITY,
        MoonLightEntity,
    ));
    let fill = app
        .world_mut()
        .spawn((
            DirectionalLight {
                shadow_maps_enabled: true,
                ..default()
            },
            Transform::IDENTITY,
            FillLightEntity,
        ))
        .id();
    app.add_systems(Update, sync_lighting_system);
    app.update();

    let config = LightingConfig::default();
    let sun_dir = solar_direction(&config);
    let fill_light = app.world().get::<DirectionalLight>(fill).unwrap();
    assert!(fill_light.illuminance > 500.0);
    assert!(fill_light.illuminance < 1500.0);
    assert!(!fill_light.shadow_maps_enabled);

    let fill_transform = app.world().get::<Transform>(fill).unwrap();
    let fill_forward = fill_transform.forward();
    let fill_to_light = -fill_forward;
    assert!(fill_to_light.y > 0.2, "fill should come from the sky");
    let horizontal_dot = fill_to_light.x * sun_dir.x + fill_to_light.z * sun_dir.z;
    assert!(
        horizontal_dot < 0.0,
        "fill should oppose the sun azimuth, got {horizontal_dot}"
    );

    let ambient = app.world().resource::<GlobalAmbientLight>();
    assert!(ambient.brightness > 900.0);
    assert!(ambient.brightness < 1200.0);
}

#[test]
fn night_fill_stays_weak_to_preserve_shadows() {
    let mut app = App::new();
    app.insert_resource(LightingConfig {
        time_of_day: 22.0,
        ..LightingConfig::default()
    });
    app.insert_resource(GlobalAmbientLight::NONE);
    app.world_mut().spawn((
        DirectionalLight::default(),
        Transform::IDENTITY,
        SunLightEntity,
    ));
    app.world_mut().spawn((
        DirectionalLight::default(),
        Transform::IDENTITY,
        MoonLightEntity,
    ));
    let fill = app
        .world_mut()
        .spawn((
            DirectionalLight {
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::IDENTITY,
            FillLightEntity,
        ))
        .id();
    app.add_systems(Update, sync_lighting_system);
    app.update();

    let fill_light = app.world().get::<DirectionalLight>(fill).unwrap();
    let ambient = app.world().resource::<GlobalAmbientLight>();
    assert!(fill_light.illuminance > 100.0);
    assert!(fill_light.illuminance < 400.0);
    assert!(ambient.brightness > 250.0);
    assert!(ambient.brightness < 450.0);
    assert!(!fill_light.shadow_maps_enabled);
}

#[test]
fn midday_ambient_and_fog_use_linear_day_colors() {
    let mut app = App::new();
    app.insert_resource(LightingConfig::default());
    app.insert_resource(GlobalAmbientLight::NONE);
    app.world_mut().spawn((
        DirectionalLight::default(),
        Transform::IDENTITY,
        SunLightEntity,
    ));
    app.world_mut().spawn((
        DirectionalLight::default(),
        Transform::IDENTITY,
        MoonLightEntity,
    ));
    let fogged = app.world_mut().spawn(DistanceFog::default()).id();
    app.add_systems(Update, sync_lighting_system);
    app.update();
    let ambient = app.world().resource::<GlobalAmbientLight>();
    let expected_ambient = srgb_to_linear_vec(0.55, 0.72, 0.92);
    assert!((ambient.color.to_linear().to_vec3() - expected_ambient).length() < 1.0e-4);
    let fog = app.world().get::<DistanceFog>(fogged).unwrap();
    let expected_fog = srgb_to_linear_vec(0.55, 0.72, 0.90);
    assert!((fog.color.to_linear().to_vec3() - expected_fog).length() < 1.0e-4);
    match fog.falloff {
        FogFalloff::Atmospheric {
            extinction,
            inscattering,
        } => {
            assert!((extinction - Vec3::splat(FOG_EXTINCTION)).length() < 1.0e-9);
            assert!((inscattering - expected_fog * FOG_EXTINCTION).length() < 1.0e-9);
        }
        _ => panic!("expected atmospheric fog falloff"),
    }

    let new_camera = app.world_mut().spawn(DistanceFog::default()).id();
    app.update();
    let new_fog = app.world().get::<DistanceFog>(new_camera).unwrap();
    assert!((new_fog.color.to_linear().to_vec3() - expected_fog).length() < 1.0e-4);
}
