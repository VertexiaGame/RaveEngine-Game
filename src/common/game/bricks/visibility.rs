use super::components;
use super::mesh::brick_bounding_half_extents;
use crate::scripting::ecs::DetachedInstance;
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

pub(crate) const LOD_CAMERA_MOVE_SQ: f32 = 16.0 * 16.0;

pub(crate) fn optimize_brick_visibility(
    mut commands: Commands,
    camera_query: Query<(&GlobalTransform, &Camera), (With<Camera3d>, Without<RenderLayers>)>,
    bricks_query: Query<BrickVisibilityQuery, (With<components::Brick>, Without<DetachedInstance>)>,
    changed_bricks: Query<
        BrickVisibilityQuery,
        (
            With<components::Brick>,
            Without<DetachedInstance>,
            Or<(
                Added<components::Brick>,
                Changed<GlobalTransform>,
                Changed<components::BrickShapeComponent>,
            )>,
        ),
    >,
    mut last_camera_position: Local<Option<Vec3>>,
    mut last_lod_distances: Local<Option<(f32, f32)>>,
    graphics_settings: Option<Res<crate::common::core::performance::GraphicsSettings>>,
) {
    let Some((camera_transform, _)) = camera_query.iter().find(|(_, cam)| cam.is_active && cam.order == 0)
    else {
        return;
    };

    let (shadow_lod_distance, hide_lod_distance) = graphics_settings
        .as_ref()
        .map(|settings| settings.view_distance.brick_lod_distances())
        .unwrap_or((80.0, 160.0));

    let cam_pos = camera_transform.translation();
    let distances = (shadow_lod_distance, hide_lod_distance);
    let settings_changed = *last_lod_distances != Some(distances);
    *last_lod_distances = Some(distances);
    let moved = last_camera_position
        .map(|previous| previous.distance_squared(cam_pos) > LOD_CAMERA_MOVE_SQ)
        .unwrap_or(true);
    if moved {
        *last_camera_position = Some(cam_pos);
    }
    let update_all_distances = moved || settings_changed;

    let mut update_visibility = |(entity, transform, shape_comp, not_shadow_caster, visibility): BrickVisibilityItem| {
        let axes = transform.affine().matrix3;
        let half_extents = brick_bounding_half_extents(shape_comp.shape);
        let axis_lengths_squared = Vec3::new(
            axes.x_axis.length_squared(),
            axes.y_axis.length_squared(),
            axes.z_axis.length_squared(),
        );
        let brick_radius = axis_lengths_squared.dot(half_extents * half_extents).sqrt();
        let dist_sq = transform.translation().distance_squared(cam_pos);
        let is_visible = visibility.is_none_or(|v| *v != Visibility::Hidden);
        let hide_eff = hide_lod_distance * if is_visible { 1.1 } else { 0.9 } + brick_radius;
        let want_visible = dist_sq <= hide_eff * hide_eff;
        if !want_visible && !is_visible {
            return;
        }

        let is_shadow_caster = !not_shadow_caster;
        let shadow_eff = shadow_lod_distance
            * if is_shadow_caster { 1.1 } else { 0.9 }
            + brick_radius;
        let want_shadow_caster = dist_sq <= shadow_eff * shadow_eff;
        if want_shadow_caster != is_shadow_caster {
            if want_shadow_caster {
                commands.entity(entity).remove::<NotShadowCaster>();
            } else {
                commands.entity(entity).insert(NotShadowCaster);
            }
        }

        if want_visible != is_visible {
            if want_visible {
                commands.entity(entity).insert(Visibility::Inherited);
            } else {
                commands.entity(entity).insert(Visibility::Hidden);
            }
        }
    };

    if update_all_distances {
        bricks_query.iter().for_each(&mut update_visibility);
    } else {
        changed_bricks.iter().for_each(&mut update_visibility);
    }
}

type BrickVisibilityQuery = (
    Entity,
    &'static GlobalTransform,
    &'static components::BrickShapeComponent,
    Has<NotShadowCaster>,
    Option<&'static Visibility>,
);
type BrickVisibilityItem<'a> = (
    Entity,
    &'a GlobalTransform,
    &'a components::BrickShapeComponent,
    bool,
    Option<&'a Visibility>,
);
