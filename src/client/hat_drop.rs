use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_egui::EguiContexts;
use lightyear::prelude::*;

use crate::client::avatar::{AvatarVisualState, ClientAvatarStore};
use crate::client::components::LocalPlayer;
use crate::client::player::animation::AVATAR_STUD_SCALE;
use crate::common::net::avatar::{AvatarAppearance, mesh_key, texture_key};
use crate::common::net::player_life::PlayerLife;

#[derive(Component)]
pub struct DroppedHat {
    pub hat_id: i32,
}

pub(crate) fn hat_scale() -> Vec3 {
    Vec3::splat(AVATAR_STUD_SCALE)
}

pub(crate) fn hat_collider_for_mesh(mesh: &Mesh) -> Collider {
    if let Some(attr) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        if let Some(positions) = attr.as_float3() {
            if positions.len() >= 4 {
                let points: Vec<Vec3> = positions.iter().map(|p| Vec3::from(*p)).collect();
                if let Some(collider) = Collider::convex_hull(points) {
                    return collider;
                }
            }
            if !positions.is_empty() {
                let mut min = Vec3::INFINITY;
                let mut max = Vec3::NEG_INFINITY;
                for p in positions {
                    let v = Vec3::from(*p);
                    min = min.min(v);
                    max = max.max(v);
                }
                let size = (max - min).max(Vec3::splat(0.2));
                if size.is_finite() {
                    return Collider::cuboid(size.x, size.y, size.z);
                }
            }
        }
    }
    Collider::cuboid(1.0, 1.0, 1.0)
}

pub(crate) fn hat_drop_requested(keys: &ButtonInput<KeyCode>) -> bool {
    keys.just_pressed(KeyCode::Equal) || keys.just_pressed(KeyCode::NumpadAdd)
}

pub(crate) fn hat_collision_layers() -> CollisionLayers {
    CollisionLayers::from_bits(0b0001, 0b0001)
}

pub(crate) fn first_worn_hat_id(appearance: &AvatarAppearance) -> Option<i32> {
    appearance.hats().into_iter().find(|h| *h > 0)
}

pub(crate) fn clear_hat_slot(appearance: &mut AvatarAppearance, hat_id: i32) -> bool {
    if appearance.hat1 == hat_id {
        appearance.hat1 = 0;
        return true;
    }
    if appearance.hat2 == hat_id {
        appearance.hat2 = 0;
        return true;
    }
    if appearance.hat3 == hat_id {
        appearance.hat3 = 0;
        return true;
    }
    if appearance.hat4 == hat_id {
        appearance.hat4 = 0;
        return true;
    }
    if appearance.hat5 == hat_id {
        appearance.hat5 = 0;
        return true;
    }
    false
}

pub(crate) fn hat_id_from_name(name: &str) -> Option<i32> {
    name.strip_prefix("Hat")?
        .parse::<i32>()
        .ok()
        .filter(|v| *v > 0)
}

pub(crate) fn drop_hats_on_equal(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut contexts: EguiContexts,
    mut players: Query<
        (
            Entity,
            &Transform,
            &mut AvatarAppearance,
            Option<&mut AvatarVisualState>,
            Option<&PlayerLife>,
        ),
        (With<LocalPlayer>, Without<Replicate>),
    >,
    hat_visuals: Query<(&GlobalTransform, &Name)>,
    store: Res<ClientAvatarStore>,
    meshes: Res<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    if !hat_drop_requested(&keys) {
        return;
    }
    let wants_keyboard = if let Ok(ctx) = contexts.ctx_mut() {
        ctx.egui_wants_keyboard_input()
    } else {
        false
    };
    if wants_keyboard {
        return;
    }
    let Ok((player_entity, player_transform, mut appearance, visual_state_opt, life)) =
        players.single_mut()
    else {
        return;
    };
    if life.is_some_and(|life| !life.is_alive()) {
        return;
    }
    let _ = player_entity;
    let mut drop_id: Option<i32> = None;
    let mut drop_translation: Option<Vec3> = None;
    let mut drop_rotation: Option<Quat> = None;
    let mut drop_visual_index: Option<usize> = None;
    if let Some(ref state) = visual_state_opt {
        for (index, hat_entity) in state.hats.iter().enumerate() {
            let Ok((global, name)) = hat_visuals.get(*hat_entity) else {
                continue;
            };
            let Some(id) = hat_id_from_name(name.as_str()) else {
                continue;
            };
            if !appearance.hats().contains(&id) {
                continue;
            }
            if !store.meshes.contains_key(&mesh_key("hat", id)) {
                continue;
            }
            drop_id = Some(id);
            drop_translation = Some(global.translation());
            drop_rotation = Some(global.rotation());
            drop_visual_index = Some(index);
            break;
        }
    }
    if drop_id.is_none() {
        for hat_id in appearance.hats() {
            if hat_id <= 0 {
                continue;
            }
            if !store.meshes.contains_key(&mesh_key("hat", hat_id)) {
                continue;
            }
            drop_id = Some(hat_id);
            break;
        }
    }
    let Some(hat_id) = drop_id else {
        return;
    };
    let Some(mesh_handle) = store.meshes.get(&mesh_key("hat", hat_id)).cloned() else {
        return;
    };
    let mesh_opt = meshes.get(&mesh_handle);
    let mut collider = if let Some(mesh) = mesh_opt {
        hat_collider_for_mesh(mesh)
    } else {
        Collider::cuboid(1.0, 1.0, 1.0)
    };
    let scale = hat_scale();
    collider.set_scale(scale, 10);
    let tex_id = texture_key("hat", hat_id);
    let tex = store.textures.get(&tex_id).cloned();
    let mat = mats.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: tex,
        perceptual_roughness: 0.7,
        double_sided: true,
        alpha_mode: store.texture_alpha_mode(&tex_id),
        ..default()
    });
    let fallback = player_transform.translation + Vec3::Y * 1.2;
    let mut spawn_translation = drop_translation.unwrap_or(fallback);
    spawn_translation = Vec3::new(
        spawn_translation.x.clamp(-9000.0, 9000.0),
        spawn_translation.y.clamp(-9000.0, 9000.0),
        spawn_translation.z.clamp(-9000.0, 9000.0),
    );
    let spawn_rotation = drop_rotation.unwrap_or(player_transform.rotation);
    let dropped = commands
        .spawn((
            Name::new(format!("DroppedHat{hat_id}")),
            DroppedHat { hat_id },
            Mesh3d(mesh_handle),
            MeshMaterial3d(mat),
            Transform {
                translation: spawn_translation,
                rotation: spawn_rotation,
                scale,
            },
            GlobalTransform::default(),
            Visibility::Inherited,
            RigidBody::Dynamic,
            collider,
            hat_collision_layers(),
            Friction::new(0.4),
            Restitution::new(0.2),
            Mass(1.0),
            CollisionMargin(0.02),
            SweptCcd::default(),
        ))
        .id();
    commands.entity(dropped).insert((
        GravityScale(1.0),
        LinearDamping(0.04),
        AngularDamping(0.05),
        LinearVelocity(Vec3::ZERO),
        AngularVelocity(Vec3::ZERO),
        SpeculativeMargin(0.05),
    ));
    clear_hat_slot(&mut appearance, hat_id);
    if let Some(mut state) = visual_state_opt {
        if let Some(index) = drop_visual_index {
            if index < state.hats.len() {
                let hat_entity = state.hats.remove(index);
                if commands.get_entity(hat_entity).is_ok() {
                    commands.entity(hat_entity).despawn();
                }
            }
        }
        state.applied = Some(appearance.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_and_numpad_add_request_drop() {
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Equal);
        assert!(hat_drop_requested(&keys));
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::NumpadAdd);
        assert!(hat_drop_requested(&keys));
        let keys = ButtonInput::<KeyCode>::default();
        assert!(!hat_drop_requested(&keys));
    }

    #[test]
    fn hat_scale_matches_avatar_stud_scale() {
        assert_eq!(hat_scale(), Vec3::splat(AVATAR_STUD_SCALE));
    }

    #[test]
    fn convex_collider_built_from_hat_vertices() {
        let mut mesh = Mesh::new(
            bevy::render::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [0.0, 2.0, 0.0],
                [0.0, 0.0, 2.0],
            ],
        );
        let collider = hat_collider_for_mesh(&mesh);
        let aabb = collider.aabb(Vec3::ZERO, Quat::IDENTITY);
        assert!((aabb.max - aabb.min).length() > 0.1);
    }

    #[test]
    fn cuboid_fallback_for_degenerate_hat_mesh() {
        let mesh = Mesh::new(
            bevy::render::mesh::PrimitiveTopology::TriangleList,
            bevy::asset::RenderAssetUsages::default(),
        );
        let collider = hat_collider_for_mesh(&mesh);
        let aabb = collider.aabb(Vec3::ZERO, Quat::IDENTITY);
        assert!((aabb.max - aabb.min).length() > 0.1);
    }

    #[test]
    fn single_drop_keeps_remaining_hats() {
        let mut appearance = AvatarAppearance::default();
        appearance.hat1 = 3;
        appearance.hat2 = 5;
        assert_eq!(first_worn_hat_id(&appearance), Some(3));
        assert!(clear_hat_slot(&mut appearance, 3));
        assert_eq!(appearance.hat1, 0);
        assert_eq!(appearance.hat2, 5);
        assert_eq!(first_worn_hat_id(&appearance), Some(5));
        assert!(clear_hat_slot(&mut appearance, 5));
        assert_eq!(first_worn_hat_id(&appearance), None);
    }

    #[test]
    fn hat_names_parse_to_ids() {
        assert_eq!(hat_id_from_name("Hat12"), Some(12));
        assert_eq!(hat_id_from_name("Hat0"), None);
        assert_eq!(hat_id_from_name("Torso"), None);
    }

    #[test]
    fn dropped_hats_skip_player_layer() {
        let layers = hat_collision_layers();
        assert!(layers.interacts_with(CollisionLayers::from_bits(0b0001, 0b0001)));
        assert!(!layers.interacts_with(CollisionLayers::from_bits(0b0010, 0b0011)));
    }
}
