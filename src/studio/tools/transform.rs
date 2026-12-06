use super::state::*;
use crate::common::game::bricks::components::Brick;
use crate::common::game::bricks::data::{BrickData, spawn_from_data};
use crate::studio::gizmos::ToolGizmo;
use bevy::picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings};
use bevy::prelude::*;
use bevy::window::{CursorIcon, SystemCursorIcon};
use std::sync::RwLock;

pub fn any_brick_transform_changed(
    query: Query<
        &Transform,
        (
            With<crate::common::game::bricks::components::Brick>,
            Changed<Transform>,
        ),
    >,
) -> bool {
    !query.is_empty()
}

pub fn correct_child_transforms(
    root_query: Query<
        (Entity, &GlobalTransform),
        (
            Without<ChildOf>,
            With<crate::common::game::bricks::components::Brick>,
            With<Children>,
        ),
    >,
    child_query: Query<
        (&Transform, Option<&Children>),
        (
            Without<crate::common::game::assets::components::Image>,
            Without<crate::studio::sound_icons::SpatialSoundBillboard>,
        ),
    >,
    mut global_transform_query: Query<
        &mut GlobalTransform,
        (
            With<ChildOf>,
            Without<crate::studio::sound_icons::SpatialSoundBillboard>,
        ),
    >,
) {
    for (root_entity, root_global) in &root_query {
        let root_unscaled = Transform {
            translation: root_global.translation(),
            rotation: root_global.rotation(),
            scale: Vec3::ONE,
        };
        propagate_unscaled(
            root_entity,
            root_unscaled,
            &child_query,
            &mut global_transform_query,
        );
    }
}

pub(crate) fn propagate_unscaled(
    parent_entity: Entity,
    parent_unscaled: Transform,
    child_query: &Query<
        (&Transform, Option<&Children>),
        (
            Without<crate::common::game::assets::components::Image>,
            Without<crate::studio::sound_icons::SpatialSoundBillboard>,
        ),
    >,
    global_transform_query: &mut Query<
        &mut GlobalTransform,
        (
            With<ChildOf>,
            Without<crate::studio::sound_icons::SpatialSoundBillboard>,
        ),
    >,
) {
    if let Ok((_, Some(children))) = child_query.get(parent_entity) {
        for child in children.iter() {
            if let Ok((local_transform, _)) = child_query.get(child) {
                let child_global_translation = parent_unscaled.translation
                    + parent_unscaled
                        .rotation
                        .mul_vec3(local_transform.translation);
                let child_global_rotation = parent_unscaled.rotation * local_transform.rotation;
                let child_global_scale = local_transform.scale;

                let child_global_transform = Transform {
                    translation: child_global_translation,
                    rotation: child_global_rotation,
                    scale: child_global_scale,
                };

                if let Ok(mut global_transform) = global_transform_query.get_mut(child) {
                    global_transform.set_if_neq(GlobalTransform::from(child_global_transform));
                }

                let child_unscaled = Transform {
                    translation: child_global_translation,
                    rotation: child_global_rotation,
                    scale: Vec3::ONE,
                };

                propagate_unscaled(child, child_unscaled, child_query, global_transform_query);
            }
        }
    }
}
