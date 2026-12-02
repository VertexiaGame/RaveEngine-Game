use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::CascadeShadowConfigBuilder;
use bevy::prelude::*;
use super::clouds::CloudsPlugin;
use super::components::{FillLightEntity, MoonLightEntity, SkyCameraConfigured, SunLightEntity};
use super::config::{CAMERA_FAR_PLANE, FOG_EXTINCTION, LightingConfig, MOON_ILLUMINANCE, SUN_ILLUMINANCE};
use super::lighting::{apply_cloud_quality_settings, sync_lighting_system};
use super::solar::srgb_to_linear_vec;

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(CloudsPlugin)
            .insert_resource(bevy::light::DirectionalLightShadowMap { size: 2048 })
            .init_resource::<LightingConfig>()
            .register_type::<LightingConfig>()
            .add_systems(Startup, setup_sky_environment)
            .add_systems(
                Update,
                (
                    configure_sky_cameras,
                    sync_lighting_system,
                    apply_cloud_quality_settings.before(sync_lighting_system),
                ),
            );
    }
}

pub(crate) fn setup_sky_environment(mut commands: Commands) {
    let cascade_config = CascadeShadowConfigBuilder {
        num_cascades: 3,
        minimum_distance: 0.1,
        maximum_distance: 200.0,
        first_cascade_far_bound: 12.0,
        overlap_proportion: 0.2,
    }
    .build();

    commands.spawn((
        DirectionalLight {
            illuminance: SUN_ILLUMINANCE,
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.02,
            shadow_normal_bias: 0.6,
            ..default()
        },
        cascade_config.clone(),
        Transform::IDENTITY,
        SunLightEntity,
    ));

    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.55, 0.72, 1.0),
            illuminance: MOON_ILLUMINANCE,
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.02,
            shadow_normal_bias: 0.6,
            ..default()
        },
        cascade_config,
        Transform::IDENTITY,
        MoonLightEntity,
    ));

    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.70, 0.82, 1.0),
            illuminance: SUN_ILLUMINANCE * 0.12,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::IDENTITY,
        FillLightEntity,
    ));
}

pub(crate) fn configure_sky_cameras(
    mut commands: Commands,
    cameras: Query<
        (Entity, &Camera),
        (
            With<Camera3d>,
            Without<SkyCameraConfigured>,
            Without<RenderLayers>,
        ),
    >,
    mut projections: Query<&mut Projection>,
) {
    for (entity, camera) in &cameras {
        if !camera.is_active {
            continue;
        }
        if let Ok(mut projection) = projections.get_mut(entity) {
            if let Projection::Perspective(settings) = &mut *projection {
                if settings.far < CAMERA_FAR_PLANE {
                    settings.far = CAMERA_FAR_PLANE;
                }
            }
        }
        commands.entity(entity).insert((
            SkyCameraConfigured,
            Tonemapping::TonyMcMapface,
            DistanceFog {
                color: Color::srgb(0.55, 0.72, 0.90),
                directional_light_color: Color::srgb(1.0, 0.96, 0.88),
                directional_light_exponent: 15.0,
                falloff: FogFalloff::Atmospheric {
                    extinction: Vec3::splat(FOG_EXTINCTION),
                    inscattering: srgb_to_linear_vec(0.55, 0.72, 0.90) * FOG_EXTINCTION,
                },
            },
        ));
    }
}
