use super::components;
use super::material::BrickMaterialCache;
use super::material::WorkspaceShowStuds;
use super::material::swap_brick_material;
use super::material::studs_material_for_color;
use super::material::studs_shader_disabled_by_env;
use super::material::studs_style_for_shape;
use super::mesh::{block_mesh_for_scale, brick_bounding_half_extents};
use super::studs;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::change_detection::Ref;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::pbr::{ExtendedMaterial, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};

pub(crate) const LOD_CAMERA_MOVE_SQ: f32 = 16.0 * 16.0;

pub fn optimize_brick_visibility(
    mut commands: Commands,
    mut studs_materials: ResMut<Assets<ExtendedMaterial<StandardMaterial, studs::StudsExtension>>>,
    mut plain_materials: ResMut<
        Assets<ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>>,
    >,
    studs_assets: Res<studs::StudsAssets>,
    camera_query: Query<(&GlobalTransform, &Camera), With<Camera3d>>,
    bricks_query: Query<
        (
            Entity,
            Ref<GlobalTransform>,
            Ref<components::BrickColor>,
            Ref<components::BrickShapeComponent>,
            Option<Ref<components::BrickStuds>>,
            Option<Ref<components::BrickMaterial>>,
            Option<&MeshMaterial3d<ExtendedMaterial<StandardMaterial, studs::StudsExtension>>>,
            Option<
                &MeshMaterial3d<ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>>,
            >,
            Option<&NotShadowCaster>,
            Option<&Visibility>,
        ),
        With<components::Brick>,
    >,
    workspace_studs: Option<Res<WorkspaceShowStuds>>,
    library: Option<Res<super::material::SurfaceLibrary>>,
    mut cache: ResMut<BrickMaterialCache>,
    mut last_camera_position: Local<Option<Vec3>>,
    mut last_lod_distances: Local<Option<(f32, f32)>>,
    mut last_workspace_studs: Local<Option<bool>>,
    graphics_settings: Option<Res<crate::common::core::performance::GraphicsSettings>>,
) {
    let Some((camera_transform, _)) = camera_query.iter().find(|(_, cam)| cam.is_active)
    else {
        return;
    };

    let (shadow_lod_distance, hide_lod_distance) = graphics_settings
        .as_ref()
        .map(|settings| settings.view_distance.brick_lod_distances())
        .unwrap_or((80.0, 160.0));

    let cam_pos = camera_transform.translation();
    let show_studs_globally = workspace_studs.as_ref().map(|w| w.enabled).unwrap_or(true);
    let workspace_changed = *last_workspace_studs != Some(show_studs_globally);
    *last_workspace_studs = Some(show_studs_globally);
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

    for (
        entity,
        transform,
        color,
        shape_comp,
        studs,
        material_opt,
        studs_material,
        plain_material,
        not_shadow_caster,
        visibility,
    ) in &bricks_query
    {
        let row_changed = color.is_changed()
            || shape_comp.is_changed()
            || material_opt.as_ref().is_some_and(|material| material.is_changed())
            || studs
                .as_ref()
                .is_some_and(|studs_ref| studs_ref.is_changed());
        let update_distance =
            update_all_distances || transform.is_changed() || shape_comp.is_changed();
        if !update_distance && !row_changed && !workspace_changed {
            continue;
        }

        let has_studs = studs_material.is_some();
        let has_plain = plain_material.is_some();
        let brick_wants_studs = studs.map(|s| s.enabled).unwrap_or(true);
        let want_studs =
            show_studs_globally && brick_wants_studs && !studs_shader_disabled_by_env();
        let style = studs_style_for_shape(shape_comp.shape);

        if (row_changed || workspace_changed)
            && (want_studs != has_studs || (!has_studs && !has_plain))
        {
            swap_brick_material(
                &mut commands,
                entity,
                want_studs,
                &mut cache,
                &mut studs_materials,
                &mut plain_materials,
                &studs_assets,
                library.as_deref(),
                material_opt.as_deref().copied().unwrap_or_default(),
                shape_comp.shape,
                color.color,
            );
        } else if (row_changed || workspace_changed) && has_studs {
            let expected = studs_material_for_color(
                &mut cache,
                &mut studs_materials,
                &studs_assets,
                library.as_deref(),
                material_opt.as_deref().copied().unwrap_or_default(),
                color.color,
                style,
            );
            if studs_material.unwrap().0.id() != expected.id() {
                swap_brick_material(
                    &mut commands,
                    entity,
                    want_studs,
                    &mut cache,
                    &mut studs_materials,
                    &mut plain_materials,
                    &studs_assets,
                    library.as_deref(),
                    material_opt.as_deref().copied().unwrap_or_default(),
                    shape_comp.shape,
                    color.color,
                );
            }
        }

        if !update_distance {
            continue;
        }

        let brick_radius =
            (transform.scale() * brick_bounding_half_extents(shape_comp.shape)).length();
        let dist_sq = transform.translation().distance_squared(cam_pos);
        let is_visible = visibility.is_none_or(|v| *v != Visibility::Hidden);
        let hide_eff = hide_lod_distance * if is_visible { 1.1 } else { 0.9 } + brick_radius;
        let want_visible = dist_sq <= hide_eff * hide_eff;
        if !want_visible && !is_visible {
            continue;
        }

        let is_shadow_caster = not_shadow_caster.is_none();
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
    }
}
