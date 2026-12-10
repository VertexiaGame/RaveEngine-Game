use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_egui::EguiContexts;
use lightyear::prelude::*;

use crate::client::avatar::{AvatarVisualState, ClientAvatarStore};
use crate::client::components::LocalPlayer;
use crate::client::player::animation::AVATAR_STUD_SCALE;
use crate::common::net::avatar::{AvatarAppearance, ShopItem};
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

pub(crate) fn drop_hats_on_equal(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut contexts: EguiContexts,
    mut players: Query<
        (
            &Transform,
            &mut AvatarAppearance,
            Option<&mut AvatarVisualState>,
            Option<&PlayerLife>,
        ),
        (With<LocalPlayer>, Without<Replicate>),
    >,
    hat_visuals: Query<&GlobalTransform>,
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
    let Ok((player_transform, mut appearance, visual_state, life)) = players.single_mut() else {
        return;
    };
    if life.is_some_and(|life| !life.is_alive()) {
        return;
    }
    let worn_ids = appearance.hats();
    let worn = visual_state.as_ref().and_then(|state| {
        state.hats.iter().enumerate().find_map(|(index, hat)| {
            if !worn_ids.contains(&hat.id) {
                return None;
            }
            let pose = hat_visuals.get(hat.visual).ok()?;
            let assets = store.accessory(ShopItem::Hat, hat.id)?;
            Some((hat.id, assets, Some((index, pose))))
        })
    });
    let Some((hat_id, assets, visual)) = worn.or_else(|| {
        worn_ids.into_iter().find_map(|id| {
            store
                .accessory(ShopItem::Hat, id)
                .map(|assets| (id, assets, None))
        })
    }) else {
        return;
    };
    let mut collider = meshes
        .get(&assets.mesh)
        .map_or_else(|| Collider::cuboid(1.0, 1.0, 1.0), hat_collider_for_mesh);
    let scale = hat_scale();
    collider.set_scale(scale, 10);
    let mat = mats.add(assets.material());
    let fallback = player_transform.translation + Vec3::Y * 1.2;
    let (translation, rotation) = visual
        .map_or((fallback, player_transform.rotation), |(_, pose)| {
            (pose.translation(), pose.rotation())
        });
    let dropped = commands
        .spawn((
            Name::new(format!("DroppedHat{hat_id}")),
            DroppedHat { hat_id },
            Mesh3d(assets.mesh),
            MeshMaterial3d(mat),
            Transform {
                translation: translation.clamp(Vec3::splat(-9000.0), Vec3::splat(9000.0)),
                rotation,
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
    appearance.remove_hat(hat_id);
    if let (Some(mut state), Some((index, _))) = (visual_state, visual) {
        commands
            .entity(state.hats.remove(index).visual)
            .try_despawn();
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
        appearance.hat5 = 3;
        assert!(appearance.remove_hat(3));
        assert_eq!(appearance.hats(), [0, 5, 0, 0, 3]);
        assert!(appearance.remove_hat(3));
        assert!(!appearance.remove_hat(3));
        assert!(!appearance.remove_hat(0));
        assert_eq!(appearance.hats(), [0, 5, 0, 0, 0]);
    }

    #[test]
    fn dropped_hats_skip_player_layer() {
        let layers = hat_collision_layers();
        assert!(layers.interacts_with(CollisionLayers::from_bits(0b0001, 0b0001)));
        assert!(!layers.interacts_with(CollisionLayers::from_bits(0b0010, 0b0011)));
    }
}
